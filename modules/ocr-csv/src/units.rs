use crate::error::{ErrorCode, OcrCsvError};
use serde::{Deserialize, Serialize};

/// Quantity scaling factor matching PostgreSQL NUMERIC(14,3) and `invoa-hpp-calculator`.
pub const QTY_SCALE: i64 = 1_000;
/// Unit price scaling factor matching PostgreSQL NUMERIC(14,4) and `invoa-hpp-calculator`.
pub const PRICE_SCALE: i64 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaseUnit {
    G,
    Ml,
    Pcs,
}

impl BaseUnit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::G => "g",
            Self::Ml => "ml",
            Self::Pcs => "pcs",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    G,
    Kg,
    Ml,
    L,
    Pcs,
}

impl Unit {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::G => "g",
            Self::Kg => "kg",
            Self::Ml => "ml",
            Self::L => "l",
            Self::Pcs => "pcs",
        }
    }

    pub const fn base_unit(self) -> BaseUnit {
        match self {
            Self::G | Self::Kg => BaseUnit::G,
            Self::Ml | Self::L => BaseUnit::Ml,
            Self::Pcs => BaseUnit::Pcs,
        }
    }

    pub const fn factor_to_base(self) -> i64 {
        match self {
            Self::Kg | Self::L => 1_000,
            Self::G | Self::Ml | Self::Pcs => 1,
        }
    }
}

pub fn parse_unit(raw: &str) -> Result<Unit, OcrCsvError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "g" | "gr" | "gram" => Ok(Unit::G),
        "kg" | "kilo" | "kilogram" => Ok(Unit::Kg),
        "ml" | "mililiter" => Ok(Unit::Ml),
        "l" | "lt" | "liter" => Ok(Unit::L),
        "pcs" | "pc" | "buah" | "box" | "bungkus" | "porsi" => Ok(Unit::Pcs),
        other => Err(OcrCsvError::new(
            ErrorCode::UnitMismatch,
            format!("Satuan '{other}' tidak dikenali atau belum didukung."),
        )),
    }
}

/// Converts a scaled quantity into the target base unit (still scaled by `QTY_SCALE`).
pub fn convert_to_base_scaled(
    qty_scaled: i64,
    from: Unit,
    expected_base: BaseUnit,
) -> Result<i64, OcrCsvError> {
    if qty_scaled < 0 {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Jumlah tidak boleh negatif.",
        ));
    }
    if from.base_unit() != expected_base {
        return Err(OcrCsvError::new(
            ErrorCode::UnitMismatch,
            format!(
                "Satuan '{}' tidak kompatibel dengan satuan dasar '{}'.",
                from.as_str(),
                expected_base.as_str()
            ),
        ));
    }
    qty_scaled
        .checked_mul(from.factor_to_base())
        .ok_or_else(|| {
            OcrCsvError::new(
                ErrorCode::InvalidInput,
                "Jumlah melebihi batas perhitungan.",
            )
        })
}

/// Computes price per 1 base unit scaled by `PRICE_SCALE` using round-half-away-from-zero.
/// Example: `175_000 Rp / 10_000_000 (10.000 g scaled)` = `175_000` (`Rp17,5000/g`).
pub fn unit_price_per_base_scaled(total_rp: i64, qty_base_scaled: i64) -> Result<i64, OcrCsvError> {
    if total_rp <= 0 || qty_base_scaled <= 0 {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Total harga dan kuantitas dasar harus lebih besar dari nol.",
        ));
    }
    let numerator = (total_rp as i128)
        .checked_mul(PRICE_SCALE as i128)
        .and_then(|v| v.checked_mul(QTY_SCALE as i128))
        .ok_or_else(|| {
            OcrCsvError::new(
                ErrorCode::InvalidInput,
                "Nominal melebihi batas perhitungan.",
            )
        })?;
    let den = qty_base_scaled as i128;
    let rounded = numerator.checked_add(den / 2).ok_or_else(|| {
        OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Nominal melebihi batas perhitungan.",
        )
    })? / den;
    if rounded <= 0 {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Harga per satuan dasar terlalu kecil setelah pembulatan presisi 0,0001.",
        ));
    }
    i64::try_from(rounded)
        .map_err(|_| OcrCsvError::new(ErrorCode::InvalidInput, "Harga satuan melebihi batas i64."))
}

/// Parses an integer Rupiah amount such as `"175000"`, `"Rp175.000"`, or `"Rp 20.000,00"`.
/// Rejects negative values, leading-zero thousand groups, non-integer cents, and malformed strings.
pub fn parse_rupiah_int(raw: &str) -> Result<i64, OcrCsvError> {
    let mut s = strip_rupiah_prefix(raw);
    if let Some(rest) = s.strip_suffix(",00") {
        s = rest;
    }
    if s.is_empty() || s.starts_with('-') || s.starts_with('+') {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Nominal Rupiah '{raw}' tidak valid."),
        ));
    }
    let digits = if is_ascii_digits(s) {
        s.to_string()
    } else if is_dot_thousands(s) {
        s.replace('.', "")
    } else {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Nominal Rupiah '{raw}' tidak valid."),
        ));
    };
    digits.parse::<i64>().map_err(|_| {
        OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Nominal Rupiah '{raw}' melebihi batas."),
        )
    })
}

