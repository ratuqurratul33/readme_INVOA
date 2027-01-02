use super::*;
use crate::{
    tools::ToolRegistry,
    utterance::{Value as Field, mask},
};
use invoa_hpp_calculator::{
    MenuHppRequest, SimulateHppToolInput, apply_tool_input, calculate_menu_hpp,
};

pub(super) const EXPENSE: &str = "prepare_expense_draft";
const HPP: &str = "simulate_hpp_food_cost";

fn ask(question: &str) -> Reply {
    Reply::Clarify {
        question: question.into(),
        candidates: vec![],
    }
}

// The provider selects intent only. No ids, monetary values or model-generated SQL.
async fn selected(model: &impl Model, masked: &str, expected: &str) -> bool {
    let tool = |name: &str, description: &str| {
        json!({
            "type":"function",
            "function":{
                "name":name, "description":description,
                "parameters":{"type":"object","properties":{},"additionalProperties":false}
            }
        })
    };
    let tools = json!([
        tool(HPP, "Simulasi HPP menu"),
        tool(EXPENSE, "Siapkan biaya operasional untuk ditinjau")
    ]);
    let messages = vec![
        json!({"role":"system","content":"Pilih satu tool sesuai maksud pengguna. MENU_1, KAS_1 dan NOMINAL_1 adalah referensi valid yang sudah diperiksa server. Panggil dengan {}. Jika hanya contoh atau dibatalkan jangan panggil tool."}),
        json!({"role":"user","content":masked}),
    ];
    let Ok(reply) = model.chat(messages, tools).await else {
        return true;
    }; // Local validation still gates explicit commands.

    let Some([call]) = reply["tool_calls"].as_array().map(Vec::as_slice) else {
        return false;
    };
    let f = &call["function"];
    #[cfg(feature = "llm")]
    if f["name"] == expected {
        tracing::info!(tool = expected, "Model selected business tool");
    }
    f["name"] == expected
        && (f["arguments"] == json!({})
            || f["arguments"]
                .as_str()
                .is_some_and(|a| serde_json::from_str::<Value>(a).ok() == Some(json!({}))))
}

