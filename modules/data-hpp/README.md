# INVOA Data & HPP (Modul Raka)

Modul ini menyiapkan fondasi data Wave 1 untuk **Issue `#3`** (skema database, seed sintetis Mochi Hipud, reset data, runner migrasi, contoh 5 CSV, bon sintetis, dataset pembanding) dan **`ADR-0001`** untuk penutupan sisa checklist **Issue `#2`** (pengurangan stok bahan saat invoice Terbit).

Implementasi crate Rust kalkulator HPP (**Issue `#6`**) ditunda sampai lingkungan eksekusi Linux (Docker Desktop atau GitHub Actions runner) tersedia agar seluruh unit test dan clippy terverifikasi penuh sebelum di-commit.

## Isi Modul

- `migrations/0001_initial_schema.sql`: 28 tabel PostgreSQL 16+ standar sesuai SRS v1.3 Bagian 10, `profile_id` wajib di seluruh tabel bisnis (`BR-01`), `NUMERIC(14,4)` untuk harga satuan dasar, constraint anti-duplikasi, dan `source_type` terpisah (`invoice_issue` / `invoice_cancel_restore`) sesuai `ADR-0001`.
- `seed/0001_mochi_hipud_seed.sql`: seed idempoten Mochi Hipud (`ON CONFLICT DO NOTHING`) yang selaras dengan `mochi-hipud.seed.json` pada PR `#17`.
- `seed/reset_mochi_hipud.sql`: reset transaksional yang hanya menghapus data `profile_mochi_hipud_demo`.
- `scripts/db.mjs`: runner Node.js (`pg`) tanpa ketergantungan `psql` untuk `check`, `migrate`, `seed`, `reset`, dan `verify`.
- `fixtures/csv/`: lima contoh CSV (`customers.csv`, `materials.csv`, `recipes.csv`, `invoices.csv`, `expenses.csv`) dengan header identik `csvMapper.ts` PR `#17`, masing-masing memuat baris valid, duplikat, dan error.
- `fixtures/receipts/`: bon sintetis `bon-gula-10kg.svg` dan ekspektasi ekstraksi `bon-gula-10kg.expected.json`.
- `contracts/comparison-dataset.json`: angka acuan manual untuk Mochi Original Box, skenario pembelian gula 10 kg Rp175.000, dan contoh SRS 11.3.
- `GLOSSARY.md` dan `docs/adr/0001-invoice-stock-deduction-on-issue.md`: glosarium domain dan catatan keputusan arsitektur.

## PostgreSQL Lokal vs Neon PostgreSQL

Rekomendasi untuk tim adalah memakai **Neon PostgreSQL** sebagai database bersama (Raka, backend Rust Ratu, preview, dan produksi Vercel) karena sesuai SRS v1.3, mendukung branch terpisah (`preview` vs `main`), dan tidak memerlukan pemeliharaan server database. Seluruh SQL di modul ini memakai PostgreSQL 16+ standar tanpa ekstensi khusus vendor, sehingga identik saat diuji di PostgreSQL lokal atau container Docker `postgres:16-alpine`.

## Panduan Setup Neon PostgreSQL (5 Menit)

1. Masuk ke https://console.neon.tech dan buat **New Project** (misalnya `invoa-mochi-hipud`), pilih PostgreSQL 16 atau 17, lalu pilih region terdekat **Asia Pacific (Singapore) `ap-southeast-1`** untuk menjaga latensi API sesuai target NFR.
2. Buat branch `preview` untuk pengujian/staging dan biarkan branch `main` untuk rilis final (sesuai SRS Bagian 2.2).
3. Buka **Connection Details**, lalu salin dua connection string:
   - **Direct connection** (tanpa `-pooler`) -> isi ke `DATABASE_URL_DIRECT` untuk migrasi, seed, dan reset.
   - **Pooled connection** (mengandung `-pooler`) -> isi ke `DATABASE_URL` untuk runtime backend Rust Ratu.
   - Pastikan parameter `?sslmode=require` tetap ada.
4. Salin `.env.example` menjadi `.env` di folder `modules/data-hpp/` dan tempel kedua URL di atas. Jangan pernah commit file `.env` ke Git.

## Menjalankan Migrasi, Seed, Reset, dan Uji

Tidak perlu menginstal `psql`. Cukup pakai Node.js:

```powershell
cd modules/data-hpp/scripts
npm install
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
```

## Serah Terima Tim

- **Ke Ratu (`ratuqurratul33`):** `migrations/0001_initial_schema.sql`, `seed/0001_mochi_hipud_seed.sql`, `docs/adr/0001-invoice-stock-deduction-on-issue.md`, `contracts/comparison-dataset.json`, dan `fixtures/`. Bagikan URL Neon melalui channel privat atau environment variable server, bukan lewat repo.
- **Ke Rizkia (`luminariadev`):** seluruh ID seed identik dengan `modules/agent-security/contracts/mochi-hipud.seed.json` dan header lima CSV identik dengan `CSV_FIELDS` pada `csvMapper.ts` di PR `#17`.
- **Ke Salma:** `contracts/comparison-dataset.json` dan `fixtures/` sebagai acuan angka tampilan dan pratinjau unggahan CSV/bon.
