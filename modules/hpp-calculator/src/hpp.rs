use crate::error::{CalculationError, ErrorCode};
use crate::models::{
    BatchBreakdown, DiscountedPriceView, HppSnapshot, IngredientCostDetail, IngredientCostInput,
    MenuHppReport, MenuHppRequest, PriceRecommendation, RoundingPolicy, SimulateHppToolInput,
};
use crate::units::{
    PRICE_SCALE, QTY_SCALE, convert_to_base_scaled, div_ceil_positive, div_round_half_up, scale_f64,
};
use std::collections::{HashMap, HashSet};

const PCT_BPS_SCALE: i128 = 10_000;
const COST_NUM_SCALE: i128 = QTY_SCALE * PRICE_SCALE;
const COMMERCIAL_STEP_RP: i64 = 500;

/// Merges a PR #17 `simulate_hpp_food_cost` tool payload into a menu request without
/// mutating active base ingredient prices.
pub fn apply_tool_input(
    mut request: MenuHppRequest,
    tool: &SimulateHppToolInput,
) -> Result<MenuHppRequest, CalculationError> {
    if tool.menu_id != request.menu_id {
        return Err(CalculationError::new(
            ErrorCode::InvalidInput,
            format!(
                "menu_id tool '{}' tidak cocok dengan menu '{}'.",
                tool.menu_id, request.menu_id
            ),
        ));
    }
    request.simulation.ingredient_price_overrides = tool.simulated_ingredient_prices.clone();
    request.simulation.selling_price_rp = tool.simulated_selling_price_rp;
    request.simulation.target_food_cost_pct = tool.target_food_cost_pct;
    request.simulation.target_margin_pct = tool.target_margin_pct;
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

fn pct_bps(numerator: i64, denominator: i64) -> Result<f64, CalculationError> {
    let scaled = (numerator as i128)
        .checked_mul(PCT_BPS_SCALE)
        .ok_or_else(|| {
            CalculationError::new(ErrorCode::InvalidInput, "Nilai persentase melebihi batas.")
        })?;
    let bps = div_round_half_up(scaled, denominator as i128)?;
    Ok((bps as f64) / 100.0)
}

fn build_snapshot(
    request: &MenuHppRequest,
    ingredient_map: &HashMap<&str, (&IngredientCostInput, i128)>,
    overrides_scaled: Option<&HashMap<&str, i128>>,
    selling_price_rp: i64,
) -> Result<HppSnapshot, CalculationError> {
    let mut batch_breakdown = Vec::with_capacity(request.components.len());
    let mut ingredient_breakdown = Vec::new();
    let mut total_menu_comp_num: i128 = 0;

    for comp in &request.components {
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
        let mut comp_batch_num: i128 = 0;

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
            let &(ing, active_price_scaled) = ingredient_map
                .get(line.ingredient_id.as_str())
                .ok_or_else(|| {
                    CalculationError::new(
                        ErrorCode::IngredientNotFound,
                        format!("Bahan '{}' tidak ditemukan.", line.ingredient_id),
                    )
                })?;

            let qty_base_scaled = convert_to_base_scaled(line.qty, line.unit, ing.base_unit)?;
            let override_price = overrides_scaled.and_then(|m| m.get(ing.id.as_str()).copied());
            let used_price_scaled = override_price.unwrap_or(active_price_scaled);

            let line_batch_num =
                qty_base_scaled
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

            let line_batch_rp = checked_i64(
                div_round_half_up(line_batch_num, COST_NUM_SCALE)?,
                "Biaya bahan per batch",
            )?;
            let line_per_portion_num = line_batch_num.checked_mul(QTY_SCALE).ok_or_else(|| {
                CalculationError::new(
                    ErrorCode::InvalidInput,
                    "Biaya bahan per porsi melebihi batas.",
                )
            })?;
            let line_per_comp_portion_num =
                div_round_half_up(line_per_portion_num, batch_portions_scaled)?;
            let line_per_menu_num = div_round_half_up(
                line_per_comp_portion_num
                    .checked_mul(portions_per_menu_scaled)
                    .ok_or_else(|| {
                        CalculationError::new(
                            ErrorCode::InvalidInput,
                            "Biaya bahan per porsi menu melebihi batas.",
                        )
                    })?,
                QTY_SCALE,
            )?;
            let line_per_portion_rp = checked_i64(
                div_round_half_up(line_per_menu_num, COST_NUM_SCALE)?,
                "Biaya bahan per porsi",
            )?;

            ingredient_breakdown.push(IngredientCostDetail {
                component_id: comp.id.clone(),
                ingredient_id: ing.id.clone(),
                ingredient_name: ing.name.clone(),
                qty_base: (qty_base_scaled as f64) / (QTY_SCALE as f64),
                base_unit: ing.base_unit,
                active_unit_price_rp: (active_price_scaled as f64) / (PRICE_SCALE as f64),
                used_unit_price_rp: (used_price_scaled as f64) / (PRICE_SCALE as f64),
                latest_purchase_price_rp: ing.latest_purchase_price_rp,
                base_price_effective_at: ing.base_price_effective_at.clone(),
                batch_cost_rp: line_batch_rp,
                cost_per_portion_rp: line_per_portion_rp,
                is_overridden: override_price.is_some() && used_price_scaled != active_price_scaled,
            });
        }

        let batch_cost_rp = checked_i64(
            div_round_half_up(comp_batch_num, COST_NUM_SCALE)?,
            "Biaya batch komponen",
        )?;
        let per_comp_portion_num = div_round_half_up(
            comp_batch_num.checked_mul(QTY_SCALE).ok_or_else(|| {
                CalculationError::new(ErrorCode::InvalidInput, "Biaya komponen melebihi batas.")
            })?,
            batch_portions_scaled,
        )?;
        let cost_per_component_portion_rp = checked_i64(
            div_round_half_up(per_comp_portion_num, COST_NUM_SCALE)?,
            "Biaya komponen per porsi",
        )?;
        let per_menu_num = div_round_half_up(
            per_comp_portion_num
                .checked_mul(portions_per_menu_scaled)
                .ok_or_else(|| {
                    CalculationError::new(
                        ErrorCode::InvalidInput,
                        "Biaya komponen per menu melebihi batas.",
                    )
                })?,
            QTY_SCALE,
        )?;
        let cost_per_menu_portion_rp = checked_i64(
            div_round_half_up(per_menu_num, COST_NUM_SCALE)?,
            "Biaya komponen per porsi menu",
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
            component_id: comp.id.clone(),
            component_name: comp.name.clone(),
            batch_portions: comp.batch_portions,
            portions_per_menu: comp.portions_per_menu,
            batch_cost_rp,
            cost_per_component_portion_rp,
            cost_per_menu_portion_rp,
        });
    }

    let component_cost_per_portion_rp = checked_i64(
        div_round_half_up(total_menu_comp_num, COST_NUM_SCALE)?,
        "Total biaya komponen per porsi",
    )?;
    let hpp_per_portion_rp = component_cost_per_portion_rp
        .checked_add(request.packaging_cost_rp)
        .and_then(|v| v.checked_add(request.direct_other_cost_rp))
        .ok_or_else(|| {
            CalculationError::new(
                ErrorCode::InvalidInput,
                "Total HPP per porsi melebihi batas.",
            )
        })?;
    let gross_profit_rp = selling_price_rp
        .checked_sub(hpp_per_portion_rp)
        .ok_or_else(|| {
            CalculationError::new(ErrorCode::InvalidInput, "Selisih margin melebihi batas.")
        })?;

    Ok(HppSnapshot {
        batch_breakdown,
        ingredient_breakdown,
        component_cost_per_portion_rp,
        packaging_cost_rp: request.packaging_cost_rp,
        direct_other_cost_rp: request.direct_other_cost_rp,
        hpp_per_portion_rp,
        selling_price_rp,
        food_cost_pct: pct_bps(hpp_per_portion_rp, selling_price_rp)?,
        gross_margin_pct: pct_bps(gross_profit_rp, selling_price_rp)?,
        is_loss: hpp_per_portion_rp > selling_price_rp,
    })
}

