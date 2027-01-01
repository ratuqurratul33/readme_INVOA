//! One menu per chat draft. Resolve names and prices locally, never from model output.
use super::*;
use crate::{agent::Candidate, store::OpenDraft, tools::ToolRegistry};

pub const ACTION: &str = "prepare_invoice_draft";
const GUIDE: &str = "Tulis satu menu, misalnya Buat invoice untuk Bu Sari: 2 x Mochi Original Box. Opsional, tambahkan diskon 2000 pajak 11% (diskon per porsi).";

fn clarify(question: &str, candidates: Vec<Candidate>) -> Reply {
    Reply::Clarify {
        question: question.into(),
        candidates,
    }
}

#[derive(Serialize, Deserialize)]
struct Order {
    customer: String,
    menu: String,
    qty: i64,
    discount: i64,
    tax: i64,
}

fn parse(line: &str) -> Option<(&str, i64, i64, i64)> {
    let (qty, rest) = line.trim().split_once(' ')?;
    let qty = qty
        .parse::<i64>()
        .ok()
        .filter(|n| (1..=10000).contains(n))?;
    let rest = rest.strip_prefix("x ").unwrap_or(rest);
    let (rest, tax) = match rest.rsplit_once(" pajak ") {
        Some((menu, n)) => (
            menu,
            n.strip_suffix('%')?
                .parse::<i64>()
                .ok()
                .filter(|n| (0..=100).contains(n))?,
        ),
        None => (rest, 0),
    };
    let (menu, discount) = match rest.rsplit_once(" diskon ") {
        Some((menu, n)) => (menu, n.parse::<i64>().ok().filter(|n| *n >= 0)?),
        None => (rest, 0),
    };
    Some((menu.trim(), qty, discount, tax))
}

pub(super) async fn respond(
    pool: &PgPool,
    scope: &ProfileScope,
    msg: &Message<'_>,
) -> Result<Option<Reply>, StoreError> {
    let text = msg.prompt.to_lowercase();
    let text = text.strip_prefix("tolong ").unwrap_or(&text);
    let Some(rest) = ["buat invoice", "buatkan invoice", "invoice"]
        .iter()
        .find_map(|prefix| {
            text.strip_prefix(prefix)
                .filter(|s| s.is_empty() || s.starts_with(' '))
        })
    else {
        return Ok(None);
    };
    let rest = rest.trim();
    let rest = rest.strip_prefix("untuk ").unwrap_or(rest);
    let Some((customer, line)) = rest.split_once(':') else {
        return Ok(Some(clarify(GUIDE, vec![])));
    };
    let Some((query, qty, discount, tax)) = parse(line) else {
        return Ok(Some(clarify(GUIDE, vec![])));
    };
    let customer = customer.trim();
    let mut tx = pool.begin().await?;
    if let Some(draft) = claim(&mut tx, scope, msg).await? {
        return Ok(Some(Reply::Draft { draft }));
    }
    let mut ids = vec![];
    for (kind, term, sql) in [
        (
            "pelanggan",
            customer,
            "SELECT id,name FROM partners WHERE profile_id=$1 AND is_active AND role IN ('customer','both') AND strpos(lower(name),$2)>0 ORDER BY lower(name)=$2 DESC,name,id LIMIT 8",
        ),
        (
            "menu",
            query,
            "SELECT id,name FROM menu_items WHERE profile_id=$1 AND is_available AND strpos(lower(name),$2)>0 ORDER BY lower(name)=$2 DESC,name,id LIMIT 8",
        ),
    ] {
        let rows: Vec<(String, String)> = sqlx::query_as(sql)
            .bind(scope.profile_id())
            .bind(term)
            .fetch_all(&mut *tx)
            .await?;
        let Some((id, name)) = rows.first() else {
            return Ok(Some(clarify(
                &format!("Nama {kind} tidak ditemukan. {GUIDE}"),
                vec![],
            )));
        };
        if rows.len() > 1 && rows[1].1.to_lowercase() == term {
            return Ok(Some(clarify(
                &format!("Nama {kind} sama. Periksa di Kelola Usaha sebelum membuat invoice."),
                vec![],
            )));
        }
        if term.is_empty() || (rows.len() > 1 && name.to_lowercase() != term) {
            let candidates = rows
                .into_iter()
                .map(|(id, name)| {
                    let label = if kind == "pelanggan" {
                        format!("Buat invoice untuk {name}: {}", line.trim())
                    } else {
                        let mut label = format!("Buat invoice untuk {customer}: {qty} x {name}");
                        if discount > 0 {
                            label.push_str(&format!(" diskon {discount}"));
                        }
                        if tax > 0 {
                            label.push_str(&format!(" pajak {tax}%"));
                        }
                        label
                    };
                    Candidate {
                        id,
                        label,
                        meta: None,
                    }
                })
                .collect();
            return Ok(Some(clarify(
                &format!("Pilih {kind} yang dimaksud lalu periksa dan kirim kembali."),
                candidates,
            )));
        }
        ids.push(id.clone());
    }
    let order = Order {
        customer: ids[0].clone(),
        menu: ids[1].clone(),
        qty,
        discount,
        tax,
    };
    let preview = preview(&mut tx, scope, &order, None).await?;
    let draft = persist(tx, scope, msg, preview).await?;
    Ok(Some(Reply::Draft { draft }))
}

