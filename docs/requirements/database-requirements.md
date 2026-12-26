# Database Requirements

## Platform

Database utama adalah Neon PostgreSQL. Backend Rust mengakses database melalui connection string `DATABASE_URL`. Migration dijalankan oleh tim backend dan perubahan schema wajib melalui migration yang dapat diulang secara aman.

## Entitas utama

| Entitas | Fungsi |
|---|---|
| `users` | Identitas akun dan credential reference |
| `profiles` | Profil kedai dan pemilik |
| `roles`, `permissions` | Hak akses |
| `cash_accounts` | Kas Tunai dan Bank Demo |
| `cash_movements` | Mutasi masuk/keluar yang sudah disetujui |
| `customers`, `suppliers` | Mitra transaksi |
| `ingredients` | Bahan, satuan, dan status aktif |
| `ingredient_price_history` | Riwayat harga beli |
| `hpp_bases` | Versi dasar HPP yang disetujui |
| `menus`, `recipes`, `recipe_items` | Menu dan komposisi resep |
| `invoices`, `invoice_items` | Invoice dan item invoice |
| `payments`, `receipts` | Pembayaran penuh dan kwitansi |
| `purchases`, `purchase_items` | Pembelian bahan |
| `campaigns` | Campaign dan diskon |
| `ocr_documents` | Dokumen OCR dan draft hasil baca |
| `csv_imports` | Riwayat import dan hasil validasi |
| `voa_threads`, `voa_messages`, `approval_drafts` | Percakapan AI dan draft approval |
| `audit_logs` | Jejak perubahan read-only |

## Aturan integritas

- Semua tabel bisnis memiliki `profile_id` untuk isolasi data kedai.
- Data yang sudah dipakai transaksi tidak dihapus permanen; gunakan status nonaktif.
- Nilai uang disimpan sebagai integer rupiah atau tipe numeric yang konsisten.
- Kuantitas dan satuan wajib konsisten dengan bahan/menu.
- Invoice lunas memiliki satu atau lebih referensi pembayaran sesuai aturan bisnis, tetapi pembayaran penuh tidak boleh diproses dua kali.
- `cash_movements` memiliki unique reference untuk mencegah mutasi ganda.
- Versi HPP disimpan terpisah dari harga beli aktual.
- Audit log mencatat actor, source (`MANUAL`, `CSV`, `OCR`, `AI`), action, before, after, dan timestamp.

## Batas transaksi database

Pembayaran penuh, pembelian bahan, approval HPP, dan konfirmasi import harus memakai database transaction. Jika salah satu langkah gagal, semua perubahan di-rollback.

## Index minimum

Index diperlukan untuk `profile_id`, status invoice, due date, cash account, ingredient name, menu name, audit timestamp, dan idempotency key.

## Catatan contoh UI

Dataset “Kedai Demo” dari design system hanya digunakan sebagai contoh tampilan dan acceptance test. Dataset tersebut belum menjadi seed atau data lokal di branch ini.

