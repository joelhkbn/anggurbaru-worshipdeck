# Anggur Baru Worship Deck — Software Requirements Specification

**Versi:** 1.0.0 | **Tanggal:** 30 Oktober 2026 | **Target:** Windows desktop x64 | **Status:** Build-ready baseline

> Dokumen ini menjadi sumber kebenaran untuk implementasi. Prioritaskan P0; jangan mengklaim fitur selesai tanpa fungsi nyata dan pengujian.

## 1. Tujuan dan status dokumen

Dokumen ini menetapkan kebutuhan perangkat lunak (Software Requirements Specification / SRS) untuk Anggur Baru Worship Deck, aplikasi desktop presentasi ibadah yang mengambil pola kerja operasional EasyWorship 2009 sebagai benchmark. Dokumen ditujukan kepada AI coding agent atau tim pengembang yang diminta membangun aplikasi secara end-to-end dalam satu sesi implementasi.

SRS ini bukan instruksi untuk menyalin kode, merek dagang, aset visual, database lagu, atau konten berlisensi milik EasyWorship. Yang direplikasi adalah kebutuhan dan pola interaksi yang teramati: pengelolaan jadwal, editor lagu, ayat Alkitab, media, preview, live output, multi-monitor, tombol kendali cepat, dan stage/foldback.

Status: baseline build-ready untuk rilis pertama. Bila repository yang diberikan sudah memiliki implementasi, AI agent wajib mengaudit dan mempertahankan bagian yang berfungsi sebelum mengubah struktur.

- Produk: Anggur Baru Worship Deck (nama kerja).
- Target utama: Windows 10 22H2 dan Windows 11, 64-bit, desktop/laptop gereja.
- Model operasi: offline-first; fitur inti tidak boleh memerlukan internet atau akun cloud.
- Bahasa antarmuka default: Bahasa Indonesia. Sediakan arsitektur string agar bahasa Inggris dapat ditambahkan.
- Orientasi: operator worship/presentation, bukan editor slide generik.

## 2. Ringkasan produk dan prinsip desain

Anggur Baru Worship Deck adalah control-room presentation system untuk menyiapkan urutan ibadah dan menayangkan lirik, ayat, gambar, video, serta audio ke layar jemaat. Aplikasi harus terasa cepat dan dapat diprediksi saat operator bekerja di bawah tekanan waktu ibadah.

EasyWorship 2009 menggunakan alur tiga kolom Schedule → Preview → Live. Schedule menyimpan urutan item; Preview menampilkan item yang siap dikirim; Live menunjukkan materi yang sedang diproyeksikan. Resource Area memberi akses ke Songs, Scriptures, Media, dan konten online. Setelah Go Live, item berikutnya otomatis disiapkan pada Preview. [R1][R2]

Prinsip desain yang wajib dipertahankan: (1) preview dan live adalah dua state berbeda; (2) perubahan item berikutnya tidak boleh mengubah output jemaat; (3) konten ibadah harus tetap bisa dipakai tanpa internet; (4) satu tindakan operator harus menghasilkan respons visual yang segera dan jelas; (5) data library tidak boleh berubah hanya karena operator mengedit salinan item di jadwal.

- Reliable before feature-rich: layar jemaat yang benar dan stabil lebih penting daripada animasi dekoratif.
- Fast operator workflow: keyboard, drag-and-drop, double-click, search, favorites, dan reorder.
- Offline by default: tidak ada login, sinkronisasi wajib, telemetry, atau koneksi latar belakang.
- Explicit state: tampilkan status LIVE, BLACK, CLEAR, LOGO, PAUSED, media error, dan monitor target secara nyata.
- Recoverable: autosave, backup, pemeriksaan file hilang, dan pemulihan setelah crash.

## 3. Benchmark EasyWorship 2009: hasil reverse-engineering

Ruang lingkup analisis didasarkan terutama pada EasyWorship 2009 User Manual dan Quick Start Guide yang tersedia untuk versi tersebut. Manual menjelaskan menu, hotkeys, schedule, lagu, scripture, media, background designer, PowerPoint, alerts, profiles, backup, dan foldback. Karena rilis 2009 sudah tidak didukung, persyaratan aplikasi baru mengambil konsep produknya, bukan ketergantungan teknis lama. [R1][R2][R3]

Poin pembeda EasyWorship 2009 yang harus tercermin di aplikasi baru:

- Schedule adalah playlist layanan ibadah berisi lagu, scripture, gambar, video, audio, feed, DVD clips, PowerPoint, dan web content. Item dapat ditambahkan dengan drag-and-drop atau toolbar, diurutkan, dihapus, diberi catatan, disimpan, dan dipindahkan ke komputer lain. [R1]
- Go Live memindahkan item yang dipilih di Preview ke Live/output. Sesudahnya, item berikut dalam Schedule otomatis dipilih sebagai item Preview selanjutnya. Slide dalam item Live dapat dinavigasi terpisah. [R1][R2]
- Song editor mendukung tag bagian seperti Verse, Chorus, Pre-Chorus, Bridge, Intro, Tag, dan End; Enter membuat slide baru, Shift+Enter membuat baris baru dalam slide yang sama. Teks dapat diatur font, ukuran, warna, style, dan background; ada metadata hak cipta/penulis/CCLI dan auto-format agar teks muat pada slide. [R1]
- Scripture tab mendukung pemilihan versi Alkitab, pencarian kitab/pasal/ayat, autocomplete nama kitab, serta menambahkan ayat terpilih ke Schedule. Scripture pada jadwal bisa diedit sebagai item jadwal. [R1]
- Media area memiliki kategori video, images, feeds, DVD, dan audio. Image/video dapat menjadi item jadwal atau background; audio dapat menjadi item jadwal atau ditempel sebagai audio latar pada lagu/scripture. [R1]
- Background dapat berupa warna, gradient, gambar, atau video. Background dapat berlaku global untuk item yang masih Auto atau diikat ke lagu tertentu. Video Jockey (VJ) memungkinkan operator mengganti background live ke video/image/feed/background tanpa mengganti teks lagu yang sedang tampil. [R1]
- Display Foldback mengirim lirik/scripture yang tersinkron ke monitor panggung, dapat menampilkan baris pertama slide berikutnya, label verse/chorus, jam, alert khusus panggung, dan preview/thumbnail PowerPoint. [R1]
- Kontrol langsung mencakup Blackout, Clear Text (background tetap terlihat), Logo/background layar, alert jemaat, serta transisi antar-slide, antar-lagu, blackout, clear, logo, dan video. Hotkey yang tercantum antara lain Home/End, Up/Down, Left/Right, PageDown, Ctrl+B/C/L/M/N/F. [R1]
- Profiles memisahkan Application Data (database lagu/background/media) dan User Settings (font, warna, transisi, ukuran/posisi jendela). Output monitor merupakan konfigurasi global. [R1]

## 4. Temuan kritis dan batas asumsi

