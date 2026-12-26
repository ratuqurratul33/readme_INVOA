export type ErrorCode =
  | "UNAUTHENTICATED"
  | "FORBIDDEN_PROFILE"
  | "INVALID_INPUT"
  | "RATE_LIMITED"
  | "AMBIGUOUS_ENTITY"
  | "NOT_FOUND"
  | "CONFLICT_VERSION"
  | "DUPLICATE_REQUEST"
  | "INSUFFICIENT_BALANCE"
  | "MODEL_UNAVAILABLE"
  | "INTERNAL_ERROR";

export interface ApiErrorEnvelope {
  code: ErrorCode;
  message: string;
  recoverable: boolean;
  hint?: string;
}

export type DraftStatus =
  | "awaiting_approval"
  | "approved"
  | "cancelled"
  | "expired";

export interface DraftImpact {
  cash_before_rp: number;
  cash_after_rp: number;
  stock_before_base?: number;
  stock_after_base?: number;
  stock_unit?: string;
  active_hpp_rp?: number;
  simulated_hpp_rp?: number;
  active_food_cost_pct?: number;
  simulated_food_cost_pct?: number;
  requires_separate_hpp_approval: boolean;
}

export interface ToolStep {
  tool: string;
  label: string;
  source: string;
  status: "done" | "error";
}

export interface ClarificationCandidate {
  id: string;
  label: string;
  meta?: string;
}

export interface DraftPlan {
  id: string;
  version: number;
  status: DraftStatus;
  action:
    | "prepare_purchase_draft"
    | "prepare_expense_draft"
    | "prepare_invoice_draft"
    | "prepare_cash_sale_draft";
  title: string;
  summary: string;
  quantity?: number;
  unit?: string;
  amount_rp: number;
  impact: DraftImpact;
  steps: ToolStep[];
  payload: Record<string, unknown>;
}

export type PanelState =
  | { kind: "idle" }
  | { kind: "loading"; label: string }
  | { kind: "clarifying"; question: string; candidates: ClarificationCandidate[] }
  | { kind: "awaiting_approval"; draft: DraftPlan }
  | { kind: "saving"; draft: DraftPlan }
  | { kind: "success"; message: string; draft: DraftPlan }
  | { kind: "cancelled"; message: string }
  | { kind: "expired"; message: string; draft: DraftPlan }
  | { kind: "error"; error: ApiErrorEnvelope };

export type CsvDataset =
  | "customer"
  | "material"
  | "recipe"
  | "invoice"
  | "expense";
