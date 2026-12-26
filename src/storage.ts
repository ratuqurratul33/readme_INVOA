import { Files } from "files-sdk";
import { neon } from "files-sdk/neon";
import { loadRootEnv } from "./env.js";

const DEFAULT_BUCKET = "uploads";
const REQUIRED_ENV_KEYS = [
  "AWS_ENDPOINT_URL_S3",
  "AWS_ACCESS_KEY_ID",
  "AWS_SECRET_ACCESS_KEY",
] as const;

let filesInstance: Files | null = null;

export function getBucketName(): string {
  loadRootEnv();
  return process.env.NEON_STORAGE_BUCKET || DEFAULT_BUCKET;
}

function assertStorageEnv(): void {
  const missing = REQUIRED_ENV_KEYS.filter((key) => !process.env[key]);
  if (missing.length > 0) {
    throw new Error(
      `Env Object Storage belum lengkap: ${missing.join(", ")}. Jalankan \`neon deploy\` untuk menarik env ke .env.local.`,
    );
  }
}

function getFiles(): Files {
  if (filesInstance) return filesInstance;
  loadRootEnv();
  assertStorageEnv();
  filesInstance = new Files({
    adapter: neon({ bucket: getBucketName() }),
  });
  return filesInstance;
}

export async function uploadReceipt(
  key: string,
  body: Uint8Array,
  contentType: string,
): Promise<{ key: string; sizeBytes: number }> {
  await getFiles().upload(key, body, { contentType });
  return { key, sizeBytes: body.byteLength };
}

export async function downloadReceipt(key: string): Promise<Uint8Array> {
  const file = await getFiles().download(key);
  return new Uint8Array(await file.arrayBuffer());
}

export async function getReceiptPresignedUrl(
  key: string,
  expiresInSeconds: number = 300,
): Promise<string> {
  return getFiles().url(key, { expiresIn: expiresInSeconds });
}

export async function deleteReceipt(key: string): Promise<void> {
  await getFiles().delete(key);
}
