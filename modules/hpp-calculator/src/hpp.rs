use crate::error::{CalculationError, ErrorCode};
use crate::models::{
    BatchBreakdown, DiscountedPriceView, HppSnapshot, IngredientCostDetail, IngredientCostInput,
    MenuHppReport, MenuHppRequest, PriceRecommendation, RoundingPolicy, SimulateHppToolInput,
};
use crate::units::{
    PRICE_SCALE, QTY_SCALE, convert_to_base_scaled, div_ceil_positive,
    div_round_half_away_from_zero, scale_f64,
};
use std::collections::{HashMap, HashSet};

const PCT_BPS_SCALE: i128 = 10_000;
// Product scale of qty_base_scaled (QTY_SCALE) * price_scaled (PRICE_SCALE).
const COST_NUM_SCALE: i128 = QTY_SCALE * PRICE_SCALE;
const COMMERCIAL_STEP_RP: i64 = 500;
const MAX_TOOL_ID_LEN: usize = 64;
const MAX_TOOL_OVERRIDES: usize = 32;

struct NormalizedLine<'a> {
    ingredient: &'a IngredientCostInput,
    active_price_scaled: i128,
    qty_base_scaled: i128,
}

struct NormalizedComponent<'a> {
    id: &'a str,
    name: &'a str,
    batch_portions_scaled: i128,
    portions_per_menu_scaled: i128,
    lines: Vec<NormalizedLine<'a>>,
}

struct PriceMetrics {
    food_cost_pct: f64,
    gross_margin_pct: f64,
    is_loss: bool,
}

fn validate_tool_id(id: &str, label: &str) -> Result<(), CalculationError> {
    if id.is_empty() || id.len() > MAX_TOOL_ID_LEN {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            format!("{label} harus memiliki panjang 1 sampai {MAX_TOOL_ID_LEN} karakter."),
        ));
    }
    Ok(())
}

/// Validates and merges a `simulate_hpp_food_cost` payload from
/// `modules/agent-security/contracts/tools.json` without mutating active base prices.
pub fn apply_tool_input(
    mut request: MenuHppRequest,
    tool: &SimulateHppToolInput,
) -> Result<MenuHppRequest, CalculationError> {
    validate_tool_id(&tool.menu_id, "menu_id")?;
    if tool.menu_id != request.menu_id {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            format!(
                "menu_id tool '{}' tidak cocok dengan menu '{}'.",
                tool.menu_id, request.menu_id
            ),
        ));
    }
    if tool.simulated_ingredient_prices.len() > MAX_TOOL_OVERRIDES {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            format!("Jumlah override bahan simulasi maksimal {MAX_TOOL_OVERRIDES}."),
        ));
    }
    for ov in &tool.simulated_ingredient_prices {
        validate_tool_id(&ov.ingredient_id, "ingredient_id")?;
        if !ov.unit_price_rp.is_finite() || ov.unit_price_rp <= 0.0 {
            return Err(CalculationError::new(
                ErrorCode::InvalidInput,
                format!(
                    "Harga simulasi bahan '{}' harus lebih besar dari nol.",
                    ov.ingredient_id
                ),
            ));
        }
    }
    if let Some(selling_price) = tool.simulated_selling_price_rp
        && selling_price < 1
    {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            "Harga jual simulasi harus minimal Rp1.",
        ));
    }
    if let Some(target_fc) = tool.target_food_cost_pct
        && (!target_fc.is_finite() || !(1.0..=99.0).contains(&target_fc))
    {
        return Err(CalculationError::new(
            ErrorCode::InvalidMargin,
            "Target food cost tool harus di antara 1% sampai 99%.",
        ));
    }

    request.simulation.ingredient_price_overrides = tool.simulated_ingredient_prices.clone();
    request.simulation.selling_price_rp = tool.simulated_selling_price_rp;
    request.simulation.target_food_cost_pct = tool.target_food_cost_pct;
    Ok(request)
}

fn validate_positive_price_scaled(value: f64, label: &str) -> Result<i128, CalculationError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(CalculationError::new(
            ErrorCode::CostDataIncomplete,
            format!("{label} harus lebih besar dari nol."),
        ));
    }
    let scaled = scale_f64(value, PRICE_SCALE, label)?;
    if scaled <= 0 {
        return Err(CalculationError::new(
            ErrorCode::CostDataIncomplete,
            format!("{label} terlalu kecil setelah pembulatan presisi 0,0001."),
        ));
    }
    Ok(scaled)
}

fn checked_i64(value: i128, label: &str) -> Result<i64, CalculationError> {
    i64::try_from(value).map_err(|_| {
        CalculationError::new(
            ErrorCode::InvalidInput,
            format!("{label} melebihi batas i64."),
        )
    })
}

// Supports negative numerators so loss margins (e.g. -26.0%) report cleanly.
fn pct_bps(numerator: i64, denominator: i64) -> Result<f64, CalculationError> {
    let scaled = (numerator as i128)
        .checked_mul(PCT_BPS_SCALE)
        .ok_or_else(|| {
            CalculationError::new(ErrorCode::InvalidInput, "Nilai persentase melebihi batas.")
        })?;
    let bps = div_round_half_away_from_zero(scaled, denominator as i128)?;
    Ok((bps as f64) / 100.0)
}

