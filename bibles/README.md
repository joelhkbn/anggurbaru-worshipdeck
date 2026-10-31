# Paket Alkitab Bawaan

Folder ini berisi dua paket Alkitab yang dapat diimpor melalui aplikasi:

| Paket | Bahasa | Lisensi | Sumber |
|---|---|---|---|
| `AYT.json` | Indonesia | CC BY-NC 4.0 — atribusi, non-komersial | YLSA-AYT / eBible.org |
| `WEB.json` | Inggris | Public Domain (merek dagang eBible.org) | eBible.org |

## Atribusi

**Alkitab Yang Terbuka (AYT)** © 2011–2024 YLSA-AYT (Yayasan Lembaga SABDA).
Teks digunakan secara non-komersial dengan atribusi. Ketentuan lengkap ada di
[`LICENSE-AYT.txt`](LICENSE-AYT.txt). Sumber: https://ebible.org/find/details.php?id=indayt
dan https://ayt.co.

**World English Bible (WEB)** adalah Public Domain. "World English Bible" adalah
merek dagang eBible.org. Sumber: https://ebible.org/engwebp/. Ketentuan ada di
[`LICENSE-WEB.txt`](LICENSE-WEB.txt).

## Catatan data

- Data dibuat dari berkas VPL resmi di eBible.org pada 31 Oktober 2026.
- Kata-kata ayat tidak diubah; hanya format yang diubah menjadi schema JSON
  Worship Deck (format_version 1).
- Alias nama kitab Indonesia dan Inggris ditambahkan agar referensi seperti
  `Yohanes 3:16` atau `John 3:16` dapat dipakai pada kedua versi.
- WEB memiliki perbedaan penomoran untuk doa penutup Roma; ayat yang tidak ada
  pada salah satu versi akan dilaporkan sebagai peringatan saat pencarian.
- AYT tidak boleh digunakan untuk tujuan komersial. Jangan menghapus atribusi
  dan informasi lisensi dari paket atau dari tampilan aplikasi.

## Cara impor

Buka **Alkitab → Impor AYT (Alkitab Yang Terbuka)** atau
**Alkitab → Impor WEB (World English Bible)**. Aplikasi akan meminta konfirmasi
lisensi sebelum menulis paket ke pustaka lokal.
