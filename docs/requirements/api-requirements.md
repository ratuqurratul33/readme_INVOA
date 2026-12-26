# API Requirements

## Tujuan

Dokumen ini menjadi jembatan antara React frontend dan Rust backend. API menggunakan HTTP/JSON melalui Axum. Semua endpoint selain endpoint publik dan health check membutuhkan JWT.

## Konvensi

- Base path: `/api/v1`
- Content-Type: `application/json`
- Authentication: `Authorization: Bearer <JWT>`
- ID: UUID atau identifier yang ditetapkan backend
- Waktu: ISO 8601 dalam UTC; frontend menampilkan waktu lokal Indonesia
- Rupiah: integer dalam satuan rupiah, bukan string berformat
- Persentase: angka desimal, frontend melakukan format lokal
- Semua operasi tulis wajib aman terhadap klik ganda/idempotency

## Format response

```json
{
  "success": true,
  "data": {},
  "message": "Request berhasil",
  "request_id": "req_123"
}
```

Error:

```json
{
  "success": false,
  "data": null,
  "message": "Data tidak dapat diproses",
  "errors": [{ "code": "VALIDATION_ERROR", "field": "name", "detail": "Wajib diisi" }],
  "request_id": "req_123"
}
```

## Endpoint awal

| Area | Method | Endpoint | Kebutuhan UI |
|---|---|---|---|
| Health | GET | `/health` | Health check |
| Auth | POST | `/auth/login` | M03 |
| Auth | POST | `/auth/refresh` | Memperbarui JWT |
| Auth | POST | `/auth/logout` | Keluar akun |
| Profile | GET | `/profile` | Kedai Demo dan pengaturan |
| Dashboard | GET | `/dashboard/summary` | M04 |
| Cash | GET | `/cash-accounts` | M04, M17 |
| Cash | GET | `/cash-accounts/{id}/movements` | M17 |
| Invoice | GET | `/invoices` | M07 |
| Invoice | POST | `/invoices` | M08 |
| Invoice | POST | `/invoices/{id}/payment` | M09 |
| Invoice | POST | `/invoices/{id}/cancel` | M07 |
| Customer | GET/POST/PATCH | `/customers` | M10 |
| Ingredient | GET | `/ingredients` | M13 |
| Purchase | POST | `/purchases` | M14/M15 |
| Menu/HPP | GET | `/menus/{id}` | M11 |
| HPP | POST | `/menus/{id}/hpp-approval` | M12 |
| Campaign | GET/POST/PATCH | `/campaigns` | M18 |
| OCR | POST | `/ocr/receipts` | M15 |
| CSV | POST | `/imports/csv/preview` | M16 |
| CSV | POST | `/imports/csv/confirm` | M16 |
| Audit | GET | `/audit-logs` | M19 |
| VOA | POST | `/voa/threads/{id}/messages` | M05/M06 |

## Aturan transaksi penting

1. Pembayaran penuh invoice harus atomik: payment, cash movement, status `LUNAS`, dan receipt dibuat dalam satu transaksi database.
2. `Idempotency-Key` wajib digunakan untuk pembayaran, pembelian, approval HPP, dan konfirmasi import.
3. Pembatalan draft tidak boleh menghasilkan mutasi kas atau stok.
4. Invoice historis tidak boleh berubah ketika harga jual atau HPP aktif berubah.
5. Persetujuan AI/OCR/CSV selalu dimulai dari draft dan tidak mengubah data sebelum konfirmasi pengguna.
6. Jika versi data sudah berubah, backend mengembalikan `STALE_DATA` dan tidak melakukan mutasi.

## Error code minimum

`AUTH_INVALID`, `AUTH_EXPIRED`, `FORBIDDEN`, `VALIDATION_ERROR`, `DATA_UNAVAILABLE`, `AI_UNAVAILABLE`, `AMBIGUOUS_DATA`, `RECIPE_REQUIRED`, `UNIT_MISMATCH`, `INSUFFICIENT_CASH`, `DUPLICATE_REQUEST`, `STALE_DATA`, `PLAN_EXPIRED`, `INVALID_PRICE`, `IN_USE`.

