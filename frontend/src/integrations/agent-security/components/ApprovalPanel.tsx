import { useEffect, useState } from "react";
import type { ClarificationCandidate, DraftPlan, PanelState } from "../types";
import { formatRupiah, readableReply } from "../lib/tools";
import "./ApprovalPanel.css";

export interface ApprovalPanelProps {
  state: PanelState;
  onApprove: (draft: DraftPlan) => void;
  onRevise: (draft: DraftPlan, patch: { quantity?: number; amount_rp?: number; note?: string }) => void;
  onCancel: (draft: DraftPlan) => void;
  onSelectCandidate: (candidate: ClarificationCandidate) => void;
  onRetry?: () => void;
  onOpenManualForm?: () => void;
}

export function ApprovalPanel({
  state,
  onApprove,
  onRevise,
  onCancel,
  onSelectCandidate,
  onRetry,
  onOpenManualForm,
}: ApprovalPanelProps) {
  const [editing, setEditing] = useState(false);
  const [qtyInput, setQtyInput] = useState("");
  const [amountInput, setAmountInput] = useState("");
  const [noteInput, setNoteInput] = useState("");

  useEffect(() => {
    if (state.kind === "awaiting_approval") {
      setQtyInput(state.draft.quantity != null ? String(state.draft.quantity) : "");
      setAmountInput(String(state.draft.amount_rp));
      setNoteInput("");
      setEditing(false);
    }
  }, [state]);

  if (state.kind === "idle") return null;

  if (state.kind === "loading") {
    return (
      <section className="hitl-panel hitl-loading" aria-busy="true" aria-live="polite">
        <span className="hitl-spinner" aria-hidden="true" />
        <p>{state.label}</p>
      </section>
    );
  }

  if (state.kind === "clarifying") {
    return (
      <section className="hitl-panel hitl-clarify" role="status" aria-live="polite">
        <header className="hitl-head">
          <span className="hitl-badge warn">Perlu Klarifikasi</span>
        </header>
        <p className="hitl-summary">{state.question}</p>
        <div className="hitl-candidates">
          {state.candidates.map((c) => (
            <button
              key={c.id}
              type="button"
              className="hitl-candidate-btn"
              onClick={() => onSelectCandidate(c)}
            >
              <strong>{c.label}</strong>
              {c.meta && <small>{c.meta}</small>}
            </button>
          ))}
        </div>
      </section>
    );
  }

  if (state.kind === "cancelled") {
    return (
      <section className="hitl-panel hitl-neutral" role="status">
        <header className="hitl-head">
          <span className="hitl-badge neutral">Dibatalkan</span>
        </header>
        <p>{state.message}</p>
      </section>
    );
  }

  if (state.kind === "expired") {
    return (
      <section className="hitl-panel hitl-warn" role="alert">
        <header className="hitl-head">
          <span className="hitl-badge warn">Draft Kedaluwarsa</span>
        </header>
        <p>{state.message}</p>
        <div className="hitl-actions">
          {onRetry && (
            <button type="button" className="hitl-btn primary" onClick={onRetry}>
              Buat Pratinjau Baru
            </button>
          )}
          {onOpenManualForm && (
            <button type="button" className="hitl-btn ghost" onClick={onOpenManualForm}>
              Buka Form Manual
            </button>
          )}
        </div>
      </section>
    );
  }

  if (state.kind === "error") {
    return (
      <section className="hitl-panel hitl-error" role="alert">
        <header className="hitl-head">
          <span className="hitl-badge danger">{state.error.code}</span>
        </header>
        <p>{state.error.message}</p>
        {state.error.hint && <p className="hitl-hint">{state.error.hint}</p>}
        <div className="hitl-actions">
          {state.error.recoverable && onRetry && (
            <button type="button" className="hitl-btn primary" onClick={onRetry}>
              Coba Lagi
            </button>
          )}
          {onOpenManualForm && (
            <button type="button" className="hitl-btn ghost" onClick={onOpenManualForm}>
              Pakai Form Manual
            </button>
          )}
        </div>
      </section>
    );
  }

  if (state.kind === "success") {
    return (
      <section className="hitl-panel hitl-success" role="status" aria-live="polite">
        <header className="hitl-head">
          <span className="hitl-badge ok">Tersimpan</span>
          <span className="hitl-version">v{state.draft.version}</span>
        </header>
        <p>{state.message}</p>
        <div className="hitl-impact-grid">
          <div>
            {state.draft.action === "prepare_invoice_draft" ? (
              <><small>Belum dibayar</small><strong>{formatRupiah(state.draft.amount_rp)}</strong></>
            ) : (
              <><small>Saldo kas terbaru</small><strong>{formatRupiah(state.draft.impact.cash_after_rp)}</strong></>
            )}
          </div>
          {state.draft.impact.stock_after_base != null && (
            <div>
              <small>Stok terbaru</small>
              <strong>
                {state.draft.impact.stock_after_base.toLocaleString("id-ID")}{" "}
                {state.draft.impact.stock_unit ?? ""}
              </strong>
            </div>
          )}
        </div>
      </section>
    );
  }

  const draft = state.draft;
  const busy = state.kind === "saving";
  const invoice = draft.action === "prepare_invoice_draft";
  const cashDelta = draft.impact.cash_after_rp - draft.impact.cash_before_rp;
  const parsedAmount = Number(amountInput);
  const parsedQty = qtyInput ? Number(qtyInput) : undefined;
  const validEdit =
    Number.isSafeInteger(parsedAmount) &&
    parsedAmount > 0 &&
    (invoice
      ? parsedQty !== undefined && Number.isInteger(parsedQty) && parsedQty >= 1 && parsedQty <= 10000
      : parsedQty === undefined || (Number.isFinite(parsedQty) && parsedQty > 0));

  return (
    <section
      className="hitl-panel hitl-awaiting"
      aria-busy={busy}
      aria-label="Panel persetujuan tindakan AI"
    >
      <header className="hitl-head">
        <span className="hitl-badge info">Menunggu Persetujuan</span>
        <span className="hitl-version">
          #{draft.id} · v{draft.version}
        </span>
      </header>

      <h3 className="hitl-title">{draft.title}</h3>
      <p className="hitl-summary">{readableReply(draft.summary)}</p>

      {draft.steps.length > 0 && (
        <ol className="hitl-steps" aria-label="Tahapan tool agen">
          {draft.steps.map((step, i) => (
            <li key={`${step.tool}-${i}`}>
              <strong>{step.label}</strong>
              <small>{step.source === "cash_accounts" ? "Akun kas" : step.source === "ingredients" ? "Bahan" : step.source}</small>
            </li>
          ))}
        </ol>
      )}

      <div className="hitl-impact-grid">
        <div>
          {invoice ? (
            <><small>Total tagihan</small><strong>{formatRupiah(draft.amount_rp)}</strong><small>Kas tetap sampai dibayar</small></>
          ) : <>
          <small>Dampak Kas</small>
          <strong>
            {formatRupiah(draft.impact.cash_before_rp)} →{" "}
            {formatRupiah(draft.impact.cash_after_rp)}
          </strong>
          <small className={cashDelta < 0 ? "neg" : "pos"}>
            {cashDelta >= 0 ? "+" : ""}
            {formatRupiah(cashDelta)}
          </small>
          </>}
        </div>

        {draft.impact.stock_before_base != null && draft.impact.stock_after_base != null && (
          <div>
            <small>Dampak Stok</small>
            <strong>
              {draft.impact.stock_before_base.toLocaleString("id-ID")} →{" "}
              {draft.impact.stock_after_base.toLocaleString("id-ID")}{" "}
              {draft.impact.stock_unit ?? ""}
            </strong>
          </div>
        )}

        {draft.impact.active_hpp_rp != null && (
          <div>
            <small>HPP Aktif</small>
            <strong>{formatRupiah(draft.impact.active_hpp_rp)}</strong>
            {draft.impact.active_food_cost_pct != null && (
              <small>Food cost {draft.impact.active_food_cost_pct}%</small>
            )}
          </div>
        )}

        {draft.impact.simulated_hpp_rp != null && (
          <div>
            <small>Simulasi Harga Baru</small>
            <strong>{formatRupiah(draft.impact.simulated_hpp_rp)}</strong>
            {draft.impact.simulated_food_cost_pct != null && (
              <small>Food cost {draft.impact.simulated_food_cost_pct}%</small>
            )}
          </div>
        )}
      </div>

      {draft.impact.requires_separate_hpp_approval && (
        <p className="hitl-note">
          Harga beli berbeda dari harga dasar HPP aktif. Menyimpan pembelian ini{" "}
          <strong>tidak otomatis</strong> mengubah HPP aktif — diperlukan persetujuan terpisah.
        </p>
      )}

      {editing && (
        <div className="hitl-edit-form">
          {draft.quantity != null && (
            <label>
              <span>Jumlah ({draft.unit ?? "unit"})</span>
              <input
                type="number"
                min={invoice ? 1 : 0.01}
                max={invoice ? 10000 : undefined}
                step={invoice ? 1 : "any"}
                inputMode={invoice ? "numeric" : "decimal"}
                value={qtyInput}
                onChange={(e) => setQtyInput(e.target.value)}
              />
            </label>
          )}
          {invoice ? <small>Total dan stok dihitung ulang saat pratinjau dibuat.</small> : <label>
            <span>Nominal (Rp)</span>
            <input
              type="number"
              min={1}
              step={1}
              inputMode="numeric"
              value={amountInput}
              onChange={(e) => setAmountInput(e.target.value)}
            />
          </label>}
          <label>
            <span>Catatan revisi (opsional)</span>
            <input
              type="text"
              maxLength={200}
              value={noteInput}
              onChange={(e) => setNoteInput(e.target.value)}
              placeholder="Alasan perubahan"
            />
          </label>
        </div>
      )}

      <div className="hitl-actions">
        {editing ? (
          <>
            <button
              type="button"
              className="hitl-btn primary"
              disabled={busy || !validEdit}
              onClick={() =>
                onRevise(draft, {
                  quantity: parsedQty,
                  amount_rp: invoice ? undefined : parsedAmount,
                  note: noteInput.trim() || undefined,
                })
              }
            >
              Buat Pratinjau Baru
            </button>
            <button
              type="button"
              className="hitl-btn ghost"
              disabled={busy}
              onClick={() => setEditing(false)}
            >
              Kembali
            </button>
          </>
        ) : (
          <>
            <button
              type="button"
              className="hitl-btn primary"
              disabled={busy}
              onClick={() => onApprove(draft)}
            >
              {busy ? "Menyimpan..." : invoice ? "Terbitkan Invoice" : "Simpan"}
            </button>
            <button
              type="button"
              className="hitl-btn secondary"
              disabled={busy}
              onClick={() => setEditing(true)}
            >
              Ubah
            </button>
            <button
              type="button"
              className="hitl-btn ghost"
              disabled={busy}
              onClick={() => onCancel(draft)}
            >
              Batal
            </button>
          </>
        )}
      </div>
    </section>
  );
}
