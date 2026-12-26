use crate::error::{ErrorCode, OcrCsvError, has_unsafe_chars, validate_iso_date};
use crate::models::{CandidateMatch, DraftStatus, ProfileContext, normalize_key};
use crate::units::{
    BaseUnit, PRICE_SCALE, QTY_SCALE, Unit, convert_to_base_scaled, format_rupiah,
    parse_rupiah_int, parse_scaled_decimal, parse_unit, scaled_price_to_per_kilo,
    unit_price_per_base_scaled,
};
use serde::{Deserialize, Serialize};

/// Seam for OCR / vision receipt adapters. Production uses an external OCR model;
/// tests and synthetic demos use `SyntheticSvgReceiptExtractor` or fakes.
pub trait ReceiptExtractor {
    fn extract(&self, bytes: &[u8]) -> Result<ReceiptExtraction, OcrCsvError>;
}

/// Raw structured output extracted from a receipt image before business validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptExtraction {
    pub receipt_number: Option<String>,
    pub receipt_date: Option<String>,
    pub supplier_name: Option<String>,
    pub item_name: Option<String>,
    pub quantity_raw: Option<String>,
    pub unit_raw: Option<String>,
    pub unit_price_rp: Option<i64>,
    pub line_total_rp: Option<i64>,
    pub receipt_total_rp: Option<i64>,
    pub raw_lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrPurchaseImpact {
    pub cash_before_rp: i64,
    pub cash_after_rp: i64,
    pub stock_before_base_scaled: i64,
    pub stock_after_base_scaled: i64,
    pub base_unit: BaseUnit,
    pub active_base_unit_price_scaled: i64,
    pub requires_separate_hpp_approval: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcrPurchaseDraft {
    pub id: String,
    pub profile_id: String,
    pub version: u32,
    pub status: DraftStatus,
    pub receipt_number: Option<String>,
    pub receipt_date: Option<String>,
    pub supplier_id: Option<String>,
    pub supplier_name: Option<String>,
    pub ingredient_id: Option<String>,
    pub ingredient_name: Option<String>,
    pub quantity_scaled: i64,
    pub unit: Unit,
    pub quantity_base_scaled: i64,
    pub base_unit: BaseUnit,
    pub total_price_rp: i64,
    pub unit_price_per_base_scaled: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_price_per_kg_rp: Option<i64>,
    pub cash_account_id: String,
    pub receipt_total_rp: Option<i64>,
    pub total_discrepancy_rp: i64,
    pub needs_correction: bool,
    pub uncertain_fields: Vec<String>,
    pub candidates: Vec<CandidateMatch>,
    pub warnings: Vec<String>,
    pub impact: Option<OcrPurchaseImpact>,
    pub raw_extraction: ReceiptExtraction,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct OcrDraftPatch {
    pub supplier_id: Option<String>,
    pub ingredient_id: Option<String>,
    pub quantity_scaled: Option<i64>,
    pub unit: Option<Unit>,
    pub total_price_rp: Option<i64>,
    pub cash_account_id: Option<String>,
    pub receipt_date: Option<String>,
    pub receipt_number: Option<String>,
}

/// Deterministic extractor for INVOA's synthetic SVG receipt fixtures (`<text>...</text>`).
pub struct SyntheticSvgReceiptExtractor;

impl ReceiptExtractor for SyntheticSvgReceiptExtractor {
    fn extract(&self, bytes: &[u8]) -> Result<ReceiptExtraction, OcrCsvError> {
        let text = std::str::from_utf8(bytes)
            .map_err(|_| OcrCsvError::ocr_unavailable("berkas bukan UTF-8 SVG yang valid"))?;
        if !text.contains("<svg") {
            return Err(OcrCsvError::ocr_unavailable(
                "format berkas bukan SVG sintetis yang didukung",
            ));
        }

        let lines = extract_svg_text_nodes(text);
        if lines.is_empty() {
            return Err(OcrCsvError::ocr_unavailable(
                "tidak ada teks yang dapat dibaca dari bon",
            ));
        }

        let mut receipt_number = None;
        let mut receipt_date = None;
        let mut supplier_name = lines.first().cloned();
        let mut item_name = None;
        let mut quantity_raw = None;
        let mut unit_raw = None;
        let mut unit_price_rp = None;
        let mut line_total_rp = None;
        let mut receipt_total_rp = None;

        for (idx, line) in lines.iter().enumerate() {
            if let Some(rest) = strip_label(line, "No. Bon") {
                receipt_number = Some(rest.to_string());
                continue;
            }
            if let Some(rest) = strip_label(line, "Tanggal") {
                receipt_date = Some(rest.to_string());
                continue;
            }
            if let Some((qty, unit, price)) = parse_qty_price_line(line) {
                quantity_raw = Some(qty);
                unit_raw = Some(unit);
                unit_price_rp = Some(price);
                line_total_rp = lines
                    .get(idx + 1)
                    .and_then(|next| parse_rupiah_int(next).ok());
                if idx > 0 {
                    let prev = &lines[idx - 1];
                    if !prev.contains(':') {
                        item_name = Some(prev.clone());
                    }
                }
                continue;
            }
            if line.eq_ignore_ascii_case("TOTAL")
                && let Some(next) = lines.get(idx + 1)
                && let Ok(val) = parse_rupiah_int(next)
            {
                receipt_total_rp = Some(val);
            }
        }

        if let Some(first) = &supplier_name
            && (first.contains(':') || first.eq_ignore_ascii_case("TOTAL"))
        {
            supplier_name = None;
        }

        Ok(ReceiptExtraction {
            receipt_number,
            receipt_date,
            supplier_name,
            item_name,
            quantity_raw,
            unit_raw,
            unit_price_rp,
            line_total_rp,
            receipt_total_rp,
            raw_lines: lines,
        })
    }
}

/// Converts receipt bytes into an editable purchase draft without mutating cash or stock.
pub fn extract_purchase_draft(
    draft_id: impl Into<String>,
    bytes: &[u8],
    ctx: &ProfileContext,
    extractor: &dyn ReceiptExtractor,
) -> Result<OcrPurchaseDraft, OcrCsvError> {
    if bytes.is_empty() {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Berkas bon tidak boleh kosong.",
        ));
    }
    let extraction = extractor.extract(bytes)?;
    build_draft_from_extraction(draft_id.into(), extraction, ctx)
}

