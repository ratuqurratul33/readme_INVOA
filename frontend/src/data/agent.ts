import { ApiFailure } from "../../../modules/frontend-integration/src/api.ts";
import type { AgentDraftResponse, DraftPlan } from "../integrations/agent-security/types";
import { data, segment, type Backend } from "./backend.ts";
import { z } from "zod";

const compact = z.object({
  draft_id: z.string(),
  version: z.int().positive(),
  status: z.literal("PENDING_APPROVAL"),
  action: z.literal("PURCHASE"),
  requires_confirmation: z.literal(true),
  summary: z.object({
    ingredient: z.string(),
    quantity: z.number().positive(),
    total_rp: z.int().positive(),
    cash_before_rp: z.int(),
    cash_after_rp: z.int(),
  }),
});

function unwrap(body: unknown) {
  return body && typeof body === "object" && "success" in body ? data(body) : body;
}
function plan(value: unknown): DraftPlan {
  if (value && typeof value === "object" && "draft_id" in value) {
    const d = compact.parse(value);
    return {
      id: d.draft_id,
      version: d.version,
      status: "awaiting_approval",
      action: "prepare_purchase_draft",
      title: "Pembelian " + d.summary.ingredient,
      summary: "Jumlah " + d.summary.quantity,
      quantity: d.summary.quantity,
      amount_rp: d.summary.total_rp,
      impact: {
        cash_before_rp: d.summary.cash_before_rp,
        cash_after_rp: d.summary.cash_after_rp,
        requires_separate_hpp_approval: true,
      },
      steps: [],
      payload: {},
    };
  }
  // createPanel validates all fields used by the approval UI.
  return value as DraftPlan;
}
export function agent(api: Backend) {
  const root = "/api/agent/drafts";
  async function send<T>(
    path: string,
    body: Record<string, unknown>,
    decode: (value: unknown) => T,
    key: string,
  ) {
    try {
      return await api.http.post(root + path, body, (b) => decode(unwrap(b)), key);
    } catch (error) {
      const code = error instanceof ApiFailure ? error.code : "INTERNAL_ERROR";
      throw {
        envelope: { code, recoverable: !["UNAUTHENTICATED", "FORBIDDEN_PROFILE"].includes(code) },
      };
    }
  }
  return {
    createDraft: (prompt: string) =>
      send(
        "",
        { prompt, source: "AI" },
        (value): AgentDraftResponse => {
          if (value && typeof value === "object" && "kind" in value)
            return value as AgentDraftResponse;
          return { kind: "draft", draft: plan(value) };
        },
        crypto.randomUUID(),
      ),
    reviseDraft: (id: string, version: number, patch: Record<string, unknown>) =>
      send(
        "/" + segment(id) + "/revise",
        { expected_version: version, patch },
        plan,
        crypto.randomUUID(),
      ),
    approveDraft: (d: DraftPlan) =>
      send(
        "/" + segment(d.id) + "/approve",
        { expected_version: d.version },
        (v) => {
          const result = z.object({ draft: z.unknown() }).parse(v);
          const message = d.action === "prepare_invoice_draft"
            ? "Invoice terbit. Stok berkurang, kas belum berubah."
            : d.action === "prepare_expense_draft"
              ? "Biaya tersimpan. Saldo kas sudah diperbarui."
              : "Transaksi tersimpan.";
          return { draft: plan(result.draft), message };
        },
        d.id + ":v" + d.version,
      ),
    cancelDraft: (d: DraftPlan) =>
      send(
        "/" + segment(d.id) + "/cancel",
        { expected_version: d.version },
        () => ({ message: "Draf dibatalkan." }),
        "cancel:" + d.id + ":v" + d.version,
      ),
  };
}