EasyWorship 2009 bukan produk yang patut dikloning secara teknis. Dukungan resmi menyatakan EasyWorship 2009 dan versi lebih lama telah discontinued, tidak lagi dipelihara/didukung, dan tidak kompatibel dengan Windows 10, versi PowerPoint yang lebih baru, atau website SongSelect. [R3] Karena itu, jangan mereproduksi ketergantungan DirectX lama, Flash/SWF, Windows Media Player codec chain, atau mekanisme integrasi yang telah usang.

Istilah “one-shot” harus dipahami sebagai satu penugasan otonom kepada agent, bukan jaminan bahwa seluruh fitur multimedia dan multi-monitor dapat divalidasi tanpa perangkat fisik. Implementasi yang hanya menghasilkan UI statis atau placeholder bukan penyelesaian. Ruang lingkup rilis harus diprioritaskan dan dibuktikan dengan tes.

Asumsi teknis default: aplikasi Windows-first menggunakan Tauri 2, Rust, React + TypeScript, SQLite, dan file system lokal. Tauri menyediakan API enumerasi monitor dan penempatan window; SQLite dapat diakses melalui rusqlite. [R4][R5] Perangkat multimedia harus dibungkus dalam adapter agar backend decoding dapat diganti tanpa merombak domain model.

- Tidak ada konten lagu atau terjemahan Alkitab berhak cipta yang boleh dibundel tanpa bukti lisensi tertulis.
- Jangan menanam API key, membuat akun cloud, atau mengirim data ibadah ke server.
- Jangan menjanjikan kompatibilitas semua codec. Definisikan format yang benar-benar diuji dan tampilkan pesan format tidak didukung.
- Tidak ada ketergantungan terhadap instalasi Microsoft PowerPoint untuk fungsi inti.
- Jika fitur stage output/video pada perangkat tidak tersedia, aplikasi tetap harus memiliki fallback yang jelas dan tidak boleh menghentikan output jemaat.

## 5. Ruang lingkup rilis

Rilis 1.0 wajib menyelesaikan jalur ibadah paling penting: membuat jadwal, mengelola lagu, memilih scripture dari data Alkitab lokal yang diimpor pengguna, mengelola media, mengirim item ke layar jemaat pada monitor eksternal, navigasi slide, dan menyimpan/membuka proyek. Fitur stage display dan alert harus dibangun sebagai output kedua/ketiga yang memakai state engine yang sama, tetapi boleh berprioritas setelah jalur audience output stabil.

Prioritas: P0 = wajib lulus untuk rilis 1.0; P1 = fitur penting yang wajib dirancang dan diimplementasikan bila dapat diselesaikan tanpa merusak P0; P2 = di luar rilis 1.0. Agent tidak boleh mengorbankan stabilitas P0 untuk mengejar P1/P2.

| Prioritas | Fitur                                                             | Keputusan                                                        |
| --------- | ----------------------------------------------------------------- | ---------------------------------------------------------------- |
| P0        | Workspace Schedule / Preview / Live                               | Wajib end-to-end                                                 |
| P0        | Song library + editor + tag bagian + favorites + search           | Wajib end-to-end                                                 |
| P0        | Scripture library dari file lokal yang diimpor + reference parser | Wajib; jangan bundle konten berlisensi                           |
| P0        | Media library: image, video MP4 H.264/AAC, audio MP3/WAV          | Wajib dengan codec/formats yang diuji                            |
| P0        | Audience output fullscreen di monitor eksternal                   | Wajib; fallback single monitor                                   |
| P0        | Hotkeys, black, clear, logo, autosave, backup, recovery           | Wajib                                                            |
| P0        | Schedule project portable dengan opsi pack assets                 | Wajib                                                            |
| P1        | Stage/Foldback output: current/next, clock, private notes/alerts  | Wajib disiapkan dalam arsitektur; implementasi setelah output P0 |
| P1        | VJ mode untuk mengganti background live tanpa mengganti teks      | Implementasikan bila playback video P0 stabil                    |
| P1        | Alert jemaat dan alert khusus panggung                            | Implementasikan setelah state/output stabil                      |
| P1        | Background designer: color, gradient, image/video + text fit      | Versi sederhana pada P0; layer/advanced editor P1                |
| P1        | Audio track terikat pada song/scripture, volume/mute              | P1; item audio tunggal tetap P0                                  |
| P1        | Transisi fade/crossfade dan pengaturan durasi                     | P1; cut instan harus selalu tersedia                             |
| P2        | SongSelect / CCLI online import, Integrated Media Store           | Tidak masuk rilis; memerlukan kontrak/API dan lisensi            |
| P2        | Browser tab, YouTube stream, web content, Flash/SWF               | Tidak masuk rilis; Flash tidak didukung                          |
| P2        | DVD playback, capture-card feeds, full PowerPoint animations      | Tidak masuk rilis; buat adapter/extension point                  |
| P2        | Cloud sync, multi-user collaboration, remote control over LAN     | Tidak masuk rilis                                                |

## 6. Pengguna, peran, dan lingkungan operasi

- Operator utama: tim multimedia/worship yang menyiapkan daftar lagu, ayat, video, dan materi ibadah.
- Presenter/pengkhotbah: dapat memberi perubahan urutan, permintaan ayat, atau instruksi stage-only; tidak perlu mengelola database.
- Administrator teknis: mengatur monitor, profile, direktori media, lisensi konten, backup, serta pemulihan data.
- Lingkungan: laptop Windows, satu layar kontrol, satu proyektor/TV audience. Konfigurasi lanjutan dapat memiliki monitor stage ketiga.
- Penggunaan utama harus tetap berfungsi ketika internet tidak tersedia.

## 7. Alur kerja utama (end-to-end)

- Persiapan ibadah: operator membuat jadwal baru atau membuka jadwal tersimpan, menambahkan lagu/scripture/media dari Resource Library, menata urutan, menambahkan catatan internal, memilih background, lalu menyimpan.
- Mengedit lagu: operator membuat atau membuka lagu, memasukkan lirik dengan tag bagian, mengatur pemisahan slide, menguji preview, menyimpan ke database; bila perubahan hanya untuk ibadah hari itu, simpan sebagai override schedule item saja.
- Menampilkan lagu: pilih item jadwal, lihat slide pertama di Preview, tekan Go Live. Audience Window menampilkan slide; item schedule berikutnya otomatis menjadi Preview. Operator menavigasi slide live tanpa mengubah item Preview berikutnya.
- Menampilkan scripture: pilih versi lokal, cari kitab dan rentang ayat, tambahkan ke schedule. Output menampilkan isi ayat dan referensi sesuai preferensi; pilihan rentang multi-ayat harus mempunyai aturan pemecahan slide yang jelas.
- Menampilkan media: pilih image/video/audio, preview, Go Live. Video dimainkan di audience window; kontrol play/pause/stop/volume tersedia untuk media yang mendukung audio.
- Mengganti background live: dalam VJ mode, pilih background alternatif. Perubahan hanya menyentuh background item Live, bukan teks atau item Preview.
- Mengakhiri tampilan: Clear menghilangkan teks tetapi mempertahankan background; Blackout menutup output dengan hitam; Logo menampilkan logo/slide standby. Kembali dari mode tersebut memulihkan state sebelumnya secara deterministik.
- Penutupan: simpan jadwal, lakukan backup otomatis/opsional, dan catat media yang hilang atau tidak dapat dibaca.

