# EasyWorship 2009 → Anggur Baru Worship Deck 2.0

Tanggal: 31 Oktober 2026  
Referensi struktur: `docs/EASYWORSHIP_2009_ARCHITECTURE.md` dan bukti read-only di `EasyWorship-RE/`.

## 1. Tujuan

Dokumen ini mencatat fungsi EasyWorship 2009 yang diadopsi oleh aplikasi native Anggur Baru Worship Deck 2.0, pemetaannya ke arsitektur baru, dan fungsi yang sengaja tidak diterapkan. Ini adalah pemetaan fungsional/interoperabilitas, bukan port kode sumber.

Tidak ada kode, form, lirik, teks Alkitab, media, ikon, aset transisi, logika lisensi, atau data EasyWorship yang digunakan ulang.

## 2. Model inti yang diadopsi

EasyWorship memisahkan persiapan dari siaran. Aplikasi native mempertahankan model yang sama:

- **Schedule** — rencana ibadah berurutan.
- **Preview** — item/slide yang disiapkan operator dan tidak diasumsikan sudah tampil.
- **Live** — item yang benar-benar sedang ditayangkan.
- **Audience output** — jendela native borderless pada monitor yang dipilih.
- **Stage/Foldback** — monitor pribadi berisi sekarang/berikutnya, catatan, jam, dan alert khusus panggung.

Engine otoritatifnya adalah `worship_core::presentation::PresentationEngine`. Preview dan Live memiliki state, indeks slide, status media/audio, dan output mode sendiri. UI membaca snapshot; tidak ada IPC Tauri atau event bus browser.

## 3. Permukaan fungsi yang diadopsi

| Area | Fungsi EasyWorship | Implementasi native |
|---|---|---|
| Workspace | Schedule + katalog resource, Preview, Live tiga kolom | `native/src/workspace.rs`: Jadwal + Pustaka (Lagu, Alkitab, Media) di kiri; Preview (daftar slide di atas, kanvas besar di bawah) tengah; Live dengan tab Monitor/Latar di bawah kanan |
| Menu | File/Schedule/Songs/Scriptures/Media/Live/Tools/Help | Menu bar native datar + toolbar dengan kelompok kerja yang sama |
| Schedule | Tambah lagu/ayat/media/blank/logo; urut ulang; duplikat; hapus; catatan; latar item; audio item; reset latar otomatis | Baris schedule, context menu, dialog pengaturan item, editor latar/audio |
| Preview | Daftar slide berlabel bagian, pratinjau besar, navigasi, Go Live independen | Daftar slide vertikal di atas, kanvas slide aktif besar di bawah, `< Slide`/`Slide >`, Go Live di toolbar atas |
| Live | Go Live, item/slide berikut/sebelumnya, awal/akhir, lompat bagian, Black, Clear, Logo, stop, pemilih output | `AppAction` + service; hotkey V/C/B/T/I/E/R; menu `Layar` di header untuk audiens/panggung/fullscreen |
| Output | Jendela audiens di monitor terpisah, sembunyikan output, fullscreen/windowed | Viewport egui native, pemilihan monitor, F7 |
| Stage | Foldback sekarang/berikutnya, jam, catatan privat, stage alert, tutup cepat | Viewport stage native dengan batas privasi; catatan diaktifkan di pengaturan; Esc menutup dari jendela panggung atau kontrol |
| Lagu | Buat/edit/hapus, metadata, favorit, lirik ber-tag bagian, style per lagu | Editor lagu native dengan sintaks `[Verse]`/`[Chorus]`, editor style, proteksi duplikat |
| Interoperabilitas | Pustaka lagu BDE/Paradox `Songs.DB`/`Songs.MB`/`Songs.VAL` dan arsip `.dat` | Importer read-only native: header/descriptor Paradox, memo `.MB` tipe 2/3, RTF ke slide, metadata/gaya dasar, kebijakan duplikat; tanpa BDE |
| Alkitab | Multi-versi, pencarian referensi, mode pemecahan, referensi | Impor JSON dengan konfirmasi lisensi, pencarian referensi, satu/beberapa ayat per slide |
| Media | Gambar, video, audio; fit; loop; volume; playback nyata | Decode MF + audio cpal; gambar via `image`; impor pustaka terkelola; hapus dengan cek pemakaian |
| Latar | Warna/gradasi/gambar/video, fit, global/default, VJ | Editor latar native, pemilih media, override per item, default global, override VJ |
| Alert | Pesan/nursery/umum/prioritas/statis/berjalan + alert privat panggung | Pusat alert native; layer alert audiens dan panggung |
| Transisi | Cut/fade/transisi lain | Cut/fade dengan durasi konfigurasi (keluarga transisi EasyWorship lain sengaja tidak dibundel) |
| Pengaturan | Opsi Live/output/tipografi/foldback/alert | Jendela pengaturan native: tema, tipografi, output, monitor, panggung, alert, backup |
| Persistensi | Pustaka dan jadwal, backup, profil | SQLite, tulisan langsung (autosave), backup, proyek `.abw`, backup/restore pustaka |
| Diagnostik | Cek perubahan/error jadwal | Schedule checker native: error/warning/info, buka item dan relink |
| Hotkey | Live/output/mode/section | Pintasan native di `app::handle_shortcuts` dan didokumentasikan |

