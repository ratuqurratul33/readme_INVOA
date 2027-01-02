import type { ClarificationCandidate } from "../types";

export const ALLOWED_TOOLS = [
  "read_partners",
  "read_ingredients_stock",
  "read_recipes_menus",
  "simulate_hpp_food_cost",
  "prepare_purchase_draft",
  "prepare_expense_draft",
  "prepare_invoice_draft",
  "prepare_cash_sale_draft",
  "suggest_csv_mapping",
  "clarify",
] as const;

export type ToolName = (typeof ALLOWED_TOOLS)[number];

export function isAllowedTool(name: string): name is ToolName {
  return (ALLOWED_TOOLS as readonly string[]).includes(name);
}

/**
 * Returns structured clarification candidates when user input matches
 * multiple partners, ingredients, or menus (prevents silent wrong picks).
 */
export function resolveEntity<T extends { id: string; name: string }>(
  query: string,
  items: T[],
  formatMeta?: (item: T) => string,
):
  | { status: "matched"; item: T }
  | { status: "ambiguous"; candidates: ClarificationCandidate[] }
  | { status: "not_found" } {
  const q = query.trim().toLowerCase();
  if (!q) return { status: "not_found" };

  const exact = items.filter((item) => item.name.trim().toLowerCase() === q);
  if (exact.length === 1) return { status: "matched", item: exact[0] };

  const partial = items.filter((item) =>
    item.name.trim().toLowerCase().includes(q),
  );
  if (partial.length === 1) return { status: "matched", item: partial[0] };
  if (partial.length > 1) {
    return {
      status: "ambiguous",
      candidates: partial.slice(0, 8).map((item) => ({
        id: item.id,
        label: item.name,
        meta: formatMeta?.(item),
      })),
    };
  }
  return { status: "not_found" };
}

/**
 * Format Rupiah deterministically for UI cards and approval summaries.
 */
export function formatRupiah(amount: number): string {
  const sign = amount < 0 ? "-" : "";
  return `${sign}Rp${Math.abs(Math.round(amount)).toLocaleString("id-ID")}`;
}

/**
 * Computes food cost percentage & gross margin percentage without mutating base prices.
 */
export function calcFoodCostMetrics(hppPerPortionRp: number, sellingPriceRp: number) {
  if (hppPerPortionRp < 0 || sellingPriceRp <= 0) {
    throw new Error("HPP dan harga jual tidak valid.");
  }
  const foodCostPct = Number(((hppPerPortionRp / sellingPriceRp) * 100).toFixed(2));
  const grossMarginPct = Number(
    (((sellingPriceRp - hppPerPortionRp) / sellingPriceRp) * 100).toFixed(2),
  );
  return { foodCostPct, grossMarginPct };
}

export function readableReply(text: string) {
  return text.replace(/\bRp(\d{4,})(?![\d,.]\d)/g, (_, n) => formatRupiah(Number(n)));
}
