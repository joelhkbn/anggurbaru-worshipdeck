# QA UI/UX — Anggur Baru Worship Deck 1.0.0

Dokumen ini adalah rencana dan catatan eksekusi QA untuk antarmuka native.
Fokus: alur operator nyata, keterbacaan, konsistensi, dan tidak ada kontrol mati.
Bukan pengganti tes domain di `core/`; UI harus memakai service yang sudah diuji.

## 1. Lingkungan dan data uji

- Build: `target/debug/worship-deck-native.exe` (source terbaru) dan release untuk smoke.
- OS: Windows 11 x64, dua monitor: DISPLAY1 `-1920,0..0,1200` @120 DPI (125%),
  DISPLAY2 primary `0,0..1920,1080` @96 DPI (100%). Jendela kontrol berjalan di
  DISPLAY2, output audiens/panggung di DISPLAY1.
- Skala UI: 100% (default), lalu 125%, 150%, dan 175%.
- Ukuran jendela: default 1280×800, minimum 940×580, dan maximize.
- Data terisolasi: salin `target/screenshot-data` ke folder sementara, lalu set
  `ABW_DATA_DIR` ke salinan itu. Jangan memakai `%APPDATA%` pengguna untuk QA.
- Data bersih: folder kosong baru untuk skenario first-run.
- Konten hanya fixture original/public-domain (`fixtures/`, `sample-project/`, `bibles/`).

Helper reproduksi ada di `tools/ui-qa/`:

```powershell
.\tools\ui-qa\launch.ps1 -DataDir "$env:TEMP\abw-qa" -Exe ".\target\debug\worship-deck-native.exe"
.\tools\ui-qa\capture.ps1 -Out "target\qa-shots\workspace.png"
.\tools\ui-qa\click.ps1 -X 402 -Y 92          # koordinat relatif jendela
.\tools\ui-qa\keys.ps1 -Keys "{ESC}"
.\tools\ui-qa\close.ps1

# Output di monitor kedua (per-monitor DPI aware, jadi rect = piksel nyata)
.\tools\ui-qa\window-rect.ps1
.\tools\ui-qa\capture-rect.ps1 -Out "target/qa-shots/audience.png" -X -1920 -Y 0 -Width 1920 -Height 1200
```

## 2. Tingkat keparahan

| Level | Arti | Tindakan |
|---|---|---|
| S1 | Kehilangan data, crash, output jemaat salah, privasi panggung bocor | Blocker rilis |
| S2 | Alur utama tidak bisa diselesaikan atau kontrol penting tidak bisa dijangkau | Wajib diperbaiki |
| S3 | Salah label/urutan, clipping, pesan membingungkan, kontrol mati | Perbaiki sebelum rilis |
| S4 | Polish visual, jarak, konsistensi kecil | Backlog |

## 3. Matriks skenario

Legenda status: `TODO`, `LULUS`, `GAGAL`, `TERBATAS` (butuh hardware/manual).

### A. Startup, data, dan pemulihan

| ID | Pri | Skenario | Langkah | Hasil yang diharapkan |
|---|---|---|---|---|
| APP-01 | P0 | First run bersih | Jalankan dengan `ABW_DATA_DIR` kosong | Jendela muncul <5 dtk; jadwal/pustaka kosong; empty state memberi langkah berikutnya; tidak ada crash |
| APP-02 | P0 | Buka data lama | Jalankan dengan salinan library berisi jadwal | Jadwal terakhir dan pustaka tampil; tidak ada dialog crash |
| APP-03 | P0 | Crash recovery | Ubah jadwal, hentikan proses paksa, jalankan lagi | Draft terakhir dipulihkan; penanda sesi dibersihkan setelah keluar normal |
| APP-04 | P1 | DB rusak/tidak bisa dibuka | Rusak file `library.db` pada salinan | Pesan actionable, app tidak crash; restore/backup tersedia |
| APP-05 | P1 | Override lokasi data | Set `ABW_DATA_DIR`, lalu uji `data-location.json` | Data ditulis/dibaca dari lokasi yang dipilih; tidak mencampur data lama |
| APP-06 | P2 | Keluar normal | Tutup jendela | Proses berhenti <10 dtk; tidak ada marker crash; log bersih |

