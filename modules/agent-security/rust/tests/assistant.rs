//! Needs TEST_DB, see `tests/postgres.rs`.
#![cfg(feature = "postgres")]
use invoa_agent_security::{
    agent::{Model, Reply},
    assistant::{Assistant, Message},
    auth::ProfileScope,
    draft::DraftPlan,
    error::{ApiError, ErrorCode},
    store::{Decision, Operation, Request, StoreError, begin},
};
use serde_json::{Value, json};
use sqlx::{PgPool, Row};
use std::{
    collections::VecDeque,
    sync::{
        Mutex,
        atomic::{AtomicU32, Ordering},
    },
};

mod common;

/// Plays fixed replies. An exhausted script acts like a provider that is down.
#[derive(Default)]
struct Script(Mutex<VecDeque<Value>>, Mutex<Vec<String>>);

impl Model for &Script {
    async fn chat(&self, messages: Vec<Value>, _tools: Value) -> Result<Value, ApiError> {
        self.1.lock().unwrap().push(json!(messages).to_string());
        let reply = self.0.lock().unwrap().pop_front();
        reply.ok_or_else(ApiError::model_unavailable)
    }
}

fn script(replies: impl IntoIterator<Item = Value>) -> Script {
    Script(Mutex::new(replies.into_iter().collect()), Mutex::default())
}

fn buy(arguments: Value) -> Value {
    json!({ "tool_calls": [{ "function": {
        "name": "prepare_purchase_draft", "arguments": arguments.to_string() } }] })
}

fn all() -> Value {
    buy(json!({ "ingredient": "BAHAN_1", "quantity": "JUMLAH_1", "total": "NOMINAL_1" }))
}

fn owner() -> ProfileScope {
    ProfileScope::from_lookup("user_owner_mochi", "profile_mochi_hipud_demo").unwrap()
}

async fn send(
    assistant: &Assistant<&Script>,
    pool: &PgPool,
    scope: &ProfileScope,
    prompt: &str,
) -> Result<Reply, StoreError> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let key = format!("key{}", NEXT.fetch_add(1, Ordering::Relaxed));
    send_with(assistant, pool, scope, prompt, &key).await
}

async fn send_with(
    assistant: &Assistant<&Script>,
    pool: &PgPool,
    scope: &ProfileScope,
    prompt: &str,
    idempotency_key: &str,
) -> Result<Reply, StoreError> {
    let message = Message {
        prompt,
        idempotency_key,
        request_id: "req_test",
    };
    assistant.respond(pool, scope, message).await
}

fn draft(reply: Result<Reply, StoreError>) -> DraftPlan {
    match reply {
        Ok(Reply::Draft { draft }) => *draft,
        other => panic!("expected a draft, got {other:?}"),
    }
}

fn code(reply: Result<Reply, StoreError>) -> ErrorCode {
    match reply {
        Err(StoreError::Rejected(error)) => error.code,
        other => panic!("expected a rejection, got {other:?}"),
    }
}

