use invoa_ocr_csv::{
    BaseUnit, CashAccountSnapshot, DraftStatus, ErrorCode, InMemoryImportStore, IngredientSnapshot,
    MenuSnapshot, OcrCsvError, OcrDraftPatch, PartnerSnapshot, ProfileContext, QTY_SCALE,
    ReceiptExtraction, ReceiptExtractor, SyntheticSvgReceiptExtractor, Unit, cancel_ocr_draft,
    confirm_ocr_purchase, extract_purchase_draft, revise_ocr_draft,
};
use std::collections::HashSet;

fn mochi_hipud_context() -> ProfileContext {
    ProfileContext {
        profile_id: "profile_mochi_hipud_demo".into(),
        partners: vec![
            PartnerSnapshot {
                id: "partner_cust_sari".into(),
                role: "customer".into(),
                name: "Bu Sari".into(),
                phone: Some("081200000001".into()),
            },
            PartnerSnapshot {
                id: "partner_supp_jaya".into(),
                role: "supplier".into(),
                name: "Toko Bahan Jaya".into(),
                phone: Some("081200000010".into()),
            },
        ],
        cash_accounts: vec![CashAccountSnapshot {
            id: "cash_kas_utama".into(),
            name: "Kas Utama".into(),
            balance_rp: 1_000_000,
        }],
        default_cash_account_id: "cash_kas_utama".into(),
        ingredients: vec![
            IngredientSnapshot {
                id: "ing_gula".into(),
                name: "Gula Pasir".into(),
                category: "Bahan".into(),
                base_unit: BaseUnit::G,
                stock_base_scaled: 5_000 * QTY_SCALE,
                base_unit_price_scaled: 150_000,
                latest_purchase_price_scaled: 150_000,
            },
            IngredientSnapshot {
                id: "ing_tepung_ketan".into(),
                name: "Tepung Ketan".into(),
                category: "Bahan".into(),
                base_unit: BaseUnit::G,
                stock_base_scaled: 3_000 * QTY_SCALE,
                base_unit_price_scaled: 220_000,
                latest_purchase_price_scaled: 220_000,
            },
            IngredientSnapshot {
                id: "ing_box".into(),
                name: "Box Mochi Isi 6".into(),
                category: "Kemasan".into(),
                base_unit: BaseUnit::Pcs,
                stock_base_scaled: 100 * QTY_SCALE,
                base_unit_price_scaled: 15_000_000,
                latest_purchase_price_scaled: 15_000_000,
            },
        ],
        menus: vec![MenuSnapshot {
            id: "menu_mochi_original".into(),
            name: "Mochi Original Box".into(),
        }],
        existing_customer_names: HashSet::from(["bu sari".into(), "kak dini".into()]),
        existing_material_names: HashSet::from([
            "gula pasir".into(),
            "tepung ketan".into(),
            "box mochi isi 6".into(),
        ]),
        existing_recipe_keys: HashSet::from([
            "mochi original box::gula pasir".into(),
            "mochi original box::tepung ketan".into(),
        ]),
        existing_invoice_keys: HashSet::new(),
        existing_expense_keys: HashSet::new(),
        existing_batch_fingerprints: HashSet::new(),
    }
}

#[test]
fn extracts_bon_gula_10kg_into_verified_mochi_hipud_purchase_draft() {
    let svg = include_bytes!("fixtures/bon-gula-10kg.svg");
    let expected: serde_json::Value =
        serde_json::from_str(include_str!("fixtures/bon-gula-10kg.expected.json")).unwrap();
    let ctx = mochi_hipud_context();
    let extractor = SyntheticSvgReceiptExtractor;

    let draft = extract_purchase_draft("ocr_bon_01", svg, &ctx, &extractor).unwrap();

    assert_eq!(draft.id, "ocr_bon_01");
    assert_eq!(draft.profile_id, "profile_mochi_hipud_demo");
    assert_eq!(draft.version, 1);
    assert_eq!(draft.status, DraftStatus::AwaitingApproval);
    assert_eq!(
        draft.receipt_number.as_deref(),
        expected["receipt_number"].as_str()
    );
    assert_eq!(
        draft.receipt_date.as_deref(),
        expected["receipt_date"].as_str()
    );
    assert_eq!(
        draft.supplier_id.as_deref(),
        expected["supplier_id"].as_str()
    );
    assert_eq!(
        draft.ingredient_id.as_deref(),
        expected["ingredient_id"].as_str()
    );
    assert_eq!(draft.quantity_scaled, 10_000);
    assert_eq!(draft.unit, Unit::Kg);
    assert_eq!(draft.quantity_base_scaled, 10_000_000);
    assert_eq!(draft.total_price_rp, 175_000);
    assert_eq!(draft.unit_price_per_base_scaled, 175_000);
    assert_eq!(draft.unit_price_per_kg_rp, Some(17_500));
    assert_eq!(draft.cash_account_id, "cash_kas_utama");
    assert_eq!(draft.total_discrepancy_rp, 0);
    assert!(!draft.needs_correction);

    let impact = draft.impact.as_ref().expect("impact must be computed");
    assert_eq!(impact.cash_before_rp, 1_000_000);
    assert_eq!(impact.cash_after_rp, 825_000);
    assert_eq!(impact.stock_before_base_scaled, 5_000_000);
    assert_eq!(impact.stock_after_base_scaled, 15_000_000);
    assert_eq!(impact.active_base_unit_price_scaled, 150_000);
    assert!(impact.requires_separate_hpp_approval);
    assert_eq!(
        draft.warnings,
        vec![
            expected["expected_warnings"][0]
                .as_str()
                .unwrap()
                .to_string()
        ]
    );
}

