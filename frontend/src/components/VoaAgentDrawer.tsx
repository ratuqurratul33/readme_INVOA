import { useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";
import { Bot, Send, Sparkles, X } from "lucide-react";
import { useNavigate } from "react-router-dom";
import { ApprovalPanel } from "../integrations/agent-security/components/ApprovalPanel";
import { checkChatInput, createRateLimiter } from "../integrations/agent-security/lib/guard";
import { redactPii } from "../integrations/agent-security/lib/pii";
import type { ClarificationCandidate, DraftPlan } from "../integrations/agent-security/types";
import {createPanel} from "../../../modules/frontend-integration/src/panel";
import {agent} from "../data/agent";
import type {AgentDraftResponse} from "../integrations/agent-security/types";
import { useApp } from "../data/demoStore";
import { computeMenuHpp, formatRupiah, todayIso } from "../utils/format";

import { readableReply } from "../integrations/agent-security/lib/tools";

const livePrompts = (menu: string, cash: string, ingredient: string) => {
  const prompts: string[] = [];
  if (menu) {
    prompts.push(
      menu === "Mochi Original Box" && ingredient
        ? `Simulasi HPP Mochi Original Box jika ${ingredient} Rp17.500/kg`
        : `Hitung HPP ${menu}`,
    );
  }
  if (cash) prompts.push(`Catat biaya listrik 50rb dari ${cash}`);
  prompts.push("Buat invoice");
  if (ingredient) prompts.push(`Cek stok ${ingredient}`);
  if (ingredient && cash) prompts.push(`Beli ${ingredient} 10 kg Rp175.000 dari ${cash}`);
  return prompts;
};

const QUICK_PROMPTS = [
  "Beli gula pasir 10 kg Rp175.000",
  "Catat biaya listrik dapur Rp85.000",
  "Cek simulasi HPP Mochi jika gula Rp17,5/g",
];

/**
 * Persistent VOA Agent drawer powered by PR #17's <ApprovalPanel />
 * wired directly through PR #21's createPanel() lifecycle manager.
 */
export function VoaAgentDrawer() {
  const {
    remote, voaOpen,
    setVoaOpen,
    cashAccounts,
    partners,
    ingredients,
    menus,
    recordExpense,
    notify,
  } = useApp();
  const navigate = useNavigate();

  const [prompt, setPrompt] = useState("");
  const [guardMessage, setGuardMessage] = useState("");
  const [chatHistory, setChatHistory] = useState<Array<{ role: "user" | "voa"; text: string }>>([
    {
      role: "voa",
      text: "Halo! Saya VOA, asisten INVOA Agent. Saya bisa menyiapkan draft pembelian bahan, biaya operasional, atau simulasi HPP. Semua perubahan data wajib menunggu persetujuan Anda.",
    },
  ]);

  const manualRoute = useRef("/app/expenses");
  const draftRef = useRef<DraftPlan | null>(null);
  const storeRef = useRef({ cashAccounts, ingredients, menus, recordExpense });
  storeRef.current = { cashAccounts, ingredients, menus, recordExpense };

  const limiterRef = useRef(createRateLimiter());

  const api=remote?.api;
  const refreshRef=useRef(remote?.refresh);
  refreshRef.current=remote?.refresh;
  const panel = useMemo(() => {
    if(api)return createPanel(agent(api),async()=>{await refreshRef.current?.()});
    const buildPurchaseDraft = (qtyKg: number, totalRp: number, version = 1): DraftPlan => {
      const s = storeRef.current;
      const cash = s.cashAccounts.find((a) => a.id === "cash_kas_utama") ?? s.cashAccounts[0];
      const gula = s.ingredients.find((i) => i.id === "ing_gula") ?? s.ingredients[0];
      const menu = s.menus[0];
      const qtyBase = Math.round(qtyKg * 1000);
      const newUnitPrice = Number((totalRp / Math.max(1, qtyBase)).toFixed(4));
      const activeHpp = computeMenuHpp(menu, s.ingredients, "active");
      const simHpp = computeMenuHpp(menu, s.ingredients, "simulated", {
        overridePrices: { [gula.id]: newUnitPrice },
      });

      return {
        id: draftRef.current?.id ?? "draft_01",
        version,
        status: "awaiting_approval",
        action: "prepare_purchase_draft",
        title: `Pembelian ${gula.name}`,
        summary: `${qtyKg} kg dari Toko Bahan Jaya senilai ${formatRupiah(totalRp)} (${formatRupiah(totalRp / qtyKg)}/kg)`,
        quantity: qtyKg,
        unit: "kg",
        amount_rp: totalRp,
        impact: {
          cash_before_rp: cash.balanceRp,
          cash_after_rp: cash.balanceRp - totalRp,
          stock_before_base: gula.stockBase,
          stock_after_base: gula.stockBase + qtyBase,
          stock_unit: gula.baseUnit,
          active_hpp_rp: activeHpp.hppPerPortionRp,
          simulated_hpp_rp: simHpp.hppPerPortionRp,
          active_food_cost_pct: activeHpp.foodCostPct,
          simulated_food_cost_pct: simHpp.foodCostPct,
          requires_separate_hpp_approval: newUnitPrice !== gula.baseUnitPriceRp,
        },
        steps: [
          {
            tool: "read_ingredients_stock",
            label: `Membaca stok & harga dasar ${gula.name}`,
            source: "Database profil aktif",
            status: "done",
          },
          {
            tool: "simulate_hpp_food_cost",
            label: "Menghitung simulasi dampak HPP & food cost",
            source: "Kalkulator HPP server (PR #19)",
            status: "done",
          },
        ],
        payload: {
          ingredient_id: gula.id,
          supplier_id: "partner_supp_jaya",
          quantity: qtyKg,
          unit: "kg",
          total_price_rp: totalRp,
        },
      };
    };

    const mockClient = {
      async createDraft(rawPrompt: string): Promise<DraftPlan | AgentDraftResponse> {
        await new Promise((r) => setTimeout(r, 420));
        const lower = rawPrompt.toLowerCase();
        if(lower.includes("hpp") || lower.includes("simulasi")){
          const s=storeRef.current;
          const result=computeMenuHpp(s.menus[0],s.ingredients,"simulated",{overridePrices:{ing_gula:17.5}});
          return {kind:"answer",answer:"Simulasi dengan gula Rp17,5/g menghasilkan HPP "+formatRupiah(result.hppPerPortionRp)+" per porsi. Harga aktif tetap sama."};
        }
        const isExpense = lower.includes("listrik") || lower.includes("gas") || lower.includes("biaya");

        if (isExpense) {
          const s = storeRef.current;
          const cash = s.cashAccounts.find((a) => a.id === "cash_kas_utama") ?? s.cashAccounts[0];
          const numMatch = rawPrompt.match(/(\d[\d.]*)/);
          const amount = numMatch ? Number(numMatch[1].replace(/\./g, "")) : 85000;
          const draft: DraftPlan = {
            id: "draft_exp_01",
            version: 1,
            status: "awaiting_approval",
            action: "prepare_expense_draft",
            title: "Biaya Operasional",
            summary: `${rawPrompt.trim()} (${formatRupiah(amount)})`,
            amount_rp: amount,
            impact: {
              cash_before_rp: cash.balanceRp,
              cash_after_rp: cash.balanceRp - amount,
              requires_separate_hpp_approval: false,
            },
            steps: [
              {
                tool: "prepare_expense_draft",
                label: "Menyusun draft pengeluaran operasional",
                source: "Akun Kas Utama",
                status: "done",
              },
            ],
            payload: { title: rawPrompt.trim(), amount_rp: amount },
          };
          draftRef.current = draft;
          return draft;
        }

        if(rawPrompt!==QUICK_PROMPTS[0])return {kind:"clarify",question:"Untuk demo pembelian, gunakan contoh di bawah ini.",candidates:[{id:"sample",label:QUICK_PROMPTS[0]}]};
        const draft = buildPurchaseDraft(10, 175000, 1);
        draftRef.current = draft;
        return draft;
      },

      async reviseDraft(draftId: string, version: number, patch: Record<string, unknown>): Promise<DraftPlan> {
        await new Promise((r) => setTimeout(r, 320));
        const prev = draftRef.current;
        if (!prev || prev.id !== draftId) {
          throw { envelope: { code: "CONFLICT_VERSION" } };
        }
        if (prev.action === "prepare_purchase_draft") {
          const qty = typeof patch.quantity === "number" ? patch.quantity : prev.quantity ?? 10;
          const amt = typeof patch.amount_rp === "number" ? patch.amount_rp : prev.amount_rp;
          const next = buildPurchaseDraft(qty, amt, version + 1);
          draftRef.current = next;
          return next;
        }
        const amt = typeof patch.amount_rp === "number" ? patch.amount_rp : prev.amount_rp;
        const cash = storeRef.current.cashAccounts[0];
        const next: DraftPlan = {
          ...prev,
          version: version + 1,
          amount_rp: amt,
          summary: `${prev.title} direvisi menjadi ${formatRupiah(amt)}`,
          impact: { ...prev.impact, cash_after_rp: cash.balanceRp - amt },
        };
        draftRef.current = next;
        return next;
      },

      async approveDraft(draft: DraftPlan): Promise<{ message: string; draft: DraftPlan }> {
        await new Promise((r) => setTimeout(r, 420));
        const s = storeRef.current;
        const cash = s.cashAccounts.find((a) => a.id === "cash_kas_utama") ?? s.cashAccounts[0];
        if (draft.action === "prepare_purchase_draft") {
          const qtyKg = draft.quantity ?? 10;
          const res = await s.recordExpense({
            kind: "purchase",
            title: `${draft.title} (${qtyKg} kg via VOA)`,
            amountRp: draft.amount_rp,
            accountId: cash.id,
            date: todayIso(),
            supplierId: "partner_supp_jaya",
            ingredientId: "ing_gula",
            qtyBase: Math.round(qtyKg * 1000),
            source: "AI",
          });
          if (!res.ok) throw new Error(res.message);
        } else {
          const res = await s.recordExpense({
            kind: "operational",
            title: draft.summary,
            amountRp: draft.amount_rp,
            accountId: cash.id,
            date: todayIso(),
            source: "AI",
          });
          if (!res.ok) throw new Error(res.message);
        }
        const approved: DraftPlan = { ...draft, status: "approved" };
        draftRef.current = null;
        return {
          message: "Transaksi berhasil disimpan sekali (Idempotent). Kas dan stok telah diperbarui.",
          draft: approved,
        };
      },

      async cancelDraft(): Promise<{ message: string }> {
        await new Promise((r) => setTimeout(r, 200));
        draftRef.current = null;
        return { message: "Rencana dibatalkan. Saldo kas, stok, dan harga dasar HPP tidak berubah." };
      },
    };

    return createPanel(mockClient, async () => {
      // Mock store updates synchronously and reactively across all 8 menus.
    });
  }, [api]);

  const panelState = useSyncExternalStore(panel.subscribe, panel.read);

  const currentPanel=useRef<typeof panel | null>(null);
  useEffect(() => {
    currentPanel.current=panel;
    return () => {
      currentPanel.current=null;
      // StrictMode remounts the same panel before the next microtask.
      queueMicrotask(()=>{if(currentPanel.current!==panel)panel.dispose()});
    };
  }, [panel]);
  const blocked=["loading","saving","awaiting_approval"].includes(panelState.kind);

  const transcript = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = transcript.current;
    if (!voaOpen || !el) return;
    if (panelState.kind === "idle") el.scrollTop = 0;
    else el.scrollTop = el.scrollHeight;
  }, [voaOpen, panelState, chatHistory]);

  async function handleSend(text: string) {
    if(blocked)return;
    setGuardMessage("");
    const sanitized = checkChatInput(text);
    if (!sanitized.ok) {
      setGuardMessage(sanitized.reason);
      return;
    }
    const rate = limiterRef.current.check(sanitized.text);
    if (!rate.ok) {
      setGuardMessage(rate.reason);
      return;
    }
    const redacted = redactPii(sanitized.text);
    // Archive only the visible reply, never old approval controls or draft payloads.
    const reply = panelState.kind === "answer" ? readableReply(panelState.answer)
      : panelState.kind === "clarifying" ? panelState.question
      : panelState.kind === "success" ? readableReply(panelState.draft.summary) + " · " + panelState.message
      : panelState.kind === "cancelled" || panelState.kind === "expired" ? panelState.message
      : "";
    setChatHistory((prev) => [
      ...prev.slice(-38),
      ...(reply ? [{ role: "voa" as const, text: reply }] : []),
      { role: "user", text: redacted },
    ]);
    setPrompt("");
    manualRoute.current = /\binvoice\b/i.test(redacted) ? "/app/invoices"
      : /\b(hpp|menu|resep)\b/i.test(redacted) ? "/app/menus"
      : /\bstok\b/i.test(redacted) ? "/app/stock"
      : /\b(pelanggan|pemasok)\b/i.test(redacted) ? "/app/partners" : "/app/expenses";
    await panel.start(redacted);
  }

  function handleSelectCandidate(c: ClarificationCandidate) {
    setPrompt(c.label);
    notify("info", "Periksa pilihan lalu kirim", c.label);
  }

  if (!voaOpen) return null;

  return (
    <div className="no-print fixed inset-0 z-50 flex justify-end bg-black/50 backdrop-blur-[2px]">
      <div className="flex h-full w-full max-w-md flex-col border-l border-[var(--invoa-border)] bg-[var(--invoa-bg)] shadow-2xl">
        <header className="flex items-center justify-between gap-3 border-b border-[var(--invoa-border)] bg-[var(--invoa-surface)] px-4 py-3.5">
          <div className="flex items-center gap-3">
            <div className="relative flex h-11 w-11 items-center justify-center rounded-2xl bg-gradient-to-br from-cobalt to-skyGlow text-white shadow-glow">
              <Bot className="h-6 w-6" />
              <span className="absolute -bottom-0.5 -right-0.5 h-3 w-3 rounded-full border-2 border-[var(--invoa-surface)] bg-emerald-400" />
            </div>
            <div>
              <h2 className="text-sm font-extrabold">VOA AI Agent</h2>
              <p className="text-[11px] text-[var(--invoa-muted)]">
                {remote ? "Sesi usaha aktif" : "Simulasi dengan data demo"}
              </p>
            </div>
          </div>
          <button
            type="button"
            className="flex h-10 w-10 items-center justify-center rounded-xl hover:bg-[var(--invoa-surface-alt)]"
            onClick={() => setVoaOpen(false)}
            aria-label="Tutup panel VOA"
          >
            <X className="h-5 w-5" />
          </button>
        </header>

        <div ref={transcript} className="min-h-0 flex-1 space-y-4 overflow-y-auto p-4">
          <div className="overflow-hidden rounded-2xl border border-skyGlow/25 bg-gradient-to-br from-cobalt/20 via-indigoDeep/60 to-navyCard p-3">
            <div className="flex items-center gap-3">
              <img
                src="/assets/voa-3d-cream-brand-board.jpg"
                alt="VOA 3D Cream Mascot"
                className="h-14 w-14 rounded-xl object-cover object-top ring-2 ring-skyGlow/40"
              />
              <div className="min-w-0">
                <p className="flex items-center gap-1 text-xs font-bold text-goldSpark">
                  <Sparkles className="h-3.5 w-3.5" /> Anda yang menyetujui transaksi
                </p>
                <p className="mt-0.5 text-[11px] text-slate-200/90 leading-snug">
                  Simulasi HPP tidak mengubah harga. Kas dan stok hanya berubah setelah Anda memilih <strong>Simpan</strong>.
                </p>
              </div>
            </div>
          </div>

          <div className="space-y-2.5">
            {chatHistory.map((m, idx) => (
              <div
                key={idx}
                className={`break-words rounded-2xl px-3.5 py-2.5 text-sm leading-relaxed ${
                  m.role === "user"
                    ? "ml-8 bg-cobalt text-white"
                    : "mr-6 border border-[var(--invoa-border)] bg-[var(--invoa-surface)]"
                }`}
              >
                {m.text}
              </div>
            ))}
          </div>

          {/* Real ApprovalPanel from PR #17 */}
          <div className="hitl-scope">
            {panelState.kind==="answer"? <p role="status" className="invoa-card-alt mr-4 whitespace-pre-wrap rounded-2xl p-3 text-sm leading-relaxed">{readableReply(panelState.answer)}</p> : <ApprovalPanel
              state={panelState}
              onApprove={panel.onApprove}
              onRevise={panel.onRevise}
              onCancel={panel.onCancel}
              onSelectCandidate={handleSelectCandidate}
              onRetry={panel.onRetry}
              onOpenManualForm={panelState.kind==="error" && panelState.error.code==="INTERNAL_ERROR" ? undefined : () => {
                setVoaOpen(false);
                navigate(manualRoute.current);
              }}
            />}
          </div>

          {api && panelState.kind === "clarifying" && !panelState.candidates.length &&
            manualRoute.current === "/app/invoices" && (
            <form className="invoa-card-alt grid gap-3 p-3 text-sm" onSubmit={(event) => {
              event.preventDefault();
              const fields = new FormData(event.currentTarget);
              setPrompt(`Buat invoice untuk ${fields.get("customer")}: ${fields.get("qty")} x ${fields.get("menu")}`);
            }}>
              <label>Pelanggan
                <select required name="customer" className="invoa-input w-full" defaultValue="">
                  <option value="">Pilih pelanggan</option>
                  {partners.filter(p => p.active && p.role !== "supplier").map(p =>
                    <option key={p.id} value={p.name}>{p.name}</option>)}
                </select>
              </label>
              <label>Menu
                <select required name="menu" className="invoa-input w-full" defaultValue="">
                  <option value="">Pilih menu</option>
                  {menus.filter(m => m.active).map(m =>
                    <option key={m.id} value={m.name}>{m.name}</option>)}
                </select>
              </label>
              <label>Jumlah porsi
                <input className="invoa-input w-full" required type="number" min={1} max={10000} step={1} name="qty" inputMode="numeric" />
              </label>
              <button className="invoa-btn invoa-btn-primary" type="submit">Isi pesan untuk diperiksa</button>
              <button type="button" onClick={() => { setVoaOpen(false); navigate("/app/invoices"); }}>
                Buka form invoice lengkap
              </button>
            </form>
          )}

          {panelState.kind === "idle" && (
            <div className="space-y-2">
              <p className="text-[11px] font-semibold uppercase tracking-wider text-[var(--invoa-muted)]">
                Coba instruksi cepat
              </p>
              <div className="flex flex-col gap-1.5">
                {(api
                  ? livePrompts(
                      menus.find((m) => m.active)?.name ?? "",
                      cashAccounts.find((a) => a.active)?.name ?? "",
                      ingredients.find((i) => i.active)?.name ?? "",
                    )
                  : QUICK_PROMPTS
                ).map((q) => (
                  <button
                    key={q}
                    type="button"
                    className="invoa-card-alt px-3 py-2.5 text-left text-xs font-medium hover:border-skyGlow/50"
                    onClick={() => handleSend(q)}
                  >
                    {q}
                  </button>
                ))}
              </div>
            </div>
          )}
        </div>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            handleSend(prompt);
          }}
          className="border-t border-[var(--invoa-border)] bg-[var(--invoa-surface)] p-3"
        >
          {guardMessage && (
            <p className="mb-2 rounded-lg bg-rose-500/10 px-2.5 py-1.5 text-[11px] text-rose-400">
              {guardMessage}
            </p>
          )}
          <div className="flex items-center gap-2">
            <input
              type="text"
              value={prompt}
              onChange={(e) => setPrompt(e.target.value)}
              aria-label="Pesan untuk VOA"
              placeholder="Tanya stok, hitung HPP, atau catat biaya…"
              className="invoa-input min-w-0 flex-1"
            />
            <button
              type="submit"
              className="invoa-btn invoa-btn-primary px-3.5"
              disabled={!prompt.trim() || blocked}
              aria-label="Kirim ke VOA"
            >
              <Send className="h-4 w-4" />
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
