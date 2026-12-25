// UU PDP No. 27/2022 PII redaction before sending logs or optional cloud prompts.
// Preserves normal currency (Rp175.000, 50rb) and invoice/receipt IDs (INV-103, KWT-42).
const EMAIL_RE = /[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}/gi;
const NPWP_RE = /\b\d{2}\.\d{3}\.\d{3}\.\d-\d{3}\.\d{3}\b/g;
const NIK_RE = /\b\d{16}\b/g;
const PHONE_RE = /(?:\+62|62|0)[\s-]?8\d[\d\s-]{6,13}\d\b/g;
const NON_ACCOUNT_CTX_RE =
  /\b(?:resi|jne|j&t|jnt|sicepat|anteraja|pos|tiki|sku|barcode|ean|upc|kode\s+barang)\b[^.\n]{0,20}$/i;
const ACCOUNT_CTX_BEFORE_RE =
  /\b(?:rek(?:ening)?|no\.?\s*rek|norek|bca|bri|bni|mandiri|bsi|cimb|permata|danamon|seabank|jago|jenius|tf|transfer|virtual\s*account|va)\b[^.\n]{0,20}$/i;
const ACCOUNT_CTX_AFTER_RE =
  /^[^.\n]{0,16}\b(?:bca|bri|bni|mandiri|bsi|cimb|permata|danamon|seabank|jago|jenius)\b/i;
const CANDIDATE_NUM_RE = /\b\d[\d\s-]{8,19}\d\b/g;

function maskBankAccounts(text: string): string {
  return text.replace(CANDIDATE_NUM_RE, (match, offset: number, full: string) => {
    const digits = match.replace(/[\s-]/g, "");
    if (digits.length < 10 || digits.length > 15) return match;
    const before = full.slice(Math.max(0, offset - 32), offset);
    const after = full.slice(offset + match.length, offset + match.length + 24);
    if (NON_ACCOUNT_CTX_RE.test(before)) return match;
    if (ACCOUNT_CTX_BEFORE_RE.test(before) || ACCOUNT_CTX_AFTER_RE.test(after)) {
      return "[REKENING]";
    }
    return match;
  });
}

export function redactPii(raw: string): string {
  const masked = String(raw ?? "")
    .replace(EMAIL_RE, "[EMAIL]")
    .replace(NPWP_RE, "[NPWP]")
    .replace(NIK_RE, "[NIK]")
    .replace(PHONE_RE, "[HP]");
  return maskBankAccounts(masked);
}

export function hasPii(raw: string): boolean {
  const s = String(raw ?? "");
  return redactPii(s) !== s;
}
