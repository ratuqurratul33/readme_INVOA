use crate::error::{ErrorCode, OcrCsvError, has_unsafe_chars, validate_iso_date};
use crate::models::{
    CsvDataset, ExpenseImportMode, ImportBatchStatus, MappingSource, ProfileContext, normalize_key,
};
use crate::units::{QTY_SCALE, parse_rupiah_int, parse_scaled_decimal, parse_unit};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

pub const MAX_CSV_ROWS: usize = 100;
pub const MAX_CSV_COLUMNS: usize = 24;

/// Seam for AI-assisted column mapping (e.g. Rizkia's `suggest_csv_mapping` tool).
/// Any error safely falls back to `suggest_local_mapping`.
pub trait ColumnMappingSuggester {
    fn suggest(
        &self,
        dataset: CsvDataset,
        headers: &[String],
        sample_rows: &[Vec<String>],
    ) -> Result<HashMap<String, usize>, OcrCsvError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CsvRowStatus {
    Valid,
    Duplicate,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvPreviewRow {
    pub row_index: usize,
    pub values: HashMap<String, String>,
    pub status: CsvRowStatus,
    pub duplicate_fingerprint: Option<String>,
    pub issues: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvPreviewSummary {
    pub valid: usize,
    pub duplicate: usize,
    pub error: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockAddition {
    pub name: String,
    pub unit: String,
    pub delta_base_scaled: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CashAccountImpact {
    pub before_rp: i64,
    pub after_rp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvImpactPreview {
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub cash_by_account: std::collections::BTreeMap<String, CashAccountImpact>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cash_before_rp: Option<i64>,
    pub cash_delta_rp: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cash_after_rp: Option<i64>,
    pub revenue_delta_rp: i64,
    pub historical_paid_invoice_count: usize,
    pub stock_additions: Vec<StockAddition>,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CsvImportPreview {
    pub batch_id: String,
    pub profile_id: String,
    pub dataset: CsvDataset,
    pub filename: String,
    pub version: u32,
    pub status: ImportBatchStatus,
    pub content_fingerprint: String,
    pub is_duplicate_batch: bool,
    pub headers: Vec<String>,
    pub mapping: HashMap<String, Option<usize>>,
    pub mapping_source: MappingSource,
    pub expense_mode: ExpenseImportMode,
    pub rows: Vec<CsvPreviewRow>,
    pub summary: CsvPreviewSummary,
    pub impact: CsvImpactPreview,
    #[serde(default)]
    pub(crate) raw_rows: Vec<Vec<String>>,
    #[serde(default)]
    pub(crate) row_overrides: HashMap<usize, HashMap<String, String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CsvPreviewPatch {
    pub mapping: Option<HashMap<String, Option<usize>>>,
    pub expense_mode: Option<ExpenseImportMode>,
    pub row_edits: HashMap<usize, HashMap<String, String>>,
}

/// Seam for atomic CSV import persistence (PostgreSQL in production,
/// `InMemoryImportStore` in tests).
pub trait CsvImportSink {
    fn find_idempotent_import(
        &self,
        profile_id: &str,
        idempotency_key: &str,
    ) -> Option<ConfirmCsvResult>;

    fn has_batch_fingerprint(
        &self,
        profile_id: &str,
        dataset: CsvDataset,
        content_fingerprint: &str,
    ) -> bool;

    fn commit_csv_import(
        &mut self,
        preview: &CsvImportPreview,
        idempotency_key: &str,
    ) -> Result<ConfirmCsvResult, OcrCsvError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmCsvResult {
    pub replayed: bool,
    pub batch_id: String,
    pub status: ImportBatchStatus,
    pub imported_count: usize,
    pub duplicate_count: usize,
    pub error_count: usize,
}

#[derive(Default)]
pub struct CsvPreviewOptions<'a> {
    pub ai_suggester: Option<&'a dyn ColumnMappingSuggester>,
    pub expense_mode: ExpenseImportMode,
    pub max_rows: Option<usize>,
}

pub fn dataset_fields(dataset: CsvDataset) -> &'static [&'static str] {
    match dataset {
        CsvDataset::Customer => &["Pelanggan", "Telepon"],
        CsvDataset::Material => &[
            "Bahan",
            "Kategori",
            "Satuan",
            "Stok",
            "Harga dasar",
            "Tanggal",
        ],
        CsvDataset::Recipe => &["Menu", "Porsi", "Harga jual", "Bahan", "Jumlah", "Satuan"],
        CsvDataset::Invoice => &[
            "Nomor",
            "Pelanggan",
            "Tanggal",
            "Item",
            "Jumlah",
            "Harga",
            "Total",
            "Status",
        ],
        CsvDataset::Expense => &["Biaya", "Tanggal", "Total", "Kas"],
    }
}

fn required_fields(dataset: CsvDataset) -> &'static [&'static str] {
    match dataset {
        CsvDataset::Customer => &["Pelanggan"],
        CsvDataset::Material => &["Bahan", "Satuan", "Harga dasar"],
        CsvDataset::Recipe => &["Menu", "Porsi", "Bahan", "Jumlah", "Satuan"],
        CsvDataset::Invoice => &["Nomor", "Pelanggan", "Item", "Total", "Status"],
        CsvDataset::Expense => &["Biaya", "Total"],
    }
}

fn field_aliases(field: &str) -> &'static [&'static str] {
    match field {
        "Nomor" => &[
            "no",
            "no invoice",
            "nomor invoice",
            "invoice number",
            "invoice no",
        ],
        "Pelanggan" => &[
            "customer",
            "nama pelanggan",
            "customer name",
            "nama",
            "pembeli",
        ],
        "Telepon" => &["hp", "no hp", "whatsapp", "wa", "telp", "phone"],
        "Bahan" => &[
            "nama bahan",
            "ingredient",
            "ingredient name",
            "barang",
            "nama barang",
            "komponen",
        ],
        "Kategori" => &["category", "jenis", "tipe"],
        "Satuan" => &["unit", "uom"],
        "Stok" => &["stok awal", "stock", "saldo stok"],
        "Harga dasar" => &["harga per unit", "harga satuan", "harga", "base price"],
        "Tanggal" => &["date", "tgl", "tanggal transaksi", "tanggal invoice"],
        "Menu" => &["nama menu", "menu name", "nama resep", "resep"],
        "Porsi" => &["hasil", "hasil batch", "portions", "yield"],
        "Harga jual" => &["selling price", "harga"],
        "Jumlah" => &["qty", "quantity", "kuantitas", "banyak"],
        "Item" => &["produk", "nama item", "barang", "menu"],
        "Harga" => &["harga satuan", "price", "unit price"],
        "Total" => &["nominal", "amount", "total rp", "jumlah bayar", "subtotal"],
        "Status" => &["status pembayaran", "payment status"],
        "Biaya" => &[
            "pengeluaran",
            "nama pengeluaran",
            "keterangan",
            "nama biaya",
            "deskripsi",
        ],
        "Kas" => &["sumber kas", "akun", "tempat kas", "akun kas"],
        _ => &[],
    }
}

pub fn suggest_local_mapping(
    dataset: CsvDataset,
    headers: &[String],
) -> HashMap<String, Option<usize>> {
    let mut result = HashMap::new();
    for &field in dataset_fields(dataset) {
        let mut candidates = vec![normalize_key(field)];
        candidates.extend(field_aliases(field).iter().map(|a| normalize_key(a)));
        let matches: Vec<usize> = headers
            .iter()
            .enumerate()
            .filter_map(|(idx, h)| candidates.contains(&normalize_key(h)).then_some(idx))
            .collect();
        result.insert(
            field.to_string(),
            (matches.len() == 1).then_some(matches[0]),
        );
    }
    result
}

/// Parses CSV text into a validated, non-mutating preview for any of the 5 INVOA datasets.
pub fn preview_csv_import(
    batch_id: impl Into<String>,
    filename: impl Into<String>,
    text: &str,
    dataset: CsvDataset,
    ctx: &ProfileContext,
    options: CsvPreviewOptions<'_>,
) -> Result<CsvImportPreview, OcrCsvError> {
    let filename = filename.into();
    if has_unsafe_chars(&filename) {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Nama berkas CSV mengandung karakter tidak diizinkan.",
        ));
    }
    let max_rows = options.max_rows.unwrap_or(MAX_CSV_ROWS);
    let cleaned = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    if cleaned.trim().is_empty() {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Berkas CSV tidak boleh kosong.",
        ));
    }

    let delimiter = detect_delimiter(cleaned);
    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(true)
        .flexible(true)
        .from_reader(cleaned.as_bytes());

    let headers: Vec<String> = rdr
        .headers()
        .map_err(|e| {
            OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Header CSV tidak dapat dibaca: {e}"),
            )
        })?
        .iter()
        .map(|h| h.trim().to_string())
        .collect();

