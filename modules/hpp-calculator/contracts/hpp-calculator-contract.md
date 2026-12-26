# Kontrak Kalkulator HPP, Food Cost, dan Simulasi (Raka -> Ratu, Rizkia, Salma)

Crate `invoa-hpp-calculator` menjadi sumber tunggal perhitungan biaya resep, HPP per porsi, food cost, margin kotor, dan rekomendasi harga jual untuk backend Rust (Ratu), tool agen `simulate_hpp_food_cost` (Rizkia), dan layar Menu & HPP (Salma).

## 1. Antarmuka Utama

```rust
pub fn convert_to_base_scaled(qty: f64, from: Unit, target_base: BaseUnit) -> Result<i128, CalculationError>;
pub fn unit_price_per_base_scaled(total_price_rp: i64, qty: f64, unit: Unit, target_base: BaseUnit) -> Result<i128, CalculationError>;
pub fn apply_tool_input(request: MenuHppRequest, tool: &SimulateHppToolInput) -> Result<MenuHppRequest, CalculationError>;
pub fn calculate_menu_hpp(request: &MenuHppRequest) -> Result<MenuHppReport, CalculationError>;
```

## 2. Aturan Satuan dan Pembulatan

- `QTY_SCALE = 1_000` (selaras PostgreSQL `NUMERIC(14,3)`).
- `PRICE_SCALE = 10_000` (selaras PostgreSQL `NUMERIC(14,4)`, menjaga `17.5000` Rp/g tetap eksak).
- Konversi dilakukan menuju satuan dasar: `kg -> g`, `l -> ml`, dan `pcs` (alias: `gr`, `gram`, `kilo`, `kilogram`, `mililiter`, `lt`, `liter`, `pc`, `buah`, `box`, `bungkus`, `porsi`). Satuan tidak kompatibel mengembalikan `UNIT_MISMATCH`.
- Rupiah bulat per batch/porsi dibulatkan `half_away_from_zero`.
- Persentase `food_cost_pct` dan `gross_margin_pct` dibulatkan ke 2 desimal (`half_away_from_zero`).
- Harga jual rekomendasi target memakai `ceil` agar food cost tetap `<= target_food_cost_pct` (dan margin `>= target_margin_pct`), disertai pembulatan komersial ke kelipatan Rp500 ke atas.
- `requires_separate_hpp_approval` hanya bernilai `true` jika ada bahan yang benar-benar dipakai pada resep komponen dan harga simulasinya berbeda dari harga dasar aktif.

## 3. Input Tool Kompatibel `modules/agent-security/contracts/tools.json` (`simulate_hpp_food_cost`)

```json
{
  "menu_id": "menu_mochi_original",
  "simulated_ingredient_prices": [
    { "ingredient_id": "ing_gula", "unit_price_rp": 17.5 }
  ],
  "simulated_selling_price_rp": 20000,
  "target_food_cost_pct": 35.0
}
```

Seluruh field asing (termasuk `profile_id` atau `target_margin_pct`) ditolak oleh `#[serde(deny_unknown_fields)]`. Batas validasi `apply_tool_input`: panjang `menu_id`/`ingredient_id` `1..=64`, maksimal `32` override bahan, `simulated_selling_price_rp >= 1`, `unit_price_rp > 0`, dan `target_food_cost_pct` di `1..=99`. Input `target_margin_pct` (`0.. <100`) tetap tersedia pada `SimulationOptions` untuk kebutuhan API/UI (`FRS` F-07).

## 4. Contoh Output JSON Lengkap (`MenuHppReport`, Mochi Original Box)

