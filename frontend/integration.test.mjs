import test from "node:test";
import assert from "node:assert/strict";
import { connect } from "./src/data/backend.ts";

import { readFile } from "node:fs/promises";
import { readHpp } from "./src/data/hpp.ts";
import { agent } from "./src/data/agent.ts";
import { loadSnapshot, invoiceStatus } from "./src/data/snapshot.ts";
import { previewCsv, confirmCsv, scan } from "./src/data/imports.ts";
import { createPanel } from "../modules/frontend-integration/src/panel.ts";

test("payment after a lost response reuses the same request and key, even on double click", async () => {
  const calls = [];
  const api = connect({
    baseUrl: "https://example.test",
    getToken: async () => "test",
    fetchImpl: async (url, init) => {
      calls.push([url, init.headers.get("Idempotency-Key"), init.body]);
      if (calls.length === 1) throw Error("lost");
      return Response.json({
        success: true,
        data: { invoice_id: "A/B", status: "LUNAS", receipt_id: "r" },
      });
    },
  });
  const pay = () => api.pay("A/B", "cash", "TUNAI");
  const first = pay();
  await assert.rejects(pay(), { code: "DUPLICATE_REQUEST" });
  await assert.rejects(first, { code: "NETWORK" });
  await pay();
  assert.equal(calls.length, 2);
  assert.equal(calls[0][0], "https://example.test/api/v1/invoices/A%2FB/payment");
  assert.ok(calls[0][1]);
  assert.deepEqual(calls[0], calls[1]);
});
const client = (handler) =>
  connect({ baseUrl: "https://example.test", getToken: async () => "test", fetchImpl: handler });
const ok = (data) => Response.json({ success: true, data });
test("menu details match the Rust HPP contract for active, simulated and discounted prices", async () => {
  const spec = await readFile(
    "../modules/hpp-calculator/contracts/hpp-calculator-contract.md",
    "utf8",
  );
  const report = JSON.parse(spec.split("## 4.")[1].split("```json")[1].split("```")[0]);
  const result = await readHpp(
    client(() => ok(report)),
    report.menu_id,
    new AbortController().signal,
  );
  assert.deepEqual(
    [
      result.active.hppPerPortionRp,
      result.simulated.hppPerPortionRp,
      result.discountedActive.sellingPriceRp,
    ],
    [6300, 6550, 18000],
  );
});
test("a different profile stops business reads", async () => {
  const calls = [];
  const api = client((url) => {
    calls.push(url);
    return ok(
      url.endsWith("/session")
        ? { profile_id: "a" }
        : { id: "b", name: "Other", owner_name: "Owner", currency: "IDR" },
    );
  });
  await assert.rejects(loadSnapshot(api, new AbortController().signal, false), /Profile mismatch/);
  assert.equal(calls.length, 2);
});
test("agent handles the API purchase example and never retries a 403", async () => {
  const spec = await readFile("../docs/requirements/api-requirements.md", "utf8");
  const example = JSON.parse(
    spec
      .split("### Contoh draft Agent")[1]
      .split("Response:")[1]
      .split("```json")[1]
      .split("```")[0],
  );
  let calls = 0;
  const panel = createPanel(
    agent(
      client(() => (++calls === 1 ? Response.json(example) : new Response(null, { status: 403 }))),
    ),
    async () => assert.fail(),
  );
  await panel.start("beli gula");
  assert.equal(panel.read().draft.amount_rp, 175000);
  await panel.onApprove(panel.read().draft);
  assert.equal(panel.read().error.code, "FORBIDDEN_PROFILE");
  await panel.onRetry();
  assert.equal(calls, 2);
});
test("CSV confirms only reviewed server ID and version, excluding customer cells", async () => {
  const fixture = JSON.parse(
    await readFile("../modules/ocr-csv/contracts/ocr-csv-contract.json", "utf8"),
  ).csv_invoice_preview_example;
  // The contract displays one example row from a longer batch.
  fixture.summary = { valid: 1, duplicate: 0, error: 0 };
  let request;
  const api = client((url, init) => {
    if (url.endsWith("/preview")) return ok(fixture);
    request = init;
    return ok({ batch_id: fixture.batch_id, status: "confirmed" });
  });
  const file = new File(["data"], "invoice.csv");
  await assert.rejects(previewCsv(api, file, "invoice", "other"), /profil/);
  const preview = await previewCsv(api, file, "invoice", fixture.profile_id);
  assert.equal(request, undefined);
  await confirmCsv(api, preview);
  assert.deepEqual(JSON.parse(request.body), { batch_id: "batch_inv_01", expected_version: 1 });
  assert.equal(request.headers.get("Idempotency-Key"), "batch_inv_01:v1");
});

