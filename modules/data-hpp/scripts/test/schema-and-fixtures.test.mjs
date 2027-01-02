import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const moduleRoot = path.resolve(__dirname, "..", "..");

const schemaPath = path.join(moduleRoot, "migrations", "0001_initial_schema.sql");
const seedPath = path.join(moduleRoot, "seed", "0001_mochi_hipud_seed.sql");
const resetPath = path.join(moduleRoot, "seed", "reset_mochi_hipud.sql");
const envExamplePath = path.join(moduleRoot, ".env.example");

const REQUIRED_TABLES = [
  "schema_migrations",
  "users",
  "business_profiles",
  "partners",
  "cash_accounts",
  "cash_movements",
  "ingredients",
  "ingredient_price_histories",
  "stock_movements",
  "recipe_components",
  "recipe_lines",
  "menu_items",
  "menu_compositions",
  "menu_price_histories",
  "campaigns",
  "campaign_items",
  "invoices",
  "invoice_lines",
  "payments",
  "receipts",
  "purchases",
  "purchase_lines",
  "expenses",
  "import_batches",
  "import_rows",
  "ocr_drafts",
  "agent_plans",
  "audit_logs",
];

const NON_TENANT_TABLES = new Set([
  "schema_migrations",
  "users",
  "business_profiles",
]);

function extractTableBodies(sql) {
  const bodies = new Map();
  const regex =
    /CREATE\s+TABLE\s+IF\s+NOT\s+EXISTS\s+([a-z_]+)\s*\(([\s\S]*?)\)\s*;/gi;
  for (const match of sql.matchAll(regex)) {
    bodies.set(match[1].toLowerCase(), match[2]);
  }
  return bodies;
}

test("migration defines all SRS v1.3 Section 10 tables and profile isolation", () => {
  assert.ok(fs.existsSync(schemaPath), "0001_initial_schema.sql must exist");
  const sql = fs.readFileSync(schemaPath, "utf8");
  const tables = extractTableBodies(sql);

  for (const table of REQUIRED_TABLES) {
    assert.ok(tables.has(table), `missing table definition: ${table}`);
    if (!NON_TENANT_TABLES.has(table)) {
      const body = tables.get(table);
      assert.match(
        body,
        /\bprofile_id\s+TEXT\s+NOT\s+NULL\b/i,
        `table ${table} must declare profile_id TEXT NOT NULL (BR-01)`,
      );
    }
  }

  assert.match(
    tables.get("ingredients"),
    /base_unit_price_rp\s+NUMERIC\s*\(\s*14\s*,\s*4\s*\)/i,
    "unit price must use NUMERIC(14,4) so Rp17.5000/g stays exact",
  );
  assert.match(
    tables.get("invoices"),
    /\bis_historical\s+BOOLEAN\b/i,
    "invoices must track is_historical for BR-15 CSV imports",
  );
});

