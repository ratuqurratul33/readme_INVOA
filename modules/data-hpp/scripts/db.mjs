import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import pg from "pg";

const { Client } = pg;
const __dirname = path.dirname(fileURLToPath(import.meta.url));
const moduleRoot = path.resolve(__dirname, "..");

const MIGRATIONS_DIR = path.join(moduleRoot, "migrations");
const SEED_FILE = path.join(moduleRoot, "seed", "0001_mochi_hipud_seed.sql");
const RESET_FILE = path.join(moduleRoot, "seed", "reset_mochi_hipud.sql");

function stripPairedQuotes(value) {
  if (
    value.length >= 2 &&
    ((value.startsWith('"') && value.endsWith('"')) ||
      (value.startsWith("'") && value.endsWith("'")))
  ) {
    return value.slice(1, -1);
  }
  return value;
}

function loadEnvFile(filePath) {
  if (!fs.existsSync(filePath)) return;
  const content = fs.readFileSync(filePath, "utf8");
  for (const rawLine of content.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    const eqIndex = line.indexOf("=");
    if (eqIndex <= 0) continue;
    const key = line.slice(0, eqIndex).trim();
    const val = stripPairedQuotes(line.slice(eqIndex + 1).trim());
    if (process.env[key] === undefined) {
      process.env[key] = val;
    }
  }
}

function loadAllEnvFiles() {
  const repoRoot = path.resolve(moduleRoot, "..", "..");
  // Local module override wins, then root .env.local from `neon deploy`.
  loadEnvFile(path.join(moduleRoot, ".env.local"));
  loadEnvFile(path.join(repoRoot, ".env.local"));
  loadEnvFile(path.join(moduleRoot, ".env"));
  loadEnvFile(path.join(repoRoot, ".env"));
}

function getDemoProfileId() {
  loadAllEnvFiles();
  return process.env.DEMO_PROFILE_ID || "profile_mochi_hipud_demo";
}

function getConnectionConfig() {
  loadAllEnvFiles();
  // Migrations/seed/reset require direct (unpooled) connections per Neon best practices.
  const urlString =
    process.env.DATABASE_URL_UNPOOLED ||
    process.env.DATABASE_URL_DIRECT ||
    process.env.DATABASE_URL;
  if (!urlString) {
    throw new Error(
      "DATABASE_URL_UNPOOLED, DATABASE_URL_DIRECT, atau DATABASE_URL belum diatur. Jalankan `neon deploy` atau salin modules/data-hpp/.env.example menjadi .env.",
    );
  }
  if (urlString.includes("<user>") || urlString.includes("<endpoint>")) {
    throw new Error(
      "DATABASE_URL masih berupa placeholder dari .env.example. Isi dengan connection string asli sebelum menjalankan perintah DB.",
    );
  }
  let parsed;
  try {
    parsed = new URL(urlString);
  } catch {
    throw new Error("Format connection string database tidak valid.");
  }
  const sslMode = parsed.searchParams.get("sslmode")?.toLowerCase() ?? null;
  const isLocalHost =
    parsed.hostname === "localhost" ||
    parsed.hostname === "127.0.0.1" ||
    parsed.hostname === "[::1]";
  const useSsl =
    parsed.hostname.endsWith(".neon.tech") ||
    sslMode === "require" ||
    sslMode === "verify-full" ||
    (!isLocalHost && sslMode !== "disable");

  return {
    connectionString: urlString,
    ssl: useSsl ? { rejectUnauthorized: true } : false,
    safeTarget: `${parsed.hostname}:${parsed.port || "5432"}${parsed.pathname}`,
  };
}

async function withClient(fn) {
  const cfg = getConnectionConfig();
  const client = new Client({
    connectionString: cfg.connectionString,
    ssl: cfg.ssl,
  });
  await client.connect();
  try {
    return await fn(client, cfg.safeTarget);
  } finally {
    await client.end();
  }
}

async function applyMigrations(client) {
  await client.query(`
    CREATE TABLE IF NOT EXISTS schema_migrations (
      version TEXT PRIMARY KEY,
      applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
    );
  `);
  const files = fs
    .readdirSync(MIGRATIONS_DIR)
    .filter((f) => f.endsWith(".sql"))
    .sort();
  for (const file of files) {
    const existing = await client.query(
      "SELECT version FROM schema_migrations WHERE version = $1",
      [file],
    );
    if (existing.rowCount > 0) {
      console.log(`skip migration ${file} (sudah diterapkan)`);
      continue;
    }
    const sql = fs.readFileSync(path.join(MIGRATIONS_DIR, file), "utf8");
    await client.query("BEGIN");
    try {
      await client.query(sql);
      await client.query(
        "INSERT INTO schema_migrations (version) VALUES ($1)",
        [file],
      );
      await client.query("COMMIT");
      console.log(`applied migration ${file}`);
    } catch (err) {
      await client.query("ROLLBACK");
      throw err;
    }
  }
}

async function snapshotCounts(client, profileId) {
  const tables = [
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
    "campaigns",
    "campaign_items",
    "invoices",
    "invoice_lines",
  ];
  const counts = {};
  for (const table of tables) {
    const res = await client.query(
      `SELECT COUNT(*)::int AS cnt FROM ${table} WHERE profile_id = $1`,
      [profileId],
    );
    counts[table] = res.rows[0].cnt;
  }
  return counts;
}

