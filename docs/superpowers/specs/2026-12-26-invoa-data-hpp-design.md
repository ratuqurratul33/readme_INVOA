# Desain Wave 1: Skema Database PostgreSQL/Neon, Seed Mochi Hipud, dan Kalkulator HPP Rust

Tanggal: 2026-12-26
Pemilik: Raka (`rakaalpiansyah`)
Cakupan Branch Ini: Issue `#3` (Kartu 2) dan keputusan teknis `#2` (Kartu 1, `ADR-0001`). Issue `#6` (kalkulator HPP Rust) dipisah ke PR berikutnya.
Branch: `feat/db-seed-neon`

## 1. Tujuan dan Alasan

Wave 1 menyiapkan fondasi data dan kalkulasi biaya yang dipakai oleh seluruh tim tanpa memblokir pekerjaan paralel:
- Ratu (backend Rust) membutuhkan migrasi PostgreSQL, aturan pengurangan stok invoice (`ADR-0001`), seed sintetis yang idempoten, dan kalkulator HPP deterministik di sisi server.
- Rizkia (keamanan, tool calling, panel HITL) membutuhkan keselarasan penuh dengan `modules/agent-security/contracts/` pada PR `#17` (`mochi-hipud.seed.json`, `tools.json`, dan `csvMapper.ts`).
- Salma (UI 8 menu) membutuhkan dataset pembanding yang konsisten agar tampilan HPP aktif vs simulasi dan invoice belum dibayar vs Lunas akurat.

## 2. Cakupan, Non-Cakupan, dan Anti-Tujuan

Cakupan:
- Migrasi SQL PostgreSQL standar (`migrations/0001_initial_schema.sql`) yang berjalan identik di Neon PostgreSQL dan PostgreSQL 16 lokal/Docker.
- Seed sintetis Mochi Hipud idempoten (`seed/0001_mochi_hipud_seed.sql`) dan reset terbatas per profil (`seed/reset_mochi_hipud.sql`).
- Runner Node.js tanpa ketergantungan `psql` (`scripts/db.mjs`) dengan subcommand `check`, `migrate`, `seed`, `reset`, dan `verify`.
- Lima file CSV contoh (mengandung baris valid, duplikat, dan error), satu gambar bon sintetis (`bon-gula-10kg.svg`) beserta JSON ekspektasinya, dan `contracts/comparison-dataset.json`.
- Crate Rust `invoa-data-hpp` dengan satu antarmuka utama `calculate_menu_hpp(&MenuHppRequest)` untuk menghitung HPP aktif, simulasi, food cost, margin kotor, konversi satuan, dan rekomendasi harga jual.
- Dokumen `GLOSSARY.md` dan `ADR-0001` untuk keputusan pengurangan stok saat invoice terbit.

Non-cakupan (Wave berikutnya):
- Integrasi endpoint HTTP Axum, JWT middleware, dan pemanggilan model OCR/AI (`#12`, `#9`, atau API Ratu).
- Deployment Vercel dan hosting container backend (`#10`).
- Cicilan, pembayaran sebagian, modul piutang, dan multi-role staf (sesuai batas PRD/SRS).

Anti-tujuan:
- Mengubah harga dasar HPP aktif secara otomatis saat ada pembelian bahan baru (`BR-08`, `BR-09`).
- Menyisipkan rahasia atau kredensial nyata di dalam repositori.
- Menulis ulang saldo kas atau menggandakan transaksi saat seed/impor ulang dijalankan (`BR-15`).

## 3. Batasan dan Keselarasan PR #17

- Rust edition `2024`, dependensi minimal (`serde`, `serde_json`), lulus `cargo clippy --all-targets -- -D warnings`.
- Seluruh entitas bisnis memakai kolom `profile_id` (`BR-01`).
- Nominal rupiah bulat disimpan sebagai `BIGINT`; harga satuan per unit dasar disimpan sebagai `NUMERIC(14,4)` agar nilai pecahan seperti Rp17,5000/g tidak terpotong.
- ID seed identik dengan `mochi-hipud.seed.json` pada PR `#17`: `profile_mochi_hipud_demo`, `partner_cust_sari`, `partner_cust_dini`, `partner_supp_jaya`, `ing_gula`, `ing_tepung_ketan`, `ing_box`, `menu_mochi_original`.
- Header lima CSV identik dengan `CSV_FIELDS` pada `csvMapper.ts` PR `#17`.
- Input simulasi tool selaras dengan `simulate_hpp_food_cost` pada `tools.json` PR `#17`, ditambah dukungan opsional `target_margin_pct` sesuai `FRS` F-07.

