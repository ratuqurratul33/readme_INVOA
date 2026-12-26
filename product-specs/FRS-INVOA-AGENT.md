# FRS — INVOA AGENT

## Status dan aturan pembacaan

**Status:** Draf untuk developer dan QA. Acuan: [PRD](PRD-INVOA-AGENT.md) dan [SRS](SRS-INVOA-AGENT.md). Semua skenario menggunakan profil demo Mochi Hipud dan rupiah. Pesan error harus mudah dipahami pengguna; kode error harus stabil untuk pengujian. Perubahan data wajib ditangani server, bukan hanya UI.

## F-01 — Masuk dan memilih konteks profil

**Input:** kredensial akun demo. **Output:** sesi sah dan profil aktif. **Alur utama:** pengguna masuk → server memverifikasi → dashboard tampil dengan data profil aktif. **Alternatif:** sesi lama masih sah, pengguna langsung ke dashboard. **Validasi:** setiap akses API harus mempunyai sesi dan `profile_id` yang diizinkan. **Error:** kredensial salah (`AUTH_INVALID`), sesi habis (`AUTH_EXPIRED`), profil tidak tersedia (`PROFILE_NOT_FOUND`). **Acceptance criteria:** permintaan tanpa sesi ditolak; pengguna tidak dapat membaca ID data dari profil lain; logout mengakhiri sesi.

## F-02 — Kelola bahan dan supplier

**Input bahan:** nama, satuan dasar, stok awal, biaya awal per satuan, batas minimum. **Input supplier:** nama dan kontak opsional. **Output:** daftar/detail bahan dan supplier. **Alur utama:** pengguna membuka form → mengisi → server memvalidasi → data disimpan → daftar diperbarui. **Alternatif:** edit data; nonaktifkan item yang sudah dipakai transaksi. **Validasi:** nama wajib, satuan konsisten, angka tidak negatif, nama supplier tidak kosong. **Error:** data tidak lengkap (`VALIDATION_ERROR`), ID tidak ada (`NOT_FOUND`), item masih dipakai (`IN_USE`). **Acceptance criteria:** data tersimpan pada profil aktif; bahan yang mempunyai riwayat transaksi tidak dihapus permanen; stok awal menghasilkan catatan mutasi awal.

## F-03 — Kelola produk dan resep

**Input:** nama produk, harga jual, status; daftar bahan dan jumlah per porsi. **Output:** produk, resep, dan HPP terkini. **Alur utama:** buat produk → tambah bahan resep → sistem menghitung HPP → tampilkan harga dan margin. **Alternatif:** edit resep; produk tanpa resep tersimpan sebagai draft tetapi tidak dapat dijual. **Validasi:** harga jual > 0, jumlah tiap bahan > 0, bahan aktif dan dari profil sama; satu bahan tidak muncul dua kali dalam resep. **Error:** resep kosong saat penjualan (`RECIPE_REQUIRED`), bahan tidak ada (`INGREDIENT_NOT_FOUND`), satuan tidak kompatibel (`UNIT_MISMATCH`). **Acceptance criteria:** HPP per porsi mengikuti biaya batch, hasil batch dan kemasan, memakai harga dasar bahan yang disetujui. Harga beli terbaru hanya memperbarui simulasi.

## F-04 — Dashboard

**Input:** profil aktif dan periode tanggal. **Output:** saldo kas, pemasukan diterima, pengeluaran tercatat, status invoice belum dibayar/jatuh tempo, dan tindakan yang memerlukan perhatian. **Alur utama:** buka dashboard → API mengambil agregat profil/periode → UI menampilkan nilai dan waktu pembaruan. **Alternatif:** belum ada transaksi, tampilkan angka nol dan petunjuk mulai. **Validasi:** periode awal tidak melewati akhir. **Error:** permintaan gagal (`DATA_UNAVAILABLE`) dan tombol coba lagi. **Acceptance criteria:** saldo kas = saldo awal + seluruh mutasi kas; dashboard setelah transaksi menunjukkan angka terbaru; pembelian persediaan tampil sebagai arus kas keluar, bukan langsung sebagai HPP penjualan.

## F-05 — Catat pembelian bahan manual

