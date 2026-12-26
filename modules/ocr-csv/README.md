# INVOA Agent: Modul OCR Bon & Impor CSV (`invoa-ocr-csv`)

Crate Rust terisolasi untuk memenuhi **Issue #12** (Kartu 11 di `KANBAN-INVOA.md`) dengan studi kasus **Mochi Hipud**. Seluruh perhitungan menggunakan aritmetika integer berskala deterministik yang selaras dengan `modules/data-hpp/` (PR #18) dan `modules/hpp-calculator/` (PR #19).

- `QTY_SCALE = 1_000` (selaras dengan PostgreSQL `NUMERIC(14,3)`)
- `PRICE_SCALE = 10_000` (selaras dengan PostgreSQL `NUMERIC(14,4)`)
- Nominal Rupiah total dan saldo kas memakai `i64` dengan operasi `checked_add`/`checked_sub`.

## Batas Modul & Seam Integrasi

| Modul / Trait | Fungsi Utama | Penerima Serah Terima |
|---|---|---|
| `ocr::ReceiptExtractor` | Adapter pembacaan bon (vision/OCR di produksi, `SyntheticSvgReceiptExtractor` untuk fixture sintetis). | Ratu (adapter OCR backend) |
| `ocr::extract_purchase_draft` / `revise_ocr_draft` / `cancel_ocr_draft` | Mengubah bon menjadi draft pembelian ber-versi (`AwaitingApproval`), menandai ketidakpastian/selisih total, dan menghitung dampak kas/stok tanpa mutasi. | Salma (UI koreksi), Ratu (API) |
| `ocr::confirm_ocr_purchase` + `PurchaseApprovalSink` | Memvalidasi isolasi profil, idempotensi, versi, kesiapan koreksi, dan saldo kas sebelum menulis pembelian secara atomik. | Ratu (transaksi PostgreSQL) |
| `csv_import::ColumnMappingSuggester` | Adapter pemetaan kolom berbantuan AI (`suggest_csv_mapping` milik Rizkia); error otomatis fallback ke `suggest_local_mapping`. | Rizkia, Ratu |
| `csv_import::preview_csv_import` / `revise_csv_preview` / `cancel_csv_import` | Parser CSV 5 dataset (`customer`, `material`, `recipe`, `invoice`, `expense`) dengan deteksi delimiter (`,`, `;`, `\t`), UTF-8 BOM, validasi `BR-02`, deteksi duplikat baris & batch SHA-256, serta pratinjau dampak. | Salma (UI pratinjau), Ratu (API) |
| `csv_import::confirm_csv_import` + `CsvImportSink` | Menegakkan isolasi profil, idempotensi, dedup fingerprint batch, versi optimistik, dan saldo kas atomik. | Ratu (transaksi PostgreSQL) |
| `memory_store::InMemoryImportStore` | Implementasi referensi in-memory dari `PurchaseApprovalSink` dan `CsvImportSink` untuk pengujian tanpa DB. | Pengujian lokal & CI |

## Aturan Bisnis yang Ditegakkan

- `BR-01`: Setiap draft/preview dan aksi revisi/batal/konfirmasi memeriksa kesamaan `profile_id` dan gagal tertutup dengan `FORBIDDEN_PROFILE`.
- `BR-02`: Kuantitas, porsi resep, harga jual, harga dasar, dan nominal transaksi harus positif; stok awal bahan boleh `0` dan tidak boleh negatif; satuan dicek kompatibel terhadap bahan terdaftar (`g`/`kg`, `ml`/`l`, `pcs`).
- `BR-07`: Pengeluaran mode `current_transaction` memvalidasi dan mengurangi kas atomik sekali.
- `BR-08`: Pembelian dari OCR memperbarui `latest_purchase_price_scaled` tanpa mengubah `base_unit_price_scaled` aktif dan menandai `requires_separate_hpp_approval: true`.
- `BR-14`: Pratinjau OCR dan CSV tidak mengubah saldo kas atau stok; mutasi hanya terjadi setelah konfirmasi eksplisit dengan `expected_version` dan `Idempotency-Key`.
- `BR-15`: Impor `invoices.csv` menyimpan seluruh baris sebagai `is_historical: true`, dengan `cash_delta_rp: 0` dan `revenue_delta_rp: 0`, termasuk untuk invoice berstatus `Lunas`.

## Contoh Kontrak Payload

Lihat [contracts/ocr-csv-contract.json](contracts/ocr-csv-contract.json) untuk contoh lengkap respons JSON OCR bon (Gula Pasir 10 kg Rp175.000) dan pratinjau CSV (`invoices.csv` dengan penanda `BR-15`).

## Verifikasi via Docker

```bash
docker run --rm -v "$(pwd):/work" -w /work rust:latest bash -c \
  "rustup component add rustfmt clippy && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test"
```

## Fixture Pengujian

Folder `tests/fixtures/` menyalin fixture sintetis bersama dari PR #18 (`customers.csv`, `materials.csv`, `recipes.csv`, `invoices.csv`, `expenses.csv`, `bon-gula-10kg.svg`, `bon-gula-10kg.expected.json`) agar pengujian integrasi berjalan mandiri sebelum PR #18 di-merge.