## 8. Struktur antarmuka dan perilaku panel

| Area            | Tanggung jawab                                        | Perilaku minimum                                                                                                    |
| --------------- | ----------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| Top bar / menu  | File, Schedule, Songs, Live, Profiles, Settings, Help | New/Open/Save/Save As; Add; output target; Go Live; status monitor                                                  |
| Schedule panel  | Urutan rundown ibadah                                 | List item berurutan, thumbnail/type/title, drag reorder, up/down, add/delete/duplicate, notes, selection            |
| Preview panel   | Item yang akan dikirim ke audience                    | Tampilkan slide/item dan background; pilih slide preview; Go Live; jangan tampilkan preview sebagai output audience |
| Live panel      | State aktif saat ini                                  | Indikator LIVE dan item/slide aktif; navigasi slide; kontrol media; Black/Clear/Logo                                |
| Resource dock   | Songs, Scriptures, Media, Backgrounds                 | Tabs; pencarian; filter; favorites; add to schedule; double-click = immediate live sesuai pengaturan                |
| Audience window | Tampilan layar jemaat                                 | Fullscreen/borderless; tidak ada chrome aplikasi; render tepat sesuai state audience; input operator tidak terlihat |
| Stage window    | Tampilan monitor panggung (P1)                        | Current/next lyric, jam, notes/alerts private; berbeda dari audience window                                         |
| Status/footer   | Status operasi                                        | Nama monitor, resolusi, autosave, audio/video state, missing media warning, database/profile                        |

## 9. Functional Requirements

Setiap requirement diberi ID stabil dan kriteria uji. MUST/P0 harus dibangun dan diuji. SHOULD/P1 harus dirancang dengan extension point dan diimplementasikan jika tidak menurunkan stabilitas P0.

### 9.1 Application shell & workspace

| ID         | Requirement                                                                                                                                                 | Priority |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-APP-001 | Aplikasi MUST berjalan sebagai desktop app native Windows x64, dengan control window yang dapat di-resize dan layout yang menyimpan ukuran/posisi terakhir. | P0       |
| FR-APP-002 | Aplikasi MUST membuka workspace utama dengan panel Schedule, Preview, Live, dan Resource Library yang dapat di-resize.                                      | P0       |
| FR-APP-003 | Aplikasi MUST mendukung Bahasa Indonesia sebagai bahasa default dan menyimpan semua string UI dalam resource localization, bukan hard-coded di komponen.    | P0       |
| FR-APP-004 | Aplikasi MUST menampilkan status monitor output, status playback, dan status autosave tanpa menutupi konten panel.                                          | P0       |
| FR-APP-005 | Aplikasi MUST tetap dapat membuka jadwal dan mengoperasikan konten lokal tanpa koneksi internet.                                                            | P0       |
| FR-APP-006 | Aplikasi SHOULD menyediakan pilihan tema gelap/terang dan densitas UI operator.                                                                             | P1       |

### 9.2 Schedule / rundown

| ID         | Requirement                                                                                                                                                                      | Priority |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-SCH-001 | MUST membuat schedule kosong baru dan membuka/menyimpan schedule sebelumnya.                                                                                                     | P0       |
| FR-SCH-002 | MUST menambahkan item Song, Scripture, Image, Video, Audio, dan Blank/Logo dari Resource Library.                                                                                | P0       |
| FR-SCH-003 | MUST mengurutkan item dengan drag-and-drop serta tombol Move Up/Down.                                                                                                            | P0       |
| FR-SCH-004 | MUST menghapus item dan meminta konfirmasi bila penghapusan berdampak pada item library, bukan hanya jadwal.                                                                     | P0       |
| FR-SCH-005 | MUST mendukung duplicate item dalam schedule.                                                                                                                                    | P0       |
| FR-SCH-006 | MUST menyimpan notes per item yang hanya terlihat oleh operator/stage sesuai konfigurasi, tidak pernah audience secara default.                                                  | P0       |
| FR-SCH-007 | MUST menandai item yang menggunakan background Auto/global versus background override khusus item.                                                                               | P0       |
| FR-SCH-008 | MUST menampilkan jenis item, judul, urutan, dan status resource (available/missing).                                                                                             | P0       |
| FR-SCH-009 | MUST mendukung edit item song/scripture di schedule secara terpisah dari master library. Pengguna harus memilih eksplisit “Save to Library” untuk menerapkan perubahan permanen. | P0       |
| FR-SCH-010 | MUST autosave draft schedule dan memulihkan draft setelah aplikasi crash/restart.                                                                                                | P0       |
| FR-SCH-011 | MUST mengekspor schedule sebagai project portable yang dapat menyertakan media terpilih dan manifest path/hash.                                                                  | P0       |
| FR-SCH-012 | MUST mendeteksi resource hilang saat membuka schedule dan menyediakan Locate, Relink, Skip, atau Remove.                                                                         | P0       |
| FR-SCH-013 | SHOULD menyediakan schedule notes global, service date, nama ibadah, dan nama operator.                                                                                          | P1       |

### 9.3 Presentation state: Schedule → Preview → Live

| ID          | Requirement                                                                                                                   | Priority |
| ----------- | ----------------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-LIVE-001 | MUST memiliki state Preview dan Live yang independen. Perubahan Preview tidak boleh mengubah output audience sebelum Go Live. | P0       |
| FR-LIVE-002 | MUST mengirim item Preview ke audience output saat Go Live.                                                                   | P0       |
| FR-LIVE-003 | Setelah Go Live, MUST menyiapkan item schedule berikutnya pada Preview secara otomatis, tanpa mengubah item Live.             | P0       |
| FR-LIVE-004 | MUST mengizinkan navigasi slide item Live dengan klik, Up/Down, Previous/Next slide.                                          | P0       |
| FR-LIVE-005 | MUST membedakan navigasi slide pada item Live dari navigasi item Schedule/Preview.                                            | P0       |
| FR-LIVE-006 | MUST mendukung double-click resource untuk immediate live, dengan konfirmasi opsional jika item Live sedang berjalan.         | P0       |
| FR-LIVE-007 | MUST mempertahankan progress item Live ketika operator mengubah Preview atau menelusuri Resource Library.                     | P0       |
| FR-LIVE-008 | MUST mendukung first slide, last slide, next schedule item, previous schedule item, dan jump to slide number.                 | P0       |
| FR-LIVE-009 | MUST menampilkan preview live terakhir dan indikator item/slide aktif secara jelas.                                           | P0       |
| FR-LIVE-010 | MUST memiliki output modes Normal, Black, Clear Text, dan Logo/Standby.                                                       | P0       |
| FR-LIVE-011 | Clear Text MUST mempertahankan background/video live sedangkan hanya teks/overlay yang disembunyikan.                         | P0       |
| FR-LIVE-012 | Blackout MUST menampilkan layar hitam tanpa menghapus live item state. Restore MUST mengembalikan state yang tepat.           | P0       |
| FR-LIVE-013 | Logo/Standby MUST menampilkan background/logo yang ditetapkan dan mempertahankan item live untuk kembali.                     | P0       |
| FR-LIVE-014 | SHOULD mendukung crossfade/fade transition dengan durasi yang dapat diatur dan cut instan sebagai fallback.                   | P1       |

