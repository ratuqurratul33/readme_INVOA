# PRD — INVOA AGENT

## Status dan persetujuan

**Status:** Draf revisi studi kasus Mochi Hipud untuk ditinjau tim.

## 1. Masalah

Pembayaran dan pengeluaran terjadi di luar INVOA. Pengguna mencatat kas masuk atau keluar yang sudah terjadi. INVOA tidak mengirim uang, menagih lewat payment gateway, atau memproses pembayaran pihak ketiga. Backend Rust milik Ratu menghasilkan PDF invoice dan kwitansi untuk diunduh atau dicetak.

Menu Mitra menjadi tempat utama untuk mencari, menambah, dan mengelola pelanggan serta pemasok. Di formulir invoice, pengguna dapat memilih mitra atau menambah pelanggan tanpa meninggalkan draft. Mitra baru tersimpan di daftar yang sama dan langsung terpilih di invoice.

Pemilik UMKM makanan dan minuman kecil sering mencatat invoice, pembayaran, pengeluaran, stok, dan harga menu di tempat berbeda. Saat harga bahan naik, pemilik perlu mengetahui dampaknya pada biaya menu tanpa kehilangan kendali atas HPP yang digunakan untuk menentukan harga jual. Pekerjaan input berulang juga menyita waktu.

**Studi kasus awal:** Mochi Hipud sudah memiliki kalkulator perhitungan menu dan website menu, berdasarkan informasi tim. INVOA mengembangkan alur dari perhitungan biaya menu ke pembelian bahan, stok, kas, keputusan harga, dan invoice. Detail rumus, format ekspor, ketersediaan sumber kode dan akses integrasi perlu diperiksa saat aset tersedia. Hipotesis masalah ini masih perlu diuji lewat wawancara.

## 2. Tujuan produk

INVOA AGENT adalah aplikasi invoice dan operasional keuangan sederhana untuk UMKM. Invoice mengatur pencatatan arus masuk **saat pembayaran diterima**. Pembelian bahan dan pengeluaran mengatur arus keluar; pembelian bahan memperbarui stok dan mencatat harga terbaru. HPP menu memakai harga dasar yang telah disetujui pemilik. Jika harga pembelian berubah, AI memberi peringatan dan simulasi dampaknya, lalu pemilik memutuskan apakah harga dasar HPP diperbarui. Pemilik dapat memasukkan data lewat formulir manual, CSV, atau chatbot AI. Agen menyiapkan tindakan dan meminta persetujuan sebelum menyimpan perubahan.

Kalkulator Mochi Hipud menjadi referensi kesesuaian angka HPP setelah rumus dan satuannya ditinjau bersama pemilik. Website menu menjadi referensi katalog untuk mencocokkan nama, harga jual, dan ketersediaan yang dapat diakses. Rilis lomba memakai dataset demo sintetis. Sinkronisasi dengan sistem produksi Mochi Hipud memerlukan konfirmasi akses dan format data.

### Sasaran rilis lomba

1. Pengguna dapat membuat invoice secara manual, dari CSV, atau sebagai draft yang disiapkan AI.
2. Saat pembayaran penuh dikonfirmasi, invoice tetap tersimpan dengan status Lunas, kwitansi dibuat sebagai dokumen bukti bayar terpisah, dan kas bertambah satu kali.
3. Pengguna dapat memasukkan pengeluaran, bahan, menu, dan resep secara manual, melalui CSV, atau dengan bantuan chatbot sesuai jenis datanya.
4. Pembelian bahan, termasuk yang dibaca dari bon, memperbarui stok dan riwayat harga pembelian setelah pengguna menyetujui hasilnya. Perubahan harga dasar HPP memerlukan keputusan terpisah.
5. Sistem menghitung HPP per porsi dan food cost dari harga dasar yang disetujui, dengan rincian rumus yang dapat dipahami pemilik maupun chatbot.
6. Chatbot dapat berdiskusi dengan pemilik tentang dampak perubahan biaya dan pilihan harga jual, lalu meminta konfirmasi sebelum menyimpan perubahan.
7. Aplikasi web dapat diakses melalui URL Vercel dengan akun dan data demo sintetis.

### Ukuran keberhasilan untuk uji rilis lomba

