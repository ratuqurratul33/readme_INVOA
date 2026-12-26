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
const DEMO_PROFILE_ID = "profile_mochi_hipud_demo";

function loadEnvFile(filePath) {
  if (!fs.existsSync(filePath)) return;
  const content = fs.readFileSync(filePath, "utf8");
  for (const rawLine of content.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    const eqIndex = line.indexOf("=");
    if (eqIndex <= 0) continue;
    const key = line.slice(0, eqIndex).trim();
    const val = line.slice(eqIndex + 1).trim().replace(/^["']|["']$/g, "");
    if (!process.env[key]) {
      process.env[key] = val;
    }
  }
}

function getConnectionConfig() {
  const repoRoot = path.resolve(moduleRoot, "..", "..");
  loadEnvFile(path.join(repoRoot, ".env.local"));
  loadEnvFile(path.join(repoRoot, ".env"));
  loadEnvFile(path.join(moduleRoot, ".env.local"));
  loadEnvFile(path.join(moduleRoot, ".env"));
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
  const parsed = new URL(urlString);
  const sslMode = parsed.searchParams.get("sslmode");
  const isLocalHost =
    parsed.hostname === "localhost" ||
    parsed.hostname === "127.0.0.1" ||
    parsed.hostname === "::1";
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

async function snapshotCounts(client) {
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
      [DEMO_PROFILE_ID],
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

async function main() {
  const cmd = process.argv[2] || "check";

  if (cmd === "check") {
    await withClient(async (client, target) => {
      const res = await client.query("SELECT current_database() AS db, version() AS ver");
      console.log(`OK connected to ${target} (${res.rows[0].db})`);
      console.log(res.rows[0].ver.split(",")[0]);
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
      const countsBefore = await snapshotCounts(client);
      await client.query(seedSql);
      const countsAfter = await snapshotCounts(client);
      assertEqual(
        JSON.stringify(countsAfter),
        JSON.stringify(countsBefore),
        "idempotensi re-seed",
      );

      const cashRes = await client.query(
        "SELECT balance_rp::bigint AS bal FROM cash_accounts WHERE id = 'cash_kas_utama' AND profile_id = $1",
        [DEMO_PROFILE_ID],
      );
      assertEqual(Number(cashRes.rows[0].bal), 1000000, "saldo kas awal");

      const cashSumRes = await client.query(
        `SELECT COALESCE(SUM(CASE WHEN direction = 'in' THEN amount_rp ELSE -amount_rp END), 0)::bigint AS total
         FROM cash_movements WHERE profile_id = $1 AND cash_account_id = 'cash_kas_utama'`,
        [DEMO_PROFILE_ID],
      );
      assertEqual(Number(cashSumRes.rows[0].total), 1000000, "sum mutasi kas");

      const gulaRes = await client.query(
        "SELECT stock_base::numeric AS stock, base_unit_price_rp::numeric AS base_price FROM ingredients WHERE id = 'ing_gula' AND profile_id = $1",
        [DEMO_PROFILE_ID],
      );
      assertEqual(Number(gulaRes.rows[0].stock), 5000, "stok awal gula (g)");
      assertEqual(Number(gulaRes.rows[0].base_price), 15, "harga dasar gula (Rp/g)");

      const stockSumRes = await client.query(
        "SELECT COALESCE(SUM(qty_delta_base), 0)::numeric AS total FROM stock_movements WHERE profile_id = $1 AND ingredient_id = 'ing_gula'",
        [DEMO_PROFILE_ID],
      );
      assertEqual(Number(stockSumRes.rows[0].total), 5000, "sum mutasi stok gula (g)");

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
