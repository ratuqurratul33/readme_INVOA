import { ClerkProvider, SignIn, useAuth, useClerk } from "@clerk/react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useLocation } from "react-router-dom";
import { AppShell } from "../layouts/AppShell";
import { AppContext, useApp } from "./demoStore";
import { connect, expenseError, segment, type Backend } from "./backend";
import { loadSnapshot, partnerPayload, paymentMethodForAccount, type Snapshot } from "./snapshot";
import { ApiFailure } from "../../../modules/frontend-integration/src/api";

const baseUrl = import.meta.env.VITE_API_BASE_URL;
const clerkKey = import.meta.env.VITE_CLERK_PUBLISHABLE_KEY;
export function Workspace() {
  if (!baseUrl && !clerkKey) return <AppShell />;
  if (!baseUrl || !clerkKey) return <p role="alert">Konfigurasi API atau Clerk belum lengkap.</p>;
  return (
    <ClerkProvider publishableKey={clerkKey} afterSignOutUrl="/">
      <Session />
    </ClerkProvider>
  );
}
function Session() {
  const { isLoaded, isSignedIn, sessionId, orgId, getToken } = useAuth();
  const { signOut } = useClerk();
  const api = useMemo(() => connect({ baseUrl, getToken }), [getToken, sessionId, orgId]);
  if (!isLoaded) return <p role="status">Memeriksa sesi…</p>;
  if (!isSignedIn)
    return (
      <main className="grid min-h-screen place-items-center">
        <SignIn routing="hash" forceRedirectUrl="/app/dashboard" />
      </main>
    );
  return (
    <ApiWorkspace
      key={`${sessionId ?? "anon"}:${orgId ?? "personal"}`}
      api={api}
      logout={() => void signOut()}
    />
  );
}

