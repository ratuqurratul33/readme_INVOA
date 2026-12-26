import pg from "pg";
import { loadRootEnv } from "./env.js";

const { Pool } = pg;

export function getDemoProfileId(): string {
  loadRootEnv();
  return process.env.DEMO_PROFILE_ID || "profile_mochi_hipud_demo";
}

export const DEMO_PROFILE_ID = "profile_mochi_hipud_demo";

export type OcrDraftStatus =
  | "draft"
  | "awaiting_approval"
  | "approved"
  | "cancelled"
  | "expired"
  | "failed";

let poolInstance: pg.Pool | null = null;

function resolveSsl(urlString: string): false | { rejectUnauthorized: true } {
  let parsed: URL;
  try {
    parsed = new URL(urlString);
  } catch {
    throw new Error("Format DATABASE_URL tidak valid.");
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
  return useSsl ? { rejectUnauthorized: true } : false;
}

export function getPool(): pg.Pool {
  if (poolInstance) return poolInstance;
  loadRootEnv();
  // Runtime queries use the pooled DATABASE_URL per Neon pooling best practices.
  const connectionString = process.env.DATABASE_URL;
  if (!connectionString) {
    throw new Error("DATABASE_URL belum diatur. Jalankan `neon deploy` untuk menarik env ke .env.local.");
  }
  if (connectionString.includes("<user>") || connectionString.includes("<endpoint>")) {
    throw new Error("DATABASE_URL masih berisi placeholder. Isi connection string Neon yang valid.");
  }
  poolInstance = new Pool({
    connectionString,
    ssl: resolveSsl(connectionString),
    max: 5,
  });
  poolInstance.on("error", (err) => {
    // Prevent idle disconnects from Neon scale-to-zero from crashing the process.
    console.error("PG_POOL_ERROR:", err.name);
  });
  return poolInstance;
}

export async function closePool(): Promise<void> {
  if (!poolInstance) return;
  await poolInstance.end();
  poolInstance = null;
}

export interface DatabaseHealth {
  connected: boolean;
  database: string;
  serverTime: string;
  branch: string | null;
}

export async function checkDatabaseHealth(): Promise<DatabaseHealth> {
  const res = await getPool().query<{ db: string; now: Date }>(
    "SELECT current_database() AS db, NOW() AS now",
  );
  const row = res.rows[0];
  if (!row) {
    throw new Error("Query health PostgreSQL tidak mengembalikan baris.");
  }
  return {
    connected: true,
    database: row.db,
    serverTime: row.now.toISOString(),
    branch: process.env.NEON_BRANCH ?? null,
  };
}

export interface DemoSummary {
  profile: { id: string; name: string; currency: string };
  cashBalanceRp: number;
  unpaidInvoiceCount: number;
  ingredients: Array<{
    id: string;
    name: string;
    baseUnit: string;
    stockBase: number;
    baseUnitPriceRp: number;
  }>;
  menus: Array<{
    id: string;
    name: string;
    sellingPriceRp: number;
    packagingCostRp: number;
  }>;
}

export async function getDemoSummary(
  profileId: string = getDemoProfileId(),
): Promise<DemoSummary | null> {
  const pool = getPool();
  const profileRes = await pool.query<{ id: string; name: string; currency: string }>(
    "SELECT id, name, currency FROM business_profiles WHERE id = $1",
    [profileId],
  );
  const profile = profileRes.rows[0];
  if (!profile) return null;

  const [cashRes, unpaidRes, ingRes, menuRes] = await Promise.all([
    pool.query<{ balance_rp: string }>(
      "SELECT COALESCE(SUM(balance_rp), 0)::bigint AS balance_rp FROM cash_accounts WHERE profile_id = $1",
      [profileId],
    ),
    pool.query<{ cnt: string }>(
      "SELECT COUNT(*)::int AS cnt FROM invoices WHERE profile_id = $1 AND status = 'unpaid'",
      [profileId],
    ),
    pool.query<{
      id: string;
      name: string;
      base_unit: string;
      stock_base: string;
      base_unit_price_rp: string;
    }>(
      `SELECT id, name, base_unit, stock_base, base_unit_price_rp
       FROM ingredients WHERE profile_id = $1 ORDER BY id ASC`,
      [profileId],
    ),
    pool.query<{
      id: string;
      name: string;
      selling_price_rp: string;
      packaging_cost_rp: string;
    }>(
      `SELECT id, name, selling_price_rp, packaging_cost_rp
       FROM menu_items WHERE profile_id = $1 ORDER BY id ASC`,
      [profileId],
    ),
  ]);

  return {
    profile,
    cashBalanceRp: Number(cashRes.rows[0]?.balance_rp ?? 0),
    unpaidInvoiceCount: Number(unpaidRes.rows[0]?.cnt ?? 0),
    ingredients: ingRes.rows.map((r) => ({
      id: r.id,
      name: r.name,
      baseUnit: r.base_unit,
      stockBase: Number(r.stock_base),
      baseUnitPriceRp: Number(r.base_unit_price_rp),
    })),
    menus: menuRes.rows.map((r) => ({
      id: r.id,
      name: r.name,
      sellingPriceRp: Number(r.selling_price_rp),
      packagingCostRp: Number(r.packaging_cost_rp),
    })),
  };
}

export interface OcrDraftRecord {
  id: string;
  profileId: string;
  objectKey: string;
  status: OcrDraftStatus;
  rawExtraction: Record<string, unknown>;
}

export async function insertOcrDraft(input: {
  id: string;
  profileId: string;
  objectKey: string;
  rawExtraction: Record<string, unknown>;
}): Promise<OcrDraftRecord> {
  const res = await getPool().query<{
    id: string;
    profile_id: string;
    object_key: string;
    status: OcrDraftStatus;
    raw_extraction_json: Record<string, unknown>;
  }>(
    `INSERT INTO ocr_drafts (id, profile_id, object_key, raw_extraction_json, status)
     VALUES ($1, $2, $3, $4::jsonb, 'awaiting_approval')
     RETURNING id, profile_id, object_key, status, raw_extraction_json`,
    [input.id, input.profileId, input.objectKey, JSON.stringify(input.rawExtraction)],
  );
  const row = res.rows[0];
  if (!row) {
    throw new Error("Gagal menyimpan metadata ocr_drafts.");
  }
  return {
    id: row.id,
    profileId: row.profile_id,
    objectKey: row.object_key,
    status: row.status,
    rawExtraction: row.raw_extraction_json,
  };
}

export async function getOcrDraft(
  profileId: string,
  draftId: string,
): Promise<OcrDraftRecord | null> {
  const res = await getPool().query<{
    id: string;
    profile_id: string;
    object_key: string;
    status: OcrDraftStatus;
    raw_extraction_json: Record<string, unknown>;
  }>(
    `SELECT id, profile_id, object_key, status, raw_extraction_json
     FROM ocr_drafts WHERE id = $1 AND profile_id = $2`,
    [draftId, profileId],
  );
  const row = res.rows[0];
  if (!row) return null;
  return {
    id: row.id,
    profileId: row.profile_id,
    objectKey: row.object_key,
    status: row.status,
    rawExtraction: row.raw_extraction_json,
  };
}

export async function deleteOcrDraft(
  profileId: string,
  draftId: string,
): Promise<string | null> {
  const res = await getPool().query<{ object_key: string }>(
    `DELETE FROM ocr_drafts WHERE id = $1 AND profile_id = $2 RETURNING object_key`,
    [draftId, profileId],
  );
  return res.rows[0]?.object_key ?? null;
}
