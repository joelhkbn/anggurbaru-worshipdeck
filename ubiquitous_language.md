# Anggur Baru Worship Deck — Ubiquitous Language

| Istilah operator | Makna dalam proyek |
|---|---|
| Aset yang hilang (`MissingAsset`) | Berkas media, latar, atau audio pada item jadwal yang tidak ditemukan di lokasi tersimpan. |
| Relink Massal (`WorshipService::bulk_relink_assets`) | Menyambungkan kembali aset yang hilang dari folder pilihan. Jika jadwal menyimpan SHA-256, isi dan jenis berkas harus cocok. Untuk aset lama tanpa SHA-256, nama berkas dan jenis harus cocok dengan tepat satu kandidat. Nama dibandingkan tanpa membedakan huruf besar dan kecil. |
| Relink per item (`WorshipService::relink_item_asset`) | Operator memilih sendiri berkas pengganti untuk satu aset. Berkas dapat memiliki isi berbeda jika jenisnya sesuai. |
| Laporan Relink Massal (`BulkRelinkReport`) | Memuat jumlah aset yang berhasil disambungkan, aset yang masih hilang, dan peringatan. Aset tanpa kecocokan tetap tercatat sebagai hilang. |
