# Persiapan integrasi frontend INVOA (#9)

Modul TypeScript ini menghubungkan pemuatan data, konfirmasi transaksi, dan panel agen. Belum ada halaman React atau server bisnis pada `main` saat modul dibuat. Tim frontend memasukkan rute dan pemeriksa respons setelah tim backend menerbitkan kontraknya.

## Alur per sesi

Buat satu store dan satu panel di layout setelah login. Gunakan token milik sesi aktif. Ketika logout atau berganti profil, panggil `panel.dispose()` dan `data.dispose()`, lalu buat instance baru. Backend tetap memeriksa sesi, hak profil, versi, dan idempotensi.

Contoh berikut memakai URL origin API tanpa awalan path. `routes` dan `decode` berasal dari aplikasi. Setiap fungsi decode menerima JSON bertipe `unknown`, mengembalikan data yang sudah diperiksa, atau melempar galat bila bentuknya salah.

```ts
import { createApi } from "./src/api.ts";
import { createDataStore } from "./src/data.ts";
import { createPanel } from "./src/panel.ts";
import { createAgentClient } from "../agent-security/web/src/lib/agentClient.ts";

const api = createApi({ baseUrl, getToken });
const data = createDataStore({
  expenses: signal => api.read(routes.expenses, decode.expenses, signal),
  stock: signal => api.read(routes.stock, decode.stock, signal),
  cash: signal => api.read(routes.cash, decode.cash, signal),
  dashboard: signal => api.read(routes.dashboard, decode.dashboard, signal),
});
const panel = createPanel(createAgentClient({ baseUrl, getToken }), data.refresh);
```

Muat data saat halaman dibuka. Hubungkan tombol muat ulang ke `data.load(name)`. Status tersedia lewat `useSyncExternalStore(data.subscribe, () => data.read(name))`. Tampilkan indikator untuk `loading`, ajakan menambah data untuk `empty`, pesan dan tombol muat ulang untuk `error`, serta data untuk `ready`. Untuk daftar berpaginasi, tentukan kondisi kosong di decoder atau komponen daftar.

Pasang satu `ApprovalPanel` dari #17 di layout bersama agar draft bertahan ketika menu berubah. Hubungkan pengiriman pesan ke `panel.start(prompt)`. Contoh pemakaian di komponen React klien:

```tsx
const state = useSyncExternalStore(panel.subscribe, panel.read);
return (
  <ApprovalPanel
    state={state}
    onApprove={panel.onApprove}
    onCancel={panel.onCancel}
    onRevise={panel.onRevise}
    onRetry={panel.onRetry}
    onSelectCandidate={selectCandidate}
    onOpenManualForm={openManualForm}
  />
);
```

`selectCandidate` dan `openManualForm` milik aplikasi. Klien #17 saat ini menyediakan buat, revisi, setujui, dan batal. Kontrak pemilihan kandidat belum tersedia. Jika versi kedaluwarsa, tindakan buat ulang memakai pesan awal. Pengguna perlu meninjau dan menerapkan kembali koreksi.

## Kontrak yang perlu disepakati

| Layar | Data atau aksi yang diperlukan | Setelah server mengonfirmasi |
|---|---|---|
| Pengeluaran | Form pembelian, biaya, bon OCR, CSV | `refresh("purchase")` atau `refresh("expense")` |
| Menu & HPP | Resep dan angka aktif serta simulasi dari #19 | `refresh("recipe")` setelah simpan. Simulasi tidak mengubah data aktif |
| Invoice & Kwitansi | Terbit, pembayaran penuh, tunai, PDF privat | `invoice`, `payment`, atau `cashSale` |
| Dashboard | Ringkasan keuangan dan invoice | Ambil angka dari server setiap kali data terkait berubah |
| Bahan & Stok | Bahan, stok dan harga | `material` |
| Kas & Laporan | Akun kas, mutasi, periode laporan | Muat ulang kas setelah transaksi berjalan |
| Campaign & Diskon | Campaign, diskon per item, pajak dari pengaturan | `campaign` atau `tax` |
| Mitra | Pencarian dan tambah pelanggan dari draft invoice | `customer`. Pertahankan baris draft di state formulir |

Issue #9 mencantumkan tujuh menu. SRS bagian 4 juga memuat Mitra. Modul menyediakan data `partners` terpisah dari daftar tujuh menu. Konfirmasi navigasinya dengan tim UI. Aturan stok invoice masih mengikuti usulan ADR #18. Frontend hanya membaca ulang stok.

## Form, unggahan, dan PDF

- Gunakan `api.post(path, payload, decode, key)` untuk JSON atau FormData. Untuk penulisan manual, pertahankan satu kunci per aksi sampai hasilnya jelas. Jangan mengulangi penulisan secara otomatis. Batasi sumber rute ke konfigurasi aplikasi. Izinkan header Authorization, Content-Type dan Idempotency-Key di server untuk origin frontend.
- Untuk #12, tampilkan baris valid, duplikat, gagal serta dampak per rekening dari `impact.cash_by_account`. Setelah pengguna menyetujui, panggil `api.confirm(path, {id: preview.batch_id, version: preview.version}, decode)`. Untuk OCR pakai `draft.id`. Path harus memuat ID objek yang di-encode oleh pembuat rute. Body memuat `expected_version` dan header memakai `id:vN`. Format ini mengikuti #17 dan masih perlu dikonfirmasi untuk #12.
- Panggil `data.refresh(change)` setelah sukses. CSV pelanggan, bahan, resep, invoice historis dan biaya historis memakai `customer`, `material`, `recipe`, `csvInvoice`, dan `historicalExpense`. Untuk biaya berjalan gunakan `expense`. Jika pembacaan gagal, ulangi hanya `load` untuk halaman terkait.
- `api.pdf(path)` mengembalikan Blob PDF terautentikasi. Buat URL objek sementara untuk unduhan dan lepaskan setelah dipakai. Unduhan lewat redirect ke penyimpanan eksternal memerlukan kontrak terpisah.

## Verifikasi lokal

Node 22.20.0, npm 11.6.2 dan TypeScript 5.9.3. Jalankan dari direktori ini.

```sh
npm ci
npm run typecheck
npm test
```

Untuk uji tambahan dengan kode #17, sediakan `../agent-security` atau arahkan `AGENT_MODULE` ke folder `modules/agent-security` dari checkout #17 di luar node_modules. Jalankan `npm run test:agent`. Tes menggunakan contoh JSON dan klien asli #17 dengan HTTP simulasi.

Uji aplikasi yang masih diperlukan setelah serah terima UI dan server meliputi sesi kedaluwarsa, akses lintas profil, transaksi manual dan unggahan, pembayaran dan PDF, perpindahan menu saat draft terbuka, serta pemulihan setelah jaringan terputus di desktop dan ponsel.
