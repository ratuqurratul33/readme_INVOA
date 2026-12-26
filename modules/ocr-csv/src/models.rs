use crate::units::BaseUnit;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImportBatchStatus {
    Preview,
    Confirmed,
    Cancelled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MappingSource {
    Ai,
    LocalFallback,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CsvDataset {
    Customer,
    Material,
    Recipe,
    Invoice,
    Expense,
}

impl CsvDataset {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Customer => "customer",
            Self::Material => "material",
            Self::Recipe => "recipe",
            Self::Invoice => "invoice",
            Self::Expense => "expense",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpenseImportMode {
    #[default]
    CurrentTransaction,
    Historical,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartnerSnapshot {
    pub id: String,
    pub role: String,
    pub name: String,
    pub phone: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CashAccountSnapshot {
    pub id: String,
    pub name: String,
    pub balance_rp: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngredientSnapshot {
    pub id: String,
    pub name: String,
    pub category: String,
    pub base_unit: BaseUnit,
    pub stock_base_scaled: i64,
    pub base_unit_price_scaled: i64,
    pub latest_purchase_price_scaled: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuSnapshot {
    pub id: String,
    pub name: String,
}

/// Read-only snapshot of an isolated business profile used during OCR/CSV preview and validation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProfileContext {
    pub profile_id: String,
    pub partners: Vec<PartnerSnapshot>,
    pub cash_accounts: Vec<CashAccountSnapshot>,
    pub default_cash_account_id: String,
    pub ingredients: Vec<IngredientSnapshot>,
    pub menus: Vec<MenuSnapshot>,
    pub existing_customer_names: HashSet<String>,
    pub existing_material_names: HashSet<String>,
    pub existing_recipe_keys: HashSet<String>,
    pub existing_invoice_keys: HashSet<String>,
    pub existing_expense_keys: HashSet<String>,
    pub existing_batch_fingerprints: HashSet<(CsvDataset, String)>,
}

impl ProfileContext {
    pub fn find_cash_account(&self, id: &str) -> Option<&CashAccountSnapshot> {
        self.cash_accounts.iter().find(|a| a.id == id)
    }

    pub fn find_cash_account_by_name(&self, name: &str) -> Option<&CashAccountSnapshot> {
        let needle = normalize_key(name);
        self.cash_accounts
            .iter()
            .find(|a| normalize_key(&a.name) == needle || a.id == name.trim())
    }

    pub fn find_ingredient(&self, id: &str) -> Option<&IngredientSnapshot> {
        self.ingredients.iter().find(|i| i.id == id)
    }

    pub fn find_ingredient_by_name(&self, name: &str) -> Option<&IngredientSnapshot> {
        let needle = normalize_key(name);
        self.ingredients
            .iter()
            .find(|i| normalize_key(&i.name) == needle || i.id == name.trim())
    }

    pub fn find_supplier(&self, id: &str) -> Option<&PartnerSnapshot> {
        self.partners
            .iter()
            .find(|p| p.id == id && matches!(p.role.as_str(), "supplier" | "both"))
    }
}

pub fn normalize_key(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateMatch {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<String>,
}