fn price_metrics(hpp_rp: i64, selling_price_rp: i64) -> Result<PriceMetrics, CalculationError> {
    let gross_profit_rp = selling_price_rp.checked_sub(hpp_rp).ok_or_else(|| {
        CalculationError::new(ErrorCode::InvalidInput, "Selisih margin melebihi batas.")
    })?;
    Ok(PriceMetrics {
        food_cost_pct: pct_bps(hpp_rp, selling_price_rp)?,
        gross_margin_pct: pct_bps(gross_profit_rp, selling_price_rp)?,
        is_loss: hpp_rp > selling_price_rp,
    })
}

// Allocates a COST_NUM_SCALE batch cost directly to menu portions without double rounding QTY_SCALE.
fn allocate_cost_num(
    batch_num: i128,
    batch_portions_scaled: i128,
    portions_per_menu_scaled: i128,
    label: &str,
) -> Result<(i128, i128), CalculationError> {
    let per_comp_num = div_round_half_away_from_zero(
        batch_num
            .checked_mul(QTY_SCALE)
            .ok_or_else(|| CalculationError::new(ErrorCode::InvalidInput, label))?,
        batch_portions_scaled,
    )?;
    let per_menu_num = div_round_half_away_from_zero(
        batch_num
            .checked_mul(portions_per_menu_scaled)
            .ok_or_else(|| CalculationError::new(ErrorCode::InvalidInput, label))?,
        batch_portions_scaled,
    )?;
    Ok((per_comp_num, per_menu_num))
}

fn normalize_components<'a>(
    request: &'a MenuHppRequest,
    ingredient_map: &HashMap<&'a str, (&'a IngredientCostInput, i128)>,
) -> Result<Vec<NormalizedComponent<'a>>, CalculationError> {
    let mut seen_components = HashSet::with_capacity(request.components.len());
    let mut normalized = Vec::with_capacity(request.components.len());

    for comp in &request.components {
        if !seen_components.insert(comp.id.as_str()) {
            return Err(CalculationError::new(
                ErrorCode::InvalidInput,
                format!("ID komponen '{}' duplikat.", comp.id),
            ));
        }
        if comp.lines.is_empty() {
            return Err(CalculationError::new(
                ErrorCode::RecipeRequired,
                format!("Komponen resep '{}' belum memiliki bahan.", comp.name),
            ));
        }
        if !comp.batch_portions.is_finite() || comp.batch_portions <= 0.0 {
            return Err(CalculationError::new(
                ErrorCode::CostDataIncomplete,
                format!(
                    "Hasil batch komponen '{}' harus lebih besar dari nol.",
                    comp.name
                ),
            ));
        }
        if !comp.portions_per_menu.is_finite() || comp.portions_per_menu <= 0.0 {
            return Err(CalculationError::new(
                ErrorCode::CostDataIncomplete,
                format!(
                    "Porsi per menu komponen '{}' harus lebih besar dari nol.",
                    comp.name
                ),
            ));
        }
        let batch_portions_scaled = scale_f64(comp.batch_portions, QTY_SCALE, "Hasil batch")?;
        let portions_per_menu_scaled =
            scale_f64(comp.portions_per_menu, QTY_SCALE, "Porsi per menu")?;
        if batch_portions_scaled <= 0 || portions_per_menu_scaled <= 0 {
            return Err(CalculationError::new(
                ErrorCode::CostDataIncomplete,
                format!(
                    "Nilai batch atau porsi komponen '{}' terlalu kecil.",
                    comp.name
                ),
            ));
        }

        let mut seen_ingredients = HashSet::with_capacity(comp.lines.len());
        let mut lines = Vec::with_capacity(comp.lines.len());
        for line in &comp.lines {
            if !seen_ingredients.insert(line.ingredient_id.as_str()) {
                return Err(CalculationError::new(
                    ErrorCode::InvalidInput,
                    format!(
                        "Bahan '{}' muncul lebih dari sekali pada komponen '{}'.",
                        line.ingredient_id, comp.name
                    ),
                ));
            }
            let &(ingredient, active_price_scaled) = ingredient_map
                .get(line.ingredient_id.as_str())
                .ok_or_else(|| {
                    CalculationError::new(
                        ErrorCode::IngredientNotFound,
                        format!("Bahan '{}' tidak ditemukan.", line.ingredient_id),
                    )
                })?;
            let qty_base_scaled =
                convert_to_base_scaled(line.qty, line.unit, ingredient.base_unit)?;
            lines.push(NormalizedLine {
                ingredient,
                active_price_scaled,
                qty_base_scaled,
            });
        }

        normalized.push(NormalizedComponent {
            id: &comp.id,
            name: &comp.name,
            batch_portions_scaled,
            portions_per_menu_scaled,
            lines,
        });
    }

    Ok(normalized)
}

