//! The HTTP client against a local server. No real provider is contacted.
#![cfg(feature = "llm")]
use axum::{
    Router,
    body::Bytes,
    http::{HeaderMap, StatusCode, header::LOCATION},
    response::{IntoResponse, Response},
    routing::post,
};
use invoa_agent_security::{agent::Model, error::ErrorCode, llm::ChatCompletions};
use serde_json::{Value, json};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

type Seen = Arc<Mutex<Vec<(HeaderMap, Value)>>>;

/// Serves each behaviour under its own base path and records what arrives.
async fn server() -> (String, Seen) {
    let seen = Seen::default();
    let log = seen.clone();
    let ok = move |headers: HeaderMap, body: Bytes| {
        log.lock()
            .unwrap()
            .push((headers, serde_json::from_slice(&body).unwrap()));
        async { json!({ "choices": [{ "message": { "content": "Halo" } }] }).to_string() }
    };
    let fixed = |make: fn() -> Response| post(move || async move { make() });
    let app = Router::new()
        .route("/ok/chat/completions", post(ok))
        .route(
            "/denied/chat/completions",
            fixed(|| (StatusCode::UNAUTHORIZED, "sk-secret").into_response()),
        )
        .route(
            "/moved/chat/completions",
            fixed(|| {
                (
                    StatusCode::TEMPORARY_REDIRECT,
                    [(LOCATION, "/ok/chat/completions")],
                )
                    .into_response()
            }),
        )
        .route("/html/chat/completions", fixed(|| "<html>".into_response()))
        .route(
            "/empty/chat/completions",
            fixed(|| r#"{"choices":[]}"#.into_response()),
        )
        .route(
            "/large/chat/completions",
            fixed(|| "x".repeat(300 * 1024).into_response()),
        )
        .route(
            "/slow/chat/completions",
            post(|| async {
                tokio::time::sleep(Duration::from_secs(5)).await;
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (base, seen)
}

fn client(base: &str, effort: Option<&str>) -> ChatCompletions {
    let timeout = Duration::from_millis(500);
    ChatCompletions::new(
        base,
        "model-a",
        Some("sk-test".into()),
        effort.map(Into::into),
        timeout,
    )
    .unwrap()
}

#[tokio::test]
async fn sends_the_configured_model_and_key() {
    let (base, seen) = server().await;
    let client = client(&format!("{base}/ok/"), Some("low"));
    let message = client
        .chat(vec![json!({ "role": "user" })], json!([]))
        .await
        .unwrap();
    assert_eq!(message["content"], "Halo");
    let (headers, body) = seen.lock().unwrap().pop().unwrap();
    assert_eq!(headers["authorization"], "Bearer sk-test");
    assert_eq!(
        (&body["model"], &body["reasoning_effort"]),
        (&json!("model-a"), &json!("low"))
    );
    assert_eq!(body["parallel_tool_calls"], false);
    assert!(!format!("{client:?}").contains("sk-test"));
}

#[tokio::test]
async fn provider_failures_become_one_safe_error() {
    let (base, seen) = server().await;
    for path in [
        "denied", "moved", "html", "empty", "large", "slow", "missing",
    ] {
        let error = client(&format!("{base}/{path}"), None)
            .chat(vec![], json!([]))
            .await
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::ModelUnavailable, "{path}");
        assert!(!format!("{error:?}").contains("sk-"), "{path}");
    }
    assert!(
        seen.lock().unwrap().is_empty(),
        "the key must not follow a redirect"
    );
}

#[test]
fn refuses_unsafe_addresses() {
    for (base, allowed) in [
        ("https://api.openai.com/v1", true),
        ("http://127.0.0.1:20128/v1", true),
        ("http://localhost:20128/v1", true),
        ("http://api.example.test/v1", false),
        ("http://localhost.example.test/v1", false),
        ("https://user:pass@example.test/v1", false),
        ("ftp://127.0.0.1/v1", false),
        ("bukan url", false),
    ] {
        let made = ChatCompletions::new(base, "m", None, None, Duration::from_secs(1));
        assert_eq!(made.is_ok(), allowed, "{base}");
    }
}
