# Kanban INVOA Agent

**Status** Studi kasus Mochi Hipud. Stack rilis mengikuti SRS: backend Rust, frontend React/TypeScript, dan PostgreSQL. Pembagian teknis Ratu dan Rizkia telah diperbarui.

Repo tujuan [readme_INVOA](https://github.com/ratuqurratul33/readme_INVOA). Acuan [PRD](PRD-INVOA-AGENT.md) dan [SRS](SRS-INVOA-AGENT.md).

**Kolom board** Backlog → Ready → In progress → In review → Done. Kartu baru masuk Backlog. Pindahkan ke Ready setelah prasyarat untuk mulai tersedia, ke In progress saat PIC mulai, ke In review saat hasil siap diuji, dan ke Done setelah checklist lulus. Pertahankan status kartu yang sudah berjalan sesuai progres. Jika terhambat, catat dependensi pada kartu.

## Prioritas pertama dan alur sistem

Pembayaran dan pengeluaran terjadi di luar INVOA. Pengguna mencatat kas masuk atau keluar yang sudah terjadi. INVOA tidak mengirim uang, menagih lewat payment gateway, atau memproses pembayaran pihak ketiga. Backend Rust milik Ratu menghasilkan PDF invoice dan kwitansi untuk diunduh atau dicetak.

Menu Mitra menjadi tempat utama untuk mencari, menambah, dan mengelola pelanggan serta pemasok. Di formulir invoice, pengguna dapat memilih mitra atau menambah pelanggan tanpa meninggalkan draft. Mitra baru tersimpan di daftar yang sama dan langsung terpilih di invoice.

Urutan awal: sepakati kontrak Mitra dan aturan kas → buat API serta halaman Mitra → tambahkan pilihan dan tombol Tambah Mitra di invoice → terbitkan PDF invoice → catat kas masuk setelah pembayaran eksternal diterima → cetak kwitansi. Rizkia memegang kebijakan dan uji keamanan. Ratu mengintegrasikan kontrolnya ke backend Rust.

## Siapa mengerjakan apa

| PIC | Pekerjaan yang dimiliki | Hasil yang diserahkan | Kartu |
|---|---|---|---|
| **Ratu** | Memimpin tim dan membangun backend Rust. Menangani API bisnis, persetujuan, transaksi PostgreSQL, invoice, PDF, campaign, dan pajak. Memegang dokumentasi dan persetujuan rilis. | Endpoint, contoh respons sukses/gagal, bukti transaksi, hasil uji rilis, dan berkas lomba. | 1, 4, 7, 10, 12, 14 |
| **Rizkia** | Memegang keamanan aplikasi dan membangun AI Agent, tool calling, pemetaan CSV berbantuan AI, dan panel persetujuan React/TypeScript. | Kontrak tool, draft agen, panel siap dipasang Raka, dan bukti uji AI/HITL. | 6 |
| **Salma** | Mendesain dan mengimplementasikan tampilan delapan menu dengan React dan TypeScript, form, pratinjau unggahan, dan komponen responsif. Mereview hasil integrasi dari sisi UI/UX. Mengelola deployment frontend Vercel dan backend Rust serta membuat poster dan QR. | Halaman frontend dengan data contoh, implementasi status UI, dokumentasi props atau input/output komponen, URL Vercel, dan poster final. | 3, 9, 13 |
| **Raka** | Menangani skema, seed, kalkulator, OCR/CSV, dan integrasi delapan menu ke API dan panel agen. | Aplikasi terintegrasi, angka pembanding, langkah migrasi dan reset data demo untuk Salma. | 2, 5, 8, 11 |

**Contoh serah terima Pengeluaran.** Salma membuat form dan tampilan hasil. Ratu menyediakan endpoint draft dan persetujuan. Raka menghubungkan form ke endpoint dan menyegarkan saldo serta stok setelah berhasil. Rizkia menyediakan panel agen yang dapat membuat draft pembelian melalui API yang sama. Salma mereview tampilannya dan Ratu menerima hasil alur.

## Target internal 31 Desember 2026, 23.59 WIB

Aplikasi **100%** berarti seluruh fungsi rilis lomba yang ditetapkan di PRD dan SRS terintegrasi, lulus uji, dan dapat digunakan dari URL publik dengan akun dan data sintetis. Tanggal 31 Desember menjadi tenggat rilis aplikasi. Pekerjaan Januari berfokus pada berkas Preliminary, rekaman video, dan pemeriksaan akhir.

- **Alur 1** Agen membaca data dan memanggil kalkulator → pengguna meninjau pembelian → persetujuan mengubah kas dan stok sekali → harga beli baru memicu simulasi → perubahan HPP aktif memerlukan persetujuan terpisah.
- **Alur 2** Invoice diterbitkan → kas tetap → pembayaran penuh dikonfirmasi → kas bertambah sekali dan kwitansi tersedia.
- **Uji minimum** Pembatalan, klik ganda, angka pembanding manual, dan akses ulang URL dari browser baru.
- **Cakupan lengkap** Delapan menu responsif dan panel agen persisten. Form manual, draft agen untuk invoice dan pengeluaran, impor CSV berbantuan AI di pelanggan, bahan/stok, menu/resep, invoice, dan pengeluaran, serta OCR bon. Invoice, PDF invoice/kwitansi, pembayaran penuh dan tunai, campaign/diskon per item, pajak opsional, HPP, stok, dashboard dan laporan kas.

## Timeline kerja paralel

| Tanggal | Ratu | Rizkia | Salma | Raka |
|---|---|---|---|---|
| 22–24 Des | Kunci kontrak API Rust untuk Mitra, kas, dan invoice | Tetapkan kebijakan sesi dan akses profil. Sepakati kontrak tool serta skenario uji agen | Rancang delapan menu dan siapkan preview frontend | Migrasi, seed, dan contoh CSV/bon |
| 25–26 Des | API Mitra, pembelian, persetujuan, dan audit | Tool baca/hitung, draft, dan panel React/TypeScript | Serahkan Mitra dan form tambah pelanggan dari invoice terlebih dahulu, lalu empat tampilan inti dengan data contoh | Kalkulator HPP, parser CSV, OCR dan integrasi awal |
| 27–28 Des | Invoice, pembayaran, kwitansi, tunai, dan laporan kas | Draft invoice/pengeluaran, pemetaan CSV berbantuan AI, dan serah terima panel | Serahkan tiga menu pendukung dan pratinjau unggahan | Integrasikan Invoice dengan pemilihan dan penambahan Mitra, lalu Dashboard, panel agen, OCR dan CSV |
| 29 Des | Selesaikan PDF, campaign, diskon dan pajak. Uji transaksi | Uji tool calling, revisi, pembatalan, dan persetujuan | Deploy kandidat frontend dan backend. Review delapan menu | Tuntaskan integrasi dan serahkan commit serta langkah setup |
| 30–31 Des | Perbaiki temuan logika backend, pimpin uji penerimaan, dan setujui rilis | Perbaiki temuan keamanan, agen, dan panel persetujuan | Perbaiki UI, deploy final, dan cek log | Perbaiki integrasi serta verifikasi seed dan angka demo |
| 1–3 Jan | Proposal, README, surat, dan rekam video satu take | Serahkan bukti uji tool calling dan HITL | Buat poster serta QR preview tanpa login | Serahkan bukti data dan integrasi serta bantu latihan demo |
| 4–6 Jan | Registrasi paling lambat 4 Jan 23.59 WIB, finalisasi 5 Jan, submit sebelum 6 Jan 23.59 WIB | Uji regresi agen | Finalisasi poster/QR dan cek URL | Cek repo, seed, dan dukung rekaman demo |

**Dependensi utama.** Tim menyepakati payload di kartu 1. Skema dan seed (2) menopang API dan kalkulator (4, 5, 7). Salma menyerahkan UI dari kartu 3 secara bertahap pada 26 dan 28 Desember. Raka mulai kartu 8 begitu pasangan halaman dan API siap. Kartu 8 juga memakai panel Rizkia (6), alur OCR/CSV (11), dan PDF/campaign (12). Kandidat rilis (9) dan uji penerimaan (10) memakai modul gabungan. Setiap PIC memberikan bukti uji ke Ratu.

**Risiko jadwal.** OCR/CSV dan integrasi UI bertemu pada 28–29 Desember. Raka menyerahkan commit kandidat, kebutuhan variabel lingkungan, serta langkah migrasi dan seed kepada Salma. Salma menjalankan deployment dan Ratu memeriksa URL serta menyetujui rilis. Serah terima bertahap membuat Raka bisa menguji per fitur sejak 26 Desember. Jika halaman, endpoint, atau panel tertahan, Raka mencatat modul yang terhambat dan Ratu menindaklanjuti PIC yang menyediakannya. Status 100% hanya dicatat setelah seluruh cakupan lulus.

## Checklist Ratu sebagai ketua

### Sebelum implementasi

- [ ] Catat repo kode, branch utama, URL preview dan akun GitHub tiap PIC. Cek tiap anggota bisa membuka repo dan membuat PR.
- [ ] Tetapkan satu skenario demo dan satu dataset pembanding. Sepakati nominal, satuan dasar, aturan pembulatan dan kondisi awal kas/stok.
- [ ] Putuskan kapan stok berkurang pada invoice bersama Raka. Catat hubungan dengan pembatalan dan buat satu uji untuk membuktikan stok berkurang sekali.
- [ ] Kunci kontrak antarmodul di bawah. Simpan minimal satu contoh respons sukses dan satu respons gagal agar Salma dan Rizkia bisa mulai sebelum backend siap.
- [ ] Beri tiap kartu satu PIC, reviewer, tanggal target, dependensi, dan link PR atau bukti uji. PIC memecah kartu terlalu besar menjadi hasil yang bisa diverifikasi sendiri.

### Saat koordinasi

- [ ] Minta tiap PIC memperbarui tiga hal di kartu setiap hari: hasil terakhir, pekerjaan berikutnya, dan hambatan beserta orang yang dibutuhkan.
- [ ] Jika kartu terhambat, catat keputusan yang diperlukan dan pemiliknya. Ratu mengatur pengganti sementara, misalnya frontend memakai contoh respons yang sudah disepakati.
- [ ] Cek serah terima 24 Des (kontrak dan preview), 26 Des (API Mitra dan pembelian, kalkulator, Mitra dan empat tampilan inti), 28 Des (tiga tampilan pendukung, panel agen, API invoice, OCR/CSV), 29 Des (kandidat lengkap), dan 31 Des (uji rilis).
- [ ] Sebelum memindahkan kartu ke Selesai, cek link PR, hasil uji, dan penerimaan oleh orang yang memakai keluaran tersebut. Catat bug tersisa dalam kartu tersendiri.

## Pembagian teknis dan checklist per PIC

### Ratu — backend Rust, koordinasi, dan dokumentasi

- [ ] Implementasikan API Rust untuk Mitra dan kas. Terapkan kontrol sesi dari Rizkia, termasuk validasi sesi/pemilik profil dan input pada API baca, draft, persetujuan, penerbitan serta pembayaran. Tetapkan kode error yang dipakai frontend.
- [ ] Simpan draft pembelian sebagai rencana dengan ID, versi, status dan profil. Saat disetujui, validasi ulang lalu simpan pembelian, mutasi kas/stok, harga beli terakhir dan audit secara atomik.
- [ ] Gunakan persetujuan terpisah untuk mengubah harga dasar HPP. Uji pembatalan, revisi, versi kedaluwarsa, pengiriman ulang, dan transaksi lebih dari saldo yang diizinkan.
- [ ] Implementasikan penerbitan invoice dan pembayaran penuh. Uji bahwa invoice terbit belum menambah kas dan dua percobaan pembayaran hanya menghasilkan satu pembayaran, satu mutasi kas dan satu kwitansi terkait.
- [ ] Kirim ke tim contoh respons sukses/gagal dan bukti nilai kas, stok, serta status invoice sebelum dan sesudah aksi.

- [ ] Koordinasikan uji penerimaan dan persetujuan rilis. Susun README dan proposal dari hasil backend, bukti agen Rizkia, tampilan dan URL Salma, serta instruksi data Raka.

**Serah terima ke Rizkia, Raka, dan Salma.** API yang bisa dipanggil dengan akun demo, contoh request/response, dan daftar kode error. Raka mengecek keterkaitan transaksi dengan skema dan seed.

### Rizkia — keamanan, AI Agent dan panel React/TypeScript

- [ ] Miliki kebijakan keamanan sesi, hak akses profil, validasi input, pengelolaan rahasia, serta uji akses tanpa sesi dan lintas profil. Serahkan kontrol untuk endpoint kepada Ratu dan verifikasi penerapannya.
- [ ] Susun tool baca bahan dan harga, baca resep/menu terdampak, simulasi HPP, dan buat draft pembelian. Setiap tool punya tujuan, input wajib, respons dan pesan gagal. Gunakan kalkulator Raka untuk angka yang tampil.
- [ ] Jalankan alur agen dari satu instruksi pembelian. Agen mencari bahan, mengklarifikasi jika ada beberapa kandidat, menyusun draft, dan menampilkan hasil tool serta langkah berikutnya.
- [ ] Buat panel dengan status memuat, menunggu persetujuan, berhasil dan gagal. Tampilkan kuantitas, dampak kas/stok, HPP aktif dan simulasi saat relevan. Simpan memanggil API Rust Ratu, Ubah membuat pratinjau baru, Batal menutup rencana.
- [ ] Uji kondisi bahan ambigu, model gagal, dan rencana kedaluwarsa. Catat pesan dan tindakan pemulihan yang dilihat pengguna.
- [ ] Serahkan bukti tool calling, pemetaan CSV berbantuan AI, dan alur HITL kepada Ratu untuk dokumentasi.

**Serah terima ke Raka, Ratu, dan Salma.** Komponen panel yang siap dipasang, contoh payload tool dan draft, serta rekaman alur persetujuan. Raka memasang panel. Ratu mengecek kontrak API. Salma mengecek pola visual dan perilaku panel pada ponsel.

### Salma — desain dan frontend aplikasi

- [ ] Tetapkan navigasi dan komponen bersama untuk tombol, form, status, format rupiah dan pesan gagal. Sediakan tempat panel agen pada layout aplikasi.
- [ ] Dahulukan halaman Mitra dan form Tambah Mitra pada draft invoice. Siapkan juga halaman Pengeluaran, Menu & HPP, Invoice, dan Dashboard dengan contoh data yang mengikuti kontrak, lalu serahkan ke Raka paling lambat 26 Desember.
- [ ] Siapkan halaman Bahan & Stok, Kas & Laporan, serta Campaign & Diskon dan komponen pratinjau CSV/OCR. Serahkan ke Raka paling lambat 28 Desember.
- [ ] Review delapan layar setelah Raka menyambungkan API. Periksa responsif, loading, data kosong, input salah, error, retry, dan status setelah transaksi berhasil.
- [ ] Simpan tangkapan layar sebagai bukti untuk Ratu dan bahan poster. Pada Januari, cek QR langsung membuka preview publik tanpa login.

**Serah terima ke Raka.** Delapan halaman siap integrasi, contoh data, props atau input/output komponen, dan acuan tampilan. **Serah terima ke Ratu.** Hasil review visual, tangkapan layar, poster, dan QR.

### Raka — data, kalkulator dan integrasi

- [ ] Sepakati skema bersama Ratu untuk profil, bahan/harga, resep, kas, stok, invoice, pembayaran, kwitansi dan audit. Siapkan migrasi dan seed Mochi Hipud yang dapat dijalankan ulang di lingkungan demo.
- [ ] Sediakan kalkulator server yang mengembalikan rincian bahan, biaya per satuan, HPP per porsi dan food cost aktif serta simulasi. Catat aturan satuan/pembulatan dan sertakan hitungan manual pembanding.
- [ ] Siapkan database demo dan dokumentasikan nama variabel lingkungan serta langkah migrasi/seed. Serahkan konfigurasi dan commit kandidat ke Salma untuk deployment.
- [ ] Siapkan dataset cadangan atau prosedur reset untuk latihan supaya percobaan sebelumnya bisa dipulihkan. Catat versi deployment yang lolos uji.
- [ ] Sebelum kandidat rilis 29 Desember, sambungkan OCR ke draft pembelian dan CSV ke pratinjau pelanggan, bahan/stok, menu/resep, invoice, dan pengeluaran. Koordinasikan payload dengan Salma, pemetaan AI dengan Rizkia, dan penyimpanan dengan Ratu.
- [ ] Sambungkan delapan halaman Salma ke endpoint Ratu dan pasang panel agen dari Rizkia. Tangani loading dan gagal, tampilkan pesan dari server, dan segarkan data setelah aksi berhasil.
- [ ] Minta Salma mereview tampilan dan responsivitas. Minta Ratu menerima hasil perjalanan pengguna, panel agen, dan persetujuan.

**Serah terima ke Rizkia dan Ratu.** Skema, seed, kontrak kalkulator, hitungan pembanding dan langkah menjalankan ulang demo.

## Kontrak yang dikunci bersama

| Antarmuka | Pemilik → pemakai | Minimum yang disepakati |
|---|---|---|
| Kalkulator HPP | Raka → Rizkia, Ratu, Salma | ID menu, harga simulasi, satuan dan rincian biaya. Respons memisahkan HPP dan food cost aktif dari simulasi. |
| Draft dan persetujuan | Ratu → Rizkia, Raka, Salma | ID dan versi rencana, ringkasan dampak, aksi Simpan/Ubah/Batal, status dan error. Identitas pemilik diambil dari sesi server. |
| Invoice dan dashboard | Ratu → Raka, Salma | Total, status invoice, referensi kwitansi, saldo kas dan ringkasan. Tentukan kapan UI memuat ulang setelah mutasi. |
| Deployment dan seed | Raka → Salma → Ratu | Raka menyerahkan commit, kebutuhan env dan instruksi seed. Salma menjalankan deploy dan mencatat URL, versi, serta hasil cek awal. Ratu menguji akses dan menyetujui rilis. |

## Checklist penerimaan 31 Desember

Gunakan satu seed yang disepakati. Contoh pembanding awal untuk divalidasi tim adalah saldo Rp1.000.000, gula 5 kg, harga dasar Rp15.000/kg, dan pembelian 10 kg senilai Rp175.000.

- [ ] **Ratu** membuka URL publik dari browser baru, masuk dengan akun demo, dan memperlihatkan agen memanggil tool baca serta hitung. Lampirkan tangkapan layar atau rekaman.
- [ ] **Ratu** membuktikan pratinjau dan Batal mempertahankan kas Rp1.000.000 dan stok 5 kg. Setelah Simpan, kas Rp825.000 dan stok 15 kg. Percobaan kedua menghasilkan saldo dan stok yang sama.
- [ ] **Raka** mencocokkan harga beli simulasi Rp17.500/kg dengan hitungan manual. Harga dasar tetap Rp15.000/kg sampai aksi pembaruan disetujui. Angka HPP dan food cost cocok dengan resep seed.
- [ ] **Salma** memastikan delapan menu responsif dan status serta angka tetap konsisten setelah halaman dimuat ulang. Uji form manual dan unggahan dari viewport ponsel.
- [ ] **Ratu dan Salma** mencari mitra, menambah pelanggan dari draft invoice tanpa kehilangan item, dan memastikan mitra baru tersedia pada menu Mitra.
- [ ] **Rizkia** memverifikasi akses tanpa sesi dan lintas profil pada Mitra, invoice, dan pencatatan kas.
- [ ] **Ratu dan Salma** menerbitkan satu invoice. Saldo tetap, lalu naik tepat sebesar total invoice setelah pembayaran penuh. Invoice tetap tersedia dan bisa dirujuk dari kwitansi.
- [ ] **Ratu dan Salma** menguji transaksi tunai, unduhan kedua PDF, periode campaign, diskon efektif per item, dan pajak setelah diskon.
- [ ] **Raka, Salma, dan Rizkia** menguji satu CSV per jenis data, termasuk baris gagal, duplikat, pemetaan AI, dan konfirmasi. Invoice historis lunas yang diimpor mempertahankan saldo. Uji OCR bon dari unggah hingga konfirmasi pembelian.
- [ ] **Ratu dan Rizkia** menguji draft invoice/pengeluaran lewat agen, revisi, draft kedaluwarsa, pembatalan, klik ulang dan persetujuan harga dasar serta harga jual yang sesuai tindakan.
- [ ] **Ratu** menautkan PR, bukti uji dan versi deployment ke kartu milestone. Jika ada skenario wajib gagal, catat tiket perbaikan, PIC, dan waktu uji ulang.

## 14 kartu Backlog GitHub

### 1. Kontrak alur demo dan koordinasi

**PIC** Ratu · **Target** 23 Des 2026 (WIB)

Kunci skenario Mochi Hipud. Prioritaskan kontrak Mitra dan penambahan pelanggan dari invoice serta pencatatan kas internal. Catat sumber kalkulator dan website menu, serta data sintetis yang diperlukan. Sepakati payload tool, draft, persetujuan dan respons error bersama Rizkia, Raka dan Salma. Catat dependensi dan pemilik keputusan waktu pengurangan stok invoice.

- [ ] Semua PIC dapat mulai dari contoh payload yang sama.

### 2. Database, seed, dan serah terima konfigurasi

**PIC** Raka · **Target** 24 Des 2026 (WIB)

Siapkan migrasi PostgreSQL dan seed Mochi Hipud yang berisi pelanggan, bahan, resep, menu mochi dan kas sintetis. Dokumentasikan kebutuhan variabel lingkungan dan serahkan langkah migrasi serta seed ke Salma. Salma menyiapkan preview di kartu 9.

- [ ] Seed bisa diulang. Salma menerima kebutuhan variabel lingkungan dan langkah setup, tanpa nilai rahasia di repo.

### 3. Desain dan implementasi tampilan delapan menu

**PIC** Salma · **Target** 24 Des 2026 (WIB)

Buat layout responsif, navigasi, form, tabel dan status UI untuk delapan menu. Siapkan komponen pratinjau unggahan dan ruang untuk panel agen. Tanggal 24 Desember berlaku untuk rancangan, dilanjutkan penyerahan tampilan secara bertahap.

- [ ] Rancangan delapan menu tersedia pada 24 Desember.
- [ ] Halaman Mitra, form Tambah Mitra pada invoice, empat halaman inti, dan data contoh diserahkan ke Raka pada 26 Desember.
- [ ] Tiga halaman pendukung dan komponen unggahan diserahkan pada 28 Desember.
- [ ] Salma mereview tampilan desktop dan ponsel setelah integrasi Raka.

### 4. API pembelian dan persetujuan server

**PIC** Ratu · **Target** 26 Des 2026 (WIB)

Di backend Rust, buat API daftar/cari/tambah/edit Mitra dan terapkan kontrol sesi/profil dari Rizkia serta validasi versi draft. Simpan pembelian, kas, stok, riwayat harga dan audit secara atomik. Amankan retry dengan idempotensi.

- [ ] Batal tidak mengubah saldo/stok. dua kali Simpan menghasilkan satu transaksi.

### 5. Kalkulator HPP dan food cost

**PIC** Raka · **Target** 26 Des 2026 (WIB)

Normalisasi satuan, kalkulasi biaya resep per porsi dan food cost. Sediakan hasil aktif dan simulasi yang dipakai UI dan tool agen.

- [ ] Angka cocok dengan hitungan manual. simulasi memakai harga beli baru tanpa mengubah harga dasar.

### 6. Tool calling dan panel persetujuan

**PIC** Rizkia · **Target** 28 Des 2026 (WIB)

Hubungkan tool baca bahan, stok dan resep, tool hitung HPP, dan pembuatan draft pembelian. Tampilkan tahapan, dampak, Simpan/Ubah/Batal dan riwayat tool. panggil API persetujuan dari UI.

- [ ] Demo memperlihatkan minimal dua tool sungguhan dan perubahan data baru terjadi setelah persetujuan.

### 7. API invoice, pembayaran penuh, dan kwitansi

**PIC** Ratu · **Target** 29 Des 2026 (WIB)

Sediakan penerbitan invoice, penambahan mitra dari draft, konfirmasi penerimaan kas penuh yang sudah terjadi di luar aplikasi, referensi kwitansi dan ringkasan kas. Sediakan persetujuan terpisah untuk pembaruan harga dasar HPP.

- [ ] Invoice belum dibayar tidak menambah kas. pembayaran menambah kas sekali dan menghasilkan bukti bayar terpisah.

### 8. Integrasikan delapan menu dengan API dan panel agen

**PIC** Raka · **Target** 29 Des 2026 (WIB)

Ambil halaman dan komponen Salma, endpoint Ratu, dan panel agen Rizkia. Dahulukan menu Mitra dan hubungkan form invoice untuk memilih atau menambah pelanggan tanpa kehilangan draft. Integrasikan alur invoice dan pencatatan kas saat API tersedia, lalu Pengeluaran, Menu & HPP, Dashboard, Bahan & Stok, Kas & Laporan, serta Campaign & Diskon. Hubungkan form manual, pratinjau OCR/CSV, campaign/pajak, dan unduhan PDF. Segarkan data terkait setelah transaksi berhasil.

- [ ] Pelanggan yang dibuat dari draft invoice langsung terpilih, muncul di menu Mitra, dan isi draft tetap tersimpan.
- [ ] Kedelapan menu memakai API nyata dan hasil transaksi konsisten setelah refresh.
- [ ] Pembelian, stok, simulasi HPP, pembayaran, campaign/pajak dan PDF berfungsi dari layar terkait.
- [ ] OCR/CSV menampilkan hasil, kesalahan, dan konfirmasi.
- [ ] Panel agen bisa dibuka dari tiap menu dan alur persetujuan berjalan melalui endpoint Ratu.
- [ ] Salma mereview visual dan responsivitas. Ratu menguji alur sebagai pemilik Mochi Hipud dan menerima hasil.

### 9. Deployment frontend, backend, dan verifikasi URL publik

**PIC** Salma · **Co-PIC verifikasi rilis** Ratu · **Target** kandidat 29 Des, validasi 30 Des, rilis 31 Des 2026 (WIB)

Salma mulai menyiapkan preview frontend Vercel dan lingkungan backend Rust pada 22–24 Desember. Setelah Raka menyerahkan commit kandidat, nama variabel lingkungan, dan instruksi migrasi/seed, Salma men-deploy frontend dan backend untuk kandidat dan versi final serta memeriksa build dan log. Ratu memeriksa akses publik dari browser baru, menguji akun demo, mencatat versi, dan menyetujui rilis setelah kartu 10 lulus.

- [ ] Salma mencatat URL, commit, dan hasil pemeriksaan build serta akses awal.
- [ ] Ratu memverifikasi akun demo dan dua alur inti dari browser baru.
- [ ] Salma men-deploy versi final dan Ratu mencatat persetujuan setelah uji penerimaan.

### 10. Uji dan kunci milestone aplikasi 100%

**PIC** Ratu · **Target** 31 Des 2026 (WIB)

Jalankan checklist penerimaan seluruh cakupan dan dokumentasikan hasil per modul. Koordinasikan perbaikan dengan PIC. Ratu memeriksa deployment yang disiapkan Salma, menyetujui rilis setelah uji lulus, dan mencatat URL serta versi final.

- [ ] Seluruh checklist penerimaan lulus di URL publik dan versi rilis tercatat.

### 11. Integrasikan OCR dan CSV seluruh jenis data

**PIC** Raka · **Target** 28 Des 2026 (WIB)

Integrasikan OCR menjadi draft pembelian yang bisa diedit. Sediakan CSV dengan pemetaan AI dan pratinjau untuk pelanggan, bahan/stok, menu/resep, invoice dan pengeluaran. Gunakan layanan aplikasi dan persetujuan yang sama.

- [ ] Bon dan lima contoh CSV bisa ditinjau, dikoreksi dan dikonfirmasi. Duplikat, error, dan dampak impor terlihat pada pratinjau.

### 12. Lengkapi transaksi dan aturan invoice

**PIC** Ratu · **Target** 29 Des 2026 (WIB)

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