| Ukuran | Target uji awal | Cara ukur |
|---|---:|---|
| Penyelesaian skenario pembelian bahan sampai analisis margin | 5 dari 5 pengujian berhasil | Uji alur end-to-end |
| Tindakan agen tersimpan tanpa persetujuan | 0 kejadian | Uji pembatalan dan audit log |
| Kesesuaian angka kas, stok, HPP, dan food cost | 100% pada dataset uji | Bandingkan dengan hitungan manual |
| Kemampuan pengguna demo menyelesaikan tugas tanpa bantuan tim | Minimal 4 dari 5 pengguna uji | Observasi tugas |
| Pencatatan invoice lunas dan kwitansi | 5 dari 5 skenario berhasil, tanpa kas ganda | Uji invoice manual, AI, CSV, dan tunai |
| HPP dan food cost | 100% sesuai contoh hitung yang disetujui | Bandingkan hasil aplikasi dengan contoh resep |
| CSV dan OCR | Semua perubahan membutuhkan pratinjau dan persetujuan | Uji impor pada tiap menu dan pembacaan bon |
| Harga pembelian berubah | HPP aktif tetap sampai pemilik menyetujui perubahan harga dasar | Uji pembelian pada dua harga |

Target ini adalah kriteria uji yang diusulkan, bukan hasil yang sudah dicapai.

## 3. Pengguna

**Pengguna utama:** pemilik atau pengelola Mochi Hipud yang mengurus kalkulasi biaya menu, pembelian bahan, stok, kas, dan invoice. Segmen awal adalah UMKM makanan dengan katalog menu dan biaya bahan yang berubah.

**Pengguna sekunder:** staf administrasi yang memasukkan transaksi atas arahan pemilik. Hak akses staf yang berbeda belum menjadi kebutuhan rilis lomba; akun demo mewakili satu pemilik.

**Kebutuhan utama pengguna:** membuat invoice tanpa input berulang, mencatat pembayaran dan pengeluaran dengan benar, mengetahui food cost menu, memahami alasan rekomendasi AI, serta memegang kendali atas perubahan data.

## 4. Scope

### Cakupan rilis lomba

Semua kelompok fitur berikut masuk rilis lomba. Urutan implementasi yang disarankan: fondasi menu/HPP → invoice dan kas → AI Agent → impor CSV pada tiap menu → OCR bon → pengujian alur terpadu.

1. **Invoice dan arus masuk.** Pelanggan, invoice manual, draft invoice oleh AI, nomor unik, PDF, status Draft/Terbit/Belum Dibayar/Lunas/Batal, pencatatan pembayaran penuh, dan kwitansi PDF. Invoice tetap tersimpan setelah lunas; kwitansi adalah bukti bayar terpisah. Transaksi tunai langsung membuat invoice, menandainya Lunas, dan membuat kwitansi. Pembayaran yang sama menambah kas dan pemasukan tepat satu kali. Invoice belum dibayar tidak masuk pemasukan atau kas. Tidak ada cicilan atau modul piutang.
2. **Pengeluaran dan arus keluar.** Pengeluaran operasional serta pembelian bahan dapat dimasukkan manual atau disiapkan chatbot. Setelah konfirmasi, kas berkurang satu kali. Pembelian bahan juga memperbarui stok dan biaya bahan.
3. **Menu, resep, stok, dan HPP.** Pengguna mengelola menu yang tersedia, harga jual, resep, bahan, kemasan/non-food, hasil satu resep, stok, dan harga dasar HPP per satuan. Sistem menampilkan rincian HPP per porsi dan food cost serta simulasi perubahan harga dasar dan harga jual. Harga pembelian terbaru dicatat terpisah dari harga dasar HPP yang aktif.
4. **Campaign dan diskon.** Pengguna membuat campaign sederhana untuk menu tertentu dengan nama, periode aktif, menu sasaran, dan diskon per item. Harga normal menu tetap tersimpan. Invoice menampilkan diskon per item dari campaign atau pilihan manual pengguna, lalu pajak dihitung atas nilai setelah diskon. Penerapan campaign dan diskon tidak boleh membuat satu item menerima diskon ganda secara diam-diam.
5. **AI Agent.** Avatar chatbot selalu tersedia pada aplikasi dan membuka panel chat tanpa menghilangkan halaman yang sedang dikerjakan. Agen memahami konteks profil usaha, invoice, transaksi, bahan, menu, dan campaign; memanggil fungsi aplikasi untuk membaca data atau menghitung; menyusun draft dan penjelasan; serta meminta persetujuan sebelum menyimpan. Pemilik dapat berdiskusi mengenai rumus HPP, peringatan harga bahan, food cost, dan pilihan harga tanpa harus langsung menerapkan rekomendasi.
6. **CSV berbantuan AI pada tiap menu.** Tombol impor tersedia pada halaman yang sesuai, seperti pelanggan, bahan/stok, menu/resep, invoice, dan pengeluaran; tidak ada menu CSV khusus. CSV mencakup data awal maupun data lanjutan. AI mengusulkan pemetaan kolom dan membantu memperbaiki ketidaksesuaian; pengguna memeriksa pratinjau sebelum menyimpan. Chatbot dapat mengarahkan pengguna ke alur impor terkait.
7. **OCR bon.** Pengguna mengunggah bon, memeriksa hasil baca barang/jumlah/harga, lalu menyetujui draft pembelian. Penyimpanan memakai alur pembelian yang sama sehingga stok dan kas konsisten. Bila harga berbeda dari harga dasar HPP, AI memberi peringatan serta simulasi; HPP aktif belum berubah sebelum persetujuan harga dasar.
8. **Dashboard, laporan ringkas, dan data demo.** Dashboard utama menampilkan pemasukan yang sudah diterima, pengeluaran yang sudah dicatat, saldo kas, jumlah invoice belum dibayar, invoice jatuh tempo, dan tindakan yang memerlukan perhatian. Detail stok, HPP, dan food cost berada pada menu masing-masing, bukan pada dashboard utama. Satu profil Mochi Hipud dan data sintetis digunakan untuk demo lomba. Aplikasi web responsif tersedia melalui Vercel.

