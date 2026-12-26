pub mod error;
pub mod hpp;
pub mod models;
pub mod units;

pub use error::{CalculationError, ErrorCode};
pub use hpp::{apply_tool_input, calculate_menu_hpp};
pub use models::{
    BatchBreakdown, DiscountedPriceView, HppSnapshot, IngredientCostDetail, IngredientCostInput,
    MenuHppReport, MenuHppRequest, PriceRecommendation, RecipeComponentInput, RecipeLineInput,
    RoundingPolicy, SimulateHppToolInput, SimulatedIngredientPrice, SimulationOptions,
};
pub use units::{
    BaseUnit, PRICE_SCALE, QTY_SCALE, Unit, convert_to_base_scaled, unit_price_per_base_scaled,
};