fn round_up_to_step(value_rp: i64, step_rp: i64) -> Result<i64, CalculationError> {
    checked_i64(
        div_ceil_positive(value_rp as i128, step_rp as i128)? * (step_rp as i128),
        "Harga jual pembulatan",
    )
}

fn compute_recommendations(
    hpp_per_portion_rp: i64,
    target_food_cost_pct: Option<f64>,
    target_margin_pct: Option<f64>,
) -> Result<Option<PriceRecommendation>, CalculationError> {
    if target_food_cost_pct.is_none() && target_margin_pct.is_none() {
        return Ok(None);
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
        let theoretical = checked_i64(
            div_ceil_positive((hpp_per_portion_rp as i128) * PCT_BPS_SCALE, fc_bps)?,
            "Harga teoritis target food cost",
        )?;
        let rounded = round_up_to_step(theoretical, COMMERCIAL_STEP_RP)?;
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
        let denominator = PCT_BPS_SCALE - margin_bps;
        let theoretical = checked_i64(
            div_ceil_positive((hpp_per_portion_rp as i128) * PCT_BPS_SCALE, denominator)?,
            "Harga teoritis target margin",
        )?;
        let rounded = round_up_to_step(theoretical, COMMERCIAL_STEP_RP)?;
        let achieved_profit = rounded - hpp_per_portion_rp;
        rec.target_margin_pct = Some(target_margin);
        rec.theoretical_price_for_margin_rp = Some(theoretical);
        rec.rounded_price_500_for_margin_rp = Some(rounded);
        rec.achieved_margin_pct = Some(pct_bps(achieved_profit, rounded)?);
    }

    Ok(Some(rec))
}