**Input:** tanggal, supplier, kas sumber, satu atau lebih baris bahan (jumlah dan total harga), catatan opsional, kunci idempotensi. **Output:** nomor/ID pembelian, mutasi stok dan kas, harga beli terakhir dan simulasi HPP terdampak. **Alur utama:** isi form → pratinjau total → konfirmasi → server validasi ulang → simpan pembelian, mutasi stok/kas, dan audit secara atomik → tampilkan hasil. **Alternatif:** pengguna mengubah form sebelum simpan; supplier baru dapat dibuat lebih dahulu. **Validasi:** jumlah dan harga > 0; kas sumber satu profil dan saldo cukup; tanggal valid; setiap bahan mempunyai satuan dasar. **Error:** saldo tidak cukup (`INSUFFICIENT_CASH`), data berubah (`STALE_DATA`), duplikasi (`DUPLICATE_REQUEST`), validasi gagal (`VALIDATION_ERROR`). **Acceptance criteria:** pembelian 10 kg gula Rp175.000 mengurangi kas Rp175.000 dan menambah stok 10 kg sekali; harga beli terakhir Rp17.500/kg dan harga dasar HPP aktif tetap; kegagalan satu mutasi membatalkan semua perubahan.

## F-06 — Terbitkan invoice dan catat pembayaran penuh

**Input:** pelanggan, item menu, kuantitas, diskon efektif per item, opsi pajak, dan pilihan kas saat pembayaran. **Output:** invoice, pembayaran, mutasi kas, dan kwitansi terpisah. **Alur:** pratinjau → terbitkan → konfirmasi pembayaran penuh → server menyimpan pembayaran dan kwitansi serta menambah kas secara atomik. Transaksi tunai menjalankan penerbitan dan pembayaran dalam satu aksi. **Acceptance criteria:** invoice belum dibayar tidak menambah kas. Konfirmasi ulang tidak menambah kas kedua kali. Pajak memakai nilai setelah diskon. Aturan waktu pengurangan stok mengikuti keputusan yang dicatat pada SRS.

## F-07 — Analisis HPP dan simulasi harga

**Input:** produk dan target margin 0% sampai kurang dari 100%. **Output:** rincian bahan, HPP per porsi, harga aktif, margin aktif, harga teoritis target, dan simulasi harga yang dibulatkan. **Alur utama:** pengguna memilih produk → API menghitung dengan data terkini → UI menampilkan rumus dan angka → pengguna dapat menyimpan simulasi tanpa mengubah harga aktif. **Alternatif:** margin negatif ditampilkan sebagai rugi; produk tanpa resep menampilkan permintaan melengkapi resep. **Validasi:** harga aktif > 0 dan target margin valid. **Error:** data tidak lengkap (`COST_DATA_INCOMPLETE`), target margin tidak sah (`INVALID_MARGIN`). **Acceptance criteria:** untuk HPP Rp6.760 dan harga Rp15.000, margin tampil sekitar 54,9%; simulasi tidak mengubah `Product.harga_jual`; angka dihitung server.

## F-08 — Perintah agen dan pratinjau

**Input:** teks pengguna dan profil aktif. **Output:** jawaban berbasis data atau rencana aksi berstatus `PENDING_APPROVAL`. **Alur utama:** agen mengurai tujuan → memanggil fungsi baca data bahan/kas/resep → memanggil fungsi perhitungan → menyusun pratinjau berisi transaksi, saldo/stok sebelum-sesudah, HPP/margin terdampak, serta asumsi → pengguna melihat tombol Simpan, Ubah, Batal. **Alternatif:** informasi kurang, agen meminta satu klarifikasi; jika tidak ada kecocokan data, agen menampilkan kandidat tanpa menebak ID. **Validasi:** fungsi agen dibatasi daftar yang diizinkan; argumen diperiksa server; konteks selalu dibatasi profil. **Error:** layanan AI gagal (`AI_UNAVAILABLE`), perintah tidak didukung (`UNSUPPORTED_INTENT`), data ambigu (`AMBIGUOUS_DATA`). **Acceptance criteria:** log memperlihatkan fungsi yang dipanggil; pratinjau tidak mengubah database; angka pratinjau dihitung oleh fungsi aplikasi, bukan angka bebas dari model.

## F-09 — Persetujuan, ubah, dan batal aksi agen

