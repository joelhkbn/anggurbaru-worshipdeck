# Paritas dan gerbang uji Worship Deck C++ v2

Pembanding: fitur yang didokumentasikan untuk Rust v1.3, snapshot e49cbc2. Matriks ini bukan laporan rilis. "Ada modul" berarti belum terbukti dari jendela operator. Perbarui status setelah build dan cek log pada revisi yang sama.

| Kelompok | Yang perlu sama dari Rust v1.3 | Keadaan saat pemeriksaan source C++ |
| --- | --- | --- |
| Operator dan mesin | Preview independen, Go Live/F5, Stop/F6, maju/mundur slide dan item, Black, Clear, Logo, VJ, pintasan yang tidak mengambil input editor | Mesin dan kontrol operator sudah terhubung di source; F5/F7/F8 terpasang. Uji alur PC fisik dan pastikan Stop tersedia dari keyboard, tidak hanya tombol. |
| Audiens dan Panggung | Tujuan eksplisit terpisah, jangan bocorkan catatan Panggung, pulih hanya setelah konfirmasi, navigasi Live dan Stop tetap bisa dipakai | Source menahan koneksi setelah perubahan topologi, termasuk hilang-kembali cepat, dan hanya merender catatan pada jalur Panggung. Masih perlu tes proyektor, dua layar berubah bersamaan, dan pindah jendela operator. |
| Pustaka Lagu / Alkitab | Tambah/edit lirik, pilihan bagian, metadata/CCLI dan favorit; AYT/WEB + atribusi, referensi/kata kunci, multiseleksi, salin dan perbandingan | Ada SQLite, tambah lagu dan cari/impor Alkitab JSON. Akses UI, editor lengkap, perbandingan, multiseleksi dan format lain belum terbukti. |
| Media / Latar | Impor gambar/audio/video; Preview diam, Live putar sekali, latar loop tanpa audio, transport, volume, rasio dan transisi | Ada pemain MF/WIC, alur player Preview/Live, API impor dan fixture. Verifikasi decoder, suara aktual, stop/seek/loop dan clipboard media pada target; tes satu frame tidak membuktikan seluruh codec. |
| Jadwal dan pemulihan | Jadwal terurut, edit/duplikat, simpan salinan, Periksa Jadwal tanpa mengubah Live, relink, .abw/.abbackup, backup, pemulihan | Penyimpanan snapshot dasar tersedia; diagnostik, pemulihan, relink dan format portabel belum terbukti. |
| Impor EasyWorship | Pustaka 2009, jadwal .ews baca-saja dengan laporan item rusak/tipe tak didukung, .ewb dengan lisensi | Belum ditemukan modul C++ yang mengerjakan impor tersebut. |
| Tim pelayanan | Remote HP hotspot opt-in dengan mode Monitor dan kendali terbatas; alert dan catatan Panggung | Belum ditemukan server / alur QR; kebocoran catatan dan alert Panggung perlu tes UI. |
| Packaging / performa | Offline, portable dan installer, panduan, palet tema, rusak-tidak-menghapus, pelacakan hasil pengujian | Target GUI dan --self-test terpasang di CMake, skrip installer/QA tersedia. Self-test saat ini memeriksa mesin tanpa membuka pustaka; itu bukan uji startup jendela. Belum ada hasil runtime Win7. |

## Urutan pengujian

1. Pastikan ada target aplikasi GUI dan smoke --self-test keluar 0 tanpa perangkat/user data. Uji pustaka kosong lalu salinan fixture; tutup dan buka ulang. Hash database/settings Rust sebelum/sesudah (tidak dibuka oleh aplikasi uji), cek x86/x64/C++ bisa dipisahkan, dan kegagalan simpan batal tanpa menimpa data pengguna.
2. Uji dari jendela operator: cari lagu/ayat, Preview A → Go Live A → Preview B (Live A tetap), navigasi, Stop, tampilan Panggung tidak masuk Audiens, pilih rute eksplisit. Putus/sambung layar dalam dan di luar interval polling; Audiens tetap tertahan sampai pilih dan konfirmasi ulang. Jangan uji pada proyektor ibadah aktif.
3. Dengan fixture berizin: PNG/JPEG/BMP, H.264/AAC MP4, MP3/WAV; file hilang/rusak/tak didukung; Preview tanpa suara, Live dengan audio, Black/Logo/Stop melepas atau menjeda sesuai spesifikasi, pergantian cepat dan tes sesi panjang. Ukur suara sungguhan terpisah dari apakah decoder sampai pada frame pertama.
4. Build/CTest per arsitektur, audit PE/import paket final, smoke Windows 11 development host, lalu ulangi di **Windows 7 SP1 32-bit** (dan Win7 SP1 x64 sesuai target paket). Jika hanya Windows 11/WoW64 yang sudah jalan, tulis "Win7 belum diuji". Uji instalasi dan uninstall hanya di sandbox / VM; jangan menghapus pustaka.
5. Paritas baru dinyatakan setelah setiap baris berstatus teruji atau ada batasan yang disebut terang; build lulus tidak membuktikan fitur yang belum ditulis.

## Build/CTest tanpa menulis ke folder proyek

Set variabel Src ke snapshot sumber C++ yang disetujui. Gunakan CMake/CTest dari instalasi VS Build Tools yang sama. Pindah ke folder sementara per putaran; jangan jalankan launcher biasa pada profil produksi. CTest menangkap exit code; smoke harus mengikat executable yang baru dibangun dan menjalankan cabang self-test yang memakai SQLite in-memory atau sandbox; cabang self-test saat ini memang tidak membuka database.

    $sandbox = Join-Path ([IO.Path]::GetTempPath()) ('abw-cpp-qa-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $sandbox | Out-Null
    foreach ($arch in 'Win32','x64') {
      $build = Join-Path $sandbox $arch
      & $Cmake -S $Src -B $build -G 'Visual Studio 17 2022' -A $arch
      if ($LASTEXITCODE) { throw "Configure $arch failed" }
      & $Cmake --build $build --config Release --parallel 2
      if ($LASTEXITCODE) { throw "Build $arch failed" }
      & $Ctest --test-dir $build -C Release --output-on-failure
      if ($LASTEXITCODE) { throw "CTest $arch failed" }
    }

Untuk QA pengganti aplikasi, pakai profil baru (APPDATA, LOCALAPPDATA, TEMP dan pengaturan lokasi data pada environment child process). Baca dulu implementasi C++ untuk memastikan variabel yang benar-benar dipakai. Jangan menyimpulkan isolasi lewat nama folder saja.
