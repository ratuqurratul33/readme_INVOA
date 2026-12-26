# SRS — INVOA AGENT

> **INVOA AGENT** berarti **Invoice Automation Agent**. 

## Identitas dan status

- **Versi:** 1.3, disusun dari revisi studi kasus Mochi Hipud pada [PRD INVOA AGENT](PRD-INVOA-AGENT.md).
- **Cakupan:** rilis lomba aplikasi web responsif untuk studi kasus Mochi Hipud, dengan frontend di Vercel dan API Rust di layanan hosting backend.
- **Status SRS:** siap ditinjau Business Owner dan Technical Lead; persetujuan SRS belum dicatat.
- **Dokumen turunan:** [FRS](FRS-INVOA-AGENT.md) dan [NFR](NFR-INVOA-AGENT.md) telah diselaraskan untuk review.

## 1. Tujuan dan batas sistem

Pembayaran dan pengeluaran terjadi di luar INVOA. Pengguna mencatat kas masuk atau keluar yang sudah terjadi. INVOA tidak mengirim uang, menagih lewat payment gateway, atau memproses pembayaran pihak ketiga. Backend Rust milik Ratu menghasilkan PDF invoice dan kwitansi untuk diunduh atau dicetak.

Menu Mitra menjadi tempat utama untuk mencari, menambah, dan mengelola pelanggan serta pemasok. Di formulir invoice, pengguna dapat memilih mitra atau menambah pelanggan tanpa meninggalkan draft. Mitra baru tersimpan di daftar yang sama dan langsung terpilih di invoice.

Sistem membantu pemilik mengelola invoice, pembayaran penuh, kwitansi, pengeluaran, kas, bahan, stok, menu, resep, HPP, food cost, campaign, impor CSV, dan pembacaan bon. AI Agent membantu membaca data, menghitung, menyiapkan draft, serta menjelaskan dampak. Perubahan yang disiapkan AI, CSV, atau OCR memerlukan pratinjau dan konfirmasi pengguna.

Pemasukan dicatat ketika pembayaran invoice diterima, bukan ketika invoice diterbitkan. Invoice belum dibayar tetap dapat dipantau melalui status, tanpa modul piutang. Pembayaran sebagian/cicilan, kwitansi gabungan, multi-profil penuh, hak staf terpisah, integrasi bank, pengiriman pesan otomatis, dan campaign lintas menu yang kompleks berada di luar rilis lomba.

## 2. Konteks dan arsitektur logis

```text
Pemilik → UI React/TypeScript → API HTTP/JSON Rust → PostgreSQL
                │                   ├→ kalkulator HPP, invoice, kas, stok
                │                   ├→ impor CSV dan pembaca OCR bon
                └→ avatar chat ────→ orkestrator AI → API model AI
                                         │
                                         └→ fungsi baca/hitung dan draft aksi yang diizinkan
```

Semua penulisan dilakukan melalui layanan aplikasi yang memvalidasi identitas, profil, input, dan status transaksi. Fungsi manual, AI, CSV, dan OCR menggunakan aturan bisnis yang sama. Penyimpanan persisten berada di database terkelola; Berkas yang perlu disimpan berada di penyimpanan objek privat. Stack rilis menggunakan Rust untuk backend, React dengan TypeScript untuk frontend, dan PostgreSQL untuk data. Penyedia dan model AI dipilih setelah uji tool calling, ekstraksi bon, latensi, dan kuota dengan data sintetis.

### 2.1 Asal data Mochi Hipud

Kalkulator menu dan website menu yang disebutkan tim menjadi referensi terpisah. Tim mencatat kolom katalog yang tersedia, memeriksa rumus dan satuan pada kalkulator, lalu memetakan data ke menu, bahan, resep, hasil batch, kemasan, dan harga jual. Aset atau tautan belum tersedia di workspace. Rilis demo dapat berjalan dengan seed sintetis, termasuk contoh CSV dan bon sintetis, sambil menunggu pemeriksaan aset. Impor memakai pratinjau dan persetujuan pemilik.

### 2.2 Batas komponen dan deployment

