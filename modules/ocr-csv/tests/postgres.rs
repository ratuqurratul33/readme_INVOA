#![cfg(feature = "postgres")]
use invoa_ocr_csv::*;
use postgres::{Client, NoTls};

const PROFILE: &str = "profile_mochi_hipud_demo";
const OWNER: &str = "user_owner_mochi";
const CASH: &str = "cash_kas_utama";

fn database() -> Client {
    let mut db = Client::connect(
        &std::env::var("TEST_DB").expect("Set TEST_DB to a disposable PostgreSQL database"),
        NoTls,
    )
    .unwrap();
    let schema: String = db
        .query_one(
            "select 'test_' || replace(gen_random_uuid()::text,'-','')",
            &[],
        )
        .unwrap()
        .get(0);
    db.batch_execute(&format!(
        "CREATE SCHEMA {schema}; SET search_path TO {schema}"
    ))
    .unwrap();
    for file in [
        "migrations/0001_initial_schema.sql",
        "seed/0001_mochi_hipud_seed.sql",
    ] {
        let dir = std::env::var("DATA_HPP").unwrap_or_else(|_| "../data-hpp".into());
        db.batch_execute(&std::fs::read_to_string(format!("{dir}/{file}")).unwrap())
            .unwrap();
    }
    db
}

#[test]
#[ignore = "requires disposable PostgreSQL and PR #18"]
fn purchase_survives_store_recreation_and_does_not_change_hpp() {
    let mut db = database();
    assert!(
        PostgresImportStore::new(&mut db, PROFILE, "intruder", CASH)
            .context()
            .is_err()
    );
    let mut store = PostgresImportStore::new(&mut db, PROFILE, OWNER, CASH);
    let ctx = store.context().unwrap();
    let draft = extract_purchase_draft(
        "ocr1",
        include_bytes!("fixtures/bon-gula-10kg.svg"),
        &ctx,
        &SyntheticSvgReceiptExtractor,
    )
    .unwrap();
    assert!(!store.confirm_purchase(&draft, 1, "pay").unwrap().replayed);
    let mut store = PostgresImportStore::new(&mut db, PROFILE, OWNER, CASH);
    assert!(store.confirm_purchase(&draft, 1, "pay").unwrap().replayed);
    let ctx = store.context().unwrap();
    assert_eq!(ctx.find_cash_account(CASH).unwrap().balance_rp, 825000);
    let sugar = ctx.find_ingredient("ing_gula").unwrap();
    assert_eq!(sugar.stock_base_scaled, 15000 * QTY_SCALE);
    assert_eq!(sugar.base_unit_price_scaled, 150000);
    assert_eq!(sugar.latest_purchase_price_scaled, 175000);
}

#[test]
#[ignore = "requires disposable PostgreSQL and PR #18"]
fn five_datasets_and_replay() {
    let mut db = database();
    let mut store = PostgresImportStore::new(&mut db, PROFILE, OWNER, CASH);
    for (dataset, text) in [
        (CsvDataset::Customer, include_str!("fixtures/customers.csv")),
        (CsvDataset::Material, include_str!("fixtures/materials.csv")),
        (CsvDataset::Recipe, include_str!("fixtures/recipes.csv")),
        (CsvDataset::Invoice, include_str!("fixtures/invoices.csv")),
        (CsvDataset::Expense, include_str!("fixtures/expenses.csv")),
    ] {
        let name = dataset.as_str();
        let preview = preview_csv_import(
            name,
            "data.csv",
            text,
            dataset,
            &store.context().unwrap(),
            CsvPreviewOptions::default(),
        )
        .unwrap();
        let result = store.confirm_csv(&preview, 1, name).unwrap();
        assert_eq!(
            (
                result.imported_count,
                result.duplicate_count,
                result.error_count
            ),
            (2, 1, 1),
            "{name}"
        );
        assert!(store.confirm_csv(&preview, 1, name).unwrap().replayed);
        assert_eq!(
            store.confirm_csv(&preview, 1, "other").unwrap_err().code,
            ErrorCode::DuplicateRequest
        );
        let ctx = store.context().unwrap();
        assert_eq!(
            ctx.find_cash_account(CASH).unwrap().balance_rp,
            if dataset == CsvDataset::Expense {
                963000
            } else {
                1000000
            }
        );
        let again = preview_csv_import(
            "other",
            "copy.csv",
            text,
            dataset,
            &ctx,
            CsvPreviewOptions::default(),
        )
        .unwrap();
        assert_eq!(again.summary.valid, 0, "{name}");
    }
    let ctx = store.context().unwrap();
    assert_eq!(
        ctx.find_ingredient_by_name("Gula Aren")
            .unwrap()
            .stock_base_scaled,
        2000000
    );
    assert_eq!(
        ctx.find_ingredient("ing_gula").unwrap().stock_base_scaled,
        5000000
    );
    assert_eq!(db.query_one("SELECT count(*) FROM invoices WHERE is_historical AND status='paid' AND source_channel='csv'",&[]).unwrap().get::<_,i64>(0),1);
}

