# Gerbang final Worship Deck C++

Tahan distribusi sebagai rilis bila bukti belum lengkap. Setiap bukti diikat ke hash
EXE yang sama; jangan gabungkan hasil dari dua revisi berbeda.

| Area | Cek sebelum diserahkan | Bukti |
|---|---|---|
| Operator | Layout terang selaras dengan Rust: merek utuh, Jadwal/Pustaka di kiri, Preview terpisah dari Live, dan Media/Latar mudah dijangkau. Siapkan barang tanpa menyiarkan. Fokus, Tab, klik kanan, mouse, keyboard, dan keadaan kosong jelas. | Screenshot kosong + siap + tampilan Live sintetis, resolusi/DPI tercatat |
| Resize | 100/125/150%, batas minimum, restore/maximize; tidak ada teks, daftar, caption atau tombol terpotong. Kanvas tetap 16:9 proporsional. Skala simulasi bukan setara DPI layar sungguhan. | Geometri otomatis dan screenshot dengan skala aktual yang tersedia |
| Jadwal | Buka histori dan dari Explorer, batal tidak mengubah jadwal, impor EWS campuran, hapus/duplikat/geser, tutup-buka ulang, simpan salinan. Jangan putus tautan isi yang tidak didukung diam-diam. | QA Win32/x64 lewat HWND asli dan database sintetis |
| Siaran | Preview B tidak menggantikan Live A. Black/Clear/Logo/Stop, sebelumnya/berikutnya, dan catatan Panggung tetap privat. Output hanya lewat tujuan yang dipilih; reconnect memerlukan konfirmasi. | Unit state machine + uji fisik pada layar yang bukan proyektor ibadah aktif |
| Media dan kinerja | Periksa gambar, video, audio, file rusak/hilang, mute, codec kosong, berhenti, pergantian cepat, memori dan respons UI. Tidak boleh mengeluarkan suara saat Preview. | Decode senyap fixture; tes speaker terpisah dan operator siap |
| Backup | Pulihkan ke profil baru; aktif dan cadangan asal tidak berubah. Ketahui apa yang tidak dipulihkan dan jangan menimpa folder yang sudah ada. | Hash fixture DB/media dan pengujian ulang data dari profil baru |
| Remote HP | Mati secara bawaan; opt-in ke satu alamat hotspot, QR Monitor berbeda dari kendali, layar proyektor tetap milik operator, sesi berhenti dan QR lama tidak sah. | Tes state/parser, kemudian scan dan uji dengan HP fisik di hotspot QA |
| OS/installer | x86/x64 installer/portable cocok hash, uji Win7 SP1 masing-masing arsitektur, data lama dan instalasi bisa dipulihkan, jangan menyamakan inspeksi import dengan uji Windows 7. | PE/manifest/ZIP + install/launch/rollback pada target |
 
Semua klik yang bisa menyiarkan atau memutar suara harus di lingkungan QA
terisolasi. Desktop terpisah tidak dengan sendirinya mengisolasi perangkat audio.
Catat apa yang belum bisa diuji dan jangan beri label final dengan hasil parsial.