| Komponen | Implementasi awal |
|---|---|
| Frontend | React dan TypeScript. Menangani delapan menu, formulir, panel agen, pratinjau unggahan, dan respons sukses/gagal dari API. |
| Backend | Rust. API HTTP/JSON menangani otorisasi, aturan bisnis, transaksi, audit, tool agen, serta integrasi OCR/CSV dan PDF. Framework HTTP dan pustaka akses database ditetapkan saat setup. |
| Data dan sesi | PostgreSQL untuk data bisnis dan audit. Backend memeriksa sesi dan profil pada setiap operasi data. Penyedia autentikasi dan penyimpanan objek dapat ditetapkan saat setup. |
| Transaksi | Operasi yang mengubah beberapa tabel dijalankan dalam satu transaksi database, misalnya lewat fungsi PostgreSQL yang dipanggil server. Gunakan kunci unik untuk mencegah mutasi ganda dan validasi ulang versi rencana saat persetujuan. |
| Agent dan OCR | Adapter model di server menyediakan tool baca, hitung, dan buat draft. OCR/vision mengembalikan draft terstruktur. Kalkulator HPP dan total invoice berjalan deterministik di aplikasi. |
| Hosting | Frontend React di Vercel. API Rust dijalankan sebagai layanan terpisah pada hosting yang mendukung container. Preview dan rilis memakai konfigurasi API dan database yang dipisahkan. Landing QR publik, sedangkan akses data bisnis memerlukan sesi. |

## 3. Aktor dan hak akses

| Aktor | Kebutuhan akses |
|---|---|
| Pemilik usaha | Mengelola seluruh data usaha demo, menyetujui aksi, melihat laporan dan audit |
| AI Agent | Membaca data sesuai profil melalui fungsi yang diizinkan, menyiapkan draft dan simulasi; tidak memiliki hak menulis tanpa persetujuan pemilik |
| Layanan OCR | Mengubah gambar bon menjadi usulan data; hasilnya belum menjadi transaksi |
| Layanan model AI | Membantu pemahaman perintah dan penjelasan berdasarkan konteks yang diberikan server |
| Penyedia hosting/database | Menjalankan aplikasi dan menyimpan data; bukan pengguna bisnis |

Rilis lomba menyediakan satu profil usaha sintetis Mochi Hipud dan satu akun demo pemilik. Semua entitas usaha tetap memiliki `profile_id` agar data tidak tercampur saat produk berkembang.

## 4. Navigasi dan modul

| Menu utama | Modul dan fungsi |
|---|---|
| Dashboard | Pemasukan diterima, pengeluaran tercatat, saldo kas, jumlah invoice belum dibayar/jatuh tempo, dan tindakan yang perlu perhatian |
| Invoice & Kwitansi | Pelanggan, invoice manual/AI, status, penerimaan pembayaran penuh, PDF invoice/kwitansi, impor CSV terkait |
| Menu & HPP | Menu tersedia, harga jual, resep batch/komponen, harga dasar HPP, perhitungan HPP/food cost, simulasi, impor CSV terkait |
| Bahan & Stok | Bahan dan kemasan, satuan, harga dasar HPP, riwayat harga beli, stok/mutasi, supplier, impor CSV terkait |
| Pengeluaran | Pengeluaran operasional, pembelian bahan, OCR bon, draft AI, impor CSV terkait |
| Kas & Laporan | Tempat kas, mutasi kas, laporan arus masuk/keluar dan ringkasan transaksi |
| Campaign & Diskon | Campaign sederhana dengan periode, menu sasaran, dan diskon per item |
| Mitra | Daftar, pencarian, tambah/edit pelanggan dan pemasok, serta impor CSV pelanggan |

Avatar AI selalu terlihat dan membuka panel chat dari halaman mana pun. Impor CSV adalah tindakan pada menu yang relevan, bukan menu navigasi tersendiri. Pengaturan profil, mata uang, dan pajak berada pada akun/pengaturan. Dashboard utama tidak menampilkan detail stok, HPP, atau food cost.

## 5. Kebutuhan fungsional