### Tiga cara input dan kendali manusia

| Cara | Kegunaan | Titik pemeriksaan |
|---|---|---|
| Form manual | Satu data atau transaksi | Pengguna memeriksa formulir sebelum simpan |
| Upload CSV pada menu terkait | Banyak data sekaligus, saat migrasi maupun setelahnya | Pratinjau pemetaan, jumlah baris, duplikat, error, dan dampak data |
| AI chatbot | Mempercepat perintah dan alur kerja bisnis | Ringkasan tindakan serta dampak sebelum pengguna menyetujui |

OCR bon adalah sumber pembacaan untuk draft pembelian, bukan jalur penyimpanan tanpa pemeriksaan.

### Model HPP dan food cost yang dapat dipahami pengguna

Rumus dasar mengikuti contoh lembar HPP yang diberikan pengguna. **Harga awal per unit yang dimasukkan atau diimpor dan disetujui pemilik menjadi harga dasar HPP aktif.** Ketika pembelian berikutnya memiliki harga berbeda, sistem menyimpan harga pembelian terbaru dan memberi peringatan. Sistem menghitung simulasi HPP serta food cost baru, tetapi HPP aktif tetap memakai harga dasar lama sampai pemilik menyetujui perubahan dasar perhitungan.

1. **Biaya per unit bahan** = harga pembelian ÷ kuantitas pembelian, setelah satuan diseragamkan. Contoh: gula Rp20.000 per 1.000 gram = Rp20 per gram. Nilai awal yang disetujui menjadi harga dasar HPP; harga pembelian baru hanya menjadi usulan perubahan.
2. **Biaya satu batch resep** = jumlah `kuantitas tiap bahan × biaya per unit bahan`.
3. **Biaya komponen per porsi** = biaya batch resep ÷ jumlah porsi yang dihasilkan. Satu komponen dapat berupa kulit, pasta, atau isian.
4. **HPP menu per porsi** = jumlah biaya komponen yang dipakai pada satu menu + kemasan dan biaya langsung lain yang dicatat.
5. **Food cost** = `HPP per porsi ÷ harga jual per porsi × 100%`.
6. **Margin kotor** = `(harga jual per porsi − HPP per porsi) ÷ harga jual per porsi × 100%`. Tampilan harus membedakan margin dari food cost.