    if headers.is_empty() || headers.len() > MAX_CSV_COLUMNS {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            format!("Jumlah kolom CSV harus 1 sampai {MAX_CSV_COLUMNS}."),
        ));
    }
    if headers.iter().any(|h| has_unsafe_chars(h)) {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Header CSV mengandung karakter kontrol atau BiDi tidak diizinkan.",
        ));
    }

    let mut raw_rows = Vec::new();
    for rec in rdr.records() {
        let record = rec.map_err(|e| {
            OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Baris CSV tidak valid: {e}"),
            )
        })?;
        let cells: Vec<String> = record.iter().map(|c| c.trim().to_string()).collect();
        if cells.iter().all(String::is_empty) {
            continue;
        }
        raw_rows.push(cells);
        if raw_rows.len() > max_rows {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Jumlah baris CSV melebihi batas maksimal {max_rows} baris."),
            ));
        }
    }
    if raw_rows.is_empty() {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Berkas CSV tidak memiliki baris data.",
        ));
    }

    let sample_rows: Vec<Vec<String>> = raw_rows.iter().take(3).cloned().collect();
    let (mapping, mapping_source) = match options.ai_suggester {
        Some(suggester) => match suggester.suggest(dataset, &headers, &sample_rows) {
            Ok(ai_map) => {
                let mut normalized = HashMap::new();
                let mut used_cols = HashSet::new();
                let mut valid_ai_map = true;
                for &field in dataset_fields(dataset) {
                    let mapped = ai_map
                        .get(field)
                        .copied()
                        .filter(|&idx| idx < headers.len());
                    if let Some(col) = mapped
                        && !used_cols.insert(col)
                    {
                        valid_ai_map = false;
                        break;
                    }
                    normalized.insert(field.to_string(), mapped);
                }
                let all_required_mapped = required_fields(dataset)
                    .iter()
                    .all(|&req| normalized.get(req).and_then(|opt| *opt).is_some());
                if valid_ai_map && all_required_mapped {
                    (normalized, MappingSource::Ai)
                } else {
                    (
                        suggest_local_mapping(dataset, &headers),
                        MappingSource::LocalFallback,
                    )
                }
            }
            Err(_) => (
                suggest_local_mapping(dataset, &headers),
                MappingSource::LocalFallback,
            ),
        },
        None => (
            suggest_local_mapping(dataset, &headers),
            MappingSource::LocalFallback,
        ),
    };

    let content_fingerprint = sha256_hex(cleaned.as_bytes());
    let is_duplicate_batch = ctx
        .existing_batch_fingerprints
        .contains(&(dataset, content_fingerprint.clone()));

    let (rows, summary, impact) = evaluate_rows(
        dataset,
        &raw_rows,
        &mapping,
        &HashMap::new(),
        ctx,
        options.expense_mode,
    );

    Ok(CsvImportPreview {
        batch_id: batch_id.into(),
        profile_id: ctx.profile_id.clone(),
        dataset,
        filename,
        version: 1,
        status: ImportBatchStatus::Preview,
        content_fingerprint,
        is_duplicate_batch,
        headers,
        mapping,
        mapping_source,
        expense_mode: options.expense_mode,
        rows,
        summary,
        impact,
        raw_rows,
        row_overrides: HashMap::new(),
    })
}

