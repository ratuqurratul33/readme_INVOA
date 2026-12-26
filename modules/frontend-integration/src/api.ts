type Decode<T> = (body: unknown) => T;
export type ApiConfig = {
  baseUrl: string;
  getToken: () => Promise<string | null>;
  fetchImpl?: typeof fetch;
};

const messages = {
  UNAUTHENTICATED: "Sesi berakhir. Silakan masuk kembali.",
  FORBIDDEN_PROFILE: "Anda tidak memiliki akses ke profil ini.",
  CONFLICT_VERSION: "Data berubah. Buat pratinjau baru.",
  DUPLICATE_REQUEST: "Periksa transaksi yang sudah tersimpan.",
  INSUFFICIENT_BALANCE: "Saldo kas tidak cukup.",
  INVALID_INPUT: "Periksa data yang dikirim.",
  INVALID_RESPONSE: "Respons server tidak sesuai. Periksa status transaksi.",
  NETWORK: "Koneksi terputus. Periksa status transaksi sebelum mencoba lagi.",
  RATE_LIMITED: "Tunggu sebentar sebelum mencoba lagi.",
  INTERNAL_ERROR: "Permintaan gagal diproses.",
};

export class ApiFailure extends Error {
  readonly code: keyof typeof messages;
  constructor(code: keyof typeof messages) {
    super(messages[code]);
    this.code = code;
  }
}

async function failure(response: Response) {
  if (response.status === 401) return new ApiFailure("UNAUTHENTICATED");
  if (response.status === 403) return new ApiFailure("FORBIDDEN_PROFILE");
  const body = await response.json().catch(() => null);
  const code = body?.code;
  return new ApiFailure(
    typeof code === "string" && Object.hasOwn(messages, code)
      ? (code as keyof typeof messages)
      : "INTERNAL_ERROR",
  );
}

export function createApi({ baseUrl, getToken, fetchImpl = fetch }: ApiConfig) {
  const base = new URL(baseUrl);
  if (
    base.protocol !== "https:" &&
    !(base.protocol === "http:" && ["localhost", "127.0.0.1", "[::1]"].includes(base.hostname))
  ) {
    throw new ApiFailure("INVALID_INPUT");
  }

  async function request(path: string, init: RequestInit, key?: string) {
    if (!path.startsWith("/") || path.startsWith("//") || path.includes("\\")) {
      throw new ApiFailure("INVALID_INPUT");
    }
    const url = new URL(path, base);
    if (url.origin !== base.origin) throw new ApiFailure("INVALID_INPUT");
    const token = await getToken();
    if (!token?.trim()) throw new ApiFailure("UNAUTHENTICATED");
    const headers = new Headers({ Authorization: `Bearer ${token}` });
    if (typeof init.body === "string") headers.set("Content-Type", "application/json");
    if (key !== undefined) {
      if (!/^[\x21-\x7e]{1,128}$/.test(key)) throw new ApiFailure("INVALID_INPUT");
      headers.set("Idempotency-Key", key);
    }
    let response: Response;
    try {
      response = await fetchImpl(url.href, {
        ...init,
        headers,
        redirect: "error",
        credentials: "omit",
        cache: "no-store",
      });
    } catch (error) {
      if (init.signal?.aborted) throw error;
      throw new ApiFailure("NETWORK");
    }
    if (!response.ok) throw await failure(response);
    return response;
  }

  async function json<T>(path: string, init: RequestInit, decode: Decode<T>, key?: string) {
    const response = await request(path, init, key);
    try {
      return decode(response.status === 204 ? null : await response.json());
    } catch {
      throw new ApiFailure("INVALID_RESPONSE");
    }
  }

  return {
    read<T>(path: string, decode: Decode<T>, signal?: AbortSignal) {
      return json(path, { method: "GET", signal }, decode);
    },
    post<T>(
      path: string,
      payload: FormData | Record<string, unknown>,
      decode: Decode<T>,
      key?: string,
    ) {
      const body = payload instanceof FormData ? payload : JSON.stringify(payload);
      return json(path, { method: "POST", body }, decode, key);
    },
    async confirm<T>(path: string, ref: { id: string; version: number }, decode: Decode<T>) {
      if (!ref.id.trim() || !Number.isSafeInteger(ref.version) || ref.version < 1) {
        throw new ApiFailure("INVALID_INPUT");
      }
      const body = JSON.stringify({ expected_version: ref.version });
      return json(path, { method: "POST", body }, decode, `${ref.id}:v${ref.version}`);
    },
    async pdf(path: string, signal?: AbortSignal) {
      const response = await request(path, { method: "GET", signal });
      const blob = await response.blob();
      if (
        blob.type.split(";")[0] !== "application/pdf" ||
        (await blob.slice(0, 5).text()) !== "%PDF-"
      ) {
        throw new ApiFailure("INVALID_RESPONSE");
      }
      return blob;
    },
  };
}
