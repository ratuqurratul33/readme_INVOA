import crypto from "node:crypto";
import fs from "node:fs/promises";
import http from "node:http";
import path from "node:path";
import {
  checkDatabaseHealth,
  closePool,
  deleteOcrDraft,
  getDemoProfileId,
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

// Local verification harness for Neon Postgres + Object Storage wiring.
// Production business APIs live in the Rust backend behind session auth (SRS v1.3 Section 2.2).
loadRootEnv();

const LOOPBACK_HOSTS = new Set(["127.0.0.1", "localhost", "::1"]);
const HOST = process.env.HOST || "127.0.0.1";
if (!LOOPBACK_HOSTS.has(HOST)) {
  throw new Error(
    "Verification harness only binds to loopback hosts (127.0.0.1, localhost, ::1).",
  );
}

const parsedPort = Number(process.env.PORT ?? "3001");
if (!Number.isInteger(parsedPort) || parsedPort < 0 || parsedPort > 65535) {
  throw new Error("PORT harus berupa bilangan bulat antara 0 dan 65535.");
}
const PORT = parsedPort;
const PROFILE_ID = getDemoProfileId();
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
  res.writeHead(statusCode, {
    "content-type": "application/json; charset=utf-8",
    "x-content-type-options": "nosniff",
    "cache-control": "no-store",
  });
  res.end(JSON.stringify(body));
}

async function handleRequest(
  req: http.IncomingMessage,
  res: http.ServerResponse,
  traceId: string,
): Promise<void> {
  const method = req.method || "GET";
  let url: URL;
  try {
    url = new URL(req.url || "/", `http://${HOST}:${PORT}`);
  } catch {
    sendJson(res, 400, { error: "INVALID_URL", traceId });
    return;
  }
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
    const summary = await getDemoSummary(PROFILE_ID);
    if (!summary) {
      sendJson(res, 404, { error: "DEMO_PROFILE_NOT_SEEDED", traceId });
      return;
    }
    sendJson(res, 200, summary);
    return;
  }

  if (method === "POST" && pathname === "/api/receipts/sample") {
    const bytes = new Uint8Array(await fs.readFile(SAMPLE_RECEIPT_PATH));
    const draftId = `ocr_e2e_${Date.now()}_${crypto.randomBytes(3).toString("hex")}`;
    const objectKey = `receipts/${draftId}-bon-gula-10kg.svg`;
    // Branch-paired Neon pattern: store object bytes in Object Storage and only object_key in Postgres.
    await uploadReceipt(objectKey, bytes, "image/svg+xml");
    try {
      await insertOcrDraft({
        id: draftId,
        profileId: PROFILE_ID,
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
      const draft = await getOcrDraft(PROFILE_ID, draftId);
      if (!draft) {
        sendJson(res, 404, { error: "NOT_FOUND", traceId });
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
      // Delete object first so a transient storage failure never orphans a blob after dropping the DB pointer.
      const draft = await getOcrDraft(PROFILE_ID, draftId);
      if (!draft) {
        sendJson(res, 404, { error: "NOT_FOUND", traceId });
        return;
      }
      await deleteReceipt(draft.objectKey);
      await deleteOcrDraft(PROFILE_ID, draftId);
      sendJson(res, 200, { deleted: true, draftId, objectKey: draft.objectKey });
      return;
    }
  }

  sendJson(res, 404, { error: "ROUTE_NOT_FOUND", traceId });
}

const server = http.createServer((req, res) => {
  const traceId = crypto.randomUUID();
  handleRequest(req, res, traceId).catch((err: unknown) => {
    const errType = err instanceof Error ? err.name : "UnknownError";
    console.error(`REQUEST_ERROR traceId=${traceId} type=${errType}`);
    if (res.headersSent || res.writableEnded) {
      res.end();
      return;
    }
    sendJson(res, 500, { error: "INTERNAL_ERROR", traceId });
  });
});

server.on("error", (err) => {
  console.error("SERVER_ERROR:", err.name, err.message);
  process.exitCode = 1;
});

server.listen(PORT, HOST, () => {
  console.log(`INVOA verification server listening on http://${HOST}:${PORT}`);
});

let shuttingDown = false;
function shutdown(): void {
  if (shuttingDown) return;
  shuttingDown = true;
  server.close(() => {
    closePool()
      .catch(() => undefined)
      .finally(() => process.exit(0));
  });
  server.closeIdleConnections?.();
}

for (const signal of ["SIGINT", "SIGTERM"] as const) {
  process.on(signal, shutdown);
}