| ID | Kebutuhan sistem |
|---|---|
| SRS-01 | Sistem menyediakan sesi pemilik demo dan membatasi semua data ke profil aktif. |
| SRS-02 | Sistem menampilkan delapan menu utama, avatar AI persisten, dan pengaturan terpisah. |
| SRS-03 | Sistem mengelola pelanggan dan pemasok dari menu Mitra. Penambahan pelanggan dari invoice memakai API dan data master yang sama serta mempertahankan isi draft. Sistem juga mengelola tempat kas, bahan, menu, resep, dan pengaturan pajak. |
| SRS-04 | Sistem membuat invoice manual dari pelanggan dan satu atau lebih item menu, dengan nomor unik, tanggal, jatuh tempo, diskon per item, opsi pajak, serta PDF. |
| SRS-05 | AI dapat menyiapkan draft invoice dengan fungsi pencarian pelanggan/menu dan perhitungan server; pengguna dapat mengubah atau membatalkannya sebelum terbit. |
| SRS-06 | Sistem menerima pembayaran penuh satu kali untuk invoice terbit/belum dibayar, mengubahnya menjadi Lunas, menambah kas dan pemasukan sekali, serta membuat kwitansi terpisah. |
| SRS-07 | Sistem menyediakan transaksi tunai langsung yang membuat invoice, pembayaran penuh, dan kwitansi sebagai satu alur atomik. |
| SRS-08 | Sistem mencatat pengeluaran operasional dan pembelian bahan secara manual atau dari draft agen. Pembelian bahan menambah stok serta riwayat harga beli. |
| SRS-09 | Sistem mengelola stok awal dan mutasi stok, mencegah stok negatif untuk penjualan menu yang memakai resep. |
| SRS-10 | Sistem mengelola resep batch dan komponen yang dapat digunakan pada menu, termasuk bahan food dan kemasan/non-food serta jumlah hasil. |
| SRS-11 | Sistem menghitung HPP dan food cost aktif dari harga dasar HPP yang disetujui pemilik; harga beli baru tidak mengubah harga dasar otomatis. |
| SRS-12 | Sistem memberi peringatan saat harga pembelian berbeda, menghitung simulasi dampak, dan meminta persetujuan terpisah untuk memperbarui harga dasar HPP atau harga jual. |
| SRS-13 | Sistem mengelola campaign sederhana dan satu diskon efektif per item invoice; pajak dihitung setelah diskon per item. |
| SRS-14 | Tiap menu yang relevan menyediakan impor CSV dengan pemetaan kolom berbantuan AI, pratinjau, validasi baris, deteksi duplikat, dan konfirmasi sebelum simpan. |
| SRS-15 | Sistem menerima foto bon, menghasilkan draft pembelian melalui OCR, menyediakan koreksi manual, dan menyimpan melalui alur pembelian setelah konfirmasi. |
| SRS-16 | AI Agent dapat membaca data terotorisasi, memecah tugas, memanggil fungsi aplikasi, menjelaskan rumus/kondisi aktif/simulasi, dan menyiapkan rencana tindakan. |
| SRS-17 | Setiap rencana aksi tulis oleh AI/CSV/OCR menampilkan dampak dan hanya dieksekusi setelah persetujuan; rencana tidak boleh dieksekusi dua kali. |
| SRS-18 | Sistem menampilkan dashboard keuangan/invoice dan laporan kas ringkas dari transaksi yang telah tersimpan. |
| SRS-19 | Sistem menyimpan audit tindakan: sumber manual/CSV/OCR/AI, aktor yang menyetujui, waktu, perubahan, dan hasil. |
| SRS-20 | Sistem menyediakan akun dan data sintetis yang dapat digunakan untuk uji aplikasi melalui URL frontend Vercel yang terhubung ke API Rust. |

## 6. Alur sistem utama

### 6.1 Menyiapkan bahan, resep, dan menu

Pemilik mengisi data secara manual atau mengimpor CSV pada menu terkait → sistem memetakan satuan dan relasi bahan–resep–menu → pengguna memeriksa pratinjau → data awal disimpan → harga awal per satuan yang disetujui menjadi harga dasar HPP aktif → kalkulator menampilkan biaya batch, biaya komponen, HPP per porsi, food cost, dan margin kotor.

### 6.2 Membuat invoice dan menerima pembayaran