fn build_draft_from_extraction(
    id: String,
    extraction: ReceiptExtraction,
    ctx: &ProfileContext,
) -> Result<OcrPurchaseDraft, OcrCsvError> {
    let mut uncertain_fields = Vec::new();
    let mut candidates = Vec::new();
    let mut warnings = Vec::new();

    for line in &extraction.raw_lines {
        if has_unsafe_chars(line) {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                "Teks bon mengandung karakter kontrol atau BiDi tidak diizinkan.",
            ));
        }
    }
    for field in [
        extraction.receipt_number.as_deref(),
        extraction.receipt_date.as_deref(),
        extraction.supplier_name.as_deref(),
        extraction.item_name.as_deref(),
        extraction.quantity_raw.as_deref(),
        extraction.unit_raw.as_deref(),
    ]
    .into_iter()
    .flatten()
    {
        if has_unsafe_chars(field) {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                "Data hasil baca bon mengandung karakter kontrol atau BiDi tidak diizinkan.",
            ));
        }
    }

    let (supplier_id, supplier_name) = match extraction.supplier_name.as_deref() {
        Some(name) => {
            let matches: Vec<_> = ctx
                .partners
                .iter()
                .filter(|p| {
                    matches!(p.role.as_str(), "supplier" | "both")
                        && normalize_key(&p.name) == normalize_key(name)
                })
                .collect();
            if matches.len() == 1 {
                (Some(matches[0].id.clone()), Some(matches[0].name.clone()))
            } else {
                uncertain_fields.push("supplier_id".to_string());
                for p in ctx
                    .partners
                    .iter()
                    .filter(|p| matches!(p.role.as_str(), "supplier" | "both"))
                {
                    candidates.push(CandidateMatch {
                        id: p.id.clone(),
                        label: p.name.clone(),
                        meta: Some("Pemasok".to_string()),
                    });
                }
                (None, Some(name.to_string()))
            }
        }
        None => {
            uncertain_fields.push("supplier_id".to_string());
            (None, None)
        }
    };

    let (ingredient_id, ingredient_name, base_unit) = match extraction.item_name.as_deref() {
        Some(item) if !normalize_key(item).is_empty() => {
            let needle = normalize_key(item);
            let exact: Vec<_> = ctx
                .ingredients
                .iter()
                .filter(|i| normalize_key(&i.name) == needle)
                .collect();
            let matched_pool: Vec<_> = if exact.is_empty() {
                ctx.ingredients
                    .iter()
                    .filter(|i| {
                        normalize_key(&i.name).contains(&needle)
                            || needle.contains(&normalize_key(&i.name))
                    })
                    .collect()
            } else {
                exact
            };
            if matched_pool.len() == 1 {
                (
                    Some(matched_pool[0].id.clone()),
                    Some(matched_pool[0].name.clone()),
                    matched_pool[0].base_unit,
                )
            } else {
                uncertain_fields.push("ingredient_id".to_string());
                let pool: Vec<_> = if matched_pool.is_empty() {
                    ctx.ingredients.iter().collect()
                } else {
                    matched_pool
                };
                for ing in pool.into_iter().take(8) {
                    candidates.push(CandidateMatch {
                        id: ing.id.clone(),
                        label: ing.name.clone(),
                        meta: Some(format!("Satuan dasar: {}", ing.base_unit.as_str())),
                    });
                }
                (None, Some(item.to_string()), BaseUnit::G)
            }
        }
        _ => {
            uncertain_fields.push("ingredient_id".to_string());
            (None, None, BaseUnit::G)
        }
    };

    let unit = match extraction.unit_raw.as_deref().map(parse_unit) {
        Some(Ok(u)) => u,
        _ => {
            uncertain_fields.push("unit".to_string());
            match base_unit {
                BaseUnit::G => Unit::G,
                BaseUnit::Ml => Unit::Ml,
                BaseUnit::Pcs => Unit::Pcs,
            }
        }
    };

    let quantity_scaled = match extraction
        .quantity_raw
        .as_deref()
        .map(|q| parse_scaled_decimal(q, QTY_SCALE))
    {
        Some(Ok(q)) if q > 0 => q,
        _ => {
            uncertain_fields.push("quantity".to_string());
            0
        }
    };

    let quantity_base_scaled = if quantity_scaled > 0 {
        match convert_to_base_scaled(quantity_scaled, unit, base_unit) {
            Ok(v) => v,
            Err(_) => {
                uncertain_fields.push("unit".to_string());
                0
            }
        }
    } else {
        0
    };

    let computed_line_total = match (extraction.unit_price_rp, quantity_scaled > 0) {
        (Some(price), true) if price > 0 => {
            let num = (price as i128)
                .checked_mul(quantity_scaled as i128)
                .and_then(|v| v.checked_add((QTY_SCALE as i128) / 2))
                .ok_or_else(|| {
                    OcrCsvError::new(
                        ErrorCode::InvalidInput,
                        "Nominal perkalian kuantitas dan harga melebihi batas.",
                    )
                })?;
            i64::try_from(num / (QTY_SCALE as i128)).map_err(|_| {
                OcrCsvError::new(ErrorCode::InvalidInput, "Nominal item melebihi batas i64.")
            })?
        }
        _ => 0,
    };

    let total_price_rp = extraction
        .line_total_rp
        .or(extraction.receipt_total_rp)
        .unwrap_or(computed_line_total);

    if total_price_rp <= 0 {
        uncertain_fields.push("total_price_rp".to_string());
    }

    if let Some(line_total) = extraction.line_total_rp
        && computed_line_total > 0
        && line_total != computed_line_total
    {
        if !uncertain_fields.contains(&"total_price_rp".to_string()) {
            uncertain_fields.push("total_price_rp".to_string());
        }
        warnings.push(format!(
            "Total baris ({}) tidak cocok dengan jumlah x harga satuan ({}).",
            format_rupiah(line_total),
            format_rupiah(computed_line_total)
        ));
    }

    let total_discrepancy_rp = if let Some(receipt_total) = extraction.receipt_total_rp {
        let line_ref = extraction.line_total_rp.unwrap_or(computed_line_total);
        line_ref - receipt_total
    } else {
        0
    };
    if total_discrepancy_rp != 0 {
        if !uncertain_fields.contains(&"total_price_rp".to_string()) {
            uncertain_fields.push("total_price_rp".to_string());
        }
        warnings.push(format!(
            "Selisih nominal item terhadap total bon sebesar {}. Koreksi sebelum menyimpan.",
            format_rupiah(total_discrepancy_rp.abs())
        ));
    }

    match extraction.receipt_date.as_deref() {
        Some(date) if validate_iso_date(date).is_ok() => {}
        _ => {
            uncertain_fields.push("receipt_date".to_string());
        }
    }

    let (unit_price_per_base_scaled, unit_price_per_kg_rp, impact) = compute_pricing_and_impact(
        ingredient_id.as_deref(),
        quantity_base_scaled,
        base_unit,
        total_price_rp,
        &ctx.default_cash_account_id,
        ctx,
        &mut warnings,
    );

    let needs_correction = !uncertain_fields.is_empty();

    Ok(OcrPurchaseDraft {
        id,
        profile_id: ctx.profile_id.clone(),
        version: 1,
        status: DraftStatus::AwaitingApproval,
        receipt_number: extraction.receipt_number.clone(),
        receipt_date: extraction.receipt_date.clone(),
        supplier_id,
        supplier_name,
        ingredient_id,
        ingredient_name,
        quantity_scaled,
        unit,
        quantity_base_scaled,
        base_unit,
        total_price_rp,
        unit_price_per_base_scaled,
        unit_price_per_kg_rp,
        cash_account_id: ctx.default_cash_account_id.clone(),
        receipt_total_rp: extraction.receipt_total_rp,
        total_discrepancy_rp,
        needs_correction,
        uncertain_fields,
        candidates,
        warnings,
        impact,
        raw_extraction: extraction,
    })
}

