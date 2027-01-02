# Kontrak API Draft & Persetujuan (Ratu ↔ Rizkia ↔ Raka ↔ Salma)

Seluruh endpoint di bawah ini wajib berada di balik middleware sesi Rust (`Authorization: Bearer <jwt>`).

## 1. Buat Draft dari Agen
`POST /api/agent/drafts`

**Request**
```json
{
  "prompt": "beli gula pasir 10 kg seharga 175rb"
}
```

**Response `200 OK` (menunggu persetujuan)**
```json
{
  "id": "draft_01",
  "version": 1,
  "status": "awaiting_approval",
  "action": "prepare_purchase_draft",
  "title": "Pembelian Gula Pasir",
  "summary": "10 kg dari Toko Bahan Jaya senilai Rp175.000 (Rp17.500/kg)",
  "quantity": 10,
  "unit": "kg",
  "amount_rp": 175000,
  "impact": {
    "cash_before_rp": 1000000,
    "cash_after_rp": 825000,
    "stock_before_base": 5000,
    "stock_after_base": 15000,
    "stock_unit": "g",
    "active_hpp_rp": 6300,
    "simulated_hpp_rp": 6550,
    "active_food_cost_pct": 31.5,
    "simulated_food_cost_pct": 32.75,
    "requires_separate_hpp_approval": true
  },
  "steps": [
    {
      "tool": "read_ingredients_stock",
      "label": "Membaca stok dan harga dasar Gula Pasir",
      "source": "Database profil aktif",
      "status": "done"
    },
    {
      "tool": "simulate_hpp_food_cost",
      "label": "Menghitung simulasi dampak harga beli baru",
      "source": "Kalkulator HPP server",
      "status": "done"
    }
  ],
  "payload": {
    "ingredient_id": "ing_gula",
    "quantity": 10,
    "unit": "kg",
    "total_price_rp": 175000
  }
}
```

Backend membungkus respons dengan envelope v1. Isi `data` ditandai oleh `kind`:

- `{"kind": "draft", "draft": { ... }}` dengan bentuk draft di atas
- `{"kind": "clarify", "question": "...", "candidates": [{"id", "label", "meta"}]}`
- `{"kind": "answer", "answer": "...", "sources": ["ingredients"]}`

`active_hpp_rp`, `simulated_hpp_rp` dan persentase food cost belum diisi oleh endpoint ini.

## 2. Revisi Draft (`Ubah`)
`POST /api/agent/drafts/:id/revise`

```json
{
  "expected_version": 1,
  "patch": { "quantity": 8, "amount_rp": 140000 }
}
```
`data` berisi draft baru yang lengkap dengan `version: 2` dan status `awaiting_approval`. Tidak mengubah kas/stok.
`patch` hanya menerima `quantity` (dalam satuan draft), `amount_rp` dan `note` (maksimal 200 karakter).

## 3. Setujui Draft (`Simpan`)
`POST /api/agent/drafts/:id/approve`
Header wajib: `Idempotency-Key: <draft_id>:v<version>`

```json
{
  "expected_version": 1
}
```
Mengeksekusi transaksi atomik di PostgreSQL (kas, stok, riwayat harga beli, audit log). Retry dengan `Idempotency-Key` yang sama mengembalikan hasil sukses yang sama tanpa mutasi kedua.

`data` berisi `{"draft": { ... "status": "approved" }, "purchase_id": "..."}`. Bila kas atau stok berubah sejak pratinjau, respons 409 `STALE_DATA` dan tidak ada yang tersimpan.

## 4. Batalkan Draft (`Batal`)
`POST /api/agent/drafts/:id/cancel`

```json
{
  "expected_version": 1
}
```
Menutup rencana (`cancelled`) tanpa menyentuh kas, stok, atau harga dasar.

## 5. Contoh Respons Gagal (Seragam)
```json
{
  "code": "CONFLICT_VERSION",
  "message": "Pratinjau sudah kedaluwarsa. Buat ulang pratinjau sebelum menyimpan.",
  "recoverable": true,
  "hint": "Klik Buat Pratinjau Baru atau lanjutkan lewat form manual."
}
```