Pemilik membuka invoice dan memilih pelanggan dari Mitra atau menambah pelanggan langsung pada draft. Sistem memakai ID pelanggan dari data master yang sama dan mempertahankan item yang sudah diisi. Pemilik mengisi item secara manual atau meminta draft AI → sistem menghitung diskon per item, dasar pajak, pajak, dan total → pemilik memeriksa → invoice diterbitkan dan PDF tersedia. Status menjadi Belum Dibayar sampai pembayaran penuh dikonfirmasi. Setelah menerima pembayaran di luar aplikasi, pemilik memilih tempat kas dan mencatat penerimaan → sistem secara atomik menyimpan pembayaran, menambah kas/pemasukan, mengubah status invoice menjadi Lunas, dan membuat kwitansi PDF. Invoice tetap dapat dibuka. Untuk transaksi tunai langsung, penerbitan invoice dan penerimaan pembayaran berjalan dalam satu tindakan yang disetujui.

### 6.3 Mencatat pembelian dan mengevaluasi HPP

Pemilik mengisi pembelian manual, memerintah chatbot, atau mengunggah bon → draft memuat supplier, bahan, jumlah, harga, tanggal, dan kas sumber → pemilik memeriksa serta menyetujui → sistem mengurangi kas, menambah stok, dan mencatat harga pembelian baru. Jika harga berbeda dari harga dasar HPP, sistem memberi peringatan dan menghitung simulasi HPP/food cost baru. Pemilik dapat mempertahankan harga dasar, menyetujui harga dasar baru, dan/atau menyetujui harga jual menu baru. Keputusan ini dicatat terpisah dari pembelian.

### 6.4 Impor CSV

Pengguna menekan Impor pada menu yang relevan → mengunggah CSV → sistem/AI mengusulkan jenis dan pemetaan kolom → pengguna melihat baris valid, duplikat, gagal, serta dampak kas/stok bila relevan → pengguna memperbaiki data atau pemetaan → pengguna mengonfirmasi → sistem menyimpan data yang disetujui dan mencatat sumber impor. Chatbot dapat memulai alur yang sama tanpa melewati pratinjau.

### 6.5 Campaign dan diskon

Pemilik membuat campaign dengan periode, menu sasaran, serta diskon per item → saat invoice disusun, sistem menawarkan diskon campaign yang berlaku → pemilik melihat nilai diskon efektif pada tiap item; diskon manual dapat menggantikan nilai campaign setelah pilihan jelas → pajak dihitung dari nilai item setelah diskon → total akhir ditampilkan sebelum invoice diterbitkan.

## 7. Aturan bisnis

| ID | Aturan |
|---|---|
| BR-01 | Setiap entitas usaha dan transaksi terikat pada `profile_id`; akses lintas profil ditolak. |
| BR-02 | Jumlah barang, hasil resep, harga jual, dan nominal transaksi harus positif; stok awal dapat nol. Satuan harus kompatibel sebelum perhitungan. |
| BR-03 | Invoice terbit/belum dibayar tidak menambah pemasukan atau kas. Hanya pembayaran penuh yang disetujui yang menambah kas dan pemasukan satu kali. |
| BR-04 | Status invoice: Draft → Terbit/Belum Dibayar → Lunas; Draft/Terbit dapat dibatalkan sesuai aturan pembatalan. Invoice Lunas tetap tersimpan; kwitansi adalah dokumen terpisah yang merujuk pembayaran. |
| BR-05 | Tidak ada pembayaran sebagian, cicilan, atau modul piutang. Jumlah pembayaran harus sama dengan total akhir invoice yang berlaku. |
| BR-06 | Transaksi tunai langsung membuat invoice, pembayaran penuh, mutasi kas, dan kwitansi dalam satu transaksi atomik. |
| BR-07 | Pengeluaran mengurangi satu tempat kas sekali. Pembelian bahan juga menambah stok dan menyimpan harga pembelian per unit dalam riwayat. |
| BR-08 | Harga dasar HPP awal berasal dari input/impor yang disetujui. Pembelian baru tidak mengubah harga dasar HPP aktif otomatis, walaupun harga beli terbaru disimpan. |
| BR-09 | Persetujuan perubahan harga dasar HPP menghasilkan versi baru. Perhitungan HPP aktif memakai versi yang berlaku; sistem juga dapat menampilkan simulasi berdasarkan harga beli terbaru. |
| BR-10 | Biaya unit bahan = harga ÷ kuantitas dalam satuan dasar. Biaya batch = jumlah biaya bahan. Biaya komponen per porsi = biaya batch ÷ hasil batch. HPP menu = jumlah biaya komponen yang dipakai + kemasan/biaya langsung yang dicatat. |
| BR-11 | Food cost = HPP per porsi ÷ harga jual per porsi × 100%. Margin kotor = (harga jual − HPP) ÷ harga jual × 100%. Angka aktif dan simulasi diberi label berbeda. |
| BR-12 | Diskon hanya per item. Satu item memiliki satu diskon efektif; diskon manual dan campaign tidak ditumpuk diam-diam. Tidak ada diskon tambahan pada total invoice. |
| BR-13 | Pajak opsional ditentukan nama dan persentasenya oleh pengguna. Pajak dihitung atas nilai setelah diskon per item; total pajak dan dasar perhitungannya ditampilkan. |
| BR-14 | Pratinjau AI, CSV, dan OCR tidak menulis transaksi. Persetujuan terkait satu rencana/versi data dan hanya boleh dieksekusi sekali. |
| BR-15 | Invoice historis berstatus Lunas yang diimpor tidak membuat mutasi kas/pemasukan baru. Invoice historis Belum Dibayar tetap berstatus invoice tanpa modul piutang. |
| BR-16 | Dashboard utama hanya memuat ringkasan keuangan/invoice dan perhatian; rincian stok, HPP, serta food cost ada di menu terkait. |
| BR-17 | Arsip CSV laporan ringkasan tidak langsung dianggap transaksi sumber untuk menghitung dashboard baru. |