fn compute_pricing_and_impact(
    ingredient_id: Option<&str>,
    quantity_base_scaled: i64,
    base_unit: BaseUnit,
    total_price_rp: i64,
    cash_account_id: &str,
    ctx: &ProfileContext,
    warnings: &mut Vec<String>,
) -> (i64, Option<i64>, Option<OcrPurchaseImpact>) {
    if total_price_rp <= 0 || quantity_base_scaled <= 0 {
        return (0, None, None);
    }
    let Ok(unit_price_scaled) = unit_price_per_base_scaled(total_price_rp, quantity_base_scaled)
    else {
        return (0, None, None);
    };
    let per_kilo = matches!(base_unit, BaseUnit::G | BaseUnit::Ml)
        .then(|| scaled_price_to_per_kilo(unit_price_scaled));

    let Some(ing_id) = ingredient_id else {
        return (unit_price_scaled, per_kilo, None);
    };
    let Some(ing) = ctx.find_ingredient(ing_id) else {
        return (unit_price_scaled, per_kilo, None);
    };
    let Some(cash) = ctx.find_cash_account(cash_account_id) else {
        return (unit_price_scaled, per_kilo, None);
    };

    let requires_separate_hpp_approval = unit_price_scaled != ing.base_unit_price_scaled;
    if requires_separate_hpp_approval {
        let label = match ing.base_unit {
            BaseUnit::G => format!(
                "Harga beli baru {}/kg berbeda dari harga dasar HPP aktif {}/kg.",
                format_rupiah(scaled_price_to_per_kilo(unit_price_scaled)),
                format_rupiah(scaled_price_to_per_kilo(ing.base_unit_price_scaled))
            ),
            BaseUnit::Ml => format!(
                "Harga beli baru {}/l berbeda dari harga dasar HPP aktif {}/l.",
                format_rupiah(scaled_price_to_per_kilo(unit_price_scaled)),
                format_rupiah(scaled_price_to_per_kilo(ing.base_unit_price_scaled))
            ),
            BaseUnit::Pcs => {
                let new_rounded = (unit_price_scaled + PRICE_SCALE / 2) / PRICE_SCALE;
                let active_rounded = (ing.base_unit_price_scaled + PRICE_SCALE / 2) / PRICE_SCALE;
                if new_rounded != active_rounded {
                    format!(
                        "Harga beli baru {}/pcs berbeda dari harga dasar HPP aktif {}/pcs.",
                        format_rupiah(new_rounded),
                        format_rupiah(active_rounded)
                    )
                } else {
                    format!(
                        "Harga beli baru Rp{:.2}/pcs berbeda dari harga dasar HPP aktif Rp{:.2}/pcs.",
                        (unit_price_scaled as f64) / (PRICE_SCALE as f64),
                        (ing.base_unit_price_scaled as f64) / (PRICE_SCALE as f64)
                    )
                }
            }
        };
        warnings.push(label);
    }

    let cash_after = cash.balance_rp.checked_sub(total_price_rp);
    let stock_after = ing.stock_base_scaled.checked_add(quantity_base_scaled);
    let impact = match (cash_after, stock_after) {
        (Some(cash_after_rp), Some(stock_after_base_scaled)) => Some(OcrPurchaseImpact {
            cash_before_rp: cash.balance_rp,
            cash_after_rp,
            stock_before_base_scaled: ing.stock_base_scaled,
            stock_after_base_scaled,
            base_unit: ing.base_unit,
            active_base_unit_price_scaled: ing.base_unit_price_scaled,
            requires_separate_hpp_approval,
        }),
        _ => None,
    };

    (unit_price_scaled, per_kilo, impact)
}