/// Applies column remapping, mode change, or cell corrections to a CSV preview
/// and returns a new versioned preview without mutating store data.
pub fn revise_csv_preview(
    preview: &CsvImportPreview,
    session_profile_id: &str,
    expected_version: u32,
    patch: CsvPreviewPatch,
    ctx: &ProfileContext,
) -> Result<CsvImportPreview, OcrCsvError> {
    if preview.profile_id != session_profile_id || ctx.profile_id != session_profile_id {
        return Err(OcrCsvError::forbidden_profile());
    }
    if preview.status != ImportBatchStatus::Preview {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Pratinjau CSV sudah dikonfirmasi atau dibatalkan.",
        ));
    }
    if preview.version != expected_version {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Versi pratinjau CSV berubah. Muat ulang pratinjau terbaru.",
        ));
    }

    let mut mapping = preview.mapping.clone();
    let mut mapping_source = preview.mapping_source;
    if let Some(new_map) = patch.mapping {
        let valid_fields = dataset_fields(preview.dataset);
        for (field, col_opt) in new_map {
            if !valid_fields.contains(&field.as_str()) {
                return Err(OcrCsvError::new(
                    ErrorCode::InvalidInput,
                    format!("Kolom target \"{field}\" tidak dikenal untuk dataset ini."),
                ));
            }
            let mapped = col_opt.filter(|&idx| idx < preview.headers.len());
            mapping.insert(field, mapped);
        }
        mapping_source = MappingSource::Manual;
    }

    let expense_mode = patch.expense_mode.unwrap_or(preview.expense_mode);
    let mut row_overrides = preview.row_overrides.clone();
    let valid_fields = dataset_fields(preview.dataset);
    for (row_idx, edits) in patch.row_edits {
        if row_idx == 0 || row_idx > preview.raw_rows.len() {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Nomor baris {row_idx} di luar rentang data."),
            ));
        }
        let entry = row_overrides.entry(row_idx).or_default();
        for (field, value) in edits {
            if !valid_fields.contains(&field.as_str()) {
                return Err(OcrCsvError::new(
                    ErrorCode::InvalidInput,
                    format!("Kolom \"{field}\" tidak dikenal untuk dataset ini."),
                ));
            }
            entry.insert(field, value.trim().to_string());
        }
    }

    let (rows, summary, impact) = evaluate_rows(
        preview.dataset,
        &preview.raw_rows,
        &mapping,
        &row_overrides,
        ctx,
        expense_mode,
    );

    Ok(CsvImportPreview {
        version: preview.version + 1,
        mapping,
        mapping_source,
        expense_mode,
        rows,
        summary,
        impact,
        raw_rows: preview.raw_rows.clone(),
        row_overrides,
        ..preview.clone()
    })
}

