// Input sanitization, unreadable/spam detection, and sliding-window rate limiting
// for the INVOA Agent chat panel. Runs before any parser or network call.
export const MAX_CHAT_LEN = 500;
export const MAX_CHAT_LINES = 4;

// Strip control chars, zero-width chars, and Unicode BiDi overrides (spoofing).
const UNSAFE_CHARS =
  /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f\u200b-\u200f\u202a-\u202e\u2060-\u2069\ufeff]/g;

export function sanitizeChatInput(raw: string): string {
  return String(raw ?? "")
    .replace(UNSAFE_CHARS, "")
    .replace(/\r\n?/g, "\n")
    .trim();
}

export function isGibberish(text: string): boolean {
  const flat = text.replace(/\s+/g, "");
  if (!flat) return true;
  if (/(.)\1{9,}/u.test(flat)) return true;
  if (!/[\p{L}\d]/u.test(flat)) return true;
  if (
    !/^(?:inv|chat|kwt|ars)-\d+$/i.test(flat) &&
    /^[bcdfghjklmnpqrstvwxz]{10,}$/i.test(flat)
  ) {
    return true;
  }
  return false;
}

export function checkChatInput(
  raw: string,
): { ok: true; text: string } | { ok: false; reason: string } {
  const text = sanitizeChatInput(raw);
  if (!text) {
    return {
      ok: false,
      reason: "Tulis pesan dulu, misalnya “cek stok gula” atau “beli gula 10 kg 175rb”.",
    };
  }
  if (text.length > MAX_CHAT_LEN) {
    return {
      ok: false,
      reason: `Pesan terlalu panjang (maksimal ${MAX_CHAT_LEN} karakter). Persingkat jadi satu perintah.`,
    };
  }
  if (text.split("\n").length > MAX_CHAT_LINES) {
    return {
      ok: false,
      reason: "Kirim maksimal satu perintah singkat per pesan.",
    };
  }
  const normalized = text.replace(/[ \t]+/g, " ");
  if (isGibberish(normalized)) {
    return {
      ok: false,
      reason: "Pesan belum terbaca. Coba tulis singkat, misalnya “cek stok gula” atau “INV-103”.",
    };
  }
  return { ok: true, text: normalized };
}

export interface RateLimitConfig {
  maxBurst: number;
  windowMs: number;
  cooldownMs: number;
  dupWindowMs: number;
}

export const DEFAULT_RATE_LIMIT: RateLimitConfig = {
  maxBurst: 6,
  windowMs: 10_000,
  cooldownMs: 450,
  dupWindowMs: 3_000,
};

export function createRateLimiter(config: RateLimitConfig = DEFAULT_RATE_LIMIT) {
  const hits: number[] = [];
  let lastText = "";
  let lastAt = -Infinity;

  return {
    check(
      text: string,
      now = Date.now(),
    ): { ok: true } | { ok: false; waitMs: number; reason: string } {
      while (hits.length && now - hits[0] >= config.windowMs) hits.shift();
      const sinceLast = now - lastAt;
      if (sinceLast < config.cooldownMs) {
        return {
          ok: false,
          waitMs: config.cooldownMs - sinceLast,
          reason: "Tunggu sebentar sebelum mengirim pesan berikutnya.",
        };
      }
      const key = text.toLowerCase();
      if (key === lastText && sinceLast < config.dupWindowMs) {
        return {
          ok: false,
          waitMs: config.dupWindowMs - sinceLast,
          reason: "Pesan yang sama baru saja dikirim. Tunggu sebentar.",
        };
      }
      if (hits.length >= config.maxBurst) {
        const waitMs = config.windowMs - (now - hits[0]);
        return {
          ok: false,
          waitMs,
          reason: `Terlalu cepat. Tunggu ${Math.max(1, Math.ceil(waitMs / 1000))} detik sebelum mengirim lagi.`,
        };
      }
      hits.push(now);
      lastText = key;
      lastAt = now;
      return { ok: true };
    },
    reset() {
      hits.length = 0;
      lastText = "";
      lastAt = -Infinity;
    },
  };
}
