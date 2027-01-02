//! Client for any chat completions service that follows the OpenAI format.
//! The provider and model are configuration, so changing them needs no code change.
use crate::{agent::Model, error::ApiError};
use reqwest::{Client, Url, redirect::Policy};
use serde_json::{Value, json};
use std::{env, fmt, time::Duration};

const MAX_RESPONSE_BYTES: usize = 256 * 1024;

#[derive(Clone)]
pub struct ChatCompletions {
    client: Client,
    url: Url,
    model: String,
    key: Option<String>,
    reasoning_effort: Option<String>,
}

impl fmt::Debug for ChatCompletions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChatCompletions")
            .field("url", &self.url.as_str())
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl ChatCompletions {
    /// Reads `AGENT_LLM_BASE_URL`, `AGENT_LLM_MODEL` and the optional `AGENT_LLM_API_KEY`,
    /// `AGENT_LLM_REASONING_EFFORT` and `AGENT_LLM_TIMEOUT_SECONDS`.
    /// Returns `None` when neither the address nor the model is set.
    pub fn from_env() -> Result<Option<Self>, String> {
        let read = |name: &str| {
            env::var(name)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        let require = |name: &str| read(name).ok_or_else(|| format!("{name} belum diisi"));
        if read("AGENT_LLM_BASE_URL").is_none() && read("AGENT_LLM_MODEL").is_none() {
            return Ok(None);
        }
        let seconds = match read("AGENT_LLM_TIMEOUT_SECONDS") {
            Some(text) => text
                .parse()
                .ok()
                .filter(|s| (1..=120).contains(s))
                .ok_or("AGENT_LLM_TIMEOUT_SECONDS harus 1 sampai 120")?,
            None => 20,
        };
        Self::new(
            &require("AGENT_LLM_BASE_URL")?,
            &require("AGENT_LLM_MODEL")?,
            read("AGENT_LLM_API_KEY"),
            read("AGENT_LLM_REASONING_EFFORT"),
            Duration::from_secs(seconds),
        )
        .map(Some)
    }

    /// `base_url` ends before `/chat/completions`, for example `https://api.openai.com/v1`.
    pub fn new(
        base_url: &str,
        model: &str,
        key: Option<String>,
        reasoning_effort: Option<String>,
        timeout: Duration,
    ) -> Result<Self, String> {
        let url = format!("{}/chat/completions", base_url.trim_end_matches('/'));
        let url = Url::parse(&url).map_err(|e| format!("AGENT_LLM_BASE_URL tidak valid: {e}"))?;
        let local = matches!(url.host_str(), Some("127.0.0.1" | "localhost" | "[::1]"));
        if url.scheme() != "https" && !(url.scheme() == "http" && local) {
            return Err("AGENT_LLM_BASE_URL harus HTTPS, kecuali localhost".into());
        }
        if !url.username().is_empty() || url.password().is_some() {
            return Err("AGENT_LLM_BASE_URL tidak boleh memuat kredensial".into());
        }
        let client = Client::builder()
            .timeout(timeout)
            .redirect(Policy::none())
            .build()
            .map_err(|e| format!("Klien LLM gagal dibuat: {e}"))?;
        Ok(Self {
            client,
            url,
            model: model.to_string(),
            key,
            reasoning_effort,
        })
    }

    /// Errors hold no prompt, key or provider text.
    async fn request(&self, messages: Vec<Value>, tools: Value) -> Result<Value, String> {
        let mut body = json!({
            "model": self.model,
            "messages": messages,
            "tools": tools,
            "tool_choice": "auto",
            "parallel_tool_calls": false,
            "stream": false,
        });
        if let Some(effort) = &self.reasoning_effort {
            body["reasoning_effort"] = json!(effort);
        }
        let mut request = self.client.post(self.url.clone()).json(&body);
        if let Some(key) = &self.key {
            request = request.bearer_auth(key);
        }
        let hide = |e: reqwest::Error| e.without_url().to_string();
        let mut response = request.send().await.map_err(hide)?;
        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status().as_u16()));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(hide)? {
            if bytes.len() + chunk.len() > MAX_RESPONSE_BYTES {
                return Err("response too large".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        let mut body: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid JSON")?;
        body.pointer_mut("/choices/0/message")
            .map(Value::take)
            .filter(Value::is_object)
            .ok_or_else(|| "no message".into())
    }
}

impl Model for ChatCompletions {
    async fn chat(&self, messages: Vec<Value>, tools: Value) -> Result<Value, ApiError> {
        self.request(messages, tools).await.map_err(|reason| {
            tracing::warn!(model = %self.model, %reason, "LLM request failed");
            ApiError::model_unavailable()
        })
    }
}