function assertEqual(actual, expected, label) {
  if (actual !== expected) {
    throw new Error(`Verifikasi gagal untuk ${label}: dapat ${actual}, harapan ${expected}`);
  }
}

function requireRow(row, label) {
  if (!row) {
    throw new Error(`Verifikasi gagal: baris ${label} tidak ditemukan.`);
  }
  return row;
}

async function main() {
  const cmd = process.argv[2] || "check";
  const profileId = getDemoProfileId();

  if (cmd === "check") {
    await withClient(async (client, target) => {
      const res = await client.query("SELECT current_database() AS db, version() AS ver");
      const row = requireRow(res.rows[0], "check database");
      console.log(`OK connected to ${target} (${row.db})`);
      console.log(row.ver.split(",")[0]);
    });
    return;
  }

  if (cmd === "migrate") {
    await withClient(async (client, target) => {
      await applyMigrations(client);
      console.log(`OK migrations complete on ${target}`);
    });
    return;
  }

  if (cmd === "seed") {
    const seedSql = fs.readFileSync(SEED_FILE, "utf8");
    await withClient(async (client, target) => {
      await client.query(seedSql);
      console.log(`OK seed applied on ${target}`);
    });
    return;
  }

  if (cmd === "reset") {
    const resetSql = fs.readFileSync(RESET_FILE, "utf8");
    await withClient(async (client, target) => {
      await client.query(resetSql);
      console.log(`OK demo profile reset on ${target}`);
    });
    return;
  }

  if (cmd === "verify") {
    const seedSql = fs.readFileSync(SEED_FILE, "utf8");
    await withClient(async (client, target) => {
      const countsBefore = await snapshotCounts(client, profileId);
      await client.query(seedSql);
      const countsAfter = await snapshotCounts(client, profileId);
      assertEqual(
        JSON.stringify(countsAfter),
        JSON.stringify(countsBefore),
        "idempotensi re-seed",
      );

      const cashRes = await client.query(
        "SELECT balance_rp::bigint AS bal FROM cash_accounts WHERE id = 'cash_kas_utama' AND profile_id = $1",
        [profileId],
      );
      assertEqual(Number(requireRow(cashRes.rows[0], "cash_kas_utama").bal), 1000000, "saldo kas awal");

      const cashSumRes = await client.query(
        `SELECT COALESCE(SUM(CASE WHEN direction = 'in' THEN amount_rp ELSE -amount_rp END), 0)::bigint AS total
         FROM cash_movements WHERE profile_id = $1 AND cash_account_id = 'cash_kas_utama'`,
        [profileId],
      );
      assertEqual(Number(requireRow(cashSumRes.rows[0], "sum cash_movements").total), 1000000, "sum mutasi kas");

      const ingRes = await client.query(
        `SELECT id, stock_base::numeric AS stock, base_unit_price_rp::numeric AS base_price
         FROM ingredients WHERE profile_id = $1 ORDER BY id ASC`,
        [profileId],
      );
      const byId = new Map(ingRes.rows.map((r) => [r.id, r]));
      const gula = requireRow(byId.get("ing_gula"), "ing_gula");
      assertEqual(Number(gula.stock), 5000, "stok awal gula (g)");
      assertEqual(Number(gula.base_price), 15, "harga dasar gula (Rp/g)");
      const tepung = requireRow(byId.get("ing_tepung_ketan"), "ing_tepung_ketan");
      assertEqual(Number(tepung.stock), 3000, "stok awal tepung ketan (g)");
      assertEqual(Number(tepung.base_price), 22, "harga dasar tepung ketan (Rp/g)");
      const box = requireRow(byId.get("ing_box"), "ing_box");
      assertEqual(Number(box.stock), 100, "stok awal box (pcs)");
      assertEqual(Number(box.base_price), 1500, "harga dasar box (Rp/pcs)");

      const stockSumRes = await client.query(
        "SELECT COALESCE(SUM(qty_delta_base), 0)::numeric AS total FROM stock_movements WHERE profile_id = $1 AND ingredient_id = 'ing_gula'",
        [profileId],
      );
      assertEqual(Number(requireRow(stockSumRes.rows[0], "sum stock_movements").total), 5000, "sum mutasi stok gula (g)");

      const menuRes = await client.query(
        "SELECT selling_price_rp::bigint AS price, packaging_cost_rp::bigint AS pkg FROM menu_items WHERE id = 'menu_mochi_original' AND profile_id = $1",
        [profileId],
      );
      const menu = requireRow(menuRes.rows[0], "menu_mochi_original");
      assertEqual(Number(menu.price), 20000, "harga jual Mochi Original Box");
      assertEqual(Number(menu.pkg), 1500, "biaya kemasan Mochi Original Box");

      const invRes = await client.query(
        "SELECT status, is_historical, total_rp::bigint AS total FROM invoices WHERE id = 'inv_demo_001' AND profile_id = $1",
        [profileId],
      );
      const inv = requireRow(invRes.rows[0], "inv_demo_001");
      assertEqual(inv.status, "unpaid", "status inv_demo_001");
      assertEqual(inv.is_historical, true, "is_historical inv_demo_001");
      assertEqual(Number(inv.total), 40000, "total inv_demo_001");

      console.log(`OK verified ${target}:`, countsAfter);
    });
    return;
  }

  throw new Error(`Perintah tidak dikenal: ${cmd}. Gunakan check|migrate|seed|reset|verify.`);
}

main().catch((err) => {
  console.error(`ERROR: ${err.message}`);
  process.exitCode = 1;
});
