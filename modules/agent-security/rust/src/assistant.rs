//! Runs one chat message: load the profile's records, ask the model, and store a draft.
//! Cash and stock change only later, through an approval in [`crate::store`].
use crate::{
    agent::{
        CashAccount, Catalog, Choice, Conversation, Ingredient, Model, Partner, Plan, Purchase,
        Reply, ensure_contract, interpret, tools,
    },
    auth::ProfileScope,
    draft::{
        DraftImpact, DraftPlan, DraftStatus, ToolStep, ToolStepStatus, preview_purchase_impact,
    },
    error::{ApiError, ErrorCode},
    guard::{RateLimiter, ensure_no_sensitive_cloud_data, has_unsafe_chars, validate_prompt},
    store::{Decision, Operation, Outcome, Request, Revision, StoreError, begin, valid_key},
    utterance::{MAX_RP, Unit},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{PgConnection, PgPool, Row, types::Json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

mod business;
pub mod invoice;
mod lookup;
const ACTION: &str = "prepare_purchase_draft";
const CREATE: &str = "agent_draft.create";
const DRAFT_MINUTES: i32 = 15;
const IDLE: Duration = Duration::from_secs(30 * 60);
const MAX_CONVERSATIONS: usize = 1_000;

#[derive(Debug, Clone, Copy)]
pub struct Message<'a> {
    pub prompt: &'a str,
    pub idempotency_key: &'a str,
    pub request_id: &'a str,
}

type Shared = Arc<tokio::sync::Mutex<Conversation>>;

/// Keep one instance in the application state. Context lives in memory, holds the messages of
/// one signed-in owner, and disappears after 30 idle minutes or a restart.
pub struct Assistant<M> {
    model: M,
    limiter: RateLimiter,
    conversations: Mutex<HashMap<(String, String), (Instant, Shared)>>,
}

impl<M: Model> Assistant<M> {
    pub fn new(model: M) -> Self {
        Self {
            model,
            limiter: RateLimiter::new(20, Duration::from_secs(60)),
            conversations: Mutex::default(),
        }
    }

    pub async fn respond(
        &self,
        pool: &PgPool,
        scope: &ProfileScope,
        message: Message<'_>,
    ) -> Result<Reply, StoreError> {
        let message = Message {
            prompt: validate_prompt(message.prompt)?,
            idempotency_key: valid_key(message.idempotency_key)?,
            ..message
        };
        let prompt = message.prompt;
        ensure_no_sensitive_cloud_data(prompt)?;
        self.limiter.check(scope.user_id())?;

        let conversation = self.conversation(scope)?;
        // Messages of one owner are answered in order.
        let mut saved = conversation.lock().await;
        // A retry of a stored draft needs no second model call. Dropping the transaction
        // releases the key, because the draft is stored in its own short transaction.
        if let Some(draft) = claim(&mut *pool.begin().await?, scope, &message).await? {
            return Ok(Reply::Draft { draft });
        }
        if let Some(reply) = invoice::respond(pool, scope, &message).await? {
            saved.settle();
            return Ok(reply);
        }
        if let Some(reply) = lookup::respond(pool, scope, prompt).await? {
            return Ok(reply);
        }
        let catalog = load_catalog(pool, scope).await?;
        if let Some(reply) = business::respond(&self.model, pool, scope, &catalog, &message).await?
        {
            // Do not put simulation amounts or expense data into purchase slots.
            saved.settle();
            return Ok(reply);
        }
        // A failed message leaves the context unchanged, so it can be sent again.
        let mut next = saved.clone();
        let messages = next.listen(prompt, &catalog);
        let answer = self.model.chat(messages, tools()).await;
        let choice: Choice = match answer.and_then(|message| interpret(&message)) {
            Ok(choice) => choice,
            Err(error) => next.without_model().ok_or(error)?,
        };
        let reply = match next.decide(choice, &catalog) {
            Plan::Reply(reply) => reply,
            Plan::Purchase(purchase) => Reply::Draft {
                draft: store_draft(pool, scope, &purchase, &message).await?,
            },
        };
        *saved = next;
        Ok(reply)
    }

    /// Call after approval or cancellation, see [`Conversation::settle`].
    pub async fn settle(&self, scope: &ProfileScope) {
        let conversation = self
            .conversations
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key(scope))
            .map(|(_, shared)| shared.clone());
        if let Some(conversation) = conversation {
            conversation.lock().await.settle();
        }
    }

    /// Starts a new conversation for this owner.
    pub fn forget(&self, scope: &ProfileScope) {
        self.conversations
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&key(scope));
    }

    fn conversation(&self, scope: &ProfileScope) -> Result<Shared, ApiError> {
        let now = Instant::now();
        let mut all = self.conversations.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|_, (used, _)| now.duration_since(*used) < IDLE);
        let key = key(scope);
        if all.len() >= MAX_CONVERSATIONS && !all.contains_key(&key) {
            return Err(ApiError::new(
                ErrorCode::RateLimited,
                "Asisten sedang sibuk. Coba beberapa saat lagi.",
            ));
        }
        let entry = all.entry(key).or_insert_with(|| (now, Shared::default()));
        entry.0 = now;
        Ok(entry.1.clone())
    }
}

