use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

/// Stable error codes shared between the Rust backend and React frontend.
/// Never expose SQL errors, stack traces, secret keys, or raw provider payloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    Unauthenticated,
    ForbiddenProfile,
    InvalidInput,
    RateLimited,
    AmbiguousEntity,
    NotFound,
    ConflictVersion,
    DuplicateRequest,
    InsufficientBalance,
    ModelUnavailable,
    InternalError,
}

impl ErrorCode {
    pub const fn status(self) -> StatusCode {
        match self {
            Self::Unauthenticated => StatusCode::UNAUTHORIZED,
            Self::ForbiddenProfile => StatusCode::FORBIDDEN,
            Self::InvalidInput => StatusCode::BAD_REQUEST,
            Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Self::AmbiguousEntity => StatusCode::CONFLICT,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::ConflictVersion => StatusCode::CONFLICT,
            Self::DuplicateRequest => StatusCode::CONFLICT,
            Self::InsufficientBalance => StatusCode::UNPROCESSABLE_ENTITY,
            Self::ModelUnavailable => StatusCode::BAD_GATEWAY,
            Self::InternalError => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ApiError {
    pub code: ErrorCode,
    pub message: String,
    pub recoverable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl ApiError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        let recoverable = !matches!(code, ErrorCode::InternalError);
        Self {
            code,
            message: message.into(),
            recoverable,
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn unauthenticated() -> Self {
        Self::new(
            ErrorCode::Unauthenticated,
            "Sesi tidak valid atau telah berakhir. Silakan masuk kembali.",
        )
    }

    pub fn forbidden_profile() -> Self {
        Self::new(
            ErrorCode::ForbiddenProfile,
            "Akses ditolak: data bukan milik profil aktif.",
        )
    }

    pub fn model_unavailable() -> Self {
        Self::new(
            ErrorCode::ModelUnavailable,
            "Layanan AI sedang tidak tersedia. Formulir manual tetap dapat digunakan.",
        )
        .with_hint("Coba lagi beberapa saat atau lanjutkan lewat form manual di menu terkait.")
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.code.status(), Json(self)).into_response()
    }
}
