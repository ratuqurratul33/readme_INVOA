# Kanban INVOA Agent

**Status** Revisi target 100%, menunggu persetujuan Ratu sebelum 14 kartu diberikan untuk Backlog GitHub.

Repo tujuan [readme_INVOA](https://github.com/ratuqurratul33/readme_INVOA). Acuan [PRD](PRD-INVOA-AGENT.md) dan [SRS](SRS-INVOA-AGENT.md).

**Kolom board** Backlog → Siap Dikerjakan → Dikerjakan → Review & Uji → Selesai. Tandai kartu terhambat dan cantumkan kartu yang perlu selesai dulu. Semua kartu mulai di Backlog sampai PIC mengonfirmasi statusnya.

## Target internal 31 Desember 2026, 23.59 WIB

Aplikasi **100%** berarti seluruh fungsi rilis lomba yang ditetapkan di PRD dan SRS terintegrasi, lulus uji, dan dapat digunakan dari URL publik dengan akun dan data sintetis. Tanggal 31 Desember menjadi tenggat rilis aplikasi. Pekerjaan Januari berfokus pada berkas Preliminary, rekaman video, dan pemeriksaan akhir.

- **Alur 1** Agen membaca data dan memanggil kalkulator → pengguna meninjau pembelian → persetujuan mengubah kas dan stok sekali → harga beli baru memicu simulasi → perubahan HPP aktif memerlukan persetujuan terpisah.
- **Alur 2** Invoice diterbitkan → kas tetap → pembayaran penuh dikonfirmasi → kas bertambah sekali dan kwitansi tersedia.
- **Uji minimum** Pembatalan, klik ganda, angka pembanding manual, dan akses ulang URL dari browser baru.
- **Cakupan lengkap** Tujuh menu responsif dan panel agen persisten. Form manual, draft agen untuk invoice dan pengeluaran, impor CSV berbantuan AI di pelanggan, bahan/stok, menu/resep, invoice, dan pengeluaran, serta OCR bon. Invoice, PDF invoice/kwitansi, pembayaran penuh dan tunai, campaign/diskon per item, pajak opsional, HPP, stok, dashboard dan laporan kas.

## Timeline kerja paralel

| Tanggal | Ratu | Rizkia | Salma | Raka |
|---|---|---|---|---|
| 22–24 Des | Kunci cakupan, payload tool dan skenario uji | Kontrak API, sesi, aturan transaksi dan stok | Rancang tujuh menu, komponen, pratinjau unggahan | Migrasi, seed, preview dan contoh CSV/bon |
| 25–26 Des | Tool baca/hitung, draft dan panel persetujuan | API pembelian, persetujuan, data master dan audit | Bangun layar inti dan komponen impor bersama | Kalkulator HPP, parser CSV dan integrasi OCR |
| 27–28 Des | Hubungkan draft invoice/pengeluaran dan pemetaan CSV berbantuan AI | Invoice, pembayaran, kwitansi, transaksi tunai dan laporan kas | Hubungkan layar inti dan pratinjau CSV/OCR | Hubungkan CSV semua menu dan OCR ke kontrak impor/pembelian |
| 29 Des | Uji tool calling, revisi, pembatalan dan persetujuan | Selesaikan PDF, campaign/diskon dan pajak. Jalankan uji transaksi | Sambungkan seluruh menu, form dan panel agen | Gabungkan modul, deploy kandidat rilis dan cocokkan hasil seed |
| 30–31 Des | Pimpin uji seluruh cakupan, tutup temuan, dan catat versi rilis | Perbaiki temuan transaksi, persetujuan dan keamanan | Perbaiki temuan UI dan responsif | Deploy versi final dan uji URL publik dari browser baru |
| 1–3 Jan | Proposal, README, surat dan rekam video satu take | Serahkan bukti transaksi dan pengujian | Buat poster serta QR preview tanpa login | Serahkan bukti deployment dan bantu latihan demo |
| 4–6 Jan | Registrasi paling lambat 4 Jan 23.59 WIB, finalisasi berkas 5 Jan, submit sebelum 6 Jan 23.59 WIB | Uji regresi | Finalisasi poster/QR dan cek UI | Cek URL, repo, seed, dan dukung rekaman demo |

**Dependensi utama.** Ratu/Rizkia/Salma/Raka menyepakati payload pada kartu 1. Skema dan seed (2) menopang API dan kalkulator (4, 5, 7). Panel agen (6) perlu kontrak dan kemudian API/kalkulator nyata. Integrasi layar (8) menyusul API (4, 5, 7). Deployment dan uji akhir (9, 10) memerlukan modul gabungan. Setiap PIC memberi bukti uji dan bahan dokumentasi kepada Ratu.

**Risiko jadwal.** OCR, CSV lima jenis data, PDF, campaign dan tujuh menu berjalan paralel. Gunakan ulang pratinjau impor, persetujuan, dan layanan transaksi. Jika pada 28 Desember ada modul tanpa integrasi yang bisa diuji, Ratu mencatat pemilik, langkah pemulihan dan waktu uji ulang. Status 100% hanya dicatat setelah seluruh cakupan lulus.

## Checklist Ratu sebagai ketua

### Sebelum implementasi

- [ ] Catat repo kode, branch utama, URL preview dan akun GitHub tiap PIC. Cek tiap anggota bisa membuka repo dan membuat PR.
- [ ] Tetapkan satu skenario demo dan satu dataset pembanding. Sepakati nominal, satuan dasar, aturan pembulatan dan kondisi awal kas/stok.
- [ ] Putuskan kapan stok berkurang pada invoice bersama Rizkia dan Raka. Catat hubungan dengan pembatalan dan buat satu uji untuk membuktikan stok berkurang sekali.
- [ ] Kunci kontrak antarmodul di bawah. Simpan minimal satu contoh respons sukses dan satu respons gagal agar Salma dan Ratu bisa mulai sebelum backend siap.
- [ ] Beri tiap kartu satu PIC, reviewer, tanggal target, dependensi, dan link PR atau bukti uji. PIC memecah kartu terlalu besar menjadi hasil yang bisa diverifikasi sendiri.

### Saat koordinasi

- [ ] Minta tiap PIC memperbarui tiga hal di kartu setiap hari: hasil terakhir, pekerjaan berikutnya, dan hambatan beserta orang yang dibutuhkan.
- [ ] Jika kartu terhambat, catat keputusan yang diperlukan dan pemiliknya. Ratu mengatur pengganti sementara, misalnya frontend memakai contoh respons yang sudah disepakati.
- [ ] Cek serah terima 24 Des (kontrak dan preview), 26 Des (pembelian dan kalkulator), 28 Des (integrasi unggahan dan alur transaksi), 29 Des (kandidat lengkap), dan 31 Des (uji rilis di deployment).
- [ ] Sebelum memindahkan kartu ke Selesai, cek link PR, hasil uji, dan penerimaan oleh orang yang memakai keluaran tersebut. Catat bug tersisa dalam kartu tersendiri.

## Pembagian teknis dan checklist per PIC

### Ratu — AI Agent, panel agen, dokumentasi dan koordinasi

- [ ] Susun tool baca bahan dan harga, baca resep/menu terdampak, simulasi HPP, dan buat draft pembelian. Setiap tool punya tujuan, input wajib, respons dan pesan gagal. Gunakan kalkulator Raka untuk angka yang tampil.
- [ ] Jalankan alur agen dari satu instruksi pembelian. Agen mencari bahan, mengklarifikasi jika ada beberapa kandidat, menyusun draft, dan menampilkan hasil tool serta langkah berikutnya.
- [ ] Buat panel dengan status memuat, menunggu persetujuan, berhasil dan gagal. Tampilkan kuantitas, dampak kas/stok, HPP aktif dan simulasi saat relevan. Simpan memanggil API Rizkia, Ubah membuat pratinjau baru, Batal menutup rencana.
- [ ] Uji kondisi bahan ambigu, model gagal, dan rencana kedaluwarsa. Catat pesan dan tindakan pemulihan yang dilihat pengguna.
- [ ] Siapkan README dan draf proposal berdasarkan arsitektur yang sudah berjalan. Minta Rizkia mengirim bukti transaksi, Salma tangkapan layar, dan Raka perintah instalasi serta URL.

**Serah terima ke Salma dan Rizkia.** Komponen panel yang siap dipasang, contoh payload tool dan draft, serta rekaman alur persetujuan. Rizkia mengecek integrasi API. Salma mengecek pola visual dan perilaku panel pada ponsel.

### Rizkia — API bisnis, keamanan dan konsistensi transaksi

- [ ] Terapkan validasi sesi/pemilik profil dan input pada API baca, draft, persetujuan, penerbitan serta pembayaran. Tetapkan kode error yang dipakai frontend.
- [ ] Simpan draft pembelian sebagai rencana dengan ID, versi, status dan profil. Saat disetujui, validasi ulang lalu simpan pembelian, mutasi kas/stok, harga beli terakhir dan audit secara atomik.
- [ ] Gunakan persetujuan terpisah untuk mengubah harga dasar HPP. Uji pembatalan, revisi, versi kedaluwarsa, pengiriman ulang, dan transaksi lebih dari saldo yang diizinkan.
- [ ] Implementasikan penerbitan invoice dan pembayaran penuh. Uji bahwa invoice terbit belum menambah kas dan dua percobaan pembayaran hanya menghasilkan satu pembayaran, satu mutasi kas dan satu kwitansi terkait.
- [ ] Kirim ke tim contoh respons sukses/gagal dan bukti nilai kas, stok, serta status invoice sebelum dan sesudah aksi.

**Serah terima ke Ratu dan Salma.** API yang bisa dipanggil dengan akun demo, contoh request/response, dan daftar kode error. Raka mengecek keterkaitan transaksi dengan skema dan seed.

### Salma — desain dan frontend aplikasi

- [ ] Tetapkan navigasi dan komponen bersama untuk tombol, form, status, format rupiah dan pesan gagal. Sediakan tempat panel agen pada layout aplikasi.
- [ ] Sambungkan Pengeluaran dengan form pembelian dan status transaksi. Sambungkan Menu & HPP dengan rincian resep, harga dasar aktif, harga beli terakhir dan simulasi.
- [ ] Sambungkan Invoice dan Dashboard, serta lengkapi Bahan & Stok, Kas & Laporan, dan Campaign & Diskon. Pasang pratinjau CSV/OCR dan panel agen sesuai menu terkait.
- [ ] Uji tujuh layar dengan data demo pada desktop dan ponsel. Cek loading, data kosong, input salah, klik ganda, retry, serta tampilan setelah transaksi berhasil.
- [ ] Simpan tangkapan layar sebagai bukti untuk Ratu dan bahan poster. Pada Januari, cek QR langsung membuka preview publik tanpa login.

**Serah terima ke Ratu.** Tujuh layar yang bisa diuji dari preview, komponen bersama dan tangkapan layar. Ratu menjalankan skenario dari sudut pandang pemilik kedai.

### Raka — data, kalkulator, integrasi dan deployment

- [ ] Sepakati skema bersama Rizkia untuk profil, bahan/harga, resep, kas, stok, invoice, pembayaran, kwitansi dan audit. Siapkan migrasi dan seed Kedai Kopi Senja yang dapat dijalankan ulang di lingkungan demo.
- [ ] Sediakan kalkulator server yang mengembalikan rincian bahan, biaya per satuan, HPP per porsi dan food cost aktif serta simulasi. Catat aturan satuan/pembulatan dan sertakan hitungan manual pembanding.
- [ ] Siapkan preview Vercel dan database demo, dokumentasikan nama variabel lingkungan dan langkah migrasi/seed. Uji akses dan alur inti dari browser baru.
- [ ] Siapkan dataset cadangan atau prosedur reset untuk latihan supaya percobaan sebelumnya bisa dipulihkan. Catat versi deployment yang lolos uji.
- [ ] Sebelum kandidat rilis 29 Desember, sambungkan OCR ke draft pembelian dan CSV ke pratinjau pelanggan, bahan/stok, menu/resep, invoice, dan pengeluaran. Koordinasikan payload dengan Salma, pemetaan AI dengan Ratu, dan penyimpanan dengan Rizkia.

**Serah terima ke Rizkia dan Ratu.** Skema, seed, kontrak kalkulator, hitungan pembanding, URL preview dan langkah menjalankan ulang demo.

## Kontrak yang dikunci bersama

| Antarmuka | Pemilik → pemakai | Minimum yang disepakati |
|---|---|---|
| Kalkulator HPP | Raka → Rizkia, Ratu, Salma | ID menu, harga simulasi, satuan dan rincian biaya. Respons memisahkan HPP dan food cost aktif dari simulasi. |
| Draft dan persetujuan | Rizkia → Ratu, Salma | ID dan versi rencana, ringkasan dampak, aksi Simpan/Ubah/Batal, status dan error. Identitas pemilik diambil dari sesi server. |
| Invoice dan dashboard | Rizkia → Salma | Total, status invoice, referensi kwitansi, saldo kas dan ringkasan. Tentukan kapan UI memuat ulang setelah mutasi. |
| Preview dan seed | Raka → seluruh tim | URL, versi, cara masuk akun demo, keadaan awal, cara reset dan bukti hasil smoke test. |

## Checklist penerimaan 31 Desember

Gunakan satu seed yang disepakati. Contoh pembanding awal untuk divalidasi tim adalah saldo Rp1.000.000, gula 5 kg, harga dasar Rp15.000/kg, dan pembelian 10 kg senilai Rp175.000.

- [ ] **Ratu** membuka URL publik dari browser baru, masuk dengan akun demo, dan memperlihatkan agen memanggil tool baca serta hitung. Lampirkan tangkapan layar atau rekaman.
- [ ] **Rizkia** membuktikan pratinjau dan Batal mempertahankan kas Rp1.000.000 dan stok 5 kg. Setelah Simpan, kas Rp825.000 dan stok 15 kg. Percobaan kedua menghasilkan saldo dan stok yang sama.
- [ ] **Raka** mencocokkan harga beli simulasi Rp17.500/kg dengan hitungan manual. Harga dasar tetap Rp15.000/kg sampai aksi pembaruan disetujui. Angka HPP dan food cost cocok dengan resep seed.
- [ ] **Salma** memastikan tujuh menu responsif dan status serta angka tetap konsisten setelah halaman dimuat ulang. Uji form manual dan unggahan dari viewport ponsel.
- [ ] **Rizkia dan Salma** menerbitkan satu invoice. Saldo tetap, lalu naik tepat sebesar total invoice setelah pembayaran penuh. Invoice tetap tersedia dan bisa dirujuk dari kwitansi.
- [ ] **Rizkia dan Salma** menguji transaksi tunai, unduhan kedua PDF, periode campaign, diskon efektif per item, dan pajak setelah diskon.
- [ ] **Raka, Salma, dan Ratu** menguji satu CSV per jenis data, termasuk baris gagal, duplikat, pemetaan AI, dan konfirmasi. Invoice historis lunas yang diimpor mempertahankan saldo. Uji OCR bon dari unggah hingga konfirmasi pembelian.
- [ ] **Ratu dan Rizkia** menguji draft invoice/pengeluaran lewat agen, revisi, draft kedaluwarsa, pembatalan, klik ulang dan persetujuan harga dasar serta harga jual yang sesuai tindakan.
- [ ] **Ratu** menautkan PR, bukti uji dan versi deployment ke kartu milestone. Jika ada skenario wajib gagal, catat tiket perbaikan, PIC, dan waktu uji ulang.

## Draf 14 kartu untuk ditinjau sebelum masuk GitHub

### 1. Kontrak alur demo dan koordinasi

**PIC** Ratu · **Target** 23 Des 2026 (WIB)

Kunci skenario Kedai Kopi Senja. sepakati payload tool, draft, persetujuan dan respons error bersama Rizkia, Raka dan Salma. Catat dependensi dan pemilik keputusan waktu pengurangan stok invoice.

- [ ] Semua PIC dapat mulai dari contoh payload yang sama.

### 2. Database, seed, dan preview Vercel

**PIC** Raka · **Target** 24 Des 2026 (WIB)

Siapkan migrasi PostgreSQL dan seed pelanggan, gula, resep, menu dan kas. Siapkan env server dan deployment preview.

- [ ] Seed bisa diulang dan preview dapat membaca dataset sintetis.

### 3. Desain layar inti dan komponen bersama

**PIC** Salma · **Target** 24 Des 2026 (WIB)

Buat layout responsif, navigasi, form dan pola status untuk Dashboard, Pengeluaran, Menu & HPP, Invoice. Beri Ratu komponen visual panel agen.

- [ ] Layar dapat dinavigasi dan pola UI disepakati.

### 4. API pembelian dan persetujuan server

**PIC** Rizkia · **Target** 26 Des 2026 (WIB)

Validasi sesi/profil dan versi draft. Simpan pembelian, kas, stok, riwayat harga dan audit secara atomik. Amankan retry dengan idempotensi.

- [ ] Batal tidak mengubah saldo/stok. dua kali Simpan menghasilkan satu transaksi.

### 5. Kalkulator HPP dan food cost

**PIC** Raka · **Target** 26 Des 2026 (WIB)

Normalisasi satuan, kalkulasi biaya resep per porsi dan food cost. Sediakan hasil aktif dan simulasi yang dipakai UI dan tool agen.

- [ ] Angka cocok dengan hitungan manual. simulasi memakai harga beli baru tanpa mengubah harga dasar.

### 6. Tool calling dan panel persetujuan

**PIC** Ratu · **Target** 28 Des 2026 (WIB)

Hubungkan tool baca bahan, stok dan resep, tool hitung HPP, dan pembuatan draft pembelian. Tampilkan tahapan, dampak, Simpan/Ubah/Batal dan riwayat tool. panggil API persetujuan dari UI.

- [ ] Demo memperlihatkan minimal dua tool sungguhan dan perubahan data baru terjadi setelah persetujuan.

### 7. API invoice, pembayaran penuh, dan kwitansi

**PIC** Rizkia · **Target** 29 Des 2026 (WIB)

Sediakan terbit invoice, konfirmasi pembayaran penuh, referensi kwitansi dan ringkasan kas. Sediakan persetujuan terpisah untuk pembaruan harga dasar HPP.

- [ ] Invoice belum dibayar tidak menambah kas. pembayaran menambah kas sekali dan menghasilkan bukti bayar terpisah.

### 8. Sambungkan tujuh menu ke API

**PIC** Salma · **Target** 29 Des 2026 (WIB)

Integrasikan tujuh menu dan panel agen. Lengkapi form, pratinjau CSV/OCR, HPP aktif/simulasi, invoice, laporan kas dan campaign. Sertakan loading, error dan konfirmasi.

- [ ] Tujuh menu memakai API nyata dan aksi utama bisa dipakai pada ponsel.

### 9. Integrasi dan validasi deployment

**PIC** Raka · **Target** 30 Des 2026 (WIB)

Deploy versi gabungan. uji dari browser baru dengan seed demo. Cek env, migrasi, akses akun, angka kas/stok/HPP dan jalur pembayaran.

- [ ] URL publik terbuka dan hasil smoke test tercatat.

### 10. Uji dan kunci milestone aplikasi 100%

**PIC** Ratu · **Target** 31 Des 2026 (WIB)

Jalankan checklist penerimaan seluruh cakupan dan dokumentasikan hasil per modul. Koordinasikan perbaikan dengan PIC dan catat versi deployment yang diterima.

- [ ] Seluruh checklist penerimaan lulus di URL publik dan versi rilis tercatat.

### 11. Integrasikan OCR dan CSV seluruh jenis data

**PIC** Raka · **Target** 28 Des 2026 (WIB)

Integrasikan OCR menjadi draft pembelian yang bisa diedit. Sediakan CSV dengan pemetaan AI dan pratinjau untuk pelanggan, bahan/stok, menu/resep, invoice dan pengeluaran. Gunakan layanan aplikasi dan persetujuan yang sama.

- [ ] Bon dan lima contoh CSV bisa ditinjau, dikoreksi dan dikonfirmasi. Duplikat, error, dan dampak impor terlihat pada pratinjau.

### 12. Lengkapi transaksi dan aturan invoice

**PIC** Rizkia · **Target** 29 Des 2026 (WIB)

Selesaikan PDF invoice/kwitansi, tunai langsung, campaign, diskon per item dan pajak opsional. Sinkronkan dengan UI Salma dan uji regresi kas.

- [ ] Dokumen dapat diunduh dan hitungan invoice sesuai data uji.

### 13. Poster dan QR preview

**PIC** Salma · **Target** 4 Jan 2027 (WIB)

Buat poster 1080×1350 memakai tampilan rilis aplikasi dan QR ke preview tanpa login.

- [ ] Poster dan alur inti diuji dari browser baru. QR mengarah ke preview publik.

### 14. Finalisasi berkas Preliminary

**PIC** Ratu · **Target** 5 Jan 2027 (WIB)

Rakit proposal maks. 10 halaman isi dengan daftar pustaka IEEE, surat orisinalitas, README final, dan video demo 90 detik–3 menit satu take. Cek registrasi sebelum 4 Januari pukul 23.59 WIB dan siapkan submission sebelum 6 Januari pukul 23.59 WIB.

- [ ] Seluruh tautan, QR, repo publik, live app, proposal, poster, surat dan video sudah diperiksa.

