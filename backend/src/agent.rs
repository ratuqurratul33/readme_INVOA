//! `/api/agent/drafts`. The agent only prepares drafts. Cash and stock change in `approve`.
use crate::{
    errors::{self, Failure},
    purchase,
    state::AppState,
};
use axum::{
    extract::{rejection::JsonRejection, DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    middleware,
    routing::post,
    Extension, Json, Router,
};
use invoa_agent_security::{
    agent::Reply,
    assistant::{self, Message, Patch},
    auth::{ProfileScope, Session},
    draft::{ensure_balances, DraftStatus},
    error::{ApiError, ErrorCode},
    store::{begin, resolve_scope, Decision, Operation, Outcome, Request, StoreError},
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

/// A client cannot send a profile: unknown fields are rejected.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateDraft {
    prompt: String,
    #[serde(default, rename = "source")]
    _source: Option<Source>,
}

#[derive(Deserialize)]
enum Source {
    #[serde(rename = "AI")]
    Ai,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decide {
    expected_version: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Revise {
    expected_version: u32,
    patch: Patch,
}

/// The caller wraps these routes in `middleware::authenticate`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/agent/drafts", post(create))
        .route("/api/agent/drafts/{id}/revise", post(revise))
        .route("/api/agent/drafts/{id}/approve", post(approve))
        .route("/api/agent/drafts/{id}/cancel", post(cancel))
        .route_layer(middleware::from_fn(crate::middleware::require_key))
        .layer(DefaultBodyLimit::max(8 * 1024))
}

type Body<T> = Result<Json<T>, JsonRejection>;

fn read<T>(id: Uuid, body: Body<T>) -> Result<T, Failure> {
    body.map(|Json(body)| body).map_err(|rejection| {
        errors::failure(
            id,
            rejection.status(),
            "VALIDATION_ERROR",
            "Isi permintaan tidak valid.",
        )
    })
}

/// `require_key` already proved that there is exactly one readable key.
fn key(headers: &HeaderMap) -> &str {
    headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
}

fn success(id: Uuid, data: Value, message: &str) -> Json<Value> {
    Json(json!({
        "success": true, "data": data, "message": message, "request_id": id.to_string()
    }))
}

// Team credentials stay on the shared backend. Only verified Clerk subjects may use them.
fn team_access(model: &str, mode: &str, allowed: &str, subject: &str) -> bool {
    model.trim() != "invoa-team"
        || (subject.starts_with("user_")
            && subject.len() > 5
            && match mode.trim() {
                "clerk" => true,
                "" | "allowlist" => allowed.split(',').any(|id| id.trim() == subject),
                _ => false,
            })
}

#[test]
fn team_access_requires_exact_membership() {
    assert!(team_access("invoa-team", "clerk", "", "user_registered"));
    assert!(!team_access("invoa-team", "clerk", "", ""));
    assert!(!team_access("invoa-team", "clerk", "", "guest"));
    assert!(!team_access("invoa-team", "unknown", "user_1", "user_1"));
    assert!(team_access("frontier", "", "", "user_local"));
    assert!(!team_access("invoa-team", "", "", "user_1"));
    assert!(!team_access("invoa-team", "", "user_12", "user_1"));
    assert!(team_access("invoa-team", "", "user_2, user_1", "user_1"));
}

async fn create(
    State(state): State<AppState>,
    Extension(session): Extension<Session>,
    Extension(id): Extension<Uuid>,
    headers: HeaderMap,
    body: Body<CreateDraft>,
) -> Result<Json<Value>, Failure> {
    if !team_access(
        &std::env::var("AGENT_LLM_MODEL").unwrap_or_default(),
        &std::env::var("AGENT_TEAM_ACCESS").unwrap_or_default(),
        &std::env::var("AGENT_TEAM_CLERK_IDS").unwrap_or_default(),
        &session.sub,
    ) {
        return Err(errors::security(
            id,
            ApiError::new(
                ErrorCode::ForbiddenProfile,
                "Akses AI tim belum diaktifkan.",
            ),
        ));
    }
    let body = read(id, body)?;
    let pool = state.pool.as_ref().ok_or_else(|| errors::pending(id))?;
    let request_id = id.to_string();
    let message = Message {
        prompt: &body.prompt,
        idempotency_key: key(&headers),
        request_id: &request_id,
    };
    let reply = async {
        let scope = resolve_scope(pool, &session).await?;
        state.agent.respond(pool, &scope, message).await
    }
    .await
    .map_err(|error| failure(id, error))?;
    let message = match reply {
        Reply::Draft { .. } => "Draft menunggu persetujuan",
        Reply::Clarify { .. } => "Agent membutuhkan penjelasan",
        Reply::Answer { .. } => "Jawaban agent",
    };
    Ok(success(id, json!(reply), message))
}

/// New amounts give a new version to review. Returns the whole new draft.
async fn revise(
    State(state): State<AppState>,
    Extension(session): Extension<Session>,
    Extension(id): Extension<Uuid>,
    Path(draft): Path<String>,
    headers: HeaderMap,
    body: Body<Revise>,
) -> Result<Json<Value>, Failure> {
    let body = read(id, body)?;
    let pool = state.pool.as_ref().ok_or_else(|| errors::pending(id))?;
    let request_id = id.to_string();
    let outcome = async {
        let scope = resolve_scope(pool, &session).await?;
        let request = request(&draft, body.expected_version, &headers, &request_id)?;
        assistant::revise(pool, &scope, request, &body.patch).await
    }
    .await
    .map_err(|error| failure(id, error))?;
    let data = outcome.data["result"].clone();
    Ok(success(id, data, "Pratinjau baru menunggu persetujuan"))
}

/// Saves the reviewed purchase once. A retry returns the stored result.
async fn approve(
    State(state): State<AppState>,
    Extension(session): Extension<Session>,
    Extension(id): Extension<Uuid>,
    Path(draft): Path<String>,
    headers: HeaderMap,
    body: Body<Decide>,
) -> Result<Json<Value>, Failure> {
    let body = read(id, body)?;
    let pool = state.pool.as_ref().ok_or_else(|| errors::pending(id))?;
    let request_id = id.to_string();
    let outcome = async {
        let scope = resolve_scope(pool, &session).await?;
        let request = request(&draft, body.expected_version, &headers, &request_id)?;
        let outcome = save(pool, &scope, request).await?;
        if !outcome.replayed {
            state.agent.settle(&scope).await;
        }
        Ok(outcome)
    }
    .await
    .map_err(|error| failure(id, error))?;
    let data = outcome.data["result"].clone();
    let message = if data.get("invoice_id").is_some() {
        "Invoice terbit dan belum dibayar"
    } else if data.get("expense_id").is_some() {
        "Biaya operasional tersimpan"
    } else {
        "Pembelian tersimpan"
    };
    Ok(success(id, data, message))
}

/// Closes the draft. Cash and stock stay the same.
async fn cancel(
    State(state): State<AppState>,
    Extension(session): Extension<Session>,
    Extension(id): Extension<Uuid>,
    Path(draft): Path<String>,
    headers: HeaderMap,
    body: Body<Decide>,
) -> Result<Json<Value>, Failure> {
    let body = read(id, body)?;
    let pool = state.pool.as_ref().ok_or_else(|| errors::pending(id))?;
    let request_id = id.to_string();
    let outcome = async {
        let scope = resolve_scope(pool, &session).await?;
        let request = request(&draft, body.expected_version, &headers, &request_id)?;
        let outcome = match begin(pool, &scope, Operation::Cancel, request).await? {
            Decision::Replay(outcome) => outcome,
            Decision::Open(open) => open.cancel().await?,
        };
        if !outcome.replayed {
            state.agent.settle(&scope).await;
        }
        Ok::<_, StoreError>(outcome)
    }
    .await
    .map_err(|error| failure(id, error))?;
    Ok(success(id, outcome.data, "Draft dibatalkan"))
}

fn request<'a>(
    draft_id: &'a str,
    expected_version: u32,
    headers: &'a HeaderMap,
    request_id: &'a str,
) -> Result<Request<'a>, StoreError> {
    // PostgreSQL rejects NUL, which a URL can carry as %00.
    if draft_id.len() > 128 || draft_id.contains(char::is_control) {
        return Err(ApiError::new(ErrorCode::NotFound, "Draft tidak ditemukan.").into());
    }
    Ok(Request {
        draft_id,
        expected_version,
        idempotency_key: key(headers),
        request_id,
    })
}

