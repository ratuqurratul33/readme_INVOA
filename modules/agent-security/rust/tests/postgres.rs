//! Needs TEST_DB, a disposable PostgreSQL server where databases can be created:
//! `cargo test --features postgres -- --include-ignored`
#![cfg(feature = "postgres")]
use invoa_agent_security::{
    auth::{ProfileScope, Session},
    draft::{DraftImpact, LiveBalances, PRICE_SCALE, ensure_balances, preview_purchase_impact},
    error::ErrorCode,
    store::{
        Decision, OpenDraft, Operation, Outcome, Request, Revision, StoreError, begin,
        resolve_scope,
    },
};
use serde_json::{Value, json};
use sqlx::{PgPool, Row, types::Json};

mod common;

const PROFILE: &str = "profile_mochi_hipud_demo";
const OWNER: &str = "user_owner_mochi";
const DRAFT: &str = "draft_1";

/// The seeded database with one open draft: 10 kg of sugar for Rp175.000.
async fn database() -> PgPool {
    let pool = common::database().await;
    sqlx::query(
        "INSERT INTO agent_plans (id, profile_id, action, summary, payload_json, impact_json,
             status, expires_at)
         VALUES ($1, $2, 'prepare_purchase_draft', 'Gula 10 kg', $3, $4, 'awaiting_approval',
             now() + interval '15 minutes')",
    )
    .bind(DRAFT)
    .bind(PROFILE)
    .bind(json!({ "ingredient_id": "ing_gula", "qty_base": 10_000, "total_rp": 175_000 }))
    .bind(Json(impact(10_000, 175_000)))
    .execute(&pool)
    .await
    .unwrap();
    pool
}

fn impact(quantity: i64, total: i64) -> DraftImpact {
    preview_purchase_impact(
        1_000_000,
        5_000,
        quantity,
        total,
        15 * PRICE_SCALE,
        Some("g"),
    )
    .unwrap()
    .impact
}

fn scope() -> ProfileScope {
    ProfileScope::from_lookup(OWNER, PROFILE).unwrap()
}

/// Same shape as the claims that the verifier accepts.
fn session(sub: &str) -> Session {
    serde_json::from_value(json!({ "sub": sub, "sid": "sess_a", "azp": "https://invoa.test" }))
        .unwrap()
}

fn request(key: &str, expected_version: u32) -> Request<'_> {
    Request {
        draft_id: DRAFT,
        expected_version,
        idempotency_key: key,
        request_id: "req_test",
    }
}

/// Stands in for the purchase service that the manual form and the agent will share.
async fn purchase(draft: &mut OpenDraft) -> Result<Value, StoreError> {
    let total = draft.payload["total_rp"].as_i64().unwrap();
    let quantity = draft.payload["qty_base"].as_i64().unwrap();
    let (impact, key) = (draft.impact.clone(), format!("agent:{DRAFT}"));
    let db = draft.connection();
    let cash_rp = sqlx::query_scalar(
        "SELECT balance_rp FROM cash_accounts WHERE id = 'cash_kas_utama' FOR UPDATE",
    )
    .fetch_one(&mut *db)
    .await?;
    let stock_base = sqlx::query_scalar(
        "SELECT stock_base::bigint FROM ingredients WHERE id = 'ing_gula' FOR UPDATE",
    )
    .fetch_one(&mut *db)
    .await?;
    ensure_balances(
        &impact,
        LiveBalances {
            cash_rp,
            stock_base: Some(stock_base),
        },
    )?;
    for sql in [
        "UPDATE cash_accounts SET balance_rp = balance_rp - $1
         WHERE id = 'cash_kas_utama' AND $2 > 0 AND $3 <> ''",
        "UPDATE ingredients SET stock_base = stock_base + $2
         WHERE id = 'ing_gula' AND $1 > 0 AND $3 <> ''",
        "INSERT INTO purchases (id, profile_id, cash_account_id, purchase_date, total_rp,
             source_channel, idempotency_key)
         SELECT 'purchase_1', 'profile_mochi_hipud_demo', 'cash_kas_utama', current_date, $1,
             'ai', $3 WHERE $2 > 0",
        "INSERT INTO cash_movements (id, profile_id, cash_account_id, direction, amount_rp,
             source_type, source_id)
         SELECT 'cm_test', 'profile_mochi_hipud_demo', 'cash_kas_utama', 'out', $1, 'purchase',
             'purchase_1' WHERE $2 > 0 AND $3 <> ''",
    ] {
        sqlx::query(sql)
            .bind(total)
            .bind(quantity)
            .bind(&key)
            .execute(&mut *db)
            .await?;
    }
    Ok(json!({ "purchase_id": "purchase_1" }))
}

async fn approve(
    pool: &PgPool,
    scope: &ProfileScope,
    req: Request<'_>,
) -> Result<Outcome, StoreError> {
    match begin(pool, scope, Operation::Approve, req).await? {
        Decision::Replay(outcome) => Ok(outcome),
        Decision::Open(mut draft) => {
            let result = purchase(&mut draft).await?;
            draft.approve(result).await
        }
    }
}

