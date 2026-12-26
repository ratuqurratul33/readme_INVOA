use crate::error::{CalculationError, ErrorCode};
use serde::{Deserialize, Serialize};

/// Quantity scaling factor matching PostgreSQL NUMERIC(14,3).
pub const QTY_SCALE: i128 = 1_000;
/// Unit price scaling factor matching PostgreSQL NUMERIC(14,4).
pub const PRICE_SCALE: i128 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaseUnit {
    G,
    Ml,
    Pcs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    G,
    Kg,
    Ml,
    L,
    Pcs,
}

impl Unit {
    pub fn parse(raw: &str) -> Result<Self, CalculationError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "g" | "gr" | "gram" => Ok(Self::G),
            "kg" | "kilo" | "kilogram" => Ok(Self::Kg),
            "ml" | "mililiter" => Ok(Self::Ml),
            "l" | "lt" | "liter" => Ok(Self::L),
            "pcs" | "pc" | "buah" | "box" | "bungkus" | "porsi" => Ok(Self::Pcs),
            other => Err(CalculationError::new(
                ErrorCode::UnitMismatch,
                format!("Satuan '{other}' tidak dikenali atau belum didukung."),
            )),
        }
    }

    pub const fn base_unit(self) -> BaseUnit {
        match self {
            Self::G | Self::Kg => BaseUnit::G,
            Self::Ml | Self::L => BaseUnit::Ml,
            Self::Pcs => BaseUnit::Pcs,
        }
    }

    pub const fn factor_to_base(self) -> i128 {
        match self {
            Self::Kg | Self::L => 1_000,
            Self::G | Self::Ml | Self::Pcs => 1,
        }
    }
}

pub(crate) fn scale_f64(value: f64, scale: i128, label: &str) -> Result<i128, CalculationError> {
    if !value.is_finite() {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            format!("{label} harus berupa angka terbatas."),
        ));
    }
    let scaled = value * (scale as f64);
    if !scaled.is_finite() || scaled.abs() > (i64::MAX as f64) {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            format!("{label} berada di luar batas perhitungan."),
        ));
    }
    Ok(scaled.round() as i128)
}

pub(crate) fn div_round_half_up(
    numerator: i128,
    denominator: i128,
) -> Result<i128, CalculationError> {
    if denominator <= 0 {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            "Pembagi tidak boleh nol atau negatif.",
        ));
    }
    let half = denominator / 2;
    let adjusted = if numerator >= 0 {
        numerator.checked_add(half)
    } else {
        numerator.checked_sub(half)
    }
    .ok_or_else(|| {
        CalculationError::new(ErrorCode::InvalidInput, "Nilai perhitungan melebihi batas.")
    })?;
    Ok(adjusted / denominator)
}

pub(crate) fn div_ceil_positive(
    numerator: i128,
    denominator: i128,
) -> Result<i128, CalculationError> {
    if numerator < 0 || denominator <= 0 {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            "Pembagian ceiling hanya berlaku untuk nilai non-negatif dan pembagi positif.",
        ));
    }
    if numerator == 0 {
        return Ok(0);
    }
    let sum = numerator.checked_add(denominator - 1).ok_or_else(|| {
        CalculationError::new(ErrorCode::InvalidInput, "Nilai perhitungan melebihi batas.")
    })?;
    Ok(sum / denominator)
}

/// Converts a positive quantity into the target base unit scaled by `QTY_SCALE`.
pub fn convert_to_base_scaled(
    qty: f64,
    from: Unit,
    target_base: BaseUnit,
) -> Result<i128, CalculationError> {
    if !qty.is_finite() || qty <= 0.0 {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            "Jumlah bahan harus lebih besar dari nol.",
        ));
    }
    if from.base_unit() != target_base {
        return Err(CalculationError::new(
            ErrorCode::UnitMismatch,
            format!(
                "Satuan {:?} tidak kompatibel dengan satuan dasar {:?}.",
                from, target_base
            ),
        ));
    }
    let raw_scaled = scale_f64(qty, QTY_SCALE, "Jumlah bahan")?;
    if raw_scaled <= 0 {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            "Jumlah bahan terlalu kecil setelah pembulatan presisi 0,001.",
        ));
    }
    raw_scaled
        .checked_mul(from.factor_to_base())
        .ok_or_else(|| {
            CalculationError::new(ErrorCode::InvalidInput, "Jumlah bahan melebihi batas.")
        })
}