fn key(scope: &ProfileScope) -> (String, String) {
    (scope.profile_id().into(), scope.user_id().into())
}

async fn load_catalog(pool: &PgPool, scope: &ProfileScope) -> Result<Catalog, StoreError> {
    let profile = scope.profile_id();
    let ingredients = sqlx::query_as::<_, (String, String, String, i64, i64)>(
        "SELECT id, name, base_unit, stock_base::bigint, minimum_base::bigint FROM ingredients
         WHERE profile_id = $1 AND is_active ORDER BY name",
    )
    .bind(profile)
    .fetch_all(pool)
    .await?;
    let partners = sqlx::query_as::<_, (String, String, bool)>(
        "SELECT id, name, role <> 'customer' FROM partners WHERE profile_id = $1 AND is_active",
    )
    .bind(profile)
    .fetch_all(pool)
    .await?;
    let cash = sqlx::query_as::<_, (String, String, bool)>(
        "SELECT id, name, account_type = 'cash' FROM cash_accounts
         WHERE profile_id = $1 AND is_active ORDER BY name",
    )
    .bind(profile)
    .fetch_all(pool)
    .await?;
    Ok(Catalog {
        ingredients: ingredients
            .into_iter()
            .map(
                |(id, name, base_unit, stock_base, minimum_base)| Ingredient {
                    id,
                    name,
                    base_unit,
                    stock_base,
                    minimum_base,
                },
            )
            .collect(),
        partners: partners
            .into_iter()
            .map(|(id, name, is_supplier)| Partner {
                id,
                name,
                is_supplier,
            })
            .collect(),
        cash: cash
            .into_iter()
            .map(|(id, name, is_cash)| CashAccount { id, name, is_cash })
            .collect(),
    })
}

/// Returns the draft already stored for this key. The same key with other text is rejected.
async fn claim(
    db: &mut PgConnection,
    scope: &ProfileScope,
    message: &Message<'_>,
) -> Result<Option<Box<DraftPlan>>, StoreError> {
    let stored: Option<Json<Box<DraftPlan>>> = sqlx::query_scalar(
        "SELECT response_body FROM claim_api_request($1, $2, $3, 'agent_plans', $4)",
    )
    .bind(scope.profile_id())
    .bind(CREATE)
    .bind(message.idempotency_key)
    .bind(json!({ "prompt": message.prompt }))
    .fetch_optional(db)
    .await?;
    Ok(stored.map(|draft| draft.0))
}

/// Computes the impact from balances read after the model answered, then stores the draft.
async fn store_draft(
    pool: &PgPool,
    scope: &ProfileScope,
    purchase: &Purchase,
    message: &Message<'_>,
) -> Result<Box<DraftPlan>, StoreError> {
    let mut tx = pool.begin().await?;
    if let Some(draft) = claim(&mut tx, scope, message).await? {
        return Ok(draft);
    }
    let (impact, payload) = prepare(&mut tx, scope, purchase, &[]).await?;
    let summary = purchase.summary();
    let steps: Vec<ToolStep> = [
        (
            "read_ingredients_stock",
            "Bahan dan stok diperiksa",
            "ingredients",
        ),
        (ACTION, "Dampak kas dan stok dihitung", "cash_accounts"),
    ]
    .map(|(tool, label, source)| ToolStep {
        tool: tool.into(),
        label: label.into(),
        source: source.into(),
        status: ToolStepStatus::Done,
    })
    .into();
    persist(
        tx,
        scope,
        message,
        Preview {
            action: ACTION,
            title: format!("Pembelian {}", purchase.ingredient),
            summary,
            amount_rp: purchase.total_rp,
            impact,
            payload,
            steps,
        },
    )
    .await
}

struct Preview {
    action: &'static str,
    title: String,
    summary: String,
    amount_rp: i64,
    impact: DraftImpact,
    payload: Value,
    steps: Vec<ToolStep>,
}

