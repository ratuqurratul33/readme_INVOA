import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import {
  checkChatInput,
  createRateLimiter,
  sanitizeChatInput,
} from "../web/src/lib/guard.ts";
import { hasPii, redactPii } from "../web/src/lib/pii.ts";
import {
  ALLOWED_TOOLS,
  calcFoodCostMetrics,
  formatRupiah,
  resolveEntity,
} from "../web/src/lib/tools.ts";
import { createAgentClient } from "../web/src/lib/agentClient.ts";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const toolsJson = JSON.parse(
  fs.readFileSync(path.join(root, "contracts/tools.json"), "utf8"),
);
const seed = JSON.parse(
  fs.readFileSync(path.join(root, "contracts/mochi-hipud.seed.json"), "utf8"),
);

test("contracts/tools.json covers all 10 Kanban tools with strict schemas", () => {
  const names = toolsJson.map((t) => t.function.name);
  assert.equal(names.length, ALLOWED_TOOLS.length);
  for (const expected of ALLOWED_TOOLS) {
    assert.ok(names.includes(expected), `missing tool ${expected}`);
  }
  for (const entry of toolsJson) {
    const params = entry.function.parameters;
    assert.equal(params.type, "object");
    assert.equal(params.additionalProperties, false);
    assert.ok(
      Object.keys(params.properties).length > 0,
      `tool ${entry.function.name} must define explicit properties`,
    );
  }
});

test("Mochi Hipud seed matches Kanban 31 Dec acceptance figures", () => {
  assert.equal(seed.profile.cash_balance_rp, 1_000_000);
  const gula = seed.ingredients.find((i) => i.id === "ing_gula");
  assert.equal(gula.stock_base, 5000);
  assert.equal(gula.base_unit_price_rp, 15);
  assert.equal(seed.acceptance_scenario_purchase.expected_on_cancel.cash_balance_rp, 1_000_000);
  assert.equal(seed.acceptance_scenario_purchase.expected_on_confirm_once_or_twice.cash_balance_rp, 825_000);
  assert.equal(seed.acceptance_scenario_purchase.expected_on_confirm_once_or_twice.stock_kg, 15);
});

test("guard sanitizes BiDi spoofing, blocks spam, and enforces rate limit", () => {
  assert.equal(sanitizeChatInput("Rp\u202e000.05\u200b\0"), "Rp000.05");
  assert.equal(checkChatInput("   ").ok, false);
  assert.equal(checkChatInput("a".repeat(501)).ok, false);
  assert.equal(checkChatInput("aaaaaaaaaaaa").ok, false);
  assert.equal(checkChatInput("beli gula 10 kg 175rb").ok, true);
  assert.equal(checkChatInput("INV-103").ok, true);

  const rl = createRateLimiter({
    maxBurst: 2,
    windowMs: 10_000,
    cooldownMs: 400,
    dupWindowMs: 3_000,
  });
  assert.equal(rl.check("cek stok gula", 1000).ok, true);
  assert.equal(rl.check("cek stok gula", 1100).ok, false); // cooldown
  assert.equal(rl.check("cek stok gula", 2000).ok, false); // duplicate
  assert.equal(rl.check("rekap kas", 2000).ok, true);
  assert.equal(rl.check("hpp mochi", 3000).ok, false); // burst cap
  assert.equal(rl.check("hpp mochi", 11_500).ok, true);
});

test("pii redacts sensitive Indonesian PII while preserving currency and invoice IDs", () => {
  assert.equal(hasPii("beli gula 10 kg Rp175.000 untuk INV-103"), false);
  assert.equal(redactPii("kirim ke budi@example.com"), "kirim ke [EMAIL]");
  assert.equal(redactPii("wa 081234567890"), "wa [HP]");
  assert.equal(redactPii("NIK 3201010101010001"), "NIK [NIK]");
  assert.equal(redactPii("transfer BCA 1234567890"), "transfer BCA [REKENING]");
});

test("resolveEntity triggers clarification when matches are ambiguous", () => {
  const items = [
    { id: "ing_gula_pasir", name: "Gula Pasir" },
    { id: "ing_gula_aren", name: "Gula Aren" },
    { id: "ing_tepung", name: "Tepung Ketan" },
  ];
  const ambig = resolveEntity("gula", items);
  assert.equal(ambig.status, "ambiguous");
  assert.equal(ambig.candidates.length, 2);

  const exact = resolveEntity("Gula Pasir", items);
  assert.equal(exact.status, "matched");
  assert.equal(exact.item.id, "ing_gula_pasir");
});

test("calcFoodCostMetrics separates food cost and gross margin", () => {
  // Active Mochi Original: gula 1000g*15 + tepung 1500g*22 = 48.000 / 10 = 4.800 + box 1.500 = 6.300
  const active = calcFoodCostMetrics(6300, 20000);
  assert.equal(active.foodCostPct, 31.5);
  assert.equal(active.grossMarginPct, 68.5);
  assert.equal(formatRupiah(825000), "Rp825.000");
});

test("agentClient sends Idempotency-Key and recovers gracefully on model failure", async () => {
  const seenHeaders = [];
  const fakeFetch = async (url, init) => {
    seenHeaders.push({ url, headers: init.headers, body: init.body });
    if (url.endsWith("/approve")) {
      return new Response(
        JSON.stringify({
          message: "Pembelian tersimpan.",
          draft: { id: "d1", version: 1, status: "approved", impact: { cash_before_rp: 1000000, cash_after_rp: 825000 } },
        }),
        { status: 200, headers: { "Content-Type": "application/json" } },
      );
    }
    throw new Error("provider down");
  };

  const client = createAgentClient({
    baseUrl: "https://api.example.test",
    getToken: async () => "jwt_test",
    fetchImpl: fakeFetch,
  });

  await client.approveDraft({
    id: "d1",
    version: 1,
    status: "awaiting_approval",
    action: "prepare_purchase_draft",
    title: "Beli Gula",
    summary: "10 kg Rp175.000",
    amount_rp: 175000,
    impact: { cash_before_rp: 1000000, cash_after_rp: 825000, requires_separate_hpp_approval: true },
    steps: [],
    payload: {},
  });
  assert.equal(seenHeaders[0].headers["Idempotency-Key"], "d1:v1");
  assert.equal(seenHeaders[0].headers.Authorization, "Bearer jwt_test");

  await assert.rejects(
    () => client.createDraft("beli gula 10 kg"),
    (err) => {
      assert.equal(err.envelope.code, "MODEL_UNAVAILABLE");
      assert.match(err.envelope.message, /manual/i);
      return true;
    },
  );
});
