use serde::{Deserialize, Serialize};
use std::fmt;

/// Stable error codes shared with the Rust backend and React frontend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    ForbiddenProfile,
    InvalidInput,
    UnitMismatch,
    NotFound,
    ConflictVersion,
    DuplicateRequest,
    InsufficientBalance,
    StorageUnavailable,
    OcrUnavailable,
    NeedsCorrection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrCsvError {
    pub code: ErrorCode,
    pub message: String,
    pub recoverable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl OcrCsvError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            recoverable: true,
            hint: None,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn forbidden_profile() -> Self {
        Self::new(
            ErrorCode::ForbiddenProfile,
            "Akses ditolak: data bukan milik profil aktif.",
        )
    }

    pub fn ocr_unavailable(reason: impl Into<String>) -> Self {
        Self::new(
            ErrorCode::OcrUnavailable,
            format!("Layanan OCR sedang tidak tersedia ({}).", reason.into()),
        )
        .with_hint("Coba unggah ulang sebentar lagi atau masukkan pembelian lewat form manual.")
    }
}

impl fmt::Display for OcrCsvError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for OcrCsvError {}

/// Flags control chars (excluding normal whitespace) and Unicode BiDi/zero-width overrides
/// that can visually spoof amounts or invoice identifiers.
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

/// Validates a strict `YYYY-MM-DD` Gregorian calendar date.
pub fn validate_iso_date(raw: &str) -> Result<(), OcrCsvError> {
    let s = raw.trim();
    let bytes = s.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Format tanggal '{s}' tidak valid (gunakan YYYY-MM-DD)."),
        ));
    }
    let year: i32 = s[0..4].parse().map_err(|_| {
        OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Tahun pada tanggal '{s}' tidak valid."),
        )
    })?;
    let month: u32 = s[5..7].parse().map_err(|_| {
        OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Bulan pada tanggal '{s}' tidak valid."),
        )
    })?;
    let day: u32 = s[8..10].parse().map_err(|_| {
        OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Hari pada tanggal '{s}' tidak valid."),
        )
    })?;
    if !(1900..=2100).contains(&year) || !(1..=12).contains(&month) {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Tanggal '{s}' di luar rentang yang valid."),
        ));
    }
    let is_leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => unreachable!(),
    };
    if day == 0 || day > max_day {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Tanggal '{s}' tidak ada di kalender."),
        ));
    }
    Ok(())
}
