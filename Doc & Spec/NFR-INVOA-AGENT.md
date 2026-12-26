# NFR — INVOA AGENT

Target berikut diuji di Vercel dengan Supabase dan data sintetis Mochi Hipud. Angka adalah target rilis. Acuan kebutuhan sistem ada di [SRS](SRS-INVOA-AGENT.md).

| Area | Target dan cara uji |
|---|---|
| **Performa** | Dashboard tampil ≤ 3 detik, API baca inti ≤ 1 detik, penyimpanan transaksi ≤ 2 detik, dan pratinjau AI ≤ 15 detik pada p95. Uji dengan dataset demo dan catat latensi per alur. |
| **Akses dan privasi** | Endpoint bisnis memvalidasi sesi dan profil. Rahasia disimpan di server, data model dibatasi sesuai kebutuhan, dan demo memakai data sintetis. Uji akses tanpa login, akses lintas profil, dan isi respons. |
| **Persetujuan dan data** | Draft AI, CSV, dan OCR memerlukan persetujuan sebelum perubahan bisnis. Transaksi kas dan stok bersifat atomik. Uji Batal, draft kedaluwarsa, klik ganda, dan kegagalan di tengah penyimpanan. |
| **Ketersediaan dan pemulihan** | URL preview dapat dibuka tanpa login dan akun demo dapat menjalankan alur utama. Jika AI atau OCR gagal, form manual tetap bisa digunakan. Uji URL dari browser baru dan praktikkan pemulihan data demo sebelum presentasi. |
| **Kompatibilitas dan aksesibilitas** | Alur inti dapat dipakai pada desktop dan viewport 360 px. Uji navigasi keyboard, label form, fokus, dan pesan gagal yang bisa ditindaklanjuti. |
| **Audit dan rilis** | Audit mencatat aktor, aksi, dan hasil. Log error memuat ID pelacakan tanpa rahasia. Catat URL, versi deployment, dan bukti uji di [Kanban](KANBAN-INVOA.md). |
