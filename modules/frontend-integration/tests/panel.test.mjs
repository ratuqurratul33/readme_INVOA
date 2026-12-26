import test from "node:test";
import assert from "node:assert/strict";
import { createPanel } from "../src/panel.ts";

const draft = {
  title: "Gula",
  summary: "10 kg",
  amount_rp: 175000,
  steps: [],
  impact: { cash_before_rp: 1000000, cash_after_rp: 825000 },
  id: "d1",
  version: 1,
  status: "awaiting_approval",
  action: "prepare_purchase_draft",
};
function client(overrides = {}) {
  return {
    createDraft: async () => draft,
    reviseDraft: async () => ({ ...draft, version: 2 }),
    cancelDraft: async () => ({ message: "Batal" }),
    approveDraft: async (d) => ({ message: "Tersimpan", draft: { ...d, status: "approved" } }),
    ...overrides,
  };
}

test("only the current draft can be approved, double-click submits once", async () => {
  const changes = [];
  let writes = 0;
  const panel = createPanel(
    client({
      approveDraft: async (d) => {
        writes++;
        return client().approveDraft(d);
      },
    }),
    async (change) => changes.push(change),
  );
  await panel.start("beli gula");
  await panel.onRevise(draft, { quantity: 8 });
  await panel.onApprove(draft);
  assert.equal(writes, 0);
  const latest = panel.read().draft;
  assert.equal(latest.version, 2);
  await Promise.all([panel.onApprove(latest), panel.onApprove(latest)]);
  assert.equal(writes, 1);
  assert.equal(panel.read().kind, "success");
  assert.deepEqual(changes, ["purchase"]);
});

test("cancel and stale versions do not trigger mutations on retry", async () => {
  let writes = 0;
  const panel = createPanel(
    client({
      approveDraft: async () => {
        writes++;
        throw { envelope: { code: "CONFLICT_VERSION" } };
      },
    }),
    async () => assert.fail(),
  );
  await panel.start("beli gula");
  await panel.onApprove(draft);
  assert.equal(panel.read().kind, "expired");
  await panel.onRetry();
  assert.equal(panel.read().kind, "awaiting_approval");
  assert.equal(writes, 1);
  await panel.onCancel(panel.read().draft);
  assert.equal(panel.read().kind, "cancelled");
  await panel.onApprove(draft);
  assert.equal(writes, 1);
});

test("an interrupted approval retries only on explicit action; logout clears the panel", async () => {
  let attempts = 0;
  const panel = createPanel(
    client({
      approveDraft: async (d) => {
        if (++attempts === 1) throw new Error("offline");
        return client().approveDraft(d);
      },
    }),
    async () => {},
  );
  await panel.start("beli gula");
  await panel.onApprove(draft);
  assert.equal(panel.read().kind, "error");
  assert.equal(attempts, 1);
  await panel.onRetry();
  assert.equal(panel.read().kind, "success");
  panel.dispose();
  await panel.onRetry();
  assert.equal(panel.read().kind, "idle");
  assert.equal(attempts, 2);
});

test("invalid approval versions never signal success or refresh the page", async () => {
  let refreshes = 0;
  const panel = createPanel(
    client({
      approveDraft: async (d) => ({
        message: "Tersimpan",
        draft: { ...d, status: "approved", version: 0 },
      }),
    }),
    async () => {
      refreshes++;
    },
  );
  await panel.start("beli gula");
  await panel.onApprove(draft);
  assert.equal(panel.read().kind, "error");
  assert.equal(refreshes, 0);
});

test("a denied session cannot be retried from the panel", async () => {
  let attempts = 0;
  const panel = createPanel(
    client({
      createDraft: async () => {
        attempts++;
        throw { envelope: { code: "UNAUTHENTICATED" } };
      },
    }),
    async () => {},
  );
  await panel.start("beli gula");
  await panel.onRetry();
  assert.equal(attempts, 1);
  assert.equal(panel.read().error.recoverable, false);
});
