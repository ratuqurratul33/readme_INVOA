import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
export const REPO_ROOT = path.resolve(__dirname, "..");

let loaded = false;

function stripPairedQuotes(value: string): string {
  if (
    value.length >= 2 &&
    ((value.startsWith('"') && value.endsWith('"')) ||
      (value.startsWith("'") && value.endsWith("'")))
  ) {
    return value.slice(1, -1);
  }
  return value;
}

function parseAndInject(filePath: string): void {
  if (!fs.existsSync(filePath)) return;
  const content = fs.readFileSync(filePath, "utf8");
  for (const rawLine of content.split(/\r?\n/)) {
    const line = rawLine.trim();
    if (!line || line.startsWith("#")) continue;
    const eqIndex = line.indexOf("=");
    if (eqIndex <= 0) continue;
    const key = line.slice(0, eqIndex).trim();
    const val = stripPairedQuotes(line.slice(eqIndex + 1).trim());
    if (process.env[key] === undefined) {
      process.env[key] = val;
    }
  }
}

export function loadRootEnv(): void {
  if (loaded) return;
  // .env.local wins over .env, matching `neon deploy` and Next.js/Node conventions.
  parseAndInject(path.join(REPO_ROOT, ".env.local"));
  parseAndInject(path.join(REPO_ROOT, ".env"));
  loaded = true;
}
