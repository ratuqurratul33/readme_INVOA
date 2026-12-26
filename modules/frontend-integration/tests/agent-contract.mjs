// Run separately against the actual checkout of PR #17. No live API required.
import test from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { createPanel } from "../src/panel.ts";
import { createDataStore } from "../src/data.ts";

const root = process.env.AGENT_MODULE || "../agent-security";
const source = resolve(root, "web/src/lib/agentClient.ts");
const { createAgentClient } = await import(pathToFileURL(source));
const spec = await readFile(resolve(root, "contracts/api-contract.md"), "utf8");
const sample = spec.split("Response `200 OK`")[1].split("```json")[1].split("```")[0];
const draft = JSON.parse(sample);

test("PR #17 client sends the reviewed version and refreshes #9 only on approval", async () => {
  let cash = 1000000;
  const store = createDataStore({ cash: async () => cash });
  await store.load("cash");
  const calls = [];
  const client = createAgentClient({
    baseUrl: "https://example.test",
    getToken: async () => "test",
    fetchImpl: async (url, init) => {
      calls.push([
        new URL(url).pathname,
        init.method,
        init.headers.Authorization,
        init.headers["Idempotency-Key"],
        JSON.parse(init.body),
      ]);
      if (calls.length === 1) return Response.json(draft);
      cash = 825000;
      return Response.json({ message: "Tersimpan", draft: { ...draft, status: "approved" } });
    },
  });
  const panel = createPanel(client, store.refresh);
  await panel.start("beli gula");
  assert.equal(store.read("cash").data, 1000000);
  await panel.onApprove(panel.read().draft);
  assert.equal(panel.read().kind, "success");
  assert.equal(store.read("cash").data, 825000);
  assert.deepEqual(calls, [
    ["/api/agent/drafts", "POST", "Bearer test", undefined, { prompt: "beli gula" }],
    [
      "/api/agent/drafts/draft_01/approve",
      "POST",
      "Bearer test",
      "draft_01:v1",
      { expected_version: 1 },
    ],
  ]);
});