/// Cash, sugar stock, drafts and purchases.
async fn totals(pool: &PgPool) -> (i64, i64, i64, i64) {
    let row = sqlx::query(
        "SELECT (SELECT balance_rp FROM cash_accounts WHERE id = 'cash_kas_utama'),
                (SELECT stock_base::bigint FROM ingredients WHERE id = 'ing_gula'),
                (SELECT count(*) FROM agent_plans), (SELECT count(*) FROM purchases)",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    (row.get(0), row.get(1), row.get(2), row.get(3))
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn two_messages_make_one_draft_that_changes_nothing_until_approval() {
    let pool = common::database().await;
    let before = totals(&pool).await;
    let model = script([
        buy(json!({ "ingredient": "BAHAN_1", "quantity": "JUMLAH_1" })),
        all(),
    ]);
    let assistant = Assistant::new(&model);
    let question = send(&assistant, &pool, &owner(), "kemarin beli gula 10 kg").await;
    assert!(
        matches!(question, Ok(Reply::Clarify { .. })),
        "{question:?}"
    );
    let draft = draft(send(&assistant, &pool, &owner(), "175rb tunai").await);

    assert_eq!(
        (draft.version, draft.amount_rp, draft.quantity),
        (1, 175_000, Some(10.0))
    );
    assert_eq!(draft.impact.cash_after_rp, before.0 - 175_000);
    assert_eq!(draft.impact.stock_after_base, Some(before.1 + 10_000));
    assert!(draft.impact.requires_separate_hpp_approval);
    assert_eq!(
        totals(&pool).await,
        (before.0, before.1, before.2 + 1, before.3)
    );
    let yesterday: bool = sqlx::query_scalar(
        "SELECT payload_json->>'transaction_date' =
             ((now() AT TIME ZONE 'Asia/Jakarta')::date - 1)::text
         FROM agent_plans WHERE id = $1",
    )
    .bind(&draft.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(yesterday);

    // The stored draft opens in the approval flow with the same numbers.
    let request = Request {
        draft_id: &draft.id,
        expected_version: 1,
        idempotency_key: "key",
        request_id: "req_test",
    };
    let Ok(Decision::Open(open)) = begin(&pool, &owner(), Operation::Approve, request).await else {
        panic!("expected an open draft");
    };
    assert_eq!(open.payload, draft.payload);
    assert_eq!(open.impact.cash_after_rp, draft.impact.cash_after_rp);

    let second = model.1.lock().unwrap()[1].clone();
    assert!(
        second.contains("[BAHAN_1]") && !second.to_lowercase().contains("gula"),
        "{second}"
    );
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn profiles_never_share_context_or_records() {
    let pool = common::database().await;
    let other = ProfileScope::from_lookup("u_other", "profile_other").unwrap();
    let before = totals(&pool).await;
    let model = script([json!({ "content": "Baik" }), all(), all()]);
    let assistant = Assistant::new(&model);
    send(&assistant, &pool, &owner(), "gula 10 kg 175rb tunai")
        .await
        .unwrap();
    let reply = send(&assistant, &pool, &other, "beli gula 10 kg 175rb tunai").await;
    let Ok(Reply::Clarify { candidates, .. }) = reply else {
        panic!("expected a question, got {reply:?}");
    };
    assert!(candidates.is_empty());
    assert!(!model.1.lock().unwrap()[1].contains("Baik"));

    assistant.forget(&owner());
    let reply = send(&assistant, &pool, &owner(), "catat itu").await;
    assert!(matches!(reply, Ok(Reply::Clarify { .. })), "{reply:?}");
    assert_eq!(totals(&pool).await, before);
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn failures_leave_no_draft_and_the_message_can_be_sent_again() {
    let pool = common::database().await;
    let before = totals(&pool).await;
    let model = script([]);
    let assistant = Assistant::new(&model);
    let partial = "beli gula 10 kg tunai";
    assert_eq!(
        code(send(&assistant, &pool, &owner(), partial).await),
        ErrorCode::ModelUnavailable
    );
    assert_eq!(
        code(send(&assistant, &pool, &owner(), "beli gula 10 kg 5jt tunai").await),
        ErrorCode::InsufficientBalance
    );
    for blocked in ["", "sandi saya password rahasia", "beli gula\u{202E}"] {
        assert_eq!(
            code(send(&assistant, &pool, &owner(), blocked).await),
            ErrorCode::InvalidInput
        );
    }
    assert_eq!(
        model.1.lock().unwrap().len(),
        2,
        "blocked text must not reach the model"
    );
    assert_eq!(totals(&pool).await, before);

    // The context does not contain the failed messages.
    draft(send(&assistant, &pool, &owner(), "beli gula 10 kg 175rb tunai").await);
    let last = model.1.lock().unwrap().last().unwrap().clone();
    assert_eq!(last.matches("\"role\":\"user\"").count(), 1, "{last}");

    for _ in 0..30 {
        if let Err(StoreError::Rejected(e)) = send(&assistant, &pool, &owner(), partial).await
            && e.code == ErrorCode::RateLimited
        {
            return;
        }
    }
    panic!("the rate limit never applied");
}

#[tokio::test]
#[ignore = "requires disposable PostgreSQL"]
async fn one_key_stores_one_draft() {
    let pool = common::database().await;
    let before = totals(&pool).await;
    let model = script([all(), all()]);
    let prompt = "beli gula 10 kg 175rb tunai";
    // Two instances share no memory, like two server processes.
    let (a, b) = (Assistant::new(&model), Assistant::new(&model));
    let owner = owner();
    let (first, second) = tokio::join!(
        send_with(&a, &pool, &owner, prompt, "same"),
        send_with(&b, &pool, &owner, prompt, "same"),
    );
    let (first, second) = (draft(first), draft(second));
    assert_eq!(first.id, second.id);
    assert_eq!(first.impact.cash_after_rp, second.impact.cash_after_rp);

    let calls = model.1.lock().unwrap().len();
    assert_eq!(
        draft(send_with(&a, &pool, &owner, prompt, " same ").await).id,
        first.id
    );
    assert_eq!(
        code(send_with(&a, &pool, &owner, "beli gula 1 kg 15rb tunai", "same").await),
        ErrorCode::DuplicateRequest
    );
    assert_eq!(
        model.1.lock().unwrap().len(),
        calls,
        "a replay must not call the model"
    );
    assert_eq!(totals(&pool).await.2, before.2 + 1);
}
