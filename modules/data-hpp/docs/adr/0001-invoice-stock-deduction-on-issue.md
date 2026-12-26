# ADR-0001: Pengurangan Stok Bahan Saat Invoice Terbit

- Status: Diusulkan untuk penutupan Issue `#2` (Kartu 1) bersama Ratu
- Tanggal: 2026-12-26
- Pengambil Keputusan: Raka (`rakaalpiansyah`) dan Ratu (`ratuqurratul33`)

## Konteks

Dokumen SRS v1.3 (Bagian 7 dan 14), FRS F-06, dan sisa satu checklist di Issue `#2` menuntut keputusan tegas tentang kapan stok bahan berkurang untuk invoice yang belum dibayar:
1. Saat invoice **Terbit** (berstatus Belum Dibayar) dan dikembalikan jika invoice **Batal**.
2. Saat invoice **Lunas** (pembayaran penuh diterima).
3. Saat barang diserahkan (status terpisah di luar cakupan rilis lomba).

Tanpa aturan tunggal, implementasi API invoice dan skema mutasi stok rawan mengurangi stok dua kali (sekali saat terbit, sekali lagi saat lunas) atau membuat janji penjualan melebihi stok nyata.

## Keputusan

Gunakan **Opsi 1: kurangi stok bahan secara atomik saat invoice beralih ke status Terbit (Belum Dibayar)**, atau dalam transaksi atomik yang sama untuk transaksi tunai langsung (`cash_sale`).

Aturan pelengkap:
1. Konfirmasi pembayaran penuh pada invoice yang sudah berstatus Belum Dibayar **tidak pernah mengurangi stok lagi**; aksi tersebut hanya menambah kas, mencatat pembayaran, membuat kwitansi, dan mengubah status invoice menjadi Lunas.
2. Pembatalan invoice non-historis (`is_historical = false`) yang sebelumnya sudah berstatus Belum Dibayar wajib membuat mutasi balik (`invoice_cancel_restore`) dengan kuantitas positif yang sama sehingga stok kembali utuh. Invoice yang sudah Lunas tidak dapat dibatalkan dengan alur ini.
3. Invoice `Draft` dan `invoice historis` hasil impor CSV (`is_historical = true`) tidak mengurangi stok.
4. Konsistensi database dijaga dengan constraint unik pada `stock_movements (profile_id, ingredient_id, source_type, source_id)` menggunakan `source_type` terpisah: `invoice_issue` untuk pengurangan dan `invoice_cancel_restore` untuk pemulihan.
5. Jika stok bahan tidak mencukupi saat penerbitan invoice, seluruh transaksi penerbitan ditolak (`SRS-09`, tidak ada stok negatif).

## Konsekuensi

Positif:
- Pemilik langsung melihat stok bahan yang sudah terpakai untuk pesanan yang sedang berjalan, menghindari penjualan ganda atas stok yang sama.
- Tidak memerlukan status pengiriman baru di luar siklus status invoice SRS (`Draft -> Belum Dibayar -> Lunas / Batal`).
- Constraint unik pada `(profile_id, ingredient_id, source_type, source_id)` menutup risiko pengurangan ganda akibat retry HTTP.

Negatif dan mitigasi:
- Jika pesanan batal setelah invoice terbit, backend wajib menjalankan mutasi pemulihan stok dalam satu transaksi database bersama perubahan status ke `cancelled`. Logika tersebut diuji eksplisit pada kartu API invoice (`#8`).