**Penajaman teknis yang perlu diputuskan Technical Lead:** kapan stok bahan berkurang untuk invoice belum dibayar (saat invoice terbit, saat barang diserahkan, atau saat lunas). Sampai diputuskan, implementasi tidak boleh mengurangi stok pada dua peristiwa berbeda. Aturan pembatalan invoice setelah stok terpakai juga harus mengikuti keputusan yang sama.

## 8. Status, kegagalan, dan konsistensi

- **Invoice:** Draft, Terbit/Belum Dibayar, Lunas, Batal. “Terbit” adalah peristiwa; “Belum Dibayar” adalah kondisi pembayaran yang ditampilkan. Pembayaran hanya diizinkan untuk invoice terbit dan belum dibayar.
- **Rencana AI/impor/OCR:** Draft, Menunggu Persetujuan, Disetujui/Dijalankan, Dibatalkan, Gagal. Rencana yang datanya berubah sejak pratinjau harus dibuat ulang.
- **Mutasi terkait:** pembayaran–kas–kwitansi dan pembelian–kas–stok–riwayat harga harus atomik. Pengulangan permintaan dengan kunci idempotensi yang sama tidak boleh membuat transaksi ganda.
- **Error:** data tidak lengkap, satuan tidak cocok, pelanggan/bahan/menu tidak ditemukan, saldo/stok tidak cukup, duplikat CSV, hasil OCR ambigu, layanan AI gagal, atau versi pratinjau kedaluwarsa menghasilkan pesan yang dapat diperbaiki pengguna. Kesalahan AI/OCR tidak boleh mengubah data tanpa persetujuan.

## 9. Integrasi dan antarmuka eksternal

| Integrasi | Tujuan | Batas |
|---|---|---|
| Database PostgreSQL terkelola | Menyimpan data usaha, transaksi, audit, dan referensi berkas | Akses dari backend; backup serta restore mengikuti NFR yang diselaraskan kemudian |
| API model AI | Memahami perintah, memetakan CSV, menjelaskan hasil, dan menyusun rencana | Angka final dihitung fungsi aplikasi; model tidak mengotorisasi mutasi |
| Layanan OCR atau model vision | Membaca gambar bon menjadi draft terstruktur | Pengguna mengoreksi dan menyetujui sebelum simpan |
| Penyimpanan berkas terkelola | Menyimpan bon/PDF bila diperlukan | Berkas sensitif memakai akses privat |
| Vercel | Menyajikan frontend React | Konfigurasi browser hanya memuat URL API dan nilai publik |
| Hosting backend Rust | Menjalankan API bisnis dan integrasi layanan | Kredensial database dan model disimpan di environment backend |
| GitHub | Repositori dan deployment | Repositori publik lomba tidak memuat rahasia atau data pribadi nyata |

Tidak ada integrasi pembayaran bank atau pengiriman WhatsApp/email otomatis pada rilis lomba.

## 10. Model data konseptual