/// Applies user corrections to an OCR draft and returns a new versioned preview.
pub fn revise_ocr_draft(
    draft: &OcrPurchaseDraft,
    session_profile_id: &str,
    expected_version: u32,
    patch: OcrDraftPatch,
    ctx: &ProfileContext,
) -> Result<OcrPurchaseDraft, OcrCsvError> {
    if draft.profile_id != session_profile_id || ctx.profile_id != session_profile_id {
        return Err(OcrCsvError::forbidden_profile());
    }
    if draft.status != DraftStatus::AwaitingApproval {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Draft tidak lagi menunggu persetujuan.",
        ));
    }
    if draft.version != expected_version {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Versi draft OCR berubah. Muat ulang pratinjau terbaru.",
        ));
    }

    let unit_patched = patch.unit.is_some();
    let total_patched = patch.total_price_rp.is_some();
    let mut next = draft.clone();
    if let Some(date) = patch.receipt_date {
        validate_iso_date(&date)?;
        next.receipt_date = Some(date.trim().to_string());
    }
    if let Some(number) = patch.receipt_number {
        if number.trim().is_empty() || has_unsafe_chars(&number) {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                "Nomor bon tidak valid.",
            ));
        }
        next.receipt_number = Some(number.trim().to_string());
    }
    if let Some(supp_id) = patch.supplier_id {
        let supp = ctx.find_supplier(&supp_id).ok_or_else(|| {
            OcrCsvError::new(
                ErrorCode::NotFound,
                "Pemasok tidak ditemukan pada profil aktif.",
            )
        })?;
        next.supplier_id = Some(supp.id.clone());
        next.supplier_name = Some(supp.name.clone());
    }
    if let Some(ing_id) = patch.ingredient_id {
        let ing = ctx.find_ingredient(&ing_id).ok_or_else(|| {
            OcrCsvError::new(
                ErrorCode::NotFound,
                "Bahan tidak ditemukan pada profil aktif.",
            )
        })?;
        next.ingredient_id = Some(ing.id.clone());
        next.ingredient_name = Some(ing.name.clone());
        next.base_unit = ing.base_unit;
    }
    if let Some(cash_id) = patch.cash_account_id {
        if ctx.find_cash_account(&cash_id).is_none() {
            return Err(OcrCsvError::new(
                ErrorCode::NotFound,
                "Akun kas tidak ditemukan pada profil aktif.",
            ));
        }
        next.cash_account_id = cash_id;
    }
    if let Some(u) = patch.unit {
        next.unit = u;
    }
    if let Some(qty) = patch.quantity_scaled {
        if qty <= 0 {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                "Jumlah pembelian harus lebih besar dari nol.",
            ));
        }
        next.quantity_scaled = qty;
    }
    if let Some(total) = patch.total_price_rp {
        if total <= 0 {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                "Total harga pembelian harus lebih besar dari nol.",
            ));
        }
        next.total_price_rp = total;
    }

    next.quantity_base_scaled =
        convert_to_base_scaled(next.quantity_scaled, next.unit, next.base_unit)?;
    next.total_discrepancy_rp = next
        .receipt_total_rp
        .map(|rt| next.total_price_rp - rt)
        .unwrap_or(0);
    let prior_uncertain = draft.uncertain_fields.clone();
    next.warnings.clear();
    next.uncertain_fields.clear();
    next.candidates.clear();

    if next.supplier_id.is_none() {
        next.uncertain_fields.push("supplier_id".to_string());
    }
    if next.ingredient_id.is_none() {
        next.uncertain_fields.push("ingredient_id".to_string());
    }
    if !unit_patched && prior_uncertain.contains(&"unit".to_string()) {
        next.uncertain_fields.push("unit".to_string());
    }
    if next.quantity_base_scaled <= 0 {
        next.uncertain_fields.push("quantity".to_string());
    }
    if next.total_price_rp <= 0
        || (!total_patched && prior_uncertain.contains(&"total_price_rp".to_string()))
    {
        next.uncertain_fields.push("total_price_rp".to_string());
    }
    if !total_patched && next.total_discrepancy_rp != 0 {
        next.warnings.push(format!(
            "Selisih nominal item terhadap total bon sebesar {}. Koreksi sebelum menyimpan.",
            format_rupiah(next.total_discrepancy_rp.abs())
        ));
    }
    match next.receipt_date.as_deref() {
        Some(date) if validate_iso_date(date).is_ok() => {}
        _ => {
            next.uncertain_fields.push("receipt_date".to_string());
        }
    }

    let (price_scaled, per_kilo, impact) = compute_pricing_and_impact(
        next.ingredient_id.as_deref(),
        next.quantity_base_scaled,
        next.base_unit,
        next.total_price_rp,
        &next.cash_account_id,
        ctx,
        &mut next.warnings,
    );
    next.unit_price_per_base_scaled = price_scaled;
    next.unit_price_per_kg_rp = per_kilo;
    next.impact = impact;
    next.needs_correction = !next.uncertain_fields.is_empty();
    next.version = draft.version + 1;
    Ok(next)
}