test("invoice statuses from the API map to UI actions", () => {
  assert.equal(invoiceStatus.parse("DRAFT"), "draft");
  assert.equal(invoiceStatus.parse("LUNAS"), "paid");
  assert.equal(invoiceStatus.safeParse("UNKNOWN").success, false);
});

test("deterministic 4xx business rejection does not lock subsequent writes", async () => {
  let calls = 0;
  const api = client(async () => {
    calls++;
    if (calls === 1) {
      return Response.json(
        {
          success: false,
          data: null,
          message: "Menu belum punya resep",
          errors: [{ code: "RECIPE_REQUIRED", field: "menu_id", detail: "internal" }],
          request_id: "req_recipe_1",
        },
        { status: 422 },
      );
    }
    return ok({ id: "p_new" });
  });
  await assert.rejects(api.write("invoices", { items: [] }), {
    code: "INVALID_INPUT",
    requestId: "req_recipe_1",
  });
  const saved = await api.write("partners", { name: "Bu Ani", role: "customer" });
  assert.deepEqual(saved, { id: "p_new" });
  assert.equal(calls, 2);
});

test("loadSnapshot accepts role both and deduplicates partners returned by customer and supplier queries", async () => {
  const api = client((url) => {
    const u = new URL(url);
    const key = u.pathname + u.search;
    const responses = {
      "/api/v1/session": { profile_id: "p1" },
      "/api/v1/profile": { id: "p1", name: "Mochi Hipud", owner_name: "Owner", currency: "IDR" },
      "/api/v1/dashboard/summary": {
        total_cash_rp: 1000000,
        received_revenue_rp: 0,
        total_expenses_rp: 0,
      },
      "/api/v1/settings/tax": { tax_enabled: false, tax_pct: 11 },
      "/api/v1/partners?role=customer": [
        {
          id: "p_cust",
          name: "Bu Sari",
          role: "customer",
          phone: "081",
          active: true,
          used_in_transaction: false,
        },
        {
          id: "p_both",
          name: "Toko Serba",
          role: "both",
          phone: "082",
          active: true,
          used_in_transaction: false,
        },
        {
          id: "p_overlap",
          name: "Mitra Gabung",
          role: "customer",
          phone: "083",
          active: true,
          used_in_transaction: false,
        },
      ],
      "/api/v1/partners?role=supplier": [
        {
          id: "p_supp",
          name: "Toko Gula",
          role: "supplier",
          phone: "084",
          active: true,
          used_in_transaction: false,
        },
        {
          id: "p_both",
          name: "Toko Serba",
          role: "both",
          phone: "082",
          active: true,
          used_in_transaction: false,
        },
        {
          id: "p_overlap",
          name: "Mitra Gabung",
          role: "supplier",
          phone: "083",
          active: true,
          used_in_transaction: false,
        },
      ],
      "/api/v1/cash-accounts": [],
      "/api/v1/ingredients": [],
      "/api/v1/menus": [],
      "/api/v1/campaigns": [],
      "/api/v1/invoices": [],
      "/api/v1/expenses": [],
    };
    return ok(responses[key]);
  });

  const snap = await loadSnapshot(api, new AbortController().signal, false);
  assert.equal(snap.partners.length, 4);
  assert.deepEqual(Object.fromEntries(snap.partners.map((p) => [p.id, p.role])), {
    p_cust: "customer",
    p_both: "both",
    p_overlap: "both",
    p_supp: "supplier",
  });
});

