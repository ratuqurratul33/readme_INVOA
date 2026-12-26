pub mod csv_import;
pub mod error;
pub mod memory_store;
pub mod models;
pub mod ocr;
pub mod units;

pub use csv_import::{
    CashAccountImpact, ColumnMappingSuggester, ConfirmCsvResult, CsvImpactPreview,
    CsvImportPreview, CsvImportSink, CsvPreviewOptions, CsvPreviewPatch, CsvPreviewRow,
    CsvPreviewSummary, CsvRowStatus, MAX_CSV_COLUMNS, MAX_CSV_ROWS, StockAddition,
    cancel_csv_import, confirm_csv_import, dataset_fields, preview_csv_import, revise_csv_preview,
    suggest_local_mapping,
};

pub use error::{ErrorCode, OcrCsvError, has_unsafe_chars, validate_iso_date};
pub use memory_store::{
    AuditLogRecord, CashMovementRecord, ImportedExpenseRecord, ImportedInvoiceRecord,
    ImportedRecipeRecord, InMemoryImportStore, PriceHistoryRecord, PurchaseRecord,
    StockMovementRecord,
};
pub use models::{
    CandidateMatch, CashAccountSnapshot, CsvDataset, DraftStatus, ExpenseImportMode,
    ImportBatchStatus, IngredientSnapshot, MappingSource, MenuSnapshot, PartnerSnapshot,
    ProfileContext, normalize_key,
};
pub use ocr::{
    ConfirmOcrResult, OcrDraftPatch, OcrPurchaseDraft, OcrPurchaseImpact, PurchaseApprovalSink,
    ReceiptExtraction, ReceiptExtractor, SyntheticSvgReceiptExtractor, cancel_ocr_draft,
    confirm_ocr_purchase, extract_purchase_draft, revise_ocr_draft,
};
pub use units::{
    BaseUnit, PRICE_SCALE, QTY_SCALE, Unit, convert_to_base_scaled, format_rupiah,
    parse_rupiah_int, parse_scaled_decimal, parse_unit, scaled_price_to_per_kilo,
    unit_price_per_base_scaled,
};

#[cfg(feature = "postgres")]
mod postgres_store;
#[cfg(feature = "postgres")]
pub use postgres_store::PostgresImportStore;
