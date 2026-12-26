//! Blocking adapter. The backend supplies the authenticated owner, profile and TLS client.
use crate::*;
#[path = "postgres_csv.rs"]
mod csv;
use postgres::{Client, Transaction};
use serde_json::{Value, json};
type Result<T> = std::result::Result<T, OcrCsvError>;

fn stale() -> OcrCsvError {
    OcrCsvError::new(
        ErrorCode::ConflictVersion,
        "Data berubah. Buat ulang pratinjau.",
    )
}
fn duplicate() -> OcrCsvError {
    OcrCsvError::new(ErrorCode::DuplicateRequest, "Data sudah pernah disimpan.")
}
fn invalid() -> OcrCsvError {
    OcrCsvError::new(
        ErrorCode::NeedsCorrection,
        "Periksa kembali data dan referensi pada pratinjau.",
    )
}
impl From<postgres::Error> for OcrCsvError {
    fn from(e: postgres::Error) -> Self {
        use postgres::error::SqlState;
        match e.code() {
            Some(&SqlState::UNIQUE_VIOLATION) => duplicate(),
            Some(
                &SqlState::FOREIGN_KEY_VIOLATION
                | &SqlState::CHECK_VIOLATION
                | &SqlState::NUMERIC_VALUE_OUT_OF_RANGE,
            ) => invalid(),
            _ => Self::new(
                ErrorCode::StorageUnavailable,
                "Penyimpanan gagal. Coba lagi dengan kunci yang sama.",
            ),
        }
    }
}

pub struct PostgresImportStore<'a> {
    db: &'a mut Client,
    profile: &'a str,
    owner: &'a str,
    cash: &'a str,
}

impl<'a> PostgresImportStore<'a> {
    pub fn new(
        db: &'a mut Client,
        profile: &'a str,
        owner: &'a str,
        default_cash_account: &'a str,
    ) -> Self {
        Self {
            db,
            profile,
            owner,
            cash: default_cash_account,
        }
    }

    pub fn context(&mut self) -> Result<ProfileContext> {
        let mut tx = self
            .db
            .build_transaction()
            .isolation_level(postgres::IsolationLevel::RepeatableRead)
            .read_only(true)
            .start()?;
        if tx
            .query_opt(
                "SELECT id FROM business_profiles WHERE id=$1 AND owner_user_id=$2",
                &[&self.profile, &self.owner],
            )?
            .is_none()
        {
            return Err(OcrCsvError::forbidden_profile());
        }
        let ctx = snapshot(&mut tx, self.profile, self.cash)?;
        tx.commit()?;
        Ok(ctx)
    }

    // Serialize confirmations for one business, including the replay check.
    fn begin(&mut self, channel: &str, key: &str) -> Result<Sink<'_>> {
        let mut tx = self.db.transaction()?;
        let p = self.profile;
        if tx
            .query_opt(
                "SELECT id FROM business_profiles WHERE id=$1 AND owner_user_id=$2 FOR UPDATE",
                &[&p, &self.owner],
            )?
            .is_none()
        {
            return Err(OcrCsvError::forbidden_profile());
        }
        let replay = tx
            .query_opt(
                "SELECT coalesce(after_json, '{}'::jsonb)
             FROM audit_logs
             WHERE profile_id=$1
             AND source_channel=$2
             AND trace_id=$3
             AND outcome='success'
             AND action IN ('confirm_csv_import', 'confirm_ocr_purchase')",
                &[&p, &channel, &key.trim()],
            )?
            .map(|row| row.get::<_, Value>(0));
        let ctx = if replay.is_some() {
            // Authorized retries only need the committed result, even if the account is now inactive.
            ProfileContext::default()
        } else {
            if channel == "csv" {
                tx.query(
                    "SELECT id
                     FROM cash_accounts
                     WHERE profile_id=$1
                     AND is_active
                     ORDER BY id FOR UPDATE",
                    &[&p],
                )?;
            }
            snapshot(&mut tx, p, self.cash)?
        };
        Ok(Sink {
            tx,
            ctx,
            owner: self.owner,
            replay,
        })
    }

    pub fn confirm_purchase(
        &mut self,
        draft: &OcrPurchaseDraft,
        version: u32,
        key: &str,
    ) -> Result<ConfirmOcrResult> {
        let p = self.profile;
        let mut sink = self.begin("ocr", key)?;
        let result = confirm_ocr_purchase(&mut sink, draft, p, version, key)?;
        sink.tx.commit()?;
        Ok(result)
    }
}