## 4. Detail paritas

### 4.1 Independensi Preview/Live

- `PresentationEngine` memiliki entri preview dan live terpisah.
- Auto-preview memuat item berikutnya ke Preview setelah Go Live tanpa mengubah Live.
- Lompat bagian dan navigasi slide hanya memengaruhi Live; Preview tetap independen.
- Item jadwal dapat dipreview tanpa on air; Go Live adalah tindakan eksplisit.

### 4.2 Output mode dan privasi

- Blackout, Clear Text, dan Logo adalah output mode; tidak menghancurkan item Live.
- Media dijeda saat audiens Black/Logo dan dilanjutkan pada Normal/Clear sesuai status engine.
- Snapshot stage dan audiens tidak berbagi catatan privat. Snapshot stage dirakit terpisah.
- Alert khusus panggung difilter dari snapshot audiens; alert audiens tidak muncul di panggung kecuali dipicu di sana.

### 4.3 Media nyata

- Windows Media Foundation Source Reader men-decode MP4 H.264/AAC dan stream audio; frame dikonversi ke RGB32/RGBA dengan penanganan stride/rotation.
- Timestamp sample Media Foundation (100-ns) dipakai untuk pacing video; antrean audio dibatasi agar audio dan video tetap sinkron serta tidak berjalan lebih cepat dari waktu nyata.
- cpal/WASAPI memutar audio hasil decode; audio terlampir per item didukung terpisah dari audio video.
- Video latar di-loop dan di-mute; audio video foreground diputar di Live dan di-mute di Preview agar tidak memantul ke operator.
- Event selesai/error audio/video dilaporkan ke engine dan ditampilkan ke operator.

### 4.4 Tipografi dan rendering

- Font dimuat dari font Windows terpasang: Segoe UI, Arial, Georgia, Times New Roman, Verdana, Tahoma, Trebuchet MS, Courier New, plus fallback Segoe UI Symbol.
- Teks mendukung ukuran, bold/italic/underline, warna, outline, shadow, perataan, valign, warna latar, dan auto-fit di dalam safe margin.
- Label bagian dan referensi digambar sebagai layer terpisah.
- Transisi cut/fade memakai durasi dari pengaturan.

### 4.5 Latar dan item jadwal

- Jenis latar: warna, gradasi, gambar, video. Latar gambar/video merujuk ke aset media terkelola.
- Setiap item jadwal dapat meng-override latar; reset mengembalikan ke latar global.
- Setiap item dapat membawa audio terlampir dengan volume, mute, dan loop.
- Pengaturan item terpisah dari master song: mengedit lagu master tidak menulis ulang snapshot jadwal; menyimpan snapshot ke pustaka adalah tindakan eksplisit.

### 4.6 Impor pustaka lagu EasyWorship

Importer diterapkan di `core/src/easyworship.rs` dan dialog native. Alurnya:

1. Pengguna memilih folder `Databases\Data`, berkas `Songs.DB`, atau arsip `.dat`/`.zip`.
2. Aplikasi membaca header Paradox, array field descriptor di `0x78`, nama field dari `Songs.VAL`, dan record dari blok data.
3. Kolom `Words` (FmtMemoBLOb, tipe 12, field 250 byte) dibaca dari 240 byte inline + pointer 10 byte ke `Songs.MB`; blok memo tipe 2 dan tipe 3 didukung.
4. RTF lirik diubah menjadi baris; pemisah paragraf kosong menjadi batas slide; label seperti `Verse 1`, `Chorus`, `Bridge`, `Pre-Chorus` dipetakan ke tag native.
5. Metadata `Title`, `Author`, `Copyright`, `Administrator`, `Song Number`, `Favorite`, serta gaya dasar (font/color/bold/italic/shadow/outline) dipetakan. Lirik tidak ditampilkan di pratinjau.
6. Pengguna mencentang pernyataan hak penggunaan; impor dapat melewati judul yang sudah ada. Hasil ditulis ke SQLite; sumber tidak pernah diubah.