/// Computes rupiah price per base unit scaled by `PRICE_SCALE` (matches NUMERIC(14,4)).
pub fn unit_price_per_base_scaled(
    total_price_rp: i64,
    qty: f64,
    unit: Unit,
    target_base: BaseUnit,
) -> Result<i128, CalculationError> {
    if total_price_rp <= 0 {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            "Total harga pembelian harus lebih besar dari nol.",
        ));
    }
    let qty_base_scaled = convert_to_base_scaled(qty, unit, target_base)?;
    let numerator = (total_price_rp as i128)
        .checked_mul(QTY_SCALE)
        .and_then(|v| v.checked_mul(PRICE_SCALE))
        .ok_or_else(|| {
            CalculationError::new(ErrorCode::InvalidInput, "Nominal pembelian melebihi batas.")
        })?;
    div_round_half_up(numerator, qty_base_scaled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_compatible_units_to_scaled_base_quantity() {
        assert_eq!(
            convert_to_base_scaled(10.0, Unit::Kg, BaseUnit::G).unwrap(),
            10_000 * QTY_SCALE
        );
        assert_eq!(
            convert_to_base_scaled(1.5, Unit::L, BaseUnit::Ml).unwrap(),
            1_500 * QTY_SCALE
        );
        assert_eq!(
            convert_to_base_scaled(25.0, Unit::Pcs, BaseUnit::Pcs).unwrap(),
            25 * QTY_SCALE
        );
    }

    #[test]
    fn computes_exact_scaled_price_per_base_unit() {
        // 10 kg Rp175.000 -> Rp17.5000/g (175_000 scaled by PRICE_SCALE 10_000)
        assert_eq!(
            unit_price_per_base_scaled(175_000, 10.0, Unit::Kg, BaseUnit::G).unwrap(),
            175_000
        );
        // 1 kg Rp20.000 -> Rp20.0000/g (200_000 scaled)
        assert_eq!(
            unit_price_per_base_scaled(20_000, 1.0, Unit::Kg, BaseUnit::G).unwrap(),
            200_000
        );
    }

    #[test]
    fn parses_indonesian_and_english_unit_aliases() {
        assert_eq!(Unit::parse("Gram").unwrap(), Unit::G);
        assert_eq!(Unit::parse("gr").unwrap(), Unit::G);
        assert_eq!(Unit::parse("kilogram").unwrap(), Unit::Kg);
        assert_eq!(Unit::parse("mililiter").unwrap(), Unit::Ml);
        assert_eq!(Unit::parse("liter").unwrap(), Unit::L);
        assert_eq!(Unit::parse("buah").unwrap(), Unit::Pcs);
        assert_eq!(Unit::parse("box").unwrap(), Unit::Pcs);
        assert_eq!(Unit::parse("bungkus").unwrap(), Unit::Pcs);
        assert_eq!(
            Unit::parse("unknown").unwrap_err().code,
            ErrorCode::UnitMismatch
        );
    }

    #[test]
    fn rejects_unit_mismatch_and_invalid_numeric_inputs() {
        assert_eq!(
            convert_to_base_scaled(1.0, Unit::Kg, BaseUnit::Ml)
                .unwrap_err()
                .code,
            ErrorCode::UnitMismatch
        );
        assert_eq!(
            convert_to_base_scaled(0.0, Unit::G, BaseUnit::G)
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        assert_eq!(
            convert_to_base_scaled(f64::NAN, Unit::G, BaseUnit::G)
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        assert_eq!(
            convert_to_base_scaled(f64::INFINITY, Unit::G, BaseUnit::G)
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        assert_eq!(
            unit_price_per_base_scaled(0, 1.0, Unit::Kg, BaseUnit::G)
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
        assert_eq!(
            unit_price_per_base_scaled(-500, 1.0, Unit::Kg, BaseUnit::G)
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );
    }
}