async fn persist(
    mut tx: sqlx::Transaction<'_, sqlx::Postgres>,
    scope: &ProfileScope,
    message: &Message<'_>,
    preview: Preview,
) -> Result<Box<DraftPlan>, StoreError> {
    let Preview {
        action,
        title,
        summary,
        amount_rp,
        impact,
        payload,
        steps,
    } = preview;
    let id: String = sqlx::query_scalar(
        "INSERT INTO agent_plans (id, profile_id, action, summary, payload_json, impact_json,
             steps_json, status, expires_at)
         VALUES (gen_random_uuid()::text, $1, $2, $3, $4, $5, $6, 'awaiting_approval',
             clock_timestamp() + make_interval(mins => $7))
         RETURNING id",
    )
    .bind(scope.profile_id())
    .bind(action)
    .bind(&summary)
    .bind(&payload)
    .bind(Json(&impact))
    .bind(Json(&steps))
    .bind(DRAFT_MINUTES)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO audit_logs (id, profile_id, actor_user_id, source_channel, action,
             entity_type, entity_id, plan_version, after_json, outcome, trace_id)
         VALUES (gen_random_uuid()::text, $1, $2, 'ai', $6, 'agent_plan', $3,
             1, $4, 'success', $5)",
    )
    .bind(scope.profile_id())
    .bind(scope.user_id())
    .bind(&id)
    .bind(&payload)
    .bind(message.request_id)
    .bind(CREATE)
    .execute(&mut *tx)
    .await?;
    let draft = Box::new(DraftPlan {
        id,
        profile_id: scope.profile_id().into(),
        version: 1,
        status: DraftStatus::AwaitingApproval,
        action: action.into(),
        title,
        summary,
        quantity: payload["quantity"].as_f64(),
        unit: payload["unit"].as_str().map(Into::into),
        amount_rp,
        impact,
        steps,
        payload,
    });
    sqlx::query("SELECT complete_api_request($1, $2, $3, 200, $4)")
        .bind(scope.profile_id())
        .bind(CREATE)
        .bind(message.idempotency_key)
        .bind(Json(&draft))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(draft)
}

/// Computes the impact from current balances. `kept` holds payload fields that stay as stored.
async fn prepare(
    db: &mut PgConnection,
    scope: &ProfileScope,
    purchase: &Purchase,
    kept: &[(&str, &Value)],
) -> Result<(DraftImpact, Value), StoreError> {
    let row = sqlx::query(
        "SELECT c.balance_rp, i.stock_base::bigint AS stock,
                (i.base_unit_price_rp * 10000)::bigint AS price, i.base_unit,
                to_char((now() AT TIME ZONE 'Asia/Jakarta')::date - $4, 'YYYY-MM-DD') AS day
         FROM cash_accounts c JOIN ingredients i ON i.profile_id = c.profile_id
         WHERE c.profile_id = $1 AND c.id = $2 AND i.id = $3 AND c.is_active AND i.is_active",
    )
    .bind(scope.profile_id())
    .bind(&purchase.cash_id)
    .bind(&purchase.ingredient_id)
    .bind(purchase.days_ago)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| {
        ApiError::new(
            ErrorCode::NotFound,
            "Bahan atau tempat kas tidak ditemukan.",
        )
    })?;
    let price: i64 = row.try_get("price")?;
    let preview = preview_purchase_impact(
        row.try_get("balance_rp")?,
        row.try_get("stock")?,
        purchase.quantity_base,
        purchase.total_rp,
        u128::from(price.unsigned_abs()),
        Some(row.try_get("base_unit")?),
    )?;
    // Limits of NUMERIC(14,3) stock and NUMERIC(14,4) prices.
    if !(1..100_000_000_000_000).contains(&preview.simulated_unit_price_scaled)
        || preview.impact.stock_after_base >= Some(100_000_000_000)
    {
        return Err(invalid("Jumlah atau harga berada di luar batas pencatatan.").into());
    }
    let impact = preview.impact;
    if impact.cash_after_rp < 0 {
        return Err(ApiError::new(
            ErrorCode::InsufficientBalance,
            format!(
                "Saldo {} tidak mencukupi untuk pembelian ini.",
                purchase.cash
            ),
        )
        .into());
    }

    let mut payload: Value = purchase.arguments(row.try_get("day")?);
    for (field, value) in kept {
        payload[*field] = (*value).clone();
    }
    ensure_contract(&payload)?;
    payload["qty_base"] = json!(purchase.quantity_base);
    Ok((impact, payload))
}

fn invalid(message: &str) -> ApiError {
    ApiError::new(ErrorCode::InvalidInput, message)
}

/// Fields the user can change in the preview. Any other field is rejected.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Patch {
    /// In the unit of the draft.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quantity: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount_rp: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// Replaces the preview with new amounts and current balances. Cash and stock do not change.
