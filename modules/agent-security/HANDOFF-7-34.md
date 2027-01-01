# Serah terima Agent v1 untuk Raka dan Ratu

Cakupan [#7](https://github.com/ratuqurratul33/invoa-agent/issues/7) dan [#34](https://github.com/ratuqurratul33/invoa-agent/issues/34). Perubahan lokal ini melanjutkan branch [PR #42](https://github.com/ratuqurratul33/invoa-agent/pull/42). PR belum memuat commit yang belum dipush.

## Integrasi

- Raka dapat memakai `frontend/src/components/VoaAgentDrawer.tsx`, `frontend/src/data/agent.ts` dan `ApprovalPanel`. Panel memakai kontrak [API tim](../../docs/requirements/api-requirements.md) dan [tool](contracts/tools.json) yang ada. Tidak ada endpoint atau migrasi baru.
- Kirim `Buat invoice` untuk mengisi pesan lewat formulir atau coba `Buat invoice untuk Bu Sari: 2 x Mochi Original Box diskon 2000 pajak 11%` pada data uji. Pelanggan aktif harus berperan customer atau both. Nama ambigu menghasilkan pilihan. Harga, resep dan stok berasal dari profil server. Pencocokan dan perhitungan invoice ini tidak memanggil provider.
- Pratinjau menampilkan sumber, kebutuhan bahan, total tagihan dan dampak kas. Ubah mengirim quantity dan catatan opsional. Server menghitung ulang, menaikkan versi dan menolak nominal buatan klien. Batal mempertahankan kas dan stok. Terbitkan Invoice memakai versi terakhir dan kunci idempotensi yang sama untuk retry.
- Ratu dapat meninjau `assistant/invoice.rs` dan `invoice.sql` di modul Rust. Jalur approve menulis invoice dan barisnya dalam transaksi keputusan yang sudah ada, memakai `apply_invoice_stock` dari migrasi 0006. Status akhir unpaid. Tidak mencatat pembayaran. Sinkronkan implementasi ini dengan layanan penerbitan umum saat tersedia agar tidak terjadi penerbitan ganda.
- Batas chat saat ini satu jenis menu per invoice, jumlah porsi utuh, diskon rupiah per porsi dan pajak persen bulat opsional. Nilai yang memerlukan pembulatan pecahan rupiah atau presisi bahan di luar tiga desimal ditolak. Nomor sementara memakai INV- diikuti ID draft. Konfirmasi format nomor dan pembulatan bersama tim. Invoice kompleks diarahkan ke halaman invoice. Uji penyegaran daftar dan form manual terhadap API bisnis lengkap saat backend tim tersedia.

## Isolasi dan bukti uji

- Kedua crate memakai Axum 0.8. Middleware memverifikasi JWT sebelum handler. Server memetakan sub ke tepat satu profil lewat users.clerk_user_id dan owner_user_id, serta menolak is_demo. Fixture uji hanya menggunakan data sintetis di PostgreSQL terpisah. Akun uji Clerk memerlukan pemilik non-demo. Jangan mengubah penanda demo di database bersama.
- Workspace tanpa konfigurasi API dan Clerk memakai demo. Konfigurasi parsial diblokir. Build produksi memerlukan konfigurasi keduanya. Uji integrasi frontend memeriksa pemisahan konfigurasi dan pesan persetujuan.
- `backend/src/agent.rs` menguji penolakan akses lintas profil, revisi versi lama, pembatalan, perubahan harga, stok kurang, approval bersamaan dan replay. Contoh dua porsi menghasilkan Rp39.960. Revisi tiga porsi menghasilkan Rp59.940, stok gula 4.700 g dan tepung 2.550 g setelah satu penerbitan. Kas tidak berubah.
- `rust/tests/postgres.rs` menguji pemetaan Clerk, replay kunci sama dan berbeda, draft kedaluwarsa, rollback serta isolasi profil. `frontend/integration.test.mjs` menguji refresh hanya setelah persetujuan.

## Reproduksi

Arahkan TEST_DB hanya ke PostgreSQL uji yang boleh membuat database baru. Jalankan dari masing-masing direktori.

| Direktori | Perintah |
| --- | --- |
| modules/agent-security/rust | `cargo test --locked --all-features -- --include-ignored` |
| backend | `cargo test --locked -- --include-ignored` |
| frontend | `npm test` dan `npm run build` |
| modules/agent-security/web | `npm run typecheck` dan `npm test` |
