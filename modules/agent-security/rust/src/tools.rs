use crate::error::{ApiError, ErrorCode};
use serde_json::{Map, Value};
use std::collections::HashMap;

const RAW_TOOLS_JSON: &str = include_str!("../../contracts/tools.json");

/// Parsed, immutable registry of allowed AI tool definitions.
/// Compile-time embedded from `contracts/tools.json` so Rust & TS never drift.
#[derive(Clone)]
pub struct ToolRegistry {
    schemas: HashMap<String, Value>,
    raw_list: Value,
}

impl ToolRegistry {
    pub fn load() -> Result<Self, ApiError> {
        let raw_list: Value = serde_json::from_str(RAW_TOOLS_JSON)
            .map_err(|_| ApiError::new(ErrorCode::InternalError, "Skema tool tidak valid."))?;
        let arr = raw_list
            .as_array()
            .ok_or_else(|| ApiError::new(ErrorCode::InternalError, "Skema tool harus array."))?;

        let mut schemas = HashMap::with_capacity(arr.len());
        for entry in arr {
            let name = entry["function"]["name"]
                .as_str()
                .ok_or_else(|| ApiError::new(ErrorCode::InternalError, "Nama tool hilang."))?;
            let params = entry["function"]["parameters"].clone();
            schemas.insert(name.to_string(), params);
        }
        Ok(Self { schemas, raw_list })
    }

    pub fn raw_definitions(&self) -> &Value {
        &self.raw_list
    }

    pub fn contains(&self, name: &str) -> bool {
        self.schemas.contains_key(name)
    }

    /// Validates a single LLM tool call strictly against its JSON Schema subset
    /// (required keys, additionalProperties: false, types, enums, min/max bounds).
    pub fn validate_call(&self, name: &str, args: &Value) -> Result<(), ApiError> {
        let Some(schema) = self.schemas.get(name) else {
            return Err(ApiError::new(
                ErrorCode::InvalidInput,
                "Tool tidak diizinkan.",
            ));
        };
        let obj = args.as_object().ok_or_else(|| {
            ApiError::new(ErrorCode::InvalidInput, "Argumen tool harus berupa objek.")
        })?;
        validate_object(obj, schema)
    }
}

fn validate_object(obj: &Map<String, Value>, schema: &Value) -> Result<(), ApiError> {
    if let Some(required) = schema.get("required").and_then(Value::as_array) {
        for req in required {
            let Some(key) = req.as_str() else { continue };
            if !obj.contains_key(key) {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("Field wajib '{key}' tidak ditemukan pada argumen tool."),
                ));
            }
        }
    }
    let props = schema.get("properties").and_then(Value::as_object);
    let deny_extra = schema
        .get("additionalProperties")
        .and_then(Value::as_bool)
        == Some(false);
    for (k, v) in obj {
        let Some(prop_schema) = props.and_then(|p| p.get(k)) else {
            if deny_extra {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("Field tidak dikenal '{k}' ditolak."),
                ));
            }
            continue;
        };
        validate_value(k, v, prop_schema)?;
    }
    Ok(())
}

