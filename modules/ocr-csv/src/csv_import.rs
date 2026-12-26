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
pub struct CsvImpactPreview {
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
    #[serde(skip)]
    pub(crate) raw_rows: Vec<Vec<String>>,
    #[serde(skip)]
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
                for &field in dataset_fields(dataset) {
                    let mapped = ai_map
                        .get(field)
                        .copied()
                        .filter(|&idx| idx < headers.len());
                    normalized.insert(field.to_string(), mapped);
                }
                (normalized, MappingSource::Ai)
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
        filename: filename.into(),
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
        mapping.clear();
        for &field in dataset_fields(preview.dataset) {
            let mapped = new_map
                .get(field)
                .copied()
                .flatten()
                .filter(|&idx| idx < preview.headers.len());
            mapping.insert(field.to_string(), mapped);
        }
        mapping_source = MappingSource::Manual;
    }

    let expense_mode = patch.expense_mode.unwrap_or(preview.expense_mode);
    let mut row_overrides = preview.row_overrides.clone();
    for (row_idx, edits) in patch.row_edits {
        if row_idx == 0 || row_idx > preview.raw_rows.len() {
            return Err(OcrCsvError::new(
                ErrorCode::InvalidInput,
                format!("Nomor baris {row_idx} di luar rentang data."),
            ));
        }
        let entry = row_overrides.entry(row_idx).or_default();
        for (field, value) in edits {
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

/// Validates isolation, idempotency, batch fingerprint dedup, version, and cash balance
/// before delegating atomic import commit to `CsvImportSink`.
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
            .map(|k| format!("recipe:{k}"))
            .collect(),
        CsvDataset::Invoice => ctx
            .existing_invoice_keys
            .iter()
            .map(|k| format!("invoice:{k}"))
            .collect(),
        CsvDataset::Expense => ctx
            .existing_expense_keys
            .iter()
            .map(|k| format!("expense:{k}"))
            .collect(),
    };

    let mut rows = Vec::with_capacity(raw_rows.len());
    let mut cash_delta_rp = 0i64;
    let mut historical_paid_invoice_count = 0usize;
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

        validate_dataset_fields(dataset, &values, ctx, &mut issues);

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
                        let base_scaled = stock_scaled * unit.factor_to_base();
                        stock_additions.push(StockAddition {
                            name: name.clone(),
                            unit: unit.base_unit().as_str().to_string(),
                            delta_base_scaled: base_scaled,
                        });
                    }
                }
                CsvDataset::Invoice => {
                    let st = normalize_key(values.get("Status").map(String::as_str).unwrap_or(""));
                    if st == "lunas" {
                        historical_paid_invoice_count += 1;
                    }
                }
                CsvDataset::Expense => {
                    if expense_mode == ExpenseImportMode::CurrentTransaction
                        && let Some(total_raw) = values.get("Total")
                        && let Ok(total_rp) = parse_rupiah_int(total_raw)
                    {
                        cash_delta_rp = cash_delta_rp.saturating_sub(total_rp);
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

    let (cash_before_rp, cash_after_rp) = if dataset == CsvDataset::Expense
        && expense_mode == ExpenseImportMode::CurrentTransaction
    {
        let before = ctx
            .find_cash_account(&ctx.default_cash_account_id)
            .map(|a| a.balance_rp);
        let after = before.and_then(|b| b.checked_add(cash_delta_rp));
        (before, after)
    } else {
        (None, None)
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
        cash_before_rp,
        cash_delta_rp,
        cash_after_rp,
        revenue_delta_rp: 0,
        historical_paid_invoice_count,
        stock_additions,
        notes,
    };

    (rows, summary, impact)
}

fn validate_dataset_fields(
    dataset: CsvDataset,
    values: &HashMap<String, String>,
    ctx: &ProfileContext,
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
                    Ok(v) if v >= 0 => {}
                    _ => issues.push("Stok awal tidak boleh negatif.".to_string()),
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
                && !unit_raw.is_empty()
            {
                match parse_unit(unit_raw) {
                    Ok(unit) => {
                        if let Some(existing) = ctx
                            .ingredients
                            .iter()
                            .find(|i| normalize_key(&i.name) == normalize_key(bahan))
                            && unit.base_unit() != existing.base_unit
                        {
                            issues.push(format!(
                                "Satuan \"{}\" tidak kompatibel dengan satuan dasar \"{}\" untuk {}.",
                                unit.as_str(),
                                existing.base_unit.as_str(),
                                existing.name
                            ));
                        }
                    }
                    Err(e) => issues.push(e.message),
                }
            }
        }
        CsvDataset::Invoice => {
            if let Some(qty_raw) = values.get("Jumlah")
                && !qty_raw.is_empty()
            {
                match parse_scaled_decimal(qty_raw, QTY_SCALE) {
                    Ok(v) if v > 0 => {}
                    _ => issues
                        .push("Nilai \"Jumlah\" harus lebih besar dari nol (BR-02).".to_string()),
                }
            }
            if let Some(harga_raw) = values.get("Harga")
                && !harga_raw.is_empty()
            {
                match parse_rupiah_int(harga_raw) {
                    Ok(v) if v > 0 => {}
                    _ => issues.push("Nominal \"Harga\" tidak valid.".to_string()),
                }
            }
            if let Some(total_raw) = values.get("Total")
                && !total_raw.is_empty()
            {
                match parse_rupiah_int(total_raw) {
                    Ok(v) if v > 0 => {}
                    _ => issues.push("Nominal \"Total\" tidak valid.".to_string()),
                }
            }
            if let Some(status_raw) = values.get("Status")
                && !status_raw.is_empty()
            {
                let norm = normalize_key(status_raw);
                if !matches!(
                    norm.as_str(),
                    "lunas" | "belum dibayar" | "terbit" | "draft" | "batal"
                ) {
                    issues.push(format!("Status invoice \"{status_raw}\" tidak dikenali."));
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

pub(crate) fn duplicate_key(dataset: CsvDataset, values: &HashMap<String, String>) -> String {
    let get = |k: &str| normalize_key(values.get(k).map(String::as_str).unwrap_or(""));
    match dataset {
        CsvDataset::Customer => format!("customer:{}", get("Pelanggan")),
        CsvDataset::Material => format!("material:{}", get("Bahan")),
        CsvDataset::Recipe => format!("recipe:{}::{}", get("Menu"), get("Bahan")),
        // Key includes item name so legitimate multi-item invoices share the same invoice number.
        CsvDataset::Invoice => format!("invoice:{}::{}", get("Nomor"), get("Item")),
        CsvDataset::Expense => {
            format!(
                "expense:{}::{}::{}",
                get("Biaya"),
                get("Tanggal"),
                get("Total")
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