```json
{
  "menu_id": "menu_mochi_original",
  "menu_name": "Mochi Original Box",
  "active": {
    "batch_breakdown": [
      {
        "component_id": "rc_mochi_original",
        "component_name": "Batch Mochi Original",
        "batch_portions": 10.0,
        "portions_per_menu": 1.0,
        "batch_cost_rp": 48000,
        "cost_per_component_portion_rp": 4800,
        "cost_per_menu_portion_rp": 4800
      }
    ],
    "ingredient_breakdown": [
      {
        "component_id": "rc_mochi_original",
        "ingredient_id": "ing_gula",
        "ingredient_name": "Gula Pasir",
        "qty_base": 1000.0,
        "base_unit": "g",
        "active_unit_price_rp": 15.0,
        "used_unit_price_rp": 15.0,
        "latest_purchase_price_rp": 17.5,
        "base_price_effective_at": "2026-12-01T00:00:00Z",
        "batch_cost_rp": 15000,
        "cost_per_portion_rp": 1500,
        "is_overridden": false
      },
      {
        "component_id": "rc_mochi_original",
        "ingredient_id": "ing_tepung_ketan",
        "ingredient_name": "Tepung Ketan",
        "qty_base": 1500.0,
        "base_unit": "g",
        "active_unit_price_rp": 22.0,
        "used_unit_price_rp": 22.0,
        "latest_purchase_price_rp": 22.0,
        "base_price_effective_at": "2026-12-01T00:00:00Z",
        "batch_cost_rp": 33000,
        "cost_per_portion_rp": 3300,
        "is_overridden": false
      }
    ],
    "component_cost_per_portion_rp": 4800,
    "packaging_cost_rp": 1500,
    "direct_other_cost_rp": 0,
    "hpp_per_portion_rp": 6300,
    "selling_price_rp": 20000,
    "food_cost_pct": 31.5,
    "gross_margin_pct": 68.5,
    "is_loss": false
  },
  "simulated": {
    "batch_breakdown": [
      {
        "component_id": "rc_mochi_original",
        "component_name": "Batch Mochi Original",
        "batch_portions": 10.0,
        "portions_per_menu": 1.0,
        "batch_cost_rp": 50500,
        "cost_per_component_portion_rp": 5050,
        "cost_per_menu_portion_rp": 5050
      }
    ],
    "ingredient_breakdown": [
      {
        "component_id": "rc_mochi_original",
        "ingredient_id": "ing_gula",
        "ingredient_name": "Gula Pasir",
        "qty_base": 1000.0,
        "base_unit": "g",
        "active_unit_price_rp": 15.0,
        "used_unit_price_rp": 17.5,
        "latest_purchase_price_rp": 17.5,
        "base_price_effective_at": "2026-12-01T00:00:00Z",
        "batch_cost_rp": 17500,
        "cost_per_portion_rp": 1750,
        "is_overridden": true
      },
      {
        "component_id": "rc_mochi_original",
        "ingredient_id": "ing_tepung_ketan",
        "ingredient_name": "Tepung Ketan",
        "qty_base": 1500.0,
        "base_unit": "g",
        "active_unit_price_rp": 22.0,
        "used_unit_price_rp": 22.0,
        "latest_purchase_price_rp": 22.0,
        "base_price_effective_at": "2026-12-01T00:00:00Z",
        "batch_cost_rp": 33000,
        "cost_per_portion_rp": 3300,
        "is_overridden": false
      }
    ],
    "component_cost_per_portion_rp": 5050,
    "packaging_cost_rp": 1500,
    "direct_other_cost_rp": 0,
    "hpp_per_portion_rp": 6550,
    "selling_price_rp": 20000,
    "food_cost_pct": 32.75,
    "gross_margin_pct": 67.25,
    "is_loss": false
  },
  "discounted_active": {
    "normal_selling_price_rp": 20000,
    "discount_rp": 2000,
    "discounted_selling_price_rp": 18000,
    "food_cost_pct": 35.0,
    "gross_margin_pct": 65.0,
    "is_loss": false
  },
  "has_price_impact": true,
  "requires_separate_hpp_approval": true,
  "price_recommendations": {
    "target_food_cost_pct": 35.0,
    "theoretical_price_for_food_cost_rp": 18715,
    "rounded_price_500_for_food_cost_rp": 19000,
    "achieved_food_cost_pct": 34.47,
    "target_margin_pct": 65.0,
    "theoretical_price_for_margin_rp": 18715,
    "rounded_price_500_for_margin_rp": 19000,
    "achieved_margin_pct": 65.53
  },
  "rounding_policy": {
    "qty_scale": 1000,
    "price_scale": 10000,
    "rupiah_rounding": "half_away_from_zero",
    "percentage_decimals": 2,
    "commercial_price_step_rp": 500
  }
}
```

## 5. Kode Error Stabil

| Kode | Kondisi |
|---|---|
| `UNIT_MISMATCH` | Satuan tidak dikenal atau tidak kompatibel dengan `base_unit` |
| `RECIPE_REQUIRED` | Menu tidak punya komponen resep atau komponen tanpa bahan |
| `INGREDIENT_NOT_FOUND` | Bahan pada resep atau override simulasi tidak ada pada daftar bahan |
| `COST_DATA_INCOMPLETE` | `batch_portions`, `portions_per_menu`, harga bahan dasar, harga simulasi (`calculate_menu_hpp`), atau HPP target rekomendasi `<= 0` / tidak valid |
| `INVALID_MARGIN` | `target_food_cost_pct` di luar `1..=99` (`apply_tool_input`) atau `(0, 100)` (`calculate_menu_hpp`), atau `target_margin_pct` di luar `[0, 100)` |
| `INVALID_INPUT` | `qty`/`total_price_rp`/`selling_price_rp`/`simulated_selling_price_rp` `<= 0`, biaya kemasan/langsung negatif, duplikat ID bahan/komponen/override, diskon `< 0` atau `>= selling_price_rp`, bounds tool (`id` 1..64, override > 32, harga tool `<= 0`), atau overflow/non-finite |

## 6. Hitungan Manual Pembanding

- **Mochi Original Box aktif:** `(1.000 x 15) + (1.500 x 22) = Rp48.000` -> `/ 10 = Rp4.800` + kemasan `Rp1.500` = **HPP Rp6.300**, food cost `31,5%`, margin kotor `68,5%`.
- **Simulasi gula 10 kg Rp175.000 (Rp17,5/g):** `(1.000 x 17,5) + (1.500 x 22) = Rp50.500` -> `/ 10 = Rp5.050` + `Rp1.500` = **HPP Rp6.550**, food cost `32,75%`, margin kotor `67,25%`. Harga dasar aktif tetap `Rp15/g`.
- **Contoh SRS 11.3:** `150 g x Rp20/g = Rp3.000` -> `/ 20 = Rp150/porsi`. HPP `Rp6.760` pada harga jual `Rp15.000` -> food cost `45,07%`, margin kotor `54,93%`.
