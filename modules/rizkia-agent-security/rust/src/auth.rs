use crate::error::ApiError;
use axum::{
    Extension, Json,
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode};
use serde::{Deserialize, Serialize};
use std::{env, sync::Arc};

/// Verified server-side session derived strictly from a signed RS256 JWT.
/// Business handlers must ALWAYS take `profile_id` / `owner` from this struct,
/// never from client request bodies or query parameters.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub sub: String,
    #[serde(default)]
    pub profile_id: Option<String>,
    #[serde(skip_serializing)]
    azp: String,
    #[serde(skip_serializing)]
    sid: String,
    #[serde(skip_serializing)]
    sts: Option<String>,
}

impl Session {
    /// Returns the effective isolated profile ID for multi-tenant scoping.
    pub fn effective_profile(&self) -> &str {
        self.profile_id.as_deref().unwrap_or(&self.sub)
    }

    /// Rejects wrong origin, malformed Clerk subject/session IDs, or pending sessions.
    pub fn is_permitted(&self, expected_origin: &str) -> bool {
        self.azp == expected_origin
            && self.sub.starts_with("user_")
            && self.sub.len() <= 128
            && self.sid.starts_with("sess_")
            && self.sid.len() <= 128
            && self.sts.as_deref() != Some("pending")
    }

    /// Enforces BR-01: cross-profile access must always fail closed.
    pub fn ensure_profile(&self, resource_profile_id: &str) -> Result<(), ApiError> {
        if self.effective_profile() == resource_profile_id {
            Ok(())
        } else {
            Err(ApiError::forbidden_profile())
        }
    }

    #[cfg(test)]
    pub fn mock(sub: &str, sid: &str, azp: &str, profile_id: Option<&str>) -> Self {
        Self {
            sub: sub.to_string(),
            profile_id: profile_id.map(str::to_string),
            azp: azp.to_string(),
            sid: sid.to_string(),
            sts: None,
        }
    }
}

struct VerifierInner {
    key: DecodingKey,
    rules: Validation,
    origin: String,
}

/// Cheaply cloneable JWT verifier backed by `Arc` so middleware cloning is zero-copy.
#[derive(Clone)]
pub struct Verifier(Arc<VerifierInner>);

impl Verifier {
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let issuer = env::var("CLERK_ISSUER")?;
        let origin = env::var("APP_ORIGIN")?;
        let pem = env::var("CLERK_JWT_KEY")?.replace("\\n", "\n");
        if !issuer.starts_with("https://") || origin.is_empty() || pem.trim().is_empty() {
            return Err("Invalid Clerk auth configuration".into());
        }
        let mut rules = Validation::new(Algorithm::RS256);
        rules.set_issuer(&[issuer]);
        rules.set_required_spec_claims(&["iss", "sub", "exp", "nbf"]);
        rules.validate_nbf = true;
        rules.leeway = 5;
        Ok(Self(Arc::new(VerifierInner {
            key: DecodingKey::from_rsa_pem(pem.as_bytes())?,
            rules,
            origin,
        })))
    }
}

pub async fn authorize(
    State(verifier): State<Verifier>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let token = req
        .headers()
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 4096)
        .ok_or_else(ApiError::unauthenticated)?;

    let claims = decode::<Session>(token, &verifier.0.key, &verifier.0.rules)
        .map_err(|_| ApiError::unauthenticated())?
        .claims;

    if !claims.is_permitted(&verifier.0.origin) {
        return Err(ApiError::unauthenticated());
    }
    req.extensions_mut().insert(claims);
    Ok(next.run(req).await)
}

pub async fn current(Extension(session): Extension<Session>) -> Json<Session> {
    Json(session)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_origin_and_pending_session() {
        let mut s = Session::mock("user_mochi", "sess_abc", "https://invoa.vercel.app", None);
        assert!(s.is_permitted("https://invoa.vercel.app"));
        assert!(!s.is_permitted("https://evil.example"));

        s.sts = Some("pending".into());
        assert!(!s.is_permitted("https://invoa.vercel.app"));
    }

    #[test]
    fn rejects_cross_profile_access() {
        let s = Session::mock(
            "user_mochi",
            "sess_abc",
            "https://invoa.vercel.app",
            Some("profile_mochi_hipud_demo"),
        );
        assert!(s.ensure_profile("profile_mochi_hipud_demo").is_ok());
        assert_eq!(
            s.ensure_profile("profile_other_shop").unwrap_err().code,
            crate::error::ErrorCode::ForbiddenProfile
        );
    }

    #[test]
    fn rejects_non_clerk_subject_or_session() {
        let s = Session::mock("admin", "sess_abc", "https://invoa.vercel.app", None);
        assert!(!s.is_permitted("https://invoa.vercel.app"));
        let s2 = Session::mock("user_1", "bad_sid", "https://invoa.vercel.app", None);
        assert!(!s2.is_permitted("https://invoa.vercel.app"));
    }
}