### 9.4 Songs library & editor

| ID          | Requirement                                                                                                                                             | Priority |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-SONG-001 | MUST membuat, mengedit, menghapus, dan mencari lagu dalam database lokal.                                                                               | P0       |
| FR-SONG-002 | MUST menyimpan title, alternate title, author/composer, copyright, CCLI license number, database song number, notes, timestamps.                        | P0       |
| FR-SONG-003 | MUST mendukung tag Intro, Verse, Chorus, Pre-Chorus, Bridge, Tag, Ending/End, Slide/Free Text, dan custom label.                                        | P0       |
| FR-SONG-004 | MUST membedakan pemisah slide (Enter/tag) dan line break di dalam slide (Shift+Enter atau kontrol editor eksplisit).                                    | P0       |
| FR-SONG-005 | MUST menampilkan editor lagu dengan daftar/preview slide agar operator mengetahui pemenggalan slide sebelum menyimpan.                                  | P0       |
| FR-SONG-006 | MUST mendukung style text: font family, size, bold, italic, underline, color, outline/shadow sederhana, alignment, vertical alignment.                  | P0       |
| FR-SONG-007 | MUST mendukung auto-fit text agar teks tidak terpotong; auto-fit tidak boleh membuat ukuran font di bawah batas minimum tanpa peringatan.               | P0       |
| FR-SONG-008 | MUST mendukung pengaturan global lagu (font, alignment, label) dengan override per lagu dan per slide.                                                  | P0       |
| FR-SONG-009 | MUST mendukung label verse/chorus yang dapat ditampilkan atau disembunyikan pada audience output.                                                       | P0       |
| FR-SONG-010 | MUST menyediakan Favorites dan pencarian berdasarkan judul/alternate title/author.                                                                      | P0       |
| FR-SONG-011 | MUST mencegah duplikasi yang tidak sengaja melalui pemeriksaan judul dan opsi merge/keep both.                                                          | P0       |
| FR-SONG-012 | MUST memungkinkan song schedule instance mempunyai perubahan lirik, label, background, dan style lokal tanpa mengubah master.                           | P0       |
| FR-SONG-013 | MUST mengimpor dan mengekspor song bundle dalam format JSON/TXT UTF-8 yang terdokumentasi.                                                              | P0       |
| FR-SONG-014 | SHOULD menyediakan import batch dari format lirik teks dengan delimiter tag bagian yang terdefinisi.                                                    | P1       |
| FR-SONG-015 | SHOULD mempunyai metadata report untuk hak cipta dan CCLI; aplikasi tidak boleh mengklaim lisensi atau mengirim laporan otomatis tanpa integrasi legal. | P1       |

### 9.5 Scripture library

| ID         | Requirement                                                                                                               | Priority |
| ---------- | ------------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-SCR-001 | MUST menyediakan Scripture Resource tab dengan daftar versi lokal yang sudah diimpor.                                     | P0       |
| FR-SCR-002 | MUST menyediakan parser reference kitab-pasal-ayat termasuk rentang ayat dan beberapa rentang dalam satu permintaan.      | P0       |
| FR-SCR-003 | MUST memberi autocomplete nama kitab/alias dan validasi pasal/ayat.                                                       | P0       |
| FR-SCR-004 | MUST mendukung pilihan versi Alkitab dan menyimpan versinya pada schedule item.                                           | P0       |
| FR-SCR-005 | MUST menampilkan scripture text dan reference; pengguna dapat memilih apakah reference ditampilkan di audience.           | P0       |
| FR-SCR-006 | MUST memberi pilihan pemecahan ayat: satu ayat per slide atau beberapa ayat per slide, dengan auto-fit.                   | P0       |
| FR-SCR-007 | MUST mendukung override teks scripture pada jadwal tanpa mengubah sumber Bible library.                                   | P0       |
| FR-SCR-008 | MUST mengimpor Bible data dari format JSON schema berversi; SHOULD mendukung USFM 3.x dengan validator dan laporan error. | P0/P1    |
| FR-SCR-009 | MUST menyimpan translation name, language, abbreviation, copyright/licence statement, source, version, dan import date.   | P0       |
| FR-SCR-010 | MUST menolak atau memberi peringatan keras pada paket Bible yang tidak mempunyai metadata sumber/lisensi.                 | P0       |

### 9.6 Media & background library

| ID         | Requirement                                                                                                                                               | Priority |
| ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-MED-001 | MUST mengimpor file gambar, video, dan audio dari file picker serta drag-and-drop file/folder yang didukung.                                              | P0       |
| FR-MED-002 | MUST membuat thumbnail untuk gambar/video dan menyimpan metadata ukuran, durasi, dimensi, format, dan file hash.                                          | P0       |
| FR-MED-003 | MUST mendukung image PNG, JPG/JPEG, WebP, dan BMP.                                                                                                        | P0       |
| FR-MED-004 | MUST mendukung video MP4 H.264/AAC yang telah diuji pada Windows target. Format lain harus ditandai unsupported atau memerlukan backend decoder tambahan. | P0       |
| FR-MED-005 | MUST mendukung audio MP3 dan WAV; audio OGG boleh ditambahkan jika backend audio tersedia.                                                                | P0       |
| FR-MED-006 | MUST memainkan image/video/audio sebagai schedule item; video harus bisa play/pause/stop dan audio play/pause/stop/volume.                                | P0       |
| FR-MED-007 | MUST mendukung gambar/warna/gradient sebagai background dan mengatur fit mode cover/contain/stretch.                                                      | P0       |
| FR-MED-008 | MUST memungkinkan global background dan per-item/per-song background override.                                                                            | P0       |
| FR-MED-009 | MUST menyediakan background video dengan teks overlay untuk item lagu/scripture jika video format didukung.                                               | P0       |
| FR-MED-010 | SHOULD mendukung attach audio track ke item song/scripture, termasuk play/pause/mute/volume.                                                              | P1       |
| FR-MED-011 | SHOULD menyediakan VJ mode untuk mengganti background Live tanpa mengganti slide text Live.                                                               | P1       |
| FR-MED-012 | SHOULD mendukung transisi background VJ yang independen dari pergantian teks.                                                                             | P1       |
| FR-MED-013 | MUST menampilkan error yang bisa ditindaklanjuti saat media rusak, codec tidak didukung, file tidak ditemukan, atau decoder gagal.                        | P0       |
| FR-MED-014 | MUST tidak memindahkan/menghapus file asli pengguna tanpa izin. Saat import, aplikasi boleh copy ke managed media folder dengan konfirmasi.               | P0       |

### 9.7 Multi-monitor output & stage

