# Environment Requirements

## Backend

File contoh: `backend/.env.example`

| Variable | Wajib | Lokasi | Keterangan |
|---|---:|---|---|
| `SERVER_PORT` | Ya | Backend | Default `8080` |
| `DATABASE_URL` | Ya | Backend | Connection string Neon PostgreSQL |
| `CLERK_ISSUER` | Ya | Backend | Issuer Clerk yang dipercaya untuk JWT RS256 |
| `CLERK_JWT_KEY` | Ya | Backend | Public key/JWKS configuration untuk verifikasi JWT Clerk |
| `CORS_ALLOWED_ORIGINS` | Ya | Backend | Origin frontend yang diizinkan |
| `APP_ORIGIN` | Saat Clerk aktif | Backend | Origin utama aplikasi (harus terdaftar di `CORS_ALLOWED_ORIGINS`) |
| `DATABASE_MAX_CONNECTIONS` | Tidak | Backend | Jumlah maksimum koneksi pool PostgreSQL (default `5`) |
| `RUST_LOG` | Tidak | Backend | Level logging |
| `AGENT_LLM_BASE_URL` | Opsional | Backend | URL OpenAI Chat Completions atau Worker gateway (`https://HOST-WORKER/v1`; `http://` hanya untuk loopback) |
| `AGENT_LLM_MODEL` | Opsional | Backend | `invoa-team` untuk gateway tim atau nama model/combo lokal |
| `AGENT_LLM_API_KEY` | Opsional | Backend | Diisi `GATEWAY_KEY` saat memakai gateway tim (bukan kunci provider) |
| `AGENT_LLM_REASONING_EFFORT` | Tidak | Backend | Level reasoning opsional untuk model yang mendukung |
| `AGENT_LLM_TIMEOUT_SECONDS` | Tidak | Backend | Batas waktu panggilan LLM di Rust (`1–120`, default `20`; gateway memakai deadline `16s`) |
| `AGENT_TEAM_ACCESS` | Mode tim | Backend | `allowlist` (default aman) atau `clerk` (hanya produksi Clerk asli) |
| `AGENT_TEAM_CLERK_IDS` | Mode allowlist | Backend | Daftar `sub` Clerk penguji dipisahkan koma |

## Frontend

File contoh: `frontend/.env.example`

| Variable | Wajib | Aman di browser | Keterangan |
|---|---:|---:|---|
| `VITE_API_BASE_URL` | Mode API | Ya | Origin Axum tanpa /api/v1 |
| `VITE_CLERK_PUBLISHABLE_KEY` | Mode API | Ya | Publishable key Clerk untuk environment terkait |
| `VITE_APP_ENV` | Build Vercel | Ya | `demo` untuk preview sintetis, `preview` untuk staging atau `production` untuk rilis |

Lihat [pemeriksaan deployment](../deployment-preview.md) untuk pemisahan target. Kosongkan kedua variabel mode API untuk demo lokal. Jika hanya satu terisi, aplikasi menolak membuka ruang kerja.

## Aturan

- `.env` tidak boleh di-commit.
- `.env.example` hanya berisi nama variable dan nilai contoh non-rahasia.
- `CLERK_JWT_KEY`, database credential, dan API key AI tidak boleh memakai prefix `VITE_`.
- Development, preview, dan production memiliki environment terpisah.
- Neon branch/database untuk development tidak boleh menggunakan credential production.
- Secret production disimpan di secret manager atau pengaturan deployment.
- Perubahan nama environment variable harus diperbarui di README dan dokumentasi ini.

