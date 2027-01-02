import { z } from "zod";
import { data, segment, type Backend } from "./backend.ts";

const id = z.string().min(1),
  str = z.string(),
  num = z.number(),
  rp = z.int(),
  bool = z.boolean();
const source = z.preprocess(
  (value) => {
    if (typeof value !== "string") return value;
    const normalized = value.trim().toUpperCase();
    return normalized === "SEED" ? "MANUAL" : normalized;
  },
  z.enum(["MANUAL", "CSV", "OCR", "AI"]),
);
const profile = z.object({ id, name: id, ownerName: id, currency: z.literal("IDR") });
const partner = z.object({
  id,
  name: id,
  role: z.enum(["supplier", "customer", "both"]),
  phone: str,
  email: str.optional(),
  address: str.optional(),
  note: str.optional(),
  active: bool,
  usedInTransaction: bool,
});
const account = z.object({
  id,
  name: id,
  type: z.enum(["cash", "bank", "ewallet"]),
  balanceRp: rp,
  active: bool,
});
const movement = z.object({
  id,
  accountId: id,
  direction: z.enum(["in", "out"]),
  amountRp: rp,
  label: str,
  source,
  sourceType: z.enum(["opening_balance", "payment", "purchase", "expense", "adjustment"]).optional(),
  refId: id,
  createdAt: id,
});
const ingredient = z.object({
  id,
  name: id,
  category: z.enum(["Bahan", "Kemasan", "Operasional"]),
  baseUnit: z.enum(["g", "ml", "pcs"]),
  stockBase: num,
  minimumBase: num,
  baseUnitPriceRp: num,
  latestPurchasePriceRp: num,
  active: bool,
});
const menu = z.object({
  id,
  name: id,
  batchPortions: num.positive(),
  sellingPriceRp: rp,
  packagingCostRp: rp,
  active: bool,
  recipe: z.array(z.object({ ingredientId: id, qtyBase: num.positive() })),
});
const line = z.object({
  menuId: id,
  name: id,
  qty: num,
  unitPriceRp: rp,
  campaignDiscountRp: rp,
  manualDiscountRp: rp,
  discountSource: z.enum(["none", "campaign", "manual"]),
});
export const invoiceStatus = z.preprocess(
  (value) => {
    if (value === "LUNAS") return "paid";
    return typeof value === "string" ? value.toLowerCase() : value;
  },
  z.enum(["draft", "unpaid", "paid", "cancelled"]),
);
const invoice = z.object({
  id,
  number: id,
  customerId: id,
  customerName: id,
  date: id,
  dueDate: id,
  lines: z.array(line),
  subtotalRp: rp,
  discountTotalRp: rp,
  taxPct: num,
  taxRp: rp,
  totalRp: rp,
  status: invoiceStatus,
  isHistorical: bool,
  receiptId: id.optional(),
  cashAccountId: id.optional(),
  createdAt: id,
});
const expense = z.object({
  id,
  kind: z.enum(["purchase", "operational"]),
  title: id,
  date: id,
  amountRp: rp,
  accountId: id,
  supplierId: id.optional(),
  ingredientId: id.optional(),
  qtyBase: num.optional(),
  receiptNumber: str.optional(),
  source,
  isHistorical: bool,
});
const campaign = z.object({
  id,
  name: id,
  menuId: id,
  discountRp: rp,
  startDate: id,
  endDate: id,
  active: bool,
});
const audit = z.object({ id, actor: str, source, action: str, detail: str, createdAt: id });
const totals = z.object({ totalCashRp: rp, receivedRevenueRp: rp, totalExpensesRp: rp });
const tax = z.object({ taxEnabled: bool, taxPct: num.min(0).max(100) });

export function camel(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(camel);
  if (!value || typeof value !== "object") return value;
  return Object.fromEntries(
    Object.entries(value).map(([key, v]) => [
      key.replace(/_([a-z])/g, (_, letter) => letter.toUpperCase()),
      camel(v),
    ]),
  );
}

const invoicePage = z.union([
  z.array(invoice).transform((items) => ({ items, page: 1, totalPages: 1 })),
  z.object({
    items: z.array(invoice),
    page: z.int().positive().default(1),
    totalPages: z.int().nonnegative().default(1),
    totalItems: z.int().nonnegative().optional(),
    limit: z.int().min(1).max(100).optional(),
  }),
]);

const querySchema = z.object({
  page: z.int().positive(),
  limit: z.int().min(1).max(100),
  status: z.enum(["draft", "unpaid", "paid", "cancelled"]).optional(),
  q: z.string().optional(),
});
const serverPage = z.object({
  items: z.array(invoice),
  page: z.int().positive(),
  limit: z.int().min(1).max(100),
  totalItems: z.int().nonnegative(),
  totalPages: z.int().nonnegative(),
});

function pageSizeMatches(page: number, limit: number, total: number, pages: number, count: number) {
  return (
    Math.ceil(total / limit) === pages &&
    count === Math.min(limit, Math.max(0, total - (page - 1) * limit))
  );
}

