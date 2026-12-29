# QA Windows 7 SP1: x86 dan x64

Pisahkan tiga hasil: **build sesuai arsitektur**, **audit statis impor**, dan **uji aplikasi di Windows 7 SP1**. Lulus build atau bisa dibuka di Windows 11 x64 (termasuk x86 lewat WOW64) bukan bukti aplikasi berjalan di Windows 7. Tandai tiap arsitektur **belum terverifikasi di Win7** sampai uji targetnya lulus.

## 1. Audit EXE Release

Audit **EXE aplikasi yang akan dibagikan**, bukan cuma fixture. Untuk DLL bundel, gunakan `-AdditionalBinary` dari paket dengan arsitektur sama.

~~~powershell
pwsh -NoProfile -File .\tools\qa-win7.ps1 -Arch x86 -Exe '.\build\Win32\Release\WorshipDeck.exe'
pwsh -NoProfile -File .\tools\qa-win7.ps1 -Arch x64 -Exe '.\build\x64\Release\WorshipDeck.exe'
~~~

Default tetap `x86` untuk pemanggilan lama. x86 harus PE32/I386 (`0x014C`, `0x010B`); x64 harus PE32+/AMD64 (`0x8664`, `0x020B`). Skrip mencari dumpbin dari PATH atau Visual Studio; alternatifnya, gunakan `-Dumpbin`. Laporan JSON mengikat hasil ke SHA-256, arsitektur yang diminta, dan host audit. Skrip tidak menjalankan aplikasi atau menulis data aplikasi.

- **0:** arsitektur cocok dan tidak ditemukan impor *load-time* yang bermasalah dari daftar audit. Periksa `KnownIssues` untuk impor tertunda.
- **1:** arsitektur tidak cocok atau ditemukan impor *load-time* yang dikenal tidak cocok.
- **2:** input, tool atau pemeriksaan gagal.

`GetSystemTimePreciseAsFileTime` pernah membuat build x86 gagal terbuka di Win7 walaupun PE-nya 32-bit. Macro target OS tidak menjamin impor kompatibel. Panggilan dinamis, ordinal, dan dependensi yang tidak diaudit tetap belum diperiksa. Cek C/C++ runtime, UCRT, dan Media Foundation sesuai versi/edisi dari `RuntimeChecks`; jangan unduh DLL satuan.

## 2. Uji langsung, satu hasil per paket

| Paket | Uji target | Hasil tambahan, bukan pengganti |
|---|---|---|
| x86 | Windows 7 SP1 32-bit | Windows 7 SP1 64-bit via WOW64 |
| x64 | Windows 7 SP1 64-bit | Windows 11 64-bit hanya smoke test modern |

1. Catat edisi OS, SP1, arsitektur OS, driver grafis dan runtime. Siapkan profil QA terpisah atau snapshot VM sah; jangan gunakan library ibadah. Dari paket, gunakan launcher/pintasan yang memisahkan profil. Pastikan folder yang dipakai sesuai paket.
2. Pakai EXE dengan SHA yang sama. Buka aplikasi, buat jadwal sintetis, Preview, tutup, buka ulang, dan periksa jadwal tersimpan. Catat pesan pertama jika gagal.
3. Impor video sintetis H.264/AAC, WAV dan MP3. Uji gambar, durasi/posisi, pause/resume, seek, replay, mute dan suara perangkat QA. Berkas rusak/tak didukung harus ditolak tanpa macet. Catat format yang benar-benar diuji.
4. Coba pemetaan layar hanya di perangkat atau simulasi QA, bukan layar siaran aktif. Catat bila layar kedua/HDMI belum diuji.
5. Pada Windows 7 SP1 edisi N/KN, cek [Media Feature Pack resmi untuk Windows 7 N/KN (KB968211)](https://learn.microsoft.com/en-us/troubleshoot/windows-client/shell-experience/windows-media-feature-pack-for-windows-7) yang sesuai arsitektur OS, bukan arsitektur EXE. Jika audit menunjukkan mfplat.dll dan mfreadwrite.dll sebagai impor load-time, Windows bisa menolak membuka aplikasi sebelum UI muncul bila komponen tersebut hilang. Catat edisi dan komponen yang dipakai, lalu uji ulang startup dan playback. Jangan menggeneralisasi hasil satu edisi atau driver ke seluruh Windows 7.

Format catatan: `SHA | paket | OS, SP dan arsitektur | langkah | hasil | error persis | bukti`.

