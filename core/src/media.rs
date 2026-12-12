use crate::error::{new_id, now_iso, AppError, AppResult};
use crate::models::{MediaAsset, MediaFilter, MediaItemSnapshot};
#[cfg(test)]
use crate::models::{MediaImportError, MediaImportReport};
use crate::paths::DataPaths;
use base64::Engine;
use image::ImageFormat;
use rusqlite::{params, Connection, OptionalExtension, Row};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

const MAX_IMPORT_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_IMAGE_PIXELS: u64 = 100_000_000;

pub fn kind_for_extension(path: &Path) -> Option<&'static str> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("png" | "jpg" | "jpeg" | "webp" | "bmp") => Some("image"),
        Some("mp4") => Some("video"),
        Some("mp3" | "wav") => Some("audio"),
        _ => None,
    }
}

fn mime_for(path: &Path) -> Option<String> {
    let mime = mime_guess::from_path(path).first_raw()?.to_string();
    Some(mime)
}

fn safe_managed_rel(rel: &str) -> Option<PathBuf> {
    let path = Path::new(rel);
    if path.is_absolute() {
        return None;
    }
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => clean.push(part),
            _ => return None,
        }
    }
    Some(clean)
}

pub fn resolve_managed(root: &Path, rel: &str) -> Option<PathBuf> {
    Some(root.join(safe_managed_rel(rel)?))
}

pub fn resolve_stored_path(data: &DataPaths, path: &str, managed: bool) -> Option<PathBuf> {
    if managed {
        resolve_managed(&data.root, path)
    } else {
        Some(PathBuf::from(path))
    }
}

fn absolute_from_db(
    data: &DataPaths,
    managed_rel: Option<&str>,
    source: Option<&str>,
) -> Option<PathBuf> {
    if let Some(rel) = managed_rel {
        resolve_managed(&data.root, rel)
    } else {
        source.map(PathBuf::from)
    }
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("Tidak dapat membaca file: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|e| format!("Gagal membaca file: {e}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn hash_file(path: &Path) -> Result<String, String> {
    sha256_file(path)
}

fn sanitize_file_name(name: &str) -> String {
    let mut output = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_' {
            output.push(ch);
        } else if ch == ' ' {
            output.push('_');
        }
    }
    let trimmed = output.trim_matches('.').trim_matches('_');
    let value = if trimmed.is_empty() { "media" } else { trimmed };
    value.chars().take(90).collect()
}

#[derive(Debug, Default, Clone)]
pub struct Probe {
    pub duration_ms: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
}