## 4. Pendekatan yang Dipertimbangkan

### A. Database: Neon PostgreSQL vs PostgreSQL Lokal Saja
- Opsi 1 (PostgreSQL lokal saja): cepat diuji di satu laptop, tetapi menyulitkan berbagi database preview/rilis dengan Ratu dan deployment cloud Vercel/container.
- Opsi 2 (SQL standar yang dijalankan di Neon PostgreSQL untuk tim dan kompatibel penuh dengan PostgreSQL 16 lokal/Docker): tidak memerlukan ekstensi khusus vendor, mendukung Neon branching (`preview` vs `main`), dan tetap mudah diuji di mesin lokal.
- Keputusan: Opsi 2, disertai runner `scripts/db.mjs` agar anggota tim tanpa `psql` tetap bisa migrasi, seed, reset, dan verifikasi.

### B. Kalkulator HPP: Floating-Point Langsung vs Fixed-Point Integer
- Opsi 1 (`f64` langsung): rawan selisih pembulatan biner pada harga per gram pecahan (misalnya `175000 / 10000 = 17.5`) dan pembulatan rupiah.
- Opsi 2 (Fixed-point `i128` dengan `QTY_SCALE = 1_000` dan `PRICE_SCALE = 10_000` yang cocok dengan `NUMERIC(14,4)` di PostgreSQL): deterministik, tahan selisih presisi biner, dan mudah dicocokkan dengan hitungan manual.
- Keputusan: Opsi 2. Persentase (`food_cost_pct`, `gross_margin_pct`) dibulatkan ke 2 desimal half-up hanya pada keluaran akhir.

### C. Desain Modul (Deep Module)
Seluruh kompleksitas konversi satuan, agregasi multi-komponen, pemisahan aktif vs simulasi, deteksi rugi, dan rekomendasi harga target disembunyikan di balik satu fungsi utama `calculate_menu_hpp(&MenuHppRequest) -> Result<MenuHppReport, CalculationError>`. Pemanggil tidak perlu merakit formula HPP sendiri di UI maupun di orkestrator agen.

## 5. Seam Pengujian TDD yang Disepakati

1. Seam SQL/Database (`#3`): uji struktur `0001_initial_schema.sql`, kelengkapan `profile_id`, constraint anti-duplikasi, kesesuaian ID seed dengan PR `#17`, idempotensi seed ganda, reset per profil, dan validitas seluruh fixture CSV/bon/dataset pembanding. Jika Docker aktif, uji eksekusi live pada `postgres:16-alpine`.
2. Seam Kalkulator HPP (`#6`): uji melalui interface publik `units.rs`, `calculate_menu_hpp`, `apply_tool_input`, dan `schema.rs`: konversi satuan, penolakan `UNIT_MISMATCH`, hasil aktif vs simulasi Mochi Original Box, contoh SRS 11.3 (`6760`/`15000`), resep multi-komponen, target food cost dan target margin, margin negatif, serta semua error validasi.

## 6. Serah Terima Tim

- Ke Ratu (backend Rust & Issue `#2`, `#5`, `#8`, `#13`): SQL migrasi/seed/reset, `ADR-0001`, crate `invoa-data-hpp`, dan `contracts/hpp-calculator-contract.md`.
- Ke Rizkia (AI Agent & PR `#17`): konfirmasi kesesuaian `mochi-hipud.seed.json`, `tools.json`, dan `csvMapper.ts` tanpa perlu mengubah kontrak yang sudah didorong.
- Ke Salma (UI 8 menu): `contracts/comparison-dataset.json` dan fixture CSV/bon untuk pratinjau.
