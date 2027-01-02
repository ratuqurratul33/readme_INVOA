# Glosarium Domain INVOA

Glosarium ini mendefinisikan istilah bisnis inti agar dokumentasi, skema data, API, dan panel agen memakai makna yang seragam.

## Profil Usaha
Satu entitas bisnis terisolasi yang memiliki data mitra, bahan, resep, menu, kas, invoice, dan audit sendiri. Pada rilis lomba terdapat satu profil sintetis: Mochi Hipud.

## Mitra
Entitas pihak eksternal yang bertransaksi dengan usaha. Satu mitra memiliki peran `customer` (pelanggan), `supplier` (pemasok), atau `both` (keduanya). Pelanggan yang ditambahkan dari draft invoice disimpan pada daftar Mitra yang sama.

## Tempat Kas
Akun penyimpanan dana usaha (kas tunai, rekening bank, atau e-wallet) tempat mutasi kas masuk dan keluar dicatat. Saldo tempat kas selalu sama dengan saldo awal ditambah seluruh mutasi kas sah.

## Jenis Mutasi Kas dan Kanal Input
Jenis mutasi kas menyatakan peristiwa bisnis yang menggerakkan dana (saldo awal, pembayaran invoice, pembelian bahan, biaya operasional, atau penyesuaian). Kanal input menyatakan jalur masuk data tersebut (manual, CSV, OCR, AI, atau seed demo). Keduanya dipisahkan agar satu peristiwa bisnis tetap unik sekaligus tetap dapat diaudit asal pencatatannya.

## Bahan dan Satuan Dasar
Item persediaan berupa bahan baku makanan atau kemasan. Setiap bahan memiliki satu satuan dasar tetap (`g`, `ml`, atau `pcs`). Jumlah pembelian dalam satuan turunan yang kompatibel (misalnya `kg` atau `l`) selalu diseragamkan ke satuan dasar.

## Harga Dasar HPP Aktif
Biaya per satuan dasar yang telah disetujui pemilik sebagai acuan resmi perhitungan HPP menu. Pembelian bahan dengan harga berbeda tidak mengubah nilai ini secara otomatis.

## Harga Beli Terakhir
Biaya per satuan dasar dari transaksi pembelian bahan terbaru yang sudah disetujui. Dipakai sebagai masukan simulasi dan peringatan perubahan biaya, terpisah dari Harga Dasar HPP Aktif.

## Resep Komponen
Daftar bahan beserta jumlahnya untuk menghasilkan sejumlah porsi dalam satu batch produksi (misalnya adonan kulit atau batch Mochi Original Box).

## HPP per Porsi
Total biaya komponen yang dipakai dalam satu porsi menu ditambah biaya kemasan dan biaya langsung lain yang tercatat.

## Food Cost
Rasio biaya produksi terhadap harga jual per porsi, dinyatakan dalam persen: `(HPP per porsi / harga jual per porsi) x 100%`.

## Margin Kotor
Selisih harga jual dengan HPP per porsi terhadap harga jual, dinyatakan dalam persen: `((harga jual per porsi - HPP per porsi) / harga jual per porsi) x 100%`. Nilai negatif berarti jual rugi.

## Simulasi HPP
Perhitungan perbandingan yang memakai harga beli terbaru atau harga jual usulan tanpa mengubah Harga Dasar HPP Aktif maupun harga jual menu yang sedang berlaku.

## Invoice
Dokumen tagihan penjualan kepada pelanggan. Memiliki status:
- **Draft**: belum diterbitkan dan belum berdampak ke stok maupun kas.
- **Belum Dibayar** (peristiwa Terbit): sudah diterbitkan, stok bahan telah dicatat keluar sesuai `ADR-0001`, tetapi belum menambah kas atau pemasukan.
- **Lunas**: pembayaran penuh sudah diterima dan dicatat satu kali pada tempat kas. Dokumen invoice tetap tersimpan.
- **Batal**: dibatalkan sebelum Lunas; jika sebelumnya sudah Terbit, stok yang sempat keluar dikembalikan.

## Invoice Historis
Invoice lama yang masuk lewat impor CSV. Invoice historis berstatus Lunas disimpan sebagai riwayat tanpa menambah saldo kas maupun pemasukan baru.

## Kwitansi
Dokumen bukti bayar terpisah yang terbit setelah pembayaran penuh satu invoice dikonfirmasi (atau dalam satu langkah pada transaksi tunai langsung). Satu pembayaran menghasilkan tepat satu kwitansi.

## Rencana Aksi (Draft HITL)
Usulan perubahan data yang disusun oleh AI Agent, OCR bon, atau impor CSV. Berisi rincian dampak sebelum dan sesudah, serta versi acuan. Tidak menulis transaksi bisnis sebelum pemilik menekan Simpan.