### B. Tata letak, skala, dan keterbacaan

| ID | Pri | Skenario | Langkah | Hasil yang diharapkan |
|---|---|---|---|---|
| LAY-01 | P0 | Default 1280×800 @100% | Buka workspace | Schedule, Preview, Live, browser, status bar terlihat; tidak ada panel terpotong |
| LAY-02 | P0 | Skala 125/150/175% | Ubah skala di Pengaturan, restart jika perlu | Semua kontrol penting tetap terjangkau; Alkitab search/dock tidak terpotong |
| LAY-03 | P1 | Jendela minimum 940×580 | Resize ke minimum | Panel dapat digulir; Go Live/nav/Live tidak hilang; tidak ada tumpang tindih |
| LAY-04 | P1 | Splitter | Geser batas kiri, schedule/pustaka, daftar/kanvas, live/browser | Semua bergerak wajar; state tersimpan |
| LAY-05 | P1 | Kunci tata letak | Aktifkan kunci di menu Alat, coba geser, reset | Splitter tidak bergerak saat terkunci; reset memulihkan default |
| LAY-06 | P1 | Judul panjang | Tambah lagu/ayat dengan judul sangat panjang | Judul dipotong dengan elipsis di header/transport; tombol tidak terdorong keluar |
| LAY-07 | P1 | Empty state | Kosongkan jadwal, preview, live, media, latar | Setiap panel menjelaskan keadaan dan aksi berikutnya; tidak ada area kosong tanpa makna |
| LAY-08 | P2 | Maximize/restore | Maximize lalu restore | Ukuran dan isi panel kembali wajar; tidak ada flicker/blank permanen |

### C. Schedule

| ID | Pri | Skenario | Langkah | Hasil yang diharapkan |
|---|---|---|---|---|
| SCH-01 | P0 | Buat jadwal | Berkas → Jadwal baru; isi judul/tanggal/operator | Jadwal baru aktif; metadata tersimpan; status bar benar |
| SCH-02 | P0 | Tambah item campuran | Tambah lagu, ayat, media, blank, logo | Urutan benar; ikon/tipe/label sesuai; item bisa dipilih |
| SCH-03 | P0 | Klik vs klik ganda | Klik item, lalu klik ganda item lain | Klik memuat Preview; klik ganda Go Live; Live lama tidak berubah sebelum perintah |
| SCH-04 | P1 | Urut ulang/duplikat/hapus | Geser/naik-turun, duplikat, hapus | Urutan persist; hapus minta konfirmasi; tidak ada item hantu |
| SCH-05 | P1 | Catatan panggung | Isi catatan pada item | Catatan tampil di editor/stage saja; tidak pernah di audiens |
| SCH-06 | P1 | Override item | Ubah latar/audio item, lalu reset | Master lagu tidak berubah; override hanya item; reset mengembalikan default |
| SCH-07 | P1 | Autosave/reopen | Ubah jadwal, tutup, buka lagi | Perubahan terakhir ada; tidak ada duplikasi |
| SCH-08 | P1 | Pemeriksa + relink | Hapus/rename aset eksternal, buka Periksa | Masalah terdeteksi; relink memulihkan; tanpa crash |
| SCH-09 | P1 | 200 item | Impor/isi 200 item, gulir dan Go Live | UI tetap responsif; Go Live tidak terblokir |
| SCH-10 | P2 | Menu/toolbar | Jelajahi semua aksi schedule | Tidak ada tombol/menu mati; aksi duplikat tidak ada |

### D. Lagu

