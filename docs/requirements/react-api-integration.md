# React API Integration Requirements

## Prinsip

React mengelola tampilan dan interaksi. Rust API mengelola validasi, business logic, keamanan, perhitungan uang, dan database. React tidak pernah mengakses Neon PostgreSQL secara langsung.

## Struktur integrasi

```text
pages/components
        ↓
hooks/stores
        ↓
services/api-client
        ↓ HTTP + JWT
Rust Axum API
```

## Aturan client

- Base URL dibaca dari `VITE_API_BASE_URL`.
- Satu API client menangani header, JSON parsing, timeout, dan mapping error.
- JWT tidak ditulis ke source code atau URL.
- Request yang mengubah data memakai `Idempotency-Key`.
- Tombol `Simpan`, `Bayar`, `Terbitkan`, dan `Konfirmasi` langsung disabled saat request berjalan.

## Mapping UI

| UI | Service API | State wajib |
|---|---|---|
| M04 Dashboard | `GET /dashboard/summary` | loading, empty, error, success |
| M07 Invoice | `GET /invoices` | filter, pagination, empty, error |
| M08 Form Invoice | `POST /invoices` | validation, processing, success, error |
| M09 Pembayaran | `POST /invoices/{id}/payment` | disabled, duplicate-safe, success, error |
| M11/M12 HPP | menu detail + approval | active, simulation, stale, success |
| M15 OCR | upload + preview + confirm | scanning, ambiguous, correction, error |
| M16 CSV | preview + confirm | valid, duplicate, failed, cancelled |
| M05/M06 VOA | thread message | thinking, draft, approval, unavailable |

## Mapping error

React menampilkan pesan ramah pengguna berdasarkan `errors[].code`, tetapi menyimpan `request_id` untuk debugging. Error `STALE_DATA` meminta reload; `INSUFFICIENT_CASH` menampilkan saldo yang dibutuhkan; `AI_UNAVAILABLE` menawarkan form manual.

## Design system

Implementasi frontend mengikuti token dari `MOBILE-DESIGN-SYSTEM-AND-PROMPTS-INVOA.md`: Royal Cobalt, Deep Indigo, Sky Cyan, Warm Mustard Gold, typography Plus Jakarta Sans, tap target minimum 44px, dan validasi mobile 390×844 serta 360×800.