async fn save(
    pool: &sqlx::PgPool,
    scope: &ProfileScope,
    request: Request<'_>,
) -> Result<Outcome, StoreError> {
    let mut open = match begin(pool, scope, Operation::Approve, request).await? {
        Decision::Replay(outcome) => return Ok(outcome),
        Decision::Open(open) => open,
    };
    let invalid = || ApiError::new(ErrorCode::InvalidInput, "Draft ini tidak dapat disimpan.");
    if open.action == assistant::invoice::ACTION {
        return assistant::invoice::approve(open, scope).await;
    }
    if open.action == "prepare_expense_draft" {
        let plan = open.plan(
            DraftStatus::Approved,
            open.payload["title"]
                .as_str()
                .ok_or_else(invalid)?
                .to_owned(),
        );
        let amount = plan.amount_rp;
        let account = plan.payload["cash_account"].as_str().ok_or_else(invalid)?;
        let date = plan.payload["transaction_date"]
            .as_str()
            .ok_or_else(invalid)?;
        if amount <= 0
            || plan.impact.cash_before_rp.checked_sub(amount) != Some(plan.impact.cash_after_rp)
        {
            return Err(invalid().into());
        }
        let impact = open.impact.clone();
        let db = open.connection();
        // Lock and verify balance before debiting so STALE_DATA and INSUFFICIENT_BALANCE stay distinct.
        let cash_rp: Option<i64> = sqlx::query_scalar(
            "SELECT balance_rp FROM cash_accounts
             WHERE profile_id=$1 AND id=$2 AND is_active FOR UPDATE",
        )
        .bind(scope.profile_id())
        .bind(account)
        .fetch_optional(&mut *db)
        .await?;
        let cash_rp = cash_rp.ok_or_else(|| {
            ApiError::new(
                ErrorCode::ConflictVersion,
                "Tempat kas berubah atau sudah tidak aktif. Tinjau ulang biaya.",
            )
        })?;
        ensure_balances(
            &impact,
            invoa_agent_security::draft::LiveBalances {
                cash_rp,
                stock_base: None,
            },
        )?;
        let changed = sqlx::query(
            "UPDATE cash_accounts SET balance_rp=balance_rp-$3, updated_at=now()
            WHERE profile_id=$1 AND id=$2 AND is_active AND balance_rp=$4 AND balance_rp >= $3",
        )
        .bind(scope.profile_id())
        .bind(account)
        .bind(amount)
        .bind(impact.cash_before_rp)
        .execute(&mut *db)
        .await?;
        if changed.rows_affected() != 1 {
            return Err(ApiError::new(
                ErrorCode::ConflictVersion,
                "Saldo berubah. Tinjau ulang biaya.",
            )
            .into());
        }
        let expense_id:String=sqlx::query_scalar("INSERT INTO expenses(id,profile_id,cash_account_id,title,amount_rp,expense_date,source_channel,notes,idempotency_key)
            VALUES(gen_random_uuid()::text,$1,$2,$3,$4,$5::text::date,'ai',$6,$7) RETURNING id")
            .bind(scope.profile_id()).bind(account).bind(&plan.title).bind(amount).bind(date).bind(plan.payload["note"].as_str()).bind(request.draft_id).fetch_one(&mut *db).await?;
        sqlx::query("INSERT INTO cash_movements(id,profile_id,cash_account_id,direction,amount_rp,source_type,source_id,source_channel,notes,occurred_at)
            VALUES(gen_random_uuid()::text,$1,$2,'out',$3,'expense',$4,'ai',$5,($6::text::date + (now() AT TIME ZONE 'Asia/Jakarta')::time) AT TIME ZONE 'Asia/Jakarta')")
            .bind(scope.profile_id()).bind(account).bind(amount).bind(&expense_id).bind(&plan.title).bind(date).execute(db).await?;
        return open
            .approve(json!({"draft":plan,"expense_id":expense_id}))
            .await;
    }
    if open.action != "prepare_purchase_draft" {
        return Err(invalid().into());
    }
    let payload = open.payload.clone();
    let text = |field: &str| payload[field].as_str().ok_or_else(invalid);
    let number = |field: &str| payload[field].as_i64().ok_or_else(invalid);
    let purchase = purchase::Purchase {
        cash_account_id: text("cash_account")?,
        ingredient_id: text("ingredient_id")?,
        supplier_id: payload["supplier_id"].as_str(),
        date: text("transaction_date")?,
        qty_base: number("qty_base")?,
        total_rp: number("total_price_rp")?,
        source: "ai",
        notes: payload["note"].as_str(),
        idempotency_key: request.draft_id,
    };
    let impact = open.impact.clone();
    let db = open.connection();
    let live = purchase::lock(db, scope, purchase.cash_account_id, purchase.ingredient_id)
        .await?
        .filter(|live| Some(&live.base_unit) == impact.stock_unit.as_ref())
        .ok_or_else(|| {
            ApiError::new(
                ErrorCode::ConflictVersion,
                "Bahan atau tempat kas berubah sejak pratinjau dibuat. Tinjau ulang draft.",
            )
        })?;
    ensure_balances(&impact, live.balances)?;
    let purchase_id = purchase::record(db, scope, &purchase).await?;
    let plan = open.plan(
        DraftStatus::Approved,
        format!("Pembelian {}", live.ingredient),
    );
    open.approve(json!({ "draft": plan, "purchase_id": purchase_id }))
        .await
}

fn failure(id: Uuid, error: StoreError) -> Failure {
    match error {
        StoreError::Rejected(error) => errors::security(id, error),
        StoreError::Database(error) => {
            tracing::error!(%id, %error, "agent database error");
            errors::failure(
                id,
                StatusCode::INTERNAL_SERVER_ERROR,
                "INTERNAL_ERROR",
                "Permintaan gagal diproses.",
            )
        }
    }
}

#[cfg(test)]
#[path = "../../modules/agent-security/rust/tests/common/mod.rs"]
mod common;

/// Requests pass the whole router with real RS256 tokens. The LLM is a local HTTP server.
#[cfg(test)]
mod tests {
    use super::*;
    use axum::{
        body::{to_bytes, Body},
        http::Request,
    };
    use invoa_agent_security::{assistant::Assistant, auth::Verifier, llm::ChatCompletions};
    use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
    use rsa::{
        pkcs8::{EncodePrivateKey, EncodePublicKey, LineEnding},
        PrivateKey,
    };
    use sqlx::PgPool;
    use std::{
        sync::{Arc, LazyLock, Mutex},
        time::{Duration, SystemTime, UNIX_EPOCH},
    };
    use tower::ServiceExt;

    const ORIGIN: &str = "http://localhost:5173";
    const ISSUER: &str = "https://clerk.invoa.test";
    const BUY: &str =
        r#"{"prompt":"Catat pembelian gula 10 kg Rp175.000 dari Kas Utama","source":"AI"}"#;

    static KEYS: LazyLock<(EncodingKey, String)> = LazyLock::new(|| {
        let private = PrivateKey::new(&mut rand::rng(), 2048).unwrap();
        let pem = private.to_pkcs8_pem(LineEnding::LF).unwrap();
        let public = private.to_public_key();
        (
            EncodingKey::from_rsa_pem(pem.as_bytes()).unwrap(),
            public.to_public_key_pem(LineEnding::LF).unwrap(),
        )
    });

    fn token(sub: &str) -> String {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let claims = json!({
            "iss": ISSUER, "sub": sub, "sid": "sess_a", "azp": ORIGIN,
            "nbf": now - 60, "exp": now + 300, "profile_id": "profile_mochi_hipud_demo",
        });
        encode(&Header::new(Algorithm::RS256), &claims, &KEYS.0).unwrap()
    }

    fn app(pool: Option<PgPool>, model: Option<ChatCompletions>) -> Router {
        crate::routes::router(
            vec![ORIGIN.parse().unwrap()],
            AppState {
                agent: Arc::new(Assistant::new(model)),
                pool,
                verifier: Some(Verifier::new(ISSUER, ORIGIN, &KEYS.1).unwrap()),
            },
        )
    }

    async fn send(
        app: &Router,
        token: Option<&str>,
        key: Option<&str>,
        body: &str,
    ) -> (u16, Value) {
        send_to(app, "", token, key, body).await
    }

    async fn send_to(
        app: &Router,
        path: &str,
        token: Option<&str>,
        key: Option<&str>,
        body: &str,
    ) -> (u16, Value) {
        let mut request = Request::post(format!("/api/agent/drafts{path}"))
            .header("content-type", "application/json");
        if let Some(token) = token {
            request = request.header("authorization", format!("Bearer {token}"));
        }
        if let Some(key) = key {
            request = request.header("idempotency-key", key);
        }
        let request = request.body(Body::from(body.to_owned())).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let (status, id) = (
            response.status().as_u16(),
            response.headers()["x-request-id"]
                .to_str()
                .unwrap()
                .to_owned(),
        );
        let bytes = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        let body: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["request_id"], id);
        assert_eq!(body["success"], status == 200);
        (status, body)
    }

    fn code(body: &Value) -> &str {
        body["errors"][0]["code"].as_str().unwrap_or_default()
    }

    #[tokio::test]
    async fn rejects_bad_requests_before_any_data_access() {
        let app = app(None, None);
        let token = token("user_clerkMochi");
        let long = format!(r#"{{"prompt":"{}"}}"#, "a".repeat(9 * 1024));
        for (token, key, body, status, expected) in [
            (None, Some("k"), BUY, 401, "AUTH_INVALID"),
            (Some("palsu"), Some("k"), BUY, 401, "AUTH_INVALID"),
            (Some(token.as_str()), None, BUY, 400, "VALIDATION_ERROR"),
            (Some(&token), Some("k"), "{", 400, "VALIDATION_ERROR"),
            (
                Some(&token),
                Some("k"),
                r#"{"source":"AI"}"#,
                422,
                "VALIDATION_ERROR",
            ),
            (
                Some(&token),
                Some("k"),
                r#"{"prompt":"a","profile_id":"x"}"#,
                422,
                "VALIDATION_ERROR",
            ),
            (
                Some(&token),
                Some("k"),
                r#"{"prompt":"a","source":"manual"}"#,
                422,
                "VALIDATION_ERROR",
            ),
            (Some(&token), Some("k"), &long, 413, "VALIDATION_ERROR"),
            (Some(&token), Some("k"), BUY, 503, "DATA_UNAVAILABLE"),
        ] {
            let (got, reply) = send(&app, token, key, body).await;
            assert_eq!((got, code(&reply)), (status, expected), "{body:.60}");
        }
    }

    /// Answers with the queued assistant messages and records each request.
    async fn provider(replies: Vec<Value>) -> (ChatCompletions, Arc<Mutex<Vec<String>>>) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let (log, queue) = (seen.clone(), Arc::new(Mutex::new(replies.into_iter())));
        let chat = move |body: String| {
            log.lock().unwrap().push(body);
            let reply = queue.lock().unwrap().next();
            async move {
                reply
                    .map(|message| Json(json!({ "choices": [{ "message": message }] })))
                    .ok_or(StatusCode::SERVICE_UNAVAILABLE)
            }
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}/v1", listener.local_addr().unwrap());
        let server = Router::new().route("/v1/chat/completions", post(chat));
        tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
        let timeout = Duration::from_secs(5);
        let client = ChatCompletions::new(&base, "model-a", None, None, timeout).unwrap();
        (client, seen)
    }

    fn buy(arguments: Value) -> Value {
        json!({ "role": "assistant", "content": null, "tool_calls": [{
            "id": "x", "type": "function",
            "function": { "name": "prepare_purchase_draft", "arguments": arguments.to_string() },
        }]})
    }

    async fn totals(pool: &PgPool) -> (i64, i64, i64, i64) {
        sqlx::query_as(
            "SELECT (SELECT balance_rp FROM cash_accounts WHERE id = 'cash_kas_utama'),
                    (SELECT stock_base::bigint FROM ingredients WHERE id = 'ing_gula'),
                    (SELECT count(*) FROM purchases), (SELECT count(*) FROM agent_plans)",
        )
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL"]
    async fn conversation_becomes_one_draft_over_http() {
        let pool = common::database().await;
        let before = totals(&pool).await;
        let (model, seen) = provider(vec![
            buy(json!({ "ingredient": "BAHAN_1", "quantity": "JUMLAH_1" })),
            buy(json!({ "ingredient": "BAHAN_1", "quantity": "JUMLAH_1", "total": "NOMINAL_1" })),
            json!({ "role": "assistant", "content": "Sama-sama." }),
        ])
        .await;
        let app = app(Some(pool.clone()), Some(model));
        let token = token("user_clerkMochi");

        let first = r#"{"prompt":"beli gula 10 kg","source":"AI"}"#;
        let (status, question) = send(&app, Some(&token), Some("k1"), first).await;
        assert_eq!(
            (status, &question["data"]["kind"]),
            (200, &json!("clarify"))
        );

        let second = r#"{"prompt":"175rb dari kas utama","source":"AI"}"#;
        let (status, reply) = send(&app, Some(&token), Some("k2"), second).await;
        assert_eq!(status, 200, "{reply}");
        assert_eq!(reply["data"]["kind"], "draft");
        let draft = &reply["data"]["draft"];
        assert_eq!(draft["status"], "awaiting_approval");
        assert_eq!(draft["amount_rp"], 175_000);
        assert_eq!(draft["impact"]["cash_after_rp"], before.0 - 175_000);

        let (_, replay) = send(&app, Some(&token), Some("k2"), second).await;
        assert_eq!(&replay["data"], &reply["data"]);
        let (status, reused) = send(&app, Some(&token), Some("k2"), first).await;
        assert_eq!((status, code(&reused)), (409, "DUPLICATE_REQUEST"));

        let thanks = r#"{"prompt":"terima kasih"}"#;
        let (_, answer) = send(&app, Some(&token), Some("k3"), thanks).await;
        assert_eq!(answer["data"]["kind"], "answer");
        assert_eq!(
            totals(&pool).await,
            (before.0, before.1, before.2, before.3 + 1)
        );

        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3);
        assert!(seen
            .iter()
            .all(|s| !s.contains("gula") && !s.contains("175")));
    }

    /// Cash, sugar stock in grams, purchases, and cash and stock movements from purchases.
    async fn ledger(pool: &PgPool) -> (i64, i64, i64, i64, i64) {
        sqlx::query_as(
            "SELECT (SELECT balance_rp FROM cash_accounts WHERE id = 'cash_kas_utama'),
                    (SELECT stock_base::bigint FROM ingredients WHERE id = 'ing_gula'),
                    (SELECT count(*) FROM purchases),
                    (SELECT count(*) FROM cash_movements WHERE source_type = 'purchase'),
                    (SELECT count(*) FROM stock_movements WHERE source_type = 'purchase')",
        )
        .fetch_one(pool)
        .await
        .unwrap()
    }

    const UNTOUCHED: (i64, i64, i64, i64, i64) = (1_000_000, 5_000, 0, 0, 0);
    const V1: &str = r#"{"expected_version":1}"#;

    async fn new_draft(app: &Router, token: &str, key: &str) -> String {
        let (status, reply) = send(app, Some(token), Some(key), BUY).await;
        assert_eq!(status, 200, "{reply}");
        reply["data"]["draft"]["id"].as_str().unwrap().to_owned()
    }

    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL"]
    async fn business_tools() {
        let pool = common::database().await;
        let model = if std::env::var_os("INVOA_LIVE_TEST").is_some() {
            let _ = tracing_subscriber::fmt()
                .with_max_level(tracing::Level::INFO)
                .try_init();
            dotenvy::dotenv().ok();
            Some(
                ChatCompletions::from_env()
                    .unwrap()
                    .expect("local provider"),
            )
        } else {
            None
        };
        let app = app(Some(pool.clone()), model);
        let token = token("user_clerkMochi");
        let ask = async |key: &str, prompt: &str| {
            send(
                &app,
                Some(&token),
                Some(key),
                &json!({"prompt":prompt,"source":"AI"}).to_string(),
            )
            .await
            .1
        };
        let hpp = ask(
            "hpp",
            "Simulasi HPP Mochi Original Box kalau harga jual 25rb",
        )
        .await;
        assert!(
            hpp["data"]["answer"]
                .as_str()
                .is_some_and(|s| s.contains("Rp25000") && s.contains("food cost")),
            "{hpp}"
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT selling_price_rp FROM menu_items WHERE id='menu_mochi_original'"
            )
            .fetch_one(&pool)
            .await
            .unwrap(),
            20000
        );
        for (key, prompt) in [
            ("multi", "catat biaya listrik 10rb dan 20rb"),
            ("cancel", "jangan catat biaya listrik 10rb"),
            ("amb", "HPP menu lain"),
        ] {
            assert_eq!(ask(key, prompt).await["data"]["kind"], "clarify");
        }
        let by_cost = ask(
            "hpp2",
            "Simulasi HPP Mochi Original Box jika Gula Pasir Rp17.500/kg",
        )
        .await;
        assert!(
            by_cost["data"]["answer"]
                .as_str()
                .is_some_and(|s| s.contains("Rp6550") && s.contains("Rp6300")),
            "{by_cost}"
        );
        let prompt = "Catat biaya listrik 50rb dari Kas Utama";
        let first = ask("expense", prompt).await;
        let draft = &first["data"]["draft"];
        assert_eq!(draft["amount_rp"], 50000, "{first}");
        assert_eq!(draft["title"], "listrik");
        assert_eq!(ask("expense", prompt).await["data"]["draft"], *draft);
        let id = draft["id"].as_str().unwrap();
        let (status, revised) = send_to(
            &app,
            &format!("/{id}/revise"),
            Some(&token),
            Some("rev"),
            r#"{"expected_version":1,"patch":{"amount_rp":45000}}"#,
        )
        .await;
        assert_eq!(status, 200, "{revised}");
        assert_eq!(ledger(&pool).await, UNTOUCHED);
        let path = format!("/{id}/approve");
        let other = self::token("user_clerkOther");
        assert_ne!(
            send_to(
                &app,
                &path,
                Some(&other),
                Some("wrong-owner"),
                r#"{"expected_version":2}"#
            )
            .await
            .0,
            200
        );
        assert_ne!(
            send_to(&app, &path, Some(&token), Some("old"), V1).await.0,
            200
        );
        let approve = || {
            send_to(
                &app,
                &path,
                Some(&token),
                Some("approve"),
                r#"{"expected_version":2}"#,
            )
        };
        let (a, b) = tokio::join!(approve(), approve());
        assert_eq!(a.0, 200, "{a:?}");
        assert_eq!(a.1["data"], b.1["data"]);
        assert_eq!(a.1["data"]["draft"]["amount_rp"], 45000);
        let after = ledger(&pool).await;
        assert_eq!((after.0, after.1), (955000, 5000));
        assert_eq!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM expenses e JOIN cash_movements c ON c.source_id=e.id WHERE c.source_type='expense' AND c.source_channel='ai' AND e.source_channel='ai' AND c.amount_rp=e.amount_rp AND e.amount_rp=45000").fetch_one(&pool).await.unwrap(),1);
    }

    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL"]
    async fn expense_cancel_and_changed_balance_do_not_post() {
        let pool = common::database().await;
        let app = app(Some(pool.clone()), None);
        let token = token("user_clerkMochi");
        for key in ["cancelled", "stale"] {
            let (_, body) = send(
                &app,
                Some(&token),
                Some(key),
                r#"{"prompt":"catat biaya sewa 100rb dari kas utama","source":"AI"}"#,
            )
            .await;
            let id = body["data"]["draft"]["id"].as_str().expect("expense draft");
            if key == "cancelled" {
                assert_eq!(
                    send_to(
                        &app,
                        &format!("/{id}/cancel"),
                        Some(&token),
                        Some("drop"),
                        V1
                    )
                    .await
                    .0,
                    200
                );
            } else {
                sqlx::query("UPDATE cash_accounts SET balance_rp=990000 WHERE id='cash_kas_utama'")
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            let before = ledger(&pool).await;
            let (status, _) = send_to(
                &app,
                &format!("/{id}/approve"),
                Some(&token),
                Some(&format!("approve-{key}")),
                V1,
            )
            .await;
            assert_ne!(status, 200);
            assert_eq!(before, ledger(&pool).await);
            assert_eq!(
                sqlx::query_scalar::<_, i64>(
                    "SELECT count(*) FROM expenses WHERE source_channel='ai'"
                )
                .fetch_one(&pool)
                .await
                .unwrap(),
                0
            );
        }
    }

    /// The acceptance numbers of the team: Rp1.000.000 and 5 kg become Rp825.000 and 15 kg once.
    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL"]
    async fn approval_saves_the_purchase_exactly_once() {
        let pool = common::database().await;
        let app = app(Some(pool.clone()), None);
        let token = token("user_clerkMochi");
        let id = new_draft(&app, &token, "k1").await;
        assert_eq!(ledger(&pool).await, UNTOUCHED);

        let (path, key) = (format!("/{id}/approve"), format!("{id}:v1"));
        let save = || send_to(&app, &path, Some(&token), Some(&key), V1);
        // Two clicks at the same time and a later retry share one result.
        let (first, second) = tokio::join!(save(), save());
        let (third, other_key) = (
            save().await,
            send_to(&app, &path, Some(&token), Some("other"), V1).await,
        );
        for (status, reply) in [&first, &second, &third] {
            assert_eq!(*status, 200, "{reply}");
            assert_eq!(reply["data"], first.1["data"]);
        }
        // A successful replay is reserved for the owner, even with the same key.
        let foreign = self::token("user_clerkOther");
        let (status, reply) = send_to(&app, &path, Some(&foreign), Some(&key), V1).await;
        assert_eq!((status, code(&reply)), (403, "FORBIDDEN"));
        assert!(reply.get("data").is_none_or(Value::is_null));
        let draft = &first.1["data"]["draft"];
        assert_eq!(draft["status"], "approved");
        assert_eq!(draft["id"], id);
        assert_eq!(draft["title"], "Pembelian Gula Pasir");
        assert_eq!(draft["impact"]["cash_after_rp"], 825_000);
        assert_eq!(
            (other_key.0, code(&other_key.1)),
            (409, "DUPLICATE_REQUEST")
        );
        assert_eq!(ledger(&pool).await, (825_000, 15_000, 1, 1, 1));

        // The latest price changes and the approved HPP base price does not.
        let saved: (bool, bool, bool, bool) = sqlx::query_as(
            "SELECT i.base_unit_price_rp = 15, i.latest_purchase_price_rp = 17.5,
                    l.unit_price_rp = 17.5 AND l.qty_base = 10000 AND p.source_channel = 'ai'
                        AND p.purchase_date = (now() AT TIME ZONE 'Asia/Jakarta')::date,
                    EXISTS (SELECT 1 FROM audit_logs WHERE action = 'agent_draft.approve'
                        AND after_json->'result'->>'purchase_id' = p.id)
             FROM purchases p JOIN purchase_lines l ON l.purchase_id = p.id
             JOIN ingredients i ON i.id = l.ingredient_id
             JOIN ingredient_price_histories h ON h.source_ref_id = p.id",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(saved, (true, true, true, true));
    }

    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL"]
    async fn revision_and_cancellation_change_no_balance() {
        let pool = common::database().await;
        let app = app(Some(pool.clone()), None);
        let token = token("user_clerkMochi");
        let id = new_draft(&app, &token, "k1").await;
        let revise = format!("/{id}/revise");
        for patch in [
            r#"{"quantity":0}"#,
            r#"{"quantity":-1}"#,
            r#"{"quantity":0.0001}"#,
            r#"{"quantity":1e300}"#,
            r#"{"amount_rp":0}"#,
            r#"{"amount_rp":10000000001}"#,
            r#"{"note":"a\u0000b"}"#,
            r#"{"quantity":9000000,"amount_rp":1}"#,
        ] {
            let body = format!(r#"{{"expected_version":1,"patch":{patch}}}"#);
            let (status, reply) = send_to(&app, &revise, Some(&token), Some("bad"), &body).await;
            assert_eq!(
                (status, code(&reply)),
                (400, "VALIDATION_ERROR"),
                "{patch}: {reply}"
            );
        }
        let rich = r#"{"expected_version":1,"patch":{"amount_rp":1000001}}"#;
        let (status, reply) = send_to(&app, &revise, Some(&token), Some("bad"), rich).await;
        assert_eq!((status, code(&reply)), (422, "INSUFFICIENT_CASH"));
        let foreign = r#"{"expected_version":1,"patch":{"ingredient_id":"ing_box"}}"#;
        let (status, _) = send_to(&app, &revise, Some(&token), Some("bad"), foreign).await;
        assert_eq!(status, 422);

        let body =
            r#"{"expected_version":1,"patch":{"quantity":8.5,"amount_rp":140000,"note":"nego"}}"#;
        let (status, new) = send_to(&app, &revise, Some(&token), Some("r1"), body).await;
        assert_eq!(status, 200, "{new}");
        let draft = &new["data"];
        assert_eq!(
            (&draft["version"], &draft["id"]),
            (&json!(2), &json!(id.as_str()))
        );
        assert_eq!(draft["status"], "awaiting_approval");
        assert_eq!(draft["quantity"], 8.5);
        assert_eq!(draft["impact"]["cash_after_rp"], 860_000);
        assert_eq!(draft["impact"]["stock_after_base"], 13_500);
        assert_eq!(draft["payload"]["note"], "nego");
        let (_, replay) = send_to(&app, &revise, Some(&token), Some("r1"), body).await;
        assert_eq!(replay["data"], new["data"]);
        assert_eq!(ledger(&pool).await, UNTOUCHED);

        // The old version can no longer be saved, the new one is saved with its own numbers.
        let approve = format!("/{id}/approve");
        let (status, reply) = send_to(&app, &approve, Some(&token), Some("a1"), V1).await;
        assert_eq!((status, code(&reply)), (409, "STALE_DATA"));
        let v2 = r#"{"expected_version":2}"#;
        let (status, reply) = send_to(&app, &approve, Some(&token), Some("a2"), v2).await;
        assert_eq!(status, 200, "{reply}");
        assert_eq!(reply["data"]["draft"]["version"], 2);
        let after = (860_000, 13_500, 1, 1, 1);
        assert_eq!(ledger(&pool).await, after);

        let id = new_draft(&app, &token, "k2").await;
        let (status, _) =
            send_to(&app, &format!("/{id}/cancel"), Some(&token), Some("c1"), V1).await;
        assert_eq!(status, 200);
        let approve = format!("/{id}/approve");
        let (status, _) = send_to(&app, &approve, Some(&token), Some("a3"), V1).await;
        assert_eq!(status, 409);
        assert_eq!(ledger(&pool).await, after);
    }

    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL"]
    async fn stale_expired_and_foreign_drafts_are_not_saved() {
        let pool = common::database().await;
        let app = app(Some(pool.clone()), None);
        let owner = token("user_clerkMochi");
        // The second draft was reviewed with the balance before the first one was saved.
        let (first, second) = (
            new_draft(&app, &owner, "k1").await,
            new_draft(&app, &owner, "k2").await,
        );
        let other = token("user_clerkOther");
        for action in ["approve", "cancel"] {
            let path = format!("/{first}/{action}");
            let (status, reply) = send_to(&app, &path, Some(&other), Some("x"), V1).await;
            assert_eq!((status, code(&reply)), (403, "FORBIDDEN"));
            let (status, _) = send_to(&app, &path, None, Some("x"), V1).await;
            assert_eq!(status, 401);
            let (status, _) = send_to(&app, &path, Some(&owner), None, V1).await;
            assert_eq!(status, 400);
        }
        for missing in ["/tidak-ada/approve", "/a%00b/approve"] {
            let (status, _) = send_to(&app, missing, Some(&owner), Some("x"), V1).await;
            assert_eq!(status, 404);
        }
        let approve = |id: &str| format!("/{id}/approve");
        let (status, _) = send_to(&app, &approve(&first), Some(&owner), Some("a1"), V1).await;
        assert_eq!(status, 200);
        let after = (825_000, 15_000, 1, 1, 1);
        let (status, reply) = send_to(&app, &approve(&second), Some(&owner), Some("a2"), V1).await;
        assert_eq!((status, code(&reply)), (409, "STALE_DATA"));

        let third = new_draft(&app, &owner, "k3").await;
        sqlx::query("UPDATE agent_plans SET expires_at = now() WHERE id = $1")
            .bind(&third)
            .execute(&pool)
            .await
            .unwrap();
        let (status, reply) = send_to(&app, &approve(&third), Some(&owner), Some("a3"), V1).await;
        assert_eq!((status, code(&reply)), (409, "PLAN_EXPIRED"));

        // A failure in the last write rolls back every earlier one.
        let fourth = new_draft(&app, &owner, "k4").await;
        sqlx::query("ALTER TABLE ingredient_price_histories RENAME TO hidden")
            .execute(&pool)
            .await
            .unwrap();
        let (status, reply) = send_to(&app, &approve(&fourth), Some(&owner), Some("a4"), V1).await;
        assert_eq!((status, code(&reply)), (500, "INTERNAL_ERROR"));
        assert_eq!(ledger(&pool).await, after);
    }

    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL"]
    async fn late_correction_after_a_decision_asks_for_the_total_again() {
        let pool = common::database().await;
        for action in ["approve", "cancel"] {
            let initial =
                buy(json!({"ingredient":"BAHAN_1","quantity":"JUMLAH_1","total":"NOMINAL_1"}));
            let corrected =
                buy(json!({"ingredient":"BAHAN_1","quantity":"JUMLAH_2","total":"NOMINAL_1"}));
            let (model, _) = provider(vec![initial, corrected]).await;
            let app = app(Some(pool.clone()), Some(model));
            let token = token("user_clerkMochi");
            let id = new_draft(&app, &token, action).await;
            let path = format!("/{id}/{action}");
            let (status, _) = send_to(&app, &path, Some(&token), Some("a1"), V1).await;
            assert_eq!(status, 200);
            let late = r#"{"prompt":"eh salah, jadi 8 kg"}"#;
            let (_, reply) = send(&app, Some(&token), Some(&format!("late-{action}")), late).await;
            assert_eq!(reply["data"]["kind"], "clarify", "{reply}");
        }
    }

    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL"]
    async fn profile_comes_from_the_server_and_model_failures_stay_useful() {
        let pool = common::database().await;
        let before = totals(&pool).await;
        let app = app(Some(pool.clone()), None);

        // The token claims another owner's profile, which is ignored.
        let other = token("user_clerkOther");
        let (status, reply) = send(&app, Some(&other), Some("k"), BUY).await;
        assert_ne!(reply["data"]["kind"], "draft", "{status} {reply}");
        let (status, reply) = send(&app, Some(&token("user_clerkEmpty")), Some("k"), BUY).await;
        assert_eq!((status, code(&reply)), (403, "FORBIDDEN"));

        let owner = token("user_clerkMochi");
        let halo = r#"{"prompt":"halo"}"#;
        let (status, reply) = send(&app, Some(&owner), Some("k1"), halo).await;
        assert_eq!((status, code(&reply)), (502, "AI_UNAVAILABLE"));
        let rich = r#"{"prompt":"beli gula 10 kg 50jt tunai"}"#;
        let (status, reply) = send(&app, Some(&owner), Some("k2"), rich).await;
        assert_eq!((status, code(&reply)), (422, "INSUFFICIENT_CASH"));
        assert_eq!(totals(&pool).await, before);

        // The example from the API contract works without a model.
        let (status, reply) = send(&app, Some(&owner), Some("k3"), BUY).await;
        assert_eq!(
            (status, &reply["data"]["kind"]),
            (200, &json!("draft")),
            "{reply}"
        );

        sqlx::query("ALTER TABLE agent_plans RENAME TO hidden")
            .execute(&pool)
            .await
            .unwrap();
        let (status, reply) = send(&app, Some(&owner), Some("k4"), BUY).await;
        assert_eq!((status, code(&reply)), (500, "INTERNAL_ERROR"));
        assert!(!reply.to_string().contains("agent_plans"));
    }

    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL"]
    async fn directory_queries_are_local_read_only_and_scoped() {
        let pool = common::database().await;
        let (model, seen) = provider(vec![]).await;
        let app = app(Some(pool.clone()), Some(model));
        let owner = token("user_clerkMochi");
        let other = token("user_clerkOther");
        let ask = async |user: &str, prompt: &str| {
            let (status, reply) = send(
                &app,
                Some(user),
                Some(&Uuid::new_v4().to_string()),
                &json!({"prompt":prompt}).to_string(),
            )
            .await;
            assert_eq!(status, 200, "{reply}");
            reply["data"].clone()
        };
        let list = ask(&owner, "Daftar pelanggan").await;
        assert_eq!(list["kind"], "clarify", "{list}");
        assert_eq!(list["candidates"].as_array().unwrap().len(), 2);
        assert!(!list.to_string().contains("0812"));
        let choice = list["candidates"][0]["label"].as_str().unwrap();
        let detail = ask(&owner, choice).await;
        assert!(detail["answer"].as_str().unwrap().contains("Bu Sari"));
        for (prompt, expected) in [
            ("Cek pemasok Jaya", "Toko Bahan Jaya"),
            ("Lihat menu mochi", "Mochi Original Box"),
            ("Cek resep mochi", "Gula Pasir"),
            ("Cari pelanggan Sari", "Bu Sari"),
        ] {
            let own = ask(&owner, prompt).await;
            assert!(own["answer"].as_str().unwrap().contains(expected), "{own}");
            let outside = ask(&other, prompt).await;
            assert!(!outside.to_string().contains(expected));
            assert!(outside["answer"].as_str().unwrap().contains("Tidak ada"));
        }
        sqlx::query("INSERT INTO partners(id,profile_id,role,name) VALUES ('duplicate','profile_mochi_hipud_demo','both','Bu Sari')").execute(&pool).await.unwrap();
        let duplicate = ask(&owner, choice).await;
        assert_eq!(duplicate["kind"], "clarify");
        assert_eq!(duplicate["candidates"], json!([]));
        assert!(seen.lock().unwrap().is_empty());
        let stock = ask(&owner, "Cek stok gula pasir").await;
        assert!(
            stock["answer"].as_str().unwrap().contains("5.000"),
            "{stock}"
        );
        assert_eq!(ledger(&pool).await, UNTOUCHED);
    }

    #[tokio::test]
    #[ignore = "requires disposable PostgreSQL"]
    async fn invoice_approval_is_scoped_reviewed_and_atomic() {
        let pool = common::database().await;
        let (model, seen) = provider(vec![]).await;
        let app = app(Some(pool.clone()), Some(model));
        let owner = token("user_clerkMochi");
        let other = token("user_clerkOther");
        let ask = async |key: &str, prompt: &str| {
            let (status, reply) = send(
                &app,
                Some(&owner),
                Some(key),
                &json!({"prompt":prompt}).to_string(),
            )
            .await;
            assert_eq!(status, 200, "{reply}");
            reply["data"].clone()
        };
        let prompt = "Buat invoice untuk Bu Sari: 2 x Mochi Original Box diskon 2000 pajak 11%";
        let count = async || {
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM invoices WHERE source_channel='ai'")
                .fetch_one(&pool)
                .await
                .unwrap()
        };
        for text in [
            "buat invoice",
            "invoice Jaya: 2 x mochi",
            "invoice Sari: -1 x mochi",
            "invoice Sari: 2 x mochi dan 3 kopi",
        ] {
            assert_eq!(ask("unknown", text).await["kind"], "clarify");
        }
        sqlx::raw_sql(
            "INSERT INTO partners(id, profile_id, role, name)
            VALUES ('sari2','profile_mochi_hipud_demo','customer','Bu Sari Dewi');
            INSERT INTO menu_items(id,profile_id,name,selling_price_rp)
            VALUES ('mochi2','profile_mochi_hipud_demo','Mochi Stroberi',25000);",
        )
        .execute(&pool)
        .await
        .unwrap();
        for text in [
            "invoice Sari: 2 x Mochi Original Box",
            "invoice Bu Sari: 2 x mochi",
        ] {
            let options = ask("pick", text).await;
            assert_eq!(options["kind"], "clarify");
            assert_eq!(options["candidates"].as_array().unwrap().len(), 2);
        }
        let first = ask("cancel", prompt).await;
        let draft = &first["draft"];
        assert_eq!(draft["amount_rp"], 39960, "{first}");
        let path = format!("/{}/cancel", draft["id"].as_str().unwrap());
        assert_eq!(
            send_to(&app, &path, Some(&owner), Some("cancel-i"), V1)
                .await
                .0,
            200
        );
        let next = ask("issue", prompt).await;
        assert_eq!(ask("issue", prompt).await, next);
        let id = next["draft"]["id"].as_str().unwrap();
        let revise = format!("/{id}/revise");
        let approve = format!("/{id}/approve");
        let patch = r#"{"expected_version":1,"patch":{"quantity":3}}"#;
        assert_eq!(
            send_to(&app, &revise, Some(&other), Some("r"), patch)
                .await
                .0,
            403
        );
        let forged = r#"{"expected_version":1,"patch":{"amount_rp":1}}"#;
        assert_eq!(
            send_to(&app, &revise, Some(&owner), Some("bad"), forged)
                .await
                .0,
            400
        );
        let (_, reply) = send_to(&app, &revise, Some(&owner), Some("r"), patch).await;
        assert_eq!(reply["data"]["amount_rp"], 59940, "{reply}");
        assert_eq!(
            send_to(&app, &approve, Some(&owner), Some("old"), V1)
                .await
                .0,
            409
        );
        let v2 = r#"{"expected_version":2}"#;
        sqlx::query("UPDATE menu_items SET selling_price_rp=21000 WHERE id='menu_mochi_original'")
            .execute(&pool)
            .await
            .unwrap();
        let save = || send_to(&app, &approve, Some(&owner), Some("issue-v2"), v2);
        assert_eq!(save().await.0, 409);
        assert_eq!(count().await, 0);
        assert_eq!(ledger(&pool).await, UNTOUCHED);
        sqlx::query("UPDATE menu_items SET selling_price_rp=20000 WHERE id='menu_mochi_original'")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE ingredients SET stock_base=1 WHERE id='ing_gula'")
            .execute(&pool)
            .await
            .unwrap();
        assert_ne!(save().await.0, 200);
        assert_eq!(count().await, 0);
        sqlx::query("UPDATE ingredients SET stock_base=5000 WHERE id='ing_gula'")
            .execute(&pool)
            .await
            .unwrap();
        let (a, b) = tokio::join!(save(), save());
        assert_eq!(a.0, 200, "{a:?}");
        assert_eq!(a.1["data"], b.1["data"]);
        assert_eq!(a.1["data"]["status"], "unpaid");
        assert_eq!(
            send_to(&app, &approve, Some(&other), Some("issue-v2"), v2)
                .await
                .0,
            403
        );
        assert_eq!(count().await, 1);
        let row: (String, i64, i64, i64, i64) = sqlx::query_as(
            "SELECT i.status,i.total_rp,l.line_total_rp,
            (SELECT stock_base::bigint FROM ingredients WHERE id='ing_gula'),
            (SELECT stock_base::bigint FROM ingredients WHERE id='ing_tepung_ketan')
            FROM invoices i JOIN invoice_lines l ON i.id=l.invoice_id WHERE i.source_channel='ai'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(row, ("unpaid".into(), 59940, 54000, 4700, 2550));
        assert_eq!(ledger(&pool).await.0, UNTOUCHED.0);
        assert!(seen.lock().unwrap().is_empty());
    }
}
