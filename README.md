# Anggur Baru Worship Deck

Anggur Baru Worship Deck adalah aplikasi Windows untuk menampilkan lirik lagu, ayat Alkitab, gambar, dan video saat ibadah. Aplikasi bekerja offline: tidak ada telemetry, cloud, akun, atau permintaan jaringan.

Untuk siapa: operator ibadah dan tim worship. Baru pertama kali bertugas? Baca [Panduan pemula](docs/PANDUAN.md) atau [lembar cepat](docs/CEPAT.md). Keduanya juga tersedia tanpa internet di **Bantuan → Panduan** dan sebagai `PANDUAN.txt` serta `CEPAT.txt` di folder aplikasi.

## Unduh (Windows 10/11 x64)

- **Versi stabil:** [v1.0.0](https://github.com/joelhkbn/anggurbaru-worshipdeck/releases/tag/v1.0.0) — pilih `setup.exe` untuk instalasi atau ekstrak seluruh ZIP portable. Setelah instalasi, buka lewat menu Mulai.
- **Versi prarilis:** [v1.3.0-beta.1](https://github.com/joelhkbn/anggurbaru-worshipdeck/releases/tag/v1.3.0-beta.1) — `setup.exe` atau ZIP portable. Lihat peringatan beta di bawah.

Cocokkan unduhan dengan `CHECKSUMS.txt` / `SHA-256`. Paket belum ditandatangani secara digital.

## Cara pakai singkat

1. Sebelum menyambungkan proyektor, buka **Bantuan → Panduan → Latihan dua slide**.
2. Di kiri, pilih **Lagu**, **Alkitab**, atau **Media**. Klik satu materi untuk menyiapkannya di **Preview** di tengah. Menambah ke Jadwal bersifat opsional.
3. Klik **Go Live** atau tekan `F5`. Pilih slide berikutnya di panel **Live** kanan. Saat menyiapkan materi lain di Preview, tayangan tetap berjalan.
4. Tekan `F6` atau klik indikator **LIVE** untuk berhenti. Periksa status Audiens dan Panggung sebelum meninggalkan komputer.
5. Untuk monitor panggung: tekan `F8` atau buka menu Layar. Tekan `Esc` untuk menutupnya.

## Prarilis beta (v1.3.0-beta.1)

- **Prarilis dari dev/v1.3.** Rilis stabil tetap v1.0.0. Uji pemulihan HDMI dan Remote HP di perangkat Anda sebelum ibadah. Pengujian proyektor dan HP fisik belum selesai.
- Installer Beta memakai folder dan pintasan terpisah, tetapi kedua versi memakai pustaka yang sama secara bawaan. Ekspor pustaka atau cadangkan dulu, lalu tutup versi stabil sebelum mencoba beta.
- 158 tes lulus di Windows (termasuk 5 tes media terpisah). Proyektor fisik, HP lewat hotspot, dan pemakaian panjang belum diverifikasi untuk prarilis ini.

## Persyaratan dan batasan

- Windows 10/11 x64. WebView2 tidak dibutuhkan.
- Decoder video/audio mengikuti Media Foundation Windows. Untuk MP4 gunakan H.264/AAC; audio MP3/WAV didukung.
- Tidak ada PowerPoint, DVD, web feed, SongSelect, unduhan Alkitab online, cloud, atau multi-profil.
- Impor EasyWorship bersifat read-only: pustaka hanya tabel **Songs**; jadwal `.ews` hanya item lagu (item lain dilewati dengan peringatan). Impor `.ewb` wajib mengisi metadata lisensi.
- Hanya satu jendela audiens + satu panggung. Transisi hanya cut/fade.
- Remote HP (beta) default mati. Laptop menjalankan Mobile Hotspot Windows dan tetap menjadi sumber tayangan. Sesi Monitor hanya bisa melihat; sesi operator perlu izin dari laptop. Lihat [Panduan operator](docs/PANDUAN.md#remote-hp-lewat-mobile-hotspot).
- Catatan panggung dan alert panggung tidak pernah dikirim ke output jemaat.

## Data, lisensi, dan kredit

- Data default: `%APPDATA%\id.anggurbaru.worshipdeck`. Override lokasi lewat `ABW_DATA_DIR` atau `data-location.json` di folder config. Isi: `library.db`, `media/`, `thumbnails/`, `backups/`, `projects/`, `logs/`.
- Cadangan otomatis berjalan di latar belakang setelah jendela terbuka dan dijeda saat Live. Gunakan cadangan manual dan pemulihan di luar ibadah.
- **AYT — Alkitab Yang Terbuka** © 2011–2024 YLSA-AYT (Yayasan Lembaga SABDA). Digunakan **nonkomersial** dengan atribusi; ketentuan di `bibles/LICENSE-AYT.txt`. Jangan memakai data AYT untuk tujuan komersial dan jangan menghapus atribusi.
- **WEB — World English Bible** adalah **Public Domain**; ketentuan di `bibles/LICENSE-WEB.txt`. Paket Alkitab bawaan ada di `bibles/` dan diimpor ke SQLite atas persetujuan pengguna.
- EasyWorship adalah merek pemiliknya masing-masing; proyek ini hanya memakai hasil analisis interoperabilitas read-only dan tidak berafiliasi.
- Media fixture dan sample project adalah konten original untuk pengujian.

<details>
<summary>Fitur lengkap</summary>

- **Jadwal & Live:** tambah lagu, ayat, media, blank, logo; urut ulang, duplikat, hapus dengan konfirmasi, catatan panggung, latar/audio per item. Go Live eksplisit, navigasi item/slide, lompat bagian (Verse/Chorus/Bridge/Tag/Intro/Ending/Pre-chorus), transport media/audio, Black, Clear, Logo, Stop.
- **Preview & tampilan:** Grid, Full, atau Summary; output audiens borderless fullscreen/jendela, aspect 16:9/4:3/auto, safe margin, cut/fade. Monitor panggung menampilkan sekarang/berikutnya, jam, catatan pribadi, alert panggung.
- **Lagu:** editor native, metadata, CCLI, favorit, parser lirik `[Verse 1]`, `[Chorus]`, `[Bridge]`, style per lagu.
- **Alkitab:** AYT (Indonesia) dan WEB (English), impor JSON berlisensi, impor `.ewb` (66 kitab, metadata lisensi wajib), multi-versi, pencarian realtime, satu pasal penuh, pratinjau ayat, pilih beberapa ayat (klik, `Shift+klik`, `Ctrl+klik`) menjadi satu slide gabungan, salin teks, bandingkan 2 versi.
- **Media & latar:** impor gambar/video/audio (video H.264/AAC MP4, audio MP3/WAV; Media Foundation + WASAPI). Video media diputar sekali; audio latar dapat diulang; video di Preview hanya poster. Latar warna/gradasi/gambar/video, global atau per item, VJ background Live; video latar dan VJ loop secara default. **VJ sekali klik** dan **Reset VJ** tersedia.
- **Impor EasyWorship 2009:** baca `Songs.DB`/`Songs.MB`/`Songs.VAL` atau arsip `.dat` secara read-only; lirik RTF dikonversi menjadi slide; duplikat dapat dilewati. Impor `.ews` mempertahankan urutan lagu; berkas sumber tidak diubah.
- **Alert, proyek, backup:** pusat alert dengan kategori/prioritas/preset; proyek portabel `.abw`, backup `.abbackup`, cadangan otomatis harian, restore, crash/session recovery.
- **Pemeriksa jadwal:** error/warning/info untuk item kosong, aset hilang, snapshot rusak, latar/audio bermasalah; buka item dan relink aset.
- **Pengaturan:** tema Gelap/Terang dan palet Anggur, Samudra, Hutan, atau Senja; performa Hemat/Seimbang/Performa tinggi; skala antarmuka 100–175%; tipografi, auto-fit, output, logo, monitor, jam, volume, backup. Tata letak panel bisa digeser, dikunci dari menu **Alat**, dan diatur ulang lewat **Alat → Atur ulang tata letak**.

</details>

<details>
<summary>Pintasan papan tuts</summary>

| Tombol | Aksi |
| --- | --- |
| N / ↓ / Space | Slide Live berikutnya |
| P / ↑ / Backspace | Slide Live sebelumnya |
| Home / End | Slide Live pertama / terakhir |
| PageDown / PageUp | Item Live berikutnya / sebelumnya |
| V / C / B / T / I / E / R | Lompat ke Verse/Chorus/Bridge/Tag/Intro/Ending/Pre-Chorus |
| F5 | Go Live dari Preview |
| F6 | Hentikan Live |
| F7 | Tampilkan / sembunyikan output audiens |
| F8 | Tampilkan / sembunyikan monitor panggung |
| Ctrl+B | Blackout on/off |
| Ctrl+Shift+C | Clear text on/off (`Ctrl+C` tetap untuk menyalin teks) |
| Ctrl+L | Logo on/off |
| Esc | Tutup dialog aktif atau monitor panggung |

Pintasan nonaktif saat fokus di kolom teks atau dialog terbuka.

</details>

<details>
<summary>Impor contoh, Alkitab, source, pemulihan Audiens, dan dokumen teknis</summary>

### Impor contoh

Di folder `samples` (paket rilis) dan `sample-project` (repo): `Anggur_Baru_Sample.abw` (jadwal demo), `sample-songs.json`, `sample-bible.json`. Gunakan **Berkas → Impor proyek jadwal…** untuk `.abw`; Alkitab contoh diimpor dari **Alkitab → Impor teks Alkitab JSON…** setelah mencentang pernyataan lisensi. Semua konten contoh adalah original/public-domain.

### Alkitab bawaan dan `.ewb`

Buka **Alkitab → Impor AYT — Alkitab Yang Terbuka…** atau **Impor WEB — World English Bible…**, lalu setujui ketentuan lisensi. Atribusi lengkap di **Alkitab → Atribusi Alkitab…** dan `bibles/README.md`. Untuk EasyWorship, pilih **Alkitab → Impor Alkitab EasyWorship (.ewb)…** dan lengkapi nama, bahasa, hak cipta, lisensi, serta sumber. Berkas `.ewb` tidak menyimpan metadata lisensi.

### Jadwal EasyWorship `.ews`

Pilih **Jadwal → Impor jadwal EasyWorship (.ews)…**, pilih berkas, lalu setujui pernyataan hak lirik. Impor membuat jadwal baru dan memakai ulang lagu berjudul sama secara default. Hanya item lagu yang dibaca.

### Pemulihan Audiens

Jika tujuan Audiens hilang, aplikasi menutup output Audiens tanpa mengganti slide. Preview, navigasi Live, Remote HP yang diizinkan, dan Stop Live tetap tersedia. Di panel Live, klik **Pulihkan Audiens**, pilih layar yang terpisah dari operator dan Panggung, lalu klik **Konfirmasi dan tampilkan**. Periksa slide aktif sebelum konfirmasi; pilihan ini berlaku selama sesi.

### Menjalankan dari source

Butuh Rust stable MSVC, Windows SDK, dan koneksi crates.io.

```powershell
cargo run -p worship-deck-native
cargo build --release --locked -p worship-deck-native
.\target\release\worship-deck-native.exe
```

Untuk installer dan ZIP setelah build rilis: `.\tools\package.ps1 -MakeNSIS "C:\lokasi\NSIS\makensis.exe"` dari akar proyek.

Arsitektur: `worship_core` (SQLite, domain, `PresentationEngine`, backup/proyek) dan `worship-deck-native` (egui/eframe + wgpu, Media Foundation, cpal/WASAPI). Satu executable native; tanpa server lokal, IPC browser, atau asset UI HTML. Detail aturan engineering ada di [`AGENTS.md`](AGENTS.md). Verifikasi beta: [cakupan pengujian perangkat](docs/V1.3.md) dan [laporan build](BUILD_REPORT.md). Uji coba di lokasi perlu mencakup proyektor, layar Panggung, sambungan HP, dan pemutaran video selama ibadah.

### Dokumen teknis

- [Panduan operator](docs/PANDUAN.md) dan [lembar cepat](docs/CEPAT.md).
- Analisis EasyWorship 2009 (read-only, tanpa menyalin kode/aset/konten EasyWorship): [analisis akar](docs/EASYWORSHIP_2009_ROOT_ANALYSIS.md), [arsitektur](docs/EASYWORSHIP_2009_ARCHITECTURE.md), [analisis fungsional](docs/EASYWORSHIP_2009_FUNCTIONAL_ANALYSIS.md).
- Aplikasi web/Tauri lama diarsipkan di `archive/worship-deck-legacy-tauri-web-2026-10-30.tar.gz` dan tidak dipelihara.

</details>