/// Cancels a pending CSV import preview without mutating store data.
pub fn cancel_csv_import(
    preview: &CsvImportPreview,
    session_profile_id: &str,
    expected_version: u32,
) -> Result<CsvImportPreview, OcrCsvError> {
    if preview.profile_id != session_profile_id {
        return Err(OcrCsvError::forbidden_profile());
    }
    if preview.status != ImportBatchStatus::Preview {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Pratinjau CSV tidak dapat dibatalkan karena statusnya sudah berubah.",
        ));
    }
    if preview.version != expected_version {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Versi pratinjau CSV berubah. Muat ulang pratinjau terbaru.",
        ));
    }
    let mut cancelled = preview.clone();
    cancelled.status = ImportBatchStatus::Cancelled;
    Ok(cancelled)
}

/// Validates isolation, idempotency, batch fingerprint dedup, version, and non-empty valid rows
/// before delegating atomic commit (including live per-account cash balance checks) to `CsvImportSink`.
pub fn confirm_csv_import(
    sink: &mut dyn CsvImportSink,
    preview: &CsvImportPreview,
    session_profile_id: &str,
    expected_version: u32,
    idempotency_key: &str,
) -> Result<ConfirmCsvResult, OcrCsvError> {
    if preview.profile_id != session_profile_id {
        return Err(OcrCsvError::forbidden_profile());
    }
    let key = idempotency_key.trim();
    if key.is_empty() || key.len() > 128 || has_unsafe_chars(key) {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Idempotency-Key tidak valid.",
        ));
    }
    if let Some(previous) = sink.find_idempotent_import(session_profile_id, key) {
        if previous.batch_id != preview.batch_id {
            return Err(OcrCsvError::new(
                ErrorCode::DuplicateRequest,
                "Idempotency-Key sudah dipakai untuk batch impor lain.",
            ));
        }
        return Ok(ConfirmCsvResult {
            replayed: true,
            ..previous
        });
    }
    if preview.status != ImportBatchStatus::Preview {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Pratinjau CSV sudah dikonfirmasi atau dibatalkan.",
        ));
    }
    if preview.version != expected_version {
        return Err(OcrCsvError::new(
            ErrorCode::ConflictVersion,
            "Versi pratinjau CSV berubah. Muat ulang pratinjau terbaru.",
        ));
    }
    if preview.is_duplicate_batch
        || sink.has_batch_fingerprint(
            session_profile_id,
            preview.dataset,
            &preview.content_fingerprint,
        )
    {
        return Err(OcrCsvError::new(
            ErrorCode::DuplicateRequest,
            "Berkas CSV yang identik sudah pernah diimpor sebelumnya.",
        ));
    }
    if preview.summary.valid == 0 {
        return Err(OcrCsvError::new(
            ErrorCode::InvalidInput,
            "Tidak ada baris valid untuk diimpor.",
        ));
    }

    sink.commit_csv_import(preview, key)
}