async fn cancel(
    pool: &PgPool,
    scope: &ProfileScope,
    req: Request<'_>,
) -> Result<Outcome, StoreError> {
    match begin(pool, scope, Operation::Cancel, req).await? {
        Decision::Replay(outcome) => Ok(outcome),
        Decision::Open(draft) => draft.cancel().await,
    }
}

/// Revises the draft to 8 kg for Rp140.000.
async fn revise(
    pool: &PgPool,
    scope: &ProfileScope,
    req: Request<'_>,
    patch: Value,
) -> Result<Outcome, StoreError> {
    match begin(pool, scope, Operation::Revise(&patch), req).await? {
        Decision::Replay(outcome) => Ok(outcome),
        Decision::Open(draft) => {
            draft
                .revise(Revision {
                    summary: "Gula 8 kg",
                    payload: &json!({ "ingredient_id": "ing_gula", "qty_base": 8_000, "total_rp": 140_000 }),
                    impact: &impact(8_000, 140_000),
                    lifetime_minutes: 15,
                    result: json!({}),
                })
                .await
        }
    }
}

fn code(result: Result<Outcome, StoreError>) -> ErrorCode {
    match result {
        Err(StoreError::Rejected(error)) => error.code,
        other => panic!("expected a rejection, got {other:?}"),
    }
}