test("OCR keeps the scoped receipt and base quantity for manual review without posting a purchase", async () => {
  const fixture = JSON.parse(
    await readFile("../modules/ocr-csv/contracts/ocr-csv-contract.json", "utf8"),
  ).ocr_purchase_preview_example;
  const file = new File(["fixture"], "bon.png", { type: "image/png" });
  const api = client((url) => {
    assert.ok(url.endsWith("/ocr/receipts"));
    return ok(fixture);
  });
  await assert.rejects(scan(api, file, "other"), /profil/);
  const draft = await scan(api, file, fixture.profile_id);
  assert.equal(draft.receipt_number, "TBJ-20261224-01");
  assert.equal(draft.ingredient_id, "ing_gula");
  assert.equal(draft.supplier_id, "partner_supp_jaya");
  assert.equal(draft.quantity_base_scaled, 10000000);
  assert.equal(draft.cash_account_id, "cash_kas_utama");
});

test("a lost purchase does not block invoice payment or lose its retry key", async () => {
  const calls = [];
  const api = client((url, init) => {
    calls.push([url, init.headers.get("Idempotency-Key"), init.body]);
    if (calls.length === 1) throw Error("lost");
    return ok({ id: "saved" });
  });
  const purchase = () => api.write("purchases", { amount_rp: 100000 });
  await assert.rejects(purchase(), { code: "NETWORK" });
  await api.pay("inv1", "cash", "TUNAI");
  await assert.rejects(api.write("purchases", { amount_rp: 200000 }), {
    code: "DUPLICATE_REQUEST",
  });
  await purchase();
  assert.deepEqual(calls[0], calls[2]);
  assert.equal(calls.length, 3);
});

test("insufficient cash shows the required amount and labels the last known balance", async () => {
  const api = client(() =>
    Response.json({ errors: [{ code: "INSUFFICIENT_CASH" }] }, { status: 422 }),
  );
  const { expenseError } = await import("./src/data/backend.ts");
  await assert.rejects(api.write("expenses", { amount_rp: 100000 }), (error) => {
    const message = expenseError(error, 100000, 20000);
    assert.match(message, /100.000/);
    assert.match(message, /20.000/);
    assert.match(message, /80.000/);
    return true;
  });
});

test("invoice filter can reach paid invoices beyond the first API page", async () => {
  const invoice = {
    number: "INV",
    customer_id: "c",
    customer_name: "Sari",
    date: "2026-12-01",
    due_date: "2026-12-10",
    lines: [],
    subtotal_rp: 100,
    discount_total_rp: 0,
    tax_pct: 0,
    tax_rp: 0,
    total_rp: 100,
    is_historical: false,
    created_at: "2026-12-01",
  };
  const api = client((url) => {
    const page = url.endsWith("?page=2") ? 2 : 1;
    return ok({
      items: [{ ...invoice, id: String(page), status: page === 2 ? "LUNAS" : "unpaid" }],
      page,
      total_pages: 2,
    });
  });
  const { readInvoiceSnapshot } = await import("./src/data/snapshot.ts");
  const { readInvoices } = await import("./src/data/snapshot.ts");
  const lastPage = await readInvoices(client(() => ok({
    items: [{ ...invoice, id: "101", status: "LUNAS" }],
    page: 101, limit: 1, total_items: 101, total_pages: 101,
  })), new AbortController().signal, { page: 101, limit: 1, status: "paid" });
  assert.equal(lastPage.items[0].status, "paid");
  const unstable = client(url => {
    const page = url.endsWith("?page=2") ? 2 : 1;
    return ok({
      page, limit: 2, total_items: page === 1 ? 3 : 4, total_pages: 2,
      items: [1, 2].map(n => ({ ...invoice, id: page + "-" + n, status: "unpaid" })),
    });
  });
  await assert.rejects(readInvoiceSnapshot(unstable, new AbortController().signal), {
    code: "INVALID_RESPONSE",
  });
  const rows = await readInvoiceSnapshot(api, new AbortController().signal);
  assert.deepEqual(
    rows.map((i) => i.status),
    ["unpaid", "paid"],
  );
  await assert.rejects(
    readInvoiceSnapshot(
      client(() => ok({ items: [], page: 1, total_pages: 2 })),
      new AbortController().signal,
    ),
  );
});