pub(crate) fn evaluate_rows(
    dataset: CsvDataset,
    raw_rows: &[Vec<String>],
    mapping: &HashMap<String, Option<usize>>,
    row_overrides: &HashMap<usize, HashMap<String, String>>,
    ctx: &ProfileContext,
    expense_mode: ExpenseImportMode,
) -> (Vec<CsvPreviewRow>, CsvPreviewSummary, CsvImpactPreview) {
    let mut seen: HashSet<String> = match dataset {
        CsvDataset::Customer => ctx
            .existing_customer_names
            .iter()
            .map(|k| format!("customer:{}", normalize_key(k)))
            .collect(),
        CsvDataset::Material => ctx
            .existing_material_names
            .iter()
            .map(|k| format!("material:{}", normalize_key(k)))
            .collect(),
        CsvDataset::Recipe => ctx
            .existing_recipe_keys
            .iter()
            .map(|k| format!("recipe:{}", normalize_composite_key(k)))
            .collect(),
        CsvDataset::Invoice => ctx
            .existing_invoice_keys
            .iter()
            .map(|k| format!("invoice:{}", normalize_composite_key(k)))
            .collect(),
        CsvDataset::Expense => ctx
            .existing_expense_keys
            .iter()
            .map(|k| format!("expense:{}", normalize_composite_key(k)))
            .collect(),
    };

    let mut rows = Vec::with_capacity(raw_rows.len());
    let mut cash_delta_rp = 0i64;
    let mut cash_by_account = std::collections::BTreeMap::new();
    let mut paid_invoice_numbers = HashSet::new();
    let mut invoice_headers: HashMap<String, (String, String, String)> = HashMap::new();
    let mut stock_additions = Vec::new();
    let mut notes = Vec::new();

    for (idx, cells) in raw_rows.iter().enumerate() {
        let mut values = HashMap::new();
        for &field in dataset_fields(dataset) {
            let mapped_val = mapping
                .get(field)
                .and_then(|opt| *opt)
                .and_then(|col| cells.get(col))
                .map(|s| s.trim().to_string())
                .unwrap_or_default();
            let val = row_overrides
                .get(&(idx + 1))
                .and_then(|m| m.get(field))
                .cloned()
                .unwrap_or(mapped_val);
            values.insert(field.to_string(), val);
        }

        let mut issues = Vec::new();
        for (k, v) in &values {
            if has_unsafe_chars(v) {
                issues.push(format!(
                    "Kolom \"{k}\" mengandung karakter tidak diizinkan."
                ));
            }
        }
        for &req in required_fields(dataset) {
            if values.get(req).map(String::as_str).unwrap_or("").is_empty() {
                issues.push(format!("Kolom wajib \"{req}\" kosong."));
            }
        }

        validate_dataset_fields(dataset, &values, ctx, &mut invoice_headers, &mut issues);

        let key = duplicate_key(dataset, &values);
        let status = if !issues.is_empty() {
            CsvRowStatus::Error
        } else if seen.contains(&key) {
            issues.push("Data duplikat terdeteksi.".to_string());
            CsvRowStatus::Duplicate
        } else {
            seen.insert(key.clone());
            CsvRowStatus::Valid
        };

        if status == CsvRowStatus::Valid {
            match dataset {
                CsvDataset::Material => {
                    if let (Some(name), Some(unit_raw), Some(stock_raw)) = (
                        values.get("Bahan"),
                        values.get("Satuan"),
                        values.get("Stok"),
                    ) && !stock_raw.is_empty()
                        && let (Ok(unit), Ok(stock_scaled)) = (
                            parse_unit(unit_raw),
                            parse_scaled_decimal(stock_raw, QTY_SCALE),
                        )
                        && stock_scaled > 0
                    {
                        if let Some(base_scaled) = stock_scaled.checked_mul(unit.factor_to_base()) {
                            stock_additions.push(StockAddition {
                                name: name.clone(),
                                unit: unit.base_unit().as_str().to_string(),
                                delta_base_scaled: base_scaled,
                            });
                        } else {
                            notes.push(format!(
                                "Stok \"{name}\" melebihi batas perhitungan satuan dasar."
                            ));
                        }
                    }
                }
                CsvDataset::Invoice => {
                    let st = normalize_key(values.get("Status").map(String::as_str).unwrap_or(""));
                    if st == "lunas" {
                        let inv_no =
                            normalize_key(values.get("Nomor").map(String::as_str).unwrap_or(""));
                        paid_invoice_numbers.insert(inv_no);
                    }
                }
                CsvDataset::Expense => {
                    if expense_mode == ExpenseImportMode::CurrentTransaction
                        && let Some(total_raw) = values.get("Total")
                        && let Ok(total_rp) = parse_rupiah_int(total_raw)
                    {
                        let account = if values["Kas"].is_empty() {
                            ctx.find_cash_account(&ctx.default_cash_account_id)
                        } else {
                            ctx.find_cash_account_by_name(&values["Kas"])
                        };
                        if let Some(account) = account {
                            let balance = cash_by_account.entry(account.id.clone()).or_insert(
                                CashAccountImpact {
                                    before_rp: account.balance_rp,
                                    after_rp: account.balance_rp,
                                },
                            );
                            balance.after_rp = balance.after_rp.saturating_sub(total_rp);
                        }
                        match cash_delta_rp.checked_sub(total_rp) {
                            Some(next_delta) => cash_delta_rp = next_delta,
                            None => notes.push(
                                "Total pengeluaran melebihi batas perhitungan kas.".to_string(),
                            ),
                        }
                    }
                }
                CsvDataset::Customer | CsvDataset::Recipe => {}
            }
        }

        rows.push(CsvPreviewRow {
            row_index: idx + 1,
            values,
            status,
            duplicate_fingerprint: Some(key),
            issues,
        });
    }

    if dataset == CsvDataset::Invoice {
        notes.push(
            "BR-15: Invoice historis Lunas tidak menambah saldo kas atau pemasukan baru."
                .to_string(),
        );
    } else if dataset == CsvDataset::Expense && expense_mode == ExpenseImportMode::Historical {
        notes.push(
            "Mode historis: pengeluaran yang diimpor tidak mengurangi saldo kas berjalan."
                .to_string(),
        );
    }

    // The legacy scalar fields describe only a single account.
    let (cash_before_rp, cash_after_rp) = match cash_by_account.first_key_value() {
        Some((_, balance)) if cash_by_account.len() == 1 => {
            (Some(balance.before_rp), Some(balance.after_rp))
        }
        _ => (None, None),
    };

    let summary = CsvPreviewSummary {
        valid: rows
            .iter()
            .filter(|r| r.status == CsvRowStatus::Valid)
            .count(),
        duplicate: rows
            .iter()
            .filter(|r| r.status == CsvRowStatus::Duplicate)
            .count(),
        error: rows
            .iter()
            .filter(|r| r.status == CsvRowStatus::Error)
            .count(),
    };
    let impact = CsvImpactPreview {
        cash_by_account,
        cash_before_rp,
        cash_delta_rp,
        cash_after_rp,
        revenue_delta_rp: 0,
        historical_paid_invoice_count: paid_invoice_numbers.len(),
        stock_additions,
        notes,
    };

    (rows, summary, impact)
}