Setiap hasil menampilkan asal dan tanggal harga dasar bahan, harga pembelian terbaru jika ada, satuan, jumlah yang dipakai, hasil batch, biaya komponen, HPP akhir, harga jual, dan food cost. Chatbot memakai angka dan definisi yang sama dengan layar HPP. Pemilik dapat bertanya, misalnya, “Apa dampak harga bahan terbaru pada food cost?” atau “Berapa harga jual agar food cost menjadi 35%?”. Chatbot menunjukkan kondisi aktif dan simulasi secara terpisah. Penerapan harga dasar atau harga jual baru memerlukan persetujuan pemilik.

### Pengelolaan harga, diskon, dan pajak

Harga jual dan ketersediaan diatur pada menu. Campaign sederhana mengelola diskon per item untuk menu terpilih dan periode tertentu. Pengguna juga dapat memberi diskon per item langsung pada invoice. Hanya satu nilai diskon efektif per item yang diterapkan setelah pengguna melihatnya. Tidak ada diskon tambahan pada total invoice. Opsi pajak tersedia pada invoice, termasuk pilihan tanpa pajak; nama dan persentasenya diatur pengguna. **Pajak dihitung atas nilai setelah diskon per item.** Invoice menampilkan harga awal, diskon, dasar pajak, pajak, dan total akhir. Food cost terhadap harga normal dan terhadap harga jual setelah diskon dapat ditampilkan terpisah agar dampak campaign terlihat.

### Impor data lama

Invoice lama yang diimpor memuat nomor, pelanggan, tanggal, item, total, dan status. Invoice lama yang sudah lunas menjadi riwayat dan tidak menambah kas lagi saat diimpor. Untuk invoice lama yang belum lunas, aplikasi hanya menampilkan status invoice; tidak membuat modul piutang. CSV laporan ringkasan disimpan sebagai arsip pembanding. Perhitungan dashboard baru bersumber dari transaksi yang diimpor atau dicatat, bukan dari ringkasan laporan saja. Setiap impor menampilkan baris valid, duplikat, dan gagal serta mencegah pencatatan ganda.

### Di luar cakupan rilis lomba

Cicilan/pembayaran sebagian, modul piutang, kwitansi gabungan, multi-profil penuh, hak akses staf terpisah, integrasi bank/pembayaran, pengiriman WhatsApp/email otomatis, dan campaign promosi lintas menu. Ini adalah kandidat pengembangan, bukan kebutuhan yang harus ada pada demo lomba.

## 5. Nilai bisnis

- **Untuk pemilik:** invoice, pembayaran, dan kwitansi mudah diikuti; keputusan harga berdasarkan biaya aktual dan food cost yang terlihat.
- **Untuk operasi:** tiga cara input mengurangi pekerjaan berulang; satu pembelian yang disetujui memperbarui kas, stok, dan riwayat harga bahan, lalu menawarkan pembaruan HPP melalui persetujuan terpisah.
- **Untuk kepercayaan:** rumus dan data sumber terlihat; AI menampilkan draft, alasan, dan dampak sebelum tindakan disetujui.
- **Untuk migrasi:** CSV dan AI membantu memindahkan banyak data lama tanpa mengetik ulang satu per satu.

Nilai tersebut masih perlu dibuktikan lewat pengujian pengguna. Tidak ada klaim penghematan waktu atau peningkatan laba sebelum pengukuran.

## 6. Rancangan menu dan skenario nilai utama

### Menu navigasi utama: 8 menu dan avatar AI

| No. | Menu | Isi utama |
|---:|---|---|
| 1 | Dashboard | Ringkasan pemasukan yang sudah diterima, pengeluaran, kas, invoice belum dibayar/jatuh tempo, dan tindakan yang perlu perhatian |
| 2 | Invoice & Kwitansi | Buat invoice manual/AI, daftar dan status invoice, konfirmasi pembayaran, unduh PDF invoice/kwitansi |
| 3 | Menu & HPP | Menu yang tersedia, harga jual, resep batch, komponen, simulasi harga, dan food cost |
| 4 | Bahan & Stok | Bahan, kemasan, biaya per unit, jumlah stok, mutasi, dan peringatan |
| 5 | Pengeluaran | Pembelian bahan, biaya operasional, input manual/AI, dan draft hasil OCR bon |
| 6 | Kas & Laporan | Tempat kas, arus masuk/keluar, ringkasan penjualan dan pengeluaran |
| 7 | Campaign & Diskon | Promosi menu, diskon per item, periode aktif, dan dampaknya pada harga jual |
| 8 | Mitra | Cari dan kelola pelanggan/pemasok. Impor CSV pelanggan dengan pratinjau. |

