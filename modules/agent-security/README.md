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
| Pengujian otomatis & CI workflow | `tests/module.test.mjs`, `rust/src/*` (`#[cfg(test)]`), `.github/workflows/agent-security.yml` di root repo | Seluruh tim |

## Menjalankan Pengujian Lokal

```powershell
# Rust (unit test & lint)
cd rust
cargo test
cargo clippy --all-targets -- -D warnings

# TypeScript / Node tests
cd ../web
npx tsc --noEmit
node --test ../tests/module.test.mjs ../tests/csv.test.mjs
```

## Konvensi & Catatan Integrasi
- **Invoice CSV multi-item:** Kunci duplikat memakai `invoice:<Nomor>:<Item>` sehingga satu nomor invoice dengan beberapa item berbeda tidak ditandai duplikat, sedangkan baris `(Nomor, Item)` yang sama tetap terdeteksi duplikat.
- **Autentikasi:** `auth::Session` hanya berisi identitas Clerk terverifikasi. Backend membentuk `auth::ProfileScope` dari hasil `users.clerk_user_id = sub` sebelum mengakses data. Modul memakai Axum 0.8, sama dengan `backend/`.
- **Keputusan draft:** aktifkan fitur `postgres` lalu pakai `store::resolve_scope` dan `store::begin` (`rust/src/store.rs`, butuh migrasi 0003 dan 0004). Tulis baris bisnis lewat `OpenDraft::connection()`, kemudian panggil `approve`, `cancel` atau `revise`. Semuanya satu transaksi, dan draft yang tidak diselesaikan otomatis di-rollback. Uji dengan `TEST_DB` ke PostgreSQL sekali pakai: `cargo test --all-features -- --include-ignored`.
- **Dokumen spesifikasi:** `product-specs/KANBAN-INVOA.md` (terbaru) memakai studi kasus **Mochi Hipud** dengan **8 menu** (termasuk **Mitra**). Issue #7 masih menyebut *Kedai Kopi Senja* / 7 menu; modul ini mengikuti versi **Mochi Hipud**.

## Agent Pembelian

Alur satu pesan (`assistant::Assistant::respond`, fitur `postgres`):

1. `guard` menolak data sensitif. `utterance::mask` mengganti nama tersimpan, angka, tempat kas dan tanggal dengan referensi, misalnya `beli [BAHAN_1] [JUMLAH_1] [NOMINAL_1]`.
2. LLM membaca riwayat tersamar lalu memilih `prepare_purchase_draft` atau `read_ingredients_stock` dengan referensi tersebut. LLM tidak mengisi angka, ID atau profil.
3. Server mengambil nilai asli dari pesan pengguna dan database. Bagian yang kurang, ambigu atau terabaikan ditanyakan kembali.
4. Server menghitung dampak kas dan stok, lalu menyimpan draft yang berlaku 15 menit. Kas dan stok baru berubah setelah persetujuan lewat `store::begin`.

**Konteks percakapan** berisi 8 giliran terakhir per pemilik. Konteks disimpan di memori dan hilang setelah 30 menit tanpa aktivitas atau saat server dimulai ulang. Pengguna dapat melengkapi ("175rb dari kas utama") atau mengoreksi ("eh jadi 8 kg"). `Assistant::forget` memulai percakapan baru. Jika server berjalan lebih dari satu proses, konteks perlu dipindah ke database.

**Model** dapat diganti tanpa mengubah kode (`llm::ChatCompletions::from_env`, fitur `llm`, format OpenAI Chat Completions):

| Variabel | Isi |
|---|---|
| `AGENT_LLM_BASE_URL` | Alamat sebelum `/chat/completions`. Wajib HTTPS, kecuali localhost |
| `AGENT_LLM_MODEL` | ID model pada penyedia |
| `AGENT_LLM_API_KEY` | Kunci server. Jangan disimpan di repo atau frontend |
| `AGENT_LLM_REASONING_EFFORT` | Opsional, hanya jika model mendukungnya |
| `AGENT_LLM_TIMEOUT_SECONDS` | Opsional, 1 sampai 120, bawaan 20 |

Jika model gagal, kalimat pembelian yang lengkap tetap dibaca secara lokal. Kalimat lain menerima `AI_UNAVAILABLE` agar UI menawarkan form manual.

**Endpoint** `POST /api/agent/drafts` ada di `backend/src/agent.rs`. Body: `{"prompt": "...", "source": "AI"}` dengan JWT Clerk dan `Idempotency-Key`. Respons sukses memakai envelope v1 dan `data.kind` berisi `draft`, `clarify` atau `answer`, sesuai `AgentDraftResponse` di `web/src/types.ts`. Mengulang key yang sama mengembalikan draft yang sama. Tanpa `AGENT_LLM_*`, perintah lengkap yang dikenali lokal tetap dapat diproses.

### Simulasi HPP dan biaya operasional

Gunakan endpoint draft yang sama. Model memilih tool dari pesan tersamar. Server mengambil nominal, akun dan menu dari pesan serta profil aktif.

- "Simulasi HPP Mochi Original Box kalau harga jual 25rb" atau "Simulasi HPP Mochi Original Box jika Gula Pasir Rp17.500/kg" menghasilkan jawaban dari kalkulator tim. Gunakan nama menu lengkap dan satu skenario per pesan. Harga aktif tidak berubah.
- "Catat biaya listrik 50rb dari Kas Utama" menghasilkan prepare_expense_draft. Revisi menerima amount_rp dan note. Approval memeriksa ulang saldo dan mencatat biaya beserta arus kas keluar dalam transaksi yang sama. Stok tetap. Pembatalan tidak mendebit kas.
- Di folder backend, jalankan cargo test business_tools -- --ignored --nocapture dengan TEST_DB PostgreSQL lokal sekali pakai. Set INVOA_LIVE_TEST=1 untuk menggunakan penyedia AGENT_LLM_* dan periksa log pemilihan tool. Gunakan data sintetis saja.

`POST /api/agent/drafts/{id}/revise`, `/approve` dan `/cancel` memakai berkas yang sama. `approve` mengunci kas dan stok, menolak bila nilainya berubah sejak pratinjau, lalu menyimpan pembelian lewat `backend/src/purchase.rs` dalam satu transaksi: kas, stok, harga beli terakhir, riwayat harga dan audit. Harga dasar HPP tidak berubah. `purchase::lock` dan `purchase::record` bisa dipakai ulang oleh `POST /api/v1/purchases`. Setelah draft disetujui, jumlah dan totalnya tidak dipakai lagi untuk percakapan berikutnya.

**Batasan:** baru pembelian satu bahan dan cek stok. Kata biasa yang bukan nama tersimpan tetap terkirim ke penyedia LLM. Tanggal selain hari ini dan kemarin memakai form manual. Pengujian memakai model tiruan.