fn build_snapshot(
    components: &[NormalizedComponent<'_>],
    packaging_cost_rp: i64,
    direct_other_cost_rp: i64,
    overrides_scaled: Option<&HashMap<&str, i128>>,
    selling_price_rp: i64,
) -> Result<HppSnapshot, CalculationError> {
    let mut batch_breakdown = Vec::with_capacity(components.len());
    let mut ingredient_breakdown = Vec::new();
    let mut total_menu_comp_num: i128 = 0;

    for comp in components {
        let mut comp_batch_num: i128 = 0;

        for line in &comp.lines {
            let override_price =
                overrides_scaled.and_then(|m| m.get(line.ingredient.id.as_str()).copied());
            let used_price_scaled = override_price.unwrap_or(line.active_price_scaled);

            let line_batch_num = line
                .qty_base_scaled
                .checked_mul(used_price_scaled)
                .ok_or_else(|| {
                    CalculationError::new(
                        ErrorCode::InvalidInput,
                        "Biaya baris resep melebihi batas.",
                    )
                })?;
            comp_batch_num = comp_batch_num.checked_add(line_batch_num).ok_or_else(|| {
                CalculationError::new(ErrorCode::InvalidInput, "Biaya batch melebihi batas.")
            })?;

            let (_, line_per_menu_num) = allocate_cost_num(
                line_batch_num,
                comp.batch_portions_scaled,
                comp.portions_per_menu_scaled,
                "Biaya bahan per porsi melebihi batas.",
            )?;
            let batch_cost_rp = checked_i64(
                div_round_half_away_from_zero(line_batch_num, COST_NUM_SCALE)?,
                "Biaya bahan per batch",
            )?;
            let cost_per_portion_rp = checked_i64(
                div_round_half_away_from_zero(line_per_menu_num, COST_NUM_SCALE)?,
                "Biaya bahan per porsi",
            )?;

            ingredient_breakdown.push(IngredientCostDetail {
                component_id: comp.id.to_string(),
                ingredient_id: line.ingredient.id.clone(),
                ingredient_name: line.ingredient.name.clone(),
                qty_base: (line.qty_base_scaled as f64) / (QTY_SCALE as f64),
                base_unit: line.ingredient.base_unit,
                active_unit_price_rp: (line.active_price_scaled as f64) / (PRICE_SCALE as f64),
                used_unit_price_rp: (used_price_scaled as f64) / (PRICE_SCALE as f64),
                latest_purchase_price_rp: line.ingredient.latest_purchase_price_rp,
                base_price_effective_at: line.ingredient.base_price_effective_at.clone(),
                batch_cost_rp,
                cost_per_portion_rp,
                is_overridden: override_price.is_some()
                    && used_price_scaled != line.active_price_scaled,
            });
        }

        let (per_comp_num, per_menu_num) = allocate_cost_num(
            comp_batch_num,
            comp.batch_portions_scaled,
            comp.portions_per_menu_scaled,
            "Biaya komponen melebihi batas.",
        )?;
        total_menu_comp_num = total_menu_comp_num
            .checked_add(per_menu_num)
            .ok_or_else(|| {
                CalculationError::new(
                    ErrorCode::InvalidInput,
                    "Total biaya komponen melebihi batas.",
                )
            })?;

        batch_breakdown.push(BatchBreakdown {
            component_id: comp.id.to_string(),
            component_name: comp.name.to_string(),
            batch_portions: (comp.batch_portions_scaled as f64) / (QTY_SCALE as f64),
            portions_per_menu: (comp.portions_per_menu_scaled as f64) / (QTY_SCALE as f64),
            batch_cost_rp: checked_i64(
                div_round_half_away_from_zero(comp_batch_num, COST_NUM_SCALE)?,
                "Biaya batch komponen",
            )?,
            cost_per_component_portion_rp: checked_i64(
                div_round_half_away_from_zero(per_comp_num, COST_NUM_SCALE)?,
                "Biaya komponen per porsi",
            )?,
            cost_per_menu_portion_rp: checked_i64(
                div_round_half_away_from_zero(per_menu_num, COST_NUM_SCALE)?,
                "Biaya komponen per porsi menu",
            )?,
        });
    }

    let component_cost_per_portion_rp = checked_i64(
        div_round_half_away_from_zero(total_menu_comp_num, COST_NUM_SCALE)?,
        "Total biaya komponen per porsi",
    )?;
    let hpp_per_portion_rp = component_cost_per_portion_rp
        .checked_add(packaging_cost_rp)
        .and_then(|v| v.checked_add(direct_other_cost_rp))
        .ok_or_else(|| {
            CalculationError::new(
                ErrorCode::InvalidInput,
                "Total HPP per porsi melebihi batas.",
            )
        })?;
    let metrics = price_metrics(hpp_per_portion_rp, selling_price_rp)?;

    Ok(HppSnapshot {
        batch_breakdown,
        ingredient_breakdown,
        component_cost_per_portion_rp,
        packaging_cost_rp,
        direct_other_cost_rp,
        hpp_per_portion_rp,
        selling_price_rp,
        food_cost_pct: metrics.food_cost_pct,
        gross_margin_pct: metrics.gross_margin_pct,
        is_loss: metrics.is_loss,
    })
}

fn solve_target_price(
    hpp_per_portion_rp: i64,
    divisor_bps: i128,
    label: &str,
) -> Result<(i64, i64), CalculationError> {
    let numerator = (hpp_per_portion_rp as i128)
        .checked_mul(PCT_BPS_SCALE)
        .ok_or_else(|| {
            CalculationError::new(ErrorCode::InvalidInput, format!("{label} melebihi batas."))
        })?;
    let theoretical = checked_i64(div_ceil_positive(numerator, divisor_bps)?, label)?;
    let rounded_steps = div_ceil_positive(theoretical as i128, COMMERCIAL_STEP_RP as i128)?;
    let rounded = checked_i64(
        rounded_steps
            .checked_mul(COMMERCIAL_STEP_RP as i128)
            .ok_or_else(|| {
                CalculationError::new(
                    ErrorCode::InvalidInput,
                    "Harga jual pembulatan melebihi batas.",
                )
            })?,
        "Harga jual pembulatan",
    )?;
    Ok((theoretical, rounded))
}

fn compute_recommendations(
    hpp_per_portion_rp: i64,
    target_food_cost_pct: Option<f64>,
    target_margin_pct: Option<f64>,
) -> Result<Option<PriceRecommendation>, CalculationError> {
    if target_food_cost_pct.is_none() && target_margin_pct.is_none() {
        return Ok(None);
    }
    if hpp_per_portion_rp <= 0 {
        return Err(CalculationError::new(
            ErrorCode::CostDataIncomplete,
            "HPP per porsi harus lebih besar dari nol untuk menghitung rekomendasi harga.",
        ));
    }

    let mut rec = PriceRecommendation {
        target_food_cost_pct: None,
        theoretical_price_for_food_cost_rp: None,
        rounded_price_500_for_food_cost_rp: None,
        achieved_food_cost_pct: None,
        target_margin_pct: None,
        theoretical_price_for_margin_rp: None,
        rounded_price_500_for_margin_rp: None,
        achieved_margin_pct: None,
    };

    if let Some(target_fc) = target_food_cost_pct {
        if !target_fc.is_finite() || target_fc <= 0.0 || target_fc >= 100.0 {
            return Err(CalculationError::new(
                ErrorCode::InvalidMargin,
                "Target food cost harus di antara lebih dari 0% dan kurang dari 100%.",
            ));
        }
        let fc_bps = scale_f64(target_fc, 100, "Target food cost")?;
        if fc_bps <= 0 || fc_bps >= PCT_BPS_SCALE {
            return Err(CalculationError::new(
                ErrorCode::InvalidMargin,
                "Target food cost tidak valid.",
            ));
        }
        let (theoretical, rounded) = solve_target_price(
            hpp_per_portion_rp,
            fc_bps,
            "Harga teoritis target food cost",
        )?;
        rec.target_food_cost_pct = Some(target_fc);
        rec.theoretical_price_for_food_cost_rp = Some(theoretical);
        rec.rounded_price_500_for_food_cost_rp = Some(rounded);
        rec.achieved_food_cost_pct = Some(pct_bps(hpp_per_portion_rp, rounded)?);
    }

    if let Some(target_margin) = target_margin_pct {
        if !target_margin.is_finite() || target_margin < 0.0 || target_margin >= 100.0 {
            return Err(CalculationError::new(
                ErrorCode::InvalidMargin,
                "Target margin harus 0% sampai kurang dari 100%.",
            ));
        }
        let margin_bps = scale_f64(target_margin, 100, "Target margin")?;
        if !(0..PCT_BPS_SCALE).contains(&margin_bps) {
            return Err(CalculationError::new(
                ErrorCode::InvalidMargin,
                "Target margin tidak valid.",
            ));
        }
        let divisor_bps = PCT_BPS_SCALE.checked_sub(margin_bps).ok_or_else(|| {
            CalculationError::new(ErrorCode::InvalidMargin, "Target margin tidak valid.")
        })?;
        let (theoretical, rounded) = solve_target_price(
            hpp_per_portion_rp,
            divisor_bps,
            "Harga teoritis target margin",
        )?;
        let metrics = price_metrics(hpp_per_portion_rp, rounded)?;
        rec.target_margin_pct = Some(target_margin);
        rec.theoretical_price_for_margin_rp = Some(theoretical);
        rec.rounded_price_500_for_margin_rp = Some(rounded);
        rec.achieved_margin_pct = Some(metrics.gross_margin_pct);
    }

    Ok(Some(rec))
}

pub fn calculate_menu_hpp(request: &MenuHppRequest) -> Result<MenuHppReport, CalculationError> {
    if request.components.is_empty() {
        return Err(CalculationError::new(
            ErrorCode::RecipeRequired,
            "Menu belum memiliki resep komponen.",
        ));
    }
    if request.selling_price_rp <= 0 {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            "Harga jual menu harus lebih besar dari nol.",
        ));
    }
    if request.packaging_cost_rp < 0 || request.direct_other_cost_rp < 0 {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            "Biaya kemasan dan biaya langsung tidak boleh negatif.",
        ));
    }
    let simulated_selling_price = request
        .simulation
        .selling_price_rp
        .unwrap_or(request.selling_price_rp);
    if simulated_selling_price <= 0 {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            "Harga jual simulasi harus lebih besar dari nol.",
        ));
    }

    let mut ingredient_map: HashMap<&str, (&IngredientCostInput, i128)> =
        HashMap::with_capacity(request.ingredients.len());
    for ing in &request.ingredients {
        let base_scaled = validate_positive_price_scaled(
            ing.base_unit_price_rp,
            &format!("Harga dasar bahan '{}'", ing.name),
        )?;
        if ingredient_map
            .insert(ing.id.as_str(), (ing, base_scaled))
            .is_some()
        {
            return Err(CalculationError::new(
                ErrorCode::InvalidInput,
                format!("ID bahan '{}' duplikat.", ing.id),
            ));
        }
    }

    let mut overrides_scaled: HashMap<&str, i128> =
        HashMap::with_capacity(request.simulation.ingredient_price_overrides.len());
    for ov in &request.simulation.ingredient_price_overrides {
        if !ingredient_map.contains_key(ov.ingredient_id.as_str()) {
            return Err(CalculationError::new(
                ErrorCode::IngredientNotFound,
                format!("Bahan simulasi '{}' tidak ditemukan.", ov.ingredient_id),
            ));
        }
        let sim_scaled = validate_positive_price_scaled(
            ov.unit_price_rp,
            &format!("Harga simulasi bahan '{}'", ov.ingredient_id),
        )?;
        if overrides_scaled
            .insert(ov.ingredient_id.as_str(), sim_scaled)
            .is_some()
        {
            return Err(CalculationError::new(
                ErrorCode::InvalidInput,
                format!("Override simulasi bahan '{}' duplikat.", ov.ingredient_id),
            ));
        }
    }

    let normalized_components = normalize_components(request, &ingredient_map)?;
    let active = build_snapshot(
        &normalized_components,
        request.packaging_cost_rp,
        request.direct_other_cost_rp,
        None,
        request.selling_price_rp,
    )?;
    let simulated = build_snapshot(
        &normalized_components,
        request.packaging_cost_rp,
        request.direct_other_cost_rp,
        Some(&overrides_scaled),
        simulated_selling_price,
    )?;

    let requires_separate_hpp_approval = simulated
        .ingredient_breakdown
        .iter()
        .any(|row| row.is_overridden);

    let discounted_active = if let Some(discount_rp) = request.campaign_discount_rp {
        if discount_rp < 0 || discount_rp >= request.selling_price_rp {
            return Err(CalculationError::new(
                ErrorCode::InvalidInput,
                "Diskon campaign harus >= 0 dan lebih kecil dari harga jual.",
            ));
        }
        let net_price = request
            .selling_price_rp
            .checked_sub(discount_rp)
            .ok_or_else(|| {
                CalculationError::new(ErrorCode::InvalidInput, "Selisih diskon melebihi batas.")
            })?;
        let metrics = price_metrics(active.hpp_per_portion_rp, net_price)?;
        Some(DiscountedPriceView {
            normal_selling_price_rp: request.selling_price_rp,
            discount_rp,
            discounted_selling_price_rp: net_price,
            food_cost_pct: metrics.food_cost_pct,
            gross_margin_pct: metrics.gross_margin_pct,
            is_loss: metrics.is_loss,
        })
    } else {
        None
    };

    let price_recommendations = compute_recommendations(
        simulated.hpp_per_portion_rp,
        request.simulation.target_food_cost_pct,
        request.simulation.target_margin_pct,
    )?;

    let has_price_impact = requires_separate_hpp_approval
        || simulated.hpp_per_portion_rp != active.hpp_per_portion_rp
        || simulated.selling_price_rp != active.selling_price_rp;

    Ok(MenuHppReport {
        menu_id: request.menu_id.clone(),
        menu_name: request.menu_name.clone(),
        active,
        simulated,
        discounted_active,
        has_price_impact,
        requires_separate_hpp_approval,
        price_recommendations,
        rounding_policy: RoundingPolicy {
            qty_scale: QTY_SCALE as i64,
            price_scale: PRICE_SCALE as i64,
            rupiah_rounding: "half_away_from_zero".into(),
            percentage_decimals: 2,
            commercial_price_step_rp: COMMERCIAL_STEP_RP,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        IngredientCostInput, RecipeComponentInput, RecipeLineInput, SimulatedIngredientPrice,
        SimulationOptions,
    };
    use crate::units::{BaseUnit, Unit};

    fn mochi_original_request() -> MenuHppRequest {
        MenuHppRequest {
            menu_id: "menu_mochi_original".into(),
            menu_name: "Mochi Original Box".into(),
            selling_price_rp: 20_000,
            packaging_cost_rp: 1_500,
            direct_other_cost_rp: 0,
            campaign_discount_rp: None,
            ingredients: vec![
                IngredientCostInput {
                    id: "ing_gula".into(),
                    name: "Gula Pasir".into(),
                    base_unit: BaseUnit::G,
                    base_unit_price_rp: 15.0,
                    base_price_effective_at: Some("2026-12-01T00:00:00Z".into()),
                    latest_purchase_price_rp: Some(15.0),
                },
                IngredientCostInput {
                    id: "ing_tepung_ketan".into(),
                    name: "Tepung Ketan".into(),
                    base_unit: BaseUnit::G,
                    base_unit_price_rp: 22.0,
                    base_price_effective_at: Some("2026-12-01T00:00:00Z".into()),
                    latest_purchase_price_rp: Some(22.0),
                },
                IngredientCostInput {
                    id: "ing_unused".into(),
                    name: "Topping Cadangan".into(),
                    base_unit: BaseUnit::G,
                    base_unit_price_rp: 50.0,
                    base_price_effective_at: None,
                    latest_purchase_price_rp: None,
                },
            ],
            components: vec![RecipeComponentInput {
                id: "rc_mochi_original".into(),
                name: "Batch Mochi Original".into(),
                batch_portions: 10.0,
                portions_per_menu: 1.0,
                lines: vec![
                    RecipeLineInput {
                        ingredient_id: "ing_gula".into(),
                        qty: 1.0,
                        unit: Unit::Kg,
                    },
                    RecipeLineInput {
                        ingredient_id: "ing_tepung_ketan".into(),
                        qty: 1500.0,
                        unit: Unit::G,
                    },
                ],
            }],
            simulation: SimulationOptions::default(),
        }
    }

    #[test]
    fn calculates_mochi_original_box_active_hpp_food_cost_and_margin() {
        let report = calculate_menu_hpp(&mochi_original_request()).unwrap();
        assert_eq!(report.active.batch_breakdown[0].batch_cost_rp, 48_000);
        assert_eq!(report.active.component_cost_per_portion_rp, 4_800);
        assert_eq!(report.active.packaging_cost_rp, 1_500);
        assert_eq!(report.active.hpp_per_portion_rp, 6_300);
        assert_eq!(report.active.food_cost_pct, 31.5);
        assert_eq!(report.active.gross_margin_pct, 68.5);
        assert!(!report.active.is_loss);
        assert!(!report.has_price_impact);
        assert!(!report.requires_separate_hpp_approval);
    }

    #[test]
    fn matches_srs_11_3_worked_example() {
        let req = MenuHppRequest {
            menu_id: "menu_srs".into(),
            menu_name: "Contoh SRS".into(),
            selling_price_rp: 15_000,
            packaging_cost_rp: 610,
            direct_other_cost_rp: 0,
            campaign_discount_rp: None,
            ingredients: vec![
                IngredientCostInput {
                    id: "gula".into(),
                    name: "Gula".into(),
                    base_unit: BaseUnit::G,
                    base_unit_price_rp: 20.0,
                    base_price_effective_at: None,
                    latest_purchase_price_rp: None,
                },
                IngredientCostInput {
                    id: "lain".into(),
                    name: "Komponen Lain".into(),
                    base_unit: BaseUnit::Pcs,
                    base_unit_price_rp: 6_000.0,
                    base_price_effective_at: None,
                    latest_purchase_price_rp: None,
                },
            ],
            components: vec![RecipeComponentInput {
                id: "rc_srs".into(),
                name: "Batch 20".into(),
                batch_portions: 20.0,
                portions_per_menu: 1.0,
                lines: vec![
                    RecipeLineInput {
                        ingredient_id: "gula".into(),
                        qty: 150.0,
                        unit: Unit::G,
                    },
                    RecipeLineInput {
                        ingredient_id: "lain".into(),
                        qty: 20.0,
                        unit: Unit::Pcs,
                    },
                ],
            }],
            simulation: SimulationOptions::default(),
        };
        let report = calculate_menu_hpp(&req).unwrap();
        let gula_row = report
            .active
            .ingredient_breakdown
            .iter()
            .find(|r| r.ingredient_id == "gula")
            .unwrap();
        assert_eq!(gula_row.batch_cost_rp, 3_000);
        assert_eq!(gula_row.cost_per_portion_rp, 150);
        assert_eq!(report.active.hpp_per_portion_rp, 6_760);
        assert_eq!(report.active.food_cost_pct, 45.07);
        assert_eq!(report.active.gross_margin_pct, 54.93);
    }

    #[test]
    fn sums_multiple_components_fractional_yield_direct_cost_and_campaign_discount() {
        let mut req = mochi_original_request();
        req.direct_other_cost_rp = 500;
        req.campaign_discount_rp = Some(2_000);
        req.ingredients.push(IngredientCostInput {
            id: "ing_kacang".into(),
            name: "Pasta Kacang".into(),
            base_unit: BaseUnit::G,
            base_unit_price_rp: 40.0,
            base_price_effective_at: None,
            latest_purchase_price_rp: None,
        });
        req.components.push(RecipeComponentInput {
            id: "rc_isian".into(),
            name: "Isian Kacang".into(),
            batch_portions: 2.5,
            portions_per_menu: 0.5,
            lines: vec![RecipeLineInput {
                ingredient_id: "ing_kacang".into(),
                qty: 250.0,
                unit: Unit::G,
            }],
        });

        let report = calculate_menu_hpp(&req).unwrap();
        // Batch original: 4.800/porsi + isian kacang ((250*40/2.5)*0.5 = 2.000/porsi) + kemasan 1.500 + langsung 500 = 8.800
        assert_eq!(report.active.component_cost_per_portion_rp, 6_800);
        assert_eq!(report.active.direct_other_cost_rp, 500);
        assert_eq!(report.active.hpp_per_portion_rp, 8_800);
        assert_eq!(report.active.food_cost_pct, 44.0);
        let disc = report.discounted_active.unwrap();
        assert_eq!(disc.discounted_selling_price_rp, 18_000);
        assert_eq!(disc.food_cost_pct, 48.89);
        assert_eq!(disc.gross_margin_pct, 51.11);
        assert!(!disc.is_loss);
    }

    #[test]
    fn isolates_simulation_and_matches_strict_tools_json_contract() {
        let raw_json = r#"{
            "menu_id": "menu_mochi_original",
            "simulated_ingredient_prices": [
                { "ingredient_id": "ing_gula", "unit_price_rp": 17.5 }
            ],
            "target_food_cost_pct": 35
        }"#;
        let tool: SimulateHppToolInput = serde_json::from_str(raw_json).unwrap();
        let req = apply_tool_input(mochi_original_request(), &tool).unwrap();
        let original_gula_price = req.ingredients[0].base_unit_price_rp;

        let report = calculate_menu_hpp(&req).unwrap();
        assert_eq!(req.ingredients[0].base_unit_price_rp, original_gula_price);
        assert_eq!(report.active.hpp_per_portion_rp, 6_300);
        assert_eq!(report.active.food_cost_pct, 31.5);
        assert_eq!(report.simulated.batch_breakdown[0].batch_cost_rp, 50_500);
        assert_eq!(report.simulated.hpp_per_portion_rp, 6_550);
        assert_eq!(report.simulated.food_cost_pct, 32.75);
        assert_eq!(report.simulated.gross_margin_pct, 67.25);
        assert!(report.has_price_impact);
        assert!(report.requires_separate_hpp_approval);

        let rec = report.price_recommendations.unwrap();
        assert_eq!(rec.theoretical_price_for_food_cost_rp, Some(18_715));
        assert_eq!(rec.rounded_price_500_for_food_cost_rp, Some(19_000));
        assert_eq!(rec.achieved_food_cost_pct, Some(34.47));

        // Strict tools.json schema rejects both injected tenant fields and extra keys.
        let injected = r#"{"menu_id":"menu_mochi_original","profile_id":"other"}"#;
        assert!(serde_json::from_str::<SimulateHppToolInput>(injected).is_err());
        let extra_margin = r#"{"menu_id":"menu_mochi_original","target_margin_pct":60}"#;
        assert!(serde_json::from_str::<SimulateHppToolInput>(extra_margin).is_err());
    }

    #[test]
    fn ignores_unused_ingredient_override_for_approval_flag() {
        let mut req = mochi_original_request();
        req.simulation.ingredient_price_overrides = vec![SimulatedIngredientPrice {
            ingredient_id: "ing_unused".into(),
            unit_price_rp: 99.0,
        }];
        let report = calculate_menu_hpp(&req).unwrap();
        assert_eq!(report.simulated.hpp_per_portion_rp, 6_300);
        assert!(!report.requires_separate_hpp_approval);
        assert!(!report.has_price_impact);
    }

    #[test]
    fn computes_target_margin_price_and_detects_loss() {
        let mut req = mochi_original_request();
        req.simulation.target_margin_pct = Some(60.0);
        let report = calculate_menu_hpp(&req).unwrap();
        let rec = report.price_recommendations.unwrap();
        assert_eq!(rec.theoretical_price_for_margin_rp, Some(15_750));
        assert_eq!(rec.rounded_price_500_for_margin_rp, Some(16_000));
        assert_eq!(rec.achieved_margin_pct, Some(60.63));

        let mut zero_margin_req = mochi_original_request();
        zero_margin_req.simulation.target_margin_pct = Some(0.0);
        let zero_rec = calculate_menu_hpp(&zero_margin_req)
            .unwrap()
            .price_recommendations
            .unwrap();
        assert_eq!(zero_rec.theoretical_price_for_margin_rp, Some(6_300));
        assert_eq!(zero_rec.rounded_price_500_for_margin_rp, Some(6_500));

        let mut loss_req = mochi_original_request();
        loss_req.selling_price_rp = 5_000;
        let loss_report = calculate_menu_hpp(&loss_req).unwrap();
        assert!(loss_report.active.is_loss);
        assert_eq!(loss_report.active.food_cost_pct, 126.0);
        assert_eq!(loss_report.active.gross_margin_pct, -26.0);
    }

    #[test]
    fn enforces_tool_bounds_and_all_validation_errors() {
        let mismatch_tool = SimulateHppToolInput {
            menu_id: "other_menu".into(),
            simulated_ingredient_prices: vec![],
            simulated_selling_price_rp: None,
            target_food_cost_pct: None,
        };
        assert_eq!(
            apply_tool_input(mochi_original_request(), &mismatch_tool)
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );

        let too_many_overrides = SimulateHppToolInput {
            menu_id: "menu_mochi_original".into(),
            simulated_ingredient_prices: (0..33)
                .map(|i| SimulatedIngredientPrice {
                    ingredient_id: format!("ing_{i}"),
                    unit_price_rp: 10.0,
                })
                .collect(),
            simulated_selling_price_rp: None,
            target_food_cost_pct: None,
        };
        assert_eq!(
            apply_tool_input(mochi_original_request(), &too_many_overrides)
                .unwrap_err()
                .code,
            ErrorCode::InvalidInput
        );

        let out_of_range_fc = SimulateHppToolInput {
            menu_id: "menu_mochi_original".into(),
            simulated_ingredient_prices: vec![],
            simulated_selling_price_rp: None,
            target_food_cost_pct: Some(0.5),
        };
        assert_eq!(
            apply_tool_input(mochi_original_request(), &out_of_range_fc)
                .unwrap_err()
                .code,
            ErrorCode::InvalidMargin
        );

        let mut empty_comp = mochi_original_request();
        empty_comp.components.clear();
        assert_eq!(
            calculate_menu_hpp(&empty_comp).unwrap_err().code,
            ErrorCode::RecipeRequired
        );

        let mut empty_lines = mochi_original_request();
        empty_lines.components[0].lines.clear();
        assert_eq!(
            calculate_menu_hpp(&empty_lines).unwrap_err().code,
            ErrorCode::RecipeRequired
        );

        let mut dup_comp = mochi_original_request();
        let clone_comp = dup_comp.components[0].clone();
        dup_comp.components.push(clone_comp);
        assert_eq!(
            calculate_menu_hpp(&dup_comp).unwrap_err().code,
            ErrorCode::InvalidInput
        );

        let mut dup_ing_def = mochi_original_request();
        let clone_ing = dup_ing_def.ingredients[0].clone();
        dup_ing_def.ingredients.push(clone_ing);
        assert_eq!(
            calculate_menu_hpp(&dup_ing_def).unwrap_err().code,
            ErrorCode::InvalidInput
        );

        let mut dup_ing_line = mochi_original_request();
        dup_ing_line.components[0].lines.push(RecipeLineInput {
            ingredient_id: "ing_gula".into(),
            qty: 50.0,
            unit: Unit::G,
        });
        assert_eq!(
            calculate_menu_hpp(&dup_ing_line).unwrap_err().code,
            ErrorCode::InvalidInput
        );

        let mut unknown_ing = mochi_original_request();
        unknown_ing.components[0].lines[0].ingredient_id = "missing".into();
        assert_eq!(
            calculate_menu_hpp(&unknown_ing).unwrap_err().code,
            ErrorCode::IngredientNotFound
        );

        let mut bad_override = mochi_original_request();
        bad_override.simulation.ingredient_price_overrides = vec![SimulatedIngredientPrice {
            ingredient_id: "missing".into(),
            unit_price_rp: 10.0,
        }];
        assert_eq!(
            calculate_menu_hpp(&bad_override).unwrap_err().code,
            ErrorCode::IngredientNotFound
        );

        let mut unit_mismatch = mochi_original_request();
        unit_mismatch.components[0].lines[0].unit = Unit::Ml;
        assert_eq!(
            calculate_menu_hpp(&unit_mismatch).unwrap_err().code,
            ErrorCode::UnitMismatch
        );

        let mut zero_batch = mochi_original_request();
        zero_batch.components[0].batch_portions = 0.0;
        assert_eq!(
            calculate_menu_hpp(&zero_batch).unwrap_err().code,
            ErrorCode::CostDataIncomplete
        );

        let mut zero_price = mochi_original_request();
        zero_price.ingredients[0].base_unit_price_rp = 0.0;
        assert_eq!(
            calculate_menu_hpp(&zero_price).unwrap_err().code,
            ErrorCode::CostDataIncomplete
        );

        let mut neg_pkg = mochi_original_request();
        neg_pkg.packaging_cost_rp = -1;
        assert_eq!(
            calculate_menu_hpp(&neg_pkg).unwrap_err().code,
            ErrorCode::InvalidInput
        );

        let mut neg_discount = mochi_original_request();
        neg_discount.campaign_discount_rp = Some(-100);
        assert_eq!(
            calculate_menu_hpp(&neg_discount).unwrap_err().code,
            ErrorCode::InvalidInput
        );

        let mut bad_sim_price = mochi_original_request();
        bad_sim_price.simulation.selling_price_rp = Some(0);
        assert_eq!(
            calculate_menu_hpp(&bad_sim_price).unwrap_err().code,
            ErrorCode::InvalidInput
        );

        let mut bad_fc = mochi_original_request();
        bad_fc.simulation.target_food_cost_pct = Some(100.0);
        assert_eq!(
            calculate_menu_hpp(&bad_fc).unwrap_err().code,
            ErrorCode::InvalidMargin
        );

        let mut bad_margin = mochi_original_request();
        bad_margin.simulation.target_margin_pct = Some(-1.0);
        assert_eq!(
            calculate_menu_hpp(&bad_margin).unwrap_err().code,
            ErrorCode::InvalidMargin
        );

        let mut full_margin = mochi_original_request();
        full_margin.simulation.target_margin_pct = Some(100.0);
        assert_eq!(
            calculate_menu_hpp(&full_margin).unwrap_err().code,
            ErrorCode::InvalidMargin
        );

        // Zero rounded HPP must fail recommendations cleanly instead of dividing by zero.
        let zero_hpp_rec = compute_recommendations(0, Some(35.0), None);
        assert_eq!(
            zero_hpp_rec.unwrap_err().code,
            ErrorCode::CostDataIncomplete
        );

        assert_eq!(
            format!("{}", CalculationError::new(ErrorCode::UnitMismatch, "msg")),
            "UNIT_MISMATCH: msg"
        );
    }
}
