# INVOA Data & HPP (Modul Raka)

PR ini berfokus pada **Issue `#3`** (skema database Neon PostgreSQL, seed sintetis Mochi Hipud, reset data per profil, runner migrasi, lima contoh CSV, bon sintetis, dataset pembanding, serta wiring Neon Postgres dan Object Storage) dan **`ADR-0001`** untuk penutupan sisa satu checklist **Issue `#2`** (pengurangan stok bahan saat invoice Terbit).

Implementasi crate Rust kalkulator HPP (**Issue `#6`**) akan dikirim sebagai PR terpisah agar setiap issue dapat direview dan disetujui secara fokus.

## Isi Modul

- `migrations/0001_initial_schema.sql`: 28 tabel PostgreSQL 16+ standar sesuai SRS v1.3 Bagian 10, `profile_id` wajib di seluruh tabel bisnis (`BR-01`), `NUMERIC(14,4)` untuk harga satuan dasar, constraint anti-duplikasi, dan `source_type` terpisah (`invoice_issue` / `invoice_cancel_restore`) sesuai `ADR-0001`.
- `seed/0001_mochi_hipud_seed.sql`: seed idempoten Mochi Hipud (`ON CONFLICT DO NOTHING`) yang selaras dengan `mochi-hipud.seed.json` pada PR `#17`.
- `seed/reset_mochi_hipud.sql`: reset transaksional yang hanya menghapus data `profile_mochi_hipud_demo`.
- `scripts/db.mjs`: runner Node.js (`pg`) tanpa ketergantungan `psql` untuk `check`, `migrate`, `seed`, `reset`, dan `verify`. Runner membaca `.env.local` lalu `.env` di root repo serta memprioritaskan `DATABASE_URL_UNPOOLED` (fallback `DATABASE_URL_DIRECT`, lalu `DATABASE_URL`) untuk DDL dan seed.
- `fixtures/csv/`: lima contoh CSV (`customers.csv`, `materials.csv`, `recipes.csv`, `invoices.csv`, `expenses.csv`) dengan header identik `csvMapper.ts` PR `#17`, masing-masing memuat baris valid, duplikat, dan error.
- `fixtures/receipts/`: bon sintetis `bon-gula-10kg.svg` dan ekspektasi ekstraksi `bon-gula-10kg.expected.json`.
- `contracts/comparison-dataset.json`: angka acuan manual untuk Mochi Original Box, skenario pembelian gula 10 kg Rp175.000, dan contoh SRS 11.3.
- `GLOSSARY.md` dan `docs/adr/0001-invoice-stock-deduction-on-issue.md`: glosarium domain dan catatan keputusan arsitektur.

Di root repo tersedia konfigurasi dan server verifikasi lokal end-to-end Neon:
- `neon.ts`: deklarasi layanan Neon (`postgres` dan bucket Object Storage `uploads` dengan akses `private`).
- `src/env.ts`, `src/db.ts`, `src/storage.ts`, `src/server.ts`: harness verifikasi lokal (hanya bind ke loopback `127.0.0.1` / `localhost` / `::1`) untuk menguji wiring `pg.Pool` (pooled `DATABASE_URL`) dan `files-sdk/neon` (`uploads`) beserta endpoint uji `/health`, `/api/demo/summary`, `POST /api/receipts/sample`, `GET /api/receipts/:draftId`, dan `DELETE /api/receipts/:draftId`. API bisnis produksi tetap berada di backend Rust di balik validasi sesi (`SRS` v1.3 Bagian 2.2).

## Pemisahan Preview dan Production (Vercel + Neon)

Sesuai SRS Bagian 2.2 dan 9:
- **Branch Neon `preview`** (buat dengan `neon checkout preview --create`): hubungkan `DATABASE_URL`, `DATABASE_URL_UNPOOLED`, dan kredensial Object Storage branch `preview` ke environment **Preview** di hosting backend Rust.
- **Branch Neon `production`**: hubungkan ke environment **Production** di hosting backend Rust.
- **Frontend Vercel** hanya menerima variabel publik URL API backend (misalnya `VITE_API_URL` untuk Vite atau `NEXT_PUBLIC_API_URL` untuk Next.js). Kredensial database dan AWS Object Storage tidak boleh dipasang di environment browser Vercel.

## Setup Neon PostgreSQL dan Object Storage

### Opsi A: Otomatis dengan Neon CLI (Direkomendasikan)

```powershell
npm i -g neon@latest
neon init -y --org-id <org-id> --project-id <project-id> --branch production --services postgres,object-storage
neon deploy
```

`neon deploy` menerapkan kebijakan di `neon.ts` dan menarik variabel environment ke `.env.local` di root repo: `DATABASE_URL`, `DATABASE_URL_UNPOOLED`, `NEON_BRANCH`, `NEON_BRANCH_ID`, `NEON_FUNCTION_HOST_SUFFIX`, `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `AWS_ENDPOINT_URL_S3`, dan `AWS_REGION`.

### Opsi B: Manual `.env` (Fallback atau PostgreSQL Lokal)

Salin `modules/data-hpp/.env.example` menjadi `.env.local` di root repo (atau `.env` di `modules/data-hpp/`), lalu isi connection string PostgreSQL dan kredensial S3-compatible Neon Object Storage. Jangan pernah commit file `.env` atau `.env.local` ke Git.

## Perintah Root Repo

Jalankan dari root repo (`readme_INVOA/`), tanpa perlu menginstal `psql`:

```powershell
npm install
npm run build
npm run db:check
npm run db:migrate
npm run db:seed
npm run db:verify

# Uji reset profil demo lalu seed ulang:
npm run db:reset
npm run db:seed
npm run db:verify

# Uji statis skema, idempotensi seed, reset, CSV, bon, dan dataset pembanding:
npm test

# Jalankan server verifikasi wiring Neon Postgres + Object Storage:
npm start
```

Endpoint verifikasi pada `http://127.0.0.1:3001`:
- `GET /health`: memeriksa koneksi live Neon Postgres (`SELECT current_database(), NOW()`) dan konfigurasi bucket `uploads`.
- `GET /api/demo/summary`: membaca profil Mochi Hipud, saldo kas (`1000000`), invoice belum dibayar (`1`), bahan, dan menu dari Neon Postgres.
- `POST /api/receipts/sample`: mengunggah `bon-gula-10kg.svg` ke bucket `uploads`, menyimpan `object_key` di tabel `ocr_drafts`, dan mengembalikan presigned GET URL.
- `GET /api/receipts/:draftId`: membaca `object_key` dari Postgres, mengunduh objek dari Neon Object Storage, dan memverifikasi SHA-256 serta isi bon.
- `DELETE /api/receipts/:draftId`: menghapus objek dari Object Storage dan baris dari `ocr_drafts`.

## Serah Terima Tim

- **Ke Ratu (`ratuqurratul33`):** `migrations/0001_initial_schema.sql`, `seed/0001_mochi_hipud_seed.sql`, `docs/adr/0001-invoice-stock-deduction-on-issue.md`, `contracts/comparison-dataset.json`, dan `fixtures/`. Bagikan kredensial Neon melalui channel privat atau environment server, bukan lewat repo.
- **Ke Rizkia (`luminariadev`):** seluruh ID seed identik dengan `modules/agent-security/contracts/mochi-hipud.seed.json` dan header lima CSV identik dengan `CSV_FIELDS` pada `csvMapper.ts` di PR `#17`.
- **Ke Salma:** `contracts/comparison-dataset.json` dan `fixtures/` sebagai acuan angka tampilan dan pratinjau unggahan CSV/bon.
