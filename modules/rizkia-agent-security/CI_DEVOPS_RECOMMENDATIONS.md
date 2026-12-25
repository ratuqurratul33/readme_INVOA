# Rekomendasi Pemodelan, DevOps, CI/CD & Keamanan (Untuk Dipertimbangkan Tim)

Dokumen ini merangkum rekomendasi praktis agar repo bersama **INVOA** cepat, aman, dan siap dinilai sebelum tenggat **31 Desember 2026**.

## 1. Pemodelan Data & Performa Rust
- **Optimistic Locking & Idempotency Table:** Buat tabel `draft_plans(id, profile_id, version, status, payload_json, expires_at)` dan `idempotency_keys(profile_id, key, response_json, created_at)` dengan constraint `UNIQUE (profile_id, key)` agar retry aman di level database.
- **Tipe uang deterministik:** Simpan seluruh nominal Rupiah sebagai `BIGINT` (satuan penuh) dan kuantitas bahan dalam satuan dasar (`g`, `ml`, `pcs`) dengan integer skala — hindari `FLOAT`/`DOUBLE` untuk kalkulasi kas & HPP.
- **Profil build Rust rilis:** Gunakan `opt-level = 3`, `lto = "thin"`, `codegen-units = 1`, dan `strip = "symbols"` (sudah diatur di `rust/Cargo.toml`) agar binary container kecil dan latensi API rendah.
- **Zero-copy & bounded state:** `Verifier` dibungkus `Arc` dan `RateLimiter` membatasi jumlah key aktif (`MAX_TRACKED_KEYS = 4096`) agar aman di bawah beban lonjakan request.
- **Indeks PostgreSQL wajib:** Indeks komposit `(profile_id, created_at DESC)` pada `invoices`, `cash_ledger`, dan `audit_logs` serta `(profile_id, name)` pada `partners` dan `ingredients`.

## 2. CI/CD & GitHub Actions
File `.github/workflows/ci.yml` sudah disediakan sebagai template untuk repo kode bersama:
- **Job `rust-check`:** `cargo clippy --all-targets -- -D warnings`, `cargo test`, dan verifikasi kompilasi.
- **Job `web-check`:** Menjalankan unit test guard/PII/tools/agentClient di Node 22/24.
- **Rekomendasi tambahan (opsional):**
  - Tambahkan `cargo-audit` / `dependabot.yml` untuk memantau CVE dependency Rust & npm.
  - Pasang branch protection pada `main` agar setiap PR wajib lulus `rust-check` dan `web-check` sebelum merge.

## 3. Pengujian Keamanan Lanjutan (Strix & Ancalagon)
- **Ancalagon (`Project Security Raksa/ancalagon`, Go 1.24+):** Cocok dipakai secara lokal untuk validasi regresi keamanan HTTP/L7 dan mengeluarkan laporan `SARIF 2.1.0` setelah API Rust milik Ratu dan preview URL aktif di loopback/sandbox.
- **Strix (`D:\Rizkia\Project Software\strix`):** Cocok dijalankan sebelum kandidat rilis 29–30 Desember untuk pengetesan keamanan web/API (OWASP Top 10, auth bypass, IDOR lintas profil) terhadap instance staging sintetis — bukan data nyata.
- **Catatan praktis:** Sebelum API final Ratu selesai, unit test Rust + Node di repo ini sudah menutupi kontrol sesi, origin, pending token, cross-profile (`BR-01`), BiDi spoofing, PII, tool schema injection, idempotency, dan rate limit.

## 4. Kontainer & Deployment
- Gunakan **multi-stage Dockerfile** (`rust:1.85-slim` builder → `debian:bookworm-slim` runtime non-root) agar image backend ringan dan tidak membawa toolchain compiler ke produksi.
- Pisahkan environment **preview** dan **production** (`DATABASE_URL`, `CLERK_ISSUER`, `CLERK_JWT_KEY`, `APP_ORIGIN`, `GROQ_API_KEY`).
- Pastikan endpoint `/api/health` hanya mengembalikan status OK tanpa informasi versi internal atau string koneksi DB.