struct Sink<'a> {
    tx: Transaction<'a>,
    ctx: ProfileContext,
    owner: &'a str,
    replay: Option<Value>,
}

fn snapshot(tx: &mut Transaction<'_>, p: &str, cash: &str) -> Result<ProfileContext> {
    let mut ctx = ProfileContext {
        profile_id: p.into(),
        default_cash_account_id: cash.into(),
        ..Default::default()
    };
    for r in tx.query(
        "SELECT id,name,balance_rp FROM cash_accounts WHERE profile_id=$1 AND is_active",
        &[&p],
    )? {
        ctx.cash_accounts.push(CashAccountSnapshot {
            id: r.get(0),
            name: r.get(1),
            balance_rp: r.get(2),
        });
    }
    if ctx.find_cash_account(cash).is_none() {
        return Err(invalid());
    }
    for r in tx.query(
        "SELECT id,role,name,phone FROM partners WHERE profile_id=$1 AND is_active",
        &[&p],
    )? {
        let partner = PartnerSnapshot {
            id: r.get(0),
            role: r.get(1),
            name: r.get(2),
            phone: r.get(3),
        };
        if partner.role != "supplier" {
            ctx.existing_customer_names
                .insert(normalize_key(&partner.name));
        }
        ctx.partners.push(partner);
    }
    for r in tx.query(
        "SELECT id, name, category, base_unit, (stock_base*1000)::bigint,
             (base_unit_price_rp*10000)::bigint, (latest_purchase_price_rp*10000)::bigint
         FROM ingredients
         WHERE profile_id=$1
         AND is_active",
        &[&p],
    )? {
        let ingredient = IngredientSnapshot {
            id: r.get(0),
            name: r.get(1),
            category: r.get(2),
            base_unit: parse_unit(r.get(3))?.base_unit(),
            stock_base_scaled: r.get(4),
            base_unit_price_scaled: r.get(5),
            latest_purchase_price_scaled: r.get(6),
        };
        ctx.existing_material_names
            .insert(normalize_key(&ingredient.name));
        ctx.ingredients.push(ingredient);
    }
    csv::load_keys(tx, &mut ctx)?;
    Ok(ctx)
}

impl Sink<'_> {
    fn debit(
        &mut self,
        account: &str,
        amount: i64,
        kind: &str,
        id: &str,
        date: &str,
    ) -> Result<()> {
        let p = &self.ctx.profile_id;
        if self.tx.execute(
            "UPDATE cash_accounts SET balance_rp=balance_rp-$3
             WHERE profile_id=$1
             AND id=$2
             AND is_active
             AND balance_rp >= $3",
            &[p, &account, &amount],
        )? != 1
        {
            return Err(OcrCsvError::new(
                ErrorCode::InsufficientBalance,
                "Saldo kas tidak cukup.",
            ));
        }
        self.tx.execute(
            "INSERT INTO cash_movements(id, profile_id, cash_account_id, direction, amount_rp,
                 source_type, source_id, occurred_at) VALUES(gen_random_uuid()::text, $1, $2, 'out', $3,
                 $4, $5, $6::text::date)",
            &[p,&account,&amount,&kind,&id,&date])?;
        Ok(())
    }
}

