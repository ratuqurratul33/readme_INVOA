# INVOA Agent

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

## Struktur proyek dan stack

| Kebutuhan | Stack | Peran |
|---|---|---|
| Tampilan web | React, Vite, React Router | UI dan integrasi API. |
| Backend | Rust, Tokio, Axum | API, business logic, validasi, dan keamanan server. |
| Database | Konfigurasi `DATABASE_URL` | Implementasi pool, migration, dan seed dikerjakan pada branch terkait. |

Struktur utama:

```text
backend/   Rust API dan modul backend
frontend/  React + Vite
docs/      Requirement dan spesifikasi
```

Data lokal tidak dibuat di branch `main`; seed dan fixture dikerjakan pada branch lain.

[Next.js di Vercel](https://vercel.com/docs/frameworks/full-stack/nextjs) · [Integrasi Supabase dan Vercel](https://supabase.com/docs/guides/integrations/vercel-marketplace)

1. Backend: `cd backend`, salin `.env.example` menjadi `.env`, lalu jalankan `cargo run`.
2. Frontend: `cd frontend`, jalankan `npm install`, lalu `npm run dev`.
3. Backend berjalan di `http://localhost:8080`; health check tersedia di `GET /health`.
4. Frontend membaca alamat API dari `VITE_API_BASE_URL`.

## Dokumen produk

- [PRD](PRD-INVOA-AGENT.md)
- [SRS](SRS-INVOA-AGENT.md)

PRD menetapkan cakupan dan SRS merinci kebutuhan sistem. Lihat [FRS](FRS-INVOA-AGENT.md), [NFR](NFR-INVOA-AGENT.md), dan [Kanban](KANBAN-INVOA.md) untuk skenario uji, target mutu, dan pembagian kerja. Workspace ini berisi spesifikasi, sehingga instruksi setup di atas menjadi rencana untuk repo kode aplikasi.

- [Spesifikasi halaman dan komponen menu 1–7](SPESIFIKASI-UI-INVOA.md)

- [Frontend Requirements](docs/requirements/fe-requirements.md)
- [Backend Requirements](docs/requirements/be-requirements.md)
