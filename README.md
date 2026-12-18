# ArusLaba Agent

## Spesifikasi Produk dan Alur Bisnis

> ArusLaba Agent adalah **AI Finance Operations untuk UMKM**. Satu pemilik atau staf dapat mengelola invoice, pemasukan, pengeluaran, stok, HPP, arus kas, dan rekomendasi harga melalui satu dashboard dan satu chatbot.

## 1. Ringkasan Produk

ArusLaba Agent adalah aplikasi keuangan untuk UMKM barang maupun jasa. Aplikasi menggabungkan:

- multi-profil usaha dalam satu akun;
- pengelolaan mitra, produk, jasa, invoice, pemasukan, dan pengeluaran;
- banyak tempat kas: tunai, rekening bank, dompet digital, dan kas cabang;
- stok barang dan bahan baku;
- resep serta perhitungan harga pokok penjualan (HPP);
- analisis laba, arus kas, dan rekomendasi harga jual;
- chatbot AI untuk membantu pekerjaan administrasi;
- pembacaan bon atau struk sebagai fitur tambahan.

Setiap profil usaha memiliki data yang terpisah. Pengguna dapat berpindah profil tanpa membuat akun baru.

## 2. Tujuan Utama

ArusLaba membantu pemilik atau staf administrasi untuk:

1. membuat dan memantau invoice;
2. mencatat pemasukan serta pengeluaran;
3. mengelola saldo di berbagai tempat kas;
4. memantau stok dan perubahan harga bahan;
5. menghitung ulang HPP;
6. melihat laba dan arus kas;
7. menentukan rekomendasi harga jual berdasarkan data terbaru.

Seluruh fungsi dapat dilakukan secara manual. AI mempercepat pekerjaan yang berulang, tetapi tindakan yang mengubah data memerlukan konfirmasi pengguna.

## 3. Struktur Akun dan Profil Usaha

### 3.1 Satu akun, banyak profil

Contoh profil dalam satu akun:

- Kedai Kopi Senja;
- CasingKu Store;
- Jasa Desain Ratu.

Data pelanggan, supplier, produk, invoice, stok, kas, transaksi, dan laporan tidak boleh bercampur antarprofil.

### 3.2 Data profil usaha

Setiap profil menyimpan:

- nama usaha dan logo;
- alamat, telepon, dan email;
- jenis usaha;
- mata uang;
- pengaturan pajak;
- periode laporan;
- pengguna atau staf yang memiliki akses.

Saat profil aktif diganti, dashboard, invoice, stok, kas, HPP, dan laporan mengikuti profil tersebut.

## 4. Modul Produk

### 4.1 Dashboard

Dashboard menampilkan:

- total kas seluruh tempat penyimpanan uang;
- saldo tunai, rekening bank, dan dompet digital;
- pemasukan, pengeluaran, laba kotor, dan laba bersih periode berjalan;
- invoice belum lunas dan invoice jatuh tempo;
- nilai stok dan stok menipis;
- produk dengan margin terendah;
- bahan yang mengalami kenaikan harga.

Contoh peringatan:

- invoice terlambat 12 hari;
- stok gula cukup untuk 3 hari;
- harga susu naik 10%;
- margin produk turun dari 55% menjadi 49%;
- saldo kas tunai rendah walaupun saldo rekening mencukupi.

### 4.2 Mitra

Mitra dapat berperan sebagai pelanggan, supplier, atau keduanya. Data mitra meliputi nama, jenis, telepon, email, alamat, identitas bisnis, rekening pembayaran, batas piutang, dan catatan.

Mitra dapat ditambahkan melalui formulir manual atau upload CSV. Sebelum disimpan, sistem menampilkan hasil validasi berupa jumlah baris, data berhasil, duplikat, kolom kosong, dan baris yang perlu diperbaiki.

Format CSV minimum:

| Nama | Jenis | Nomor Telepon | Email | Alamat |
|---|---|---|---|---|
| Kedai Melati | Pelanggan | 08123456789 | kedai@email.com | Bogor |
| PT Gula Makmur | Supplier | 08129876543 | gula@email.com | Depok |