fn validate_value(key: &str, value: &Value, schema: &Value) -> Result<(), ApiError> {
    if let Some(allowed) = schema.get("enum").and_then(Value::as_array)
        && !allowed.iter().any(|x| x == value)
    {
        return Err(ApiError::new(
            ErrorCode::InvalidInput,
            format!("Nilai '{key}' tidak termasuk pilihan yang diizinkan."),
        ));
    }
    match schema.get("type").and_then(Value::as_str) {
        Some("string") => {
            let s = value.as_str().ok_or_else(|| {
                ApiError::new(ErrorCode::InvalidInput, format!("'{key}' harus teks."))
            })?;
            let len = s.chars().count() as u64;
            if let Some(min) = schema.get("minLength").and_then(Value::as_u64)
                && len < min
            {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' terlalu pendek."),
                ));
            }
            if let Some(max) = schema.get("maxLength").and_then(Value::as_u64)
                && len > max
            {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' melebihi batas panjang."),
                ));
            }
        }
        Some("boolean") => {
            if !value.is_boolean() {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' harus boolean."),
                ));
            }
        }
        Some("integer") => {
            let n = value.as_i64().ok_or_else(|| {
                ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' harus bilangan bulat."),
                )
            })?;
            if let Some(min) = schema.get("minimum").and_then(Value::as_i64)
                && n < min
            {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' di bawah batas minimum."),
                ));
            }
            if let Some(max) = schema.get("maximum").and_then(Value::as_i64)
                && n > max
            {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' melebihi batas maksimum."),
                ));
            }
        }
        Some("number") => {
            let n = value.as_f64().filter(|x| x.is_finite()).ok_or_else(|| {
                ApiError::new(ErrorCode::InvalidInput, format!("'{key}' harus angka."))
            })?;
            if let Some(ex_min) = schema.get("exclusiveMinimum").and_then(Value::as_f64)
                && n <= ex_min
            {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' harus lebih besar dari {ex_min}."),
                ));
            }
            if let Some(min) = schema.get("minimum").and_then(Value::as_f64)
                && n < min
            {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' di bawah batas minimum."),
                ));
            }
            if let Some(max) = schema.get("maximum").and_then(Value::as_f64)
                && n > max
            {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' melebihi batas maksimum."),
                ));
            }
        }
        Some("array") => {
            let arr = value.as_array().ok_or_else(|| {
                ApiError::new(ErrorCode::InvalidInput, format!("'{key}' harus array."))
            })?;
            let len = arr.len() as u64;
            if let Some(min) = schema.get("minItems").and_then(Value::as_u64)
                && len < min
            {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' tidak boleh kosong."),
                ));
            }
            if let Some(max) = schema.get("maxItems").and_then(Value::as_u64)
                && len > max
            {
                return Err(ApiError::new(
                    ErrorCode::InvalidInput,
                    format!("'{key}' melebihi jumlah maksimum."),
                ));
            }
            if let Some(item_schema) = schema.get("items") {
                for item in arr {
                    validate_value(key, item, item_schema)?;
                }
            }
        }
        Some("object") => {
            let sub = value.as_object().ok_or_else(|| {
                ApiError::new(ErrorCode::InvalidInput, format!("'{key}' harus objek."))
            })?;
            validate_object(sub, schema)?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn registry_contains_all_ten_kanban_tools() {
        let reg = ToolRegistry::load().unwrap();
        for name in [
            "read_partners",
            "read_ingredients_stock",
            "read_recipes_menus",
            "simulate_hpp_food_cost",
            "prepare_purchase_draft",
            "prepare_expense_draft",
            "prepare_invoice_draft",
            "prepare_cash_sale_draft",
            "suggest_csv_mapping",
            "clarify",
        ] {
            assert!(reg.contains(name), "missing tool {name}");
        }
    }

    #[test]
    fn validates_purchase_and_rejects_extra_or_negative_fields() {
        let reg = ToolRegistry::load().unwrap();
        assert!(reg
            .validate_call(
                "prepare_purchase_draft",
                &json!({
                    "ingredient_id": "ing_gula",
                    "quantity": 10,
                    "unit": "kg",
                    "total_price_rp": 175000
                })
            )
            .is_ok());

        // Reject injected owner/profile_id (tenant spoofing)
        assert!(reg
            .validate_call(
                "prepare_purchase_draft",
                &json!({
                    "ingredient_id": "ing_gula",
                    "quantity": 10,
                    "unit": "kg",
                    "total_price_rp": 175000,
                    "profile_id": "other_shop"
                })
            )
            .is_err());

        // Reject non-positive amount
        assert!(reg
            .validate_call(
                "prepare_purchase_draft",
                &json!({
                    "ingredient_id": "ing_gula",
                    "quantity": 10,
                    "unit": "kg",
                    "total_price_rp": 0
                })
            )
            .is_err());
    }
}