Verifikasi read-only pada database pengguna: 223 record → 223 lagu → 1.097 slide, 0 peringatan; impor sementara 149 lagu unik, 74 duplikat dilewati, 0 invalid. Fixture sintetis (2 lagu/4 slide) diimpor melalui UI native dan diperiksa di editor lagu.

### 4.7 Observasi UI langsung (31 Oktober 2026)

Observasi dilakukan pada EasyWorship 2009 terpasang (`C:\Program Files (x86)\Softouch\EasyWorship`) memakai computer-use read-only: menu, dialog opsi, pemilihan latar, pencarian ayat, jadwal kosong/baru, Go Live, dan output. Tidak ada jadwal yang disimpan; perubahan uji (satu video fixture dan satu alert) dihapus/dibiarkan tidak tersimpan sebelum keluar.

Temuan perilaku yang relevan:

- **Penambahan jadwal.** Menu Schedule menyediakan `Add Song to Schedule`; jadwal harus dibuat dulu (`Schedule - UNTITLED`) sebelum item dapat ditambahkan. Klik ganda item jadwal mengirim item itu ke Live. Preview tetap mempertahankan pilihan/preview saat item lain live.
- **Live pane.** Di EasyWorship, panel Live menampilkan isi tiap slide dan menyorot slide yang sedang tayang. Operator dapat mengklik slide mana pun untuk mengikuti pemimpin pujian. Anggur Baru kini menampilkan daftar slide Live dengan teks dan sorotan aktif. Chip bagian memilih slide pertama untuk bagian yang dilabeli, termasuk saat beberapa bagian bertipe sama, seperti Verse 1 dan Verse 2. [Manual EasyWorship 2009, alur menjalankan jadwal](https://www.fullcompass.com/common/files/12480-EasyWorshipManual.pdf#page=66)
- **Latar.** Pemilih `Background ▾` berupa grid thumbnail; memilih latar langsung mengubah Preview. Latar yang sama dipakai lintas lagu saat Go Live berikutnya; latar tidak otomatis kembali per item kecuali direset (`Reset to Automatic Background`). Opsi latar mencakup override global per latar dan `Background Designer` untuk font/ukuran/warna/outline/alignment teks latar tersebut. Video latar EasyWorship diberi penanda `A` dan diputar berulang; Worship Deck menerapkan loop video latar/VJ dan menyimpan override per item secara eksplisit.
- **Ayat.** Pencarian referensi (`Genesis 1:1-3`) memecah hasil per ayat; rentang beberapa ayat dapat menjadi satu slide auto-fit dengan referensi di kanan bawah. Tombol versi di bagian bawah berpindah terjemahan. Enter pada jendela utama dapat menjalankan tombol default `Go Live`; Worship Deck sengaja memakai F5/GO LIVE eksplisit agar tidak ada penayangan tak sengaja.
- **Media.** Tab Media berisi Videos/Images/Feeds/DVD/Audio, tombol Add/Delete, dan pemutar dengan kontrol loop. Video H.264 MP4 dari luar dapat ditambahkan sebagai shortcut `.lnk`, tetapi pada instalasi ini thumbnail tampil sementara pratinjau tetap hitam dan aksi `Add Video to Schedule`/`Delete Video` nonaktif—konsisten dengan ketergantungan DirectShow codec. Worship Deck memakai Media Foundation dan menolak/melaporkan codec yang tidak didukung, bukan menampilkan item yang tidak bisa dipakai.
- **Output dan alert.** `Show Logo/Blackout/Clear Text on Live Output` adalah toggle non-destruktif. Alert berupa antrean pesan berjalan (Nursery/Message, Ctrl+N/Ctrl+M) dengan hitungan, Hide, priority, dan next; badge segitiga di header Preview menunjukkan jumlah alert. Alert tidak tampil pada output yang belum live. Worship Deck memisahkan alert kategori/preset dan alert panggung; snapshot audiens tetap bersih dari catatan/alert panggung.
- **Transisi dan foldback.** Dialog Transitions memuat banyak keluarga efek (Blend, Blinds, Box, dsb.) per konteks (song/slide/black/clear/logo); Worship Deck sengaja hanya cut/fade. Foldback Options memuat monitor, margin, Song Text (termasuk baris pertama slide berikutnya), Scripture Text, PowerPoint, serta Clock/Alert; Worship Deck menyediakan sekarang/berikutnya, jam, catatan pribadi, dan alert panggung tanpa mirror PowerPoint.
- **Opsi global.** General (margin, monitor output), Songs, Scripture, Alerts, Copyright Info, Advanced. Opsi `Advance Schedule after Go Live` aktif secara default dan menjelaskan perpindahan pilihan setelah Go Live; `Show live screen on startup` juga default. Worship Deck memakai F5 eksplisit dan tidak menyalakan output otomatis saat start.
- **Fitur di luar cakupan yang terlihat.** Print Schedule/Reports, Add PowerPoint, SongSelect, Online/Feeds/DVD, Profiles, dan opsi DirectX tetap tidak diadopsi (lihat bagian 5).

Tidak diklaim: pemutaran video/loop EasyWorship tidak dapat diuji sampai akhir karena aksi media nonaktif pada instalasi ini; observasi loop video latar EasyWorship terbatas pada penanda `A` dan dokumentasi perilaku, bukan pengukuran frame. Semua temuan di atas adalah hasil observasi UI, bukan salinan kode/aset.

### 4.8 Observasi rekaman operator 9 Desember 2026

| Waktu | Perilaku yang terlihat |
| --- | --- |
| 00:41–00:50 | Latar di layar audiens berganti beberapa kali sementara lirik yang sedang tayang dan daftar Live tetap terlihat. |
| 00:52–00:57 | Palet latar dibuka dari sisi Preview. Kanvas Preview menerima latar baru sementara layar audiens mempertahankan latarnya sendiri. |
| 01:24–01:41 | Operator menyiapkan ayat dan kembali mencari lagu. Layar audiens mempertahankan ayat yang sudah ditayangkan selama materi lain dipilih untuk Preview. |
| 03:32–03:47 | Daftar slide menempati bagian atas panel Live. Area bawah berpindah dari grid materi ke monitor Live. |
| 03:47–04:28 | Editor lagu dan pengaturan dibuka sementara layar audiens tetap menayangkan slide yang aktif. |

Anggur Baru menempatkan Daftar slide Live di atas tab Monitor dan Latar. Pilihan tab hanya mengubah bagian bawah panel operator. Di tab Latar, VJ sekali klik mengubah latar tayangan yang sedang aktif. Palet Latar Preview menyiapkan latar sementara yang dibawa saat Go Live dari Preview. Pilih Otomatis untuk memakai latar bawaan item, atau Reset VJ untuk mengembalikan latar yang disiapkan saat Go Live.

### 4.9 Observasi rekaman operator 10 Desember 2026

| Waktu | Perilaku yang terlihat |
| --- | --- |
| 00:06–00:54 | Layar audiens dan monitor tayangan menampilkan latar tanpa teks. Daftar Live kosong, sementara Preview memuat materi dengan teks. |
| 01:30–02:54 | Pengaturan dikelompokkan dalam General, Songs, Scripture, Alerts, Copyright Info, dan Advanced. Terlihat pengaturan margin, warna label bagian lagu, format referensi ayat, dan gaya Alert. |
| 03:05–03:18 | Memilih beberapa video dari grid di panel Live mengganti latar audiens walau daftar Live masih kosong. Preview mempertahankan materi dan latarnya. |
| 03:24–03:42 | Operator memilih latar lain untuk Preview. Layar audiens tetap menampilkan latar sebelumnya sampai materi ditayangkan. |
| 03:42–03:54 | Daftar Live terisi setelah Go Live. Clear menyembunyikan teks, sementara video latar tetap terlihat dan operator masih bisa memilih baris slide Live. |

Kedua track audio rekaman tidak memuat suara yang dapat dipakai untuk menetapkan perilaku audio. Urutan visual ini menetapkan perbedaan antara pilihan Latar Preview, pilihan Latar pada layar audiens, dan item Live yang berisi slide.

#### Peta alur operator dan kriteria uji

| Alur | Referensi rekaman | Anggur Baru saat ini dan sasaran perubahan |
| --- | --- | --- |
| Menemukan materi | 00:06–01:24: katalog berada di bawah Jadwal. Tampilan Preview menyesuaikan jenis materi. | Lagu dan Alkitab sudah masuk ke Preview lewat klik. Media mandiri berada di Pustaka bersama Lagu dan Alkitab. Klik kartu Media memuatnya ke Preview. Gunakan + Jadwal secara terpisah. |
| Menyiapkan dan membawakan materi | Preview Summary menampilkan baris ringkas. Di 03:42, Live Full menampilkan isi slide untuk dipilih. | Grid, Full, dan Summary sudah tersedia untuk tiap panel. Uji bahwa perubahan tampilan mempertahankan slide aktif dan tidak mengubah tayangan saat operator masih di Preview. |
| Mengendalikan layar audiens | 03:05–03:54: ganti Latar saat belum ada slide, siapkan Latar Preview, tayangkan, lalu gunakan Clear. | VJ dapat memulai Latar Live Mandiri. Latar Preview mendapat prioritas saat Go Live. Clear mempertahankan Latar dan dapat dibatalkan saat slide berubah melalui Pengaturan. |
| Mengatur tampilan | 01:30–02:54: pengaturan per kategori, margin, gaya Lagu/Alkitab, warna label, Alert, dan hak cipta. | Anggur Baru punya tipografi Lagu/Alkitab, margin output, dan Pusat Alert. Rapikan akses per kategori dan cek kekurangan satu per satu. Warna label bagian merupakan penanda operator. Penempatan kredit dan referensi di audiens merupakan bagian render. |
| Menjaga respons dan kontinuitas | Layar operator dan audiens terlihat bersamaan sepanjang demo. | Uji tiga siklus terpisah: klik ke tampilan Preview, klik slide Live ke layar audiens, dan ganti video Latar sampai frame pertama. Uji juga pergantian Jadwal saat tayangan lama masih berjalan. |

## 5. Yang sengaja tidak diterapkan

Rewrite native sengaja tidak memuat:

- Kode, form, ikon, transisi, media contoh, lirik, atau plugin Alkitab EasyWorship.
- DLL BDE/Paradox. Importer lagu membaca berkas Paradox langsung tanpa memasang atau membundel BDE; tidak ada pekerjaan lisensi/aktivasi/DRM.
- Impor jadwal v5, media, latar, profil, dan setelan EasyWorship. Importer hanya mencakup tabel Songs.
- PowerPoint OLE/hook, navigasi DVD, browser web feed, SongSelect, unduhan Alkitab online, sinkronisasi cloud, atau telemetri.
- API remote, API key, cookie, atau analitik jaringan.
- Lebih dari satu jendela audiens + satu panggung (engine mendukung snapshot output; monitor tambahan adalah fitur aditif).

Ini keputusan produk/legal/jaringan, bukan placeholder tersembunyi. Tidak ada tombol yang menjanjikan fitur yang tidak ada.

## 6. Pemetaan verifikasi

Analisis struktur/fungsi akar (biner, RTTI, form, schedule v5 biner, Paradox/BDE, media stack) ada di `EASYWORSHIP_2009_ROOT_ANALYSIS.md`. Diverifikasi oleh bukti di `BUILD_REPORT.md`:

- Tes integrasi core mencakup persistensi, snapshot, isolasi Preview/Live, alert, media, proyek, backup, schedule check, dan impor lagu EasyWorship.
- Probe read-only database pengguna dan impor ke database sementara memverifikasi pemetaan 223 record/1.097 slide, dedup 149/74, dan 0 record invalid.
- `--probe-media` native dan tes decode terabaikan memverifikasi decode video/audio Media Foundation nyata.
- E2E manual/native memverifikasi: buka jadwal, preview, Go Live, output audiens/panggung, Black/Clear/Logo, alert, impor proyek dan Alkitab contoh, editor latar, pengaturan item, transport media, dan persistensi pengaturan.
- Verifikasi khusus iterasi ini: pemutaran video 12 detik berjalan sesuai waktu nyata (transport 00:02 setelah ~3 detik), tab Latar menampilkan thumbnail, menu Layar membuka panggung, dan Esc menutup panggung baik dari jendela panggung maupun jendela kontrol.
- Tidak ada lagi klaim pengujian berbasis browser; stack web lama diarsipkan di `archive/worship-deck-legacy-tauri-web-2026-10-30.tar.gz` lalu dihapus.

## 7. Batas legal

Analisis EasyWorship dilakukan read-only untuk interoperabilitas dan pemahaman alur kerja. Tidak ada bypass lisensi/DRM, cracking, patch, atau ekstraksi konten berhak cipta. Importer lagu hanya dijalankan atas pilihan pengguna terhadap pustaka yang mereka miliki, dengan pernyataan hak penggunaan; sumber tidak ditulis dan tidak ada konten yang dibundel. Binary terpasang berbeda dari `.BAK`; provenance patch/update tidak diselidiki. File `.ewb`, media, dan aset EasyWorship tidak disalin. Dataset demo EasyWorship tidak didistribusikan.