### 4.3 Produk dan jasa

Produk barang menyimpan nama, SKU, kategori, harga jual, HPP, stok, batas minimum, satuan, supplier utama, dan foto.

Produk jasa menyimpan nama, kode, kategori, harga jual, biaya langsung, estimasi waktu pengerjaan, dan status aktif. Jasa tidak menggunakan stok, tetapi biaya langsung tetap digunakan dalam perhitungan laba.

### 4.4 Stok

Pergerakan stok yang didukung:

- stok awal;
- pembelian;
- penjualan;
- pemakaian bahan;
- barang rusak atau terbuang;
- retur pembelian;
- koreksi stok;
- transfer antar lokasi.

Informasi stok meliputi jumlah, satuan, harga rata-rata, nilai persediaan, batas minimum, pembelian terakhir, supplier terakhir, dan lokasi penyimpanan.

Sistem memberi peringatan ketika stok berada di bawah minimum, diperkirakan habis, harga pembelian naik, atau stok sistem berbeda dari stok fisik.

### 4.5 Pemasukan dan penjualan

Pemasukan dapat berasal dari invoice, penjualan tunai, penjualan langsung, marketplace, atau pendapatan lain.

Input manual minimal mencakup tanggal, pelanggan, produk atau jasa, jumlah, harga, diskon, pajak, metode pembayaran, tempat kas tujuan, dan catatan.

Upload CSV harus memvalidasi tanggal, mitra, nominal, produk atau jasa, status pembayaran, dan kas tujuan.

### 4.6 Invoice

#### Invoice manual

Alurnya:

1. pilih pelanggan atau supplier;
2. pilih produk atau jasa;
3. masukkan jumlah dan harga;
4. masukkan diskon atau pajak;
5. tentukan jatuh tempo dan metode pembayaran;
6. simpan sebagai draft atau terbitkan;
7. unduh PDF;
8. kirim melalui WhatsApp atau email.

#### Invoice dengan AI

Contoh perintah:

> Buat invoice untuk Kedai Melati, 20 botol Kopi Susu dengan harga Rp15.000 per botol, jatuh tempo 7 hari.

AI mencari mitra dan produk, menghitung total, membuat draft, lalu menampilkan ringkasan untuk dikonfirmasi. Setelah dikonfirmasi, invoice dapat disimpan dan dibuat menjadi PDF. Pengiriman ke pelanggan tetap memerlukan konfirmasi akhir.

Status invoice:

`Draft` · `Terbit` · `Terkirim` · `Sebagian Dibayar` · `Lunas` · `Terlambat` · `Dibatalkan`

PDF invoice berisi identitas usaha, nomor dan tanggal invoice, jatuh tempo, data pelanggan, rincian item, subtotal, diskon, pajak, total, instruksi pembayaran, dan catatan.

### 4.7 Pembayaran dan kwitansi

Pengguna dapat memilih satu atau banyak invoice, menentukan tanggal pembayaran, kas tujuan, metode pembayaran, serta bukti pembayaran.

Setelah dikonfirmasi:

- invoice menjadi lunas;
- kwitansi dibuat;
- pemasukan dicatat;
- saldo kas bertambah;
- piutang pelanggan berkurang.

Kwitansi dapat dibuat per invoice atau sebagai satu dokumen gabungan.

### 4.8 Pengeluaran

Pengeluaran dibagi menjadi:

- **Bahan atau persediaan:** gula, kopi, susu, kemasan, casing, dan bahan produksi;
- **Operasional:** listrik, air, internet, sewa, transportasi, iklan, administrasi, gaji, dan perawatan.

Input manual mencakup tanggal, nama, jenis, kategori, supplier, nominal, kas sumber, pilihan apakah menambah stok, bon, dan catatan.

Pengeluaran bahan dapat menambah stok dan memengaruhi HPP. Pengeluaran operasional memengaruhi laba bersih.

### 4.9 Kas dan tempat uang

Satu profil dapat memiliki banyak tempat kas, misalnya Kas Tunai, Rekening BCA, Rekening BRI, GoPay, OVO, Dana, dan Kas Cabang A.