| ID         | Requirement                                                                                                                               | Priority |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-DSP-001 | MUST mendeteksi dan menampilkan daftar monitor yang tersedia, ukuran, resolusi, posisi, dan monitor utama.                                | P0       |
| FR-DSP-002 | MUST mengizinkan audience output dipilih dan dibuka fullscreen/borderless pada monitor target.                                            | P0       |
| FR-DSP-003 | MUST menjaga control window tetap pada monitor operator dan audience window hanya berisi output jemaat.                                   | P0       |
| FR-DSP-004 | MUST menyediakan preview monitor/output sebelum mengaktifkan fullscreen; salah pilih monitor tidak boleh langsung menutup control window. | P0       |
| FR-DSP-005 | MUST melakukan fallback ke primary monitor/windowed output bila hanya satu monitor tersedia.                                              | P0       |
| FR-DSP-006 | MUST menangani monitor unplug/replug/resolution change tanpa crash; beri pesan dan sediakan recovery.                                     | P0       |
| FR-DSP-007 | MUST mendukung aspect ratio 16:9 dan 4:3, output scaling, safe margins, dan text bounds.                                                  | P0       |
| FR-DSP-008 | SHOULD menyediakan Stage/Foldback window pada monitor lain yang dipilih, tersinkron dengan audience output.                               | P1       |
| FR-DSP-009 | Stage output SHOULD menampilkan current lyric, next slide/first line, verse/chorus label, clock, presenter notes, dan private alert.      | P1       |
| FR-DSP-010 | Private stage notes/alerts MUST never be rendered by Audience Window; automated tests must enforce this separation.                       | P1       |

### 9.8 Alerts & live control

| ID         | Requirement                                                                                                             | Priority |
| ---------- | ----------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-ALT-001 | MUST mendukung alert mode (message/nursery/general announcement) sebagai overlay dengan enable/disable.                 | P1       |
| FR-ALT-002 | SHOULD mendukung message queue, priority, repetition count, next message, hide, and scroll/static mode.                 | P1       |
| FR-ALT-003 | SHOULD mendukung alert yang hanya terlihat pada stage monitor.                                                          | P1       |
| FR-ALT-004 | MUST memastikan alert ditampilkan di atas background/media dan tidak mengubah item Schedule/Preview.                    | P1       |
| FR-ALT-005 | MUST memberi hotkey/shortcut untuk Black, Clear, Logo, Go Live, next/previous slide, next/previous schedule, dan alert. | P0/P1    |

### 9.9 Profiles, data management, backup

| ID         | Requirement                                                                                                                        | Priority |
| ---------- | ---------------------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-DAT-001 | MUST menyimpan data dalam direktori aplikasi per-user yang jelas dan dapat dipilih melalui Settings.                               | P0       |
| FR-DAT-002 | MUST menyediakan Profile yang memisahkan database/content library dari setelan tampilan dan output.                                | P1       |
| FR-DAT-003 | MUST menyimpan data relasional di SQLite dengan migration versioning dan foreign key constraints.                                  | P0       |
| FR-DAT-004 | MUST menjalankan operasi tulis database dalam transaksi dan menghindari kehilangan data saat aplikasi ditutup mendadak.            | P0       |
| FR-DAT-005 | MUST menyediakan backup manual dan otomatis ke folder yang dipilih; restore harus memvalidasi backup sebelum mengganti data aktif. | P0       |
| FR-DAT-006 | MUST menyediakan export/import full library atau selected resources.                                                               | P0       |
| FR-DAT-007 | MUST melakukan integrity check pada database dan resource paths; error harus dilaporkan dengan opsi tindakan.                      | P0       |
| FR-DAT-008 | MUST mencatat schema version, app version, creation timestamp, file manifest, and asset hashes pada portable project.              | P0       |
| FR-DAT-009 | SHOULD menyediakan profile switch tanpa menutup aplikasi jika aman; jika tidak, prompt restart yang jelas.                         | P1       |

### 9.10 Import/export & portability

| ID        | Requirement                                                                                                                                                           | Priority |
| --------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-IO-001 | MUST menyimpan schedule sebagai file project dengan ekstensi aplikasi (mis. .abw) yang merupakan ZIP berisi manifest JSON, schedule JSON, dan folder assets opsional. | P0       |
| FR-IO-002 | MUST mendukung opsi “Pack media” untuk memasukkan media lokal yang diperlukan ke project.                                                                             | P0       |
| FR-IO-003 | MUST mendukung path relatif untuk file yang dipaketkan dan path eksternal untuk asset yang tidak dipaketkan.                                                          | P0       |
| FR-IO-004 | MUST memvalidasi file project sebelum import dan menolak path traversal/absolute path yang mencurigakan di dalam archive.                                             | P0       |
| FR-IO-005 | MUST menampilkan laporan resource missing dan menyediakan relink satu per satu atau bulk relink berdasarkan filename/hash.                                            | P0       |
| FR-IO-006 | SHOULD menyediakan print/export PDF rundown dan list lagu/ayat untuk operator.                                                                                        | P1       |

### 9.11 Keyboard, operation, accessibility

| ID         | Requirement                                                                                                                                                    | Priority |
| ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------- |
| FR-KEY-001 | MUST menyediakan default hotkeys: Home=first live slide; End=last; Up/Down=previous/next live slide; Left/Right=previous/next schedule item; PageDown=Go Live. | P0       |
| FR-KEY-002 | MUST menyediakan Ctrl+B=Black, Ctrl+C=Clear Text, Ctrl+L=Logo/Standby, Ctrl+M=Message Alert, Ctrl+N=Nursery Alert; Ctrl+F=stage alert bila fitur tersedia.     | P0/P1    |
| FR-KEY-003 | MUST membuat hotkeys context-aware dan tidak mencuri shortcut saat pengguna mengetik di text editor/search field.                                              | P0       |
| FR-KEY-004 | SHOULD menyediakan shortcut untuk jump ke verse/chorus/bridge/slide number sesuai tag.                                                                         | P1       |
| FR-KEY-005 | MUST mempunyai kontrol yang dapat dioperasikan melalui keyboard; status LIVE/BLACK/CLEAR tidak boleh hanya dibedakan dengan warna.                             | P0       |

## 10. Non-functional requirements

