# ROlsRAR

Aplikasi web kompresi, inspeksi, dan ekstraksi arsip multi-format berbasis **Laravel Rust** (Inertia + React + TypeScript + Tailwind CSS) dan **OxiArc** (`oxiarc-archive` 0.4.2).

## Fitur Utama

- **Kompresi Multi-Format**: `ZIP` (dengan dukungan sandi opsional AES-256), `TAR`, `TAR.GZ`, `TAR.XZ`, `TAR.BZ2`, `TAR.ZST`, `TAR.BR`, `TAR.LZ4`, `TAR.SZ`, `LZH`, serta kompresi berkas tunggal (`GZIP`, `XZ`, `Bzip2`, `Zstandard`, `Brotli`, `LZ4`, `Snappy`).
- **Pengaturan Tingkat Kompresi**: Slider level `0–9` untuk mengatur keseimbangan kecepatan dan ukuran hasil arsip.
- **Lihat Isi & Ekstrak Arsip**: Deteksi otomatis 13 format OxiArc (termasuk format baca-saja `7z`, `CAB`, dan `ISO 9660`), ringkasan ukuran, rasio, dan ekstraksi per entri.
- **Mode Batas Ukuran**:
  - **Demo (`20 MB`)**: Untuk deployment paket gratis (Render 512 MB RAM).
  - **Half (`2 GB`)**: Untuk penggunaan lokal atau server dengan RAM menengah.
  - **Full (`50 GB`)**: Untuk mesin lokal/server berkapasitas besar.

## Arsitektur

- `crates/arsip-core/`: crate inti untuk pembuatan arsip (`create.rs`), pembacaan daftar isi (`list.rs`), ekstraksi (`extract.rs`), deteksi format (`format.rs`), dan validasi keamanan (`safety.rs`).
- `src/http/handlers/archive.rs`: handler HTTP dengan `tokio::task::spawn_blocking` dan pembatasan konkurensi (`Semaphore`).
- `src/routes/web.rs`: rute `/`, `/compress`, `/inspect`, `/extract` dengan `LimitUploads`, `Throttle`, dan perlindungan CSRF.
- `resources/js/pages/Archive/Index.tsx`: antarmuka Inertia React.
- `Dockerfile` & `render.yaml`: konfigurasi container multi-tahap dan blueprint untuk Render.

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

## Deploy ke Render

1. Push repositori ke GitHub/GitLab.
2. Buat **Web Service** (atau **Blueprint** menggunakan `render.yaml`) di Render dengan runtime **Docker**.
3. Isi environment variable wajib di dashboard Render:
   - `APP_KEY`: hasil dari `cargo run -- key:generate --show` (format `base64:...`)
   - `APP_URL`: URL publik layanan Render Anda (mis. `https://rolsrar.onrender.com`)
   - `APP_ENV=production`
   - `APP_DEBUG=false`
   - `DB_CONNECTION=sqlite`
   - `DATABASE_URL=sqlite://storage/app/database.sqlite?mode=rwc&journal_mode=wal&synchronous=normal`
4. Health check otomatis diarahkan ke `/up`. Gunakan mode **Demo (20 MB)** pada paket gratis Render (RAM 512 MB).
