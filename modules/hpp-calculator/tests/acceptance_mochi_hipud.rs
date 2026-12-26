use invoa_hpp_calculator::{
    BaseUnit, IngredientCostInput, MenuHppRequest, PRICE_SCALE, RecipeComponentInput,
    RecipeLineInput, SimulateHppToolInput, SimulationOptions, Unit, apply_tool_input,
    calculate_menu_hpp, unit_price_per_base_scaled,
};

#[test]
fn end_to_end_mochi_hipud_purchase_simulation_and_json_contract() {
    let simulated_gula_scaled =
        unit_price_per_base_scaled(175_000, 10.0, Unit::Kg, BaseUnit::G).unwrap();
    let simulated_gula_rp_per_g = (simulated_gula_scaled as f64) / (PRICE_SCALE as f64);
    assert_eq!(simulated_gula_rp_per_g, 17.5);

    let base_request = MenuHppRequest {
        menu_id: "menu_mochi_original".into(),
        menu_name: "Mochi Original Box".into(),
        selling_price_rp: 20_000,
        packaging_cost_rp: 1_500,
        direct_other_cost_rp: 0,
        campaign_discount_rp: Some(2_000),
        ingredients: vec![
            IngredientCostInput {
                id: "ing_gula".into(),
                name: "Gula Pasir".into(),
                base_unit: BaseUnit::G,
                base_unit_price_rp: 15.0,
                base_price_effective_at: Some("2026-12-01T00:00:00Z".into()),
                latest_purchase_price_rp: Some(simulated_gula_rp_per_g),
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
    };

    // Exact 4-field schema matching modules/agent-security/contracts/tools.json.
    let tool_input = serde_json::from_value::<SimulateHppToolInput>(serde_json::json!({
        "menu_id": "menu_mochi_original",
        "simulated_ingredient_prices": [
            { "ingredient_id": "ing_gula", "unit_price_rp": simulated_gula_rp_per_g }
        ],
        "target_food_cost_pct": 35.0
    }))
    .unwrap();

    let mut merged = apply_tool_input(base_request, &tool_input).unwrap();
    // Target margin simulation is supplied via API/UI SimulationOptions per FRS F-07.
    merged.simulation.target_margin_pct = Some(65.0);
    let report = calculate_menu_hpp(&merged).unwrap();

    assert_eq!(report.active.hpp_per_portion_rp, 6_300);
    assert_eq!(report.active.food_cost_pct, 31.5);
    assert_eq!(report.active.gross_margin_pct, 68.5);
    assert_eq!(report.simulated.hpp_per_portion_rp, 6_550);
    assert_eq!(report.simulated.food_cost_pct, 32.75);
    assert_eq!(report.simulated.gross_margin_pct, 67.25);
    assert!(report.has_price_impact);
    assert!(report.requires_separate_hpp_approval);

    let discounted = report.discounted_active.as_ref().unwrap();
    assert_eq!(discounted.discounted_selling_price_rp, 18_000);
    assert_eq!(discounted.food_cost_pct, 35.0);
    assert_eq!(discounted.gross_margin_pct, 65.0);

    let rec = report.price_recommendations.as_ref().unwrap();
    assert_eq!(rec.rounded_price_500_for_food_cost_rp, Some(19_000));
    assert_eq!(rec.rounded_price_500_for_margin_rp, Some(19_000));

    let serialized = serde_json::to_value(&report).unwrap();
    assert_eq!(serialized["active"]["hpp_per_portion_rp"], 6300);
    assert_eq!(serialized["simulated"]["hpp_per_portion_rp"], 6550);
    assert_eq!(serialized["requires_separate_hpp_approval"], true);
    assert!(serialized["active"]["batch_breakdown"].is_array());
    assert!(serialized["active"]["ingredient_breakdown"].is_array());
    assert_eq!(
        serialized["rounding_policy"]["rupiah_rounding"],
        "half_away_from_zero"
    );
}
