# ROlsRAR

Aplikasi web kompresi, inspeksi, dan ekstraksi arsip multi-format berbasis **Laravel Rust** (Inertia + React + TypeScript + Tailwind CSS) dan **OxiArc** (`oxiarc-archive` 0.4.2).

## Fitur Utama

- **Kompresi Multi-Format**: `ZIP` (dengan dukungan sandi opsional AES-256), `TAR`, `TAR.GZ`, `TAR.XZ`, `TAR.BZ2`, `TAR.ZST`, `TAR.BR`, `TAR.LZ4`, `TAR.SZ`, `LZH`, serta kompresi berkas tunggal (`GZIP`, `XZ`, `Bzip2`, `Zstandard`, `Brotli`, `LZ4`, `Snappy`).
- **Pengaturan Tingkat Kompresi**: Slider level `0–9` untuk mengatur keseimbangan kecepatan dan ukuran hasil arsip.
- **Lihat Isi & Ekstrak Arsip**: Deteksi otomatis 13 format OxiArc (termasuk format baca-saja `7z`, `CAB`, dan `ISO 9660`), ringkasan ukuran, rasio, dan ekstraksi per entri.
- **Mode Batas Ukuran**:
  - **Demo (`4 MB`)**: Untuk deployment Vercel Hobby dengan batas request 4.5 MB.
  - **Half (`2 GB`)**: Untuk penggunaan lokal atau server dengan RAM menengah.
  - **Full (`50 GB`)**: Untuk mesin lokal/server berkapasitas besar.

## Arsitektur

- `crates/arsip-core/`: crate inti untuk pembuatan arsip (`create.rs`), pembacaan daftar isi (`list.rs`), ekstraksi (`extract.rs`), deteksi format (`format.rs`), dan validasi keamanan (`safety.rs`).
- `src/http/handlers/archive.rs`: handler HTTP dengan `tokio::task::spawn_blocking` dan pembatasan konkurensi (`Semaphore`).
- `src/routes/web.rs`: rute `/`, `/compress`, `/inspect`, `/extract` dengan `LimitUploads`, `Throttle`, dan perlindungan CSRF.
- `resources/js/pages/Archive/Index.tsx`: antarmuka Inertia React.
- `Dockerfile` & `render.yaml`: konfigurasi container multi-tahap dan blueprint untuk Render; Dockerfile juga dipakai oleh Vercel Container Runtime.

## Menjalankan di Lokal

```bash
cp .env.example .env
cargo run -- key:generate
npm install
npm run build
mkdir -p storage/app
cargo run -- migrate
cargo run
```

Atur port di `.env` melalui `SERVER_PORT=3000` (default `8000`).
## Deploy ke Vercel Hobby

1. Import repositori GitHub ke Vercel.
2. Pilih preset framework **Container** agar Vercel menggunakan `Dockerfile` di root repositori.
3. Isi environment variable di pengaturan proyek Vercel:
   - `APP_KEY`: hasil dari `cargo run -- key:generate --show` (format `base64:...`)
   - `APP_URL`: URL publik proyek Vercel.
   - `APP_ENV=production`
   - `APP_DEBUG=false`
   - `PORT=8000`
   - `DB_CONNECTION=sqlite`
   - `DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc&journal_mode=wal&synchronous=normal`
   - `SESSION_DRIVER=database`
   - `CACHE_STORE=database`
   - `QUEUE_CONNECTION=database`
   - `LOG_CHANNEL=stderr`
4. Gunakan mode **Demo (4 MB)**. Vercel Hobby membatasi body request hingga 4.5 MB.

Vercel Container Runtime bersifat serverless: filesystem lokal dan SQLite dapat hilang ketika container berhenti, dan batas penggunaan Hobby berlaku. Deployment ini cocok untuk demo; gunakan database dan storage eksternal jika data harus persisten.
