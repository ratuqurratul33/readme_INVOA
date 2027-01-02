# Gateway AI tim INVOA

Alur tim memakai satu backend Rust tepercaya dengan Clerk asli. Browser hanya
mengakses backend. Worker menerima permintaan dari pemegang kunci layanan,
bukan dari browser. Jangan bagikan kunci ini kepada penguji atau memasukkannya
ke VITE_*, Git, log, atau konfigurasi frontend. Asal repo tidak membuktikan
identitas pemanggil. Pihak yang menguasai backend atau deployment Worker
juga bisa mengakses layanan, sehingga batasi akses pengelola.

## Provider

Worker membatasi seluruh permintaan hingga 16 detik, termasuk pemeriksaan kuota dan semua percobaan provider. Saat batas tercapai, Worker membatalkan permintaan aktif dan mengembalikan HTTP 504. Timeout bawaan backend 20 detik menyisakan 4 detik untuk komunikasi jaringan.

Default `PROVIDER=pool` (rotasi langsung lintas provider gratis seperti `INVOA/worker`, tanpa bergantung pada laptop atau Quick Tunnel), `ENABLED=false` di `wrangler.toml`.
- Saat `PROVIDER=pool`: bila `NINE_ROUTER_BASE`/`NINE_ROUTER_KEY` aktif (HTTPS valid & tunnel belum kedaluwarsa), Worker mencoba combo `frontier` lebih dulu lalu otomatis failover round-robin dengan cooldown ke secret gratis yang terpasang (`GROQ_API_KEY`, `GEMINI_API_KEY`, `OPENROUTER_API_KEY`, `NVIDIA_API_KEY`, `OLLAMA_API_KEY`, `OPENCODE_API_KEY`). **Tidak ada fallback otomatis ke OpenAI berbayar.**
- Saat `PROVIDER=9router`: hanya memakai `NINE_ROUTER_BASE` (origin HTTPS tanpa garis miring akhir atau `/v1`) dan `NINE_ROUTER_KEY` (combo `frontier`).
- Saat `PROVIDER=openai`: hanya memakai `OPENAI_API_KEY` resmi.
Untuk penggunaan bersama, gunakan hanya akun dan lisensi yang mengizinkan akses tim. Jangan membagikan sesi ChatGPT pribadi. Simpan semua kunci sebagai secrets Worker, serta `GATEWAY_KEY` terpisah.

Untuk mematikan gateway publik kapan saja: jalankan `npx wrangler deploy` (tanpa `--var ENABLED:true`), karena default `ENABLED` di `wrangler.toml` adalah `false` (seluruh permintaan langsung ditolak `503`).

## Lokal

- Biarkan backend pribadi memakai 9Router loopback dan model frontier.
  Jangan publikasikan server demo lokal. Untuk tes pribadi jalankan
  $env:LIVE_FRONTIER="1" lalu npm test di PowerShell. Adapter Miniflare
  meneruskan dua pesan sintetis ke backend/.env pada 127.0.0.1 saja.
  Kunci lokal tidak dimasukkan ke binding Worker.
- Gunakan Node 24 dan jalankan npm ci, npm test, lalu
  npx wrangler deploy --dry-run di folder ini. Uji standar memakai Miniflare
  dan provider tiruan, tanpa biaya API.
- Untuk uji resmi opsional, simpan OPENAI_API_KEY di .dev.vars yang diabaikan
  Git. Jalankan di PowerShell dengan $env:LIVE_OPENAI="1" lalu npm test.
  Satu permintaan sintetis dapat dikenai biaya. Hapus variabel setelah selesai.
- Untuk pengujian langsung via npm run dev, isi juga GATEWAY_KEY acak
  (minimal 32 karakter) di .dev.vars dan aktifkan sementara dengan
  npm run dev -- --var ENABLED:true --var PROVIDER:openai. Gunakan backend uji terpisah dengan
  base URL http://127.0.0.1:8787/v1. Jangan ganti backend pribadi.

## Konfigurasi tim saat siap dipublikasikan

1. Untuk opsi openai, siapkan project API OpenAI dengan anggaran dan notifikasi. Gunakan kunci
   khusus project. Periksa ketersediaan gpt-5.4-mini di akun tersebut.
2. Deploy Worker lewat akun tim dengan ENABLED tetap false untuk membuat
   Durable Object. Masukkan rahasia melalui prompt wrangler secret put
   untuk setiap secret sesuai pilihan provider di atas.
3. Atur environment backend tim sesuai backend/.env.example. Gunakan
   AGENT_LLM_MODEL=invoa-team, AGENT_LLM_BASE_URL=https://HOST-WORKER/v1,
   AGENT_LLM_API_KEY sama dengan GATEWAY_KEY dan AGENT_TEAM_CLERK_IDS
   berisi sub Clerk penguji dipisah koma. Restart backend setelah perubahan.
   Mode AGENT_TEAM_ACCESS=allowlist (default) menolak akses jika daftar kosong.
   Untuk produksi dengan Clerk asli, AGENT_TEAM_ACCESS=clerk mengizinkan semua
   sesi Clerk terverifikasi yang memiliki profil usaha aktif. Pemeriksaan
   profil tetap di backend. Jangan gunakan mode ini dengan autentikasi demo. Gunakan Clerk asli,
   bukan launcher demo. Approval tetap mengikuti otorisasi profil di Rust.
4. Aktifkan ENABLED=true dan deploy setelah uji staging. Untuk menghentikan
   akses provider, set false lalu deploy kembali. Fallback lokal Rust masih
   dapat bekerja. Rotasi semua kunci bila dicurigai bocor.

Batas global per Worker adalah 10 permintaan per menit dan 100 per hari UTC
secara bawaan, termasuk kegagalan upstream. Maksimum 32 KiB per input dan
512 token keluaran per panggilan. Batas jumlah panggilan bukan jaminan biaya.
Worker hanya meneruskan pesan dan pasangan tool yang dikenali ke provider
yang dipilih server (store=false khusus OpenAI). Rust menyamarkan data sebelum pengiriman,
memeriksa tool dan meminta konfirmasi. Hindari data pribadi di teks bebas.

## Uji pribadi via Quick Tunnel

Jalankan node tunnel.mjs dari folder gateway dengan Wrangler terautentikasi
dan cloudflared di PATH. Gunakan hanya deployment yang Anda kelola. Perintah
ini mengganti NINE_ROUTER_BASE dan NINE_ROUTER_KEY Worker dengan alamat
sementara dan token perantara acak. Tidak mengirim kunci lokal 9Router.
Proses berhenti setelah 30 menit. Jangan jalankan pada gateway tim yang aktif.
Worker menolak domain trycloudflare.com bila TUNNEL_UNTIL (Unix milidetik)
kosong atau kedaluwarsa. ENABLED harus diaktifkan terpisah saat deploy uji.
Gunakan konfigurasi default saat deploy ulang untuk menonaktifkan akses.
Jangan bagikan kunci backend atau URL perantara kepada penguji.
