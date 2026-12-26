use crate::csv_import::{ConfirmCsvResult, CsvImportPreview, CsvImportSink, CsvRowStatus};
use crate::error::{ErrorCode, OcrCsvError};
use crate::models::{
    CsvDataset, DraftStatus, ExpenseImportMode, ImportBatchStatus, IngredientSnapshot,
    PartnerSnapshot, ProfileContext, normalize_key,
};
use crate::ocr::{OcrPurchaseDraft, PurchaseApprovalSink};
use crate::units::{
    BaseUnit, PRICE_SCALE, QTY_SCALE, divide_scaled_price, parse_rupiah_int, parse_scaled_decimal,
    parse_unit,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PurchaseRecord {
    pub id: String,
    pub profile_id: String,
    pub supplier_id: String,
    pub ingredient_id: String,
    pub cash_account_id: String,
    pub quantity_base_scaled: i64,
    pub base_unit: BaseUnit,
    pub total_price_rp: i64,
    pub unit_price_per_base_scaled: i64,
    pub receipt_number: Option<String>,
    pub source_channel: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CashMovementRecord {
    pub id: String,
    pub profile_id: String,
    pub cash_account_id: String,
    pub direction: String,
    pub amount_rp: i64,
    pub source_type: String,
    pub source_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockMovementRecord {
    pub id: String,
    pub profile_id: String,
    pub ingredient_id: String,
    pub source_type: String,
    pub qty_delta_base: i64,
    pub source_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceHistoryRecord {
    pub id: String,
    pub profile_id: String,
    pub ingredient_id: String,
    pub price_kind: String,
    pub unit_price_per_base_scaled: i64,
    pub source_channel: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedRecipeRecord {
    pub menu_name: String,
    pub portions_scaled: i64,
    pub selling_price_rp: i64,
    pub ingredient_name: String,
    pub qty_scaled: i64,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedInvoiceRecord {
    pub invoice_number: String,
    pub customer_name: String,
    pub item_name: String,
    pub total_rp: i64,
    pub status: String,
    pub is_historical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedExpenseRecord {
    pub id: String,
    pub title: String,
    pub expense_date: String,
    pub amount_rp: i64,
    pub cash_account_id: String,
    pub is_historical: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditLogRecord {
    pub id: String,
    pub profile_id: String,
    pub source_channel: String,
    pub action: String,
    pub entity_type: String,
    pub entity_id: String,
    pub plan_version: u32,
    pub outcome: String,
}

/// Reference in-memory store modeling the atomic PostgreSQL transactions in `0001_initial_schema.sql`.
#[derive(Debug, Clone)]
pub struct InMemoryImportStore {
    pub context: ProfileContext,
    pub purchases: Vec<PurchaseRecord>,
    pub imported_customers: Vec<PartnerSnapshot>,
    pub imported_materials: Vec<IngredientSnapshot>,
    pub imported_recipes: Vec<ImportedRecipeRecord>,
    pub imported_invoices: Vec<ImportedInvoiceRecord>,
    pub imported_expenses: Vec<ImportedExpenseRecord>,
    pub recorded_revenue_rp: i64,
    pub cash_movements: Vec<CashMovementRecord>,
    pub stock_movements: Vec<StockMovementRecord>,
    pub price_histories: Vec<PriceHistoryRecord>,
    pub audit_logs: Vec<AuditLogRecord>,
    idempotent_purchases: HashMap<(String, String), OcrPurchaseDraft>,
    idempotent_imports: HashMap<(String, String), ConfirmCsvResult>,
}

impl InMemoryImportStore {
    pub fn new(context: ProfileContext) -> Self {
        Self {
            context,
            purchases: Vec::new(),
            imported_customers: Vec::new(),
            imported_materials: Vec::new(),
            imported_recipes: Vec::new(),
            imported_invoices: Vec::new(),
            imported_expenses: Vec::new(),
            recorded_revenue_rp: 0,
            cash_movements: Vec::new(),
            stock_movements: Vec::new(),
            price_histories: Vec::new(),
            audit_logs: Vec::new(),
            idempotent_purchases: HashMap::new(),
            idempotent_imports: HashMap::new(),
        }
    }

    pub fn cash_balance_rp(&self, cash_account_id: &str) -> Option<i64> {
        self.context
            .find_cash_account(cash_account_id)
            .map(|a| a.balance_rp)
    }

    pub fn ingredient(&self, ingredient_id: &str) -> Option<&IngredientSnapshot> {
        self.context.find_ingredient(ingredient_id)
    }
}

impl PurchaseApprovalSink for InMemoryImportStore {
    fn find_idempotent_purchase(
        &self,
        profile_id: &str,
        idempotency_key: &str,
    ) -> Option<OcrPurchaseDraft> {
        self.idempotent_purchases
            .get(&(profile_id.to_string(), idempotency_key.to_string()))
            .cloned()
    }

    fn current_cash_balance_rp(&self, profile_id: &str, cash_account_id: &str) -> Option<i64> {
        if self.context.profile_id != profile_id {
            return None;
        }
        self.cash_balance_rp(cash_account_id)
    }

    fn commit_ocr_purchase(
        &mut self,
        draft: &OcrPurchaseDraft,
        idempotency_key: &str,
    ) -> Result<OcrPurchaseDraft, OcrCsvError> {
        if self.context.profile_id != draft.profile_id {
            return Err(OcrCsvError::forbidden_profile());
        }
        let supplier_id = draft
            .supplier_id
            .clone()
            .ok_or_else(|| OcrCsvError::new(ErrorCode::NeedsCorrection, "Pemasok kosong."))?;
        let ingredient_id = draft
            .ingredient_id
            .clone()
            .ok_or_else(|| OcrCsvError::new(ErrorCode::NeedsCorrection, "Bahan kosong."))?;
        if let Some(ref receipt_no) = draft.receipt_number {
            let dup_receipt = self.purchases.iter().any(|p| {
                p.profile_id == draft.profile_id
                    && p.supplier_id == supplier_id
                    && p.receipt_number.as_deref().map(normalize_key).as_deref()
                        == Some(&normalize_key(receipt_no))
            });
            if dup_receipt {
                return Err(OcrCsvError::new(
                    ErrorCode::DuplicateRequest,
                    "Bon dengan nomor dan pemasok yang sama sudah pernah dicatat.",
                ));
            }
        }

        let cash_idx = self
            .context
            .cash_accounts
            .iter()
            .position(|a| a.id == draft.cash_account_id)
            .ok_or_else(|| OcrCsvError::new(ErrorCode::NotFound, "Akun kas tidak ditemukan."))?;
        let ing_idx = self
            .context
            .ingredients
            .iter()
            .position(|i| i.id == ingredient_id)
            .ok_or_else(|| OcrCsvError::new(ErrorCode::NotFound, "Bahan tidak ditemukan."))?;

        let new_cash = self.context.cash_accounts[cash_idx]
            .balance_rp
            .checked_sub(draft.total_price_rp)
            .ok_or_else(|| OcrCsvError::new(ErrorCode::InvalidInput, "Overflow saldo kas."))?;
        if new_cash < 0 {
            return Err(OcrCsvError::new(
                ErrorCode::InsufficientBalance,
                "Saldo kas tidak mencukupi.",
            ));
        }
        let new_stock = self.context.ingredients[ing_idx]
            .stock_base_scaled
            .checked_add(draft.quantity_base_scaled)
            .ok_or_else(|| OcrCsvError::new(ErrorCode::InvalidInput, "Overflow stok bahan."))?;

        self.context.cash_accounts[cash_idx].balance_rp = new_cash;
        self.context.ingredients[ing_idx].stock_base_scaled = new_stock;
        // BR-08: latest_purchase_price updates; base_unit_price_scaled stays untouched.
        self.context.ingredients[ing_idx].latest_purchase_price_scaled =
            draft.unit_price_per_base_scaled;

        let purchase_id = format!("pur_{}", self.purchases.len() + 1);
        self.purchases.push(PurchaseRecord {
            id: purchase_id.clone(),
            profile_id: draft.profile_id.clone(),
            supplier_id,
            ingredient_id: ingredient_id.clone(),
            cash_account_id: draft.cash_account_id.clone(),
            quantity_base_scaled: draft.quantity_base_scaled,
            base_unit: draft.base_unit,
            total_price_rp: draft.total_price_rp,
            unit_price_per_base_scaled: draft.unit_price_per_base_scaled,
            receipt_number: draft.receipt_number.clone(),
            source_channel: "ocr".to_string(),
        });
        self.cash_movements.push(CashMovementRecord {
            id: format!("cm_{}", self.cash_movements.len() + 1),
            profile_id: draft.profile_id.clone(),
            cash_account_id: draft.cash_account_id.clone(),
            direction: "out".to_string(),
            amount_rp: draft.total_price_rp,
            source_type: "purchase".to_string(),
            source_id: purchase_id.clone(),
        });
        self.stock_movements.push(StockMovementRecord {
            id: format!("sm_{}", self.stock_movements.len() + 1),
            profile_id: draft.profile_id.clone(),
            ingredient_id: ingredient_id.clone(),
            source_type: "purchase".to_string(),
            qty_delta_base: draft.quantity_base_scaled,
            source_id: purchase_id.clone(),
        });
        self.price_histories.push(PriceHistoryRecord {
            id: format!("iph_{}", self.price_histories.len() + 1),
            profile_id: draft.profile_id.clone(),
            ingredient_id,
            price_kind: "purchase_history".to_string(),
            unit_price_per_base_scaled: draft.unit_price_per_base_scaled,
            source_channel: "ocr".to_string(),
        });
        self.audit_logs.push(AuditLogRecord {
            id: format!("aud_{}", self.audit_logs.len() + 1),
            profile_id: draft.profile_id.clone(),
            source_channel: "ocr".to_string(),
            action: "confirm_ocr_purchase".to_string(),
            entity_type: "purchase".to_string(),
            entity_id: purchase_id,
            plan_version: draft.version,
            outcome: "success".to_string(),
        });

        let mut approved = draft.clone();
        approved.status = DraftStatus::Approved;
        self.idempotent_purchases.insert(
            (draft.profile_id.clone(), idempotency_key.to_string()),
            approved.clone(),
        );
        Ok(approved)
    }
}

impl CsvImportSink for InMemoryImportStore {
    fn find_idempotent_import(
        &self,
        profile_id: &str,
        idempotency_key: &str,
    ) -> Option<ConfirmCsvResult> {
        self.idempotent_imports
            .get(&(profile_id.to_string(), idempotency_key.to_string()))
            .cloned()
    }

    fn has_batch_fingerprint(
        &self,
        profile_id: &str,
        dataset: CsvDataset,
        content_fingerprint: &str,
    ) -> bool {
        self.context.profile_id == profile_id
            && self
                .context
                .existing_batch_fingerprints
                .contains(&(dataset, content_fingerprint.to_string()))
    }

    fn commit_csv_import(
        &mut self,
        preview: &CsvImportPreview,
        idempotency_key: &str,
    ) -> Result<ConfirmCsvResult, OcrCsvError> {
        if self.context.profile_id != preview.profile_id {
            return Err(OcrCsvError::forbidden_profile());
        }

        let valid_rows: Vec<_> = preview
            .rows
            .iter()
            .filter(|r| r.status == CsvRowStatus::Valid)
            .collect();

        // Pre-validate all expense cash balances atomically before mutating any state.
        let mut pending_expenses = Vec::new();
        if preview.dataset == CsvDataset::Expense {
            let mut planned_deductions: HashMap<String, i64> = HashMap::new();
            for row in &valid_rows {
                let title = row.values.get("Biaya").cloned().unwrap_or_default();
                let date = row.values.get("Tanggal").cloned().unwrap_or_default();
                let amount_rp =
                    parse_rupiah_int(row.values.get("Total").map(String::as_str).unwrap_or(""))?;
                let account_id = match row.values.get("Kas").map(String::as_str).unwrap_or("") {
                    "" => self.context.default_cash_account_id.clone(),
                    kas_name => self
                        .context
                        .find_cash_account_by_name(kas_name)
                        .map(|a| a.id.clone())
                        .ok_or_else(|| {
                            OcrCsvError::new(
                                ErrorCode::NotFound,
                                format!("Akun kas \"{kas_name}\" tidak ditemukan."),
                            )
                        })?,
                };
                if preview.expense_mode == ExpenseImportMode::CurrentTransaction {
                    let balance = self.cash_balance_rp(&account_id).ok_or_else(|| {
                        OcrCsvError::new(ErrorCode::NotFound, "Akun kas tidak ditemukan.")
                    })?;
                    let used = planned_deductions.entry(account_id.clone()).or_insert(0);
                    let next_used = used.checked_add(amount_rp).ok_or_else(|| {
                        OcrCsvError::new(ErrorCode::InvalidInput, "Overflow total pengeluaran.")
                    })?;
                    if balance < next_used {
                        return Err(OcrCsvError::new(
                            ErrorCode::InsufficientBalance,
                            "Saldo kas tidak mencukupi untuk mengimpor pengeluaran ini.",
                        ));
                    }
                    *used = next_used;
                }
                pending_expenses.push((title, date, amount_rp, account_id));
            }
        }

        let mut imported_count = 0usize;
        match preview.dataset {
            CsvDataset::Customer => {
                for row in &valid_rows {
                    let name = row.values.get("Pelanggan").cloned().unwrap_or_default();
                    let phone = row.values.get("Telepon").filter(|p| !p.is_empty()).cloned();
                    let partner = PartnerSnapshot {
                        id: format!("partner_csv_{}", self.imported_customers.len() + 1),
                        role: "customer".to_string(),
                        name: name.clone(),
                        phone,
                    };
                    self.context
                        .existing_customer_names
                        .insert(normalize_key(&name));
                    self.context.partners.push(partner.clone());
                    self.imported_customers.push(partner);
                    imported_count += 1;
                }
            }
            CsvDataset::Material => {
                for row in &valid_rows {
                    let name = row.values.get("Bahan").cloned().unwrap_or_default();
                    let category = row
                        .values
                        .get("Kategori")
                        .filter(|c| !c.is_empty())
                        .cloned()
                        .unwrap_or_else(|| "Bahan".to_string());
                    if !matches!(category.as_str(), "Bahan" | "Kemasan" | "Operasional") {
                        return Err(OcrCsvError::new(
                            ErrorCode::InvalidInput,
                            format!(
                                "Kategori \"{category}\" harus Bahan, Kemasan, atau Operasional."
                            ),
                        ));
                    }
                    let unit =
                        parse_unit(row.values.get("Satuan").map(String::as_str).unwrap_or("g"))?;
                    let stock_raw = row.values.get("Stok").map(String::as_str).unwrap_or("0");
                    let stock_scaled = if stock_raw.is_empty() {
                        0
                    } else {
                        parse_scaled_decimal(stock_raw, QTY_SCALE)?
                            .checked_mul(unit.factor_to_base())
                            .ok_or_else(|| {
                                OcrCsvError::new(
                                    ErrorCode::InvalidInput,
                                    "Stok bahan melebihi batas perhitungan satuan dasar.",
                                )
                            })?
                    };
                    let raw_price = parse_scaled_decimal(
                        row.values
                            .get("Harga dasar")
                            .map(String::as_str)
                            .unwrap_or("0"),
                        PRICE_SCALE,
                    )?;
                    let base_price = divide_scaled_price(raw_price, unit.factor_to_base())?;
                    let id = format!("ing_csv_{}", self.imported_materials.len() + 1);
                    let ing = IngredientSnapshot {
                        id: id.clone(),
                        name: name.clone(),
                        category,
                        base_unit: unit.base_unit(),
                        stock_base_scaled: stock_scaled,
                        base_unit_price_scaled: base_price,
                        latest_purchase_price_scaled: base_price,
                    };
                    self.context
                        .existing_material_names
                        .insert(normalize_key(&name));
                    self.context.ingredients.push(ing.clone());
                    self.imported_materials.push(ing);
                    if stock_scaled > 0 {
                        self.stock_movements.push(StockMovementRecord {
                            id: format!("sm_{}", self.stock_movements.len() + 1),
                            profile_id: preview.profile_id.clone(),
                            ingredient_id: id,
                            source_type: "opening_stock".to_string(),
                            qty_delta_base: stock_scaled,
                            source_id: preview.batch_id.clone(),
                        });
                    }
                    imported_count += 1;
                }
            }
            CsvDataset::Recipe => {
                for row in &valid_rows {
                    let menu_name = row.values.get("Menu").cloned().unwrap_or_default();
                    let portions_scaled = parse_scaled_decimal(
                        row.values.get("Porsi").map(String::as_str).unwrap_or("0"),
                        QTY_SCALE,
                    )?;
                    let selling_raw = row
                        .values
                        .get("Harga jual")
                        .map(String::as_str)
                        .unwrap_or("0");
                    let selling_price_rp = if selling_raw.is_empty() {
                        0
                    } else {
                        parse_rupiah_int(selling_raw)?
                    };
                    let ingredient_name = row.values.get("Bahan").cloned().unwrap_or_default();
                    let qty_scaled = parse_scaled_decimal(
                        row.values.get("Jumlah").map(String::as_str).unwrap_or("0"),
                        QTY_SCALE,
                    )?;
                    let unit = row.values.get("Satuan").cloned().unwrap_or_default();
                    self.context.existing_recipe_keys.insert(format!(
                        "{}::{}",
                        normalize_key(&menu_name),
                        normalize_key(&ingredient_name)
                    ));
                    self.imported_recipes.push(ImportedRecipeRecord {
                        menu_name,
                        portions_scaled,
                        selling_price_rp,
                        ingredient_name,
                        qty_scaled,
                        unit,
                    });
                    imported_count += 1;
                }
            }
            CsvDataset::Invoice => {
                // BR-15: historical invoices (even Lunas) never touch cash balances or revenue.
                for row in &valid_rows {
                    let invoice_number = row.values.get("Nomor").cloned().unwrap_or_default();
                    let customer_name = row.values.get("Pelanggan").cloned().unwrap_or_default();
                    let item_name = row.values.get("Item").cloned().unwrap_or_default();
                    let total_rp = parse_rupiah_int(
                        row.values.get("Total").map(String::as_str).unwrap_or("0"),
                    )?;
                    let status = row.values.get("Status").cloned().unwrap_or_default();
                    self.context.existing_invoice_keys.insert(format!(
                        "{}::{}",
                        normalize_key(&invoice_number),
                        normalize_key(&item_name)
                    ));
                    self.imported_invoices.push(ImportedInvoiceRecord {
                        invoice_number,
                        customer_name,
                        item_name,
                        total_rp,
                        status,
                        is_historical: true,
                    });
                    imported_count += 1;
                }
            }
            CsvDataset::Expense => {
                let is_historical = preview.expense_mode == ExpenseImportMode::Historical;
                for (title, date, amount_rp, account_id) in pending_expenses {
                    let exp_id = format!("exp_csv_{}", self.imported_expenses.len() + 1);
                    if !is_historical {
                        let cash = self
                            .context
                            .cash_accounts
                            .iter_mut()
                            .find(|a| a.id == account_id)
                            .ok_or_else(|| {
                                OcrCsvError::new(ErrorCode::NotFound, "Akun kas tidak ditemukan.")
                            })?;
                        cash.balance_rp =
                            cash.balance_rp.checked_sub(amount_rp).ok_or_else(|| {
                                OcrCsvError::new(ErrorCode::InvalidInput, "Overflow saldo kas.")
                            })?;
                        self.cash_movements.push(CashMovementRecord {
                            id: format!("cm_{}", self.cash_movements.len() + 1),
                            profile_id: preview.profile_id.clone(),
                            cash_account_id: account_id.clone(),
                            direction: "out".to_string(),
                            amount_rp,
                            source_type: "expense".to_string(),
                            source_id: exp_id.clone(),
                        });
                    }
                    self.context.existing_expense_keys.insert(format!(
                        "{}::{}::{}",
                        normalize_key(&title),
                        normalize_key(&date),
                        amount_rp
                    ));
                    self.imported_expenses.push(ImportedExpenseRecord {
                        id: exp_id,
                        title,
                        expense_date: date,
                        amount_rp,
                        cash_account_id: account_id,
                        is_historical,
                    });
                    imported_count += 1;
                }
            }
        }

        self.context
            .existing_batch_fingerprints
            .insert((preview.dataset, preview.content_fingerprint.clone()));
        self.audit_logs.push(AuditLogRecord {
            id: format!("aud_{}", self.audit_logs.len() + 1),
            profile_id: preview.profile_id.clone(),
            source_channel: "csv".to_string(),
            action: format!("confirm_csv_import:{}", preview.dataset.as_str()),
            entity_type: "import_batch".to_string(),
            entity_id: preview.batch_id.clone(),
            plan_version: preview.version,
            outcome: "success".to_string(),
        });

        let result = ConfirmCsvResult {
            replayed: false,
            batch_id: preview.batch_id.clone(),
            status: ImportBatchStatus::Confirmed,
            imported_count,
            duplicate_count: preview.summary.duplicate,
            error_count: preview.summary.error,
        };
        self.idempotent_imports.insert(
            (preview.profile_id.clone(), idempotency_key.to_string()),
            result.clone(),
        );
        Ok(result)
    }
}
