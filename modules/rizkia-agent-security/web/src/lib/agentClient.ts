import type { ApiErrorEnvelope, DraftPlan } from "../types";

export interface AgentClientConfig {
  baseUrl: string;
  getToken: () => Promise<string | null>;
  fetchImpl?: typeof fetch;
}

export class AgentApiError extends Error {
  readonly envelope: ApiErrorEnvelope;

  constructor(envelope: ApiErrorEnvelope) {
    super(envelope.message);
    this.name = "AgentApiError";
    this.envelope = envelope;
  }
}

const FALLBACK_MODEL_ERROR: ApiErrorEnvelope = {
  code: "MODEL_UNAVAILABLE",
  message: "Layanan AI sedang tidak tersedia. Formulir manual tetap dapat digunakan.",
  recoverable: true,
  hint: "Coba lagi sebentar lagi atau masukkan data langsung lewat form manual.",
};

function makeIdempotencyKey(draftId: string, version: number): string {
  return `${draftId}:v${version}`;
}

export function createAgentClient(config: AgentClientConfig) {
  const doFetch = config.fetchImpl ?? fetch;

  async function request<T>(
    path: string,
    init: RequestInit & { idempotencyKey?: string },
  ): Promise<T> {
    const token = await config.getToken();
    if (!token) {
      throw new AgentApiError({
        code: "UNAUTHENTICATED",
        message: "Sesi berakhir. Silakan masuk kembali.",
        recoverable: true,
      });
    }
    const headers: Record<string, string> = {
      "Content-Type": "application/json",
      Authorization: `Bearer ${token}`,
    };
    if (init.idempotencyKey) {
      headers["Idempotency-Key"] = init.idempotencyKey;
    }

    let res: Response;
    try {
      res = await doFetch(`${config.baseUrl.replace(/\/$/, "")}${path}`, {
        ...init,
        headers: { ...headers, ...(init.headers as Record<string, string> | undefined) },
      });
    } catch {
      throw new AgentApiError(FALLBACK_MODEL_ERROR);
    }

    if (!res.ok) {
      try {
        const body = (await res.json()) as Partial<ApiErrorEnvelope>;
        throw new AgentApiError({
          code: body.code ?? (res.status === 401 ? "UNAUTHENTICATED" : "INTERNAL_ERROR"),
          message:
            body.message ??
            (res.status >= 500
              ? FALLBACK_MODEL_ERROR.message
              : "Permintaan tidak dapat diproses."),
          recoverable: body.recoverable ?? res.status < 500,
          hint: body.hint,
        });
      } catch (err) {
        if (err instanceof AgentApiError) throw err;
        throw new AgentApiError(FALLBACK_MODEL_ERROR);
      }
    }
    return (await res.json()) as T;
  }

  return {
    createDraft(prompt: string) {
      return request<DraftPlan>("/api/agent/drafts", {
        method: "POST",
        body: JSON.stringify({ prompt }),
      });
    },

    reviseDraft(draftId: string, version: number, patch: Record<string, unknown>) {
      return request<DraftPlan>(`/api/agent/drafts/${encodeURIComponent(draftId)}/revise`, {
        method: "POST",
        body: JSON.stringify({ expected_version: version, patch }),
      });
    },

    approveDraft(draft: DraftPlan) {
      return request<{ message: string; draft: DraftPlan }>(
        `/api/agent/drafts/${encodeURIComponent(draft.id)}/approve`,
        {
          method: "POST",
          idempotencyKey: makeIdempotencyKey(draft.id, draft.version),
          body: JSON.stringify({ expected_version: draft.version }),
        },
      );
    },

    cancelDraft(draft: DraftPlan) {
      return request<{ message: string }>(
        `/api/agent/drafts/${encodeURIComponent(draft.id)}/cancel`,
        {
          method: "POST",
          body: JSON.stringify({ expected_version: draft.version }),
        },
      );
    },
  };
}
