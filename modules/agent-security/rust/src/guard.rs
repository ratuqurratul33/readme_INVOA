use crate::error::{ApiError, ErrorCode};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub const MAX_CHAT_LEN: usize = 500;
pub const MAX_SUMMARY_LEN: usize = 3600;
const MAX_TRACKED_KEYS: usize = 4096;

/// Returns true if input contains unsafe control characters or Unicode BiDi overrides
/// used in visual spoofing attacks (e.g. reversing nominal amounts).
pub fn has_unsafe_chars(s: &str) -> bool {
    s.chars().any(|c| {
        (c.is_control() && c != '\n' && c != '\r' && c != '\t')
            || matches!(
                c,
                '\u{200B}'..='\u{200F}'
                    | '\u{202A}'..='\u{202E}'
                    | '\u{2060}'..='\u{2069}'
                    | '\u{FEFF}'
            )
    })
}

/// Validates user prompt text before forwarding to any tool router or LLM provider.
pub fn validate_prompt(raw: &str) -> Result<&str, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ApiError::new(
            ErrorCode::InvalidInput,
            "Pesan tidak boleh kosong.",
        ));
    }
    if trimmed.chars().count() > MAX_CHAT_LEN {
        return Err(ApiError::new(
            ErrorCode::InvalidInput,
            "Pesan terlalu panjang (maksimal 500 karakter).",
        ));
    }
    if has_unsafe_chars(trimmed) {
        return Err(ApiError::new(
            ErrorCode::InvalidInput,
            "Pesan mengandung karakter tidak diizinkan.",
        ));
    }
    Ok(trimmed)
}

/// Rejects prompts/summaries containing obvious credentials or raw contact PII
/// before sending context to an external AI provider (UU PDP No. 27/2022).
pub fn ensure_no_sensitive_cloud_data(text: &str) -> Result<(), ApiError> {
    let lower = text.to_lowercase();
    let blocked_words = ["password", "kata sandi", "otp", "api_key", "secret", "bearer "];
    if text.contains('@')
        || text.chars().filter(char::is_ascii_digit).count() >= 9
        || blocked_words.iter().any(|w| lower.contains(w))
    {
        return Err(ApiError::new(
            ErrorCode::InvalidInput,
            "Jangan kirim email, nomor panjang, kata sandi, OTP, atau token ke AI.",
        )
        .with_hint("Hapus informasi sensitif lalu coba lagi, atau gunakan form manual."));
    }
    Ok(())
}

/// Bounded, memory-safe sliding-window rate limiter with automatic stale-key pruning.
#[derive(Clone)]
pub struct RateLimiter {
    max_requests: usize,
    window: Duration,
    inner: Arc<Mutex<HashMap<String, VecDeque<Instant>>>>,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window: Duration) -> Self {
        Self {
            max_requests,
            window,
            inner: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn check(&self, key: &str) -> Result<(), ApiError> {
        self.check_at(key, Instant::now())
    }

    pub fn check_at(&self, key: &str, now: Instant) -> Result<(), ApiError> {
        let mut map = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() >= MAX_TRACKED_KEYS && !map.contains_key(key) {
            map.retain(|_, q| {
                while let Some(&front) = q.front() {
                    if now.duration_since(front) >= self.window {
                        q.pop_front();
                    } else {
                        break;
                    }
                }
                !q.is_empty()
            });
            if map.len() >= MAX_TRACKED_KEYS {
                return Err(ApiError::new(
                    ErrorCode::RateLimited,
                    "Server sedang sibuk. Coba beberapa detik lagi.",
                ));
            }
        }
        let hits = map.entry(key.to_string()).or_default();
        while let Some(&front) = hits.front() {
            if now.duration_since(front) >= self.window {
                hits.pop_front();
            } else {
                break;
            }
        }
        if hits.len() >= self.max_requests {
            return Err(ApiError::new(
                ErrorCode::RateLimited,
                "Terlalu banyak permintaan dalam waktu singkat. Tunggu sebentar.",
            ));
        }
        hits.push_back(now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bidi_and_control_spoofing() {
        assert!(validate_prompt("Rp\u{202E}000.05").is_err());
        assert!(validate_prompt("halo\0dunia").is_err());
        assert_eq!(validate_prompt("  beli gula 10 kg  ").unwrap(), "beli gula 10 kg");
    }

    #[test]
    fn blocks_sensitive_pii_and_credentials() {
        assert!(ensure_no_sensitive_cloud_data("email saya a@b.com").is_err());
        assert!(ensure_no_sensitive_cloud_data("hp 081234567890").is_err());
        assert!(ensure_no_sensitive_cloud_data("password saya 123").is_err());
        assert!(ensure_no_sensitive_cloud_data("beli gula 10 kg 175rb").is_ok());
    }

    #[test]
    fn rate_limiter_caps_and_resets_window() {
        let rl = RateLimiter::new(2, Duration::from_secs(10));
        let start = Instant::now();
        assert!(rl.check_at("user_1", start).is_ok());
        assert!(rl.check_at("user_1", start + Duration::from_secs(1)).is_ok());
        assert_eq!(
            rl.check_at("user_1", start + Duration::from_secs(2))
                .unwrap_err()
                .code,
            ErrorCode::RateLimited
        );
        assert!(rl.check_at("user_1", start + Duration::from_secs(11)).is_ok());
    }
}