| ID            | Kualitas           | Target / ketentuan                                                                                                                                             |
| ------------- | ------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| NFR-PERF-001  | Respons UI         | Kontrol operator umum (select item, switch tab, next slide) harus terasa instan; target p95 ≤ 100 ms untuk operasi state lokal, tidak termasuk decoding media. |
| NFR-PERF-002  | Start-up           | Target cold start ≤ 5 detik pada laptop Windows kelas menengah dengan library sederhana. Ukur; jangan klaim tanpa benchmark.                                   |
| NFR-PERF-003  | Schedule scale     | Schedule 200 item harus dapat dimuat, discroll, dan dinavigasi tanpa UI freeze.                                                                                |
| NFR-PERF-004  | Media              | Thumbnail generation dan library scan harus berjalan background/asynchronous; tidak memblokir output Live.                                                     |
| NFR-REL-001   | Output reliability | Kesalahan database/library tidak boleh membuat Audience Window menampilkan control UI atau blank tanpa pesan/fallback.                                         |
| NFR-REL-002   | Crash recovery     | Draft schedule terakhir dipulihkan setelah abnormal termination; database tetap valid.                                                                         |
| NFR-REL-003   | Media failure      | Media playback error harus ditangani tanpa menghentikan state engine atau merusak schedule.                                                                    |
| NFR-REL-004   | State consistency  | Audience, preview, stage, dan control state menggunakan satu authoritative state model dengan sequence/version number.                                         |
| NFR-OFF-001   | Offline            | P0 features bekerja tanpa internet setelah aplikasi terpasang.                                                                                                 |
| NFR-SEC-001   | Data privacy       | Tidak ada telemetry atau upload konten ibadah secara default.                                                                                                  |
| NFR-SEC-002   | File safety        | Validasi path, archive traversal, MIME/extension mismatch, dan file errors. Jangan jalankan file yang diimpor sebagai program.                                 |
| NFR-SEC-003   | Database           | Gunakan parameterized SQL; tidak ada string-concatenated query dari input pengguna.                                                                            |
| NFR-UX-001    | Readability        | Output harus tetap terbaca pada 720p, 1080p, 4K dan 4:3/16:9; safe margin dapat diatur.                                                                        |
| NFR-UX-002    | DPI                | Control UI dan output harus diuji dengan Windows display scaling 100%, 125%, 150%, 200%.                                                                       |
| NFR-UX-003    | Error language     | Pesan error dalam Bahasa Indonesia, menjelaskan sebab dan tindakan, bukan hanya kode error.                                                                    |
| NFR-PORT-001  | Target OS          | Windows 10 22H2+ dan Windows 11 x64. Target OS perlu diuji pada mesin bersih.                                                                                  |
| NFR-MAINT-001 | Architecture       | Domain logic tidak boleh terikat pada React component atau media player tertentu.                                                                              |
| NFR-MAINT-002 | Logging            | Log lokal dengan rotation, redaksi path sensitif bila relevan, dan tombol “Buka log”.                                                                          |
| NFR-A11Y-001  | Accessibility      | Keyboard focus visible, UI labels, contrast, scalable UI text.                                                                                                 |

## 11. Arsitektur dan teknologi yang disarankan

Arsitektur yang disarankan adalah desktop hybrid: Tauri 2 sebagai shell, Rust sebagai domain/backend layer, React + TypeScript sebagai control UI, SQLite untuk persistent data, dan beberapa Tauri webview window untuk Control, Audience, serta Stage. API Tauri 2 menyediakan enumerasi monitor (availableMonitors/currentMonitor) dan fullscreen pada monitor yang dipilih. [R4] SQLite via rusqlite mendukung database lokal terbundel. [R5]

Media engine wajib diisolasi melalui trait/interface (MediaProbe, ThumbnailGenerator, VideoPlayback, AudioPlayback). Untuk versi pertama, targetkan MP4 H.264/AAC dan MP3/WAV yang diuji pada WebView2 Windows. Jika format tambahan diperlukan, agent boleh menggunakan FFmpeg/libmpv atau decoder yang legal dan terpaket, tetapi wajib mendokumentasikan lisensi, ukuran installer, codec yang dibundel, serta test sample. Symphonia dapat menjadi opsi decode audio Rust untuk format yang didukungnya, tetapi tidak menggantikan kebutuhan decoder video. [R6]

Jangan membuat logic presentasi bergantung pada React state lokal. Rust/domain service atau shared state store harus menjadi sumber kebenaran untuk schedule, preview, live, output mode, dan playback. Control, audience, dan stage menerima event/state snapshot bernomor urut agar tidak ada state lama yang menimpa state baru.

- Desktop shell: Tauri 2 (Windows-first).
- Backend: Rust; domain modules terpisah: schedule, songs, scripture, media, output, profiles, backup, import_export.
- Frontend: React + TypeScript + Vite; gunakan komponen yang ringkas dan keyboard-friendly.
- Persistence: SQLite + rusqlite dengan bundled SQLite, migrations, WAL jika tepat, foreign keys, backup API.
- State/events: satu authoritative PresentationState; event dengan monotonically increasing revision/sequence.
- Windows: WebView2; monitor list dari Tauri API. Simpan monitor hint (name/position/resolution), re-enumerate setiap startup.
- Media: adapter. P0 media profile harus memiliki fixture video dan audio untuk test. Codec unsupported harus fail gracefully.
- Packaging: installer Windows x64 (MSI/NSIS sesuai toolchain yang tersedia), asset/data folder user-writable, tidak menyimpan database di Program Files.

```text
PresentationState {
  revision: u64,
  schedule_id: UUID,
  preview: Option<PreviewRef { item_id, slide_index }>,
  live: Option<LiveRef { item_id, slide_index }>,
  output_mode: Normal | Black | ClearText | Logo,
  audience_monitor_id: Option<String>,
  stage_monitor_id: Option<String>,
  playback: Stopped | Playing | Paused | Error,
  alert: Option<AlertState>
}

Invariant: modifying preview MUST NOT mutate live.
Invariant: audience renderer MUST NOT receive private stage notes.
Invariant: schedule item changes are persisted transactionally.
```

## 12. Data model minimum

AI agent boleh memperbaiki nama/normalisasi tabel, tetapi tidak boleh kehilangan konsep-konsep berikut. Semua primary key sebaiknya UUID; foreign keys harus aktif. Simpan tanggal dalam ISO-8601 UTC atau integer epoch dan gunakan timezone lokal hanya untuk rendering.

| Entity       | Fields (minimum)                                                                                        | Purpose                                               |
| ------------ | ------------------------------------------------------------------------------------------------------- | ----------------------------------------------------- |
| Profile      | id, name, library_path, settings_json, created_at                                                       | Pemisahan library dan preferensi operator             |
| Song         | id, title, alt_title, author, copyright, ccli_license, ccli_song_no, notes, created_at, updated_at      | Master song record                                    |
| SongSlide    | id, song_id, position, tag_type, tag_label, content, style_json                                         | Slide/section content untuk lagu                      |
| BibleVersion | id, code, name, language, copyright, license, source, imported_at                                       | Versi Alkitab lokal yang diimpor                      |
| BibleBook    | id, version_id, book_code, name, aliases, canon_order                                                   | Daftar kitab dan alias                                |
| BibleVerse   | id, version_id, book_id, chapter, verse, text                                                           | Teks ayat lokal                                       |
| MediaAsset   | id, kind, source_path, managed_path, mime, duration_ms, width, height, sha256, thumbnail_path           | Referensi dan metadata media                          |
| Background   | id, name, kind, asset_id, style_json, is_global_default                                                 | Background image/video/color/gradient                 |
| Schedule     | id, title, service_date, notes, file_path, created_at, updated_at                                       | Rundown ibadah                                        |
| ScheduleItem | id, schedule_id, position, item_type, resource_id, snapshot_json, background_id, notes, asset_refs_json | Item rundown dan override lokal                       |
| AppSetting   | key, value_json, updated_at                                                                             | Preferensi global; monitor selection, theme, language |
| BackupRecord | id, path, created_at, size_bytes, checksum, status                                                      | Riwayat backup/restore                                |
| AlertMessage | id, text, category, priority, count, display_mode, private_stage_only                                   | Konten alert                                          |

