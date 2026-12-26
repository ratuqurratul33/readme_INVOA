# Frontend Requirements

## Setup awal

Frontend menggunakan React + Vite. Entry point berada di `frontend/src/main.jsx`, aplikasi utama di `frontend/src/App.jsx`, dan konfigurasi environment di `frontend/.env.example`.

Struktur awal: `components/`, `layouts/`, `pages/`, `routes/`, `services/`, `hooks/`, `stores/`, `types/`, `utils/`, dan `assets/`.

## Routing dan health check

Routing dasar menggunakan React Router. Halaman `/` adalah halaman awal dan `/health` memastikan aplikasi React dapat dijalankan.

## Integrasi API

Base URL backend dibaca dari `VITE_API_BASE_URL`. Frontend hanya berkomunikasi dengan backend melalui API, bukan langsung ke database. Setiap fitur wajib menangani loading, success, empty state, dan error state.

## Cara menjalankan

```bash
cd frontend
npm install
npm run dev
```