Transfer antar-kas bukan pemasukan atau pengeluaran baru. Transfer hanya mengurangi saldo sumber dan menambah saldo tujuan sehingga total kas tetap sama.

Fitur rekonsiliasi membandingkan saldo aplikasi dengan saldo nyata dan membuat koreksi setelah disetujui pengguna.

### 4.10 Bahan dan harga pembelian

Sistem menyimpan satuan, harga terakhir, harga sebelumnya, dan persentase perubahan harga bahan. Harga dapat diperbarui melalui input manual, CSV, pencatatan pengeluaran, atau pembacaan bon.

### 4.11 Upload dan analisis bon

Fitur ini opsional. Alurnya:

1. pengguna mengunggah foto bon;
2. AI membaca nama barang, jumlah, harga, total, dan supplier;
3. hasil ditampilkan untuk dikoreksi;
4. pengguna menyetujui;
5. sistem menyimpan pengeluaran;
6. stok dan harga bahan diperbarui;
7. HPP produk terkait dihitung ulang.

Hasil OCR tidak dianggap selalu benar dan wajib melalui pemeriksaan pengguna.

### 4.12 Resep dan HPP

Resep menyimpan nama menu, bahan, jumlah, satuan, hasil produksi, kemasan, dan biaya tambahan.

HPP dapat terdiri dari biaya bahan, kemasan, produksi langsung, dan biaya tambahan. Jika harga bahan berubah, semua produk yang memakai bahan tersebut dihitung ulang.

### 4.13 Analisis laba

Analisis dapat difilter berdasarkan produk, jasa, invoice, pelanggan, periode, profil, kategori, dan cabang.

Laporan menampilkan pendapatan, HPP, laba kotor, biaya operasional, laba bersih, margin, produk paling menguntungkan, produk dengan laba terendah, dan perubahan dibandingkan periode sebelumnya.

### 4.14 Rekomendasi harga

Rekomendasi mempertimbangkan HPP terbaru, margin target, biaya operasional, harga saat ini, perubahan harga bahan, diskon, pajak, dan riwayat penjualan.

Pilihan strategi pengguna:

- mempertahankan harga;
- menaikkan harga sedikit;
- menaikkan harga hingga target margin;
- mengurangi ukuran produk;
- mengganti bahan;
- mengurangi diskon;
- menghentikan penjualan produk yang terus merugi.

AI hanya memberi rekomendasi. Pengguna dapat menerapkan, mengubah, mengabaikan, atau menyimpannya sebagai simulasi. Setiap perubahan yang diterapkan dicatat dalam riwayat.

### 4.15 Pajak

Pajak dapat diaktifkan per profil usaha. Fitur awal meliputi jenis pajak, persentase yang dapat dikonfigurasi, pajak invoice, ringkasan pajak pemasukan, dan laporan pajak awal.

> Laporan ini adalah alat bantu pencatatan dan bukan nasihat pajak. Pengguna perlu memeriksa aturan yang berlaku.

## 5. AI Agent dan Aturan Konfirmasi

Chatbot berfungsi sebagai pusat perintah aplikasi. AI membaca konteks profil aktif, mencari data yang relevan, menyusun tindakan, menampilkan ringkasan, dan menjalankan tindakan setelah pengguna menyetujui.

Contoh tindakan AI:

- membuat invoice;
- mencatat pengeluaran bahan;
- memperbarui stok dan harga bahan;
- menghitung ulang HPP;
- menganalisis penyebab penurunan laba;
- memberi rekomendasi harga.

Untuk setiap tindakan yang mengubah data, AI harus menampilkan:

- data yang akan disimpan;
- dampak ke kas, stok, HPP, invoice, atau laporan;
- pilihan **Simpan**, **Ubah**, dan **Batal**.

AI tidak boleh mengubah profil yang salah, mencampur data antarprofil, atau menganggap hasil OCR sebagai data final tanpa persetujuan.

## 6. Alur Bisnis Utama

### 6.1 Alur manual tanpa AI

