import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import {
  DEMO_PROFILE_ID,
  checkDatabaseHealth,
  closePool,
  deleteOcrDraft,
  getDemoSummary,
  getOcrDraft,
  insertOcrDraft,
} from "./db.js";
import { REPO_ROOT, loadRootEnv } from "./env.js";
import {
  deleteReceipt,
  downloadReceipt,
  getBucketName,
  getReceiptPresignedUrl,
  uploadReceipt,
} from "./storage.js";

loadRootEnv();

const HOST = process.env.HOST || "127.0.0.1";
const PORT = Number(process.env.PORT || 3001);
const SAMPLE_RECEIPT_PATH = path.join(
  REPO_ROOT,
  "modules",
  "data-hpp",
  "fixtures",
  "receipts",
  "bon-gula-10kg.svg",
);

function sendJson(
  res: http.ServerResponse,
  statusCode: number,
  body: unknown,
): void {
  res.writeHead(statusCode, { "content-type": "application/json; charset=utf-8" });
  res.end(JSON.stringify(body));
}

async function handleRequest(
  req: http.IncomingMessage,
  res: http.ServerResponse,
): Promise<void> {
  const method = req.method || "GET";
  const url = new URL(req.url || "/", `http://${HOST}:${PORT}`);
  const pathname = url.pathname;

  if (method === "GET" && pathname === "/health") {
    const postgres = await checkDatabaseHealth();
    sendJson(res, 200, {
      ok: true,
      postgres,
      objectStorage: {
        bucket: getBucketName(),
        endpointConfigured: Boolean(process.env.AWS_ENDPOINT_URL_S3),
      },
    });
    return;
  }

  if (method === "GET" && pathname === "/api/demo/summary") {
    const summary = await getDemoSummary(DEMO_PROFILE_ID);
    if (!summary) {
      sendJson(res, 404, { error: "DEMO_PROFILE_NOT_SEEDED" });
      return;
    }
    sendJson(res, 200, summary);
    return;
  }

  if (method === "POST" && pathname === "/api/receipts/sample") {
    const bytes = new Uint8Array(fs.readFileSync(SAMPLE_RECEIPT_PATH));
    const draftId = `ocr_e2e_${Date.now()}_${crypto.randomBytes(3).toString("hex")}`;
    const objectKey = `receipts/${draftId}-bon-gula-10kg.svg`;
    // Branch-paired Neon pattern: store object bytes in Object Storage and only object_key in Postgres.
    await uploadReceipt(objectKey, bytes, "image/svg+xml");
    try {
      await insertOcrDraft({
        id: draftId,
        profileId: DEMO_PROFILE_ID,
        objectKey,
        rawExtraction: {
          source: "bon-gula-10kg.svg",
          supplier: "Toko Bahan Jaya",
          item: "Gula Pasir",
          quantity: 10,
          unit: "kg",
          totalPriceRp: 175000,
        },
      });
    } catch (err) {
      await deleteReceipt(objectKey).catch(() => undefined);
      throw err;
    }
    const presignedUrl = await getReceiptPresignedUrl(objectKey, 300);
    sendJson(res, 201, {
      draftId,
      bucket: getBucketName(),
      objectKey,
      sizeBytes: bytes.byteLength,
      presignedUrl,
    });
    return;
  }

  const receiptMatch = pathname.match(/^\/api\/receipts\/([a-zA-Z0-9_-]+)$/);
  if (receiptMatch && receiptMatch[1]) {
    const draftId = receiptMatch[1];

    if (method === "GET") {
      const draft = await getOcrDraft(DEMO_PROFILE_ID, draftId);
      if (!draft) {
        sendJson(res, 404, { error: "NOT_FOUND" });
        return;
      }
      const bytes = await downloadReceipt(draft.objectKey);
      const text = Buffer.from(bytes).toString("utf8");
      const sha256 = crypto.createHash("sha256").update(bytes).digest("hex");
      sendJson(res, 200, {
        draftId: draft.id,
        objectKey: draft.objectKey,
        status: draft.status,
        sizeBytes: bytes.byteLength,
        sha256,
        containsExpectedReceiptText:
          text.includes("Toko Bahan Jaya") && text.includes("Rp175.000"),
      });
      return;
    }

    if (method === "DELETE") {
      const objectKey = await deleteOcrDraft(DEMO_PROFILE_ID, draftId);
      if (!objectKey) {
        sendJson(res, 404, { error: "NOT_FOUND" });
        return;
      }
      await deleteReceipt(objectKey);
      sendJson(res, 200, { deleted: true, draftId, objectKey });
      return;
    }
  }

  sendJson(res, 404, { error: "ROUTE_NOT_FOUND" });
}

const server = http.createServer((req, res) => {
  handleRequest(req, res).catch((err: unknown) => {
    const message = err instanceof Error ? err.message : "Internal error";
    console.error("REQUEST_ERROR:", message);
    sendJson(res, 500, { error: "INTERNAL_ERROR" });
  });
});

server.listen(PORT, HOST, () => {
  console.log(`INVOA server listening on http://${HOST}:${PORT}`);
});

for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.on(signal, () => {
    server.close(() => {
      closePool()
        .catch(() => undefined)
        .finally(() => process.exit(0));
    });
  });
}