export function ApiWorkspace({ api, logout }: { api: Backend; logout: () => void }) {
  const ui = useApp();
  const [snapshot, setSnapshot] = useState<Snapshot>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [voaOpen, setVoaOpen] = useState(false);
  const request = useRef<AbortController | undefined>(undefined);
  const mounted = useRef(false);
  const settings = useLocation().pathname === "/app/settings";
  const refresh = useCallback(async () => {
    if (!mounted.current) return;
    request.current?.abort();
    const controller = new AbortController();
    request.current = controller;
    setError("");
    try {
      const next = await loadSnapshot(api, controller.signal, settings);
      if (!controller.signal.aborted) setSnapshot(next);
    } catch (e) {
      if (!controller.signal.aborted) {
        setSnapshot(undefined);
        setError(e instanceof ApiFailure ? e.message : "Data usaha tidak dapat dimuat.");
      }
    }
  }, [api, settings]);
  useEffect(() => {
    mounted.current = true;
    void refresh();
    return () => {
      mounted.current = false;
      request.current?.abort();
    };
  }, [refresh]);
  if (!snapshot)
    return (
      <main className="mx-auto max-w-md space-y-4 p-8">
        {error ? (
          <>
            <p role="alert">{error}</p>
            <button className="invoa-btn invoa-btn-primary" onClick={refresh}>
              Muat ulang data
            </button>
          </>
        ) : (
          <p role="status">Memuat data usaha…</p>
        )}
        <button className="invoa-btn" onClick={logout}>
          Keluar
        </button>
      </main>
    );
  const s = snapshot;
  async function save(
    action: () => Promise<Record<string, unknown>>,
    expense?: { amountRp: number; accountId: string },
  ) {
    if (busy) return { ok: false, message: "Permintaan sedang diproses." };
    setBusy(true);
    try {
      const result = await action();
      await refresh();
      if (mounted.current) ui.notify("success", "Perubahan tersimpan");
      return { ok: true, message: "Tersimpan", result };
    } catch (e) {
      const message =
        (expense &&
          expenseError(
            e,
            expense.amountRp,
            s.cashAccounts.find((a) => a.id === expense.accountId)?.balanceRp,
          )) ??
        (e instanceof ApiFailure ? e.message : "Periksa status transaksi sebelum mencoba kembali.");
      if (mounted.current) ui.notify("error", message);
      return { ok: false, message };
    } finally {
      setBusy(false);
    }
  }
  const change = async (
    path: string,
    payload: Record<string, unknown>,
    method: "post" | "patch" = "post",
  ) => (await save(() => api.write(path, payload, method))).ok;
  const toggle = (path: string, id: string, list: { id: string; active: boolean }[]) =>
    change(path, { id, active: !list.find((x) => x.id === id)?.active }, "patch");
  return (
    <AppContext.Provider
      value={{
        ...ui,
        ...s,
        authenticated: true,
        signOut: logout,
        voaOpen,
        setVoaOpen,
        uiMode: "normal",
        remote: { api, refresh, busy, dashboard: s.dashboard },
        recordExpense: (x) =>
          save(
            () =>
              api.write(x.kind === "purchase" ? "purchases" : "expenses", {
                title: x.title,
                amount_rp: x.amountRp,
                cash_account_id: x.accountId,
                date: x.date,
                supplier_id: x.supplierId,
                ingredient_id: x.ingredientId,
                qty_base: x.qtyBase,
                receipt_number: x.receiptNumber,
                source: x.source,
              }),
            x,
          ),
        createInvoice: (x) =>
          save(() =>
            api.write(
              "invoices",
              {
                customer_id: x.customerId,
                due_at: new Date(x.dueDate + "T23:59:59+07:00").toISOString(),
                items: x.lines.map((l) => ({
                  menu_id: l.menuId,
                  quantity: l.qty,
                  unit_price_rp: l.unitPriceRp,
                  discount_rp:
                    l.discountSource === "campaign"
                      ? l.campaignDiscountRp
                      : l.discountSource === "manual"
                        ? l.manualDiscountRp
                        : 0,
                })),
                tax: { enabled: x.applyTax, rate_pct: x.applyTax ? s.profile.taxPct : 0 },
              },
              "post",
              "issued_at",
            ),
          ),
        payInvoice: (id, account) =>
          save(() =>
            api.pay(
              id,
              account,
              paymentMethodForAccount(s.cashAccounts.find((a) => a.id === account)?.type),
            ),
          ),
        cancelInvoice: (id) => save(() => api.write("invoices/" + segment(id) + "/cancel", {})),
        issueInvoice: () => ({ ok: false, message: "Rute penerbitan belum tersedia." }),
        addPartner: async (x) => {
          const res = await save(() => api.write("partners", partnerPayload(x)));
          const id = res.result?.id ?? res.result?.partner_id;
          return typeof id === "string"
            ? { ...x, id, active: true, usedInTransaction: false }
            : undefined;
        },
        updatePartner: (id, patch) => change("partners", { id, ...partnerPayload(patch) }, "patch"),
        togglePartnerActive: (id) => toggle("partners", id, s.partners),
        addIngredient: (x) =>
          change("ingredients", {
            name: x.name,
            category: x.category,
            base_unit: x.baseUnit,
            stock_base: x.stockBase,
            minimum_base: x.minimumBase,
            base_unit_price_rp: x.baseUnitPriceRp,
          }),
        toggleIngredientActive: (id) => toggle("ingredients", id, s.ingredients),
        addCampaign: (x) =>
          change("campaigns", {
            name: x.name,
            menu_id: x.menuId,
            discount_rp: x.discountRp,
            start_date: x.startDate,
            end_date: x.endDate,
          }),
        toggleCampaignActive: (id) => toggle("campaigns", id, s.campaigns),
        updateProfileTax: (enabled, pct) =>
          void change("settings/tax", { tax_enabled: enabled, tax_pct: pct }, "patch"),
        approveNewBasePrice: (id, price, menu) =>
          change("menus/" + segment(menu ?? "") + "/hpp-approval", {
            ingredient_id: id,
            base_unit_price_rp: price,
          }),
        importHistoricalInvoices: () => {
          throw Error("Use server CSV confirmation");
        },
        resetDemo: () => {},
      }}
    >
      <AppShell />
    </AppContext.Provider>
  );
}