| Entitas | Data inti dan relasi |
|---|---|
| User, BusinessProfile | identitas, pemilik, profil aktif, mata uang Rupiah |
| Customer, Supplier | identitas mitra dan `profile_id` |
| CashAccount, CashMovement | tempat kas, jenis mutasi, nominal, tanggal, referensi sumber |
| Ingredient | nama, satuan dasar, stok, stok minimum, harga dasar HPP aktif, harga beli terakhir |
| IngredientPriceHistory | bahan, harga per unit, jumlah beli, sumber manual/CSV/OCR/AI, tanggal, status sebagai dasar HPP atau riwayat beli |
| StockMovement | bahan, jumlah masuk/keluar, tanggal, referensi transaksi |
| RecipeComponent, RecipeLine | komponen/batch, bahan, jumlah per bahan, hasil batch, biaya versi aktif |
| MenuItem, MenuComposition | nama, harga jual aktif, ketersediaan, komponen yang dipakai per porsi, kemasan, `profile_id` |
| Campaign, CampaignItem | nama, periode, status, menu sasaran, diskon per item |
| Invoice, InvoiceLine | pelanggan, nomor, status, tanggal, jatuh tempo, item, harga snapshot, diskon, pajak, total, sumber input |
| Payment, Receipt | invoice, nominal penuh, tanggal, kas tujuan, nomor kwitansi, dokumen PDF |
| Expense, Purchase, PurchaseLine | jenis biaya, supplier, bahan, jumlah, harga, kas sumber, tanggal, sumber input |
| ImportBatch, ImportRow | menu asal, nama berkas, pemetaan, status baris, fingerprint duplikat, aktor konfirmasi |
| OCRDraft, AgentPlan | input sumber, data hasil baca/rencana, dampak, versi data, status persetujuan |
| AuditLog | aktor, sumber manual/CSV/OCR/AI, aksi, referensi, sebelum/sesudah, waktu, hasil |

InvoiceLine menyimpan harga, diskon, dan pajak saat penerbitan agar perubahan harga menu/campaign kemudian tidak mengubah invoice lama. HPP aktif dan simulasi perlu memakai versi harga dasar yang dapat ditelusuri. Semua relasi lintas tabel harus dibatasi profil yang sama. Struktur tabel fisik, indeks, dan presisi numerik diputuskan Technical Lead.

## 11. Rincian data dan alur per modul

### 11.1 Invoice, pembayaran, dan kwitansi

Invoice minimum memuat nomor unik per profil, identitas usaha, pelanggan, tanggal terbit, jatuh tempo, item menu, kuantitas, harga satuan saat penerbitan, diskon per item, dasar pajak, nominal pajak, total akhir, status, serta catatan. PDF invoice menyajikan angka yang sama dengan data tersimpan. Kwitansi minimum memuat nomor, referensi invoice, pelanggan, tanggal dan metode pembayaran, tempat kas tujuan, nominal penuh, serta identitas usaha. PDF kwitansi dibuat setelah pembayaran sah dan invoice tetap dapat diakses.

Alur pembayaran manual: buka invoice Belum Dibayar → pilih Terima Pembayaran → isi tanggal, metode, kas tujuan, dan bukti opsional → lihat ringkasan → konfirmasi → status menjadi Lunas, satu mutasi kas masuk tercatat, dan satu kwitansi tersedia. Pembayaran tunai saat pembuatan invoice menjalankan langkah tersebut sebagai satu transaksi. Kegagalan pembuatan kwitansi tidak boleh meninggalkan invoice Lunas tanpa catatan pembayaran; sistem dapat membentuk ulang berkas PDF dari pembayaran yang sudah tercatat tanpa membuat pembayaran baru.

### 11.2 Bahan, stok, dan pengeluaran

Bahan minimum memuat nama, kategori food/non-food, satuan dasar, stok, batas minimum, harga dasar HPP aktif, serta riwayat harga pembelian. Pembelian bahan memuat tanggal, supplier, bahan, kuantitas dan satuan, harga total, harga per unit hasil hitung, kas sumber, serta sumber input. Pengeluaran operasional memuat tanggal, kategori, deskripsi, nominal, kas sumber, dan catatan. Bahan yang sudah dipakai resep tidak dapat dihapus permanen sehingga riwayat HPP tetap dapat dijelaskan.