## 13. Portable project file format

Format proyek harus dapat dipindahkan antar-komputer tanpa bergantung pada database instalasi asal. Gunakan archive ZIP dengan ekstensi aplikasi, misalnya .abw. Proyek berisi `manifest.json`, `schedule.json`, dan folder `assets/` bila Pack Media dipilih. Versi format wajib ada agar migrasi mendatang mungkin dilakukan.

Manifest minimal: format_version, app_version, project_id, title, created_at, schedule_file, asset_entries (relative_path, sha256, size_bytes, mime), missing_external_assets, and licence_notices. Pada import, validasi manifest, ukuran file, checksum, file extension/MIME, dan path archive. Tolak path traversal (../), absolute paths, symlink abuse, dan archive bomb dengan batas ukuran/dekompresi.

```text
{
  "format_version": 1,
  "app_version": "1.0.0",
  "project_id": "uuid",
  "title": "Ibadah Minggu",
  "schedule_file": "schedule.json",
  "assets": [
    {"path": "assets/video/opening.mp4", "sha256": "...", "size_bytes": 1234, "mime": "video/mp4"}
  ]
}
```

## 14. Aturan privasi, lisensi, dan konten

- Jangan bundel lirik lagu populer, database CCLI/SongSelect, atau teks terjemahan Alkitab yang berhak cipta tanpa izin/lisensi yang sah dan dapat dibuktikan.
- Sediakan sample content original/dummy yang jelas ditandai sebagai contoh, bukan lirik atau terjemahan Alkitab yang diklaim bebas hak cipta.
- Bible import harus menyimpan atribusi, copyright, licence statement, dan sumber. Tolak import bila pengguna tidak mengonfirmasi hak penggunaan atau metadata lisensi tidak ada.
- Aplikasi tidak boleh mengambil teks Alkitab dari website secara otomatis pada rilis offline-first.
- Jangan menggunakan logo, ikon, screenshot, font proprietary, nama produk, atau aset EasyWorship sebagai aset aplikasi. Nama EasyWorship hanya boleh disebut sebagai referensi kompatibilitas alur, bukan branding produk.
- Jika menambahkan FFmpeg/libmpv/codec, catat versi, lisensi, sumber binary, kewajiban notice, dan apakah distribusi installer memenuhi lisensi dependensi.

## 15. Acceptance criteria dan test plan

Aplikasi dianggap selesai hanya bila agent menghasilkan executable yang dapat dijalankan, bukan mockup. Semua P0 di bawah harus lulus pada test suite atau ditandai secara jujur sebagai hardware-dependent dengan prosedur tes manual. Jangan mengklaim fitur lulus bila hanya ada tombol tanpa aksi.

| Test ID | Scenario                                                     | Pass criteria                                                                                                                       |
| ------- | ------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------- |
| AT-001  | Create schedule with 2 songs, scripture, image, video, audio | All items appear in correct order; save/close/reopen preserves all metadata and order.                                              |
| AT-002  | Preview/Live isolation                                       | Change Preview item and slide while item A is Live; audience remains A until Go Live.                                               |
| AT-003  | Go Live auto-preview                                         | Go Live item A; item B becomes Preview; A remains Live and can still navigate its own slides.                                       |
| AT-004  | Song parsing                                                 | Create song with Verse 1, Chorus, Verse 2, Bridge and Shift+Enter line break; slide count, tag label and line grouping are correct. |
| AT-005  | Per-schedule override                                        | Edit song text/background in schedule; master Song record remains unchanged until Save to Library.                                  |
| AT-006  | Scripture reference                                          | Import test Bible JSON; query John 3:16 or equivalent fixture; output includes exact fixture text and configured reference.         |
| AT-007  | Media playback                                               | Play test MP4 H.264/AAC and MP3/WAV in audience output; controls work; unsupported/corrupt file gives actionable error.             |
| AT-008  | External monitor                                             | With two displays, select second display and open audience output fullscreen; control window stays on first display.                |
| AT-009  | Single monitor fallback                                      | With one display, audience preview mode works and does not hide operator controls irrecoverably.                                    |
| AT-010  | Display hotplug                                              | Disconnect output monitor; app logs/reports and provides recovery without crash or database loss.                                   |
| AT-011  | Black/Clear/Logo                                             | Each mode shows correct output and Restore returns to same live slide/background/video state.                                       |
| AT-012  | Keyboard safety                                              | Hotkeys work when focus is outside editor; Ctrl+C in text editor copies text and is not intercepted as Clear.                       |
| AT-013  | Project portability                                          | Pack .abw, move it to clean Windows account/path, import and render same text/media; checksums valid.                               |
| AT-014  | Missing assets                                               | Rename/delete external media; import warns, supports relink, and never crashes.                                                     |
| AT-015  | Crash recovery                                               | Force-terminate after edits; restart restores last autosaved schedule and DB integrity check passes.                                |
| AT-016  | Stage privacy                                                | When stage output exists, presenter notes and private alerts appear on stage but never audience output.                             |
| AT-017  | Performance                                                  | 200 schedule items and 500 songs can be browsed without blocking Go Live; record timings on reference PC.                           |
| AT-018  | Installer clean machine                                      | Install on clean Windows 10/11 x64 profile, launch, create schedule, select monitor, uninstall cleanly.                             |

## 16. Definition of Done untuk AI agent

- Source code lengkap di repository; tidak hanya rencana, screenshot, atau HTML mockup.
- Aplikasi dapat di-build dengan instruksi README yang dapat diulang pada Windows 10/11 x64.
- Semua P0 diimplementasikan pada jalur pengguna nyata dan memiliki unit/integration test yang relevan.
- Database migration, contoh fixture bebas lisensi, dan portable project contoh tersedia.
- Ada UI error states untuk missing media, unsupported codec, monitor unavailable, database error, dan invalid import.
- Tidak ada tombol placeholder, fake player, hard-coded state hanya untuk demo, atau aksi yang selalu sukses tanpa memeriksa hasil.
- Output window diuji dengan dua monitor fisik bila tersedia. Bila tidak tersedia di environment agent, tulis tes manual yang spesifik dan jangan klaim lulus.
- Build log, test log, dan known limitations dituliskan di README/BUILD_REPORT.md.
- Tidak ada data sensitif, API key, sample lirik berhak cipta, atau Bible translation tanpa lisensi di repository.

## 17. Risiko utama dan mitigasi

