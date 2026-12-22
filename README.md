# INVOA AGENT

**INVOA AGENT (Invoice Automation Agent)** adalah aplikasi web untuk membantu pemilik UMKM kecil mengelola invoice, pembayaran, pengeluaran, menu, stok bahan, dan HPP dalam satu alur. Studi kasusnya **Mochi Hipud**, yang sudah memiliki kalkulator perhitungan menu dan website menu menurut informasi tim. INVOA merencanakan perluasan ke pembelian, stok, kas, invoice, dan simulasi keputusan harga dengan persetujuan pemilik.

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

Gunakan profil demo Mochi Hipud dengan satu menu mochi dan data biaya sintetis → impor CSV bahan/resep → unggah bon sintetis → periksa dan setujui pembelian → lihat simulasi HPP dan food cost → setujui perubahan harga secara terpisah jika diperlukan → terbitkan invoice → terima pembayaran → unduh kwitansi.

## Stack web dan cara mulai

| Kebutuhan | Stack | Peran |
|---|---|---|
| Tampilan web | Next.js App Router, React, TypeScript, Tailwind CSS | Tujuh menu responsif, panel agen dan halaman preview QR. |
| Backend | Next.js Route Handlers dengan runtime Node.js | UI dan API dikembangkan bersama dalam satu repo aplikasi. Server menangani sesi, alat agen, CSV, PDF, transaksi dan audit. |
| Database, login, berkas | Supabase PostgreSQL, Auth dan Storage | Data transaksi persisten, akun demo dan penyimpanan privat untuk bon yang perlu disimpan. Migrasi SQL merekam perubahan skema. |
| AI dan OCR | API model dari backend | Uji satu penyedia yang mendukung tool calling dan input gambar. Hasil baca menjadi draft. Angka transaksi dan HPP dihitung server. |
| Hosting | Vercel terhubung ke repo GitHub | Deploy frontend dan API bersama serta buat preview untuk review. |

[Next.js di Vercel](https://vercel.com/docs/frameworks/full-stack/nextjs) · [Integrasi Supabase dan Vercel](https://supabase.com/docs/guides/integrations/vercel-marketplace)

1. **Buat repo kode** dari template Next.js + Supabase, gunakan npm dan commit lockfile. Jalankan `npm install` dan `npm run dev` setelah scaffold dan konfigurasi tersedia.
2. **Siapkan data** di Supabase. Raka dan Rizkia menyusun migrasi skema, aturan akses, dan transaksi. Raka membuat seed sintetis Mochi Hipud dan contoh CSV/bon. Minta tautan atau file kalkulator dan website menu untuk memeriksa format, rumus, serta satuan sebelum adaptasi data.
3. **Atur environment.** Catat di `.env.example` nama variabel Supabase URL dan publishable key. Taruh kunci model dan kredensial database/server yang diperlukan pada environment server. Gunakan konfigurasi terpisah untuk preview dan rilis.
4. **Bangun satu alur utuh dahulu.** Login → baca resep → draft pembelian → persetujuan → transaksi dan simulasi HPP. Gunakan kalkulator yang sama untuk UI dan agen, kemudian lanjutkan invoice, OCR, CSV dan fitur rilis lain.
5. **Deploy dan verifikasi.** Salma menghubungkan repo kode ke Vercel, mengatur environment, dan deploy preview. Raka menyerahkan commit serta petunjuk migrasi/seed. Ratu menguji QR/URL dari browser baru, memeriksa akun demo dan menyetujui rilis setelah semua uji lulus.

## Dokumen produk

- [PRD](PRD-INVOA-AGENT.md)
- [SRS](SRS-INVOA-AGENT.md)

PRD menetapkan cakupan dan SRS merinci kebutuhan sistem. Lihat [FRS](FRS-INVOA-AGENT.md), [NFR](NFR-INVOA-AGENT.md), dan [Kanban](KANBAN-INVOA.md) untuk skenario uji, target mutu, dan pembagian kerja. Workspace ini berisi spesifikasi, sehingga instruksi setup di atas menjadi rencana untuk repo kode aplikasi.