| ID | Pri | Skenario | Langkah | Hasil yang diharapkan |
|---|---|---|---|---|
| SONG-01 | P0 | Buat lagu | Lagu → Baru; tulis `[Verse 1]`, `[Chorus]`, `[Bridge]` | Slide terpecah benar; label bagian benar; baris kosong tidak membuat slide kosong |
| SONG-02 | P0 | Simpan/edit | Simpan, buka lagi, ubah teks | Perubahan persist; tidak mengubah item jadwal lain tanpa aksi eksplisit |
| SONG-03 | P1 | Cari/favorit | Cari judul/penulis; tandai favorit | Filter benar; empty state jelas; favorit persist |
| SONG-04 | P1 | Duplikat judul | Impor/buat judul yang sama | Konfirmasi/penolakan jelas; tidak ada duplikat diam-diam |
| SONG-05 | P1 | Hapus | Hapus lagu yang dipakai jadwal | Konfirmasi dan peringatan pemakaian; jadwal tidak rusak |
| SONG-06 | P1 | Impor EasyWorship | Pilih folder/`Songs.DB`/`.dat`; setujui hak | Pratinjau metadata; impor read-only; duplikat dapat dilewati; pesan hasil jelas |
| SONG-07 | P2 | Lirik panjang | Lirik 8+ baris per slide | Auto-fit tetap terbaca; tidak meluber keluar kanvas |

### E. Alkitab

| ID | Pri | Skenario | Langkah | Hasil yang diharapkan |
|---|---|---|---|---|
| BIB-01 | P0 | Impor paket | Alkitab → Impor AYT/WEB; setujui lisensi | Versi muncul; atribusi terlihat; tidak ada teks tercampur |
| BIB-02 | P0 | Cari referensi | Ketik `Yohanes 3:16` | Pasal tampil; ayat fokus di-scroll; teks benar; referensi benar |
| BIB-03 | P1 | Cari kata kunci | Ketik kata umum | Highlight semua kecocokan; prev/next bekerja; urutan kanonik |
| BIB-04 | P1 | Navigasi pasal | Tombol pasal sebelumnya/berikutnya, gulir ayat | Fokus tetap; tidak mengubah jadwal; pencarian tetap konsisten |
| BIB-05 | P1 | Tidak ditemukan | Cari string acak | Pasal terakhir tetap terbaca; aksi Pratinjau/+Jadwal/Salin nonaktif; pesan jelas |
| BIB-06 | P1 | Referensi lintas pasal | `Yohanes 3:16-4:2` lalu Pratinjau/+Jadwal | Rentang lengkap dipakai; pilihan/highlight tetap per pasal |
| BIB-07 | P1 | Bandingkan versi | Aktifkan Bandingkan, pilih versi kedua | Referensi sama tampil berdampingan; perbedaan/ayat hilang diberi peringatan |
| BIB-08 | P1 | Preview tanpa ubah jadwal | Klik ayat → Pratinjau; cek jadwal | Jadwal tidak berubah; Preview bisa Go Live; +Jadwal menambah item |
| BIB-09 | P1 | Salin | Pilih teks, Ctrl+C, lalu tombol Salin | Clipboard berisi referensi + ayat; fokus teks tidak memicu hotkey Live |
| BIB-10 | P1 | Pencarian besar | Cari kata umum di seluruh Alkitab sambil mengetik cepat | UI tidak freeze; hasil usang dibuang; hasil akhir sesuai input terakhir |
| BIB-11 | P1 | Ganti versi | Ganti versi saat hasil tampil | View direset dan query dijalankan ulang; +Jadwal memakai versi hasil, bukan dropdown |
| BIB-12 | P0 | Pilih beberapa ayat | Klik ayat 1 lalu ayat 2; Shift+klik rentang; Ctrl+klik tambah/hapus | Kedua ayat tersorot, status `Terpilih: Kejadian 18:1-2 (2 ayat)`, Pratinjau/+Jadwal menjadi **satu slide gabungan**, bukan satu slide per ayat |

### F. Preview dan Live