test("Vercel builds separate synthetic preview, API preview and production", async () => {
  const { checkDeployment } = await import("./deployment.mjs");
  const preview = { VERCEL_ENV: "preview", VITE_APP_ENV: "demo" };
  const live = { VERCEL_ENV: "production", VITE_APP_ENV: "production",
    VITE_API_BASE_URL: "https://api.example.test", VITE_CLERK_PUBLISHABLE_KEY: "pk_live_example" };
  assert.equal(checkDeployment(preview), "demo");
  assert.equal(checkDeployment(live), "production");
  assert.equal(checkDeployment({ ...live, VERCEL_ENV: "preview", VITE_APP_ENV: "preview",
    VITE_CLERK_PUBLISHABLE_KEY: "pk_test_example" }), "preview");
  for (const invalid of [
    {}, { VERCEL_ENV: "preview" }, { ...preview, VERCEL_ENV: "production" },
    { ...preview, VITE_API_BASE_URL: live.VITE_API_BASE_URL },
    { ...live, VITE_CLERK_PUBLISHABLE_KEY: "pk_test_example" },
    { ...live, VITE_DATABASE_URL: "secret" },
    { ...live, VITE_API_BASE_URL: "http://localhost:8080" },
    { ...live, VITE_API_BASE_URL: "https://example.test/api/v1" },
  ]) assert.throws(() => checkDeployment(invalid));
});

test("server invoice query requests one filtered page and accepts zero total pages", async () => {
  const { readInvoices } = await import("./src/data/snapshot.ts");
  const signal = new AbortController().signal;
  const urls = [];
  const api = client(url => {
    urls.push(url);
    return ok({items: [], page: 1, limit: 10, total_items: 0, total_pages: 0});
  });
  const result = await readInvoices(api, signal, { page: 1, limit: 10, status: "paid", q: "A & B" });
  assert.deepEqual(result, {items: [], page: 1, limit: 10, totalItems: 0, totalPages: 0});
  assert.deepEqual(urls, ["https://example.test/api/v1/invoices?page=1&limit=10&status=paid&q=A+%26+B"]);
  await assert.rejects(readInvoices(api, signal, { page: 1, limit: 101 }));
  assert.equal(urls.length, 1);
});

test("dashboard rejects truncated v1 invoice pages instead of showing incomplete totals", async () => {
  const { readInvoiceSnapshot } = await import("./src/data/snapshot.ts");
  const api = client(() => ok({ items: [], page: 1, limit: 10, total_items: 1, total_pages: 1 }));
  await assert.rejects(readInvoiceSnapshot(api, new AbortController().signal), {
    code: "INVALID_RESPONSE",
  });
});

test("a 503 from pending identity cannot discard a payment key after a lost response", async () => {
  const attempts = [];
  const api = client((_url, init) => {
    attempts.push([init.headers.get("Idempotency-Key"), init.body]);
    if (attempts.length === 1) throw Error("lost response");
    if (attempts.length === 2) {
      return Response.json({
        success: false,
        data: null,
        message: "Layanan profil belum tersedia.",
        errors: [{ code: "DATA_UNAVAILABLE" }],
        request_id: "req_identity",
      }, { status: 503 });
    }
    return ok({ id: "receipt" });
  });
  const pay = () => api.pay("inv1", "cash", "TUNAI");
  await assert.rejects(pay(), { code: "NETWORK" });
  await assert.rejects(pay(), { code: "SERVICE_UNAVAILABLE", requestId: "req_identity" });
  assert.equal(attempts.length, 2);
  await assert.rejects(api.pay("inv1", "other", "TUNAI"), { code: "DUPLICATE_REQUEST" });
  await pay();
  assert.deepEqual(attempts, [attempts[0], attempts[0], attempts[0]]);
});