/// Computes active and simulated HPP, food cost, gross margin, optional campaign-discounted
/// view, and target-price recommendations without mutating active base prices.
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
    let mut requires_separate_hpp_approval = false;
    for ov in &request.simulation.ingredient_price_overrides {
        let &(_, active_price_scaled) =
            ingredient_map
                .get(ov.ingredient_id.as_str())
                .ok_or_else(|| {
                    CalculationError::new(
                        ErrorCode::IngredientNotFound,
                        format!("Bahan simulasi '{}' tidak ditemukan.", ov.ingredient_id),
                    )
                })?;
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
        if sim_scaled != active_price_scaled {
            requires_separate_hpp_approval = true;
        }
    }

    let active = build_snapshot(request, &ingredient_map, None, request.selling_price_rp)?;
    let simulated = build_snapshot(
        request,
        &ingredient_map,
        Some(&overrides_scaled),
        simulated_selling_price,
    )?;

    let discounted_active = if let Some(discount_rp) = request.campaign_discount_rp {
        if discount_rp < 0 || discount_rp >= request.selling_price_rp {
            return Err(CalculationError::new(
                ErrorCode::InvalidInput,
                "Diskon campaign harus >= 0 dan lebih kecil dari harga jual.",
            ));
        }
        let net_price = request.selling_price_rp - discount_rp;
        Some(DiscountedPriceView {
            normal_selling_price_rp: request.selling_price_rp,
            discount_rp,
            discounted_selling_price_rp: net_price,
            food_cost_pct: pct_bps(active.hpp_per_portion_rp, net_price)?,
            gross_margin_pct: pct_bps(net_price - active.hpp_per_portion_rp, net_price)?,
            is_loss: active.hpp_per_portion_rp > net_price,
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
        // Gula 150 g @ Rp20/g = Rp3.000 / 20 porsi = Rp150/porsi.
        // Total HPP Rp6.760 dan harga jual Rp15.000 -> food cost 45.07%, margin 54.93%.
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
    fn sums_multiple_components_and_computes_campaign_discount_separately() {
        let mut req = mochi_original_request();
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
            batch_portions: 5.0,
            portions_per_menu: 1.0,
            lines: vec![RecipeLineInput {
                ingredient_id: "ing_kacang".into(),
                qty: 250.0,
                unit: Unit::G,
            }],
        });

        let report = calculate_menu_hpp(&req).unwrap();
        // Batch original: 4.800/porsi + isian kacang (250*40/5 = 2.000/porsi) + kemasan 1.500 = 8.300
        assert_eq!(report.active.component_cost_per_portion_rp, 6_800);
        assert_eq!(report.active.hpp_per_portion_rp, 8_300);
        assert_eq!(report.active.food_cost_pct, 41.5);
        let disc = report.discounted_active.unwrap();
        assert_eq!(disc.discounted_selling_price_rp, 18_000);
        assert_eq!(disc.food_cost_pct, 46.11);
        assert_eq!(disc.gross_margin_pct, 53.89);
        assert!(!disc.is_loss);
    }

    #[test]
    fn isolates_simulation_from_active_base_price_and_accepts_pr17_tool_json() {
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

        let injected = r#"{"menu_id":"menu_mochi_original","profile_id":"other"}"#;
        assert!(serde_json::from_str::<SimulateHppToolInput>(injected).is_err());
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

        let mut loss_req = mochi_original_request();
        loss_req.selling_price_rp = 5_000;
        let loss_report = calculate_menu_hpp(&loss_req).unwrap();
        assert!(loss_report.active.is_loss);
        assert_eq!(loss_report.active.food_cost_pct, 126.0);
        assert_eq!(loss_report.active.gross_margin_pct, -26.0);
    }

    #[test]
    fn validates_all_error_codes() {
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

        let mut dup_ing = mochi_original_request();
        dup_ing.components[0].lines.push(RecipeLineInput {
            ingredient_id: "ing_gula".into(),
            qty: 50.0,
            unit: Unit::G,
        });
        assert_eq!(
            calculate_menu_hpp(&dup_ing).unwrap_err().code,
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

        let mut bad_discount = mochi_original_request();
        bad_discount.campaign_discount_rp = Some(20_000);
        assert_eq!(
            calculate_menu_hpp(&bad_discount).unwrap_err().code,
            ErrorCode::InvalidInput
        );
    }
}