/// Seam for atomic purchase approval persistence (PostgreSQL in production,
/// `InMemoryImportStore` in tests).
pub trait PurchaseApprovalSink {
    fn find_idempotent_purchase(
        &self,
        profile_id: &str,
        idempotency_key: &str,
    ) -> Option<OcrPurchaseDraft>;

    fn current_cash_balance_rp(&self, profile_id: &str, cash_account_id: &str) -> Option<i64>;

    fn commit_ocr_purchase(
        &mut self,
        draft: &OcrPurchaseDraft,
        idempotency_key: &str,
    ) -> Result<OcrPurchaseDraft, OcrCsvError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmOcrResult {
    pub replayed: bool,
    pub draft: OcrPurchaseDraft,
}

/// Validates profile isolation, version, readiness, idempotency, and balance before
/// delegating atomic mutation to `PurchaseApprovalSink`.
pub fn confirm_ocr_purchase(
    sink: &mut dyn PurchaseApprovalSink,
    draft: &OcrPurchaseDraft,
    session_profile_id: &str,
    expected_version: u32,
    idempotency_key: &str,
) -> Result<ConfirmOcrResult, OcrCsvError> {
    if draft.profile_id != session_profile_id {
        return Err(OcrCsvError::forbidden_profile());
    }
    let key = idempotency_key.trim();
    if key.is_empty() || key.len() > 128 || has_unsafe_chars(key) {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Idempotency-Key tidak valid.",
        ));
    }
    if let Some(previous) = sink.find_idempotent_purchase(session_profile_id, key) {
        if previous.id != draft.id || previous.version != expected_version {
            return Err(OcrCsvError::new(
                ErrorCode::DuplicateRequest,
                "Idempotency-Key sudah dipakai untuk draft atau versi lain.",
            ));
        }
        return Ok(ConfirmOcrResult {
            replayed: true,
            draft: previous,
        });
    }
    if draft.status != DraftStatus::AwaitingApproval {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Draft sudah diproses atau dibatalkan.",
        ));
    }
    if draft.version != expected_version {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Versi draft OCR berubah. Muat ulang pratinjau terbaru.",
        ));
    }
    if draft.needs_correction
        || draft.supplier_id.is_none()
        || draft.ingredient_id.is_none()
        || draft.quantity_base_scaled <= 0
        || draft.total_price_rp <= 0
    {
        return Err(OcrCsvError::new(
            ErrorCode::NeedsCorrection,
            "Draft bon masih memerlukan koreksi sebelum dapat disimpan.",
        ));
    }
    let impact = draft.impact.as_ref().ok_or_else(|| {
        OcrCsvError::new(
            ErrorCode::NeedsCorrection,
            "Dampak kas dan stok belum lengkap. Koreksi draft terlebih dahulu.",
        )
    })?;
    let live_balance = sink
        .current_cash_balance_rp(session_profile_id, &draft.cash_account_id)
        .ok_or_else(|| {
            OcrCsvError::new(
                ErrorCode::NotFound,
                "Akun kas tidak ditemukan pada profil aktif.",
            )
        })?;
    if live_balance != impact.cash_before_rp {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Saldo kas berubah sejak pratinjau dibuat. Tinjau ulang draft.",
        ));
    }
    let cash_after = live_balance
        .checked_sub(draft.total_price_rp)
        .ok_or_else(|| {
            OcrCsvError::new(
                ErrorCode::InvalidInput,
                "Nominal transaksi melebihi batas perhitungan kas.",
            )
        })?;
    if cash_after < 0 {
        return Err(OcrCsvError::new(
            ErrorCode::InsufficientBalance,
            "Saldo kas tidak mencukupi untuk pembelian ini.",
        ));
    }
    let committed = sink.commit_ocr_purchase(draft, key)?;
    Ok(ConfirmOcrResult {
        replayed: false,
        draft: committed,
    })
}

