use invoa_ocr_csv::{
    BaseUnit, CashAccountSnapshot, ColumnMappingSuggester, CsvDataset, CsvPreviewOptions,
    CsvPreviewPatch, ErrorCode, ExpenseImportMode, ImportBatchStatus, InMemoryImportStore,
    IngredientSnapshot, MappingSource, MenuSnapshot, OcrCsvError, PartnerSnapshot, ProfileContext,
    QTY_SCALE, cancel_csv_import, confirm_csv_import, preview_csv_import, revise_csv_preview,
};
use std::collections::{HashMap, HashSet};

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
                id: "partner_cust_dini".into(),
                role: "customer".into(),
                name: "Kak Dini".into(),
                phone: Some("081200000002".into()),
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

struct FakeAiMapper(Result<HashMap<String, usize>, OcrCsvError>);

impl ColumnMappingSuggester for FakeAiMapper {
    fn suggest(
        &self,
        _dataset: CsvDataset,
        _headers: &[String],
        _sample_rows: &[Vec<String>],
    ) -> Result<HashMap<String, usize>, OcrCsvError> {
        self.0.clone()
    }
}

#[test]
fn previews_all_five_mochi_hipud_csv_fixtures_with_exact_summaries_and_impacts() {
    let ctx = mochi_hipud_context();

    let customers = preview_csv_import(
        "batch_cust",
        "customers.csv",
        include_str!("fixtures/customers.csv"),
        CsvDataset::Customer,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(customers.mapping_source, MappingSource::LocalFallback);
    assert_eq!(
        (
            customers.summary.valid,
            customers.summary.duplicate,
            customers.summary.error
        ),
        (2, 1, 1)
    );
    assert_eq!(customers.impact.cash_delta_rp, 0);

    let materials = preview_csv_import(
        "batch_mat",
        "materials.csv",
        include_str!("fixtures/materials.csv"),
        CsvDataset::Material,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(
        (
            materials.summary.valid,
            materials.summary.duplicate,
            materials.summary.error
        ),
        (2, 1, 1)
    );
    assert_eq!(materials.impact.cash_delta_rp, 0);
    assert_eq!(materials.impact.stock_additions.len(), 2);
    assert_eq!(materials.impact.stock_additions[0].name, "Gula Aren");
    assert_eq!(
        materials.impact.stock_additions[0].delta_base_scaled,
        2_000 * QTY_SCALE
    );
    assert_eq!(materials.impact.stock_additions[1].name, "Stiker Segel");
    assert_eq!(
        materials.impact.stock_additions[1].delta_base_scaled,
        200 * QTY_SCALE
    );

    let recipes = preview_csv_import(
        "batch_rec",
        "recipes.csv",
        include_str!("fixtures/recipes.csv"),
        CsvDataset::Recipe,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(
        (
            recipes.summary.valid,
            recipes.summary.duplicate,
            recipes.summary.error
        ),
        (2, 1, 1)
    );
    assert!(recipes.rows[2].issues.iter().any(|i| i.contains("Porsi")));

    let invoices = preview_csv_import(
        "batch_inv",
        "invoices.csv",
        include_str!("fixtures/invoices.csv"),
        CsvDataset::Invoice,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(
        (
            invoices.summary.valid,
            invoices.summary.duplicate,
            invoices.summary.error
        ),
        (2, 1, 1)
    );
    assert_eq!(invoices.impact.cash_delta_rp, 0);
    assert_eq!(invoices.impact.revenue_delta_rp, 0);
    assert_eq!(invoices.impact.historical_paid_invoice_count, 1);
    assert!(invoices.impact.notes.iter().any(|n| n.contains("BR-15")));

    let expenses_current = preview_csv_import(
        "batch_exp_cur",
        "expenses.csv",
        include_str!("fixtures/expenses.csv"),
        CsvDataset::Expense,
        &ctx,
        CsvPreviewOptions {
            expense_mode: ExpenseImportMode::CurrentTransaction,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        (
            expenses_current.summary.valid,
            expenses_current.summary.duplicate,
            expenses_current.summary.error
        ),
        (2, 1, 1)
    );
    assert_eq!(expenses_current.impact.cash_before_rp, Some(1_000_000));
    assert_eq!(expenses_current.impact.cash_delta_rp, -37_000);
    assert_eq!(expenses_current.impact.cash_after_rp, Some(963_000));

    let expenses_hist = preview_csv_import(
        "batch_exp_hist",
        "expenses.csv",
        include_str!("fixtures/expenses.csv"),
        CsvDataset::Expense,
        &ctx,
        CsvPreviewOptions {
            expense_mode: ExpenseImportMode::Historical,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(expenses_hist.impact.cash_delta_rp, 0);
}

#[test]
fn validates_br02_zero_vs_negative_stock_unit_mismatch_and_multi_item_invoices() {
    let ctx = mochi_hipud_context();

    let mat_csv = "Bahan,Kategori,Satuan,Stok,Harga dasar,Tanggal\n\
                   Garam Halus,Bahan,g,0,10,2026-12-20\n\
                   Susu Bubuk,Bahan,g,-5,50,2026-12-20\n";
    let mat = preview_csv_import(
        "b_mat_stock",
        "m.csv",
        mat_csv,
        CsvDataset::Material,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!((mat.summary.valid, mat.summary.error), (1, 1));

    let rec_bad_unit = "Menu,Porsi,Harga jual,Bahan,Jumlah,Satuan\n\
                        Mochi Tes,10,20000,Gula Pasir,500,ml\n";
    let rec = preview_csv_import(
        "b_rec_unit",
        "r.csv",
        rec_bad_unit,
        CsvDataset::Recipe,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(rec.summary.error, 1);
    assert!(rec.rows[0].issues.iter().any(|i| i.contains("kompatibel")));

    let multi_inv = "Nomor,Pelanggan,Tanggal,Item,Jumlah,Harga,Total,Status\n\
                     INV-MULTI-1,Bu Sari,2026-12-10,Mochi Original Box,2,20000,40000,Lunas\n\
                     INV-MULTI-1,Bu Sari,2026-12-10,Mochi Coklat Box,1,22000,22000,Lunas\n";
    let inv = preview_csv_import(
        "b_inv_multi",
        "i.csv",
        multi_inv,
        CsvDataset::Invoice,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(
        (inv.summary.valid, inv.summary.duplicate, inv.summary.error),
        (2, 0, 0)
    );
}

#[test]
fn supports_ai_mapping_fallback_delimiters_bom_quotes_bidi_and_limits() {
    let ctx = mochi_hipud_context();

    let ai = FakeAiMapper(Ok(HashMap::from([
        ("Pelanggan".to_string(), 0usize),
        ("Telepon".to_string(), 1usize),
    ])));
    let ai_preview = preview_csv_import(
        "b_ai",
        "ai.csv",
        "\u{FEFF}col_a;col_b\n\"Mbak Nina, S.T.\";081200000099\n",
        CsvDataset::Customer,
        &ctx,
        CsvPreviewOptions {
            ai_suggester: Some(&ai),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(ai_preview.mapping_source, MappingSource::Ai);
    assert_eq!(ai_preview.summary.valid, 1);
    assert_eq!(
        ai_preview.rows[0]
            .values
            .get("Pelanggan")
            .map(String::as_str),
        Some("Mbak Nina, S.T.")
    );

    let broken_ai = FakeAiMapper(Err(OcrCsvError::ocr_unavailable("AI timeout")));
    let fallback = preview_csv_import(
        "b_fb",
        "fb.tsv",
        "Pelanggan\tTelepon\nPak Budi\t081200000088\n",
        CsvDataset::Customer,
        &ctx,
        CsvPreviewOptions {
            ai_suggester: Some(&broken_ai),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(fallback.mapping_source, MappingSource::LocalFallback);
    assert_eq!(fallback.summary.valid, 1);

    let bidi = preview_csv_import(
        "b_bidi",
        "bidi.csv",
        "Biaya,Tanggal,Total,Kas\nParkir\u{202E}000,2026-12-20,5000,Kas Utama\n",
        CsvDataset::Expense,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(bidi.summary.error, 1);

    let mut too_many_rows = String::from("Pelanggan,Telepon\n");
    for i in 0..101 {
        too_many_rows.push_str(&format!("Pelanggan {i},08120000{i:04}\n"));
    }
    let err_rows = preview_csv_import(
        "b_rows",
        "big.csv",
        &too_many_rows,
        CsvDataset::Customer,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap_err();
    assert_eq!(err_rows.code, ErrorCode::InvalidInput);

    let headers = (0..25)
        .map(|i| format!("c{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let row = (0..25).map(|_| "v").collect::<Vec<_>>().join(",");
    let err_cols = preview_csv_import(
        "b_cols",
        "wide.csv",
        &format!("{headers}\n{row}\n"),
        CsvDataset::Customer,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap_err();
    assert_eq!(err_cols.code, ErrorCode::InvalidInput);
}

#[test]
fn revise_and_cancel_csv_preview_without_mutating_store() {
    let ctx = mochi_hipud_context();
    let preview = preview_csv_import(
        "b_rev_exp",
        "expenses.csv",
        include_str!("fixtures/expenses.csv"),
        CsvDataset::Expense,
        &ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(
        (
            preview.summary.valid,
            preview.summary.duplicate,
            preview.summary.error
        ),
        (2, 1, 1)
    );

    // Row 3 ("Listrik Dapur", Total = 0) gets corrected to Rp125.000.
    let mut row_edits = HashMap::new();
    row_edits.insert(
        3usize,
        HashMap::from([("Total".to_string(), "125000".to_string())]),
    );
    let revised = revise_csv_preview(
        &preview,
        "profile_mochi_hipud_demo",
        1,
        CsvPreviewPatch {
            row_edits,
            ..Default::default()
        },
        &ctx,
    )
    .unwrap();
    assert_eq!(revised.version, 2);
    assert_eq!(
        (
            revised.summary.valid,
            revised.summary.duplicate,
            revised.summary.error
        ),
        (3, 1, 0)
    );
    assert_eq!(revised.impact.cash_delta_rp, -162_000);
    assert_eq!(revised.impact.cash_after_rp, Some(838_000));

    let cancelled = cancel_csv_import(&revised, "profile_mochi_hipud_demo", 2).unwrap();
    assert_eq!(cancelled.status, ImportBatchStatus::Cancelled);
}

#[test]
fn confirms_all_five_datasets_enforces_br15_idempotency_and_reimport_dedup() {
    let mut store = InMemoryImportStore::new(mochi_hipud_context());

    // 1. Customers: only 2 valid rows imported.
    let cust_preview = preview_csv_import(
        "b_cust",
        "customers.csv",
        include_str!("fixtures/customers.csv"),
        CsvDataset::Customer,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    let cust_res = confirm_csv_import(
        &mut store,
        &cust_preview,
        "profile_mochi_hipud_demo",
        1,
        "idem_cust",
    )
    .unwrap();
    assert!(!cust_res.replayed);
    assert_eq!(cust_res.imported_count, 2);
    assert_eq!(store.imported_customers.len(), 2);

    // Double confirm with same Idempotency-Key replays safely.
    let cust_replay = confirm_csv_import(
        &mut store,
        &cust_preview,
        "profile_mochi_hipud_demo",
        1,
        "idem_cust",
    )
    .unwrap();
    assert!(cust_replay.replayed);
    assert_eq!(store.imported_customers.len(), 2);

    // Re-uploading exact same CSV detects duplicate batch and blocks confirm.
    let cust_reupload = preview_csv_import(
        "b_cust_2",
        "customers.csv",
        include_str!("fixtures/customers.csv"),
        CsvDataset::Customer,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert!(cust_reupload.is_duplicate_batch);
    let dup_err = confirm_csv_import(
        &mut store,
        &cust_reupload,
        "profile_mochi_hipud_demo",
        1,
        "idem_cust_2",
    )
    .unwrap_err();
    assert_eq!(dup_err.code, ErrorCode::DuplicateRequest);

    // Modified CSV containing already-imported "Mbak Rina" marks it duplicate and imports only new row.
    let cust_mod = preview_csv_import(
        "b_cust_mod",
        "customers_v2.csv",
        "Pelanggan,Telepon\nMbak Rina,081200000003\nKak Tika,081200000077\n",
        CsvDataset::Customer,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert!(!cust_mod.is_duplicate_batch);
    assert_eq!((cust_mod.summary.valid, cust_mod.summary.duplicate), (1, 1));
    let cust_mod_res = confirm_csv_import(
        &mut store,
        &cust_mod,
        "profile_mochi_hipud_demo",
        1,
        "idem_cust_mod",
    )
    .unwrap();
    assert_eq!(cust_mod_res.imported_count, 1);
    assert_eq!(store.imported_customers.len(), 3);

    // 2. Materials: 2 valid rows imported with stock additions, cash untouched.
    let mat_preview = preview_csv_import(
        "b_mat",
        "materials.csv",
        include_str!("fixtures/materials.csv"),
        CsvDataset::Material,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    confirm_csv_import(
        &mut store,
        &mat_preview,
        "profile_mochi_hipud_demo",
        1,
        "idem_mat",
    )
    .unwrap();
    assert_eq!(store.imported_materials.len(), 2);
    assert_eq!(store.stock_movements.len(), 2);

    // 3. Recipes: 2 valid rows imported.
    let rec_preview = preview_csv_import(
        "b_rec",
        "recipes.csv",
        include_str!("fixtures/recipes.csv"),
        CsvDataset::Recipe,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    confirm_csv_import(
        &mut store,
        &rec_preview,
        "profile_mochi_hipud_demo",
        1,
        "idem_rec",
    )
    .unwrap();
    assert_eq!(store.imported_recipes.len(), 2);

    // 4. Invoices (BR-15): historical Lunas & Belum Dibayar stored, cash & revenue stay unchanged!
    let inv_preview = preview_csv_import(
        "b_inv",
        "invoices.csv",
        include_str!("fixtures/invoices.csv"),
        CsvDataset::Invoice,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    confirm_csv_import(
        &mut store,
        &inv_preview,
        "profile_mochi_hipud_demo",
        1,
        "idem_inv",
    )
    .unwrap();
    assert_eq!(store.imported_invoices.len(), 2);
    assert!(store.imported_invoices.iter().all(|i| i.is_historical));
    assert_eq!(store.cash_balance_rp("cash_kas_utama"), Some(1_000_000));
    assert_eq!(store.cash_movements.len(), 0);
    assert_eq!(store.recorded_revenue_rp, 0);

    // 5. Expenses (CurrentTransaction): deducts Rp37.000 exactly once.
    let exp_preview = preview_csv_import(
        "b_exp",
        "expenses.csv",
        include_str!("fixtures/expenses.csv"),
        CsvDataset::Expense,
        &store.context,
        CsvPreviewOptions {
            expense_mode: ExpenseImportMode::CurrentTransaction,
            ..Default::default()
        },
    )
    .unwrap();
    confirm_csv_import(
        &mut store,
        &exp_preview,
        "profile_mochi_hipud_demo",
        1,
        "idem_exp",
    )
    .unwrap();
    assert_eq!(store.imported_expenses.len(), 2);
    assert_eq!(store.cash_balance_rp("cash_kas_utama"), Some(963_000));
    assert_eq!(store.cash_movements.len(), 2);
    assert_eq!(store.audit_logs.len(), 6);
}

#[test]
fn rejects_cross_profile_stale_version_and_insufficient_cash_on_csv_confirm() {
    let mut store = InMemoryImportStore::new(mochi_hipud_context());
    let exp_preview = preview_csv_import(
        "b_exp_guard",
        "expenses.csv",
        include_str!("fixtures/expenses.csv"),
        CsvDataset::Expense,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();

    assert_eq!(
        confirm_csv_import(&mut store, &exp_preview, "other_profile", 1, "k1")
            .unwrap_err()
            .code,
        ErrorCode::ForbiddenProfile
    );
    assert_eq!(
        confirm_csv_import(
            &mut store,
            &exp_preview,
            "profile_mochi_hipud_demo",
            9,
            "k2"
        )
        .unwrap_err()
        .code,
        ErrorCode::ConflictVersion
    );

    let mut poor_ctx = mochi_hipud_context();
    poor_ctx.cash_accounts[0].balance_rp = 10_000;
    let poor_preview = preview_csv_import(
        "b_exp_poor",
        "expenses.csv",
        include_str!("fixtures/expenses.csv"),
        CsvDataset::Expense,
        &poor_ctx,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    let mut poor_store = InMemoryImportStore::new(poor_ctx);
    assert_eq!(
        confirm_csv_import(
            &mut poor_store,
            &poor_preview,
            "profile_mochi_hipud_demo",
            1,
            "k3"
        )
        .unwrap_err()
        .code,
        ErrorCode::InsufficientBalance
    );
    assert_eq!(poor_store.cash_balance_rp("cash_kas_utama"), Some(10_000));
}

#[test]
fn enforces_review_regressions_category_invoice_math_decimal_price_and_empty_batch_confirm() {
    let mut store = InMemoryImportStore::new(mochi_hipud_context());

    // All-error CSV cannot be confirmed and must not lock its fingerprint.
    let bad_csv = "Pelanggan,Telepon\n,081200000099\n";
    let bad_preview = preview_csv_import(
        "b_all_err",
        "bad.csv",
        bad_csv,
        CsvDataset::Customer,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(bad_preview.summary.valid, 0);
    assert_eq!(
        confirm_csv_import(
            &mut store,
            &bad_preview,
            "profile_mochi_hipud_demo",
            1,
            "k_empty"
        )
        .unwrap_err()
        .code,
        ErrorCode::InvalidInput
    );
    assert!(store.context.existing_batch_fingerprints.is_empty());

    // Material: reject invalid category; convert 0.500 kg and Rp17.500/kg to base unit (500 g, Rp17,5/g).
    let mat_csv = "Bahan,Kategori,Satuan,Stok,Harga dasar,Tanggal\n\
                   Gula Halus,Lainnya,g,100,20,2026-12-20\n\
                   Coklat Bubuk,Bahan,kg,0.500,17500,2026-12-20\n";
    let mat_preview = preview_csv_import(
        "b_mat_reg",
        "mat_reg.csv",
        mat_csv,
        CsvDataset::Material,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(
        (mat_preview.summary.valid, mat_preview.summary.error),
        (1, 1)
    );
    assert_eq!(
        mat_preview.impact.stock_additions[0].delta_base_scaled,
        500 * QTY_SCALE
    );
    confirm_csv_import(
        &mut store,
        &mat_preview,
        "profile_mochi_hipud_demo",
        1,
        "k_mat_reg",
    )
    .unwrap();
    assert_eq!(
        store.imported_materials[0].stock_base_scaled,
        500 * QTY_SCALE
    );
    assert_eq!(store.imported_materials[0].base_unit_price_scaled, 175_000);
    assert_eq!(store.stock_movements[0].source_type, "opening_stock");

    // Invoice: reject Jumlah * Harga != Total and count multi-item Lunas invoice once.
    let inv_csv = "Nomor,Pelanggan,Tanggal,Item,Jumlah,Harga,Total,Status\n\
                   INV-MATH-BAD,Bu Sari,2026-12-10,Mochi Original Box,2,20000,99000,Lunas\n\
                   INV-M-1,Bu Sari,2026-12-10,Mochi Original Box,2,20000,40000,Lunas\n\
                   INV-M-1,Bu Sari,2026-12-10,Mochi Coklat Box,1,22000,22000,Lunas\n";
    let inv_preview = preview_csv_import(
        "b_inv_reg",
        "inv_reg.csv",
        inv_csv,
        CsvDataset::Invoice,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!(
        (inv_preview.summary.valid, inv_preview.summary.error),
        (2, 1)
    );
    assert_eq!(inv_preview.impact.historical_paid_invoice_count, 1);

    // Expense dedup matches formatted "Rp15.000" against previously committed 15000.
    let exp1 = preview_csv_import(
        "b_exp_1",
        "e1.csv",
        "Biaya,Tanggal,Total,Kas\nParkir,2026-12-16,15000,Kas Utama\n",
        CsvDataset::Expense,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    confirm_csv_import(&mut store, &exp1, "profile_mochi_hipud_demo", 1, "k_e1").unwrap();
    let exp2 = preview_csv_import(
        "b_exp_2",
        "e2.csv",
        "Biaya,Tanggal,Total,Kas\nParkir,2026-12-16,Rp15.000,Kas Utama\n",
        CsvDataset::Expense,
        &store.context,
        CsvPreviewOptions::default(),
    )
    .unwrap();
    assert_eq!((exp2.summary.valid, exp2.summary.duplicate), (0, 1));

    // AI mapper assigning duplicate columns falls back safely to LocalFallback.
    let dup_ai = FakeAiMapper(Ok(HashMap::from([
        ("Pelanggan".to_string(), 0usize),
        ("Telepon".to_string(), 0usize),
    ])));
    let fb = preview_csv_import(
        "b_ai_dup",
        "ai_dup.csv",
        "Pelanggan,Telepon\nMbak Dewi,081200000055\n",
        CsvDataset::Customer,
        &store.context,
        CsvPreviewOptions {
            ai_suggester: Some(&dup_ai),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(fb.mapping_source, MappingSource::LocalFallback);
    assert_eq!(fb.summary.valid, 1);

    // Partial mapping patch keeps unmentioned columns; unknown edit field rejected.
    let partial = revise_csv_preview(
        &fb,
        "profile_mochi_hipud_demo",
        1,
        CsvPreviewPatch {
            mapping: Some(HashMap::from([("Telepon".to_string(), Some(1usize))])),
            ..Default::default()
        },
        &store.context,
    )
    .unwrap();
    assert_eq!(partial.mapping.get("Pelanggan"), Some(&Some(0)));
    assert_eq!(partial.mapping_source, MappingSource::Manual);

    let err_field = revise_csv_preview(
        &partial,
        "profile_mochi_hipud_demo",
        2,
        CsvPreviewPatch {
            row_edits: HashMap::from([(
                1usize,
                HashMap::from([("KolomAsing".to_string(), "x".to_string())]),
            )]),
            ..Default::default()
        },
        &store.context,
    )
    .unwrap_err();
    assert_eq!(err_field.code, ErrorCode::InvalidInput);
}