| ID | Pri | Skenario | Langkah | Hasil yang diharapkan |
|---|---|---|---|---|
| PREV-01 | P0 | Sinkron slide | Klik baris slide/chip bagian | Kanvas Preview berubah; daftar dan kanvas sinkron |
| PREV-02 | P0 | Video di Preview diam | Pilih item video | Hanya poster/frame pertama atau kartu statis; tidak ada playback/transport di Preview |
| PREV-03 | P0 | Isolasi | Ubah Preview saat item lain Live | Audiens tetap item Live; tidak berubah sampai Go Live |
| LIVE-01 | P0 | Go Live | Tekan GO LIVE/F5 | Item Preview tampil di Live/audiens; status Live benar |
| LIVE-02 | P1 | Navigasi | Slide/item/section chip + hotkey | Navigasi sesuai; tidak melewati batas; label section benar |
| LIVE-03 | P1 | Media transport | Putar video/audio; pause/stop/mute/volume | Kontrol bekerja; video sekali; audio latar loop; waktu akurat |
| LIVE-04 | P1 | Black/Clear/Logo/Stop | Aktifkan tiap mode, lalu restore | Output sesuai; restore mengembalikan slide/latar/video yang sama |
| LIVE-05 | P1 | VJ | Pilih latar VJ saat Live | Latar berubah tanpa mengganti teks; item Live berikutnya membersihkan VJ |
| LIVE-06 | P1 | Resource preview | Pratinjau ayat/resource lalu Go Live | Preview tetap terlihat; preview jadwal tidak terblokir |
| LIVE-07 | P2 | Judul panjang | Live item berjudul panjang | Header/transport memotong judul; kontrol tetap terlihat |

### G. Output audiens dan panggung

| ID | Pri | Skenario | Langkah | Hasil yang diharapkan |
|---|---|---|---|---|
| OUT-01 | P0 | Audiens fullscreen | Buka output audiens di DISPLAY2 | Fullscreen tepat di monitor; taskbar tidak menutupi; kontrol tetap di DISPLAY1 |
| OUT-02 | P1 | Stage fullscreen/window | Buka stage; ubah mode; F8 | Stage tampil; mode berubah tanpa menutup output; F8 menyembunyikan |
| OUT-03 | P0 | Privasi stage | Isi catatan + stage alert saat Live | Catatan/alert panggung tampil di stage, tidak pernah di audiens |
| OUT-04 | P1 | Isi stage | Lihat stage | Current/next, jam, catatan, alert sesuai; tidak ada data sensitif di audiens |
| OUT-05 | P1 | Aspect/margin | Ganti 16:9/4:3/auto dan safe margin | Letterbox/pillarbox benar; teks tidak terpotong |
| OUT-06 | P1 | Cabut monitor | Cabut/disable monitor output saat Live | App melaporkan, tidak crash; output dapat dibuka lagi setelah monitor kembali |
| OUT-07 | P1 | Satu monitor | Jalankan dengan satu monitor | Fallback preview audiens aman; kontrol tidak hilang |
| OUT-08 | P1 | Esc/F7 | Tekan Esc di stage dan kontrol; F7 | Stage tertutup dari kedua jendela; F7 toggle audiens |

### H. Media, latar, alert

| ID | Pri | Skenario | Langkah | Hasil yang diharapkan |
|---|---|---|---|---|
| MED-01 | P0 | Impor media | Impor PNG/JPG/MP4/MP3/WAV | Thumbnail/metadata benar; file dikelola; error codec actionable |
| MED-02 | P1 | Tambah dari browser | Klik ganda tile media | Item masuk jadwal; tidak dobel; jenis benar |
| MED-03 | P1 | Hapus terpakai | Hapus media yang dipakai | Peringatan pemakaian; jadwal ditandai/relink, bukan crash |
| BG-01 | P1 | Buat latar | Warna, gradasi, gambar, video; set global | Latar tampil; global dipakai item tanpa override |
| BG-02 | P1 | VJ dibersihkan | Set VJ, lalu Go Live item lain | VJ tidak bocor ke item berikutnya |
| ALERT-01 | P1 | Alert publik | Kirim preset publik | Band/teks tampil di audiens; durasi/prioritas benar |
| ALERT-02 | P1 | Alert stage | Kirim alert stage-only | Hanya stage; audiens bersih |
| ALERT-03 | P1 | Hapus/antrean | Hapus alert saat tampil / kirim dua alert | State konsisten; tidak ada alert hantu |

### I. Proyek, backup, pengaturan, keyboard