struct StaticExtractor(Result<ReceiptExtraction, OcrCsvError>);

impl ReceiptExtractor for StaticExtractor {
    fn extract(&self, _bytes: &[u8]) -> Result<ReceiptExtraction, OcrCsvError> {
        self.0.clone()
    }
}

#[test]
fn flags_ambiguous_ingredient_and_total_discrepancy_and_blocks_confirm() {
    let mut ctx = mochi_hipud_context();
    ctx.ingredients.push(IngredientSnapshot {
        id: "ing_gula_aren".into(),
        name: "Gula Aren".into(),
        category: "Bahan".into(),
        base_unit: BaseUnit::G,
        stock_base_scaled: 2_000 * QTY_SCALE,
        base_unit_price_scaled: 250_000,
        latest_purchase_price_scaled: 250_000,
    });

    let extractor = StaticExtractor(Ok(ReceiptExtraction {
        receipt_number: Some("TBJ-AMB-01".into()),
        receipt_date: Some("2026-12-24".into()),
        supplier_name: Some("Toko Bahan Jaya".into()),
        item_name: Some("Gula".into()),
        quantity_raw: Some("10".into()),
        unit_raw: Some("kg".into()),
        unit_price_rp: Some(17_500),
        line_total_rp: Some(170_000),
        receipt_total_rp: Some(175_000),
        raw_lines: vec!["Toko Bahan Jaya".into(), "Gula".into()],
    }));

    let draft = extract_purchase_draft("ocr_amb_01", b"dummy", &ctx, &extractor).unwrap();
    assert!(draft.needs_correction);
    assert!(draft.ingredient_id.is_none());
    assert!(
        draft
            .uncertain_fields
            .contains(&"ingredient_id".to_string())
    );
    assert!(
        draft
            .uncertain_fields
            .contains(&"total_price_rp".to_string())
    );
    assert_eq!(draft.candidates.len(), 2);
    assert_eq!(draft.total_discrepancy_rp, -5_000);

    let mut store = InMemoryImportStore::new(ctx.clone());
    let err = confirm_ocr_purchase(
        &mut store,
        &draft,
        "profile_mochi_hipud_demo",
        1,
        "idem_amb_01",
    )
    .unwrap_err();
    assert_eq!(err.code, ErrorCode::NeedsCorrection);
    assert_eq!(store.cash_balance_rp("cash_kas_utama"), Some(1_000_000));
}

#[test]
fn extractor_failure_returns_recoverable_error_with_manual_hint() {
    let ctx = mochi_hipud_context();
    let extractor = StaticExtractor(Err(OcrCsvError::ocr_unavailable("timeout")));
    let err = extract_purchase_draft("ocr_fail_01", b"img", &ctx, &extractor).unwrap_err();
    assert_eq!(err.code, ErrorCode::OcrUnavailable);
    assert!(err.recoverable);
    assert!(err.hint.as_deref().unwrap_or("").contains("manual"));
}

