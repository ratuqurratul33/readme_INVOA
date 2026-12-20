# INVOA AGENT

**INVOA AGENT (Invoice Automation Agent)** adalah aplikasi web untuk membantu pemilik UMKM kecil mengelola invoice, pembayaran, pengeluaran, menu, stok bahan, dan HPP dalam satu alur. Produk dirancang untuk kedai kopi kecil sebagai pengguna awal dan dapat diakses melalui web responsif.

## Cara kerja

Pengguna dapat memasukkan data dengan tiga cara: **form manual**, **upload CSV pada menu terkait**, atau **chatbot AI** yang selalu tersedia melalui avatar aplikasi. AI membantu membaca data, menyiapkan draft, menghitung, dan memberi saran. Setiap tindakan yang mengubah data ditampilkan untuk diperiksa dan disetujui pengguna terlebih dahulu.

## Fitur utama

- **Invoice dan kwitansi:** buat invoice manual atau draft lewat AI. Invoice yang belum dibayar tidak menambah pemasukan. Setelah pembayaran penuh dikonfirmasi, invoice tetap tersimpan dengan status **Lunas**, kas bertambah satu kali, dan kwitansi dibuat sebagai bukti bayar terpisah. Transaksi tunai dapat langsung membuat invoice lunas beserta kwitansi.
- **Pengeluaran dan stok:** catat biaya operasional atau pembelian bahan. Pembelian bahan menambah stok dan mencatat harga beli terbaru. Bon dapat dibaca dengan OCR menjadi draft yang bisa dikoreksi sebelum disimpan.
- **Menu dan HPP:** kelola resep, komponen, kemasan, harga jual, serta ketersediaan menu. HPP memakai harga dasar bahan yang disetujui pemilik. Jika harga pembelian berubah, AI menampilkan peringatan dan simulasi; HPP aktif berubah hanya setelah persetujuan terpisah.
- **Food cost dan harga jual:** `food cost = HPP per porsi ÷ harga jual per porsi × 100%`. Aplikasi memperlihatkan rincian perhitungan agar pemilik dapat berdiskusi dengan AI tentang pilihan harga.
- **Campaign dan diskon:** diskon berlaku per item invoice. Pajak bersifat opsional dan dihitung setelah diskon.
- **Impor CSV berbantuan AI:** tersedia pada menu pelanggan, bahan/stok, menu/resep, invoice, dan pengeluaran. Pengguna meninjau pemetaan kolom, duplikat, error, dan dampak data sebelum impor.

Dashboard utama berfokus pada **pemasukan yang sudah diterima, pengeluaran, kas, serta status invoice**. Detail stok, HPP, dan food cost berada pada menu masing-masing.

## Contoh alur demo

Impor CSV bahan dan resep → unggah bon pembelian → periksa hasil OCR → stok dan harga beli diperbarui → AI menjelaskan simulasi perubahan HPP/food cost → pemilik memutuskan perubahan harga → buat invoice → terima pembayaran → terbitkan kwitansi.

## Dokumen produk

- [PRD](PRD-INVOA-AGENT.md)
- [SRS](SRS-INVOA-AGENT.md)

PRD menjadi acuan cakupan produk; SRS merinci kebutuhan sistemnya. Repositori ini berisi dokumen produk, sehingga petunjuk menjalankan aplikasi akan ditambahkan pada repositori kode aplikasi ketika implementasinya tersedia.