1. pilih profil usaha;
2. isi mitra dan produk atau jasa;
3. isi bahan, resep, harga, stok awal, dan tempat kas;
4. buat invoice atau catat penjualan;
5. tandai invoice lunas saat pembayaran diterima;
6. sistem membuat kwitansi dan menambah pemasukan;
7. catat pengeluaran atau upload CSV;
8. kas berkurang dan stok bertambah jika relevan;
9. HPP dihitung ulang jika harga bahan berubah;
10. buka laporan laba, arus kas, stok, dan rekomendasi harga.

### 6.2 Alur otomatis dengan AI

1. buka chatbot;
2. tulis kebutuhan dengan bahasa sehari-hari;
3. AI membaca profil aktif dan mencari data;
4. AI menyusun rencana tindakan;
5. pengguna memeriksa dan mengonfirmasi;
6. sistem menjalankan perubahan terkait;
7. dashboard, kas, stok, HPP, dan laporan diperbarui.

## 7. Laporan dan Format Keluaran

Laporan yang disediakan:

- pemasukan dan pengeluaran;
- laba rugi dan arus kas;
- invoice, piutang, dan hutang supplier;
- stok dan nilai persediaan;
- HPP dan perubahan harga bahan;
- rekomendasi harga;
- pajak awal;
- aktivitas AI.

Format keluaran: dashboard, PDF, CSV, cetak invoice, dan cetak kwitansi.

## 8. Batasan Produk

ArusLaba bukan:

- pengganti akuntan atau konsultan pajak;
- penentu harga yang memaksa pengguna;
- sistem pembayaran bank;
- jaminan bahwa seluruh hasil OCR bon benar;
- sistem yang mencampur data antarprofil;
- sistem stok otomatis tanpa transaksi yang tercatat.

## 9. Prioritas Pengembangan

### Prioritas pertama — fondasi transaksi

- multi-profil;
- dashboard;
- mitra manual dan CSV;
- produk dan jasa;
- invoice manual;
- pemasukan;
- pengeluaran manual dan CSV;
- banyak tempat kas;
- laporan arus kas dan laba rugi.

### Prioritas kedua — perhitungan usaha

- stok;
- bahan dan harga;
- resep dan HPP;
- rekomendasi harga;
- invoice PDF;
- kwitansi gabungan;
- pajak yang dapat dikonfigurasi.

### Prioritas ketiga — otomasi AI

- chatbot AI Agent;
- pembuatan invoice melalui chatbot;
- pencatatan pengeluaran melalui chatbot;
- analisis laba melalui chatbot;
- upload dan analisis bon;
- pembaruan HPP otomatis setelah konfirmasi harga bahan.

## 10. Demo Utama

Demo menggunakan profil **Kedai Kopi Senja**:

1. upload CSV mitra, penjualan, dan pengeluaran;
2. dashboard menampilkan transaksi, kas, invoice, dan laba;
3. upload bon gula;
4. AI membaca harga gula dan meminta konfirmasi;
5. stok serta harga gula diperbarui;
6. HPP Es Kopi Susu dihitung ulang;
7. perubahan margin terlihat di dashboard;
8. AI memberi tiga pilihan harga;
9. pengguna memilih rekomendasi;
10. chatbot membuat invoice dan pengguna mengonfirmasi;
11. beberapa invoice dibayar sekaligus;
12. sistem membuat kwitansi gabungan dan memperbarui kas serta laba.

## 11. Keputusan Produk yang Dikunci

- target pengguna adalah UMKM;
- mendukung usaha barang dan jasa;
- satu akun dapat memiliki banyak profil usaha;
- stok digunakan untuk barang dan bahan;
- invoice tersedia secara manual dan melalui AI;
- invoice dapat menjadi kwitansi setelah pembayaran;
- pembayaran masuk ke pemasukan;
- pengeluaran bahan dipisahkan dari operasional;
- kas tunai, bank, dan dompet digital dipisahkan tetapi dijumlahkan ke total kas;
- invoice dapat dibuat sebagai PDF;
- pajak dapat diatur per profil;
- chatbot hanya menyimpan data setelah konfirmasi;
- analisis bon adalah fitur tambahan;
- analisis HPP dan rekomendasi perubahan harga adalah fitur utama.

