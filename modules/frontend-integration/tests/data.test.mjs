import test from "node:test";
import assert from "node:assert/strict";
import { createDataStore, affected } from "../src/data.ts";

test("purchase refreshes loaded menus, preserving a successful write if a read fails", async () => {
  let balance = 1000000;
  let offline = false;
  let invoiceReads = 0;
  const store = createDataStore({
    expenses: async () => [],
    cash: async () => {
      if (offline) throw new Error("private server details");
      return balance;
    },
    dashboard: async () => ({ balance }),
    invoices: async () => ++invoiceReads,
  });
  for (const menu of ["expenses", "cash", "dashboard", "invoices"]) await store.load(menu);
  assert.equal(store.read("expenses").status, "empty");
  balance = 825000;
  offline = true;
  await store.refresh("purchase");
  assert.deepEqual(store.read("dashboard").data, { balance });
  assert.equal(store.read("cash").status, "error");
  assert.doesNotMatch(store.read("cash").message, /private/);
  assert.equal(invoiceReads, 1);
  offline = false;
  await store.load("cash");
  assert.equal(store.read("cash").data, 825000);
  assert.deepEqual(affected.purchase, ["expenses", "stock", "hpp", "cash", "dashboard"]);
});

test("later refresh wins and logout discards pending results", async () => {
  const requests = [];
  const store = createDataStore({
    stock: (signal) => new Promise((resolve) => requests.push({ resolve, signal })),
  });
  const first = store.load("stock");
  const second = store.load("stock");
  assert.equal(requests[0].signal.aborted, true);
  requests[1].resolve([15000]);
  await second;
  requests[0].resolve([5000]);
  await first;
  assert.deepEqual(store.read("stock").data, [15000]);
  const pending = store.load("stock");
  store.dispose();
  requests[2].resolve([12000]);
  await pending;
  assert.equal(store.read("stock").status, "idle");
});

test("each business action refreshes its dependents without booking historical revenue", () => {
  assert.deepEqual(affected.csvInvoice, ["invoices", "dashboard"]);
  assert.deepEqual(affected.customer, ["partners", "invoices"]);
  assert.deepEqual(affected.payment, ["invoices", "cash", "dashboard"]);
  assert.deepEqual(affected.campaign, ["campaigns", "invoices", "hpp"]);
});

test("expired sessions show a sign-in instruction rather than a generic retry", async () => {
  const { ApiFailure } = await import("../src/api.ts");
  const store = createDataStore({
    dashboard: async () => {
      throw new ApiFailure("UNAUTHENTICATED");
    },
  });
  await store.load("dashboard");
  assert.match(store.read("dashboard").message, /masuk kembali/);
});