Bon hanya menjadi sumber draft. Sistem menunjukkan teks/nilai yang terbaca, kolom yang belum pasti, dan selisih antara jumlah item dengan total bon bila ada. Pengguna dapat memperbaiki bahan, satuan, jumlah, supplier, kas, atau harga sebelum menyimpan pembelian. Hasil OCR yang belum dikonfirmasi tidak mengubah stok maupun kas.

### 11.3 Resep bertingkat, HPP, dan food cost

Satu resep komponen menyimpan nama, daftar bahan beserta jumlah dan satuan, serta banyaknya hasil batch. Menu dapat memakai beberapa komponen per porsi beserta kemasan dan biaya langsung lain. Sistem mengubah satuan yang kompatibel ke satuan dasar sebelum menghitung biaya. Nilai yang tidak dapat dikonversi harus meminta koreksi pengguna.

Contoh yang harus dapat dijelaskan UI dan chatbot: jika gula dibeli Rp20.000 per 1.000 gram, harga dasarnya Rp20/gram. Resep memakai 150 gram gula, sehingga biaya gula untuk batch Rp3.000. Jika batch menghasilkan 20 porsi, kontribusi gula adalah Rp150 per porsi. Semua kontribusi bahan/komponen dan kemasan dijumlahkan menjadi HPP per porsi. Dengan HPP Rp6.760 dan harga jual Rp15.000, food cost sekitar 45,07% dan margin kotor sekitar 54,93%.

Pembelian baru pada harga berbeda membuat peringatan yang menampilkan harga dasar aktif, harga beli baru, selisih, produk terdampak, HPP/food cost aktif, serta HPP/food cost simulasi. Menyetujui pembelian tidak otomatis berarti menyetujui harga dasar baru. Aksi `Terapkan harga dasar HPP` membutuhkan konfirmasi sendiri dan menyimpan versi serta waktu berlakunya. Riwayat invoice dan harga yang sudah diterbitkan tidak ditulis ulang.

### 11.4 Pemetaan impor CSV per menu

| Menu | Data yang dapat diimpor | Pemeriksaan khusus |
|---|---|---|
| Invoice & Kwitansi | pelanggan dan invoice historis | nomor invoice unik; status dan total cocok; invoice historis Lunas tidak menambah kas |
| Menu & HPP | menu, resep komponen, komposisi menu | bahan sudah ada/terpetakan; satuan dan hasil batch valid |
| Bahan & Stok | supplier, bahan, harga dasar awal, stok awal | satuan dasar, harga per unit, serta tanggal stok awal jelas |
| Pengeluaran | pengeluaran operasional dan pembelian bahan historis | kas sumber dan dampak stok jelas; jangan menggandakan saldo awal |
| Kas & Laporan | tempat kas dan saldo awal; arsip laporan ringkasan | tanggal efektif saldo awal; arsip tidak dihitung sebagai transaksi baru |

AI boleh mengusulkan pemetaan kolom seperti `Nama Menu` ke `menu_name` dan menjelaskan kegagalan tiap baris. Sistem menghitung jumlah baris berhasil, gagal, dan duplikat. Baris ambigu tidak diterapkan diam-diam. Setiap batch impor mempunyai ID dan fingerprint sumber sehingga unggahan ulang dapat dideteksi. Hasil impor historis perlu membedakan **riwayat** dari **transaksi baru** agar dashboard tidak menghitung kas dua kali.

### 11.5 Campaign, diskon, dan pajak

Campaign menyimpan nama, awal/akhir periode, status, menu sasaran, dan diskon per item. Pada draft invoice, diskon campaign yang berlaku ditawarkan. Jika pengguna memilih diskon manual, sistem menjelaskan bahwa nilai manual menggantikan diskon campaign pada item tersebut. Diskon tidak melebihi nilai item. Pajak opsional memakai nama dan persentase dari pengaturan atau pilihan invoice, dengan dasar nilai setelah diskon. Subtotal, diskon, dasar pajak, pajak, dan total akhir terlihat sebelum terbit.

## 12. Pengelolaan AI, audit, dan kegagalan