fn be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    bytes
        .get(offset..offset + 4)
        .map(|slice| u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn be_u64(bytes: &[u8], offset: usize) -> Option<u64> {
    bytes.get(offset..offset + 8).map(|slice| {
        u64::from_be_bytes([
            slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
        ])
    })
}

fn iter_boxes(buf: &[u8]) -> Vec<([u8; 4], &[u8])> {
    let mut boxes = Vec::new();
    let mut position = 0usize;
    while position + 8 <= buf.len() {
        let size32 = u32::from_be_bytes([
            buf[position],
            buf[position + 1],
            buf[position + 2],
            buf[position + 3],
        ]) as u64;
        let kind = [
            buf[position + 4],
            buf[position + 5],
            buf[position + 6],
            buf[position + 7],
        ];
        let (size, header) = if size32 == 1 {
            if position + 16 > buf.len() {
                break;
            }
            let large = u64::from_be_bytes([
                buf[position + 8],
                buf[position + 9],
                buf[position + 10],
                buf[position + 11],
                buf[position + 12],
                buf[position + 13],
                buf[position + 14],
                buf[position + 15],
            ]);
            (large, 16usize)
        } else if size32 == 0 {
            ((buf.len() - position) as u64, 8usize)
        } else {
            (size32, 8usize)
        };
        if size < header as u64 {
            break;
        }
        let end = position + size as usize;
        if end > buf.len() {
            break;
        }
        boxes.push((kind, &buf[position + header..end]));
        if size == 0 {
            break;
        }
        position = end;
    }
    boxes
}

fn find_moov_payload(file: &mut File, file_len: u64) -> Result<Option<Vec<u8>>, String> {
    let mut position = 0u64;
    while position + 8 <= file_len {
        file.seek(SeekFrom::Start(position))
            .map_err(|e| format!("Gagal membaca MP4: {e}"))?;
        let mut header = [0u8; 8];
        if file.read_exact(&mut header).is_err() {
            break;
        }
        let size32 = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as u64;
        let kind = &header[4..8];
        let (size, header_size) = if size32 == 1 {
            let mut large = [0u8; 8];
            file.read_exact(&mut large)
                .map_err(|e| format!("Gagal membaca MP4: {e}"))?;
            (u64::from_be_bytes(large), 16u64)
        } else if size32 == 0 {
            (file_len - position, 8u64)
        } else {
            (size32, 8u64)
        };
        if size < header_size || position + size > file_len {
            break;
        }
        if kind == b"moov" {
            if size > 100 * 1024 * 1024 {
                return Err("Struktur MP4 terlalu besar untuk dibaca.".into());
            }
            let payload_len = (size - header_size) as usize;
            let mut payload = vec![0u8; payload_len];
            file.read_exact(&mut payload)
                .map_err(|e| format!("Gagal membaca struktur MP4: {e}"))?;
            return Ok(Some(payload));
        }
        position += size;
    }
    Ok(None)
}

fn parse_mvhd(payload: &[u8]) -> Option<(u32, u64)> {
    let version = *payload.first()?;
    if version == 1 {
        let timescale = be_u32(payload, 20)?;
        let duration = be_u64(payload, 24)?;
        Some((timescale, duration))
    } else {
        let timescale = be_u32(payload, 12)?;
        let duration = be_u32(payload, 16)? as u64;
        Some((timescale, duration))
    }
}

fn parse_tkhd(payload: &[u8]) -> Option<(u32, u32)> {
    let version = *payload.first()?;
    let offset = if version == 1 { 88 } else { 76 };
    Some((be_u32(payload, offset)?, be_u32(payload, offset + 4)?))
}

pub fn probe_mp4(path: &Path) -> Result<Probe, String> {
    let metadata = fs::metadata(path).map_err(|e| format!("File MP4 tidak dapat dibaca: {e}"))?;
    if metadata.len() < 24 {
        return Err("File MP4 terlalu kecil atau rusak.".into());
    }
    let mut file = File::open(path).map_err(|e| format!("File MP4 tidak dapat dibuka: {e}"))?;
    let mut start = [0u8; 64];
    let read = file
        .read(&mut start)
        .map_err(|e| format!("Gagal membaca MP4: {e}"))?;
    if !start[..read].windows(4).any(|window| window == b"ftyp") {
        return Err("Berkas .mp4 tidak memiliki header ftyp yang valid. File mungkin rusak atau formatnya bukan MP4.".into());
    }
    let moov = find_moov_payload(&mut file, metadata.len())?
        .ok_or_else(|| "Struktur moov MP4 tidak ditemukan. File mungkin rusak.".to_string())?;
    let mut duration_ms = None;
    let mut width = 0u32;
    let mut height = 0u32;
    for (kind, payload) in iter_boxes(&moov) {
        if &kind == b"mvhd" {
            if let Some((timescale, duration)) = parse_mvhd(payload) {
                if timescale > 0 && duration > 0 {
                    duration_ms =
                        Some((duration as f64 * 1000.0 / timescale as f64).round() as i64);
                }
            }
        } else if &kind == b"trak" {
            for (child_kind, child) in iter_boxes(payload) {
                if &child_kind == b"tkhd" {
                    if let Some((w, h)) = parse_tkhd(child) {
                        width = width.max(w >> 16);
                        height = height.max(h >> 16);
                    }
                }
            }
        }
    }
    Ok(Probe {
        duration_ms,
        width: if width > 0 { Some(width as i64) } else { None },
        height: if height > 0 {
            Some(height as i64)
        } else {
            None
        },
    })
}

pub fn probe_wav(path: &Path) -> Result<Probe, String> {
    let mut file = File::open(path).map_err(|e| format!("File WAV tidak dapat dibuka: {e}"))?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    let mut header = [0u8; 12];
    file.read_exact(&mut header)
        .map_err(|_| "Header WAV tidak lengkap.".to_string())?;
    if &header[0..4] != b"RIFF" || &header[8..12] != b"WAVE" {
        return Err("Berkas bukan WAV RIFF yang valid.".into());
    }
    let mut byte_rate = 0u32;
    let mut data_size: Option<u64> = None;
    let mut position = 12u64;
    for _ in 0..500 {
        if position + 8 > metadata.len() {
            break;
        }
        file.seek(SeekFrom::Start(position))
            .map_err(|e| e.to_string())?;
        let mut chunk_header = [0u8; 8];
        if file.read_exact(&mut chunk_header).is_err() {
            break;
        }
        let chunk_size = u32::from_le_bytes([
            chunk_header[4],
            chunk_header[5],
            chunk_header[6],
            chunk_header[7],
        ]) as u64;
        let chunk_id = [
            chunk_header[0],
            chunk_header[1],
            chunk_header[2],
            chunk_header[3],
        ];
        if &chunk_id == b"fmt " {
            let read_len = chunk_size.min(64) as usize;
            let mut fmt = vec![0u8; read_len];
            if file.read_exact(&mut fmt).is_err() {
                break;
            }
            if fmt.len() >= 12 {
                byte_rate = u32::from_le_bytes([fmt[8], fmt[9], fmt[10], fmt[11]]);
            }
        } else if &chunk_id == b"data" {
            data_size = Some(if chunk_size == 0 || chunk_size == u32::MAX as u64 {
                metadata.len().saturating_sub(position + 8)
            } else {
                chunk_size
            });
        }
        position += 8 + chunk_size + (chunk_size % 2);
    }
    if byte_rate == 0 {
        return Err("Header WAV tidak memiliki byte rate yang valid.".into());
    }
    let duration_ms =
        data_size.map(|size| (size as f64 * 1000.0 / byte_rate as f64).round() as i64);
    Ok(Probe {
        duration_ms,
        width: None,
        height: None,
    })
}

fn mp3_frame_info(header: &[u8]) -> Option<(u32, u32, bool, u32, usize)> {
    if header.len() < 4 || header[0] != 0xFF || header[1] & 0xE0 != 0xE0 {
        return None;
    }
    let version_bits = (header[1] >> 3) & 0x03;
    let layer_bits = (header[1] >> 1) & 0x03;
    if version_bits == 1 || layer_bits != 1 {
        return None;
    }
    let is_mpeg1 = version_bits == 3;
    let bitrate_index = ((header[2] >> 4) & 0x0F) as usize;
    let sample_index = ((header[2] >> 2) & 0x03) as usize;
    if bitrate_index == 0 || bitrate_index == 15 || sample_index == 3 {
        return None;
    }
    let bitrate_table: [u32; 16] = if is_mpeg1 {
        [
            0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
        ]
    } else {
        [
            0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
        ]
    };
    let sample_table: [u32; 3] = if is_mpeg1 {
        [44100, 48000, 32000]
    } else if version_bits == 2 {
        [22050, 24000, 16000]
    } else {
        [11025, 12000, 8000]
    };
    let padding = ((header[2] >> 1) & 1) as u32;
    let bitrate = bitrate_table[bitrate_index] * 1000;
    let sample_rate = sample_table[sample_index];
    let frame_len = if is_mpeg1 {
        (144 * bitrate / sample_rate + padding) as usize
    } else {
        (72 * bitrate / sample_rate + padding) as usize
    };
    Some((bitrate, sample_rate, is_mpeg1, frame_len as u32, frame_len))
}

pub fn probe_mp3(path: &Path) -> Result<Probe, String> {
    let metadata = fs::metadata(path).map_err(|e| format!("File MP3 tidak dapat dibaca: {e}"))?;
    let mut file = File::open(path).map_err(|e| format!("File MP3 tidak dapat dibuka: {e}"))?;
    let mut prefix = vec![0u8; (metadata.len().min(2 * 1024 * 1024)) as usize];
    let read = file.read(&mut prefix).map_err(|e| e.to_string())?;
    prefix.truncate(read);
    let mut audio_start = 0usize;
    if prefix.len() >= 10 && &prefix[0..3] == b"ID3" {
        let size = ((prefix[6] as usize & 0x7F) << 21)
            | ((prefix[7] as usize & 0x7F) << 14)
            | ((prefix[8] as usize & 0x7F) << 7)
            | (prefix[9] as usize & 0x7F);
        audio_start = 10 + size + if prefix[5] & 0x10 != 0 { 10 } else { 0 };
    }
    let mut frame_start = None;
    let mut info = None;
    for index in audio_start..prefix.len().saturating_sub(4) {
        if prefix[index] != 0xFF || prefix[index + 1] & 0xE0 != 0xE0 {
            continue;
        }
        if let Some(parsed) = mp3_frame_info(&prefix[index..index + 4]) {
            frame_start = Some(index);
            info = Some(parsed);
            break;
        }
    }
    let (frame_start, (bitrate, sample_rate, is_mpeg1, frame_len, _)) = match (frame_start, info) {
        (Some(start), Some(info)) => (start, info),
        _ => return Err("Frame MP3 tidak ditemukan. File mungkin rusak atau bukan MP3.".into()),
    };

    let search_end = (frame_start + (frame_len as usize).min(512)).min(prefix.len());
    let mut frames: Option<u32> = None;
    let window = &prefix[frame_start..search_end];
    if let Some(tag_pos) = window.windows(4).position(|w| w == b"Xing" || w == b"Info") {
        if tag_pos + 8 <= window.len() {
            let flags = u32::from_be_bytes([
                window[tag_pos + 4],
                window[tag_pos + 5],
                window[tag_pos + 6],
                window[tag_pos + 7],
            ]);
            if flags & 1 != 0 && tag_pos + 12 <= window.len() {
                frames = Some(u32::from_be_bytes([
                    window[tag_pos + 8],
                    window[tag_pos + 9],
                    window[tag_pos + 10],
                    window[tag_pos + 11],
                ]));
            }
        }
    }

    let samples_per_frame = if is_mpeg1 { 1152u64 } else { 576u64 };
    let duration_ms = if let Some(frames) = frames {
        Some(
            (frames as f64 * samples_per_frame as f64 * 1000.0 / sample_rate as f64).round() as i64,
        )
    } else {
        let id3v1 = if metadata.len() >= 128 {
            let mut tail = [0u8; 3];
            file.seek(SeekFrom::End(-128)).ok();
            if file.read_exact(&mut tail).is_ok() && &tail == b"TAG" {
                128u64
            } else {
                0
            }
        } else {
            0
        };
        let audio_bytes = metadata
            .len()
            .saturating_sub(frame_start as u64)
            .saturating_sub(id3v1);
        Some((audio_bytes as f64 * 8000.0 / bitrate as f64).round() as i64)
    };
    Ok(Probe {
        duration_ms,
        width: None,
        height: None,
    })
}

fn generate_image_thumbnail(source: &Path, target: &Path) -> Result<(u32, u32), String> {
    let reader = image::ImageReader::open(source)
        .map_err(|e| format!("Gambar tidak dapat dibuka: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("Format gambar tidak dapat dikenali: {e}"))?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|e| format!("Dimensi gambar tidak dapat dibaca: {e}"))?;
    if width as u64 * height as u64 > MAX_IMAGE_PIXELS {
        return Err("Gambar terlalu besar (maksimal 100 megapiksel).".into());
    }
    let image = image::ImageReader::open(source)
        .map_err(|e| format!("Gambar tidak dapat dibuka: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("Format gambar tidak dapat dikenali: {e}"))?
        .decode()
        .map_err(|e| format!("Gambar rusak atau codec tidak didukung: {e}"))?;
    let thumb = image.thumbnail(480, 270);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    thumb
        .save_with_format(target, ImageFormat::Png)
        .map_err(|e| format!("Thumbnail tidak dapat disimpan: {e}"))?;
    Ok((width, height))
}

pub struct PreparedAsset {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub source_path: Option<String>,
    pub managed_rel: Option<String>,
    pub abs_path: PathBuf,
    pub mime: Option<String>,
    pub duration_ms: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub sha256: String,
    pub thumbnail_rel: Option<String>,
    pub imported: bool,
    pub created_at: String,
    pub warnings: Vec<String>,
    copied_new: bool,
    thumbnail_abs: Option<PathBuf>,
}

impl PreparedAsset {
    fn cleanup_copy(&self) {
        if self.copied_new {
            let _ = fs::remove_file(&self.abs_path);
        }
    }

    fn cleanup_thumbnail(&self) {
        if let Some(path) = &self.thumbnail_abs {
            let _ = fs::remove_file(path);
        }
    }
}

pub fn prepare_asset(
    data: &DataPaths,
    input_path: &str,
    copy_to_library: bool,
) -> Result<PreparedAsset, String> {
    let canonical = fs::canonicalize(input_path)
        .map_err(|_| format!("File media tidak ditemukan: {input_path}"))?;
    let metadata = fs::metadata(&canonical).map_err(|e| format!("File tidak dapat dibaca: {e}"))?;
    if !metadata.is_file() {
        return Err("Path media bukan sebuah file.".into());
    }
    if metadata.len() > MAX_IMPORT_BYTES {
        return Err("File media melebihi batas 8 GB.".into());
    }
    let kind = kind_for_extension(&canonical).ok_or_else(|| {
        format!(
            "Format file tidak didukung: {}. Format yang didukung: PNG, JPG/JPEG, WebP, BMP, MP4 (H.264/AAC), MP3, WAV.",
            canonical.display()
        )
    })?;
    if kind == "video" {
        let mut head = [0u8; 64];
        let mut file = File::open(&canonical).map_err(|e| e.to_string())?;
        let read = file.read(&mut head).unwrap_or(0);
        if !head[..read].windows(4).any(|w| w == b"ftyp") {
            return Err("File .mp4 tidak memiliki header MP4 yang valid. Format ini mungkin bukan MP4 yang didukung.".into());
        }
    }

    let id = new_id();
    let file_name = canonical
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("media");
    let name = file_name.to_string();
    let sha256 = sha256_file(&canonical).map_err(|e| format!("Gagal membuat hash file: {e}"))?;
    let mut warnings = Vec::new();

    let managed_rel = if copy_to_library {
        if let Ok(relative) = canonical.strip_prefix(&data.root) {
            let rel_path = relative
                .components()
                .filter_map(|component| match component {
                    Component::Normal(part) => Some(part.to_string_lossy().to_string()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("/");
            if relative.starts_with("media") {
                Some(rel_path)
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    let (abs_path, created_copy) = if copy_to_library && managed_rel.is_none() {
        let directory = data.media_dir.join(kind);
        fs::create_dir_all(&directory).map_err(|e| {
            format!(
                "Tidak dapat membuat folder media {}: {e}. Periksa izin folder data.",
                directory.display()
            )
        })?;
        let safe_name = sanitize_file_name(file_name);
        let target = directory.join(format!("{id}-{safe_name}"));
        fs::copy(&canonical, &target).map_err(|e| {
            format!(
                "Tidak dapat menyalin media ke pustaka: {e}. Pilih opsi referensi file asli bila folder tidak dapat ditulis."
            )
        })?;
        (target, true)
    } else if let Some(rel) = &managed_rel {
        let path = resolve_managed(&data.root, rel)
            .ok_or_else(|| "Path media terkelola tidak valid.".to_string())?;
        (path, false)
    } else {
        (canonical.clone(), false)
    };

    let mut thumbnail_abs: Option<PathBuf> = None;
    let (duration_ms, width, height, thumbnail_rel) = match kind {
        "image" => {
            let thumb_rel = format!("thumbnails/{id}.png");
            let thumb_abs = data.root.join(&thumb_rel);
            match generate_image_thumbnail(&abs_path, &thumb_abs) {
                Ok((w, h)) => {
                    thumbnail_abs = Some(thumb_abs);
                    (None, Some(w as i64), Some(h as i64), Some(thumb_rel))
                }
                Err(error) => {
                    if created_copy {
                        let _ = fs::remove_file(&abs_path);
                    }
                    return Err(error);
                }
            }
        }
        "video" => match probe_mp4(&abs_path) {
            Ok(probe) => (probe.duration_ms, probe.width, probe.height, None),
            Err(error) => {
                if created_copy {
                    let _ = fs::remove_file(&abs_path);
                }
                return Err(error);
            }
        },
        "audio" => match if abs_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("wav"))
        {
            probe_wav(&abs_path)
        } else {
            probe_mp3(&abs_path)
        } {
            Ok(probe) => (probe.duration_ms, probe.width, probe.height, None),
            Err(error) => {
                warnings.push(format!(
                    "Metadata audio tidak dapat dibaca ({error}); file tetap diimpor tetapi mungkin gagal diputar."
                ));
                (None, None, None, None)
            }
        },
        _ => (None, None, None, None),
    };

    Ok(PreparedAsset {
        id,
        name,
        kind: kind.into(),
        source_path: Some(canonical.display().to_string()),
        managed_rel: managed_rel.or_else(|| {
            if created_copy {
                Some(format!(
                    "media/{kind}/{}",
                    abs_path.file_name().unwrap().to_string_lossy()
                ))
            } else {
                None
            }
        }),
        abs_path,
        mime: mime_for(&canonical),
        duration_ms,
        width,
        height,
        sha256,
        thumbnail_rel,
        imported: copy_to_library,
        created_at: now_iso(),
        warnings,
        copied_new: created_copy,
        thumbnail_abs,
    })
}

fn asset_from_row(row: &Row<'_>, data: &DataPaths) -> rusqlite::Result<MediaAsset> {
    let id: String = row.get(0)?;
    let name: String = row.get(1)?;
    let kind: String = row.get(2)?;
    let source_path: Option<String> = row.get(3)?;
    let managed_path: Option<String> = row.get(4)?;
    let mime: Option<String> = row.get(5)?;
    let duration_ms: Option<i64> = row.get(6)?;
    let width: Option<i64> = row.get(7)?;
    let height: Option<i64> = row.get(8)?;
    let sha256: Option<String> = row.get(9)?;
    let thumbnail_path: Option<String> = row.get(10)?;
    let imported: i64 = row.get(11)?;
    let created_at: String = row.get(12)?;
    let path = absolute_from_db(data, managed_path.as_deref(), source_path.as_deref());
    let missing = path.as_ref().map(|p| !p.exists()).unwrap_or(true);
    let thumb_abs = thumbnail_path
        .as_deref()
        .and_then(|rel| resolve_managed(&data.root, rel))
        .map(|p| p.display().to_string());
    Ok(MediaAsset {
        id,
        name,
        kind,
        source_path,
        managed_path,
        path: path.map(|p| p.display().to_string()).unwrap_or_default(),
        managed: imported != 0,
        mime,
        duration_ms,
        width,
        height,
        sha256,
        thumbnail_path: thumb_abs,
        missing,
        created_at,
    })
}

const MEDIA_COLUMNS: &str = "id, name, kind, source_path, managed_path, mime, duration_ms, width, height, sha256, thumbnail_path, imported, created_at";

pub fn get_asset(conn: &Connection, data: &DataPaths, id: &str) -> AppResult<MediaAsset> {
    conn.query_row(
        &format!("SELECT {MEDIA_COLUMNS} FROM media_assets WHERE id = ?1"),
        [id],
        |row| asset_from_row(row, data),
    )
    .optional()?
    .ok_or_else(|| AppError::msg("Media tidak ditemukan di pustaka."))
}

pub fn list_assets(
    conn: &Connection,
    data: &DataPaths,
    filter: &MediaFilter,
) -> AppResult<Vec<MediaAsset>> {
    list_catalog_assets(conn, data, filter, false)
}

pub(crate) fn list_catalog_assets(
    conn: &Connection,
    data: &DataPaths,
    filter: &MediaFilter,
    background_only: bool,
) -> AppResult<Vec<MediaAsset>> {
    let search = filter.search.as_deref().unwrap_or("").trim().to_lowercase();
    let kind = filter.kind.as_deref().unwrap_or("");
    if !kind.is_empty() && !["image", "video", "audio"].contains(&kind) {
        return Err(AppError::msg("Filter jenis media tidak dikenal."));
    }
    let mut stmt = conn.prepare(&format!(
        "SELECT {MEDIA_COLUMNS} FROM media_assets
         WHERE (?1 = '' OR instr(lower(name), ?1) > 0)
           AND (?2 = '' OR kind = ?2)
           AND background_only = ?3
         ORDER BY name COLLATE NOCASE"
    ))?;
    let rows = stmt.query_map(params![search, kind, background_only], |row| {
        asset_from_row(row, data)
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn insert_prepared(
    conn: &Connection,
    data: &DataPaths,
    prepared: PreparedAsset,
) -> AppResult<(MediaAsset, Option<String>)> {
    let duplicate_id: Option<String> = conn
        .query_row(
            "SELECT id FROM media_assets WHERE sha256 = ?1 AND kind = ?2 LIMIT 1",
            params![prepared.sha256, prepared.kind],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(existing_id) = duplicate_id {
        prepared.cleanup_copy();
        prepared.cleanup_thumbnail();
        let existing = get_asset(conn, data, &existing_id)?;
        return Ok((
            existing,
            Some(format!(
                "\"{}\" sudah ada di pustaka media; duplikat tidak ditambahkan.",
                prepared.name
            )),
        ));
    }
    let insertion = conn.execute(
        "INSERT INTO media_assets(id, name, kind, source_path, managed_path, mime, duration_ms,
                                  width, height, sha256, thumbnail_path, imported, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            &prepared.id,
            &prepared.name,
            &prepared.kind,
            &prepared.source_path,
            &prepared.managed_rel,
            &prepared.mime,
            prepared.duration_ms,
            prepared.width,
            prepared.height,
            &prepared.sha256,
            &prepared.thumbnail_rel,
            prepared.imported as i64,
            &prepared.created_at
        ],
    );
    if let Err(error) = insertion {
        prepared.cleanup_copy();
        prepared.cleanup_thumbnail();
        return Err(error.into());
    }
    let asset = get_asset(conn, data, &prepared.id)?;
    Ok((asset, None))
}

pub fn expand_inputs(input_paths: &[String]) -> AppResult<Vec<String>> {
    let mut files: Vec<PathBuf> = Vec::new();
    for input in input_paths {
        let path = PathBuf::from(input);
        if path.is_dir() {
            for entry in walkdir::WalkDir::new(&path)
                .follow_links(false)
                .max_depth(8)
                .into_iter()
                .filter_map(Result::ok)
            {
                if entry.file_type().is_file() && kind_for_extension(entry.path()).is_some() {
                    files.push(entry.path().to_path_buf());
                }
            }
        } else {
            files.push(path);
        }
    }
    files.sort();
    files.dedup();
    if files.is_empty() {
        return Err(AppError::msg(
            "Tidak ada file media yang didukung pada path tersebut. Gunakan PNG, JPG/JPEG, WebP, BMP, MP4, MP3, atau WAV.",
        ));
    }
    if files.len() > 5000 {
        return Err(AppError::msg(
            "Impor media dibatasi 5.000 file per tindakan.",
        ));
    }
    Ok(files
        .into_iter()
        .map(|path| path.display().to_string())
        .collect())
}

#[cfg(test)]
pub fn import_files(
    data: &DataPaths,
    conn: &mut Connection,
    input_paths: &[String],
    copy_to_library: bool,
) -> AppResult<MediaImportReport> {
    let mut report = MediaImportReport {
        assets: Vec::new(),
        warnings: Vec::new(),
        errors: Vec::new(),
    };
    let files = match expand_inputs(input_paths) {
        Ok(files) => files,
        Err(error) => {
            report.errors.push(MediaImportError {
                path: input_paths.join(", "),
                message: error.to_string(),
            });
            return Ok(report);
        }
    };

    for label in files {
        match prepare_asset(data, &label, copy_to_library) {
            Ok(prepared) => {
                let warnings = prepared.warnings.clone();
                match insert_prepared(conn, data, prepared) {
                    Ok((asset, warning)) => {
                        report.assets.push(asset);
                        report.warnings.extend(warnings);
                        if let Some(warning) = warning {
                            report.warnings.push(warning);
                        }
                    }
                    Err(error) => report.errors.push(MediaImportError {
                        path: label,
                        message: error.to_string(),
                    }),
                }
            }
            Err(message) => report.errors.push(MediaImportError {
                path: label,
                message,
            }),
        }
    }
    Ok(report)
}

pub fn delete_asset(conn: &Connection, data: &DataPaths, id: &str) -> AppResult<()> {
    let asset = get_asset(conn, data, id)?;
    if let Some(thumb) = &asset.thumbnail_path {
        let _ = fs::remove_file(thumb);
    }
    let affected = conn.execute("DELETE FROM media_assets WHERE id = ?1", [id])?;
    if affected == 0 {
        return Err(AppError::msg("Media tidak ditemukan."));
    }
    Ok(())
}

pub fn asset_usage_count(conn: &Connection, id: &str) -> AppResult<i64> {
    let count: i64 = conn.query_row(
        "SELECT
            (SELECT COUNT(*) FROM schedule_items WHERE resource_id = ?1 OR audio_asset_id = ?1)
          + (SELECT COUNT(*) FROM backgrounds WHERE asset_id = ?1)",
        [id],
        |row| row.get(0),
    )?;
    Ok(count)
}

pub fn media_snapshot(
    asset: &MediaAsset,
    fit: &str,
    loop_playback: bool,
    volume: f32,
) -> MediaItemSnapshot {
    let managed = asset.managed && asset.managed_path.is_some();
    let stored_path = if managed {
        asset
            .managed_path
            .clone()
            .unwrap_or_else(|| asset.path.clone())
    } else {
        asset
            .source_path
            .clone()
            .unwrap_or_else(|| asset.path.clone())
    };
    MediaItemSnapshot {
        asset_id: Some(asset.id.clone()),
        name: asset.name.clone(),
        kind: asset.kind.clone(),
        path: stored_path,
        managed,
        mime: asset.mime.clone(),
        duration_ms: asset.duration_ms,
        width: asset.width,
        height: asset.height,
        sha256: asset.sha256.clone(),
        fit: fit.into(),
        loop_playback,
        volume: volume.clamp(0.0, 1.0),
    }
}

pub fn save_video_thumbnail(
    conn: &Connection,
    data: &DataPaths,
    id: &str,
    data_url: &str,
) -> AppResult<MediaAsset> {
    let asset = get_asset(conn, data, id)?;
    if asset.kind != "video" {
        return Err(AppError::msg(
            "Thumbnail video hanya dapat dibuat untuk media video.",
        ));
    }
    let encoded = data_url
        .strip_prefix("data:image/png;base64,")
        .ok_or_else(|| AppError::msg("Thumbnail harus berupa PNG data URL."))?;
    if encoded.len() > 12 * 1024 * 1024 {
        return Err(AppError::msg("Data thumbnail terlalu besar."));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|_| AppError::msg("Data thumbnail tidak valid."))?;
    let image = image::load_from_memory_with_format(&bytes, ImageFormat::Png)
        .map_err(|e| AppError::msg(format!("Thumbnail PNG tidak valid: {e}")))?;
    let (width, height) = (image.width(), image.height());
    if width < 16 || height < 16 {
        return Err(AppError::msg("Thumbnail terlalu kecil."));
    }
    let thumb = if width > 640 || height > 360 {
        image.thumbnail(640, 360)
    } else {
        image
    };
    let rel = format!("thumbnails/{id}-video.png");
    let path = data
        .root
        .join(safe_managed_rel(&rel).ok_or_else(|| AppError::msg("Path thumbnail tidak valid."))?);
    thumb
        .save_with_format(&path, ImageFormat::Png)
        .map_err(|e| AppError::msg(format!("Thumbnail tidak dapat disimpan: {e}")))?;
    conn.execute(
        "UPDATE media_assets SET thumbnail_path = ?2 WHERE id = ?1",
        params![id, rel],
    )?;
    get_asset(conn, data, id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use image::{Rgb, RgbImage};
    use std::io::Write;
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, DataPaths, Connection) {
        let dir = tempdir().unwrap();
        let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
        paths.ensure_dirs().unwrap();
        let mut conn = db::open(&paths.db_path).unwrap();
        db::migrate(&mut conn).unwrap();
        (dir, paths, conn)
    }

    fn make_wav(path: &Path, seconds: f64) {
        let sample_rate = 8000u32;
        let channels = 1u16;
        let bits = 16u16;
        let frames = (sample_rate as f64 * seconds) as u32;
        let data_size = frames * channels as u32 * (bits as u32 / 8);
        let byte_rate = sample_rate * channels as u32 * (bits as u32 / 8);
        let mut file = File::create(path).unwrap();
        file.write_all(b"RIFF").unwrap();
        file.write_all(&(36 + data_size).to_le_bytes()).unwrap();
        file.write_all(b"WAVEfmt ").unwrap();
        file.write_all(&16u32.to_le_bytes()).unwrap();
        file.write_all(&1u16.to_le_bytes()).unwrap();
        file.write_all(&channels.to_le_bytes()).unwrap();
        file.write_all(&sample_rate.to_le_bytes()).unwrap();
        file.write_all(&byte_rate.to_le_bytes()).unwrap();
        file.write_all(&(channels * 2).to_le_bytes()).unwrap();
        file.write_all(&bits.to_le_bytes()).unwrap();
        file.write_all(b"data").unwrap();
        file.write_all(&data_size.to_le_bytes()).unwrap();
        file.write_all(&vec![0u8; data_size as usize]).unwrap();
    }

    fn write_png(path: &Path) {
        let mut image = RgbImage::new(800, 450);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([(x % 255) as u8, (y % 255) as u8, 120]);
        }
        image.save(path).unwrap();
    }

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/media")
            .join(name)
    }

    #[test]
    fn probes_real_mp4_h264_aac_fixture() {
        let probe = probe_mp4(&fixture("worship-test-video.mp4")).unwrap();
        let duration = probe.duration_ms.unwrap();
        assert!((duration - 12000).abs() <= 250, "duration={duration}");
        assert_eq!(probe.width, Some(640));
        assert_eq!(probe.height, Some(360));
    }

    #[test]
    fn probes_real_mp3_fixture() {
        let probe = probe_mp3(&fixture("worship-test-audio.mp3")).unwrap();
        let duration = probe.duration_ms.unwrap();
        assert!((duration - 3000).abs() <= 250, "duration={duration}");
    }

    #[test]
    fn imports_every_supported_p0_format() {
        let (_dir, paths, mut conn) = setup();
        let files = [
            "worship-test-image.png",
            "worship-test-image.jpg",
            "worship-test-image.webp",
            "worship-test-image.bmp",
            "worship-test-audio.wav",
            "worship-test-audio.mp3",
            "worship-test-video.mp4",
        ]
        .map(|name| fixture(name).display().to_string())
        .to_vec();
        let report = import_files(&paths, &mut conn, &files, true).unwrap();
        assert_eq!(
            report.assets.len(),
            7,
            "{:?} {:?}",
            report.errors,
            report.warnings
        );
        let mut kinds: Vec<&str> = report
            .assets
            .iter()
            .map(|asset| asset.kind.as_str())
            .collect();
        kinds.sort_unstable();
        assert_eq!(
            kinds,
            vec!["audio", "audio", "image", "image", "image", "image", "video"]
        );
        for asset in &report.assets {
            assert!(!asset.missing);
            assert!(Path::new(&asset.path).exists());
            if asset.kind == "image" {
                assert!(asset.thumbnail_path.is_some());
                assert!(Path::new(asset.thumbnail_path.as_ref().unwrap()).exists());
            }
        }
        let video = report
            .assets
            .iter()
            .find(|asset| asset.kind == "video")
            .unwrap();
        assert_eq!(video.width, Some(640));
        assert_eq!(video.height, Some(360));
    }

    #[test]
    fn reject_file_with_fake_mp4_header() {
        let (dir, paths, mut conn) = setup();
        let path = dir.path().join("fake.mp4");
        fs::write(&path, b"not an mp4 file at all").unwrap();
        let report = import_files(&paths, &mut conn, &[path.display().to_string()], true).unwrap();
        assert!(report.assets.is_empty());
        assert_eq!(report.errors.len(), 1);
        assert!(
            report.errors[0].message.to_lowercase().contains("mp4"),
            "{:?}",
            report.errors
        );
    }

    #[test]
    fn probes_wav_duration() {
        let (dir, _paths, _conn) = setup();
        let path = dir.path().join("sample.wav");
        make_wav(&path, 1.5);
        let probe = probe_wav(&path).unwrap();
        let duration = probe.duration_ms.unwrap();
        assert!((duration - 1500).abs() <= 5, "duration={duration}");
    }

    #[test]
    fn imports_image_with_thumbnail_and_copy() {
        let (dir, paths, mut conn) = setup();
        let source = dir.path().join("worship.png");
        write_png(&source);
        let report =
            import_files(&paths, &mut conn, &[source.display().to_string()], true).unwrap();
        assert_eq!(report.assets.len(), 1, "{:?}", report.errors);
        let asset = &report.assets[0];
        assert_eq!(asset.kind, "image");
        assert_eq!(asset.width, Some(800));
        assert!(asset.managed);
        assert!(Path::new(&asset.path).exists());
        let thumb = asset.thumbnail_path.as_ref().unwrap();
        assert!(Path::new(thumb).exists());
        assert!(!report.assets[0].missing);
    }

    #[test]
    fn imports_audio_assigned_as_media() {
        let (dir, paths, mut conn) = setup();
        let source = dir.path().join("backing.wav");
        make_wav(&source, 0.25);
        let report =
            import_files(&paths, &mut conn, &[source.display().to_string()], false).unwrap();
        assert_eq!(report.assets.len(), 1);
        assert_eq!(report.assets[0].kind, "audio");
        assert!(report.assets[0].duration_ms.unwrap() > 200);
        assert!(!report.assets[0].managed);
    }

    #[test]
    fn duplicate_import_returns_existing_asset() {
        let (dir, paths, mut conn) = setup();
        let source = dir.path().join("dup.wav");
        make_wav(&source, 0.1);
        let first = import_files(&paths, &mut conn, &[source.display().to_string()], true).unwrap();
        let second =
            import_files(&paths, &mut conn, &[source.display().to_string()], true).unwrap();
        assert_eq!(second.assets.len(), 1);
        assert_eq!(second.assets[0].id, first.assets[0].id);
        assert!(!second.warnings.is_empty());
        assert_eq!(
            list_assets(&conn, &paths, &MediaFilter::default())
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn rejects_unsupported_and_corrupt_files() {
        let (dir, paths, mut conn) = setup();
        let bad = dir.path().join("program.exe");
        fs::write(&bad, b"MZ").unwrap();
        let report = import_files(&paths, &mut conn, &[bad.display().to_string()], true).unwrap();
        assert!(report.assets.is_empty());
        assert_eq!(report.errors.len(), 1);
        assert!(report.errors[0].message.contains("tidak didukung"));

        let corrupt = dir.path().join("broken.png");
        fs::write(&corrupt, b"not an image").unwrap();
        let report =
            import_files(&paths, &mut conn, &[corrupt.display().to_string()], true).unwrap();
        assert!(report.assets.is_empty());
        assert_eq!(report.errors.len(), 1);
        assert!(
            report.errors[0].message.to_lowercase().contains("gambar"),
            "{:?}",
            report.errors
        );
    }

    #[test]
    fn missing_asset_is_reported() {
        let (dir, paths, mut conn) = setup();
        let source = dir.path().join("m.wav");
        make_wav(&source, 0.1);
        let report =
            import_files(&paths, &mut conn, &[source.display().to_string()], false).unwrap();
        assert!(!report.assets[0].missing);
        fs::remove_file(&source).unwrap();
        let listed = list_assets(&conn, &paths, &MediaFilter::default()).unwrap();
        assert!(listed[0].missing);
    }

    #[test]
    fn resolves_managed_paths_inside_root_and_rejects_traversal() {
        let root = Path::new("C:/data");
        assert!(resolve_managed(root, "media/image/a.png").is_some());
        assert!(resolve_managed(root, "media/../../evil.txt").is_none());
        assert!(resolve_managed(root, "C:/evil.txt").is_none());
    }

    #[test]
    fn saves_frontend_video_thumbnail() {
        let (dir, paths, conn) = setup();
        let asset_id = "video1";
        conn.execute(
            "INSERT INTO media_assets(id, name, kind, source_path, managed_path, mime, duration_ms, width, height, sha256, thumbnail_path, imported, created_at)
             VALUES (?1, 'video.mp4', 'video', ?2, NULL, 'video/mp4', 1000, 1920, 1080, 'abc', NULL, 0, 'now')",
            params![asset_id, dir.path().join("v.mp4").display().to_string()],
        ).unwrap();
        let mut image = RgbImage::new(320, 180);
        for (_, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([20, 30, 40]);
        }
        let mut bytes = Vec::new();
        image
            .write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        let url = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        );
        let updated = save_video_thumbnail(&conn, &paths, asset_id, &url).unwrap();
        let thumb = updated.thumbnail_path.unwrap();
        assert!(Path::new(&thumb).exists());
    }
}
