-- Idempotent synthetic seed for Mochi Hipud demo profile.
-- IDs and baseline figures match PR #17 modules/agent-security/contracts/mochi-hipud.seed.json.

BEGIN;

-- Synthetic demo owner hash; replace via backend auth setup before exposing any live login.
INSERT INTO users (id, email, password_hash, display_name, is_demo)
VALUES (
    'user_owner_mochi',
    'owner@mochihipud.demo',
    'DEMO_PLACEHOLDER_REPLACE_VIA_AUTH_SETUP',
    'Pemilik Mochi Hipud',
    TRUE
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO business_profiles (id, owner_user_id, name, currency, default_tax_name, default_tax_rate_pct)
VALUES (
    'profile_mochi_hipud_demo',
    'user_owner_mochi',
    'Mochi Hipud',
    'IDR',
    'PPN',
    11.00
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO partners (id, profile_id, role, name, phone, notes)
VALUES
    ('partner_cust_sari', 'profile_mochi_hipud_demo', 'customer', 'Bu Sari', '081200000001', 'Pelanggan demo rutin'),
    ('partner_cust_dini', 'profile_mochi_hipud_demo', 'customer', 'Kak Dini', '081200000002', 'Pelanggan demo acara'),
    ('partner_supp_jaya', 'profile_mochi_hipud_demo', 'supplier', 'Toko Bahan Jaya', '081200000010', 'Pemasok gula dan tepung')
ON CONFLICT (id) DO NOTHING;

INSERT INTO cash_accounts (id, profile_id, name, account_type, opening_balance_rp, balance_rp, opening_balance_date)
VALUES (
    'cash_kas_utama',
    'profile_mochi_hipud_demo',
    'Kas Utama',
    'cash',
    1000000,
    1000000,
    '2026-12-01'
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO cash_movements (id, profile_id, cash_account_id, direction, amount_rp, source_type, source_id, occurred_at, notes)
VALUES (
    'cm_opening_kas_utama',
    'profile_mochi_hipud_demo',
    'cash_kas_utama',
    'in',
    1000000,
    'opening_balance',
    'cash_kas_utama',
    '2026-12-01T00:00:00Z',
    'Saldo awal sintetis Mochi Hipud'
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO ingredients (
    id, profile_id, name, category, base_unit, stock_base, minimum_base,
    base_unit_price_rp, latest_purchase_price_rp, base_price_version, base_price_effective_at
)
VALUES
    ('ing_gula', 'profile_mochi_hipud_demo', 'Gula Pasir', 'Bahan', 'g', 5000.000, 2000.000, 15.0000, 15.0000, 1, '2026-12-01T00:00:00Z'),
    ('ing_tepung_ketan', 'profile_mochi_hipud_demo', 'Tepung Ketan', 'Bahan', 'g', 3000.000, 1000.000, 22.0000, 22.0000, 1, '2026-12-01T00:00:00Z'),
    ('ing_box', 'profile_mochi_hipud_demo', 'Box Mochi Isi 6', 'Kemasan', 'pcs', 100.000, 25.000, 1500.0000, 1500.0000, 1, '2026-12-01T00:00:00Z')
ON CONFLICT (id) DO NOTHING;

INSERT INTO ingredient_price_histories (
    id, profile_id, ingredient_id, price_kind, unit_price_rp, qty_purchased_base,
    source_channel, source_ref_id, base_price_version, effective_at, approved_by
)
VALUES
    ('iph_base_gula_v1', 'profile_mochi_hipud_demo', 'ing_gula', 'base_hpp', 15.0000, 5000.000, 'seed', 'seed_v1', 1, '2026-12-01T00:00:00Z', 'user_owner_mochi'),
    ('iph_base_tepung_v1', 'profile_mochi_hipud_demo', 'ing_tepung_ketan', 'base_hpp', 22.0000, 3000.000, 'seed', 'seed_v1', 1, '2026-12-01T00:00:00Z', 'user_owner_mochi'),
    ('iph_base_box_v1', 'profile_mochi_hipud_demo', 'ing_box', 'base_hpp', 1500.0000, 100.000, 'seed', 'seed_v1', 1, '2026-12-01T00:00:00Z', 'user_owner_mochi')
ON CONFLICT (id) DO NOTHING;

INSERT INTO stock_movements (id, profile_id, ingredient_id, source_type, source_id, qty_delta_base, occurred_at, notes)
VALUES
    ('sm_opening_gula', 'profile_mochi_hipud_demo', 'ing_gula', 'opening_stock', 'seed_v1', 5000.000, '2026-12-01T00:00:00Z', 'Stok awal Gula Pasir 5 kg'),
    ('sm_opening_tepung', 'profile_mochi_hipud_demo', 'ing_tepung_ketan', 'opening_stock', 'seed_v1', 3000.000, '2026-12-01T00:00:00Z', 'Stok awal Tepung Ketan 3 kg'),
    ('sm_opening_box', 'profile_mochi_hipud_demo', 'ing_box', 'opening_stock', 'seed_v1', 100.000, '2026-12-01T00:00:00Z', 'Stok awal Box Mochi 100 pcs')
ON CONFLICT (id) DO NOTHING;

INSERT INTO recipe_components (id, profile_id, name, batch_portions, notes)
VALUES (
    'rc_mochi_original',
    'profile_mochi_hipud_demo',
    'Batch Mochi Original',
    10.000,
    'Menghasilkan 10 porsi box isi 6'
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO recipe_lines (id, profile_id, recipe_component_id, ingredient_id, qty_base)
VALUES
    ('rl_mochi_orig_gula', 'profile_mochi_hipud_demo', 'rc_mochi_original', 'ing_gula', 1000.000),
    ('rl_mochi_orig_tepung', 'profile_mochi_hipud_demo', 'rc_mochi_original', 'ing_tepung_ketan', 1500.000)
ON CONFLICT (id) DO NOTHING;

INSERT INTO menu_items (id, profile_id, name, selling_price_rp, packaging_cost_rp, direct_other_cost_rp, price_version, is_available)
VALUES (
    'menu_mochi_original',
    'profile_mochi_hipud_demo',
    'Mochi Original Box',
    20000,
    1500,
    0,
    1,
    TRUE
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO menu_compositions (id, profile_id, menu_item_id, recipe_component_id, portions_per_menu)
VALUES (
    'mc_mochi_original_base',
    'profile_mochi_hipud_demo',
    'menu_mochi_original',
    'rc_mochi_original',
    1.000
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO campaigns (id, profile_id, name, start_date, end_date, status, notes)
VALUES (
    'camp_demo_001',
    'profile_mochi_hipud_demo',
    'Promo Akhir Tahun Mochi',
    '2026-12-20',
    '2026-12-31',
    'active',
    'Diskon Rp2.000 per box untuk demo campaign'
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO campaign_items (id, profile_id, campaign_id, menu_item_id, discount_amount_rp)
VALUES (
    'ci_demo_001',
    'profile_mochi_hipud_demo',
    'camp_demo_001',
    'menu_mochi_original',
    2000
)
ON CONFLICT (id) DO NOTHING;

-- Marked historical so baseline opening stock (5.000 g gula) and cash (Rp1.000.000) match PR #17 seed exactly.
INSERT INTO invoices (
    id, profile_id, invoice_number, customer_id, status, issue_date, due_date,
    subtotal_rp, discount_total_rp, tax_name, tax_rate_pct, tax_base_rp, tax_amount_rp,
    total_rp, is_historical, source_channel, notes
)
VALUES (
    'inv_demo_001',
    'profile_mochi_hipud_demo',
    'INV-MH-2026-0001',
    'partner_cust_sari',
    'unpaid',
    '2026-12-22',
    '2026-12-29',
    40000,
    0,
    NULL,
    0.00,
    40000,
    0,
    40000,
    TRUE,
    'seed',
    'Contoh invoice belum dibayar untuk dashboard demo'
)
ON CONFLICT (id) DO NOTHING;

INSERT INTO invoice_lines (
    id, profile_id, invoice_id, menu_item_id, item_name_snapshot, qty,
    unit_price_rp, line_subtotal_rp, campaign_id, discount_source, discount_amount_rp, line_total_rp
)
VALUES (
    'il_demo_001_1',
    'profile_mochi_hipud_demo',
    'inv_demo_001',
    'menu_mochi_original',
    'Mochi Original Box',
    2.000,
    20000,
    40000,
    NULL,
    'none',
    0,
    40000
)
ON CONFLICT (id) DO NOTHING;

COMMIT;
