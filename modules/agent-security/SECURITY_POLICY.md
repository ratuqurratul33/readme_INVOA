# Kebijakan Keamanan Aplikasi — INVOA Agent

Disusun oleh **Rizkia (`luminariadev`)** untuk diintegrasikan oleh **Ratu** ke backend Rust dan diverifikasi bersama pada uji penerimaan 31 Desember 2026.

## 1. Sesi & Isolasi Profil (`BR-01`)
- Semua endpoint bisnis dan endpoint agen wajib melewati middleware `auth::authorize` (`rust/src/auth.rs`).
- Verifikasi JWT **RS256** wajib memeriksa: `iss`, `sub`, `exp`, `nbf`, `azp == APP_ORIGIN`, format `sub` (`user_*`), format `sid` (`sess_*`), serta menolak token dengan `sts == "pending"`.
- `profile_id` / pemilik data **selalu** diambil dari `Extension<Session>` di server, **tidak pernah** dari payload JSON atau query parameter klien.
- Setiap query dan mutasi (`Mitra`, `invoice`, `pembayaran`, `pembelian`, `draft`) wajib memanggil `session.ensure_profile(resource_profile_id)` / filter `WHERE profile_id = $1`.
- Akses tanpa sesi → `401 UNAUTHENTICATED`. Akses lintas profil → `403 FORBIDDEN_PROFILE`.

## 2. Validasi Input & Pencegahan Penyalahgunaan
- Tolak karakter kontrol dan karakter Unicode BiDi override (`U+202A..202E`, `U+2066..2069`, zero-width) untuk mencegah manipulasi tampilan nominal.
- Batasi panjang prompt maksimal 500 karakter (`rust/src/guard.rs` & `web/src/lib/guard.ts`).
- Batasi ukuran body HTTP pada layer Axum (`DefaultBodyLimit::max(256 * 1024)` untuk JSON API dan batas khusus untuk unggahan CSV/OCR).
- Terapkan sliding-window rate limiter per `sub` dengan pembersihan otomatis (`MAX_TRACKED_KEYS = 4096`) agar memori server tidak membengkak.
- Argumen tool LLM wajib divalidasi dengan `ToolRegistry::validate_call` (`additionalProperties: false`) sebelum menyentuh layanan bisnis.

## 3. Privasi & Pengelolaan Rahasia (UU PDP No. 27/2022)
- Kunci API AI (`GROQ_API_KEY`, dll.), `DATABASE_URL`, dan kredensial server hanya disimpan di environment backend — dilarang ada di repo atau bundle frontend.
- Sebelum teks dikirim ke penyedia AI eksternal atau dicatat ke log, jalankan redaksi PII (`email`, `NIK`, `NPWP`, nomor HP, nomor rekening).
- `ApiError` (`rust/src/error.rs`) tidak boleh membocorkan pesan SQL, stack trace, nama tabel, atau respons mentah penyedia AI.

## 4. Keamanan Transaksi & Persetujuan Manusia (HITL)
- AI Agent **tidak memiliki hak tulis langsung**; semua mutasi melewati draft dengan `id`, `version`, `status`, dan `profile_id`.
- Endpoint `/approve` wajib menerima header `Idempotency-Key` dan `expected_version`.
- Klik ganda / retry dengan `Idempotency-Key` sama tidak boleh menggandakan kas atau stok.
- Pembelian bahan tidak mengubah harga dasar HPP aktif; pembaruan harga dasar memerlukan draft dan persetujuan terpisah (`requires_separate_hpp_approval: true`).

## 5. Matriks Uji Keamanan (Checklist 31 Des)
| Skenario Uji | Hasil yang Diharapkan |
|---|---|
| `GET /api/partners` tanpa header `Authorization` | `401 UNAUTHENTICATED` |
| Token valid dengan `azp` berbeda dari `APP_ORIGIN` | `401 UNAUTHENTICATED` |
| Token dengan `sts: "pending"` | `401 UNAUTHENTICATED` |
| Profil A membaca/mengubah draft atau invoice Profil B | `403 FORBIDDEN_PROFILE` |
| Prompt menyuntikkan field `profile_id` pada argumen tool | `400 INVALID_INPUT` |
| Pengiriman ulang `/approve` dengan `Idempotency-Key` sama | Saldo & stok berubah tepat 1 kali |
| `/approve` dengan `expected_version` lama / draft `expired` | `409 CONFLICT_VERSION` |
| Penyedia model AI gagal / timeout | `502 MODEL_UNAVAILABLE` + form manual tetap aktif |