test("VOA keeps HPP read-only and approves only the revised expense version", async () => {
  const requests = [];
  let refreshed = 0;
  const draft = {
    id: "expense-1", version: 1, action: "prepare_expense_draft", status: "awaiting_approval",
    title: "listrik", summary: "Biaya listrik", amount_rp: 50000, steps: [], payload: {},
    impact: { cash_before_rp: 100000, cash_after_rp: 50000, requires_separate_hpp_approval: false },
  };
  const revised = { ...draft, version: 2, amount_rp: 45000, impact: { ...draft.impact, cash_after_rp: 55000 } };
  const replies = [{kind:"answer", answer:"HPP Rp6300"}, {kind:"draft",draft}, revised,
    {draft:{...revised,status:"approved"}, expense_id:"e1"}];
  const panel = createPanel(agent(client((url, init) => {
    requests.push([url, JSON.parse(init.body)]);
    return ok(replies.shift());
  })), async () => { refreshed++; });
  await panel.start("HPP Mochi Original Box");
  assert.equal(panel.read().answer, "HPP Rp6300");
  await panel.start("Catat biaya listrik 50rb");
  await panel.onRevise(panel.read().draft, {amount_rp:45000});
  assert.equal(refreshed, 0);
  assert.equal(panel.read().draft.amount_rp, 45000);
  await panel.onApprove(panel.read().draft);
  assert.equal(panel.read().kind, "success");
  assert.match(panel.read().message, /Biaya tersimpan/);
  assert.equal(refreshed, 1);
  assert.match(requests[3][0], /expense-1\/approve$/);
  assert.deepEqual(requests[3][1], {expected_version:2});
});

test("VOA sends invoice quantity only and refreshes after issue, never on preview", async () => {
  const requests = [];
  const draft = {
    id: "i1", version: 1, action: "prepare_invoice_draft", status: "awaiting_approval",
    title: "Invoice untuk Bu Sari", summary: "Belum dibayar", amount_rp: 40000,
    quantity: 2, unit: "porsi", steps: [], payload: {},
    impact: { cash_before_rp: 100000, cash_after_rp: 100000, requires_separate_hpp_approval: false },
  };
  const revised = { ...draft, version: 2, quantity: 3, amount_rp: 60000 };
  const replies = [{kind:"draft",draft}, revised, {draft:{...revised,status:"approved"}, invoice_id:"id",status:"unpaid"}];
  const changes = [];
  const panel = createPanel(agent(client((url, init) => {
    requests.push(JSON.parse(init.body));
    return ok(replies.shift());
  })), async (change) => { changes.push(change); });
  await panel.start("Buat invoice untuk Bu Sari: 2 x Mochi");
  await panel.onRevise(panel.read().draft, {quantity:3,amount_rp:undefined});
  assert.equal(panel.read().draft.amount_rp, 60000);
  assert.deepEqual(changes, []);
  await panel.onApprove(panel.read().draft);
  assert.match(panel.read().message, /Invoice terbit/);
  assert.deepEqual(changes, ["invoice"]);
  assert.deepEqual(requests.slice(1), [{expected_version:1,patch:{quantity:3}},{expected_version:2}]);
});