fn validate_dataset_fields(
    dataset: CsvDataset,
    values: &HashMap<String, String>,
    ctx: &ProfileContext,
    invoice_headers: &mut HashMap<String, (String, String, String)>,
    issues: &mut Vec<String>,
) {
    if let Some(date) = values.get("Tanggal")
        && !date.is_empty()
        && let Err(e) = validate_iso_date(date)
    {
        issues.push(e.message);
    }

    match dataset {
        CsvDataset::Customer => {}
        CsvDataset::Material => {
            if let Some(cat_raw) = values.get("Kategori")
                && !cat_raw.is_empty()
                && !matches!(cat_raw.as_str(), "Bahan" | "Kemasan" | "Operasional")
            {
                issues.push(format!(
                    "Kategori \"{cat_raw}\" harus Bahan, Kemasan, atau Operasional."
                ));
            }
            if let Some(unit_raw) = values.get("Satuan")
                && !unit_raw.is_empty()
                && let Err(e) = parse_unit(unit_raw)
            {
                issues.push(e.message);
            }
            if let Some(stok_raw) = values.get("Stok")
                && !stok_raw.is_empty()
            {
                // BR-02: opening stock may be zero, never negative.
                match parse_scaled_decimal(stok_raw, QTY_SCALE) {
                    Ok(v) if v > 0 => {
                        if values
                            .get("Tanggal")
                            .map(String::as_str)
                            .unwrap_or("")
                            .is_empty()
                        {
                            issues.push(
                                "Kolom \"Tanggal\" wajib diisi saat stok awal lebih dari nol."
                                    .to_string(),
                            );
                        }
                    }
                    Ok(0) => {}
                    _ => issues.push("Nilai \"Stok\" tidak valid atau negatif.".to_string()),
                }
            }
            if let Some(price_raw) = values.get("Harga dasar")
                && !price_raw.is_empty()
            {
                match parse_scaled_decimal(price_raw, crate::units::PRICE_SCALE) {
                    Ok(v) if v > 0 => {}
                    _ => issues
                        .push("Nominal \"Harga dasar\" harus lebih besar dari nol.".to_string()),
                }
            }
        }
        CsvDataset::Recipe => {
            if let Some(porsi_raw) = values.get("Porsi")
                && !porsi_raw.is_empty()
            {
                match parse_scaled_decimal(porsi_raw, QTY_SCALE) {
                    Ok(v) if v > 0 => {}
                    _ => issues
                        .push("Nilai \"Porsi\" harus lebih besar dari nol (BR-02).".to_string()),
                }
            }
            if let Some(harga_jual_raw) = values.get("Harga jual")
                && !harga_jual_raw.is_empty()
            {
                match parse_rupiah_int(harga_jual_raw) {
                    Ok(v) if v > 0 => {}
                    _ => issues.push("Nominal \"Harga jual\" tidak valid.".to_string()),
                }
            }
            if let Some(jumlah_raw) = values.get("Jumlah")
                && !jumlah_raw.is_empty()
            {
                match parse_scaled_decimal(jumlah_raw, QTY_SCALE) {
                    Ok(v) if v > 0 => {}
                    _ => issues
                        .push("Nilai \"Jumlah\" harus lebih besar dari nol (BR-02).".to_string()),
                }
            }
            if let (Some(bahan), Some(unit_raw)) = (values.get("Bahan"), values.get("Satuan"))
                && !bahan.is_empty()
                && !unit_raw.is_empty()
            {
                match parse_unit(unit_raw) {
                    Ok(unit) => match ctx.find_ingredient_by_name(bahan) {
                        Some(existing) if unit.base_unit() != existing.base_unit => {
                            issues.push(format!(
                                "Satuan \"{}\" tidak kompatibel dengan satuan dasar \"{}\" untuk {}.",
                                unit.as_str(),
                                existing.base_unit.as_str(),
                                existing.name
                            ));
                        }
                        None => {
                            issues.push(format!(
                                "Bahan \"{bahan}\" belum terdaftar pada profil aktif."
                            ));
                        }
                        Some(_) => {}
                    },
                    Err(e) => issues.push(e.message),
                }
            }
        }
        CsvDataset::Invoice => {
            let parsed_qty = values
                .get("Jumlah")
                .filter(|s| !s.is_empty())
                .map(|s| parse_scaled_decimal(s, QTY_SCALE));
            if let Some(ref res) = parsed_qty
                && !matches!(res, Ok(v) if *v > 0)
            {
                issues.push("Nilai \"Jumlah\" harus lebih besar dari nol (BR-02).".to_string());
            }
            let parsed_harga = values
                .get("Harga")
                .filter(|s| !s.is_empty())
                .map(|s| parse_rupiah_int(s));
            if let Some(ref res) = parsed_harga
                && !matches!(res, Ok(v) if *v > 0)
            {
                issues.push("Nominal \"Harga\" tidak valid.".to_string());
            }
            let parsed_total = values
                .get("Total")
                .filter(|s| !s.is_empty())
                .map(|s| parse_rupiah_int(s));
            if let Some(ref res) = parsed_total
                && !matches!(res, Ok(v) if *v > 0)
            {
                issues.push("Nominal \"Total\" tidak valid.".to_string());
            }
            if let (Some(Ok(qty_scaled)), Some(Ok(harga_rp)), Some(Ok(total_rp))) =
                (parsed_qty, parsed_harga, parsed_total)
                && qty_scaled > 0
                && harga_rp > 0
                && total_rp > 0
            {
                let expected_total = ((qty_scaled as i128) * (harga_rp as i128)
                    + (QTY_SCALE as i128) / 2)
                    / (QTY_SCALE as i128);
                if expected_total != total_rp as i128 {
                    issues.push(format!(
                        "Nominal \"Total\" ({total_rp}) tidak cocok dengan Jumlah x Harga ({expected_total})."
                    ));
                }
            }
            if let Some(status_raw) = values.get("Status")
                && !status_raw.is_empty()
            {
                let norm = normalize_key(status_raw);
                if !matches!(norm.as_str(), "lunas" | "belum dibayar" | "draft" | "batal") {
                    issues.push(format!("Status invoice \"{status_raw}\" tidak dikenali."));
                }
            }
            let inv_no = normalize_key(values.get("Nomor").map(String::as_str).unwrap_or(""));
            if !inv_no.is_empty() && issues.is_empty() {
                let header = (
                    normalize_key(values.get("Pelanggan").map(String::as_str).unwrap_or("")),
                    values.get("Tanggal").cloned().unwrap_or_default(),
                    normalize_key(values.get("Status").map(String::as_str).unwrap_or("")),
                );
                if let Some(existing) = invoice_headers.get(&inv_no) {
                    if existing != &header {
                        issues.push(
                            "Baris dengan nomor invoice sama harus memiliki pelanggan, tanggal, dan status yang konsisten."
                                .to_string(),
                        );
                    }
                } else {
                    invoice_headers.insert(inv_no, header);
                }
            }
        }
        CsvDataset::Expense => {
            if let Some(total_raw) = values.get("Total")
                && !total_raw.is_empty()
            {
                match parse_rupiah_int(total_raw) {
                    Ok(v) if v > 0 => {}
                    _ => issues.push("Nominal \"Total\" harus lebih besar dari nol.".to_string()),
                }
            }
            if let Some(kas_raw) = values.get("Kas")
                && !kas_raw.is_empty()
                && ctx.find_cash_account_by_name(kas_raw).is_none()
            {
                issues.push(format!(
                    "Akun kas \"{kas_raw}\" tidak ditemukan pada profil aktif."
                ));
            }
        }
    }
}

