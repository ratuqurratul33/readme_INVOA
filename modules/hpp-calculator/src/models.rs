use crate::units::{BaseUnit, Unit};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IngredientCostInput {
    pub id: String,
    pub name: String,
    pub base_unit: BaseUnit,
    /// Approved active base price per base unit (e.g. Rp15/g).
    pub base_unit_price_rp: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_price_effective_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latest_purchase_price_rp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeLineInput {
    pub ingredient_id: String,
    pub qty: f64,
    pub unit: Unit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecipeComponentInput {
    pub id: String,
    pub name: String,
    pub batch_portions: f64,
    pub portions_per_menu: f64,
    pub lines: Vec<RecipeLineInput>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulatedIngredientPrice {
    pub ingredient_id: String,
    pub unit_price_rp: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SimulationOptions {
    #[serde(default)]
    pub ingredient_price_overrides: Vec<SimulatedIngredientPrice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selling_price_rp: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_food_cost_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_margin_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MenuHppRequest {
    pub menu_id: String,
    pub menu_name: String,
    pub selling_price_rp: i64,
    #[serde(default)]
    pub packaging_cost_rp: i64,
    #[serde(default)]
    pub direct_other_cost_rp: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign_discount_rp: Option<i64>,
    pub ingredients: Vec<IngredientCostInput>,
    pub components: Vec<RecipeComponentInput>,
    #[serde(default)]
    pub simulation: SimulationOptions,
}

/// Compatible with PR #17 `contracts/tools.json` (`simulate_hpp_food_cost`)
/// plus optional `target_margin_pct` from FRS F-07.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SimulateHppToolInput {
    pub menu_id: String,
    #[serde(default)]
    pub simulated_ingredient_prices: Vec<SimulatedIngredientPrice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub simulated_selling_price_rp: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_food_cost_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_margin_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IngredientCostDetail {
    pub component_id: String,
    pub ingredient_id: String,
    pub ingredient_name: String,
    pub qty_base: f64,
    pub base_unit: BaseUnit,
    pub active_unit_price_rp: f64,
    pub used_unit_price_rp: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_purchase_price_rp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_price_effective_at: Option<String>,
    pub batch_cost_rp: i64,
    pub cost_per_portion_rp: i64,
    pub is_overridden: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchBreakdown {
    pub component_id: String,
    pub component_name: String,
    pub batch_portions: f64,
    pub portions_per_menu: f64,
    pub batch_cost_rp: i64,
    pub cost_per_component_portion_rp: i64,
    pub cost_per_menu_portion_rp: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HppSnapshot {
    pub batch_breakdown: Vec<BatchBreakdown>,
    pub ingredient_breakdown: Vec<IngredientCostDetail>,
    pub component_cost_per_portion_rp: i64,
    pub packaging_cost_rp: i64,
    pub direct_other_cost_rp: i64,
    pub hpp_per_portion_rp: i64,
    pub selling_price_rp: i64,
    pub food_cost_pct: f64,
    pub gross_margin_pct: f64,
    pub is_loss: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiscountedPriceView {
    pub normal_selling_price_rp: i64,
    pub discount_rp: i64,
    pub discounted_selling_price_rp: i64,
    pub food_cost_pct: f64,
    pub gross_margin_pct: f64,
    pub is_loss: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceRecommendation {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_food_cost_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theoretical_price_for_food_cost_rp: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rounded_price_500_for_food_cost_rp: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub achieved_food_cost_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_margin_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theoretical_price_for_margin_rp: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rounded_price_500_for_margin_rp: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub achieved_margin_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundingPolicy {
    pub qty_scale: i64,
    pub price_scale: i64,
    pub rupiah_rounding: String,
    pub percentage_decimals: u8,
    pub commercial_price_step_rp: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MenuHppReport {
    pub menu_id: String,
    pub menu_name: String,
    pub active: HppSnapshot,
    pub simulated: HppSnapshot,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub discounted_active: Option<DiscountedPriceView>,
    pub has_price_impact: bool,
    pub requires_separate_hpp_approval: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price_recommendations: Option<PriceRecommendation>,
    pub rounding_policy: RoundingPolicy,
}
