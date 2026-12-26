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

test("migration enforces anti-duplication and ADR-0001 constraints", () => {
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