pub(super) async fn respond(
    model: &impl Model,
    pool: &PgPool,
    scope: &ProfileScope,
    catalog: &Catalog,
    msg: &Message<'_>,
) -> Result<Option<Reply>, StoreError> {
    let text = msg.prompt.to_lowercase();
    let words: Vec<_> = text.split(|c: char| !c.is_alphanumeric()).collect();
    let has = |choices: &[&str]| choices.iter().any(|w| words.contains(w));
    let hpp = has(&["hpp"]) || text.contains("food cost");
    let expense = has(&[
        "pengeluaran",
        "biaya",
        "beban",
        "listrik",
        "ongkir",
        "sewa",
        "internet",
        "parkir",
    ]) && has(&["catat", "catatkan", "bayar", "mencatat", "keluar"]);
    if !hpp && !expense {
        return Ok(None);
    }
    if hpp && has(&["apa", "arti", "pengertian"]) && !has(&["berapa", "simulasi", "hitung"]) {
        return Ok(None);
    }
    if (hpp && expense)
        || has(&[
            "jangan",
            "batal",
            "contoh",
            "tidak",
            "gak",
            "bukan",
            "besok",
            "minus",
            "atau",
            "plus",
            "tambah",
            "beli",
            "pembelian",
        ])
        || text.contains(['+', '-'])
    {
        return Ok(Some(ask(
            "Sebutkan satu simulasi menu atau satu biaya operasional. Belum ada perubahan.",
        )));
    }
    if hpp {
        return simulate(model, pool, scope, catalog, &text).await.map(Some);
    }
    let help = || {
        Some(ask(
            "Sebutkan satu biaya, jumlah dan sumber kas, misalnya catat biaya listrik 50rb dari Kas Utama.",
        ))
    };
    if text.contains('?')
        || has(&[
            "simulasi",
            "coba",
            "rencana",
            "besok",
            "tak",
            "nggak",
            "ga",
            "gak",
            "ngga",
            "misal",
            "andaikan",
            "kalo",
            "seandainya",
            "pemasukan",
            "pendapatan",
            "transfer",
        ])
        || has(&[
            "berapa", "cara", "apakah", "kalau", "jika", "misalnya", "dan", "belum", "mau",
            "utang", "invoice",
        ])
    {
        return Ok(help());
    }
    let mut slots = vec![];
    let masked = mask(&text, 1, &catalog.names(), &mut slots);
    let (mut amount, mut account, mut days) = (None, None, None);
    let mut title = masked.clone();
    for slot in slots {
        title = title.replacen(&format!("[{}]", slot.reference), " ", 1);
        match slot.value {
            Field::Money(n) if amount.is_none() && (1..=MAX_RP).contains(&n) => amount = Some(n),
            Field::Cash(ids) if account.is_none() && ids.len() == 1 => {
                account = ids.into_iter().next()
            }
            Field::Date(d) if days.is_none() => days = Some(d),
            _ => return Ok(help()),
        }
    }
    let Some(amount) = amount else {
        return Ok(help());
    };
    let cash = match account {
        Some(id) => id,
        None if catalog.cash.len() == 1
            && !has(&[
                "dari", "pakai", "lewat", "via", "rekening", "bank", "kas", "saldo",
            ]) =>
        {
            catalog.cash[0].id.clone()
        }
        _ => return Ok(help()),
    };
    let title = title
        .split_whitespace()
        .filter(|w| {
            !matches!(
                *w,
                "tolong"
                    | "catat"
                    | "catatkan"
                    | "pengeluaran"
                    | "biaya"
                    | "operasional"
                    | "bayar"
                    | "beban"
                    | "untuk"
                    | "sebesar"
                    | "dari"
                    | "pakai"
                    | "lewat"
                    | "sejumlah"
                    | "rp"
                    | "mencatat"
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    if title.is_empty()
        || !title.contains(char::is_alphabetic)
        || title.contains(['[', ']'])
        || title.chars().count() > 100
        || title.contains(|c: char| c.is_ascii_digit())
        || title.split_whitespace().any(|w| {
            matches!(
                w,
                "kas" | "bank" | "rekening" | "tunai" | "kemarin" | "tanggal"
            )
        })
        || !selected(model, &masked, EXPENSE).await
    {
        return Ok(help());
    }
    let mut tx = pool.begin().await?;
    if let Some(draft) = claim(&mut tx, scope, msg).await? {
        return Ok(Some(Reply::Draft { draft }));
    }
    let date: String =
        sqlx::query_scalar("SELECT ((now() AT TIME ZONE 'Asia/Jakarta')::date - $1::int)::text")
            .bind(days.unwrap_or(0))
            .fetch_one(&mut *tx)
            .await?;
    let payload =
        json!({"title":title,"cash_account":cash,"transaction_date":date,"amount_rp":amount});
    let (impact, summary) = expense_preview(&mut tx, scope, &payload).await?;
    let steps = vec![ToolStep {
        tool: EXPENSE.into(),
        label: "Saldo kas diperiksa".into(),
        source: "cash_accounts".into(),
        status: ToolStepStatus::Done,
    }];
    let draft = persist(
        tx,
        scope,
        msg,
        Preview {
            action: EXPENSE,
            title,
            summary,
            amount_rp: amount,
            impact,
            payload,
            steps,
        },
    )
    .await?;
    Ok(Some(Reply::Draft { draft }))
}

pub(super) async fn expense_preview(
    db: &mut PgConnection,
    scope: &ProfileScope,
    p: &Value,
) -> Result<(DraftImpact, String), StoreError> {
    ToolRegistry::load()?.validate_call(EXPENSE, p)?;
    let amount = p["amount_rp"]
        .as_i64()
        .ok_or_else(|| invalid("Nominal harus bulat."))?;
    let (name, before): (String, i64) = sqlx::query_as(
        "SELECT name,balance_rp FROM cash_accounts WHERE profile_id=$1 AND id=$2 AND is_active",
    )
    .bind(scope.profile_id())
    .bind(p["cash_account"].as_str())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| invalid("Kas tidak tersedia."))?;
    if before < amount {
        return Err(ApiError::new(ErrorCode::InsufficientBalance, "Saldo kas tidak cukup.").into());
    }
    let impact = DraftImpact {
        cash_before_rp: before,
        cash_after_rp: before - amount,
        stock_before_base: None,
        stock_after_base: None,
        stock_unit: None,
        active_hpp_rp: None,
        simulated_hpp_rp: None,
        active_food_cost_pct: None,
        simulated_food_cost_pct: None,
        requires_separate_hpp_approval: false,
    };
    Ok((
        impact,
        format!(
            "Biaya {} Rp{amount} dari {name} pada {}",
            p["title"].as_str().unwrap_or_default(),
            p["transaction_date"].as_str().unwrap_or_default()
        ),
    ))
}

async fn simulate(
    model: &impl Model,
    pool: &PgPool,
    scope: &ProfileScope,
    catalog: &Catalog,
    text: &str,
) -> Result<Reply, StoreError> {
    let menus: Vec<(String, String)> =
        sqlx::query_as("SELECT id,name FROM menu_items WHERE profile_id=$1 AND is_available")
            .bind(scope.profile_id())
            .fetch_all(pool)
            .await?;
    let matches: Vec<_> = menus
        .iter()
        .filter(|(_, name)| text.contains(&name.to_lowercase()))
        .collect();
    let [(id, name)] = matches.as_slice() else {
        return Ok(ask(
            "Sebutkan satu nama menu lengkap sesuai daftar Menu & HPP.",
        ));
    };
    let mut slots = vec![];
    let clean = text.replace(&name.to_lowercase(), "menu");
    let masked = mask(&clean, 1, &catalog.names(), &mut slots);
    let mut overrides = vec![];
    let price = match slots.as_slice() {
        [] if !clean.contains(|c: char| c.is_ascii_digit()) => None,
        [ingredient, price]
            if !text.contains("jual") && matches!(price.value, Field::UnitPrice) =>
        {
            let help =
                || ask("Gunakan nama bahan dan harga per satuan, misalnya Gula Pasir Rp17.500/kg.");
            let Field::Ingredient { ids, .. } = &ingredient.value else {
                return Ok(help());
            };
            let [key] = ids.as_slice() else {
                return Ok(help());
            };
            let Some(item) = catalog.ingredients.iter().find(|i| i.id == *key) else {
                return Ok(help());
            };
            let Some((_, suffix)) = clean.split_once(&price.text) else {
                return Ok(help());
            };
            let Some(unit) = suffix
                .trim()
                .strip_prefix('/')
                .and_then(|u| Unit::parse(u.trim().trim_end_matches('?')))
            else {
                return Ok(help());
            };
            let (base, scale) = unit.base();
            let raw = price.text.trim_start_matches("rp").trim();
            let Some((milli, _)) = crate::utterance::decimal(raw) else {
                return Ok(help());
            };
            if item.base_unit != base || milli <= 0 || raw.is_empty() {
                return Ok(help());
            }
            overrides.push(invoa_hpp_calculator::SimulatedIngredientPrice {
                ingredient_id: key.clone(),
                unit_price_rp: milli as f64 / 1000.0 / scale as f64,
            });
            None
        }
        [slot] if text.contains("jual") => match slot.value {
            Field::Money(n) if n > 0 && n <= MAX_RP => Some(n),
            _ => return Ok(ask("Berapa harga jual per porsi?")),
        },
        _ => return Ok(ask("Sebutkan satu harga jual untuk simulasi menu.")),
    };
    if !selected(model, &masked, HPP).await {
        return Ok(ask("Menu mana yang ingin dihitung HPP-nya?"));
    }
    let data: Option<Json<MenuHppRequest>> = sqlx::query_scalar(include_str!("menu.sql"))
        .bind(scope.profile_id())
        .bind(id)
        .fetch_optional(pool)
        .await?;
    let Some(Json(request)) = data else {
        return Ok(ask(
            "Lengkapi resep dan aktifkan bahan menu terlebih dahulu.",
        ));
    };
    if overrides
        .iter()
        .any(|ov| !request.ingredients.iter().any(|i| i.id == ov.ingredient_id))
    {
        return Ok(ask("Bahan tersebut tidak ada dalam resep menu."));
    }
    let input = SimulateHppToolInput {
        menu_id: id.clone(),
        simulated_ingredient_prices: overrides,
        simulated_selling_price_rp: price,
        target_food_cost_pct: None,
    };
    let Ok(report) = apply_tool_input(request, &input).and_then(|req| calculate_menu_hpp(&req))
    else {
        return Ok(ask("Periksa komposisi, satuan dan harga menu."));
    };
    let sim = report.simulated;
    Ok(Reply::Answer {
        answer: format!(
            "{}: HPP Rp{} per porsi (aktif Rp{}). Pada harga jual Rp{}, food cost {:.2}% dan margin kotor {:.2}% (food cost saat ini {:.2}%). Simulasi ini tidak mengubah harga.",
            report.menu_name,
            sim.hpp_per_portion_rp,
            report.active.hpp_per_portion_rp,
            sim.selling_price_rp,
            sim.food_cost_pct,
            sim.gross_margin_pct,
            report.active.food_cost_pct
        ),
        sources: vec![
            "menu_items".into(),
            "recipe_lines".into(),
            "ingredients".into(),
        ],
    })
}
