# Anggur Baru Worship Deck 1.0.0

**Pertama kali bertugas?** Buka [Panduan pemula](docs/PANDUAN.md) untuk latihan dua slide atau [lembar cepat](docs/CEPAT.md) untuk urutan ibadah. Keduanya tersedia tanpa internet di **Bantuan → Panduan** dan sebagai PANDUAN.txt serta CEPAT.txt di folder aplikasi.

[Unduh untuk Windows 10/11 x64](https://github.com/joelhkbn/anggurbaru-worshipdeck/releases/tag/v1.0.0). Gunakan setup.exe untuk instalasi atau ekstrak seluruh ZIP portable. Paket Alkitab AYT disertakan sesuai ketentuan nonkomersial dan atribusi di folder bibles.

Aplikasi presentasi ibadah **native Windows** untuk operator tunggal. Schedule, Preview, Live, output audiens, dan monitor panggung berjalan sebagai aplikasi Rust native (egui + wgpu + Media Foundation + WASAPI) — **bukan** WebView2, Tauri, Electron, atau aplikasi browser.

Tampilan mengikuti alur EasyWorship 2009: Jadwal + Pustaka di kiri, daftar slide di atas kanvas Preview besar di tengah, serta Live dengan tab Monitor/Latar di bawahnya.

![Workspace native](docs/screenshots/native-control.png)

## Fitur

- **Schedule** — tambah lagu, ayat, media, blank, logo; urut ulang, duplikat, hapus dengan konfirmasi, catatan panggung, latar/audio per item, reset latar otomatis. Klik item untuk memuat ke Preview; klik ganda untuk Go Live.
- **Preview** — daftar slide berlabel bagian di atas, kanvas slide aktif besar di bawah; klik baris untuk pindah slide, chip bagian untuk lompat.
- **Live** — Go Live eksplisit, navigasi item/slide, lompat bagian (Verse/Chorus/Bridge/Tag/Intro/Ending/Pre-chorus), transport media/audio, Black, Clear, Logo, Stop.
- **Browser Media/Latar** — grid thumbnail di bawah Live; klik ganda media untuk menambah ke jadwal, pilih latar lalu VJ/Global; impor dan hapus dari panel yang sama.
- **Output audiens** — jendela native borderless pada monitor pilihan, fullscreen atau jendela, aspect 16:9/4:3/auto, safe margin, transition cut/fade. Fullscreen memakai ukuran monitor dalam points-per-pixel egui dan dinaikkan di atas taskbar Windows; jendela dapat dipindah ke mode biasa tanpa menutup output.
- **Monitor panggung** — sekarang/berikutnya, jam, catatan pribadi, alert khusus panggung; catatan tidak pernah dikirim ke output audiens.
- **Lagu** — editor lagu native, metadata, CCLI, favorit, parser lirik `[Verse 1]`, `[Chorus]`, `[Bridge]`, style per lagu, pemeliharaan style slide lama.
- **Impor EasyWorship 2009** — baca `Songs.DB`/`Songs.MB`/`Songs.VAL` atau arsip `.dat` secara **read-only** tanpa BDE; lirik RTF dikonversi menjadi slide, metadata dan gaya dasar dipetakan, duplikat dapat dilewati.
- **Impor jadwal `.ews`** — membaca header, record v5, dan blob lirik zlib EasyWorship secara read-only; lagu dimasukkan ke pustaka dan jadwal baru dengan urutan yang dipertahankan. Item Alkitab/media/PowerPoint/DVD/audio dilewati dengan peringatan (belum ditebak).
- **Alkitab** — paket bawaan **AYT (Indonesia)** dan **WEB (English)** dengan atribusi/lisensi, impor JSON berlisensi, impor **`.ewb` EasyWorship** (66 kitab, teks zlib/cp1252) dengan metadata lisensi yang wajib diisi pengguna, multi-versi, **pencarian referensi/kata kunci realtime**, tampilan **satu pasal penuh** yang dapat digulir dengan **highlight kata kunci**, navigasi pasal dan hasil pencarian. **Pratinjau ayat tanpa mengubah jadwal** dan langsung siap Go Live (sekali klik ayat: Preview, F5: Live); **pilih beberapa ayat** dengan klik ayat bersebelahan, **Shift+klik** untuk rentang, atau **Ctrl+klik** untuk menambah/menghapus, lalu ayat-ayat tersebut menjadi **satu slide gabungan** dengan referensi rentang (mis. `Kejadian 18:1-2`); **+ Jadwal** menambahkan ke jadwal, satu/beberapa ayat per slide, referensi opsional. **Teks ayat dapat dipilih dan disalin** (Ctrl+C atau tombol **Salin**).
- **Bandingkan 2 versi** — tampilkan referensi yang sama dalam dua terjemahan sekaligus, baik bertumpuk di panel maupun di jendela perbandingan dua kolom; dapat menambahkan keduanya ke jadwal sebagai dua item berurutan.
- **Media** — impor gambar/video/audio asli; pustaka terkelola; video H.264/AAC MP4, audio MP3/WAV; playback Media Foundation + WASAPI; fit/volume; hapus dengan cek pemakaian. **Video media diputar sekali (tidak loop)**; **audio latar dapat diulang**. **Video di Preview hanya menampilkan thumbnail/frame pertama**; audio/video diputar hanya saat Live.
- **Latar** — warna, gradasi, gambar, video; latar global; override per item; VJ background Live. **Video latar dan VJ loop secara default.**
- **Alert** — pusat alert dengan kategori, prioritas, statis/berjalan, preset, alert khusus panggung.
- **Proyek & backup** — proyek portabel `.abw`, backup pustaka `.abbackup`, cadangan otomatis harian, restore pustaka, crash/session recovery.
- **Pemeriksa jadwal** — error/warning/info untuk item kosong, aset hilang, snapshot rusak, latar/audio bermasalah; buka item dan relink aset.
- **Pengaturan → Tampilan** — pilih tema Gelap atau Terang dan palet Anggur, Samudra, Hutan, atau Senja. Periksa contoh warna, aktifkan atau matikan **Gradasi bergerak**, lalu klik **Simpan**. Pilihan ini berlaku di ruang kerja operator.
- **Pengaturan → Performa** — Hemat membekukan gradasi. Seimbang mengurangi permintaan gambar ulang saat Live. Performa tinggi meminta gambar ulang terus-menerus jika gradasi aktif. **Terapkan** menyimpan sambil membuka dialog, **Simpan** menyimpan dan menutupnya.
- **Latar Live Mandiri** — pilih thumbnail di tab Latar lalu tekan **VJ**, atau aktifkan **VJ sekali klik**. Saat belum ada item Live, Latar langsung tayang dan Preview tetap siap. **Reset VJ** atau **Stop Live** mengakhiri Latar Live Mandiri. Ukuran thumbnail berlaku selama sesi berjalan.
- **Go Live** memprioritaskan Latar Preview, lalu Latar khusus item Jadwal, Latar Live sebelumnya, dan Latar global. Latar yang tertutup gambar atau video Media mandiri tidak diteruskan. Atur **Batalkan Clear saat pindah slide** di **Live & Transisi** bila teks perlu muncul saat berganti slide.
- **Pengaturan native** — **skala antarmuka 100–175% (default 100%)**, tipografi lagu/ayat, auto-fit, output/transisi/aspect/margin, logo, monitor audiens/panggung, jam/catatan panggung, volume, backup.
- **Pintasan papan tuts** — lihat tabel di bawah; nonaktif saat fokus di kolom teks atau dialog terbuka.
- **Tata letak fleksibel** — batas Schedule/Pustaka, daftar slide/kanvas Preview, dan Live/browser dapat digeser; kunci tata letak dari menu **Alat** agar ukuran tidak berubah. **Alat → Atur ulang tata letak** mengembalikan susunan awal.
- **Toolbar** — Baru, Buka, Simpan, Alert, Pengaturan, Transisi, Go Live, Logo, Clear dan Black. Akses Lagu, Alkitab dan Media dari Pustaka, Latar dari panel Live, dan Periksa jadwal dari menu Jadwal. Bilah status menampilkan Audiens, Panggung dan jam. Arahkan penunjuk ke status layar untuk melihat nama monitor.

![Impor lagu EasyWorship 2009](docs/screenshots/native-easyworship-import.png)

![Perbandingan AYT dan WEB](docs/screenshots/native-bible-compare.png)

![Preview video diam](docs/screenshots/native-preview-video-static.png)

![Live dan output](docs/screenshots/native-live.png)

## Persyaratan

- Windows 10/11 x64.
- WebView2 **tidak dibutuhkan**.
- Decoder video/audio mengikuti Media Foundation Windows. Untuk MP4 gunakan H.264/AAC; audio MP3/WAV didukung.
- Build dari sumber: Rust stable MSVC, Windows SDK, koneksi crates.io untuk dependensi.

## Menjalankan

Debug:

```powershell
cargo run -p worship-deck-native
```

Release:

```powershell
cargo build --release --locked -p worship-deck-native
.\target\release\worship-deck-native.exe
```

Atau gunakan installer di `installer/Anggur-Baru-Worship-Deck_1.0.0_x64-setup.exe`.

## Alur kerja singkat

1. **Berkas → Buka jadwal** atau buat jadwal baru.
2. Di **Pustaka** kiri, klik Lagu, ayat, atau kartu Media untuk memuatnya ke Preview. Gunakan **+ Jadwal** untuk menambahkan materi ke Jadwal. Tab **Latar** ada di bawah panel **Live**.
3. Klik baris di daftar slide Preview (atau `< Slide` / `Slide >`) untuk menyiapkan slide; kanvas besar di bawah menampilkan hasilnya. Video di Preview sengaja diam (poster) dan baru diputar setelah Live.
4. Tekan **GO LIVE** atau F5 untuk menayangkan item Preview. Output audiens dibuka otomatis bila ada monitor tambahan.
5. Gunakan navigasi Live, chip bagian, dan transport media/audio. **Layar ▾** di header Live mengatur output audiens/panggung, mode layar penuh/jendela, dan monitor.
6. Untuk monitor panggung: F8 atau menu Layar. Tekan **Esc** pada jendela panggung (atau di jendela kontrol saat panggung aktif) untuk menutupnya.
7. Simpan, ekspor proyek `.abw`, atau cadangkan pustaka dari menu Berkas.

### Impor contoh

Data contoh tersedia di folder `samples` dalam paket rilis dan `sample-project` di repositori.

- `Anggur_Baru_Sample.abw` — proyek jadwal demo berisi lagu/ayat/media original.
- `sample-songs.json`, `sample-bible.json` — contoh impor pustaka.

Gunakan **Berkas → Impor proyek jadwal…** dan pilih berkas `.abw` contoh. Alkitab contoh diimpor dari **Alkitab → Impor teks Alkitab JSON…** setelah mencentang pernyataan lisensi. Semua konten contoh adalah original/public-domain untuk pengujian, bukan konten berhak cipta pihak lain.

### Alkitab bawaan dan `.ewb`

Folder `bibles/` menyertakan **AYT** (Indonesia, non-komersial dengan atribusi) dan **WEB** (Inggris, public domain). Buka **Alkitab → Impor AYT — Alkitab Yang Terbuka…** atau **Alkitab → Impor WEB — World English Bible…**, lalu setujui ketentuan lisensi. Atribusi lengkap tersedia di **Alkitab → Atribusi Alkitab…** dan di `bibles/README.md`.

Untuk Alkitab EasyWorship, pilih **Alkitab → Impor Alkitab EasyWorship (.ewb)…**, pilih berkas, lalu lengkapi nama, bahasa, hak cipta, lisensi, dan sumber. Berkas `.ewb` tidak menyimpan metadata lisensi; aplikasi tidak mengklaim status domain publik secara otomatis. Impor tetap memerlukan hak penggunaan atas teks. Urutan 66 kitab mengikuti kanon Protestan standar.

### Jadwal EasyWorship `.ews`

Pilih **Jadwal → Impor jadwal EasyWorship (.ews)…**, pilih berkas, lalu setujui pernyataan hak lirik. Impor membuat jadwal baru dan memakai ulang lagu dengan judul yang sama secara default. Hanya item lagu yang dibaca; item Alkitab, media, PowerPoint, DVD, dan audio dilewati dengan peringatan. Berkas sumber tidak diubah.

## Pintasan

| Tombol | Aksi |
|---|---|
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
| Ctrl+Shift+C | Clear text on/off (Ctrl+C tetap untuk menyalin teks) |
| Ctrl+L | Logo on/off |
| Esc | Tutup dialog aktif atau monitor panggung |

## Data, privasi, dan portabilitas

- Data default: `%APPDATA%\id.anggurbaru.worshipdeck`.
- Override lokasi: variabel `ABW_DATA_DIR` atau `data-location.json` di folder config.
- Isi: `library.db`, `media/`, `thumbnails/`, `backups/`, `projects/`, `logs/`.
- Paket Alkitab bawaan ada di folder `bibles/` aplikasi; data diimpor ke SQLite atas persetujuan pengguna. AYT non-komersial, WEB public domain.
- Database SQLite WAL + foreign key + migrasi; data dari versi desktop sebelumnya tetap dapat dibuka.
- Aplikasi **offline**: tidak ada telemetry, cloud, API key, akun, atau permintaan jaringan. Media, lirik, dan Alkitab sepenuhnya milik pengguna.
- Cadangan otomatis berjalan di latar belakang setelah jendela terbuka. Pemeriksaan berlangsung tiap jam. Cadangan otomatis dibuat jika tidak ada cadangan otomatis atau manual yang berhasil dalam 24 jam terakhir. Live menjeda pekerjaan hingga Stop Live. Gunakan cadangan manual dan pemulihan di luar ibadah.
- Catatan panggung dan alert panggung disaring dari snapshot audiens; tidak pernah ditampilkan di output jemaat.
- Saat keluar normal, penanda sesi dibersihkan; jika aplikasi berhenti abnormal, jadwal terakhir dipulihkan saat start.

## Arsitektur native

- **Core**: `worship_core` — SQLite, domain, `PresentationEngine`, backup/proyek, service orchestration.
- **Native**: `worship-deck-native` — egui/eframe + wgpu, Media Foundation decode, cpal/WASAPI audio, native viewports untuk audiens/panggung, dialog native, monitor enumeration.
- Satu executable native; tidak ada server lokal, IPC browser, atau asset UI HTML.
- Engine otoritatif memisahkan Preview dan Live; UI hanya membaca snapshot dan mengirim command lewat service.
- Detail aturan engineering ada di [`AGENTS.md`](AGENTS.md).

## Verifikasi

- Tes core: 95 lulus, 0 gagal, 6 diabaikan.
- Tes native: 3 lulus (aspect/letterbox, konversi timestamp 100-ns, geometri output jendela/fullscreen memakai points-per-pixel egui), 1 tes decode media nyata (dijalankan eksplisit dan lulus).
- Parsing `.ews` diuji terhadap jadwal buatan EasyWorship 2009 (2 lagu/9 slide, 0 peringatan) dan fixture sintetis (record, blob zlib, tipe tidak didukung, berkas terpotong).
- Parsing `.ewb` diuji read-only terhadap berkas publik ASV/KJV/RVA: 66 kitab / 31.102 ayat, 0 peringatan; RVA terbaca dengan bahasa "Spanish". Fixture sintetis menguji impor DB, pencarian alias Inggris, konfirmasi lisensi, dan header rusak.
- `cargo fmt`, `cargo check`, `cargo test`, `cargo clippy` (0 warning), release build — lihat `BUILD_REPORT.md`.
- Probe Media Foundation rilis: 226 frame dalam 8 detik untuk video 30 fps 12 detik (waktu nyata, bukan dipercepat); audio MP4/MP3/WAV ter-decode.
- Regresi transisi/latar: video media diputar sekali dan berhenti di akhir; video latar global tetap berjalan melewati durasi klip (loop). Go Live lagu setelah video tidak lagi membawa video/transport media; latar global aktif dipakai dan override VJ dibersihkan.
- Impor EasyWorship diuji read-only pada database pengguna: 223/223 record terbaca, 1.097 slide, 0 peringatan; impor sementara menghasilkan 149 lagu unik dan melewati 74 duplikat tanpa error.
- Paket Alkitab diuji impor: AYT 66 kitab / 31.102 ayat; WEB 66 kitab / 31.098 ayat (5 ayat kosong pada sumber WEB dilewati). Perbandingan Yohanes 3:16 AYT + WEB ditampilkan di jendela dua kolom.
- E2E native final: alur Preview/Live baru, browser Media/Latar, double-click media ke jadwal, Layar menu, panggung full/window, Esc menutup panggung dari kedua jendela, pemutaran video sesuai waktu nyata, dialog impor EasyWorship dengan fixture sintetis (2 lagu/4 slide), dan installer silent install/launch/uninstall.
- E2E native `.ews`: impor `test2.ews` melalui dialog, jadwal 2 item/9 slide terbentuk, pustaka berisi 2 lagu publik. E2E native `.ewb`: impor ASV melalui dialog dengan metadata pengguna, lalu pencarian "Yohanes 3:16" menampilkan teks ASV. **Pratinjau** memuat ayat ke panel Preview dengan Go Live nonaktif; **+ Jadwal** menambahkan item "Yohanes 3:16" ke jadwal dan mengaktifkan Go Live.
- Screenshot native: `docs/screenshots/native-control.png`, `native-live.png`, `native-audience.png`, `native-stage.png`, `native-settings.png`, `native-easyworship-import.png`, `native-preview-video-static.png`, `native-bible-compare.png`.

## Batasan yang disengaja

- Tidak ada PowerPoint, DVD, web feed, SongSelect, unduhan Alkitab online, cloud, atau multi-profil.
- Impor pustaka EasyWorship hanya mencakup tabel **Songs**. Impor jadwal `.ews` hanya mendukung item **lagu**; item Alkitab, media, PowerPoint, DVD, audio, latar, dan setelan EasyWorship tidak diimpor. Impor `.ewb` memakai urutan 66 kitab Protestan dan mewajibkan metadata lisensi dari pengguna.
- Hanya satu jendela audiens + satu panggung.
- Transisi hanya cut/fade; keluarga transisi EasyWorship tidak dibundel.
- Decoder bergantung pada codec Media Foundation yang tersedia di Windows.
- Aplikasi web/Tauri lama diarsipkan di `archive/worship-deck-legacy-tauri-web-2026-10-30.tar.gz` dan tidak dipelihara.

## Analisis EasyWorship 2009

- [`docs/EASYWORSHIP_2009_ROOT_ANALYSIS.md`](docs/EASYWORSHIP_2009_ROOT_ANALYSIS.md) — analisis akar: 90 form/frame Delphi + metadata, 970 entri published method/755 nama, BDE/Paradox dengan validasi ukuran record, layout memo `Words`, schedule v5 **biner**, media DirectShow/DirectX, EmbeddedWB/IE, dan importer lagu read-only yang diterapkan di `core/src/easyworship.rs`.
- [`docs/EASYWORSHIP_2009_ARCHITECTURE.md`](docs/EASYWORSHIP_2009_ARCHITECTURE.md) — ringkasan arsitektur: form/control, BDE/Paradox, output/rendering/foldback, media, konfigurasi, dan pemetaan ke aplikasi native.
- [`docs/EASYWORSHIP_2009_FUNCTIONAL_ANALYSIS.md`](docs/EASYWORSHIP_2009_FUNCTIONAL_ANALYSIS.md) — fungsi yang diadopsi, paritas, dan batas legal/eksklusi.
- Analisis read-only menggunakan REA + Ghidra; tidak ada kode/aset/konten EasyWorship yang disalin, tidak ada bypass lisensi/DRM.

## Lisensi dan kredit

Kode aplikasi ditulis untuk proyek Anggur Baru Worship Deck. Media fixture dan sample project adalah konten original yang dibuat untuk pengujian (lihat `fixtures/README.md` dan `sample-project/README.md`). EasyWorship adalah merek pemiliknya masing-masing; proyek ini hanya memakai hasil analisis interoperabilitas read-only dan tidak berafiliasi.

**Data Alkitab bawaan** berada di folder `bibles/` dan memiliki lisensi terpisah dari kode:

- **AYT — Alkitab Yang Terbuka** © 2011–2024 YLSA-AYT (Yayasan Lembaga SABDA). Digunakan **non-komersial** dengan atribusi; ketentuan lengkap di `bibles/LICENSE-AYT.txt`. Sumber: https://ebible.org/find/details.php?id=indayt dan https://ayt.co.
- **WEB — World English Bible** adalah **Public Domain**; “World English Bible” adalah merek dagang eBible.org. Ketentuan di `bibles/LICENSE-WEB.txt`. Sumber: https://ebible.org/engwebp/.

Paket data hanya mengubah format VPL menjadi JSON; kata-kata ayat tidak diubah. Aplikasi ini gratis/non-komersial. Jangan menghapus atribusi atau memakai data AYT untuk tujuan komersial.
