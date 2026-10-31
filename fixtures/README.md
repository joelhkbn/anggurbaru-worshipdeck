# Test media fixtures

Semua file media di folder ini adalah **konten original yang dibuat khusus untuk pengujian proyek**, bukan media atau karya berhak cipta pihak lain.

| File | Isi | Dibuat dengan |
| --- | --- | --- |
| `worship-test-image.png` | Gradient dan bentuk geometris original 1280×720 | Generator fixture Rust `image` (arsip source lama: `archive/worship-deck-legacy-tauri-web-2026-10-30.tar.gz`) |
| `worship-test-image.jpg` | Versi JPEG dari gambar yang sama | Rust `image` |
| `worship-test-image.webp` | Versi WebP | Rust `image` |
| `worship-test-image.bmp` | Versi BMP | Rust `image` |
| `worship-test-thumb.png` | Thumbnail 640×360 | Rust `image` |
| `worship-test-audio.wav` | Nada sine 440 Hz, 3 detik, 44.1 kHz stereo | `gen_fixtures.rs` |
| `worship-test-audio.mp3` | Nada sine 523 Hz, 3 detik, 128 kbps | FFmpeg lavfi |
| `worship-test-video.mp4` | Test pattern original 640×360, H.264 + AAC, 12 detik | FFmpeg lavfi `testsrc2` + `sine` |

## FFmpeg

FFmpeg **tidak** dibundel atau didistribusikan bersama aplikasi/installer. FFmpeg 9.0.2 essentials build digunakan hanya sekali sebagai development tool untuk membuat fixture di mesin pengembang. Perintah yang dipakai:

```bash
ffmpeg -f lavfi -i "testsrc2=size=640x360:rate=30" \
       -f lavfi -i "sine=frequency=440:sample_rate=44100" \
       -t 12 -c:v libx264 -profile:v baseline -level 3.0 -pix_fmt yuv420p \
       -c:a aac -b:a 96k -movflags +faststart worship-test-video.mp4

ffmpeg -f lavfi -i "sine=frequency=523:sample_rate=44100" -t 3 \
       -c:a libmp3lame -b:a 128k worship-test-audio.mp3
```

Fixture ini dipakai oleh unit/integration test Rust, probe Media Foundation native, sample project, dan verifikasi pemutaran media nyata. Aplikasi native tidak memuat fixture secara otomatis saat runtime. Sample project di `sample-project/` memakai salinan media original ini dan mendokumentasikan lisensinya.
