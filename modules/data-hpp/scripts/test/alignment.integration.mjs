import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import test from "node:test";
import pg from "pg";

const MIGRATIONS = [
  "migrations/0001_initial_schema.sql",
  "migrations/0002_confirmation_replay.sql",
  "migrations/0003_clerk_identity.sql",
  "migrations/0004_api_idempotency.sql",
  "migrations/0005_ingredient_version.sql",
  "migrations/0006_invoice_stock.sql",
  "migrations/0007_master_data_alignment.sql",
];

async function withDisposableDb(t, prefix, run) {
  const admin = new URL(process.env.TEST_DB);
  assert.equal(admin.hostname, "127.0.0.1");
  assert.equal(admin.search, "");
  const name = `${prefix}_${randomUUID().replaceAll("-", "")}`;
  const root = new pg.Client({ connectionString: admin.href });
  await root.connect();
  t.after(() => root.end());
  await root.query(`CREATE DATABASE ${name}`);
  const db = new pg.Client({ connectionString: new URL("/" + name, admin).href });
  try {
    await db.connect();
    const apply = async (file) =>
      db.query(await readFile(new URL("../../" + file, import.meta.url), "utf8"));
    await run(db, apply);
  } finally {
    await db.end();
    await root.query(`DROP DATABASE ${name}`);
  }
}

test("migration 0007 enforces tax toggle, cash channel separation, partner email, and normalized catalog uniqueness", async (t) => {
  await withDisposableDb(t, "invoa_align", async (db, apply) => {
    for (const file of MIGRATIONS) await apply(file);
    await apply("seed/0001_mochi_hipud_seed.sql");

    const profile = "profile_mochi_hipud_demo";
    const readProfile = async () =>
      (
        await db.query(
          `SELECT default_tax_enabled, default_tax_rate_pct::text, business_phone, address, invoice_prefix
           FROM business_profiles WHERE id = $1`,
          [profile],
        )
      ).rows[0];

    const initialProfile = await readProfile();
    assert.deepEqual(initialProfile, {
      default_tax_enabled: false,
      default_tax_rate_pct: "11.00",
      business_phone: null,
      address: null,
      invoice_prefix: "INV",
    });

    await db.query(
      "UPDATE business_profiles SET default_tax_enabled = TRUE WHERE id = $1",
      [profile],
    );
    await db.query(
      "UPDATE business_profiles SET default_tax_enabled = FALSE WHERE id = $1",
      [profile],
    );
    const afterToggle = await readProfile();
    assert.equal(afterToggle.default_tax_enabled, false);
    assert.equal(afterToggle.default_tax_rate_pct, "11.00");

    for (const badPrefix of ["", "   ", "INV 1"]) {
      await assert.rejects(
        db.query("UPDATE business_profiles SET invoice_prefix = $2 WHERE id = $1", [
          profile,
          badPrefix,
        ]),
        { code: "23514" },
      );
    }

    await db.query(
      `INSERT INTO cash_accounts (id, profile_id, name, account_type)
       VALUES ('cash_ewallet_test', $1, 'QRIS Toko', 'ewallet')`,
      [profile],
    );
    const defaultMovement = await db.query(
      `INSERT INTO cash_movements (id, profile_id, cash_account_id, direction, amount_rp, source_type, source_id)
       VALUES ('cm_default_ch', $1, 'cash_ewallet_test', 'in', 5000, 'adjustment', 'adj_default')
       RETURNING source_channel`,
      [profile],
    );
    assert.equal(defaultMovement.rows[0].source_channel, "manual");

    const ocrMovement = await db.query(
      `INSERT INTO cash_movements (id, profile_id, cash_account_id, direction, amount_rp, source_type, source_channel, source_id)
       VALUES ('cm_ocr_ch', $1, 'cash_ewallet_test', 'out', 1000, 'purchase', 'ocr', 'pur_ocr')
       RETURNING source_type, source_channel`,
      [profile],
    );
    assert.deepEqual(ocrMovement.rows[0], {
      source_type: "purchase",
      source_channel: "ocr",
    });

    await assert.rejects(
      db.query(
        `INSERT INTO cash_movements (id, profile_id, cash_account_id, direction, amount_rp, source_type, source_channel, source_id)
         VALUES ('cm_bad_ch', $1, 'cash_ewallet_test', 'in', 1000, 'adjustment', 'unknown', 'adj_bad')`,
        [profile],
      ),
      { code: "23514" },
    );

    await db.query(
      "UPDATE partners SET email = 'sari@example.test' WHERE profile_id = $1 AND id = 'partner_cust_sari'",
      [profile],
    );
    for (const badEmail of ["", "   ", "sari test@example.test"]) {
      await assert.rejects(
        db.query(
          "UPDATE partners SET email = $2 WHERE profile_id = $1 AND id = 'partner_cust_sari'",
          [profile, badEmail],
        ),
        { code: "23514" },
      );
    }

    await assert.rejects(
      db.query(
        `INSERT INTO ingredients (id, profile_id, name, category, base_unit, base_unit_price_rp, latest_purchase_price_rp)
         VALUES ('ing_dup_gula', $1, ' gula pasir ', 'Bahan', 'g', 15.0000, 15.0000)`,
        [profile],
      ),
      { code: "23505" },
    );
    await assert.rejects(
      db.query(
        `INSERT INTO menu_items (id, profile_id, name, selling_price_rp)
         VALUES ('menu_dup_mochi', $1, ' mochi original box ', 20000)`,
        [profile],
      ),
      { code: "23505" },
    );

    await db.query(
      `INSERT INTO users (id, email, password_hash, display_name, is_demo)
       VALUES ('user_align_2', 'align2@example.test', 'TEST_ONLY_HASH', 'Second Owner', TRUE)`,
    );
    await db.query(
      `INSERT INTO business_profiles (id, owner_user_id, name)
       VALUES ('profile_align_2', 'user_align_2', 'Second Shop')`,
    );
    await db.query(
      `INSERT INTO ingredients (id, profile_id, name, category, base_unit, base_unit_price_rp, latest_purchase_price_rp)
       VALUES ('ing_other_gula', 'profile_align_2', 'Gula Pasir', 'Bahan', 'g', 15.0000, 15.0000)`,
    );
  });
});

test("migration 0007 upgrades a seeded 0001 database cleanly", async (t) => {
  await withDisposableDb(t, "invoa_align_up", async (db, apply) => {
    await apply(MIGRATIONS[0]);
    await apply("seed/0001_mochi_hipud_seed.sql");
    for (const file of MIGRATIONS.slice(1)) await apply(file);

    const row = (
      await db.query(
        `SELECT bp.default_tax_enabled, bp.default_tax_rate_pct::text, bp.invoice_prefix, cm.source_channel
         FROM business_profiles bp
         JOIN cash_movements cm ON cm.profile_id = bp.id AND cm.id = 'cm_opening_kas_utama'
         WHERE bp.id = 'profile_mochi_hipud_demo'`,
      )
    ).rows[0];

    assert.deepEqual(row, {
      default_tax_enabled: false,
      default_tax_rate_pct: "11.00",
      invoice_prefix: "INV",
      source_channel: "manual",
    });
  });
});