impl PurchaseApprovalSink for Sink<'_> {
    fn find_idempotent_purchase(&self, _: &str, _: &str) -> Option<OcrPurchaseDraft> {
        serde_json::from_value(self.replay.as_ref()?["draft"].clone()).ok()
    }
    fn current_cash_balance_rp(&self, _: &str, id: &str) -> Option<i64> {
        self.ctx.find_cash_account(id).map(|a| a.balance_rp)
    }
    fn commit_ocr_purchase(&mut self, d: &OcrPurchaseDraft, key: &str) -> Result<OcrPurchaseDraft> {
        if self.replay.is_some() {
            return Err(duplicate());
        }
        let p = d.profile_id.as_str();
        let receipt = d.receipt_number.as_deref().map(normalize_key);
        if self
            .tx
            .query_opt(
                "SELECT 1 FROM audit_logs WHERE profile_id=$1 AND action='confirm_ocr_purchase'
            AND (after_json->'draft'->>'id'=$2 OR (after_json->>'receipt'=$3 AND after_json->'draft'->>'supplier_id'=$4)) LIMIT 1",
                &[&p, &d.id, &receipt, &d.supplier_id],
            )?
            .is_some()
        {
            return Err(duplicate());
        }
        let supplier = d
            .supplier_id
            .as_deref()
            .and_then(|id| self.ctx.find_supplier(id))
            .ok_or_else(invalid)?
            .id
            .clone();
        let ing = d
            .ingredient_id
            .as_deref()
            .and_then(|id| self.ctx.find_ingredient(id))
            .ok_or_else(invalid)?;
        let impact = d.impact.as_ref().ok_or_else(invalid)?;
        let date = d.receipt_date.as_deref().ok_or_else(invalid)?;
        let qty = d.quantity_base_scaled;
        let price = unit_price_per_base_scaled(d.total_price_rp, qty)?;
        if d.base_unit != ing.base_unit
            || price != d.unit_price_per_base_scaled
            || qty != convert_to_base_scaled(d.quantity_scaled, d.unit, ing.base_unit)?
        {
            return Err(invalid());
        }
        if self
            .tx
            .query_opt(
                "SELECT id
             FROM cash_accounts
             WHERE profile_id=$1
             AND id=$2
             AND balance_rp=$3 FOR UPDATE",
                &[&p, &d.cash_account_id, &impact.cash_before_rp],
            )?
            .is_none()
        {
            return Err(stale());
        }
        let id:String=self.tx.query_one(
            "INSERT INTO purchases(id, profile_id, supplier_id, cash_account_id, purchase_date, total_rp,
                 source_channel, idempotency_key, notes) VALUES(gen_random_uuid()::text, $1, $2, $3,
                 $4::text::date, $5, 'ocr', $6, $7)
             RETURNING id",
            &[&p,&supplier,&d.cash_account_id,&date,&d.total_price_rp,&key,&d.receipt_number])?.get(0);
        if self.tx.execute(
            "UPDATE ingredients SET stock_base=stock_base+$3::bigint/1000.0,
                 latest_purchase_price_rp=$4::bigint/10000.0
             WHERE profile_id=$1
             AND id=$2
             AND stock_base*1000=$5::bigint
             AND base_unit_price_rp*10000=$6::bigint
             AND is_active",
            &[
                &p,
                &ing.id,
                &qty,
                &price,
                &impact.stock_before_base_scaled,
                &impact.active_base_unit_price_scaled,
            ],
        )? != 1
        {
            return Err(stale());
        }
        self.tx.execute(
            "INSERT INTO purchase_lines(id, profile_id, purchase_id, ingredient_id, qty_base,
                 total_price_rp, unit_price_rp) VALUES(gen_random_uuid()::text, $1, $2, $3,
                 $4::bigint/1000.0, $5, $6::bigint/10000.0)",
            &[&p, &id, &ing.id, &qty, &d.total_price_rp, &price],
        )?;
        self.tx.execute(
            "INSERT INTO stock_movements(id, profile_id, ingredient_id, source_type, source_id,
                 qty_delta_base, occurred_at) VALUES(gen_random_uuid()::text, $1, $2, 'purchase', $3,
                 $4::bigint/1000.0, $5::text::date)",
            &[&p,&ing.id,&id,&qty,&date])?;
        self.tx.execute(
            "INSERT INTO ingredient_price_histories(id, profile_id, ingredient_id, price_kind,
                 unit_price_rp, qty_purchased_base, source_channel, source_ref_id, effective_at)
                 VALUES(gen_random_uuid()::text, $1, $2, 'purchase_history', $3::bigint/10000.0,
                 $4::bigint/1000.0, 'ocr', $5, $6::text::date)",
            &[&p, &ing.id, &price, &qty, &id, &date],
        )?;
        self.debit(&d.cash_account_id, d.total_price_rp, "purchase", &id, date)?;
        let mut approved = d.clone();
        approved.status = DraftStatus::Approved;
        self.tx.execute(
            "INSERT INTO ocr_drafts(id, profile_id, raw_extraction_json, corrected_payload_json, status)
                 VALUES($1, $2, $3, $4, 'approved')",
            &[&d.id,&p,&json!(d.raw_extraction),&json!(approved)])?;
        self.tx.execute(
            "INSERT INTO audit_logs(id, profile_id, actor_user_id, source_channel, action, entity_type,
                 entity_id, plan_version, after_json, outcome, trace_id) VALUES(gen_random_uuid()::text,
                 $1, $2, 'ocr', 'confirm_ocr_purchase', 'purchase', $3, $4, $5, 'success', $6)",
            &[&p,&self.owner,&id,&(d.version as i32),&json!({"draft":approved,"receipt":receipt}),&key])?;
        Ok(approved)
    }
}
