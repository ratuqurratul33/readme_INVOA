use crate::error::{ApiError, ErrorCode};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DraftStatus {
    AwaitingApproval,
    Approved,
    Cancelled,
    Expired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftImpact {
    pub cash_before_rp: i64,
    pub cash_after_rp: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock_before_base: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stock_after_base: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_hpp_rp: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub simulated_hpp_rp: Option<u64>,
    /// Always true when purchase price differs from active base price (BR-08/BR-09).
    pub requires_separate_hpp_approval: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DraftPlan {
    pub id: String,
    pub profile_id: String,
    pub version: u32,
    pub status: DraftStatus,
    pub action: String,
    pub summary: String,
    pub impact: DraftImpact,
}

/// Validates state transitions, profile isolation, optimistic version locking,
/// and idempotency before Ratu's database transaction executes.
#[derive(Default)]
pub struct IdempotencyLedger {
    processed: HashSet<(String, String)>,
}

impl IdempotencyLedger {
    /// Checks whether `(profile_id, idempotency_key)` was already committed.
    /// Returns `Ok(true)` if newly claimed, `Ok(false)` if safely replayed.
    pub fn claim(&mut self, profile_id: &str, idempotency_key: &str) -> Result<bool, ApiError> {
        let key = idempotency_key.trim();
        if key.is_empty() || key.len() > 128 {
            return Err(ApiError::new(
                ErrorCode::InvalidInput,
                "Idempotency-Key tidak valid.",
            ));
        }
        Ok(self.processed.insert((profile_id.to_string(), key.to_string())))
    }
}

pub fn validate_approval(
    plan: &DraftPlan,
    session_profile_id: &str,
    expected_version: u32,
    current_cash_rp: i64,
) -> Result<(), ApiError> {
    if plan.profile_id != session_profile_id {
        return Err(ApiError::forbidden_profile());
    }
    if plan.status == DraftStatus::Cancelled {
        return Err(ApiError::new(
            ErrorCode::ConflictVersion,
            "Rencana sudah dibatalkan.",
        ));
    }
    if plan.status == DraftStatus::Expired {
        return Err(ApiError::new(
            ErrorCode::ConflictVersion,
            "Pratinjau sudah kedaluwarsa. Buat ulang pratinjau sebelum menyimpan.",
        ));
    }
    if plan.version != expected_version {
        return Err(ApiError::new(
            ErrorCode::ConflictVersion,
            "Versi draft berubah. Muat ulang pratinjau terbaru.",
        ));
    }
    if plan.impact.cash_after_rp < 0 || current_cash_rp != plan.impact.cash_before_rp {
        return Err(if plan.impact.cash_after_rp < 0 {
            ApiError::new(
                ErrorCode::InsufficientBalance,
                "Saldo kas tidak mencukupi untuk transaksi ini.",
            )
        } else {
            ApiError::new(
                ErrorCode::ConflictVersion,
                "Saldo kas berubah sejak pratinjau dibuat. Tinjau ulang draft.",
            )
        });
    }
    Ok(())
}

/// Computes simulated unit purchase price in base unit (e.g. kg -> g) without mutating
/// the active HPP base price.
pub fn preview_purchase_impact(
    cash_before_rp: i64,
    stock_before_base: i64,
    qty_base: i64,
    total_price_rp: i64,
    active_base_unit_price_rp: u64,
) -> Result<(DraftImpact, u64), ApiError> {
    if qty_base <= 0 || total_price_rp <= 0 {
        return Err(ApiError::new(
            ErrorCode::InvalidInput,
            "Jumlah dan nominal pembelian harus lebih besar dari nol.",
        ));
    }
    let simulated_unit_price =
        ((total_price_rp as u128) * 1000 + (qty_base as u128) / 2) / (qty_base as u128);
    // Return rounded per-kg equivalent when active_base is per-kg (or integer base unit price)
    let per_unit = ((total_price_rp as u128) + (qty_base as u128) / 2) / (qty_base as u128);
    let differs = (per_unit as u64) != active_base_unit_price_rp
        || (simulated_unit_price as u64) != active_base_unit_price_rp * 1000;

    let impact = DraftImpact {
        cash_before_rp,
        cash_after_rp: cash_before_rp - total_price_rp,
        stock_before_base: Some(stock_before_base),
        stock_after_base: Some(stock_before_base + qty_base),
        active_hpp_rp: Some(active_base_unit_price_rp),
        simulated_hpp_rp: Some(per_unit as u64),
        requires_separate_hpp_approval: differs,
    };
    Ok((impact, simulated_unit_price as u64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mochi_hipud_purchase_preserves_base_price_and_guards_double_submit() {
        // Seed: saldo Rp1.000.000, gula 5 kg (5000 g), harga dasar Rp15.000/kg (Rp15/g)
        // Beli 10 kg (10000 g) senilai Rp175.000 -> Rp17.500/kg (Rp17,5/g)
        let (impact, per_kg) =
            preview_purchase_impact(1_000_000, 5_000, 10_000, 175_000, 15).unwrap();
        assert_eq!(impact.cash_after_rp, 825_000);
        assert_eq!(impact.stock_after_base, Some(15_000));
        assert_eq!(per_kg, 17_500);
        assert!(impact.requires_separate_hpp_approval);

        let plan = DraftPlan {
            id: "draft_01".into(),
            profile_id: "profile_mochi_hipud_demo".into(),
            version: 1,
            status: DraftStatus::AwaitingApproval,
            action: "prepare_purchase_draft".into(),
            summary: "Beli Gula Pasir 10 kg seharga Rp175.000".into(),
            impact,
        };
        assert!(validate_approval(&plan, "profile_mochi_hipud_demo", 1, 1_000_000).is_ok());
        assert_eq!(
            validate_approval(&plan, "other_profile", 1, 1_000_000)
                .unwrap_err()
                .code,
            ErrorCode::ForbiddenProfile
        );
        assert_eq!(
            validate_approval(&plan, "profile_mochi_hipud_demo", 2, 1_000_000)
                .unwrap_err()
                .code,
            ErrorCode::ConflictVersion
        );

        let mut ledger = IdempotencyLedger::default();
        assert_eq!(ledger.claim("profile_mochi_hipud_demo", "idem_1"), Ok(true));
        assert_eq!(ledger.claim("profile_mochi_hipud_demo", "idem_1"), Ok(false));
    }

    #[test]
    fn rejects_insufficient_cash_and_expired_or_stale_balance() {
        let (impact, _) = preview_purchase_impact(100_000, 5_000, 10_000, 175_000, 15).unwrap();
        let mut plan = DraftPlan {
            id: "draft_02".into(),
            profile_id: "p1".into(),
            version: 1,
            status: DraftStatus::AwaitingApproval,
            action: "prepare_purchase_draft".into(),
            summary: "test".into(),
            impact,
        };
        assert_eq!(
            validate_approval(&plan, "p1", 1, 100_000).unwrap_err().code,
            ErrorCode::InsufficientBalance
        );
        plan.status = DraftStatus::Expired;
        assert_eq!(
            validate_approval(&plan, "p1", 1, 100_000).unwrap_err().code,
            ErrorCode::ConflictVersion
        );
    }
}