#[test]
fn revise_cancel_and_confirm_enforce_idempotency_br08_and_profile_isolation() {
    let svg = include_bytes!("fixtures/bon-gula-10kg.svg");
    let ctx = mochi_hipud_context();
    let extractor = SyntheticSvgReceiptExtractor;
    let draft = extract_purchase_draft("ocr_bon_02", svg, &ctx, &extractor).unwrap();

    // Cancel keeps cash and stock untouched.
    let cancelled = cancel_ocr_draft(&draft, "profile_mochi_hipud_demo", 1).unwrap();
    assert_eq!(cancelled.status, DraftStatus::Cancelled);

    // Cross-profile revise must fail closed.
    let cross_err = revise_ocr_draft(
        &draft,
        "profile_other_shop",
        1,
        OcrDraftPatch::default(),
        &ctx,
    )
    .unwrap_err();
    assert_eq!(cross_err.code, ErrorCode::ForbiddenProfile);

    let v2 = revise_ocr_draft(
        &draft,
        "profile_mochi_hipud_demo",
        1,
        OcrDraftPatch {
            quantity_scaled: Some(8_000),
            total_price_rp: Some(140_000),
            ..Default::default()
        },
        &ctx,
    )
    .unwrap();
    assert_eq!(v2.version, 2);
    assert_eq!(v2.impact.as_ref().unwrap().cash_after_rp, 860_000);
    assert_eq!(
        v2.impact.as_ref().unwrap().stock_after_base_scaled,
        13_000 * QTY_SCALE
    );

    let v3 = revise_ocr_draft(
        &v2,
        "profile_mochi_hipud_demo",
        2,
        OcrDraftPatch {
            quantity_scaled: Some(10_000),
            total_price_rp: Some(175_000),
            ..Default::default()
        },
        &ctx,
    )
    .unwrap();
    assert_eq!(v3.version, 3);
    assert!(!v3.needs_correction);

    // Stale expected_version rejected.
    let stale_err = revise_ocr_draft(
        &v3,
        "profile_mochi_hipud_demo",
        1,
        OcrDraftPatch::default(),
        &ctx,
    )
    .unwrap_err();
    assert_eq!(stale_err.code, ErrorCode::ConflictVersion);

    let mut store = InMemoryImportStore::new(ctx);

    let err_cross =
        confirm_ocr_purchase(&mut store, &v3, "other_profile", 3, "idem_ocr_1").unwrap_err();
    assert_eq!(err_cross.code, ErrorCode::ForbiddenProfile);

    // First confirm updates cash, stock, latest_purchase_price, NOT base_unit_price (BR-08).
    let res1 =
        confirm_ocr_purchase(&mut store, &v3, "profile_mochi_hipud_demo", 3, "idem_ocr_1").unwrap();
    assert!(!res1.replayed);
    assert_eq!(res1.draft.status, DraftStatus::Approved);
    assert_eq!(store.cash_balance_rp("cash_kas_utama"), Some(825_000));
    let gula = store.ingredient("ing_gula").unwrap();
    assert_eq!(gula.stock_base_scaled, 15_000 * QTY_SCALE);
    assert_eq!(gula.latest_purchase_price_scaled, 175_000);
    assert_eq!(gula.base_unit_price_scaled, 150_000);
    assert_eq!(store.purchases.len(), 1);
    assert_eq!(store.cash_movements.len(), 1);
    assert_eq!(store.stock_movements.len(), 1);
    assert_eq!(store.stock_movements[0].source_type, "purchase");
    assert_eq!(store.price_histories.len(), 1);
    assert_eq!(store.price_histories[0].price_kind, "purchase_history");
    assert_eq!(store.audit_logs.len(), 1);
    assert_eq!(store.audit_logs[0].source_channel, "ocr");
    assert_eq!(store.audit_logs[0].entity_type, "purchase");

    // Second confirm with same Idempotency-Key replays safely with zero duplicate mutation.
    let res2 =
        confirm_ocr_purchase(&mut store, &v3, "profile_mochi_hipud_demo", 3, "idem_ocr_1").unwrap();
    assert!(res2.replayed);
    assert_eq!(store.cash_balance_rp("cash_kas_utama"), Some(825_000));
    assert_eq!(
        store.ingredient("ing_gula").unwrap().stock_base_scaled,
        15_000 * QTY_SCALE
    );
    assert_eq!(store.purchases.len(), 1);
    assert_eq!(store.cash_movements.len(), 1);

    // Re-confirming an already-approved draft with a NEW Idempotency-Key must be rejected.
    let err_new_key = confirm_ocr_purchase(
        &mut store,
        &res1.draft,
        "profile_mochi_hipud_demo",
        3,
        "idem_ocr_2",
    )
    .unwrap_err();
    assert_eq!(err_new_key.code, ErrorCode::ConflictVersion);

    // Re-uploading the same supplier + receipt number under a new draft ID and key is rejected.
    let dup_draft = extract_purchase_draft("ocr_bon_dup", svg, &store.context, &extractor).unwrap();
    let err_dup_bon = confirm_ocr_purchase(
        &mut store,
        &dup_draft,
        "profile_mochi_hipud_demo",
        1,
        "idem_ocr_dup_bon",
    )
    .unwrap_err();
    assert_eq!(err_dup_bon.code, ErrorCode::DuplicateRequest);
}