#[test]
#[ignore = "requires disposable PostgreSQL and PR #18"]
fn failure_on_second_expense_rolls_back_then_historical_retry_preserves_cash() {
    let mut db = database();
    let mut store = PostgresImportStore::new(&mut db, PROFILE, OWNER, CASH);
    let ctx = store.context().unwrap();
    let text =
        "Biaya,Tanggal,Total,Kas\nGas,2026-12-22,950000,Kas Utama\nAir,2026-12-22,60000,Kas Utama";
    let preview = preview_csv_import(
        "exp",
        "exp.csv",
        text,
        CsvDataset::Expense,
        &ctx,
        Default::default(),
    )
    .unwrap();
    assert_eq!(
        store.confirm_csv(&preview, 1, "key").unwrap_err().code,
        ErrorCode::InsufficientBalance
    );
    let ctx = store.context().unwrap();
    assert_eq!(ctx.find_cash_account(CASH).unwrap().balance_rp, 1000000);
    assert!(ctx.existing_expense_keys.is_empty());
    assert!(ctx.existing_batch_fingerprints.is_empty());
    let preview = preview_csv_import(
        "exp",
        "exp.csv",
        text,
        CsvDataset::Expense,
        &ctx,
        CsvPreviewOptions {
            expense_mode: ExpenseImportMode::Historical,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(
        store
            .confirm_csv(&preview, 1, "key")
            .unwrap()
            .imported_count,
        2
    );
    assert_eq!(
        store
            .context()
            .unwrap()
            .find_cash_account(CASH)
            .unwrap()
            .balance_rp,
        1000000
    );
}

#[test]
#[ignore = "requires disposable PostgreSQL and PR #18"]
fn concurrent_approvals_only_debit_once() {
    let mut db = database();
    let schema: String = db
        .query_one("SELECT current_schema()::text", &[])
        .unwrap()
        .get(0);
    let ctx = PostgresImportStore::new(&mut db, PROFILE, OWNER, CASH)
        .context()
        .unwrap();
    let preview = preview_csv_import(
        "concurrent",
        "exp.csv",
        include_str!("fixtures/expenses.csv"),
        CsvDataset::Expense,
        &ctx,
        Default::default(),
    )
    .unwrap();
    let barrier = std::sync::Barrier::new(2);
    std::thread::scope(|s| {
        let run = || {
            let mut client = Client::connect(&std::env::var("TEST_DB").unwrap(), NoTls).unwrap();
            client
                .batch_execute(&format!("SET search_path TO {schema}"))
                .unwrap();
            barrier.wait();
            PostgresImportStore::new(&mut client, PROFILE, OWNER, CASH)
                .confirm_csv(&preview, 1, "same")
                .unwrap()
                .replayed
        };
        let a = s.spawn(run);
        let b = s.spawn(run);
        assert_ne!(a.join().unwrap(), b.join().unwrap());
    });
    let ctx = PostgresImportStore::new(&mut db, PROFILE, OWNER, CASH)
        .context()
        .unwrap();
    assert_eq!(ctx.find_cash_account(CASH).unwrap().balance_rp, 963000);
}