test("loadSnapshot accepts ewallet cash accounts, partner address, and cash movements with source_type and normalized source", async () => {
  const api = client((url) => {
    const u = new URL(url);
    const key = u.pathname + u.search;
    const responses = {
      "/api/v1/session": { profile_id: "p1" },
      "/api/v1/profile": { id: "p1", name: "Mochi Hipud", owner_name: "Owner", currency: "IDR" },
      "/api/v1/dashboard/summary": {
        total_cash_rp: 1050000,
        received_revenue_rp: 40000,
        total_expenses_rp: 10000,
      },
      "/api/v1/settings/tax": { tax_enabled: false, tax_pct: 11 },
      "/api/v1/partners?role=customer": [
        {
          id: "p_cust",
          name: "Bu Sari",
          role: "customer",
          phone: "0812",
          email: "sari@example.test",
          address: "Jl. Braga 10",
          active: true,
          used_in_transaction: false,
        },
      ],
      "/api/v1/partners?role=supplier": [],
      "/api/v1/cash-accounts": [
        { id: "c_cash", name: "Kas Utama", type: "cash", balance_rp: 500000, active: true },
        { id: "c_bank", name: "Bank Demo", type: "bank", balance_rp: 300000, active: true },
        { id: "c_ewallet", name: "QRIS Toko", type: "ewallet", balance_rp: 250000, active: true },
      ],
      "/api/v1/cash-accounts/c_cash/movements": [
        {
          id: "m1",
          account_id: "c_cash",
          direction: "in",
          amount_rp: 500000,
          label: "Saldo awal",
          source_type: "opening_balance",
          source: "seed",
          ref_id: "c_cash",
          created_at: "2026-12-01T00:00:00Z",
        },
      ],
      "/api/v1/cash-accounts/c_bank/movements": [
        {
          id: "m2",
          account_id: "c_bank",
          direction: "in",
          amount_rp: 40000,
          label: "Bayar INV",
          source_type: "payment",
          source: "MANUAL",
          ref_id: "inv_1",
          created_at: "2026-12-02T00:00:00Z",
        },
      ],
      "/api/v1/cash-accounts/c_ewallet/movements": [
        {
          id: "m3",
          account_id: "c_ewallet",
          direction: "out",
          amount_rp: 10000,
          label: "Beli gula",
          source_type: "purchase",
          source: "ocr",
          ref_id: "pur_1",
          created_at: "2026-12-03T00:00:00Z",
        },
      ],
      "/api/v1/ingredients": [],
      "/api/v1/menus": [],
      "/api/v1/campaigns": [],
      "/api/v1/invoices": [],
      "/api/v1/expenses": [],
    };
    return ok(responses[key]);
  });

  const snap = await loadSnapshot(api, new AbortController().signal, false);
  assert.deepEqual(
    snap.cashAccounts.map((a) => a.type),
    ["cash", "bank", "ewallet"],
  );
  assert.equal(snap.partners[0].address, "Jl. Braga 10");
  assert.deepEqual(
    snap.cashMovements.map((m) => ({
      id: m.id,
      sourceType: m.sourceType,
      source: m.source,
    })),
    [
      { id: "m1", sourceType: "opening_balance", source: "MANUAL" },
      { id: "m2", sourceType: "payment", source: "MANUAL" },
      { id: "m3", sourceType: "purchase", source: "OCR" },
    ],
  );
});

test("partnerPayload strips unsupported UI fields for strict backend validation and paymentMethodForAccount maps ewallet", async () => {
  const { partnerPayload, paymentMethodForAccount } = await import("./src/data/snapshot.ts");
  assert.deepEqual(
    partnerPayload({
      code: "MTR-01",
      role: "customer",
      name: "Bu Sari",
      phone: "0812",
      email: "sari@example.test",
      city: "Bandung",
      address: "Jl. Braga 10",
      note: "Langganan",
      bankName: "BCA",
      bankAccountNo: "123",
      bankAccountHolder: "Sari",
      businessType: "UMKM",
      taxId: "01.234",
      billingAddress: "Jl. Asia Afrika",
      picName: "Rina",
      picRole: "Admin",
      picPhone: "0813",
      picEmail: "rina@example.test",
      paymentTerm: "Net 7",
      preferredMethod: "QRIS",
    }),
    {
      name: "Bu Sari",
      role: "customer",
      phone: "0812",
      address: "Jl. Braga 10",
      note: "Langganan",
    },
  );
  assert.deepEqual(
    partnerPayload({
      name: "Bu Dini",
      role: "supplier",
      phone: "0819",
      address: undefined,
      note: undefined,
    }),
    {
      name: "Bu Dini",
      role: "supplier",
      phone: "0819",
    },
  );
  assert.equal(paymentMethodForAccount("cash"), "TUNAI");
  assert.equal(paymentMethodForAccount("bank"), "TRANSFER");
  assert.equal(paymentMethodForAccount("ewallet"), "EWALLET");
  assert.equal(paymentMethodForAccount(undefined), "TUNAI");
});
