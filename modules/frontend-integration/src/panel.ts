import type { Change } from "./data.ts";

const actions = {
  prepare_purchase_draft: "purchase",
  prepare_expense_draft: "expense",
  prepare_invoice_draft: "invoice",
  prepare_cash_sale_draft: "cashSale",
} as const satisfies Record<string, Change>;

type Draft = {
  id: string;
  version: number;
  status: string;
  action: keyof typeof actions;
  impact: { cash_before_rp: number; cash_after_rp: number };
  steps: { label: string }[];
  title: string;
  summary: string;
  amount_rp: number;
};
type Patch = { quantity?: number; amount_rp?: number; note?: string };

// Structural subset of PR #17 so the host can supply createAgentClient directly.
type Client<D extends Draft> = {
  createDraft(prompt: string): Promise<D>;
  reviseDraft(id: string, version: number, patch: Patch): Promise<D>;
  approveDraft(draft: D): Promise<{ message: string; draft: D }>;
  cancelDraft(draft: D): Promise<{ message: string }>;
};
type State<D> =
  | { kind: "idle" }
  | { kind: "loading"; label: string }
  | { kind: "awaiting_approval" | "saving"; draft: D }
  | { kind: "success" | "expired"; message: string; draft: D }
  | { kind: "cancelled"; message: string }
  | {
      kind: "error";
      error: { code: "INTERNAL_ERROR" | "UNAUTHENTICATED"; message: string; recoverable: boolean };
    };

// The PR #17 client casts remote JSON to DraftPlan. Check what ApprovalPanel renders.
function renderable(draft: Draft) {
  return (
    typeof draft?.id === "string" &&
    draft.id.trim().length > 0 &&
    Number.isSafeInteger(draft.version) &&
    draft.version > 0 &&
    Object.hasOwn(actions, draft.action) &&
    typeof draft.title === "string" &&
    typeof draft.summary === "string" &&
    Number.isSafeInteger(draft.amount_rp) &&
    Number.isSafeInteger(draft.impact?.cash_before_rp) &&
    Number.isSafeInteger(draft.impact?.cash_after_rp) &&
    Array.isArray(draft.steps) &&
    draft.steps.every((step) => typeof step?.label === "string")
  );
}

export function createPanel<D extends Draft>(
  client: Client<D>,
  refresh: (change: Change) => Promise<void>,
) {
  let state: State<D> = { kind: "idle" };
  let prompt = "";
  let disposed = false;
  let retry: (() => Promise<void>) | undefined;
  const listeners = new Set<() => void>();

  function publish(next: State<D>) {
    if (disposed) return;
    state = next;
    listeners.forEach((notify) => notify());
  }

  function current(draft: D) {
    return state.kind === "awaiting_approval" &&
      state.draft.id === draft.id &&
      state.draft.version === draft.version
      ? state.draft
      : undefined;
  }

  function preview(draft: D, previous?: D): State<D> {
    if (
      !renderable(draft) ||
      draft.status !== "awaiting_approval" ||
      (previous && (draft.id !== previous.id || draft.version <= previous.version))
    ) {
      throw new Error("Invalid draft response");
    }
    return { kind: "awaiting_approval", draft };
  }

  async function run(task: () => Promise<State<D>>, draft?: D, saving = false): Promise<void> {
    if (disposed || state.kind === "loading" || state.kind === "saving") return;
    retry = undefined;
    publish(
      saving && draft ? { kind: "saving", draft } : { kind: "loading", label: "Memproses draft…" },
    );
    let next: State<D>;
    try {
      next = await task();
    } catch (error) {
      if (disposed) return;
      const code = (error as { envelope?: { code?: string } } | null)?.envelope?.code;
      if (code === "CONFLICT_VERSION" && draft) {
        retry = () => start(prompt);
        publish({
          kind: "expired",
          draft,
          message: "Periksa ulang data dan perubahan sebelum menyimpan.",
        });
        return;
      }
      const denied = code === "UNAUTHENTICATED" || code === "FORBIDDEN_PROFILE";
      if (!denied) retry = () => run(task, draft, saving);
      publish({
        kind: "error",
        error: {
          code: denied ? "UNAUTHENTICATED" : "INTERNAL_ERROR",
          message: denied
            ? "Periksa sesi dan akses profil."
            : "Periksa status draft sebelum mencoba lagi.",
          recoverable: !denied,
        },
      });
      return;
    }
    if (disposed) return;
    publish(next);
    // A refresh failure must never offer a second write.
    if (next.kind === "success") await refresh(actions[next.draft.action]);
  }

  async function start(text: string) {
    if (!text.trim() || disposed || ["loading", "saving", "awaiting_approval"].includes(state.kind))
      return;
    prompt = text;
    return run(async () => preview(await client.createDraft(text)));
  }

  return {
    start,
    read: () => state,
    subscribe(notify: () => void) {
      listeners.add(notify);
      return () => {
        listeners.delete(notify);
      };
    },
    async onApprove(selected: D) {
      const draft = current(selected);
      if (!draft) return;
      return run(
        async () => {
          const result = await client.approveDraft(draft);
          if (
            !renderable(result.draft) ||
            result.draft.version < draft.version ||
            typeof result.message !== "string" ||
            result.draft.id !== draft.id ||
            result.draft.action !== draft.action ||
            result.draft.status !== "approved"
          )
            throw new Error("Invalid approval response");
          return { kind: "success", message: result.message, draft: result.draft };
        },
        draft,
        true,
      );
    },
    async onRevise(selected: D, patch: Patch) {
      const draft = current(selected);
      if (!draft) return;
      return run(
        async () => preview(await client.reviseDraft(draft.id, draft.version, patch), draft),
        draft,
      );
    },
    async onCancel(selected: D) {
      const draft = current(selected);
      if (!draft) return;
      return run(async () => {
        const { message } = await client.cancelDraft(draft);
        if (typeof message !== "string") throw new Error("Invalid cancellation response");
        return { kind: "cancelled", message };
      }, draft);
    },
    onRetry: () => retry?.(),
    dispose() {
      retry = undefined;
      prompt = "";
      disposed = true;
      state = { kind: "idle" };
      listeners.forEach((notify) => notify());
      listeners.clear();
    },
  };
}