async fn preview(
    db: &mut PgConnection,
    scope: &ProfileScope,
    o: &Order,
    note: Option<&str>,
) -> Result<Preview, StoreError> {
    ToolRegistry::load()?.validate_call(
        ACTION,
        &json!({"customer_id":o.customer,"items":[{
        "menu_id":o.menu,"qty":o.qty,"discount_rp_per_item":o.discount
    }],"tax_rate_pct":o.tax}),
    )?;
    let profile = scope.profile_id();
    let (customer,menu,price):(String,String,i64)=sqlx::query_as(
        "SELECT p.name,m.name,m.selling_price_rp FROM partners p JOIN menu_items m USING(profile_id)
        WHERE p.profile_id=$1 AND p.id=$2 AND p.is_active AND p.role IN ('customer','both')
        AND m.id=$3 AND m.is_available FOR SHARE OF p,m")
        .bind(profile).bind(&o.customer).bind(&o.menu).fetch_optional(&mut *db).await?
        .ok_or_else(||invalid("Periksa kembali pelanggan dan menu aktif."))?;
    let subtotal = price
        .checked_mul(o.qty)
        .filter(|n| *n <= MAX_RP && o.discount < price)
        .ok_or_else(|| invalid("Periksa jumlah dan diskon per porsi."))?;
    let discount = o.discount * o.qty;
    let base = subtotal - discount;
    let tax = base * o.tax;
    if tax % 100 != 0 || base + tax / 100 > MAX_RP {
        return Err(invalid("Total harus dalam rupiah bulat dan sesuai batas transaksi.").into());
    }
    let tax = tax / 100;
    let total = base + tax;
    let rows = sqlx::query(include_str!("invoice.sql"))
        .bind(profile)
        .bind(&o.menu)
        .bind(o.qty)
        .fetch_all(&mut *db)
        .await?;
    let mut usage = json!({});
    let mut stock = vec![];
    for row in rows {
        if !row.try_get::<bool, _>("complete")? || !row.try_get::<bool, _>("available")? {
            return Err(
                invalid("Periksa kelengkapan resep, presisi dan ketersediaan stok.").into(),
            );
        }
        let qty: String = row.try_get("qty")?;
        usage[row.try_get::<String, _>("id")?] = json!(qty);
        stock.push(format!(
            "{} {qty} {}",
            row.try_get::<String, _>("name")?,
            row.try_get::<String, _>("base_unit")?
        ));
    }
    if stock.is_empty() {
        return Err(invalid("Resep menu belum lengkap.").into());
    }
    let cash:i64=sqlx::query_scalar("SELECT COALESCE(sum(balance_rp),0)::bigint FROM cash_accounts WHERE profile_id=$1 AND is_active")
        .bind(profile).fetch_one(db).await?;
    let summary = format!(
        "{} × {menu} @ Rp{price} = Rp{subtotal}. Diskon Rp{discount}, pajak {}% Rp{tax}. Belum dibayar Rp{total}. Kas tetap. Stok berkurang setelah terbit: {}.",
        o.qty,
        o.tax,
        stock.join(", ")
    );
    let payload = json!({"order":o,"customer_name":customer,"menu_name":menu,"price":price,
        "quantity":o.qty,"unit":"porsi","subtotal":subtotal,"discount":discount,"tax":tax,
        "amount_rp":total,"usage":usage,"note":note});
    let impact = DraftImpact {
        cash_before_rp: cash,
        cash_after_rp: cash,
        stock_before_base: None,
        stock_after_base: None,
        stock_unit: None,
        active_hpp_rp: None,
        simulated_hpp_rp: None,
        active_food_cost_pct: None,
        simulated_food_cost_pct: None,
        requires_separate_hpp_approval: false,
    };
    let steps = [
        ("read_partners", "Pelanggan aktif", "Mitra"),
        (
            "read_recipes_menus",
            "Harga dan kebutuhan bahan",
            "Menu dan resep",
        ),
        (
            ACTION,
            "Total setelah diskon dan pajak",
            "Kalkulator invoice server",
        ),
    ]
    .into_iter()
    .map(|(tool, label, source)| ToolStep {
        tool: tool.into(),
        label: label.into(),
        source: source.into(),
        status: ToolStepStatus::Done,
    })
    .collect();
    Ok(Preview {
        action: ACTION,
        title: format!("Invoice untuk {customer}"),
        summary,
        amount_rp: total,
        impact,
        payload,
        steps,
    })
}

fn order(open: &OpenDraft) -> Result<Order, ApiError> {
    serde_json::from_value(open.payload["order"].clone())
        .map_err(|_| invalid("Draft invoice tidak valid."))
}

pub(super) async fn revise(
    mut open: Box<OpenDraft>,
    scope: &ProfileScope,
    patch: &Patch,
) -> Result<Outcome, StoreError> {
    let mut o = order(&open)?;
    if patch.amount_rp.is_some() || (patch.quantity.is_none() && patch.note.is_none()) {
        return Err(invalid("Ubah jumlah porsi atau catatan. Total dihitung oleh server.").into());
    }
    if let Some(n) = patch.quantity {
        if n.fract() != 0. || !(1.0..=10000.0).contains(&n) {
            return Err(invalid("Jumlah harus 1 sampai 10.000 porsi utuh.").into());
        }
        o.qty = n as i64;
    }
    let note = patch
        .note
        .clone()
        .or_else(|| open.payload["note"].as_str().map(str::to_owned));
    let p = preview(open.connection(), scope, &o, note.as_deref()).await?;
    let mut plan = open.plan(DraftStatus::AwaitingApproval, p.title);
    plan.version += 1;
    plan.quantity = Some(o.qty as f64);
    plan.amount_rp = p.amount_rp;
    plan.payload = p.payload;
    plan.impact = p.impact;
    plan.summary = p.summary;
    open.revise(Revision {
        summary: &plan.summary,
        payload: &plan.payload,
        impact: &plan.impact,
        lifetime_minutes: DRAFT_MINUTES,
        result: json!(plan),
    })
    .await
}

/// Run under the same ownership, version, expiry and replay checks as all other decisions.
pub async fn approve(
    mut open: Box<OpenDraft>,
    scope: &ProfileScope,
) -> Result<Outcome, StoreError> {
    let o = order(&open)?;
    let note = open.payload["note"].as_str().map(str::to_owned);
    let p = preview(open.connection(), scope, &o, note.as_deref()).await?;
    if open.action != ACTION || p.payload != open.payload || p.summary != open.summary {
        return Err(ApiError::new(
            ErrorCode::ConflictVersion,
            "Data invoice berubah. Tinjau ulang sebelum menerbitkan.",
        )
        .into());
    }
    let plan = open.plan(DraftStatus::Approved, p.title);
    let db = open.connection();
    let profile = scope.profile_id();
    let id:String=sqlx::query_scalar("INSERT INTO invoices(id,profile_id,invoice_number,customer_id,status,issue_date,
        subtotal_rp,discount_total_rp,tax_name,tax_rate_pct,tax_base_rp,tax_amount_rp,total_rp,source_channel,notes)
        VALUES(gen_random_uuid()::text,$1,'INV-'||$2,$3,'draft',(now() AT TIME ZONE 'Asia/Jakarta')::date,
        $4,$5,CASE WHEN $6::bigint>0 THEN 'Pajak' END,$6::bigint,$4-$5,$7,$8,'ai',$9) RETURNING id")
        .bind(profile).bind(&plan.id).bind(&o.customer).bind(p.payload["subtotal"].as_i64()).bind(p.payload["discount"].as_i64())
        .bind(o.tax).bind(p.payload["tax"].as_i64()).bind(p.amount_rp).bind(note).fetch_one(&mut *db).await?;
    sqlx::query("INSERT INTO invoice_lines(id,profile_id,invoice_id,menu_item_id,item_name_snapshot,qty,unit_price_rp,
        line_subtotal_rp,discount_source,discount_amount_rp,line_total_rp) VALUES(gen_random_uuid()::text,$1,$2,$3,$4,
        $5::bigint,$6,$7,CASE WHEN $8::bigint>0 THEN 'manual' ELSE 'none' END,$8,$7-$8)")
        .bind(profile).bind(&id).bind(&o.menu).bind(p.payload["menu_name"].as_str()).bind(o.qty)
        .bind(p.payload["price"].as_i64()).bind(p.payload["subtotal"].as_i64()).bind(p.payload["discount"].as_i64()).execute(&mut *db).await?;
    sqlx::query("SELECT apply_invoice_stock($1,$2,'issue',(SELECT jsonb_object_agg(key,value::numeric) FROM jsonb_each_text($3)))")
        .bind(profile).bind(&id).bind(&p.payload["usage"]).execute(db).await?;
    open.approve(json!({"draft":plan,"invoice_id":id,"status":"unpaid"}))
        .await
}