/// `Outcome::data.result` holds the new [`DraftPlan`].
pub async fn revise(
    pool: &PgPool,
    scope: &ProfileScope,
    request: Request<'_>,
    patch: &Patch,
) -> Result<Outcome, StoreError> {
    if let Some(note) = &patch.note
        && (note.chars().count() > 200 || has_unsafe_chars(note))
    {
        return Err(invalid("Catatan maksimal 200 karakter.").into());
    }
    let mut open = match begin(pool, scope, Operation::Revise(&json!(patch)), request).await? {
        Decision::Replay(outcome) => return Ok(outcome),
        Decision::Open(open) => open,
    };
    if open.action == invoice::ACTION {
        return invoice::revise(open, scope, patch).await;
    }
    if open.action == business::EXPENSE {
        let mut plan = open.plan(
            DraftStatus::AwaitingApproval,
            open.payload["title"].as_str().unwrap_or_default().into(),
        );
        if patch.quantity.is_some() || (patch.amount_rp.is_none() && patch.note.is_none()) {
            return Err(invalid("Ubah nominal atau catatan biaya.").into());
        }
        if let Some(note) = &patch.note {
            plan.payload["note"] = json!(note);
        }
        if let Some(amount) = patch.amount_rp {
            plan.payload["amount_rp"] = json!(amount);
            plan.amount_rp = amount;
        }
        let (impact, summary) =
            business::expense_preview(open.connection(), scope, &plan.payload).await?;
        plan.impact = impact;
        plan.summary = summary;
        plan.version += 1;
        return open
            .revise(Revision {
                summary: &plan.summary,
                payload: &plan.payload,
                impact: &plan.impact,
                lifetime_minutes: DRAFT_MINUTES,
                result: json!(plan),
            })
            .await;
    }
    let stored = open.payload.clone();
    let text = |field: &str| stored[field].as_str().unwrap_or_default();
    let unit = Unit::parse(text("unit"))
        .filter(|_| open.action == ACTION)
        .ok_or_else(|| invalid("Draft ini tidak dapat diubah."))?;
    let milli = patch
        .quantity
        .or(stored["quantity"].as_f64())
        .unwrap_or(0.0)
        * 1_000.0;
    let quantity = (milli.round() as i64, (milli - milli.round()).abs() < 1e-4);
    let quantity_base = Some(quantity.0)
        .filter(|n| quantity.1 && *n > 0)
        .and_then(|n| unit.to_base(n))
        .ok_or_else(|| invalid("Jumlah harus lebih dari nol dan sesuai satuan terkecil bahan."))?;
    let total_rp = patch
        .amount_rp
        .or(stored["total_price_rp"].as_i64())
        .filter(|n| (1..=MAX_RP).contains(n))
        .ok_or_else(|| invalid("Nominal tidak valid."))?;
    let (ingredient, cash): (String, String) = sqlx::query_as(
        "SELECT i.name, c.name FROM ingredients i JOIN cash_accounts c USING (profile_id)
         WHERE profile_id = $1 AND i.id = $2 AND c.id = $3",
    )
    .bind(scope.profile_id())
    .bind(text("ingredient_id"))
    .bind(text("cash_account"))
    .fetch_one(open.connection())
    .await?;
    let purchase = Purchase {
        ingredient_id: text("ingredient_id").into(),
        ingredient,
        quantity_milli: quantity.0,
        unit,
        quantity_base,
        total_rp,
        cash_id: text("cash_account").into(),
        cash,
        supplier_id: stored["supplier_id"].as_str().map(Into::into),
        days_ago: 0,
    };
    let note = match patch.note.as_deref().map(str::trim) {
        Some(note) => json!(note),
        None => stored["note"].clone(),
    };
    let mut kept = vec![("transaction_date", &stored["transaction_date"])];
    if note.as_str().is_some_and(|n| !n.is_empty()) {
        kept.push(("note", &note));
    }
    let (impact, payload) = prepare(open.connection(), scope, &purchase, &kept).await?;
    let mut plan = open.plan(
        DraftStatus::AwaitingApproval,
        format!("Pembelian {}", purchase.ingredient),
    );
    plan.version += 1;
    plan.summary = purchase.summary();
    plan.quantity = payload["quantity"].as_f64();
    plan.amount_rp = total_rp;
    plan.impact = impact;
    plan.payload = payload;
    open.revise(Revision {
        summary: &plan.summary,
        payload: &plan.payload,
        impact: &plan.impact,
        lifetime_minutes: DRAFT_MINUTES,
        result: json!(plan),
    })
    .await
}
