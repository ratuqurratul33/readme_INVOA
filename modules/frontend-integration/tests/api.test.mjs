import test from "node:test";
import assert from "node:assert/strict";
import { createApi } from "../src/api.ts";

function api(fetchImpl, getToken = async () => "test") {
  return createApi({ baseUrl: "https://example.test/", getToken, fetchImpl });
}
const number = (data) => {
  if (typeof data !== "number") throw new Error("unexpected payload");
  return data;
};

test("reads use the active session and validate the response", async () => {
  let token = null;
  let count = 0;
  const client = api(
    async (url, init) => {
      count++;
      assert.equal(url, "https://example.test/example");
      assert.equal(init.headers.get("Authorization"), "Bearer active");
      assert.equal(init.redirect, "error");
      return Response.json(125);
    },
    async () => token,
  );
  await assert.rejects(client.read("/example", number), { code: "UNAUTHENTICATED" });
  assert.equal(count, 0);
  token = "active";
  assert.equal(await client.read("/example", number), 125);
  await assert.rejects(client.read("//elsewhere.test/x", number), { code: "INVALID_INPUT" });
  assert.equal(count, 1);
  await assert.rejects(api(async () => Response.json("125")).read("/example", number), {
    code: "INVALID_RESPONSE",
  });
});

test("retrying a confirmation uses the same key, never the preview body", async () => {
  const calls = [];
  const client = api(async (_, init) => {
    calls.push([init.headers.get("Idempotency-Key"), JSON.parse(init.body)]);
    if (calls.length === 1) throw new Error("connection lost");
    return Response.json(2);
  });
  const confirm = () =>
    client.confirm("/confirm", { id: "batch1", version: 3, rows: ["private"] }, number);
  await assert.rejects(confirm(), { code: "NETWORK" });
  assert.equal(calls.length, 1);
  assert.equal(await confirm(), 2);
  assert.deepEqual(calls, Array(2).fill(["batch1:v3", { expected_version: 3 }]));
});

test("upload preserves browser multipart boundary, errors are safe, PDF must be a PDF", async () => {
  const form = new FormData();
  form.append("file", new Blob(["sample"]), "data.csv");
  const client = api(async (_, init) => {
    assert.equal(init.body, form);
    assert.equal(init.headers.has("Content-Type"), false);
    return Response.json({ code: "CONFLICT_VERSION", message: "private" }, { status: 409 });
  });
  await assert.rejects(
    client.post("/preview", form, number),
    (err) => err.code === "CONFLICT_VERSION" && !err.message.includes("private"),
  );
  await assert.rejects(api(async () => new Response("login")).pdf("/pdf"), {
    code: "INVALID_RESPONSE",
  });
  const pdf = await api(
    async () => new Response("%PDF-1.7", { headers: { "Content-Type": "application/pdf" } }),
  ).pdf("/pdf");
  assert.equal(pdf.type, "application/pdf");
});