/// Cancels a pending OCR draft without mutating cash or stock.
pub fn cancel_ocr_draft(
    draft: &OcrPurchaseDraft,
    session_profile_id: &str,
    expected_version: u32,
) -> Result<OcrPurchaseDraft, OcrCsvError> {
    if draft.profile_id != session_profile_id {
        return Err(OcrCsvError::forbidden_profile());
    }
    if draft.status != DraftStatus::AwaitingApproval {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Draft tidak dapat dibatalkan karena statusnya sudah berubah.",
        ));
    }
    if draft.version != expected_version {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Versi draft berubah. Muat ulang pratinjau terbaru.",
        ));
    }
    let mut cancelled = draft.clone();
    cancelled.status = DraftStatus::Cancelled;
    Ok(cancelled)
}

fn extract_svg_text_nodes(svg: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(start) = rest.find("<text") {
        let after_tag = &rest[start..];
        let Some(open_end) = after_tag.find('>') else {
            break;
        };
        let content_start = &after_tag[open_end + 1..];
        let Some(close_start) = content_start.find("</text>") else {
            break;
        };
        let raw = unescape_xml(&content_start[..close_start]);
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            out.push(trimmed.to_string());
        }
        rest = &content_start[close_start + "</text>".len()..];
    }
    out
}

fn unescape_xml(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

fn strip_label<'a>(line: &'a str, label: &str) -> Option<&'a str> {
    let (lhs, rhs) = line.split_once(':')?;
    if normalize_key(lhs) == normalize_key(label) {
        Some(rhs.trim())
    } else {
        None
    }
}

fn parse_qty_price_line(line: &str) -> Option<(String, String, i64)> {
    let (lhs, rhs) = line.split_once(" x ").or_else(|| line.split_once(" X "))?;
    let mut parts = lhs.split_whitespace();
    let qty = parts.next()?.trim().to_string();
    let unit = parts.next()?.trim().to_string();
    let price = parse_rupiah_int(rhs.trim()).ok()?;
    Some((qty, unit, price))
}
