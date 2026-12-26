# Backend Requirements

## Setup awal

Backend menggunakan Rust dengan entry point `backend/src/main.rs`. Dependency dan metadata berada di `backend/Cargo.toml`. Modul awal meliputi `config`, `database`, `errors`, `handlers`, `middleware`, `models`, `routes`, `schemas`, dan `services`.

Server dasar berjalan pada port dari `SERVER_PORT`, default `8080`. Endpoint awal `GET /health` mengembalikan status service. `DATABASE_URL` sudah disiapkan sebagai placeholder koneksi database dan implementasi pool/migration dikerjakan pada branch backend.

## Cara menjalankan

```bash
cd backend
copy .env.example .env
cargo run
```

Health check: `http://localhost:8080/health`

## Ketentuan API

- Backend bertanggung jawab atas business logic, validasi, authentication, authorization, dan akses database.
- Response API harus konsisten dan tidak membocorkan data sensitif.
- Kontrak endpoint baru harus didokumentasikan sebelum frontend mengintegrasikannya.