#[test]
fn retains_invalid_receipt_date_and_detects_line_math_mismatch_across_revisions() {
    let ctx = mochi_hipud_context();
    let extractor = StaticExtractor(Ok(ReceiptExtraction {
        receipt_number: Some("TBJ-BAD-DATE".into()),
        receipt_date: Some("2026-02-30".into()),
        supplier_name: Some("Toko Bahan Jaya".into()),
        item_name: Some("Gula Pasir".into()),
        quantity_raw: Some("10".into()),
        unit_raw: Some("kg".into()),
        unit_price_rp: Some(17_500),
        line_total_rp: Some(170_000),
        receipt_total_rp: Some(170_000),
        raw_lines: vec!["Toko Bahan Jaya".into(), "Gula Pasir".into()],
    }));

    let draft = extract_purchase_draft("ocr_date_01", b"dummy", &ctx, &extractor).unwrap();
    assert!(draft.needs_correction);
    assert!(draft.uncertain_fields.contains(&"receipt_date".to_string()));
    assert!(
        draft
            .uncertain_fields
            .contains(&"total_price_rp".to_string())
    );
    assert!(
        draft
            .warnings
            .iter()
            .any(|w| w.contains("tidak cocok dengan jumlah x harga satuan"))
    );

    // Patching an unrelated field must not clear the invalid date or total uncertainty.
    let revised = revise_ocr_draft(
        &draft,
        "profile_mochi_hipud_demo",
        1,
        OcrDraftPatch {
            ingredient_id: Some("ing_gula".into()),
            ..Default::default()
        },
        &ctx,
    )
    .unwrap();
    assert!(revised.needs_correction);
    assert!(
        revised
            .uncertain_fields
            .contains(&"receipt_date".to_string())
    );
    assert!(
        revised
            .uncertain_fields
            .contains(&"total_price_rp".to_string())
    );

    // Fixing both date and total resolves correction flags cleanly.
    let fixed = revise_ocr_draft(
        &revised,
        "profile_mochi_hipud_demo",
        2,
        OcrDraftPatch {
            receipt_date: Some("2026-12-24".into()),
            total_price_rp: Some(175_000),
            ..Default::default()
        },
        &ctx,
    )
    .unwrap();
    assert!(!fixed.needs_correction);
}

#[test]
fn rejects_insufficient_balance_and_stale_cash_snapshot_on_confirm() {
    let svg = include_bytes!("fixtures/bon-gula-10kg.svg");
    let ctx = mochi_hipud_context();
    let draft =
        extract_purchase_draft("ocr_bon_03", svg, &ctx, &SyntheticSvgReceiptExtractor).unwrap();

    let mut poor_ctx = ctx.clone();
    poor_ctx.cash_accounts[0].balance_rp = 100_000;
    let poor_draft = extract_purchase_draft(
        "ocr_bon_poor",
        svg,
        &poor_ctx,
        &SyntheticSvgReceiptExtractor,
    )
    .unwrap();
    let mut poor_store = InMemoryImportStore::new(poor_ctx);
    let err = confirm_ocr_purchase(
        &mut poor_store,
        &poor_draft,
        "profile_mochi_hipud_demo",
        1,
        "idem_poor",
    )
    .unwrap_err();
    assert_eq!(err.code, ErrorCode::InsufficientBalance);
    assert_eq!(poor_store.cash_balance_rp("cash_kas_utama"), Some(100_000));

    // Stale balance (cash changed after preview).
    let mut changed_ctx = ctx;
    changed_ctx.cash_accounts[0].balance_rp = 900_000;
    let mut stale_store = InMemoryImportStore::new(changed_ctx);
    let err_stale = confirm_ocr_purchase(
        &mut stale_store,
        &draft,
        "profile_mochi_hipud_demo",
        1,
        "idem_stale",
    )
    .unwrap_err();
    assert_eq!(err_stale.code, ErrorCode::ConflictVersion);
    assert_eq!(stale_store.cash_balance_rp("cash_kas_utama"), Some(900_000));
}
