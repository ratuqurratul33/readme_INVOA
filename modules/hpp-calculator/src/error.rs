use serde::Serialize;
use std::error::Error;
use std::fmt;

/// Stable error codes matching FRS F-03/F-07 and SRS v1.3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    UnitMismatch,
    RecipeRequired,
    IngredientNotFound,
    CostDataIncomplete,
    InvalidMargin,
    InvalidInput,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CalculationError {
    pub code: ErrorCode,
    pub message: String,
}

impl CalculationError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for CalculationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl Error for CalculationError {}