Pelanggan dan pemasok memakai data master pada menu Mitra. Invoice dapat menambahkan pelanggan langsung dari draft. Tombol impor CSV berada di setiap menu yang memiliki data impor, bukan di navigasi utama. AI Agent tampil sebagai avatar yang selalu tersedia dan membuka panel chat dari halaman mana pun. Pengaturan profil, mata uang, dan pajak berada di menu akun/pengaturan. Detail stok, HPP, dan food cost hanya tampil pada menu terkait, bukan pada dashboard utama. Katalog dari website menu Mochi Hipud menjadi masukan untuk menyiapkan contoh data Menu & HPP.

### Skenario utama lomba

Pemilik mengimpor CSV bahan, menu, dan resep dari menu masing-masing. Ia mengunggah bon pembelian bahan untuk satu menu mochi pada menu Pengeluaran. OCR menyiapkan draft; pemilik mengoreksi dan menyetujuinya. Aplikasi menaikkan stok, mengurangi kas, dan mencatat harga bahan terbaru. Karena harga itu berbeda dari harga dasar HPP, avatar AI memberi peringatan dan menampilkan simulasi HPP/food cost baru. Pemilik mendiskusikan pilihan harga dengan chatbot, lalu memutuskan apakah harga dasar HPP dan harga jual menu diubah. Berikutnya ia membuat invoice manual atau memakai draft AI. Ketika pembeli membayar tunai, invoice menjadi Lunas, kwitansi terbit, dan kas bertambah satu kali. Dashboard memperbarui ringkasan kas dan invoice; detail HPP tetap pada menu Menu & HPP.

## 7. Keputusan dan hal yang perlu dirampungkan bersama Business Owner

| Keputusan | Hasil | Status |
|---|---|---|
| Studi kasus awal | Mochi Hipud, UMKM makanan dengan kalkulator menu dan website menu | Dikonfirmasi pengguna |
| Platform | Web responsif di Vercel | Dikonfirmasi pengguna |
| Cakupan lomba | HPP/menu, invoice, CSV berbantuan AI, OCR bon, dashboard, campaign/diskon, dan chatbot | Dikonfirmasi pengguna |
| Invoice | Manual dan draft AI; invoice lunas tetap tersimpan, kwitansi terpisah | Dikonfirmasi pengguna |
| Pembayaran tunai langsung | Buat invoice, tandai Lunas, buat kwitansi, catat kas sekali | Dikonfirmasi pengguna |
| Pembayaran sebagian | Tidak masuk cakupan lomba | Dikonfirmasi pengguna |
| Invoice belum dibayar | Berstatus Belum Dibayar; belum menambah pemasukan/kas dan tanpa modul piutang | Dikonfirmasi pengguna |
| Mata uang | Rupiah | Dikonfirmasi pengguna |
| Pajak pada invoice | Opsi tanpa pajak atau pajak yang diatur pengguna; dihitung setelah diskon per item | Dikonfirmasi pengguna |
| Diskon | Per item; campaign tersedia sebagai menu | Dikonfirmasi pengguna |
| Cara input | Manual, CSV pada tiap menu, dan AI Agent; OCR untuk bon pembelian | Dikonfirmasi pengguna |
| HPP dan food cost | Harga awal menjadi dasar HPP; harga pembelian baru memicu peringatan dan simulasi, bukan perubahan otomatis | Dikonfirmasi pengguna |
| Struktur navigasi | 8 menu utama, avatar AI selalu tersedia, pengaturan terpisah | Disusun dari arahan pengguna; perlu review tampilan |

**Catatan persetujuan:** seluruh pertanyaan produk sebelumnya telah dijawab. Dokumen ini siap ditinjau sebagai satu kesatuan oleh Business Owner. Status persetujuan formal, nama, dan tanggal dicatat setelah review. SRS, FRS, dan NFR telah diselaraskan dengan revisi ini dan siap ditinjau bersama.