| Risiko                                                | Dampak                                 | Mitigasi wajib                                                                          |
| ----------------------------------------------------- | -------------------------------------- | --------------------------------------------------------------------------------------- |
| Output multi-monitor gagal karena monitor/DPI berubah | Sangat tinggi: output jemaat terganggu | Monitor enumeration, preview sebelum fullscreen, recovery UI, hardware manual test      |
| Preview/live state bercampur                          | Sangat tinggi: konten salah tampil     | Satu state machine; integration tests; sequence number; strict invariant                |
| Video tidak didukung oleh WebView2/codec              | Tinggi: media gagal saat ibadah        | Format resmi P0 yang sempit; codec test fixture; decoder adapter; pesan error           |
| Satu klik edit merusak master song                    | Tinggi: database lagu berubah          | Schedule snapshot/override; transaksi; tombol Save to Library eksplisit                 |
| Jadwal dipindah tapi asset putus                      | Tinggi: file media hilang              | Portable archive; manifest; hash; path relatif; relink wizard                           |
| Bible/song content melanggar hak cipta                | Tinggi: risiko legal                   | No bundled copyrighted content; metadata lisensi; user import; no scraping              |
| Agent membuat UI banyak tetapi aksi kosong            | Tinggi: tidak bisa dipakai             | Acceptance test berbasis workflow; Definition of Done; no placeholders                  |
| One-shot terlalu luas                                 | Tinggi: kualitas P0 turun              | Prioritas P0; P1/P2 tidak boleh menghambat; build report terbuka tentang yang belum ada |

## 18. Build order yang disarankan (vertical slices)

- Slice 1 — Foundation: Tauri shell, main window, SQLite migration, Settings, resource folder, logger, sample fixture. Build and launch before adding features.
- Slice 2 — Domain core: Song + SongSlide models, song editor/parser, schedule items, autosave, CRUD/search; tests first for segmentation and per-schedule overrides.
- Slice 3 — Presentation engine: Preview/Live state machine, audience window, Go Live, navigation, black/clear/logo; verify with static text before media.
- Slice 4 — Display routing: monitor enumeration, audience monitor selection, fullscreen output, single-monitor fallback, hotplug recovery.
- Slice 5 — Scripture and media: Bible JSON import/reference parser; image/video/audio library and tested playback formats.
- Slice 6 — Portability and resilience: package/unpackage schedule, hashes, missing asset relink, backup/restore, crash recovery.
- Slice 7 — P1 enhancements: stage output, VJ mode, alerts, transitions, audio attached to songs/scriptures.
- Slice 8 — Release: Windows installer, clean-machine smoke test, README, build report, known limitations, and test results.

## 19. Instructions for the AI coding agent (one-shot execution)

Treat this SRS as the source of truth. Implement the application in the supplied repository in this one run. Do not stop after analysis or a project plan. Inspect the existing repository, preserve working code, decide reasonable defaults where details are not specified, and deliver the best tested P0 implementation possible.

- First inspect repository, OS, installed toolchains, and current build state. Report assumptions in BUILD_REPORT.md, then proceed without asking the user questions.
- Use Tauri 2 + Rust + React/TypeScript + SQLite unless the repository already contains a clearly superior working stack. Do not rewrite a working codebase without a concrete reason.
- Implement vertical slices in the order in Section 18. Build and run checks after each slice. Keep the app launchable throughout development.
- Do not generate only mockups. Every visible button, menu, drag action, hotkey, and player control must invoke a real operation or be visibly disabled with an explanation.
- Prioritize P0. P1 should be implemented only after P0 is functional and tested. P2 must not be implemented unless all P0/P1 work is stable and there is time without reducing quality.
- When uncertain about content licenses or unsupported codecs, choose the conservative option: do not bundle the content and show a clear import/playback limitation.
- Create unit, integration, and end-to-end tests for state transitions, song segmentation, schedule persistence, project portability, and keyboard handling. Provide manual hardware test steps for physical multi-monitor behaviour.
- Run formatter, linter, type checks, cargo check/test, frontend tests, and Windows build when toolchain permits. Fix errors rather than suppressing them.
- At completion, state precisely what works, what is partially implemented, what was not implemented, which tests ran, and any hardware validation not possible. Never claim unrun tests passed.

## 20. Glossary

| Term                            | Definisi                                                                        |
| ------------------------------- | ------------------------------------------------------------------------------- |
| Schedule                        | Rundown item yang telah disusun untuk suatu ibadah.                             |
| Resource Library                | Database lagu, Scripture lokal, media, dan background.                          |
| Preview                         | Konten terpilih yang siap dikirim ke output; tidak identik dengan Live.         |
| Live                            | Item/slide yang sekarang ditampilkan pada layar jemaat.                         |
| Audience / Front of House (FOH) | Layar/proyektor yang dilihat jemaat.                                            |
| Stage / Foldback                | Layar monitor untuk worship leader, pemusik, singer, atau pembicara.            |
| VJ Mode                         | Mode mengganti background live dengan cepat tanpa mengganti teks live.          |
| Auto background                 | Item tidak memiliki background spesifik dan memakai global/current background.  |
| Portable project                | File jadwal yang dapat dipindah ke komputer lain beserta asset bila dipaketkan. |
| P0 / P1 / P2                    | Prioritas wajib rilis / prioritas lanjutan / di luar rilis awal.                |

## 21. Sumber dan referensi

Sumber utama yang dipakai untuk menurunkan alur dan fitur EasyWorship 2009. Fitur yang diambil dari manual adalah referensi perilaku, bukan klaim bahwa semua fitur harus identik secara visual atau teknis.

- [R1] EasyWorship 2009 User Manual, Softouch Development, 2009. PDF: https://www.fullcompass.com/common/files/12480-EasyWorshipManual.pdf (173 halaman; mencakup workflow, hotkeys, monitor setup, schedule, songs, scripture, media, backgrounds, VJ, PowerPoint, alerts, profiles, backup).
- [R2] EasyWorship 2009 Quick Start Guide. PDF: https://supportresources.easyworship.com/ew_builds/archive/2009/EasyWorshipQuickStartGuide.pdf (menjelaskan dual-monitor setup dan alur Schedule/Preview/Live).
- [R3] EasyWorship Support, “What Happened With EasyWorship 2009 And Earlier Versions?”, modified 9 March 2021: https://support.easyworship.com/support/solutions/articles/24000036937-what-happened-with-easyworship-2009-and-earlier-versions- (menyatakan versi 2009 dan lebih lama discontinued dan tidak kompatibel dengan Windows 10, PowerPoint baru, SongSelect).
- [R4] Tauri v2 JavaScript API, Window namespace: https://v2.tauri.app/reference/javascript/api/namespacewindow/ ; WebviewWindow namespace: https://v2.tauri.app/reference/javascript/api/namespacewebviewwindow/ (monitor enumeration dan fullscreen monitor APIs).
- [R5] rusqlite documentation: https://docs.rs/rusqlite/latest/rusqlite/ (Rust wrapper untuk SQLite; fitur bundled dapat membantu menghindari ketergantungan library SQLite sistem).
- [R6] Symphonia documentation: https://docs.rs/symphonia/latest/symphonia/ (opsi decoding/demux audio Rust; bukan decoder video).
