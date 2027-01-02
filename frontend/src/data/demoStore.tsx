import { createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import type { ReactNode } from "react";
import seedJson from "../integrations/contracts/mochi-hipud.seed.json";
import type {
  AuditLog,
  AuditSource,
  BusinessProfile,
  Campaign,
  CashAccount,
  CashMovement,
  ExpenseRecord,
  Ingredient,
  Invoice,
  InvoiceLine,
  MenuItem,
  Partner,
  PartnerRole,
  PriceHistoryItem,
  Receipt,
  StockMovement,
  ToastItem,
  UiMode,
} from "../types/domain";
import { todayIso, uid } from "../utils/format";

function createInitialState() {
  const profile: BusinessProfile = {
    id: seedJson.profile.id,
    name: seedJson.profile.name,
    ownerName: "Owner Demo",
    currency: "IDR",
    taxEnabled: false,
    taxPct: 11,
  };

  const partners: Partner[] = seedJson.partners.map((p) => ({
    id: p.id,
    role: p.role as PartnerRole,
    name: p.name,
    phone: p.phone,
    active: true,
    usedInTransaction: p.id === "partner_cust_sari" || p.id === "partner_supp_jaya",
  }));

  const cashAccounts: CashAccount[] = [
    { id: "cash_kas_utama", name: "Kas Utama", type: "cash", balanceRp: 1000000, active: true },
    { id: "cash_bank_demo", name: "Bank Demo", type: "bank", balanceRp: 50000, active: true },
  ];

  const cashMovements: CashMovement[] = [
    {
      id: "cm_seed_01",
      accountId: "cash_kas_utama",
      direction: "in",
      amountRp: 1000000,
      label: "Saldo awal demo Mochi Hipud",
      source: "MANUAL",
      refId: "opening_01",
      createdAt: "2026-12-20T08:00:00Z",
    },
    {
      id: "cm_seed_02",
      accountId: "cash_bank_demo",
      direction: "in",
      amountRp: 50000,
      label: "Saldo awal Bank Demo",
      source: "MANUAL",
      refId: "opening_02",
      createdAt: "2026-12-20T08:05:00Z",
    },
  ];

  const ingredients: Ingredient[] = seedJson.ingredients.map((i) => ({
    id: i.id,
    name: i.name,
    category: i.category as Ingredient["category"],
    baseUnit: i.base_unit as Ingredient["baseUnit"],
    stockBase: i.stock_base,
    minimumBase: i.minimum_base,
    baseUnitPriceRp: i.base_unit_price_rp,
    latestPurchasePriceRp: i.latest_purchase_price_rp,
    active: true,
  }));

  const priceHistory: PriceHistoryItem[] = ingredients.map((i) => ({
    id: `ph_${i.id}`,
    ingredientId: i.id,
    pricePerBaseRp: i.baseUnitPriceRp,
    supplierName: "Toko Bahan Jaya",
    source: "MANUAL",
    date: "2026-12-20",
  }));

  const stockMovements: StockMovement[] = ingredients.map((i) => ({
    id: `sm_${i.id}`,
    ingredientId: i.id,
    deltaBase: i.stockBase,
    sourceType: "opening",
    refId: "seed_0001",
    note: `Stok awal ${i.name}`,
    createdAt: "2026-12-20T08:00:00Z",
  }));

  const menus: MenuItem[] = seedJson.menus.map((m) => ({
    id: m.id,
    name: m.name,
    batchPortions: m.batch_portions,
    sellingPriceRp: m.selling_price_rp,
    packagingCostRp: m.packaging_cost_rp,
    recipe: m.recipe.map((r) => ({
      ingredientId: r.ingredient_id,
      qtyBase: r.qty_base,
    })),
    active: true,
  }));

  const campaigns: Campaign[] = [
    {
      id: "camp_demo_01",
      name: "Promo Akhir Tahun Mochi",
      menuId: "menu_mochi_original",
      discountRp: 2000,
      startDate: "2026-12-20",
      endDate: "2027-01-10",
      active: true,
    },
  ];

  const invoices: Invoice[] = [
    {
      id: "inv_demo_001",
      number: "INV-202612-001",
      customerId: "partner_cust_sari",
      customerName: "Bu Sari",
      date: "2026-12-22",
      dueDate: "2026-12-29",
      lines: [
        {
          menuId: "menu_mochi_original",
          name: "Mochi Original Box",
          qty: 2,
          unitPriceRp: 20000,
          campaignDiscountRp: 0,
          manualDiscountRp: 0,
          discountSource: "none",
        },
      ],
      subtotalRp: 40000,
      discountTotalRp: 0,
      taxPct: 0,
      taxRp: 0,
      totalRp: 40000,
      status: "unpaid",
      isHistorical: true,
      createdAt: "2026-12-22T09:00:00Z",
    },
  ];

  const receipts: Receipt[] = [];
  const expenses: ExpenseRecord[] = [];
  const auditLogs: AuditLog[] = [
    {
      id: "aud_01",
      actor: "System Seed",
      source: "MANUAL",
      action: "INIT_DEMO",
      detail: "Dataset Mochi Hipud dimuat (saldo Kas Utama Rp1.000.000, Bank Demo Rp50.000, Gula 5 kg @ Rp15/g).",
      createdAt: "2026-12-20T08:00:00Z",
    },
  ];

  return {
    profile,
    partners,
    cashAccounts,
    cashMovements,
    ingredients,
    priceHistory,
    stockMovements,
    menus,
    campaigns,
    invoices,
    receipts,
    expenses,
    auditLogs,
  };
}

export interface CreateInvoiceInput {
  customerId: string;
  dueDate: string;
  lines: InvoiceLine[];
  applyTax: boolean;
  issueNow: boolean;
  cashSaleAccountId?: string;
}

export interface RecordExpenseInput {
  kind: "operational" | "purchase";
  title: string;
  amountRp: number;
  accountId: string;
  date: string;
  supplierId?: string;
  ingredientId?: string;
  qtyBase?: number;
  receiptNumber?: string;
  source?: AuditSource;
}

type MaybeAsync<T> = T | Promise<T>;
interface AppContextValue {
  remote?: {
    api: import("./backend").Backend;
    dashboard: import("./snapshot").Snapshot["dashboard"];
    refresh: () => Promise<void>;
    busy: boolean;
  };
  authenticated: boolean;
  activeEmail: string;
  theme: "dark" | "light";
  uiMode: UiMode;
  voaOpen: boolean;
  setVoaOpen: (open: boolean) => void;
  setUiMode: (mode: UiMode) => void;
  toggleTheme: () => void;
  signIn: (email: string, password: string, remember?: boolean) => { ok: boolean; error?: string };
  registerAccount: (input: { email: string; password: string; businessName?: string; fullName?: string }) => { ok: boolean; error?: string };
  resetAccountPassword: (email: string, password: string) => { ok: boolean; error?: string };
  changePassword: (currentPassword: string, newPassword: string) => { ok: boolean; error?: string };
  updateProfileDetails: (patch: Partial<BusinessProfile>) => void;
  addMenu: (input: { name: string; batchPortions: number; sellingPriceRp: number; packagingCostRp: number }) => MenuItem;
  enterDemoMode: () => void;
  signOut: () => void;

  profile: BusinessProfile;
  partners: Partner[];
  cashAccounts: CashAccount[];
  cashMovements: CashMovement[];
  ingredients: Ingredient[];
  priceHistory: PriceHistoryItem[];
  stockMovements: StockMovement[];
  menus: MenuItem[];
  campaigns: Campaign[];
  invoices: Invoice[];
  receipts: Receipt[];
  expenses: ExpenseRecord[];
  auditLogs: AuditLog[];
  toasts: ToastItem[];
  dismissToast: (id: string) => void;
  notify: (kind: ToastItem["kind"], title: string, detail?: string) => void;

  updateProfileTax: (taxEnabled: boolean, taxPct: number) => void;
  addPartner: (input: { role: PartnerRole; name: string; phone: string; email?: string; address?: string; note?: string }) => MaybeAsync<Partner | undefined>;
  updatePartner: (id: string, patch: Partial<Pick<Partner, "role" | "name" | "phone" | "email" | "address" | "note">>) => MaybeAsync<void | boolean>;
  togglePartnerActive: (id: string) => MaybeAsync<void | boolean>;

  createInvoice: (input: CreateInvoiceInput) => MaybeAsync<{ ok: boolean; message: string; invoice?: Invoice }>;
  issueInvoice: (invoiceId: string) => MaybeAsync<{ ok: boolean; message: string }>;
  payInvoice: (invoiceId: string, accountId: string) => MaybeAsync<{ ok: boolean; message: string; receipt?: Receipt }>;
  cancelInvoice: (invoiceId: string) => MaybeAsync<{ ok: boolean; message: string }>;

  recordExpense: (input: RecordExpenseInput) => MaybeAsync<{ ok: boolean; message: string }>;
  approveNewBasePrice: (ingredientId: string, newPricePerBaseRp: number, menuId?:string) => MaybeAsync<void | boolean>;
  addIngredient: (input: {
    name: string;
    category: Ingredient["category"];
    baseUnit: Ingredient["baseUnit"];
    stockBase: number;
    minimumBase: number;
    baseUnitPriceRp: number;
  }) => MaybeAsync<void | boolean>;
  toggleIngredientActive: (id: string) => MaybeAsync<void | boolean>;

  addCampaign: (input: { name: string; menuId: string; discountRp: number; startDate: string; endDate: string }) => MaybeAsync<void | boolean>;
  toggleCampaignActive: (id: string) => MaybeAsync<void | boolean>;

  importHistoricalInvoices: (rows: Array<{ number: string; customerName: string; date: string; item: string; qty: number; unitPriceRp: number; totalRp: number; status: string }>) => number;
  resetDemo: () => void;
}

export const AppContext = createContext<AppContextValue | null>(null);

export function AppProvider({ children }: { children: ReactNode }) {
  const initial = useMemo(() => createInitialState(), []);
  const [authenticated, setAuthenticated] = useState(false);
  const [activeEmail, setActiveEmail] = useState("");
  const [theme, setTheme] = useState<"dark" | "light">("dark");
  const [uiMode, setUiMode] = useState<UiMode>("normal");
  const [voaOpen, setVoaOpen] = useState(false);

  const [profile, setProfile] = useState(initial.profile);
  const [partners, setPartners] = useState(initial.partners);
  const [cashAccounts, setCashAccounts] = useState(initial.cashAccounts);
  const [cashMovements, setCashMovements] = useState(initial.cashMovements);
  const [ingredients, setIngredients] = useState(initial.ingredients);
  const [priceHistory, setPriceHistory] = useState(initial.priceHistory);
  const [stockMovements, setStockMovements] = useState(initial.stockMovements);
  const [menus, setMenus] = useState(initial.menus);
  const [campaigns, setCampaigns] = useState(initial.campaigns);
  const [invoices, setInvoices] = useState(initial.invoices);
  const [receipts, setReceipts] = useState(initial.receipts);
  const [expenses, setExpenses] = useState(initial.expenses);
  const [auditLogs, setAuditLogs] = useState(initial.auditLogs);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  useEffect(() => {
    const root = document.documentElement;
    if (theme === "dark") root.classList.add("dark");
    else root.classList.remove("dark");
  }, [theme]);

  const dismissToast = useCallback((id: string) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  }, []);

  const notify = useCallback((kind: ToastItem["kind"], title: string, detail?: string) => {
    const id = uid("toast");
    setToasts((prev) => [{ id, kind, title, detail }, ...prev].slice(0, 4));
    window.setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 4500);
  }, []);

  const appendAudit = useCallback((source: AuditSource, action: string, detail: string) => {
    setAuditLogs((prev) => [
      {
        id: uid("aud"),
        actor: "Owner Demo",
        source,
        action,
        detail,
        createdAt: new Date().toISOString(),
      },
      ...prev,
    ]);
  }, []);

  const signIn = useCallback((email: string, password: string) => {
    if (!email.trim().includes("@") || password.trim().length < 6) {
      return {
        ok: false,
        error: "AUTH_INVALID: Email atau kata sandi tidak valid (minimal 6 karakter).",
      };
    }
    setAuthenticated(true);
    setActiveEmail(email.trim().toLowerCase());
    notify("success", "Berhasil masuk", `Profil aktif: ${profile.name}`);
    return { ok: true };
  }, [notify, profile.name]);

  // Compatibility shims for the prototype auth screens. Production auth remains Clerk.
  const registerAccount = useCallback((_input: { email: string; password: string; businessName?: string; fullName?: string }) => {
    setAuthenticated(true);
    setActiveEmail(_input.email.trim().toLowerCase());
    return { ok: true };
  }, []);
  const resetAccountPassword = useCallback((_email: string, _password: string) => ({ ok: true }), []);
  const changePassword = useCallback((_currentPassword: string, _newPassword: string) => ({ ok: true }), []);
  const updateProfileDetails = useCallback((patch: Partial<BusinessProfile>) => {
    setProfile((prev) => ({ ...prev, ...patch }));
  }, []);

  const addMenu = useCallback((input: { name: string; batchPortions: number; sellingPriceRp: number; packagingCostRp: number }) => {
    const menu: MenuItem = { id: uid("menu"), ...input, recipe: [], active: true };
    setMenus((prev) => [...prev, menu]);
    return menu;
  }, []);

  const enterDemoMode = useCallback(() => {
    setAuthenticated(true);
    notify("info", "Mode Demo aktif", "Data sintetis Mochi Hipud siap diuji tanpa login.");
  }, [notify]);

  const signOut = useCallback(() => {
    setAuthenticated(false);
    setVoaOpen(false);
  }, []);

  const toggleTheme = useCallback(() => {
    setTheme((t) => (t === "dark" ? "light" : "dark"));
  }, []);

  const updateProfileTax = useCallback((taxEnabled: boolean, taxPct: number) => {
    const clamped = Math.max(0, Math.min(25, Number.isFinite(taxPct) ? taxPct : 0));
    setProfile((prev) => ({ ...prev, taxEnabled, taxPct: clamped }));
    appendAudit("MANUAL", "UPDATE_TAX_SETTINGS", `Pajak opsional: ${taxEnabled ? `Aktif (${clamped}%)` : "Nonaktif"}.`);
    notify("success", "Pengaturan pajak disimpan");
  }, [appendAudit, notify]);

  const addPartner = useCallback(
    (input: { role: PartnerRole; name: string; phone: string; email?: string; address?: string; note?: string }): Partner => {
      const created: Partner = {
        id: uid("partner"),
        role: input.role,
        name: input.name.trim(),
        phone: input.phone.trim(),
        email: input.email?.trim() || undefined,
        address: input.address?.trim() || undefined,
        note: input.note?.trim() || undefined,
        active: true,
        usedInTransaction: false,
      };
      setPartners((prev) => [created, ...prev]);
      appendAudit("MANUAL", "CREATE_PARTNER", `Menambahkan ${created.role} "${created.name}".`);
      notify("success", "Mitra tersimpan", `${created.name} siap dipilih di seluruh transaksi.`);
      return created;
    },
    [appendAudit, notify],
  );

  const updatePartner = useCallback(
    (id: string, patch: Partial<Pick<Partner, "role" | "name" | "phone" | "email" | "address" | "note">>) => {
      setPartners((prev) => prev.map((p) => (p.id === id ? { ...p, ...patch } : p)));
      appendAudit("MANUAL", "UPDATE_PARTNER", `Memperbarui data mitra ${id}.`);
      notify("success", "Data mitra diperbarui");
    },
    [appendAudit, notify],
  );

  const togglePartnerActive = useCallback(
    (id: string) => {
      setPartners((prev) => prev.map((p) => (p.id === id ? { ...p, active: !p.active } : p)));
      appendAudit("MANUAL", "TOGGLE_PARTNER_STATUS", `Mengubah status aktif mitra ${id} (tanpa hard delete).`);
      notify("info", "Status mitra diperbarui");
    },
    [appendAudit, notify],
  );

  const deductStockForLines = useCallback(
    (invoiceId: string, invoiceNumber: string, lines: InvoiceLine[]): { ok: boolean; message?: string } => {
      const needed = new Map<string, number>();
      for (const line of lines) {
        const menu = menus.find((m) => m.id === line.menuId);
        if (!menu) continue;
        const ratio = line.qty / Math.max(1, menu.batchPortions);
        for (const r of menu.recipe) {
          needed.set(r.ingredientId, (needed.get(r.ingredientId) ?? 0) + Math.round(r.qtyBase * ratio));
        }
      }
      for (const [ingId, qty] of needed.entries()) {
        const ing = ingredients.find((i) => i.id === ingId);
        if (ing && ing.stockBase < qty) {
          return {
            ok: false,
            message: `INSUFFICIENT_STOCK: Stok ${ing.name} tidak cukup (butuh ${qty} ${ing.baseUnit}, tersedia ${ing.stockBase} ${ing.baseUnit}).`,
          };
        }
      }
      if (needed.size > 0) {
        setIngredients((prev) =>
          prev.map((i) => (needed.has(i.id) ? { ...i, stockBase: i.stockBase - (needed.get(i.id) ?? 0) } : i)),
        );
        const now = new Date().toISOString();
        setStockMovements((prev) => [
          ...Array.from(needed.entries()).map(([ingId, qty]) => ({
            id: uid("sm"),
            ingredientId: ingId,
            deltaBase: -qty,
            sourceType: "invoice_issue" as const,
            refId: invoiceId,
            note: `Alokasi bahan untuk ${invoiceNumber} (ADR-0001)`,
            createdAt: now,
          })),
          ...prev,
        ]);
      }
      return { ok: true };
    },
    [ingredients, menus],
  );

  const createInvoice = useCallback(
    (input: CreateInvoiceInput) => {
      const customer = partners.find((p) => p.id === input.customerId);
      if (!customer) return { ok: false, message: "Pilih pelanggan terlebih dahulu." };
      if (input.lines.length === 0) return { ok: false, message: "Tambahkan minimal 1 item menu." };

      const subtotalRp = input.lines.reduce((sum, l) => sum + l.qty * l.unitPriceRp, 0);
      // 1 effective discount per item (BR-12): campaign or manual, never stacked
      const discountTotalRp = input.lines.reduce((sum, l) => {
        const unitDisc =
          l.discountSource === "campaign"
            ? l.campaignDiscountRp
            : l.discountSource === "manual"
              ? l.manualDiscountRp
              : 0;
        return sum + Math.min(l.unitPriceRp, unitDisc) * l.qty;
      }, 0);
      const afterDiscount = Math.max(0, subtotalRp - discountTotalRp);
      const taxPct = input.applyTax ? profile.taxPct : 0;
      const taxRp = Math.round((afterDiscount * taxPct) / 100);
      const totalRp = afterDiscount + taxRp;

      const invId = uid("inv");
      const seq = String(invoices.length + 1).padStart(3, "0");
      const number = `INV-202612-${seq}`;
      const now = new Date().toISOString();

      if (input.cashSaleAccountId) {
        const stockCheck = deductStockForLines(invId, number, input.lines);
        if (!stockCheck.ok) {
          notify("error", "Transaksi tunai gagal", stockCheck.message);
          return { ok: false, message: stockCheck.message ?? "Stok tidak cukup." };
        }
        const acct = cashAccounts.find((a) => a.id === input.cashSaleAccountId);
        if (!acct) return { ok: false, message: "Akun kas tidak valid." };
        const receipt: Receipt = {
          id: uid("kwt"),
          number: `KWT-202612-${seq}`,
          invoiceId: invId,
          invoiceNumber: number,
          customerName: customer.name,
          accountId: acct.id,
          accountName: acct.name,
          amountRp: totalRp,
          paidAt: now,
        };
        const invoice: Invoice = {
          id: invId,
          number,
          customerId: customer.id,
          customerName: customer.name,
          date: todayIso(),
          dueDate: input.dueDate || todayIso(),
          lines: input.lines,
          subtotalRp,
          discountTotalRp,
          taxPct,
          taxRp,
          totalRp,
          status: "paid",
          isHistorical: false,
          receiptId: receipt.id,
          cashAccountId: acct.id,
          createdAt: now,
        };
        setInvoices((prev) => [invoice, ...prev]);
        setReceipts((prev) => [receipt, ...prev]);
        setCashAccounts((prev) =>
          prev.map((a) => (a.id === acct.id ? { ...a, balanceRp: a.balanceRp + totalRp } : a)),
        );
        setCashMovements((prev) => [
          {
            id: uid("cm"),
            accountId: acct.id,
            direction: "in",
            amountRp: totalRp,
            label: `Transaksi tunai ${number} (${customer.name})`,
            source: "MANUAL",
            refId: invId,
            createdAt: now,
          },
          ...prev,
        ]);
        setPartners((prev) => prev.map((p) => (p.id === customer.id ? { ...p, usedInTransaction: true } : p)));
        appendAudit("MANUAL", "CASH_SALE", `${number} lunas langsung + ${receipt.number} (+Rp${totalRp.toLocaleString("id-ID")}).`);
        notify("success", "Transaksi tunai selesai", `${number} Lunas & kwitansi ${receipt.number} siap diunduh.`);
        return { ok: true, message: "Transaksi tunai berhasil.", invoice };
      }

      if (input.issueNow) {
        const stockCheck = deductStockForLines(invId, number, input.lines);
        if (!stockCheck.ok) {
          notify("error", "Penerbitan invoice ditolak", stockCheck.message);
          return { ok: false, message: stockCheck.message ?? "Stok tidak cukup." };
        }
      }

      const invoice: Invoice = {
        id: invId,
        number,
        customerId: customer.id,
        customerName: customer.name,
        date: todayIso(),
        dueDate: input.dueDate || todayIso(),
        lines: input.lines,
        subtotalRp,
        discountTotalRp,
        taxPct,
        taxRp,
        totalRp,
        status: input.issueNow ? "unpaid" : "draft",
        isHistorical: false,
        createdAt: now,
      };
      setInvoices((prev) => [invoice, ...prev]);
      setPartners((prev) => prev.map((p) => (p.id === customer.id ? { ...p, usedInTransaction: true } : p)));
      appendAudit(
        "MANUAL",
        input.issueNow ? "ISSUE_INVOICE" : "CREATE_INVOICE_DRAFT",
        `${number} (${customer.name}) senilai Rp${totalRp.toLocaleString("id-ID")}. Kas tidak berubah sampai pembayaran diterima.`,
      );
      notify(
        "success",
        input.issueNow ? "Invoice diterbitkan (Belum Dibayar)" : "Draft invoice disimpan",
        `${number} — saldo kas tetap hingga pembayaran dikonfirmasi.`,
      );
      return { ok: true, message: "Invoice tersimpan.", invoice };
    },
    [appendAudit, cashAccounts, deductStockForLines, invoices.length, notify, partners, profile.taxPct],
  );

  const issueInvoice = useCallback(
    (invoiceId: string) => {
      const inv = invoices.find((i) => i.id === invoiceId);
      if (!inv || inv.status !== "draft") return { ok: false, message: "Hanya draft yang dapat diterbitkan." };
      const stockCheck = deductStockForLines(inv.id, inv.number, inv.lines);
      if (!stockCheck.ok) {
        notify("error", "Gagal menerbitkan invoice", stockCheck.message);
        return { ok: false, message: stockCheck.message ?? "Stok tidak cukup." };
      }
      setInvoices((prev) => prev.map((i) => (i.id === invoiceId ? { ...i, status: "unpaid" } : i)));
      appendAudit("MANUAL", "ISSUE_INVOICE", `${inv.number} diterbitkan (Belum Dibayar). Kas tetap.`);
      notify("success", `${inv.number} diterbitkan`, "Status berubah ke Belum Dibayar. Saldo kas belum bertambah.");
      return { ok: true, message: "Invoice diterbitkan." };
    },
    [appendAudit, deductStockForLines, invoices, notify],
  );

  const payInvoice = useCallback(
    (invoiceId: string, accountId: string) => {
      const inv = invoices.find((i) => i.id === invoiceId);
      if (!inv) return { ok: false, message: "Invoice tidak ditemukan." };
      if (inv.status === "paid") {
        notify("info", "Permintaan diabaikan (Idempotent)", `${inv.number} sudah Lunas.`);
        return { ok: true, message: "Sudah lunas." };
      }
      if (inv.status !== "unpaid") return { ok: false, message: "Invoice harus berstatus Belum Dibayar." };
      const acct = cashAccounts.find((a) => a.id === accountId);
      if (!acct) return { ok: false, message: "Pilih akun kas penerima." };

      const now = new Date().toISOString();
      const receipt: Receipt = {
        id: uid("kwt"),
        number: `KWT-${inv.number.replace("INV-", "")}`,
        invoiceId: inv.id,
        invoiceNumber: inv.number,
        customerName: inv.customerName,
        accountId: acct.id,
        accountName: acct.name,
        amountRp: inv.totalRp,
        paidAt: now,
      };
      setInvoices((prev) =>
        prev.map((i) => (i.id === invoiceId ? { ...i, status: "paid", receiptId: receipt.id, cashAccountId: acct.id } : i)),
      );
      setReceipts((prev) => [receipt, ...prev]);
      setCashAccounts((prev) =>
        prev.map((a) => (a.id === acct.id ? { ...a, balanceRp: a.balanceRp + inv.totalRp } : a)),
      );
      setCashMovements((prev) => [
        {
          id: uid("cm"),
          accountId: acct.id,
          direction: "in",
          amountRp: inv.totalRp,
          label: `Pembayaran penuh ${inv.number} (${inv.customerName})`,
          source: "MANUAL",
          refId: inv.id,
          createdAt: now,
        },
        ...prev,
      ]);
      appendAudit("MANUAL", "PAY_INVOICE", `${inv.number} → LUNAS + ${receipt.number}. Kas ${acct.name} +Rp${inv.totalRp.toLocaleString("id-ID")}.`);
      notify("success", "Pembayaran dikonfirmasi", `${inv.number} Lunas & kwitansi ${receipt.number} diterbitkan.`);
      return { ok: true, message: "Pembayaran berhasil.", receipt };
    },
    [appendAudit, cashAccounts, invoices, notify],
  );

  const cancelInvoice = useCallback(
    (invoiceId: string) => {
      const inv = invoices.find((i) => i.id === invoiceId);
      if (!inv) return { ok: false, message: "Invoice tidak ditemukan." };
      if (inv.status === "paid" || inv.status === "cancelled") {
        return { ok: false, message: "Invoice lunas/batal tidak dapat dibatalkan ulang." };
      }
      if (inv.status === "unpaid" && !inv.isHistorical) {
        const restore = new Map<string, number>();
        for (const line of inv.lines) {
          const menu = menus.find((m) => m.id === line.menuId);
          if (!menu) continue;
          const ratio = line.qty / Math.max(1, menu.batchPortions);
          for (const r of menu.recipe) {
            restore.set(r.ingredientId, (restore.get(r.ingredientId) ?? 0) + Math.round(r.qtyBase * ratio));
          }
        }
        if (restore.size > 0) {
          setIngredients((prev) =>
            prev.map((i) => (restore.has(i.id) ? { ...i, stockBase: i.stockBase + (restore.get(i.id) ?? 0) } : i)),
          );
          const now = new Date().toISOString();
          setStockMovements((prev) => [
            ...Array.from(restore.entries()).map(([ingId, qty]) => ({
              id: uid("sm"),
              ingredientId: ingId,
              deltaBase: qty,
              sourceType: "invoice_cancel_restore" as const,
              refId: inv.id,
              note: `Pemulihan stok pembatalan ${inv.number} (ADR-0001)`,
              createdAt: now,
            })),
            ...prev,
          ]);
        }
      }
      setInvoices((prev) => prev.map((i) => (i.id === invoiceId ? { ...i, status: "cancelled" } : i)));
      appendAudit("MANUAL", "CANCEL_INVOICE", `${inv.number} dibatalkan (kas tetap).`);
      notify("info", `${inv.number} dibatalkan`, inv.isHistorical ? "Invoice historis — stok tidak berubah." : "Stok yang teralokasi telah dipulihkan.");
      return { ok: true, message: "Invoice dibatalkan." };
    },
    [appendAudit, invoices, menus, notify],
  );

  const recordExpense = useCallback(
    (input: RecordExpenseInput) => {
      if (input.amountRp <= 0) return { ok: false, message: "Nominal harus lebih dari 0." };
      const acct = cashAccounts.find((a) => a.id === input.accountId);
      if (!acct) return { ok: false, message: "Pilih akun kas sumber." };
      if (acct.balanceRp < input.amountRp) {
        const msg = `INSUFFICIENT_CASH: Saldo ${acct.name} hanya Rp${acct.balanceRp.toLocaleString("id-ID")} (butuh Rp${input.amountRp.toLocaleString("id-ID")}).`;
        notify("error", "Saldo kas tidak cukup", msg);
        return { ok: false, message: msg };
      }

      const expId = uid("exp");
      const now = new Date().toISOString();
      const source = input.source ?? "MANUAL";
      const record: ExpenseRecord = {
        id: expId,
        kind: input.kind,
        title: input.title.trim(),
        date: input.date || todayIso(),
        amountRp: input.amountRp,
        accountId: acct.id,
        supplierId: input.supplierId,
        ingredientId: input.ingredientId,
        qtyBase: input.qtyBase,
        receiptNumber: input.receiptNumber,
        source,
        isHistorical: false,
      };
      setExpenses((prev) => [record, ...prev]);
      setCashAccounts((prev) =>
        prev.map((a) => (a.id === acct.id ? { ...a, balanceRp: a.balanceRp - input.amountRp } : a)),
      );
      setCashMovements((prev) => [
        {
          id: uid("cm"),
          accountId: acct.id,
          direction: "out",
          amountRp: input.amountRp,
          label: input.title.trim(),
          source,
          refId: expId,
          createdAt: now,
        },
        ...prev,
      ]);

      if (input.kind === "purchase" && input.ingredientId && input.qtyBase && input.qtyBase > 0) {
        const newPricePerBase = Number((input.amountRp / input.qtyBase).toFixed(4));
        const supplier = partners.find((p) => p.id === input.supplierId);
        // BR-08: update latestPurchasePriceRp WITHOUT mutating active baseUnitPriceRp!
        setIngredients((prev) =>
          prev.map((i) =>
            i.id === input.ingredientId
              ? {
                  ...i,
                  stockBase: i.stockBase + input.qtyBase!,
                  latestPurchasePriceRp: newPricePerBase,
                }
              : i,
          ),
        );
        setStockMovements((prev) => [
          {
            id: uid("sm"),
            ingredientId: input.ingredientId!,
            deltaBase: input.qtyBase!,
            sourceType: "purchase",
            refId: expId,
            note: `${input.title.trim()} (${source})`,
            createdAt: now,
          },
          ...prev,
        ]);
        setPriceHistory((prev) => [
          {
            id: uid("ph"),
            ingredientId: input.ingredientId!,
            pricePerBaseRp: newPricePerBase,
            supplierName: supplier?.name ?? "Pemasok Umum",
            source,
            date: input.date || todayIso(),
          },
          ...prev,
        ]);
        appendAudit(
          source,
          "APPROVE_PURCHASE",
          `${input.title}: kas ${acct.name} -Rp${input.amountRp.toLocaleString("id-ID")}, stok +${input.qtyBase} unit dasar, harga beli baru Rp${newPricePerBase}/unit (HPP aktif tetap).`,
        );
        notify(
          "success",
          "Pembelian tersimpan",
          "Kas & stok diperbarui. Harga dasar HPP aktif tetap sampai Anda menyetujuinya di menu Menu & HPP.",
        );
      } else {
        appendAudit(source, "RECORD_EXPENSE", `${input.title}: kas ${acct.name} -Rp${input.amountRp.toLocaleString("id-ID")}.`);
        notify("success", "Pengeluaran dicatat", `${input.title} (-Rp${input.amountRp.toLocaleString("id-ID")})`);
      }
      return { ok: true, message: "Pengeluaran tersimpan." };
    },
    [appendAudit, cashAccounts, notify, partners],
  );

  const approveNewBasePrice = useCallback(
    (ingredientId: string, newPricePerBaseRp: number) => {
      const ing = ingredients.find((i) => i.id === ingredientId);
      if (!ing) return;
      setIngredients((prev) =>
        prev.map((i) => (i.id === ingredientId ? { ...i, baseUnitPriceRp: newPricePerBaseRp } : i)),
      );
      appendAudit(
        "MANUAL",
        "APPROVE_HPP_BASE",
        `Menyetujui harga dasar HPP baru untuk ${ing.name}: Rp${ing.baseUnitPriceRp}/${ing.baseUnit} → Rp${newPricePerBaseRp}/${ing.baseUnit}.`,
      );
      notify("success", "Harga dasar HPP diperbarui", `HPP aktif untuk menu terdampak telah dihitung ulang.`);
    },
    [appendAudit, ingredients, notify],
  );

  const addIngredient = useCallback(
    (input: {
      name: string;
      category: Ingredient["category"];
      baseUnit: Ingredient["baseUnit"];
      stockBase: number;
      minimumBase: number;
      baseUnitPriceRp: number;
    }) => {
      const ing: Ingredient = {
        id: uid("ing"),
        name: input.name.trim(),
        category: input.category,
        baseUnit: input.baseUnit,
        stockBase: Math.max(0, input.stockBase),
        minimumBase: Math.max(0, input.minimumBase),
        baseUnitPriceRp: input.baseUnitPriceRp,
        latestPurchasePriceRp: input.baseUnitPriceRp,
        active: true,
      };
      setIngredients((prev) => [ing, ...prev]);
      appendAudit("MANUAL", "CREATE_INGREDIENT", `Menambahkan bahan "${ing.name}" (${ing.stockBase} ${ing.baseUnit}).`);
      notify("success", "Bahan ditambahkan", `${ing.name} siap dipakai di resep.`);
    },
    [appendAudit, notify],
  );

  const toggleIngredientActive = useCallback(
    (id: string) => {
      setIngredients((prev) => prev.map((i) => (i.id === id ? { ...i, active: !i.active } : i)));
      appendAudit("MANUAL", "TOGGLE_INGREDIENT", `Mengubah status aktif bahan ${id}.`);
      notify("info", "Status bahan diperbarui");
    },
    [appendAudit, notify],
  );

  const addCampaign = useCallback(
    (input: { name: string; menuId: string; discountRp: number; startDate: string; endDate: string }) => {
      const created: Campaign = {
        id: uid("camp"),
        ...input,
        active: true,
      };
      setCampaigns((prev) => [created, ...prev]);
      appendAudit("MANUAL", "CREATE_CAMPAIGN", `Campaign "${created.name}" diskon Rp${created.discountRp.toLocaleString("id-ID")}/item.`);
      notify("success", "Campaign dibuat", created.name);
    },
    [appendAudit, notify],
  );

  const toggleCampaignActive = useCallback(
    (id: string) => {
      setCampaigns((prev) => prev.map((c) => (c.id === id ? { ...c, active: !c.active } : c)));
      appendAudit("MANUAL", "TOGGLE_CAMPAIGN", `Mengubah status aktif campaign ${id}.`);
      notify("info", "Status campaign diperbarui");
    },
    [appendAudit, notify],
  );

  const importHistoricalInvoices = useCallback(
    (
      rows: Array<{
        number: string;
        customerName: string;
        date: string;
        item: string;
        qty: number;
        unitPriceRp: number;
        totalRp: number;
        status: string;
      }>,
    ) => {
      const imported: Invoice[] = rows.map((r) => ({
        id: uid("inv_hist"),
        number: r.number,
        customerId: "partner_cust_sari",
        customerName: r.customerName,
        date: r.date || todayIso(),
        dueDate: r.date || todayIso(),
        lines: [
          {
            menuId: "menu_mochi_original",
            name: r.item,
            qty: r.qty || 1,
            unitPriceRp: r.unitPriceRp || r.totalRp,
            campaignDiscountRp: 0,
            manualDiscountRp: 0,
            discountSource: "none",
          },
        ],
        subtotalRp: r.totalRp,
        discountTotalRp: 0,
        taxPct: 0,
        taxRp: 0,
        totalRp: r.totalRp,
        status: r.status.toLowerCase().includes("lunas") ? "paid" : "unpaid",
        isHistorical: true,
        createdAt: new Date().toISOString(),
      }));
      setInvoices((prev) => [...imported, ...prev]);
      appendAudit(
        "CSV",
        "IMPORT_HISTORICAL_INVOICES",
        `Impor ${imported.length} invoice historis (BR-15: cash_delta_rp = 0, revenue_delta_rp = 0).`,
      );
      notify(
        "success",
        `${imported.length} invoice historis diimpor`,
        "Saldo kas & pemasukan tidak berubah (aturan BR-15).",
      );
      return imported.length;
    },
    [appendAudit, notify],
  );

  const resetDemo = useCallback(() => {
    const fresh = createInitialState();
    setProfile(fresh.profile);
    setPartners(fresh.partners);
    setCashAccounts(fresh.cashAccounts);
    setCashMovements(fresh.cashMovements);
    setIngredients(fresh.ingredients);
    setPriceHistory(fresh.priceHistory);
    setStockMovements(fresh.stockMovements);
    setMenus(fresh.menus);
    setCampaigns(fresh.campaigns);
    setInvoices(fresh.invoices);
    setReceipts(fresh.receipts);
    setExpenses(fresh.expenses);
    setAuditLogs(fresh.auditLogs);
    setUiMode("normal");
    notify("info", "Data demo direset", "Kembali ke seed awal Mochi Hipud.");
  }, [notify]);

  return (
    <AppContext.Provider
      value={{
        authenticated,
        activeEmail,
        theme,
        uiMode,
        voaOpen,
        setVoaOpen,
        setUiMode,
        toggleTheme,
        signIn,
        registerAccount,
        resetAccountPassword,
        changePassword,
        updateProfileDetails,
        addMenu,
        enterDemoMode,
        signOut,
        profile,
        partners,
        cashAccounts,
        cashMovements,
        ingredients,
        priceHistory,
        stockMovements,
        menus,
        campaigns,
        invoices,
        receipts,
        expenses,
        auditLogs,
        toasts,
        dismissToast,
        notify,
        updateProfileTax,
        addPartner,
        updatePartner,
        togglePartnerActive,
        createInvoice,
        issueInvoice,
        payInvoice,
        cancelInvoice,
        recordExpense,
        approveNewBasePrice,
        addIngredient,
        toggleIngredientActive,
        addCampaign,
        toggleCampaignActive,
        importHistoricalInvoices,
        resetDemo,
      }}
    >
      {children}
    </AppContext.Provider>
  );
}

export function useApp() {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error("useApp must be used inside AppProvider");
  return ctx;
}