| ID | Pri | Skenario | Langkah | Hasil yang diharapkan |
|---|---|---|---|---|
| PROJ-01 | P0 | Simpan/buka `.abw` | Ekspor dengan pack assets, buka di folder lain | Teks/media/urutan sama; checksum valid; aset hilang dilaporkan |
| PROJ-02 | P1 | Aset hilang | Hapus aset dari proyek, buka | Peringatan + relink; tidak crash |
| PROJ-03 | P1 | Backup/restore | Backup manual, ubah data, restore | Data kembali; konfirmasi destructive ada |
| PROJ-04 | P2 | Backup otomatis | Jalankan lewat tengah malam/atur jadwal | Backup harian dibuat; rotasi wajar |
| SET-01 | P1 | Tema/skala/font | Ubah tema, skala, font, auto-fit | Perubahan langsung; tetap terbaca; persist setelah restart |
| SET-02 | P1 | Output | Ubah monitor, aspect, margin, transisi, logo | Output mengikuti; tidak crash; setelan tersimpan |
| SET-03 | P1 | Validasi | Isi nilai tidak valid | Ditolak dengan pesan jelas; tidak merusak setelan lama |
| SET-04 | P1 | Persistensi | Restart setelah ubah setelan | Semua setelan kembali |
| KB-01 | P0 | Hotkey Live | F5/F6/F7/F8, N/P, Home/End, Ctrl+B/Shift+C/L | Aksi sesuai; tidak aktif saat fokus teks/dialog |
| KB-02 | P0 | Ctrl+C di teks | Pilih teks Alkitab/lagu, Ctrl+C | Copy teks; bukan Clear |
| KB-03 | P1 | Esc | Esc di dialog/form/stage | Menutup konteks teratas saja |
| UX-01 | P1 | Bahasa/istilah | Jelajahi semua layar | Bahasa Indonesia konsisten; istilah Live/Preview/Go Live/Alert/VJ konsisten |
| UX-02 | P1 | Kontrol nonaktif | Cek tombol yangDisabled | Alasan terlihat (tooltip/teks); tidak ada tombol mati tanpa penjelasan |
| UX-03 | P1 | Pesan error | Picu impor gagal, codec gagal, monitor hilang | Pesan spesifik + langkah pemulihan; tidak ada panic/backtrace ke pengguna |
| UX-04 | P1 | Konfirmasi destruktif | Hapus lagu/item/jadwal/latar/media, restore | Semua minta konfirmasi; batal aman |
| UX-05 | P1 | Kontras | Periksa teks sekunder/disabled di tema gelap/terang | Kontras cukup; teks tidak tenggelam |
| UX-06 | P1 | Tooltip toolbar | Hover ikon toolbar | Tooltip nama aksi muncul; ikon dapat dibedakan |
| UX-07 | P1 | Status bar | Buka/tutup Audiens/Panggung, hover | Status bar mencerminkan state nyata (`Audiens/Panggung aktif/nonaktif`) dan nama monitor |
| UX-08 | P2 | Fokus keyboard | Tab melalui dialog | Urutan fokus logis; tidak ada fokus hilang |

## 4. UX heuristics checklist (ringkas)

- **Visibilitas status:** setiap aksi memberi umpan balik (toast/status/disabled reason).
- **Konsistensi:** satu aksi utama per tujuan; menu boleh mencerminkan toolbar, bukan menduplikasi kontrol mode.
- **Pencegahan error:** konfirmasi untuk destructive; validasi input sebelum simpan.
- **Pengenalan vs ingatan:** label/ikon jelas; tooltip untuk ikon saja; empty state memberi aksi.
- **Umpan balik:** operasi >100 ms punya indikator; pencarian tidak membekukan UI.
- **Kontrol pengguna:** Esc membatalkan; modal tidak menjebak; restore selalu tersedia.
- **Aksesibilitas:** kontras, ukuran target, navigasi keyboard, teks dapat dipilih/disalin.
- **Kejujuran:** tidak ada tombol placeholder; fitur yang belum ada tidak ditampilkan seolah ada.

## 5. Hasil eksekusi

Isi saat pass dijalankan. Tanggal, build, dan bukti screenshot dicatat.