export async function readInvoices(
  api: Backend,
  signal: AbortSignal,
  query: z.infer<typeof querySchema>,
) {
  const { page, limit, status, q } = querySchema.parse(query);
  const params = new URLSearchParams({ page: String(page), limit: String(limit) });
  if (status) params.set("status", status);
  if (q) params.set("q", q);
  return api.http.read(
    "/api/v1/invoices?" + params,
    (body) => {
      const result = serverPage.parse(camel(data(body)));
      if (
        result.page !== page || result.limit !== limit ||
        !pageSizeMatches(page, limit, result.totalItems, result.totalPages, result.items.length) ||
        new Set(result.items.map(item => item.id)).size !== result.items.length ||
        (status && result.items.some(item => item.status !== status))
      ) throw Error("Invalid invoice page");
      return result;
    },
    signal,
  );
}

// Keep complete totals for existing dashboard consumers until #32 switches to server summaries.
export async function readInvoiceSnapshot(api: Backend, signal: AbortSignal) {
  const rows: z.infer<typeof invoice>[] = [];
  const seen = new Set<string>();
  let pages = 1;
  let expectedTotal: number | undefined;
  let expectedLimit: number | undefined;
  for (let page = 1; page <= pages; page++) {
    const path = "/api/v1/invoices" + (page === 1 ? "" : "?page=" + page);
    const result = await api.http.read(
      path,
      (body) => {
        const value = invoicePage.parse(camel(data(body)));
        const total = "totalItems" in value ? value.totalItems : undefined;
        const limit = "limit" in value ? value.limit : undefined;
        if (page === 1) {
          expectedTotal = total;
          expectedLimit = limit;
        }
        if (
          value.page !== page ||
          total !== expectedTotal ||
          limit !== expectedLimit ||
          (total !== undefined
            ? !limit || !pageSizeMatches(page, limit, total, value.totalPages, value.items.length)
            : value.totalPages > 100) ||
          (page > 1 && value.totalPages !== pages) ||
          (!value.items.length && value.totalPages > 1) ||
          (value.items.length && !value.totalPages)
        )
          throw Error("Invalid invoice pagination");
        for (const item of value.items) {
          if (seen.has(item.id)) throw Error("Duplicate invoice across pages");
          seen.add(item.id);
        }
        return value;
      },
      signal,
    );
    pages = result.totalPages;
    rows.push(...result.items);
  }
  return rows;
}

export async function loadSnapshot(api: Backend, signal: AbortSignal, settings: boolean) {
  const read = <T>(path: string, schema: z.ZodType<T>) =>
    api.http.read("/api/v1/" + path, (body) => schema.parse(camel(data(body))), signal);
  const list = <T>(path: string, schema: z.ZodType<T>) =>
    read(
      path,
      z.union([z.array(schema), z.object({ items: z.array(schema) }).transform((v) => v.items)]),
    );
  const session = await read("session", z.object({ profileId: id }));
  const business = await read("profile", profile);
  if (session.profileId !== business.id) throw Error("Profile mismatch");
  const [
    dashboard,
    customers,
    suppliers,
    cashAccounts,
    ingredients,
    menus,
    campaigns,
    invoices,
    expenses,
    taxes,
    auditLogs,
  ] = await Promise.all([
    read("dashboard/summary", totals),
    list("partners?role=customer", partner),
    list("partners?role=supplier", partner),
    list("cash-accounts", account),
    list("ingredients", ingredient),
    list("menus", menu),
    list("campaigns", campaign),
    readInvoiceSnapshot(api, signal),
    list("expenses", expense),
    read("settings/tax", tax),
    settings ? list("audit-logs", audit) : [],
  ]);
  const ledger = await Promise.all(
    cashAccounts.map((a) => list("cash-accounts/" + segment(a.id) + "/movements", movement)),
  );
  const partnersById = new Map<string, z.infer<typeof partner>>();
  for (const item of [...customers, ...suppliers]) {
    const existing = partnersById.get(item.id);
    partnersById.set(
      item.id,
      existing && existing.role !== item.role ? { ...existing, ...item, role: "both" } : item,
    );
  }
  return {
    profile: { ...business, ...taxes },
    dashboard,
    partners: Array.from(partnersById.values()),
    cashAccounts,
    cashMovements: ledger.flat(),
    ingredients,
    menus,
    campaigns,
    invoices,
    expenses,
    auditLogs,
    receipts: [],
    priceHistory: [],
    stockMovements: [],
  };
}
const PARTNER_PAYLOAD_KEYS = ["name", "role", "phone", "address", "note"] as const;

// Strip UI-only partner fields so strict backend deserialization accepts the payload.
export function partnerPayload(input: {
  name?: string;
  role?: "customer" | "supplier" | "both";
  phone?: string;
  address?: string;
  note?: string;
}): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const key of PARTNER_PAYLOAD_KEYS) {
    if (input[key] !== undefined) out[key] = input[key];
  }
  return out;
}

export function paymentMethodForAccount(type?: "cash" | "bank" | "ewallet") {
  if (type === "bank") return "TRANSFER";
  if (type === "ewallet") return "EWALLET";
  return "TUNAI";
}

export type Snapshot = Awaited<ReturnType<typeof loadSnapshot>>;