/// Cash, sugar stock, AI purchases, decision audits and stored replays.
async fn totals(pool: &PgPool) -> (i64, i64, i64, i64, i64) {
    let row = sqlx::query(
        "SELECT (SELECT balance_rp FROM cash_accounts WHERE id = 'cash_kas_utama'),
                (SELECT stock_base::bigint FROM ingredients WHERE id = 'ing_gula'),
                (SELECT count(*) FROM purchases WHERE source_channel = 'ai'),
                (SELECT count(*) FROM audit_logs WHERE entity_id = 'draft_1'),
                (SELECT count(*) FROM api_idempotency)",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    (row.get(0), row.get(1), row.get(2), row.get(3), row.get(4))
}

const UNTOUCHED: (i64, i64, i64, i64, i64) = (1_000_000, 5_000, 0, 0, 0);
const PURCHASED_ONCE: (i64, i64, i64, i64, i64) = (825_000, 15_000, 1, 1, 1);

#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn maps_clerk_subject_to_the_server_profile() {
    let pool = database().await;
    let mapped = resolve_scope(&pool, &session("user_clerkMochi"))
        .await
        .unwrap();
    assert_eq!(mapped, scope());
    sqlx::query("UPDATE users SET is_demo=true WHERE clerk_user_id='user_clerkMochi'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(
        matches!(resolve_scope(&pool, &session("user_clerkMochi")).await,
        Err(StoreError::Rejected(e)) if e.code == ErrorCode::ForbiddenProfile)
    );
    // The seed's internal ID looks like a Clerk subject but must not match.
    for sub in [OWNER, "user_clerkEmpty", "user_unknown", "user_clerkmochi"] {
        let error = resolve_scope(&pool, &session(sub)).await;
        assert!(
            matches!(&error, Err(StoreError::Rejected(e)) if e.code == ErrorCode::ForbiddenProfile),
            "{sub}: {error:?}"
        );
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires disposable PostgreSQL"]
async fn concurrent_retries_with_one_key_execute_once() {
    let pool = database().await;
    let tasks: Vec<_> = (0..10)
        .map(|_| {
            let pool = pool.clone();
            tokio::spawn(async move { approve(&pool, &scope(), request("key", 1)).await })
        })
        .collect();
    let mut outcomes = Vec::new();
    for task in tasks {
        outcomes.push(task.await.unwrap().unwrap());
    }
    assert_eq!(outcomes.iter().filter(|o| !o.replayed).count(), 1);
    assert!(outcomes.iter().all(|o| o.data == outcomes[0].data));
    assert_eq!(totals(&pool).await, PURCHASED_ONCE);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires disposable PostgreSQL"]
async fn concurrent_approvals_with_different_keys_execute_once() {
    let pool = database().await;
    let tasks: Vec<_> = (0..10)
        .map(|i| {
            let pool = pool.clone();
            tokio::spawn(
                async move { approve(&pool, &scope(), request(&format!("key{i}"), 1)).await },
            )
        })
        .collect();
    let mut approved = 0;
    for task in tasks {
        match task.await.unwrap() {
            Ok(outcome) => approved += u32::from(!outcome.replayed),
            rejected => assert_eq!(code(rejected), ErrorCode::DuplicateRequest),
        }
    }
    assert_eq!(approved, 1);
    assert_eq!(totals(&pool).await, PURCHASED_ONCE);
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn rejects_cross_profile_reused_key_stale_and_expired_without_writes() {
    let pool = database().await;
    let other = resolve_scope(&pool, &session("user_clerkOther"))
        .await
        .unwrap();
    let denied = ErrorCode::ForbiddenProfile;
    assert_eq!(
        code(approve(&pool, &other, request("key", 1)).await),
        denied
    );
    assert_eq!(code(cancel(&pool, &other, request("key", 1)).await), denied);
    assert_eq!(
        code(revise(&pool, &other, request("key", 1), json!({})).await),
        denied
    );
    let missing = Request {
        draft_id: "draft_x",
        ..request("key", 1)
    };
    assert_eq!(
        code(approve(&pool, &scope(), missing).await),
        ErrorCode::NotFound
    );
    for key in [" ", &"k".repeat(257)] {
        assert_eq!(
            code(approve(&pool, &scope(), request(key, 1)).await),
            ErrorCode::InvalidInput
        );
    }
    assert_eq!(
        code(approve(&pool, &scope(), request("key", 2)).await),
        ErrorCode::ConflictVersion
    );

    for expiry in ["now() - interval '1 second'", "NULL"] {
        sqlx::query(&format!("UPDATE agent_plans SET expires_at = {expiry}"))
            .execute(&pool)
            .await
            .unwrap();
        for result in [
            approve(&pool, &scope(), request("key", 1)).await,
            cancel(&pool, &scope(), request("key", 1)).await,
            revise(&pool, &scope(), request("key", 1), json!({})).await,
        ] {
            assert_eq!(code(result), ErrorCode::PlanExpired);
        }
    }
    // Rejected requests release their key and leave no partial rows.
    assert_eq!(totals(&pool).await, UNTOUCHED);
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn replay_survives_expiry_but_never_crosses_profiles_or_payloads() {
    let pool = database().await;
    let first = approve(&pool, &scope(), request("key", 1)).await.unwrap();
    sqlx::query("UPDATE agent_plans SET expires_at = now() - interval '1 hour'")
        .execute(&pool)
        .await
        .unwrap();
    let retry = approve(&pool, &scope(), request("key", 1)).await.unwrap();
    assert!(retry.replayed);
    assert_eq!(retry.data, first.data);

    let other = ProfileScope::from_lookup("u_other", "profile_other").unwrap();
    let crossed = approve(&pool, &other, request("key", 1)).await;
    assert_eq!(code(crossed), ErrorCode::ForbiddenProfile);
    let changed = approve(&pool, &scope(), request("key", 2)).await;
    assert_eq!(code(changed), ErrorCode::DuplicateRequest);
    assert_eq!(totals(&pool).await, PURCHASED_ONCE);
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn revise_and_cancel_never_move_cash_or_stock() {
    let pool = database().await;
    let patch = json!({ "quantity": 8 });
    let revised = revise(&pool, &scope(), request("r", 1), patch.clone())
        .await
        .unwrap();
    assert_eq!(revised.data["version"], 2);
    assert_eq!(revised.data["status"], "awaiting_approval");
    assert!(
        revise(&pool, &scope(), request("r", 1), patch)
            .await
            .unwrap()
            .replayed
    );
    let changed = revise(&pool, &scope(), request("r", 1), json!({ "quantity": 9 })).await;
    assert_eq!(code(changed), ErrorCode::DuplicateRequest);
    // The version reviewed before the revision can no longer be approved.
    assert_eq!(
        code(approve(&pool, &scope(), request("a", 1)).await),
        ErrorCode::ConflictVersion
    );

    let cancelled = cancel(&pool, &scope(), request("c", 2)).await.unwrap();
    assert_eq!(cancelled.data["status"], "cancelled");
    assert!(
        cancel(&pool, &scope(), request("c", 2))
            .await
            .unwrap()
            .replayed
    );
    assert_eq!(
        code(approve(&pool, &scope(), request("a", 2)).await),
        ErrorCode::ConflictVersion
    );
    assert_eq!(totals(&pool).await, (1_000_000, 5_000, 0, 2, 2));
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn changed_balance_or_lost_transaction_rolls_everything_back() {
    let pool = database().await;
    // Simulates a crash after the business rows were written but before commit.
    let Decision::Open(mut draft) = begin(&pool, &scope(), Operation::Approve, request("key", 1))
        .await
        .unwrap()
    else {
        panic!("expected an open draft");
    };
    purchase(&mut draft).await.unwrap();
    drop(draft);
    assert_eq!(totals(&pool).await, UNTOUCHED);

    sqlx::query("UPDATE ingredients SET stock_base = 4999 WHERE id = 'ing_gula'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        code(approve(&pool, &scope(), request("key", 1)).await),
        ErrorCode::ConflictVersion
    );
    sqlx::query("UPDATE ingredients SET stock_base = 5000 WHERE id = 'ing_gula'")
        .execute(&pool)
        .await
        .unwrap();

    // The same key still works after the failed attempts.
    assert!(
        !approve(&pool, &scope(), request("key", 1))
            .await
            .unwrap()
            .replayed
    );
    assert_eq!(totals(&pool).await, PURCHASED_ONCE);
}