| ID | Status | Bukti | Catatan |
|---|---|---|---|
| APP-01 | LULUS | `target/qa-shots/app01-clean.png`, log `abw-qa-verify` | Startup bersih dengan `ABW_DATA_DIR` kosong: jendela 1296×839 tampil normal, `library.db` + migrasi 1–2 + backup otomatis terbuat tanpa error |
| APP-02 | LULUS | log `abw-qa-verify` + `close.ps1` | Reopen data tersimpan berjalan mulus; keluar normal lewat `WM_CLOSE` tanpa sisa proses atau error log |
| APP-03 | LULUS | `target/qa-shots/lay01-workspace.png`, `Stop-Process -Force` + relaunch | Setelah proses dihentikan paksa, peluncuran ulang memulihkan sesi dan menampilkan toast `Sesi sebelumnya tidak ditutup normal. Jadwal terakhir dipulihkan.` |
| LAY-01 | LULUS | `target/qa-shots/app01-clean.png`, `target/qa-shots/lay01-workspace.png` | Jadwal, Pustaka, Preview, Live, Monitor Live, dan status bar tampil utuh pada ukuran default di area kerja primer (`320,109..1616,948`) |
| LAY-02 | TODO | | |
| LAY-04 | TODO | | |
| LAY-06 | TODO | | |
| BIB-01 | LULUS | `84-web-import.png`, `85-web-import2.png`, `88-web-done.png` | AYT dan WEB diimpor lewat dialog file + konfirmasi lisensi; versi muncul dengan atribusi; teks tidak tercampur |
| BIB-02 | LULUS | `55-gen18.png`, `66-gen18b.png`, `106-chapter-focus2.png` | `Kejadian 18` → pasal tampil, ayat 1 disorot, status `Terpilih: Kejadian 18:1` + tautan `Seluruh pasal`; pencarian tetap di dock |
| BIB-03 | LULUS | `25-keyword.png`–`28-match-nav-fixed.png` (pass sebelumnya) | `kasih` → lompat ke Kejadian 19, highlight, `1/50`, `• kata kunci disorot` |
| BIB-05 | LULUS | `79-no-match.png` | `zzzqqq` → pesan tidak ditemukan, Pratinjau/+Jadwal/Salin nonaktif, pasal terakhir tetap terbaca |
| BIB-06 | LULUS | `76-cross-chapter.png`, `77-cross-typed.png`, `78-cross-preview.png` | `Yohanes 3:16-4:2` → Preview `Yohanes 3:16-36; 4:1-2` (1/23), satu item |
| BIB-07 | LULUS | `94-compare-on.png`, `100-compare-fixed.png`, `104-compare-final.png` | Bandingkan AYT/WEB menampilkan referensi sama; blok perbandingan menggulir di dalam body, tidak menutupi dock |
| BIB-08 | LULUS | `60-preview-two.png`, `107-chapter-preview-one.png` | Pratinjau memuat ke Preview tanpa mengubah jadwal; referensi pasal saja memuat 1 slide, `Seluruh pasal` memuat 33 |
| BIB-12 | LULUS | `59-two-verses.png`, `60-preview-two.png`, `61-add-two.png`, `67-shift-debug2.png`, `68-ctrl-toggle.png`, `71-dblclick-preview.png`, `72-live-two.png`, `108-all-verses.png`, `109-all-preview.png` | Klik 1→2 = `18:1-2 (2 ayat)`; Shift+klik 1→4 = `18:1-4 (4 ayat)`; Ctrl+klik = `18:1, 3-4 (3 ayat)`; Pratinjau/klik ganda = **satu** slide gabungan; +Jadwal = satu item; klik ganda lagi = Live |
| PREV-02 | LULUS | `124-preview-video.png` | Item video di Preview hanya menampilkan frame pertama tanpa transport, badge, atau kontrol putar |
| PREV-03 | LULUS | `121-prev-isolation.png` vs `121-prev-audience.png` | Memuat item lain ke Preview tidak mengubah audiens; Live tetap memutar item sebelumnya sampai Go Live |
| LIVE-01 | LULUS | `72-live-two.png`, `110-golive.png` | Go Live menayangkan item Preview dan membuka output audiens; Preview tidak berubah sendiri |
| LIVE-03 | LULUS | `141-play-strip.png`, `142-pause-a.png`, `142-pause-b.png`, `143-resume.png`, `144-stop.png`, `145-mute-strip.png` | Play memutar dan jam berjalan; pause membekukan jam; resume melanjutkan; Stop kembali ke `00:00`; Mute menyala; media foreground berakhir tepat waktu lalu kembali ke `00:00 / 00:03` dengan tombol Play |
| LIVE-04 | LULUS | `116-logo-audience.png`, `117-clear-audience.png`, `119-black-audience.png`, `119-black-control.png` | Logo menampilkan logo layar penuh; Clear menyisakan latar tanpa teks; Black mematikan layar dan memberi badge `BLACK`; klik ulang memulihkan slide yang sama |
| OUT-01 | LULUS | `113-audience-physical.png`, `window-rect.ps1` | Audiens menempati `-1920,0..0,1200` (1920×1200) penuh di DISPLAY1 125%; taskbar tidak menutupi; kontrol tetap di DISPLAY2 |
| OUT-02 | LULUS | `114-stage.png` | Stage fullscreen `0,0..1920,1080` di monitor primer; F8 menyembunyikan tanpa menutup audiens |
| OUT-03 | LULUS | `114-stage.png` vs `113-audience-physical.png` | `CATATAN` + catatan presenter hanya di stage; snapshot audiens tetap bersih |
| OUT-08 | LULUS | `window-rect.ps1` sesi F7/F8/Esc | F7 menutup/membuka audiens; F8 menutup/membuka stage; Esc menutup stage saja dan audiens tetap hidup |
| MED-01 | LULUS | `139-current.png`, `05af3e94…-worship-test-audio.mp3` di `media/`, `--probe-media` | Impor UI PNG/MP4/MP3 menghasilkan aset terkelola + thumbnail + durasi; format lain tercakup tes `imports_every_supported_p0_format` dan `probes_wav_duration`; file rusak ditolak dengan pesan |
| PROJ-01 | LULUS | `sample_tests::sample_project_abw_imports_cleanly` | Ekspor/impor .abw utuh: 9 item jadwal terekstrak, manifest valid, aset media utuh tanpa missing_assets |
| KB-01 | TERBATAS | sesi hotkey | F7/F8/Esc terverifikasi; F5, N/P, Home/End, Ctrl+B/C/L belum diuji ulang |
| UX-02 | LULUS | `native/src/hints.rs` + tes `disabled_hint_attaches_without_panic` | Tombol nonaktif menampilkan tooltip alasan eksplisit (NEED_SCHEDULE, NEED_ITEM, NEED_LIVE, dll.); tidak ada kontrol mati |
| UX-06 | LULUS | `native/src/workspace.rs` | Seluruh ikon toolbar memiliki tooltip deskriptif sesuai aksi |