fn normalize_composite_key(raw: &str) -> String {
    raw.split("::")
        .map(normalize_key)
        .collect::<Vec<_>>()
        .join("::")
}

pub(crate) fn duplicate_key(dataset: CsvDataset, values: &HashMap<String, String>) -> String {
    let get = |k: &str| normalize_key(values.get(k).map(String::as_str).unwrap_or(""));
    match dataset {
        CsvDataset::Customer => format!("customer:{}", get("Pelanggan")),
        CsvDataset::Material => format!("material:{}", get("Bahan")),
        CsvDataset::Recipe => format!("recipe:{}::{}", get("Menu"), get("Bahan")),
        // Key includes item name so legitimate multi-item invoices share the same invoice number.
        CsvDataset::Invoice => format!("invoice:{}::{}", get("Nomor"), get("Item")),
        CsvDataset::Expense => {
            let total_norm = values
                .get("Total")
                .and_then(|raw| parse_rupiah_int(raw).ok())
                .map(|v| v.to_string())
                .unwrap_or_else(|| get("Total"));
            format!(
                "expense:{}::{}::{}",
                get("Biaya"),
                get("Tanggal"),
                total_norm
            )
        }
    }
}

fn detect_delimiter(text: &str) -> u8 {
    let first_line = text.lines().next().unwrap_or("");
    let comma = first_line.matches(',').count();
    let semi = first_line.matches(';').count();
    let tab = first_line.matches('\t').count();
    if tab >= semi && tab >= comma && tab > 0 {
        b'\t'
    } else if semi >= comma && semi > 0 {
        b';'
    } else {
        b','
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for b in digest {
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}