test("migration enforces anti-duplication, composite profile FKs, and ADR-0001 constraints", () => {
  const sql = fs.readFileSync(schemaPath, "utf8");
  const tables = extractTableBodies(sql);

  assert.match(
    tables.get("cash_movements"),
    /UNIQUE\s*\(\s*profile_id\s*,\s*source_type\s*,\s*source_id\s*\)/i,
  );
  assert.match(
    tables.get("stock_movements"),
    /UNIQUE\s*\(\s*profile_id\s*,\s*ingredient_id\s*,\s*source_type\s*,\s*source_id\s*\)/i,
  );
  assert.match(tables.get("payments"), /UNIQUE\s*\(\s*invoice_id\s*\)/i);
  assert.match(
    tables.get("recipe_lines"),
    /UNIQUE\s*\(\s*recipe_component_id\s*,\s*ingredient_id\s*\)/i,
  );
  assert.match(
    sql,
    /invoice_issue/,
    "stock_movements check constraint should support ADR-0001 invoice_issue",
  );
  assert.match(
    sql,
    /invoice_cancel_restore/,
    "stock_movements check constraint should support ADR-0001 invoice_cancel_restore",
  );

  // Enforce SRS v1.3 Section 10 / BR-01 same-profile FK isolation on every tenant child table.
  const childTables = [
    "cash_movements",
    "ingredient_price_histories",
    "stock_movements",
    "recipe_lines",
    "menu_compositions",
    "menu_price_histories",
    "campaign_items",
    "invoices",
    "invoice_lines",
    "payments",
    "receipts",
    "purchases",
    "purchase_lines",
    "expenses",
    "import_rows",
  ];
  for (const child of childTables) {
    assert.match(
      tables.get(child),
      /FOREIGN\s+KEY\s*\(\s*profile_id\s*,/i,
      `child table ${child} must use composite FOREIGN KEY (profile_id, ...)`,
    );
  }

  assert.match(tables.get("cash_accounts"), /balance_rp\s+BIGINT[\s\S]*?balance_rp\s*>=\s*0/i);
  assert.match(tables.get("invoices"), /due_date\s+IS\s+NULL\s+OR\s+due_date\s*>=\s*issue_date/i);
  assert.match(tables.get("import_batches"), /'report_archive'/i);
  assert.match(tables.get("import_rows"), /duplicate_fingerprint\s+TEXT/i);
  assert.match(sql, /uq_ingredient_base_price_version/i);
});

test("seed matches PR #17 mochi-hipud.seed.json IDs and is idempotent", () => {
  assert.ok(fs.existsSync(seedPath), "0001_mochi_hipud_seed.sql must exist");
  const sql = fs.readFileSync(seedPath, "utf8");

  for (const id of [
    "profile_mochi_hipud_demo",
    "partner_cust_sari",
    "partner_cust_dini",
    "partner_supp_jaya",
    "ing_gula",
    "ing_tepung_ketan",
    "ing_box",
    "menu_mochi_original",
    "cash_kas_utama",
    "inv_demo_001",
    "camp_demo_001",
  ]) {
    assert.ok(sql.includes(id), `seed must include entity id ${id}`);
  }

  const insertCount = (sql.match(/INSERT\s+INTO\b/gi) ?? []).length;
  const conflictCount = (sql.match(/ON\s+CONFLICT\b[\s\S]*?DO\s+NOTHING/gi) ?? [])
    .length;
  assert.ok(insertCount >= 10, "seed should populate core demo entities");
  assert.equal(
    conflictCount,
    insertCount,
    "every INSERT in demo seed must use ON CONFLICT ... DO NOTHING",
  );
});

test("reset script is transactional and strictly scoped to demo profile", () => {
  assert.ok(fs.existsSync(resetPath), "reset_mochi_hipud.sql must exist");
  const sql = fs.readFileSync(resetPath, "utf8");

  assert.match(sql, /\bBEGIN\s*;/i);
  assert.match(sql, /\bCOMMIT\s*;/i);
  assert.doesNotMatch(sql, /\bDROP\s+TABLE\b/i);
  assert.doesNotMatch(sql, /\bTRUNCATE\b/i);

  const deletes = sql.match(/DELETE\s+FROM\s+[a-z_]+\s+WHERE[\s\S]*?;/gi) ?? [];
  assert.ok(deletes.length >= 20, "reset should delete demo rows across tables");
  for (const stmt of deletes) {
    assert.match(
      stmt,
      /profile_mochi_hipud_demo|user_owner_mochi/,
      `unsafe DELETE without demo scope: ${stmt}`,
    );
  }
});

test("env example documents Neon pooled and direct URLs without secrets", () => {
  const env = fs.readFileSync(envExamplePath, "utf8");
  assert.match(env, /^DATABASE_URL=/m);
  assert.match(env, /^DATABASE_URL_DIRECT=/m);
  assert.match(env, /^DEMO_PROFILE_ID=profile_mochi_hipud_demo$/m);
  assert.doesNotMatch(env, /npg_[A-Za-z0-9]{10,}/, "must not contain real Neon tokens");
});

const CSV_SPEC = {
  "customers.csv": "Pelanggan,Telepon",
  "materials.csv": "Bahan,Kategori,Satuan,Stok,Harga dasar,Tanggal",
  "recipes.csv": "Menu,Porsi,Harga jual,Bahan,Jumlah,Satuan",
  "invoices.csv": "Nomor,Pelanggan,Tanggal,Item,Jumlah,Harga,Total,Status",
  "expenses.csv": "Biaya,Tanggal,Total,Kas",
};

test("all five CSV samples match PR #17 headers and cover valid, duplicate, and error cases", () => {
  const csvDir = path.join(moduleRoot, "fixtures", "csv");
  for (const [filename, expectedHeader] of Object.entries(CSV_SPEC)) {
    const filePath = path.join(csvDir, filename);
    assert.ok(fs.existsSync(filePath), `missing CSV fixture ${filename}`);
    const lines = fs
      .readFileSync(filePath, "utf8")
      .trim()
      .split(/\r?\n/);
    assert.equal(lines[0], expectedHeader, `header mismatch in ${filename}`);
    assert.ok(
      lines.length >= 4,
      `${filename} must contain header plus valid, duplicate, and error rows`,
    );
  }

  const invoicesText = fs.readFileSync(
    path.join(csvDir, "invoices.csv"),
    "utf8",
  );
  assert.match(
    invoicesText,
    /\bLunas\b/,
    "invoices.csv must include a historical Lunas row for BR-15 testing",
  );
  assert.match(
    invoicesText,
    /INV-HIST-001[\s\S]*INV-HIST-001/,
    "invoices.csv must include a duplicate invoice number row",
  );
});

test("synthetic receipt SVG and expected JSON match Mochi Hipud purchase scenario", () => {
  const svgPath = path.join(moduleRoot, "fixtures", "receipts", "bon-gula-10kg.svg");
  const jsonPath = path.join(
    moduleRoot,
    "fixtures",
    "receipts",
    "bon-gula-10kg.expected.json",
  );
  assert.ok(fs.existsSync(svgPath), "bon-gula-10kg.svg must exist");
  assert.ok(fs.existsSync(jsonPath), "bon-gula-10kg.expected.json must exist");

  const svg = fs.readFileSync(svgPath, "utf8");
  for (const token of ["Toko Bahan Jaya", "Gula Pasir", "10 kg", "175.000"]) {
    assert.ok(svg.includes(token), `receipt SVG missing token: ${token}`);
  }

  const expected = JSON.parse(fs.readFileSync(jsonPath, "utf8"));
  assert.equal(expected.ingredient_id, "ing_gula");
  assert.equal(expected.supplier_id, "partner_supp_jaya");
  assert.equal(expected.quantity, 10);
  assert.equal(expected.unit, "kg");
  assert.equal(expected.total_price_rp, 175000);
});

test("comparison dataset matches PR #17 seed math and SRS 11.3 worked example", () => {
  const datasetPath = path.join(
    moduleRoot,
    "contracts",
    "comparison-dataset.json",
  );
  assert.ok(fs.existsSync(datasetPath), "comparison-dataset.json must exist");
  const ds = JSON.parse(fs.readFileSync(datasetPath, "utf8"));

  assert.equal(ds.mochi_original_box.active_hpp_rp, 6300);
  assert.equal(ds.mochi_original_box.active_food_cost_pct, 31.5);
  assert.equal(ds.mochi_original_box.active_gross_margin_pct, 68.5);
  assert.equal(ds.mochi_original_box.simulated_hpp_rp, 6550);
  assert.equal(ds.mochi_original_box.simulated_food_cost_pct, 32.75);
  assert.equal(ds.mochi_original_box.simulated_gross_margin_pct, 67.25);
  assert.equal(ds.purchase_scenario.cash_before_rp, 1000000);
  assert.equal(ds.purchase_scenario.cash_after_rp, 825000);
  assert.equal(ds.purchase_scenario.stock_before_base, 5000);
  assert.equal(ds.purchase_scenario.stock_after_base, 15000);
  assert.equal(ds.srs_11_3_example.hpp_per_portion_rp, 6760);
  assert.equal(ds.srs_11_3_example.selling_price_rp, 15000);
  assert.equal(ds.srs_11_3_example.food_cost_pct, 45.07);
  assert.equal(ds.srs_11_3_example.gross_margin_pct, 54.93);
});

test("migration 0007 aligns tax toggle, cash movement source channel, partner email, profile header fields, and normalized catalog uniqueness", () => {
  const migration0007Path = path.join(
    moduleRoot,
    "migrations",
    "0007_master_data_alignment.sql",
  );
  assert.ok(
    fs.existsSync(migration0007Path),
    "0007_master_data_alignment.sql must exist",
  );
  const sql = fs.readFileSync(migration0007Path, "utf8");

  assert.match(
    sql,
    /ALTER\s+TABLE\s+business_profiles[\s\S]*?default_tax_enabled\s+BOOLEAN\s+NOT\s+NULL\s+DEFAULT\s+FALSE/i,
  );
  assert.match(sql, /ALTER\s+TABLE\s+business_profiles[\s\S]*?\bbusiness_phone\s+TEXT\b/i);
  assert.match(sql, /ALTER\s+TABLE\s+business_profiles[\s\S]*?\baddress\s+TEXT\b/i);
  assert.match(
    sql,
    /ALTER\s+TABLE\s+business_profiles[\s\S]*?\binvoice_prefix\s+TEXT\s+NOT\s+NULL\s+DEFAULT\s+'INV'/i,
  );
  assert.match(
    sql,
    /ALTER\s+TABLE\s+cash_movements[\s\S]*?\bsource_channel\s+TEXT\s+NOT\s+NULL\s+DEFAULT\s+'manual'[\s\S]*?CHECK\s*\(\s*source_channel\s+IN\s*\(\s*'manual'\s*,\s*'csv'\s*,\s*'ocr'\s*,\s*'ai'\s*,\s*'seed'\s*\)\s*\)/i,
  );
  assert.match(
    sql,
    /ALTER\s+TABLE\s+partners[\s\S]*?\bemail\s+TEXT\b[\s\S]*?CHECK\s*\(/i,
  );
  assert.match(
    sql,
    /CREATE\s+UNIQUE\s+INDEX\s+IF\s+NOT\s+EXISTS\s+uq_ingredients_profile_name_norm\s+ON\s+ingredients\s*\(\s*profile_id\s*,\s*LOWER\s*\(\s*BTRIM\s*\(\s*name\s*\)\s*\)\s*\)/i,
  );
  assert.match(
    sql,
    /CREATE\s+UNIQUE\s+INDEX\s+IF\s+NOT\s+EXISTS\s+uq_menu_items_profile_name_norm\s+ON\s+menu_items\s*\(\s*profile_id\s*,\s*LOWER\s*\(\s*BTRIM\s*\(\s*name\s*\)\s*\)\s*\)/i,
  );
});