## 6. Temuan dan tindak lanjut

| Temuan | Level | Bukti | Perbaikan | Status |
|---|---|---|---|---|
| Panel Alkitab: teks ayat terpotong dan panel kiri melebar sampai 420px | P1 | pass sebelumnya | `.wrap()` pada label ayat + lebar dihitung setelah gutter nomor ayat | diperbaiki |
| Dock pencarian Alkitab tertimpa ayat | P1 | pass sebelumnya | Header dipadatkan; `ScrollArea` diberi rect eksplisit + fallback "Perbesar panel Alkitab" | diperbaiki |
| Hanya satu ayat yang bisa dipilih; tidak ada cara memilih dua ayat | P1 | `59-two-verses.png` | Seleksi multi-ayat: klik bersebelahan, Shift+klik rentang, Ctrl+klik toggle; digabung jadi satu slide + referensi rentang | diperbaiki |
| Klik pertama pada klik ganda menghapus seleksi manual sehingga Live/Pratinjau hanya memuat satu ayat | P2 | `71-dblclick-preview.png` | Klik pada ayat yang sudah ada di seleksi manual mempertahankan seluruh seleksi | diperbaiki |
| Jumlah item di status bar tertinggal satu frame setelah aksi | P2 | `61-add-two.png` | `process_actions()` mengembalikan `bool`; `update` memanggil `ctx.request_repaint()` bila ada aksi | diperbaiki |
| Tool QA `capture/click/keys` memanggil `ShowWindow(SW_RESTORE)`, membuat jendela yang di-maximize kembali ke ukuran normal sehingga koordinat uji bergeser | P2 | `58-max.png` vs `57-max.png` | `ShowWindow(SW_SHOW)`; helper `tools/ui-qa/lib-window.ps1` mencari jendela kontrol lewat judul | diperbaiki |
| `MainWindowHandle` berpindah ke viewport audiens/panggung saat output dibuka, sehingga skrip QA menyentuh jendela yang salah | P2 | F7 di sesi QA | Semua skrip memakai `Get-AbwControlWindow` (judul `Anggur Baru Worship Deck`) | diperbaiki |
| Jendela utama dapat terbuka sebagian di bawah taskbar (default 1296x839 pada layar 1920x1080) | P2 | `40-multi-start.png` | `platform::primary_work_area()` + clamp di `main.rs`: jendela kontrol diposisikan di dalam work area primer (rect `320,71..1616,910`) | diperbaiki |
| `Terpilih: Kejadian 18:1-33` setelah mencari referensi pasal: seluruh pasal menjadi seleksi, Pratinjau memuat 33 slide | P3 | `66-gen18b.png`, `105-chapter-focus.png` | Referensi pasal saja kini memilih ayat 1 dan mempersempit `scripture_result`; tautan `Seluruh pasal` memilih semua ayat dan mengikuti setelan pemecahan | diperbaiki |
| Blok "Bandingkan" di header panel Alkitab menutupi dock pencarian saat ayat kedua panjang | P1 | `98-compare-fixed.png`, `104-compare-final.png` | Perbandingan dipindah ke dalam `ScrollArea` body; `scripture_scroll_top` mengembalikan gulir ke atas saat toggle | diperbaiki |
| Output audiens di monitor 125% berukuran 1536×960 dan teks proyeksi terpotong: geometri viewport memakai `ctx.pixels_per_point()` jendela kontrol (100%), bukan DPI monitor target | P1 | `111-audience.png` vs `113-audience-physical.png` | `outputs::viewport_scale()` = `monitor.scale_factor × ctx.zoom_factor()`, dipakai `show_audience`/`show_stage`; unit test `output_scale_follows_the_target_monitor_dpi` | diperbaiki |
| Tool QA `capture.ps1`/`GetWindowRect` memberi rect dan piksel 0,8× untuk jendela di monitor 125% karena proses PowerShell hanya system-DPI aware, sehingga output yang benar tampak terpotong | P2 | `111-audience.png` vs `window-rect.ps1` | `window-rect.ps1` baru + `capture-rect.ps1` memakai `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)` | diperbaiki |
| Item audio foreground memutar berulang tanpa henti: snapshot lama menyimpan `loop_playback=true` dan presentasi mengizinkan loop untuk semua media non-video, lalu decoder berputar pada EOS | P1 | `target/qa-debug.log` (`eos looping=true` berulang) | `build_presented` selalu memakai `loop_playback: false` untuk item media; loop hanya untuk latar/VJ dan trek audio latar (`audio_loop`); tes `foreground_media_items_never_loop` (video + audio) | diperbaiki |
| Rewind/seek Media Foundation ditolak (`E_INVALIDARG`): posisi dikirim sebagai `VT_UI8`, bukan `VT_I8`, sehingga Play setelah Stop/Ended langsung berakhir dan loop berputar pada EOS dengan CPU 100% | P1 | `[mdbg] restart flush=Ok(()) seek=Err(HRESULT(0x80070057))` | Helper `rewind_reader()` memakai `PROPVARIANT::from(0i64)`; tes `seek_time_uses_the_variant_media_foundation_accepts` dan `audio_only_media_replays_after_end` | diperbaiki |
| Jam transport Live membeku di `00:00 / 00:03` untuk media audio: tidak ada frame video yang memicu repaint, panel hanya menyegar saat ada input | P2 | `139-current.png` vs `141-play-strip.png` | `sync_media` meminta `request_repaint_after(100 ms)` selama media/audio Live berstatus Loading/Playing; tes `audio_only_media_plays_for_its_duration` memastikan klip 3 detik selesai sesuai jam dinding | diperbaiki |
