# Anggur Baru Worship Deck — Ubiquitous Language

| Istilah operator | Makna dalam proyek |
|---|---|
| Pilih Lagu | Klik satu baris di pustaka Lagu untuk memuat lagu itu ke Preview. Penayangan memakai aksi Go Live. |
| Pilih ayat | Klik ayat untuk memperbarui pilihan dan langsung memuatnya di Preview. Pemilihan rentang atau beberapa ayat juga memperbarui Preview. Penayangan memakai aksi Go Live. |
| Aset yang hilang (`MissingAsset`) | Berkas media, latar, atau audio pada item jadwal yang tidak ditemukan di lokasi tersimpan. |
| Relink Massal (`WorshipService::bulk_relink_assets`) | Menyambungkan kembali aset yang hilang dari folder pilihan. Jika jadwal menyimpan SHA-256, isi dan jenis berkas harus cocok. Untuk aset lama tanpa SHA-256, nama berkas dan jenis harus cocok dengan tepat satu kandidat. Nama dibandingkan tanpa membedakan huruf besar dan kecil. |
| Relink per item (`WorshipService::relink_item_asset`) | Operator memilih sendiri berkas pengganti untuk satu aset. Berkas dapat memiliki isi berbeda jika jenisnya sesuai. |
| Laporan Relink Massal (`BulkRelinkReport`) | Memuat jumlah aset yang berhasil disambungkan, aset yang masih hilang, dan peringatan. Aset tanpa kecocokan tetap tercatat sebagai hilang. |
| Daftar slide Live (`ControlSnapshot::live_slides`) | Daftar slide item yang sedang tayang, sesuai urutan aslinya. Operator membaca label dan teks slide, melihat slide aktif, lalu dapat menayangkan slide tertentu dengan sekali klik. |
| Grid slide Live | Kartu ringkas bernomor yang menampilkan potongan lirik dari Daftar slide Live. Klik satu kartu untuk menayangkan slide tersebut. Kartu slide aktif disorot. |
| Monitor Live | Tampilan tayangan saat ini di bagian bawah panel Live, terpisah dari layar audiens. Operator dapat menggantinya dengan tab Latar sementara Daftar slide Live tetap tersedia. Monitor Live tampil saat aplikasi pertama dibuka. |
| VJ sekali klik | Mode operator di tab Latar. Klik biasa menerapkan latar ke Live tanpa mengubah slide. Mematikan mode menghentikan aksi otomatis. Reset VJ mengembalikan latar Live. |
| Latar Preview | Pilihan sementara pada item Preview. Ikut ditayangkan saat Go Live dari Preview. Otomatis mengembalikan latar bawaan item. Pilihan tidak disimpan pada Jadwal atau sebagai latar global. |
| Pustaka | Panel kiri di bawah Jadwal dengan tab Lagu, Alkitab, dan Media. |
| Media | Materi tayang mandiri berupa gambar, video, atau audio. Klik kartu Media di Pustaka untuk memuatnya ke Preview. + Jadwal menambahkannya ke Jadwal terbuka. Go Live menayangkan pilihan Preview. |
| Aset Latar | Gambar atau video yang diimpor untuk menjadi latar teks. Tab Latar dan palet Latar Preview memakai aset itu tanpa membuat salinan file. Video Latar di Live diputar berulang tanpa suara. |
| Thumbnail video | Gambar diam dari video Media atau Latar, dibuat di luar thread antarmuka dan dipakai ulang di Pustaka, tab Latar, dan palet Latar Preview. |
| Transisi Live | Efek saat slide atau item Live berganti. Cut langsung menampilkan slide baru. Fade memunculkan slide baru secara bertahap dengan durasi yang diatur lewat slider Cepat–Lambat. |
| Go Live | Menayangkan slide Preview, termasuk ketika tayangan lain sedang aktif. F5 menjalankan aksi yang sama. |
| Jadwal terbuka | Jadwal yang sedang disiapkan operator. Membuka Jadwal lain memindahkan Preview dan membiarkan tayangan Live berjalan. Berikutnya dan Sebelumnya di Live tetap mengikuti Jadwal asal tayangan. |
| Indikator Live | Menampilkan status tayangan. Saat aktif, klik indikator untuk Stop Live. Saat siap, indikator hanya menunjukkan status. |
| Tampilan slide | Pilihan terpisah untuk Preview dan Live. Grid menampilkan kartu ringkas, Full menampilkan teks utuh, Summary menampilkan satu baris per slide. |
| Tema operator | Mode Gelap atau Terang untuk ruang kerja operator. |
| Palet operator | Pilihan warna Anggur, Samudra, Hutan, atau Senja untuk panel, tombol, dan gradasi ruang kerja. Warna penanda Preview dan Live konsisten di semua palet. |
| Gradasi bergerak | Pergeseran warna perlahan di ruang kerja operator. Dapat dimatikan untuk membekukan gradasi. Terpisah dari Latar dan Transisi Live. |
| Latar Live Mandiri | Latar yang ditayangkan lewat VJ saat belum ada item Live. Daftar slide Live kosong. Reset VJ atau Stop Live mengembalikan kondisi siap. |
| Kontinuitas Latar | Saat Go Live, urutan prioritasnya adalah Latar Preview, Latar khusus item Jadwal, Latar Live sebelumnya, lalu Latar global. Video yang sama melanjutkan pemutaran. |
| Bersihkan (Clear) | Sembunyikan teks sambil mempertahankan Latar dan posisi slide. Opsi Batalkan Clear saat pindah slide mengembalikan teks saat slide berubah. |
| Mode performa | Hemat membekukan gradasi, Seimbang mengurangi gerakan saat Live, Performa tinggi mengikuti penyegaran layar. Pemutaran video tetap mengikuti waktu media. |
| Penanda bagian lagu | Warna label Verse, Chorus, Bridge, dan bagian lain untuk membantu operator menemukan slide. |
| Cadangan otomatis | Salinan Pustaka harian di latar belakang setelah jendela dibuka. Pekerjaan dijeda selama Live dan dilanjutkan setelah Stop Live. |
| Panduan | Bantuan offline berisi langkah cepat dan topik penggunaan dari persiapan sampai selesai ibadah. |

| Remote HP | Kontrol slide pada item yang sudah Live melalui Mobile Hotspot Windows. Operator mengaktifkan izin di laptop; sesi Monitor hanya bisa melihat. |
| Pemulihan Audiens | Saat tujuan hilang, output Audiens ditutup tanpa mengubah posisi slide. Navigasi Live, Preview dan Stop Live tetap tersedia. Di Layar, pilih dan konfirmasi monitor terpisah dari operator dan Panggung. Monitor utama membutuhkan persetujuan tambahan. |
