import test from "node:test";
import assert from "node:assert/strict";
import { buildCsvPreview, parseRupiahCell } from "../web/src/lib/csvMapper.ts";

test("parseRupiahCell accepts valid Rupiah formats and rejects malformed values", () => {
  assert.equal(parseRupiahCell("Rp175.000"), 175000);
  assert.equal(parseRupiahCell("15000"), 15000);
  assert.equal(parseRupiahCell("Rp 20.000,00"), 20000);
  assert.ok(Number.isNaN(parseRupiahCell("-5000")));
  assert.ok(Number.isNaN(parseRupiahCell("abc")));
});

test("buildCsvPreview handles all 5 Kanban datasets with duplicate and error detection", async () => {
  const customer = await buildCsvPreview(
    "nama pelanggan;no hp\nBu Sari;081200000001\nBu Sari;081200000001\n;081200000002",
    "customer",
  );
  assert.equal(customer.mappingSource, "local_fallback");
  assert.deepEqual(customer.summary, { valid: 1, duplicate: 1, error: 1 });

  const material = await buildCsvPreview(
    "nama bahan;category;unit;stok awal;harga satuan;tgl\nGula Pasir;Bahan;g;5000;15;2026-12-25",
    "material",
  );
  assert.deepEqual(material.summary, { valid: 1, duplicate: 0, error: 0 });

  const recipe = await buildCsvPreview(
    "nama menu;hasil batch;selling price;nama bahan;qty;unit\nMochi Original;10;20000;Gula Pasir;1000;g",
    "recipe",
  );
  assert.deepEqual(recipe.summary, { valid: 1, duplicate: 0, error: 0 });

  const invoice = await buildCsvPreview(
    "no invoice;customer;tgl;produk;qty;price;nominal;status pembayaran\nINV-01;Bu Sari;2026-12-25;Mochi Original;2;20000;40000;Lunas\nINV-01;Bu Sari;2026-12-25;Mochi Original;2;20000;40000;Lunas",
    "invoice",
  );
  assert.deepEqual(invoice.summary, { valid: 1, duplicate: 1, error: 0 });

  const expense = await buildCsvPreview(
    "pengeluaran;tgl;nominal;sumber kas\nListrik;2026-12-25;50000;Kas utama\nGas;2026-12-25;salah;Kas utama",
    "expense",
  );
  assert.deepEqual(expense.summary, { valid: 1, duplicate: 0, error: 1 });
});

test("buildCsvPreview uses AI mapper when available and falls back safely on failure", async () => {
  const csv = "col_a;col_b\nKak Dini;081200000009";
  const withAi = await buildCsvPreview(csv, "customer", {
    aiSuggester: async () => ({ Pelanggan: 0, Telepon: 1 }),
  });
  assert.equal(withAi.mappingSource, "ai");
  assert.equal(withAi.summary.valid, 1);
  assert.equal(withAi.rows[0].values.Pelanggan, "Kak Dini");

  const withFallback = await buildCsvPreview(
    "Pelanggan;Telepon\nKak Dini;081200000009",
    "customer",
    {
      aiSuggester: async () => {
        throw new Error("AI timeout");
      },
    },
  );
  assert.equal(withFallback.mappingSource, "local_fallback");
  assert.equal(withFallback.summary.valid, 1);
});