/// Parses a non-negative decimal number into fixed-point integer scaled by `scale`
/// (must be a power of 10). Supports `"175000"`, `"Rp175.000"`, `"Rp 20.000,00"`, `"17.5"`, `"17,5"`.
pub fn parse_scaled_decimal(raw: &str, scale: i64) -> Result<i64, OcrCsvError> {
    let s = strip_rupiah_prefix(raw);
    if s.is_empty() || s.starts_with('-') || s.starts_with('+') {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Angka '{raw}' tidak valid."),
        ));
    }
    let scale_digits = count_power_of_ten(scale)?;

    let (int_part, frac_part) = if s.contains(',') && s.contains('.') {
        // Treat dot as thousands separator and comma as decimal separator (Indonesian format).
        let (whole, frac) = s.split_once(',').ok_or_else(|| {
            OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Angka '{raw}' tidak valid."),
            )
        })?;
        if !is_dot_thousands(whole) || !is_ascii_digits(frac) {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Angka '{raw}' tidak valid."),
            ));
        }
        (whole.replace('.', ""), frac.to_string())
    } else if let Some((whole, frac)) = s.split_once(',') {
        if !is_ascii_digits(whole) || !is_ascii_digits(frac) {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Angka '{raw}' tidak valid."),
            ));
        }
        (whole.to_string(), frac.to_string())
    } else if is_dot_thousands(s) {
        (s.replace('.', ""), String::new())
    } else if let Some((whole, frac)) = s.split_once('.') {
        if !is_ascii_digits(whole) || !is_ascii_digits(frac) {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Angka '{raw}' tidak valid."),
            ));
        }
        (whole.to_string(), frac.to_string())
    } else if is_ascii_digits(s) {
        (s.to_string(), String::new())
    } else {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Angka '{raw}' tidak valid."),
        ));
    };

    if frac_part.len() > scale_digits {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Angka '{raw}' melebihi presisi {scale_digits} angka desimal."),
        ));
    }
    let whole_val = int_part.parse::<i128>().map_err(|_| {
        OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Angka '{raw}' melebihi batas."),
        )
    })?;
    let mut padded_frac = frac_part;
    while padded_frac.len() < scale_digits {
        padded_frac.push('0');
    }
    let frac_val = if padded_frac.is_empty() {
        0i128
    } else {
        padded_frac.parse::<i128>().map_err(|_| {
            OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Angka '{raw}' tidak valid."),
            )
        })?
    };
    let scaled = whole_val
        .checked_mul(scale as i128)
        .and_then(|v| v.checked_add(frac_val))
        .ok_or_else(|| {
            OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Angka '{raw}' melebihi batas."),
            )
        })?;
    i64::try_from(scaled).map_err(|_| {
        OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Angka '{raw}' melebihi batas i64."),
        )
    })
}

fn strip_rupiah_prefix(raw: &str) -> &str {
    let s = raw.trim();
    if let Some(rest) = s
        .strip_prefix("Rp")
        .or_else(|| s.strip_prefix("rp"))
        .or_else(|| s.strip_prefix("RP"))
    {
        rest.trim_start().trim_start_matches('.').trim_start()
    } else {
        s
    }
}

fn is_ascii_digits(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())
}

fn is_dot_thousands(s: &str) -> bool {
    let mut parts = s.split('.');
    let Some(first) = parts.next() else {
        return false;
    };
    let rest: Vec<&str> = parts.collect();
    if rest.is_empty() {
        return false;
    }
    // Reject leading zero so decimals like "0.500" are never misread as 500.
    (1..=3).contains(&first.len())
        && !first.starts_with('0')
        && first.chars().all(|c| c.is_ascii_digit())
        && rest
            .iter()
            .all(|p| p.len() == 3 && p.chars().all(|c| c.is_ascii_digit()))
}

fn count_power_of_ten(scale: i64) -> Result<usize, OcrCsvError> {
    let mut n = scale;
    let mut digits = 0usize;
    while n > 1 && n % 10 == 0 {
        n /= 10;
        digits += 1;
    }
    if n != 1 {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Skala desimal harus kelipatan pangkat 10.",
        ));
    }
    Ok(digits)
}

/// Formats an integer Rupiah value with dot thousand separators (e.g. `17500` -> `"Rp17.500"`).
pub fn format_rupiah(amount: i64) -> String {
    let sign = if amount < 0 { "-" } else { "" };
    let digits = amount.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 3);
    for (i, ch) in digits.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    format!("{sign}Rp{formatted}")
}

/// Converts a scaled unit price (`Rp/g` or `Rp/ml` scaled by `PRICE_SCALE`) to integer `Rp/kg` or `Rp/l`.
pub fn scaled_price_to_per_kilo(price_per_base_scaled: i64) -> i64 {
    let num = (price_per_base_scaled as i128) * 1_000;
    let half = (PRICE_SCALE as i128) / 2;
    let rounded = if num >= 0 {
        (num + half) / (PRICE_SCALE as i128)
    } else {
        (num - half) / (PRICE_SCALE as i128)
    };
    i64::try_from(rounded).unwrap_or(if rounded < 0 { i64::MIN } else { i64::MAX })
}

/// Divides a `PRICE_SCALE` unit price by `factor` using round-half-away-from-zero.
pub(crate) fn divide_scaled_price(price_scaled: i64, factor: i64) -> Result<i64, OcrCsvError> {
    if factor <= 0 {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Faktor konversi satuan harus lebih besar dari nol.",
        ));
    }
    let den = factor as i128;
    let num = price_scaled as i128;
    let half = den / 2;
    let rounded = if num >= 0 {
        (num + half) / den
    } else {
        (num - half) / den
    };
    if rounded <= 0 {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Harga per satuan dasar terlalu kecil setelah konversi.",
        ));
    }
    i64::try_from(rounded)
        .map_err(|_| OcrCsvError::new(ErrorCode::InvalidInput, "Harga satuan melebihi batas i64."))
}
