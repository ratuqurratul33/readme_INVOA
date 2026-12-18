# Requirement MVP ArusLaba Agent dan Pembagian Tim

## 1. Sasaran produk

Bangun aplikasi web untuk pemilik kedai kopi kecil. Alur demo utama: catat pembelian bahan → stok dan harga bahan berubah → HPP serta margin menu dihitung ulang → AI menjelaskan dampak dan menyarankan harga → pemilik menyetujui atau menolak perubahan.

MVP harus berupa aplikasi fungsional dengan frontend, API/backend, database, dan agen AI yang memanggil fungsi aplikasi. Aplikasi dapat dibuka melalui URL Vercel dengan akun demo dan data sintetis.

## 2. Fitur wajib MVP

1. **Akun demo dan profil usaha aktif.** Minimal satu profil Kedai Kopi Senja. Seluruh data terikat ke profil tersebut.
2. **Dashboard.** Tampilkan pemasukan, pengeluaran, saldo kas, produk dengan margin rendah, dan peringatan harga bahan.
3. **Data inti.** CRUD sederhana untuk bahan, produk/menu, resep, tempat kas, dan mitra. Sediakan data awal agar juri dapat langsung mencoba.
4. **Pembelian bahan.** Form berisi bahan, jumlah, harga total, supplier, tanggal, dan kas sumber. Setelah disimpan, stok bertambah, kas berkurang, harga bahan diperbarui, dan HPP menu terkait dihitung ulang.
5. **Penjualan sederhana.** Catat penjualan produk beserta jumlah dan kas tujuan. Stok bahan berkurang sesuai resep, kas bertambah, dan margin penjualan dapat dihitung.
6. **Analisis HPP dan harga.** Tampilkan biaya bahan per resep, HPP per menu, harga jual, margin saat ini, margin target, dan simulasi harga baru. Rumus dan asumsi ditampilkan jelas.
7. **Agen AI dengan aksi nyata.** Contoh perintah: “Catat pembelian gula 10 kg seharga Rp175.000 dari kas BCA, lalu jelaskan dampaknya pada Es Kopi Susu.” Agen mencari bahan, kas, dan resep dari database; menyusun langkah; memanggil fungsi perhitungan; lalu menampilkan rencana perubahan.
8. **Gerbang persetujuan.** Sebelum transaksi atau harga diubah, pengguna melihat ringkasan dampak dan memilih Simpan, Ubah, atau Batal. Setelah disetujui, perubahan terkait dijalankan sebagai satu transaksi database dan dicatat dalam log aktivitas.
9. **Penanganan kesalahan.** Validasi input, pesan ketika data tidak ditemukan atau saldo/stok tidak mencukupi, serta pencegahan penyimpanan ganda.

## 3. Batas MVP

Invoice PDF, OCR bon, CSV, pajak, multi-profil penuh, dan pengiriman WhatsApp/email masuk roadmap setelah alur utama stabil. Pada lomba, satu alur end-to-end yang berjalan dan dapat diuji lebih penting daripada banyak layar yang belum terhubung.

## 4. Arsitektur agar bisa diunggah ke Vercel

- **Frontend:** Next.js + TypeScript, di-deploy sebagai satu proyek Vercel.
- **Backend:** Next.js Route Handlers atau Server Actions pada proyek yang sama. Jangan mengandalkan proses server yang harus hidup terus-menerus.
- **Database:** PostgreSQL terkelola yang dapat diakses dari Vercel, misalnya Neon atau Supabase. Data persisten tidak disimpan di filesystem Vercel.
- **AI:** panggil API model dari server, simpan API key sebagai environment variable Vercel, dan batasi fungsi yang boleh dipanggil agen.
- **Autentikasi:** akun demo dengan akses ke data sintetis; kredensial demo dijelaskan di README. Rahasia tidak masuk repositori.
- **Deploy:** repository GitHub publik terhubung ke Vercel; build harus berhasil dan URL produksi dapat dibuka. Siapkan `.env.example`, migrasi database, dan seed data demo.

Alur teknis: UI → API aplikasi → validasi dan database → fungsi agen/perhitungan → pratinjau perubahan → persetujuan pengguna → transaksi database → dashboard terbaru.

## 5. Pembagian kerja empat orang

| Anggota | Tanggung jawab utama | Hasil yang harus diserahkan |
|---|---|---|
| **Rizikia — DC / dokumentasi dan koordinasi** | Mengelola requirement, scope, jadwal, pembagian tugas, proposal teknis, README, poster/video demo, dan pemeriksaan kesesuaian guidebook. | Requirement final, proposal, README, naskah demo, daftar pengujian dan berkas pengumpulan. |
| **Ratu — AI** | Merancang alur agen, daftar tools yang diizinkan, pemecahan tugas, permintaan persetujuan, respons berbasis data, dan log aktivitas AI. | Endpoint agen yang dapat mencari data, menghitung dampak, menyiapkan aksi, serta mengeksekusi aksi hanya setelah persetujuan. |
| **Raka — data dan backend** | Merancang skema database, migrasi, seed demo, API transaksi, rumus HPP/margin, validasi, serta konsistensi stok dan kas. | Database dan API yang stabil, data demo, fungsi perhitungan, serta transaksi yang aman dari penyimpanan ganda. |
| **Salma — frontend dan desain** | Mendesain alur pengguna dan membangun halaman responsive: dashboard, bahan, resep, transaksi, analisis harga, serta panel agen dan persetujuan. | Desain antarmuka dan implementasi Next.js yang terhubung ke API, termasuk state loading/error/sukses. |

“DC” di sini ditafsirkan sebagai dokumentasi dan koordinasi. Jika maksudnya berbeda, penugasan Rizikia dapat disesuaikan tanpa mengubah pembagian teknis lainnya.

## 6. Kontrak integrasi antartim

- **Raka dan Ratu:** sepakati nama fungsi agen, bentuk input/output, aturan validasi, dan transaksi persetujuan sebelum implementasi paralel.
- **Raka dan Salma:** sepakati endpoint, tipe data, status error, dan contoh respons API.
- **Ratu dan Salma:** sepakati format rencana agen, tampilan dampak sebelum/sesudah, dan tombol persetujuan.
- **Rizikia dengan semua anggota:** jaga scope MVP, dokumentasikan keputusan, dan pastikan demo memakai versi yang sama dengan deployment.

## 7. Kriteria selesai

- URL Vercel dapat dibuka tanpa hambatan; akun demo berfungsi.
- Satu pembelian bahan dapat diproses manual dan melalui agen setelah persetujuan.
- Setelah pembelian, stok, kas, HPP, margin, dan dashboard menunjukkan angka yang konsisten.
- Perintah agen menunjukkan pemanggilan fungsi/data yang nyata dan jejak tindakannya.
- Batal tidak mengubah data; Simpan tidak menghasilkan transaksi ganda.
- Repositori berisi README, `.env.example`, migrasi, seed, dan petunjuk menjalankan aplikasi.
- Video demo menunjukkan alur pengguna, aksi agen, dan persetujuan manusia pada aplikasi yang sama dengan URL deployment.