**Input:** ID rencana, pilihan Simpan/Ubah/Batal, versi data atau token pratinjau; input revisi bila Ubah. **Output:** status `EXECUTED`, `REVISED`, `CANCELLED`, atau error. **Alur utama:** pengguna meninjau → Simpan → server memverifikasi pemilik rencana, profil, masa berlaku, dan data dasar → menjalankan mutasi atomik → mencatat audit dan hasil. **Alternatif:** Ubah membuat pratinjau baru; Batal menandai rencana batal tanpa mutasi; perubahan data sejak pratinjau memaksa pratinjau ulang. **Validasi:** satu rencana hanya dapat dieksekusi sekali; harga baru tidak boleh nol/negatif; server memeriksa ulang stok dan kas. **Error:** rencana kedaluwarsa (`PLAN_EXPIRED`), data berubah (`STALE_DATA`), sudah diproses (`PLAN_ALREADY_RESOLVED`), akses ditolak (`FORBIDDEN`). **Acceptance criteria:** Batal menghasilkan nol mutasi; dua klik Simpan menghasilkan tepat satu transaksi; Ubah tidak menerapkan rencana lama; audit menyimpan persetuju dan nilai sebelum-sesudah.

## F-10 — Terapkan perubahan harga

**Input:** produk, harga baru, alasan, persetujuan. **Output:** harga aktif baru dan riwayat harga. **Alur utama:** pengguna memilih simulasi → meninjau harga dan margin baru → mengonfirmasi → sistem menyimpan harga serta riwayat. **Alternatif:** pertahankan harga tanpa perubahan. **Validasi:** harga baru bilangan bulat rupiah > 0; profil cocok; tidak mengubah harga historis transaksi lama. **Error:** produk tidak ada (`NOT_FOUND`), harga tidak valid (`INVALID_PRICE`), versi produk berubah (`STALE_DATA`). **Acceptance criteria:** harga aktif hanya berubah setelah konfirmasi; riwayat memuat harga lama, harga baru, waktu, dan aktor.

## F-11 — Audit aktivitas

**Input:** filter periode, jenis aksi, status. **Output:** daftar aktivitas manual dan agen. **Alur utama:** buka riwayat → sistem menampilkan waktu, aktor, tindakan, hasil, serta referensi transaksi. **Alternatif:** daftar kosong. **Validasi:** hanya data profil aktif. **Error:** gagal mengambil data (`DATA_UNAVAILABLE`). **Acceptance criteria:** setiap pembelian, penjualan, persetujuan, pembatalan, dan perubahan harga mempunyai catatan; pengguna tidak dapat mengubah catatan melalui UI.

## F-12 — Persetujuan perubahan dasar HPP

**Input:** bahan, harga dasar baru dan versi rencana. **Output:** versi harga dasar yang baru dan audit. **Acceptance criteria:** kondisi aktif dan simulasi terlihat terpisah. Batal mempertahankan harga dasar. Pembelian biasa tidak mengubah harga dasar. Persetujuan perubahan harga jual diproses sesuai F-10.

## F-13 — Impor CSV dan OCR bon

**Input:** CSV pelanggan, bahan/stok, menu/resep, invoice atau pengeluaran, atau bon sintetis. **Output:** pratinjau pemetaan/pembacaan dan draft. **Acceptance criteria:** pratinjau menampilkan error, duplikat atau data OCR ambigu. Pengguna dapat mengoreksi sebelum konfirmasi. Bon yang disetujui melewati layanan pembelian yang sama. Impor invoice historis lunas tidak menambah kas.

## Skenario uji end-to-end prioritas

1. Seed sintetis Mochi Hipud memuat menu mochi, resep, bahan, stok, dan kas. Contoh hitungan memakai gula 5 kg dengan harga dasar Rp15.000/kg dan saldo Rp1.000.000.
2. Agen menggunakan tool data dan kalkulator untuk menyiapkan pembelian gula 10 kg Rp175.000. Sebelum Simpan, stok dan saldo tetap.
3. Setelah Simpan, stok menjadi 15 kg, kas Rp825.000, dan harga beli terakhir Rp17.500/kg. Harga dasar tetap Rp15.000/kg. Simulasi menggunakan harga beli terakhir.
4. Batal, klik ulang, rencana kedaluwarsa, dan saldo tidak cukup tidak menghasilkan mutasi tambahan. Harga dasar berubah hanya setelah persetujuan terpisah.
5. Terbitkan invoice untuk menu mochi, lalu konfirmasi pembayaran penuh. Pastikan kas bertambah sekali dan kwitansi tersedia. Ulangi untuk alur tunai langsung.
6. Uji satu contoh per jenis CSV dan satu bon sintetis. Bandingkan hasil HPP dengan hitungan manual dan, ketika aset tersedia, cocokan dengan kalkulator menu Mochi Hipud.