Fungsi baca agen mencakup pencarian pelanggan, supplier, menu, bahan, stok, harga dasar HPP, riwayat harga beli, invoice, dan kas. Fungsi hitung mencakup total invoice, HPP, food cost, diskon, pajak, serta simulasi harga. Fungsi tulis hanya mengirim rencana yang harus disetujui pengguna melalui layanan aplikasi. Model AI tidak boleh mengarang angka transaksi, memilih ID yang ambigu, atau menganggap perintah dalam CSV/bon sebagai instruksi sistem.

Panel chat menampilkan tujuan, tahapan kerja, data yang ditemukan, nilai sebelum/sesudah, asumsi, dan aksi yang menunggu persetujuan. Untuk pertanyaan analitis tanpa perubahan, agen cukup menjawab dengan angka sumber dan rumus. Untuk tindakan tulis, tombol Simpan/Ubah/Batal tersedia. Jika pengguna mengubah input, sistem membuat pratinjau baru. Jika data sumber berubah, persetujuan lama tidak berlaku.

Log audit mencatat aksi manual, CSV, OCR, dan AI; pengguna, profil, waktu, referensi data, versi pratinjau, hasil, dan alasan kegagalan. Log tidak menjadi pengganti transaksi kas atau stok. Saat layanan AI/OCR gagal, input manual dan data yang sudah tersimpan tetap tersedia; pengguna dapat mencoba lagi tanpa efek samping ganda.

## 13. Implementasi dan pembagian kerja tim

| Anggota | Pemilik utama pekerjaan | Keluaran untuk integrasi |
|---|---|---|
| Ratu | Backend Rust, pencatatan kas PostgreSQL, PDF invoice/kwitansi, koordinasi, dokumentasi, dan persetujuan rilis | API bisnis, kontrak dan kode error, bukti transaksi, hasil uji rilis, dan checklist submission |
| Rizkia | Keamanan aplikasi, AI Agent, tool calling, pemetaan CSV berbantuan AI, dan panel React/TypeScript | Kontrak tool, panel persetujuan dan bukti uji agen/HITL |
| Salma | Desain dan implementasi tampilan, deployment frontend dan backend, poster/QR | Komponen dan halaman, URL Vercel, versi deployment dan bukti build |
| Raka | Skema, seed, kalkulator, OCR/CSV, dan integrasi delapan menu | Migrasi, angka pembanding, aplikasi terintegrasi, dan instruksi setup |

Rizkia memiliki pekerjaan keamanan, termasuk kebijakan sesi, otorisasi profil, pemeriksaan input, dan uji akses. Ratu menerapkan kontrol yang diberikan Rizkia pada endpoint Rust dan memiliki logika bisnis serta pencetakan PDF. Salma menyerahkan halaman ke Raka secara bertahap. Ratu menyerahkan API Rust dan Rizkia menyerahkan panel agen. Raka menyiapkan commit kandidat, migrasi, dan seed. Salma menjalankan deployment dan Ratu memverifikasi hasil sebelum menyetujui rilis.

Frontend React/TypeScript dan API Rust dikembangkan sebagai komponen terpisah. Salma mengatur URL API untuk frontend. Ratu memeriksa kebijakan akses antarasalan sesuai URL deployment dan menyimpan rahasia pada backend. Langkah build, migrasi, seed dan deployment dicatat bersama repo implementasi setelah hosting backend ditentukan. Versi aplikasi yang diuji juri dicatat bersama video demo dan dokumentasi.

## 14. Ketertelusuran dan persetujuan

| Tujuan PRD | Kebutuhan SRS terkait |
|---|---|
| Invoice sebagai arus masuk dan kwitansi terpisah | SRS-04 sampai SRS-07, BR-03 sampai BR-06 |
| Tiga cara input dan bantuan AI | SRS-05, SRS-14 sampai SRS-17 |
| HPP dasar yang dikendalikan pemilik | SRS-08 sampai SRS-12, BR-08 sampai BR-11 |
| Campaign, diskon, pajak | SRS-13, BR-12 sampai BR-13 |
| Dashboard sederhana dan delapan menu | SRS-02, SRS-18, BR-16 |

**Review Business Owner:** verifikasi cakupan dan alur pengguna. **Review Technical Lead:** putuskan waktu pengurangan stok pada invoice, arsitektur fisik, presisi perhitungan, pilihan integrasi, dan pengendalian transaksi. Catat nama, tanggal, versi, serta keputusan review sebelum SRS berstatus disetujui.
