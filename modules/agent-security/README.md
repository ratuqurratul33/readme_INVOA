# INVOA Agent — Modul Rizkia (Keamanan, Tool Calling, CSV Mapper & Panel HITL)

Modul terisolasi dan siap integrasi untuk memenuhi tugas **Rizkia (`luminariadev`)** pada **Kartu #6 (`KANBAN-INVOA.md`)** serta **Issue #7 (`ratuqurratul33/readme_INVOA`)**.

## Cakupan terhadap Kanban

| Persyaratan Kanban / Issue #7 | Implementasi | Penerima Serah Terima |
|---|---|---|
| Kebijakan sesi, hak akses profil (`BR-01`), validasi input, rate limiter | `SECURITY_POLICY.md`, `rust/src/auth.rs`, `rust/src/guard.rs`, `rust/src/error.rs` | **Ratu** (integrasi middleware backend Rust) |
| Kontrak & validasi tool calling (10 tool, schema ketat `additionalProperties: false`) | `contracts/tools.json`, `rust/src/tools.rs`, `web/src/lib/tools.ts` | **Ratu**, **Raka** |
| Siklus draft, versi optimistik, `Idempotency-Key`, pemisahan HPP aktif vs simulasi | `rust/src/draft.rs`, `contracts/api-contract.md`, `contracts/mochi-hipud.seed.json` | **Ratu**, **Raka** |
| Pemetaan CSV berbantuan AI + fallback kamus lokal (5 dataset: `customer`, `material`, `recipe`, `invoice`, `expense`) | `web/src/lib/csvMapper.ts` | **Raka** |
| Panel persetujuan React/TypeScript (HITL: Simpan / Ubah / Batal, klarifikasi ambigu, loading, expired, error) | `web/src/components/ApprovalPanel.tsx`, `web/src/components/ApprovalPanel.css`, `web/src/lib/agentClient.ts` | **Raka** (pasang), **Salma** (review mobile 360px) |
| Guard input client-side & redaksi PII (UU PDP No. 27/2022) | `web/src/lib/guard.ts`, `web/src/lib/pii.ts` | **Raka**, **Ratu** |
| Pengujian otomatis & CI workflow | `tests/module.test.mjs`, `rust/src/*` (`#[cfg(test)]`), `.github/workflows/ci.yml` | Seluruh tim |

## Menjalankan Pengujian Lokal

```powershell
# Rust (unit test & lint)
cd rust
cargo test
cargo clippy --all-targets -- -D warnings

# TypeScript / Node tests
cd ../web
node --test ../tests/module.test.mjs
```

## Catatan Ketidaksesuaian Dokumen Tim
- `KANBAN-INVOA.md` (terbaru, 24 Des 2026) memakai studi kasus **Mochi Hipud** dengan **8 menu** (termasuk **Mitra**).
- Issue #7 pada `ratuqurratul33/readme_INVOA` masih menyebut *Kedai Kopi Senja* / 7 menu.
- Modul ini mengikuti **versi terbaru (`KANBAN-INVOA.md` — Mochi Hipud / 8 menu)** dan tetap kompatibel secara struktur dengan Issue #7.
