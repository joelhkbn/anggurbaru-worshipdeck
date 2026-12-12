//! Read-only importer for EasyWorship 2009 song libraries.
//!
//! The library is stored in Paradox tables (`Songs.DB` + `Songs.MB` + `Songs.VAL`)
//! and optionally packed in a `.dat` ZIP archive. This module reads the table
//! envelope, field dictionary and memo blocks directly; it does not use BDE or
//! write to the source files.

use crate::error::{AppError, AppResult};
use crate::models::{SongInput, SongSlideInput, TextStyleOverride, FONT_FAMILIES};
use flate2::read::ZlibDecoder;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_ARCHIVE_BYTES: u64 = 512 * 1024 * 1024;
const MAX_DB_BYTES: usize = 64 * 1024 * 1024;
const MAX_MB_BYTES: usize = 512 * 1024 * 1024;
const MAX_VAL_BYTES: usize = 1024 * 1024;
const MAX_RECORDS: usize = 20_000;
const MAX_WARNINGS: usize = 40;
const MEMO_LEADER: usize = 10;
const MAX_SCHEDULE_BYTES: u64 = 128 * 1024 * 1024;
const MAX_SCHEDULE_ITEMS: usize = 20_000;
const MAX_SCHEDULE_RTF_BYTES: usize = 32 * 1024 * 1024;
const EWS_RECORD_SIZE: usize = 0x718;
const EWS_HEADER_BYTES: usize = 0x3E;

#[derive(Debug, Clone)]
pub struct EasyWorshipSchedule {
    pub title: String,
    pub songs: Vec<SongInput>,
    pub skipped_items: usize,
    pub warnings: Vec<String>,
    pub items: Vec<EasyWorshipScheduleRow>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EasyWorshipScheduleRow {
    pub position: usize,
    pub title: String,
    pub status: EasyWorshipScheduleStatus,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EasyWorshipScheduleStatus {
    Song { slides: usize },
    Unsupported { kind: &'static str },
    Unreadable { reason: String },
}

type SongSource = (Vec<u8>, Option<Vec<u8>>, Vec<u8>);

#[derive(Debug, Clone)]
pub struct EasyWorshipLibrary {
    pub songs: Vec<SongInput>,
    pub source_records: usize,
    pub skipped_records: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct EasyWorshipImportReport {
    pub imported: usize,
    pub duplicates: usize,
    pub invalid: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct EasyWorshipScheduleImportReport {
    pub schedule_id: String,
    pub imported_items: usize,
    pub created_songs: usize,
    pub reused_songs: usize,
    pub skipped_items: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy)]
struct Field {
    kind: u8,
    size: usize,
    offset: usize,
}

#[derive(Debug)]
struct ParadoxTable<'a> {
    data: &'a [u8],
    fields: Vec<Field>,
    record_count: usize,
    record_size: usize,
    header_size: usize,
    block_size: usize,
    records_per_block: usize,
    first_block: usize,
}

impl<'a> ParadoxTable<'a> {
    fn parse(data: &'a [u8]) -> AppResult<Self> {
        if data.len() < 0x100 {
            return Err(AppError::msg(
                "Berkas Songs.DB terlalu pendek untuk header Paradox.",
            ));
        }
        let record_size = read_u16_le(data, 0) as usize;
        let header_size = read_u16_le(data, 2) as usize;
        let block_code = data[5] as usize;
        let record_count = read_u32_le(data, 6) as usize;
        let file_blocks = read_u16_le(data, 0x0c) as usize;
        let first_block = read_u16_le(data, 0x0e) as usize;
        let field_count = read_u16_le(data, 0x21) as usize;

        if record_size == 0 || block_code == 0 || block_code > 8 {
            return Err(AppError::msg(
                "Header Paradox tidak valid: ukuran record atau blok tidak dikenal.",
            ));
        }
        let block_size = block_code * 1024;
        if header_size < 0x80
            || header_size > data.len()
            || record_size > block_size.saturating_sub(6)
        {
            return Err(AppError::msg(
                "Header Paradox tidak valid: ukuran header/record melebihi blok data.",
            ));
        }
        if field_count == 0 || field_count > 255 {
            return Err(AppError::msg(
                "Header Paradox tidak valid: jumlah field di luar batas.",
            ));
        }
        let descriptor_end = 0x78 + field_count * 2;
        if descriptor_end > header_size {
            return Err(AppError::msg(
                "Header Paradox tidak valid: tabel field descriptor terpotong.",
            ));
        }

        let mut fields = Vec::with_capacity(field_count);
        let mut offset = 0usize;
        let mut described_bytes = 0usize;
        for index in 0..field_count {
            let kind = data[0x78 + index * 2];
            let size = data[0x79 + index * 2] as usize;
            if kind == 0 || size == 0 {
                return Err(AppError::msg(
                    "Header Paradox tidak valid: ada field tanpa tipe/ukuran.",
                ));
            }
            fields.push(Field { kind, size, offset });
            offset += size;
            described_bytes += size;
        }
        if described_bytes != record_size {
            return Err(AppError::msg(format!(
                "Header Paradox tidak konsisten: descriptor field {described_bytes} byte, record {record_size} byte."
            )));
        }
        if record_count > MAX_RECORDS {
            return Err(AppError::msg(format!(
                "Tabel Songs berisi {record_count} record; batas impor {MAX_RECORDS}."
            )));
        }
        let records_per_block = (block_size - 6) / record_size;
        if records_per_block == 0 {
            return Err(AppError::msg(
                "Header Paradox tidak valid: record tidak muat dalam satu blok.",
            ));
        }
        let capacity = file_blocks.saturating_mul(records_per_block);
        if record_count > capacity {
            return Err(AppError::msg(
                "Header Paradox tidak konsisten: jumlah record melebihi kapasitas blok.",
            ));
        }

        Ok(Self {
            data,
            fields,
            record_count,
            record_size,
            header_size,
            block_size,
            records_per_block,
            first_block: first_block.max(1),
        })
    }

    fn record(&self, index: usize) -> Option<&'a [u8]> {
        if index >= self.record_count {
            return None;
        }
        let block = index / self.records_per_block;
        let within = index % self.records_per_block;
        let block_number = self.first_block + block;
        let start = self
            .header_size
            .checked_add((block_number - 1).checked_mul(self.block_size)?)?
            .checked_add(6)?
            .checked_add(within.checked_mul(self.record_size)?)?;
        self.data.get(start..start.checked_add(self.record_size)?)
    }

    fn value<'b>(&self, record: &'b [u8], index: usize) -> &'b [u8] {
        let field = self.fields[index];
        &record[field.offset..field.offset + field.size]
    }
}

pub fn read_library(source: &str) -> AppResult<EasyWorshipLibrary> {
    let path = Path::new(source);
    if !path.exists() {
        return Err(AppError::msg(format!(
            "Sumber EasyWorship tidak ditemukan: {}",
            path.display()
        )));
    }
    let (db, mb, val) = if path.is_dir() {
        read_folder(path)?
    } else {
        match path
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str()
        {
            "dat" | "zip" => read_archive(path)?,
            "db" => read_songs_db(path)?,
            _ => {
                return Err(AppError::msg(
                    "Pilih folder Data EasyWorship, berkas Songs.DB, atau arsip .dat.",
                ))
            }
        }
    };
    parse_songs(&db, mb.as_deref(), &val)
}

fn read_folder(dir: &Path) -> AppResult<SongSource> {
    let db_path = find_child(dir, "Songs.DB").ok_or_else(|| {
        AppError::msg(format!(
            "Songs.DB tidak ditemukan di folder {}. Pilih folder Databases\\Data EasyWorship.",
            dir.display()
        ))
    })?;
    read_songs_db(&db_path)
}

fn read_songs_db(db_path: &Path) -> AppResult<SongSource> {
    let name = db_path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    if !name.eq_ignore_ascii_case("Songs.DB") {
        return Err(AppError::msg("Berkas Paradox yang dipilih bukan Songs.DB."));
    }
    let db = read_file(db_path, MAX_DB_BYTES, "Songs.DB")?;
    let mb = sibling_with_extension(db_path, "MB")
        .map(|path| read_file(&path, MAX_MB_BYTES, "Songs.MB"))
        .transpose()?;
    let val_path = sibling_with_extension(db_path, "VAL").ok_or_else(|| {
        AppError::msg(format!(
            "Songs.VAL tidak ditemukan di folder {}. Field dictionary diperlukan untuk membaca nama kolom.",
            db_path.parent().unwrap_or(Path::new(".")).display()
        ))
    })?;
    let val = read_file(&val_path, MAX_VAL_BYTES, "Songs.VAL")?;
    Ok((db, mb, val))
}

fn read_archive(path: &Path) -> AppResult<SongSource> {
    let metadata = fs::metadata(path)
        .map_err(|error| AppError::msg(format!("Arsip .dat tidak dapat dibaca: {error}.")))?;
    if metadata.len() > MAX_ARCHIVE_BYTES {
        return Err(AppError::msg("Arsip .dat terlalu besar (maksimal 512 MB)."));
    }
    let file = fs::File::open(path)
        .map_err(|error| AppError::msg(format!("Arsip .dat tidak dapat dibuka: {error}.")))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|error| {
        AppError::msg(format!("Berkas bukan arsip ZIP/.dat yang valid: {error}."))
    })?;
    let mut db = None;
    let mut mb = None;
    let mut val = None;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(|error| {
            AppError::msg(format!("Entri arsip .dat tidak dapat dibaca: {error}."))
        })?;
        let base = entry
            .name()
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_string();
        let target = if base.eq_ignore_ascii_case("Songs.DB") {
            Some(&mut db)
        } else if base.eq_ignore_ascii_case("Songs.MB") {
            Some(&mut mb)
        } else if base.eq_ignore_ascii_case("Songs.VAL") {
            Some(&mut val)
        } else {
            None
        };
        let Some(slot) = target else {
            continue;
        };
        if slot.is_some() {
            continue;
        }
        let limit = if base.eq_ignore_ascii_case("Songs.DB") {
            MAX_DB_BYTES
        } else if base.eq_ignore_ascii_case("Songs.MB") {
            MAX_MB_BYTES
        } else {
            MAX_VAL_BYTES
        };
        let mut buffer = Vec::new();
        let mut limited = entry.take(limit as u64 + 1);
        limited.read_to_end(&mut buffer).map_err(|error| {
            AppError::msg(format!("Entri {} tidak dapat dibaca: {error}.", base))
        })?;
        if buffer.len() > limit {
            return Err(AppError::msg(format!(
                "Entri {} melebihi batas ukuran impor.",
                base
            )));
        }
        *slot = Some(buffer);
    }
    let db = db.ok_or_else(|| AppError::msg("Arsip .dat tidak berisi Songs.DB."))?;
    let val = val.ok_or_else(|| AppError::msg("Arsip .dat tidak berisi Songs.VAL."))?;
    Ok((db, mb, val))
}

fn read_file(path: &Path, limit: usize, label: &str) -> AppResult<Vec<u8>> {
    let metadata = fs::metadata(path)
        .map_err(|error| AppError::msg(format!("{label} tidak dapat dibaca: {error}.")))?;
    if metadata.len() > limit as u64 {
        return Err(AppError::msg(format!(
            "{label} melebihi batas ukuran impor."
        )));
    }
    fs::read(path).map_err(|error| AppError::msg(format!("{label} tidak dapat dibaca: {error}.")))
}

fn find_child(dir: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|path| {
            path.file_name()
                .and_then(|value| value.to_str())
                .is_some_and(|value| value.eq_ignore_ascii_case(name))
        })
}

fn sibling_with_extension(path: &Path, extension: &str) -> Option<PathBuf> {
    let parent = path.parent()?;
    let stem = path.file_stem()?.to_str()?;
    fs::read_dir(parent)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .find(|candidate| {
            candidate
                .file_stem()
                .and_then(|value| value.to_str())
                .is_some_and(|value| value.eq_ignore_ascii_case(stem))
                && candidate
                    .extension()
                    .and_then(|value| value.to_str())
                    .is_some_and(|value| value.eq_ignore_ascii_case(extension))
        })
}

fn parse_songs(db: &[u8], mb: Option<&[u8]>, val: &[u8]) -> AppResult<EasyWorshipLibrary> {
    let table = ParadoxTable::parse(db)?;
    let names = parse_field_names(val, table.fields.len())?;
    let title_index = find_field(&names, "Title")
        .ok_or_else(|| AppError::msg("Songs.VAL tidak memuat kolom Title."))?;
    let words_index = find_field(&names, "Words")
        .ok_or_else(|| AppError::msg("Songs.VAL tidak memuat kolom Words."))?;

    let mut songs = Vec::new();
    let mut warnings = Vec::new();
    let mut skipped_records = 0usize;

    for record_index in 0..table.record_count {
        let Some(record) = table.record(record_index) else {
            skipped_records += 1;
            push_warning(
                &mut warnings,
                format!(
                    "Record {} berada di luar blok file; dilewati.",
                    record_index + 1
                ),
            );
            continue;
        };
        let title = alpha_value(table.value(record, title_index));
        if title.is_empty() {
            skipped_records += 1;
            continue;
        }
        let memo = match read_memo(
            table.value(record, words_index),
            table.fields[words_index].kind,
            mb,
        ) {
            Ok(value) => value,
            Err(error) => {
                skipped_records += 1;
                push_warning(&mut warnings, format!("{title}: {error}"));
                continue;
            }
        };
        if memo.is_empty() {
            skipped_records += 1;
            push_warning(&mut warnings, format!("{title}: lirik kosong; dilewati."));
            continue;
        }
        let slides = slides_from_rtf(&memo);
        if slides.is_empty() {
            skipped_records += 1;
            push_warning(
                &mut warnings,
                format!("{title}: tidak ada baris lirik yang dapat dibaca; dilewati."),
            );
            continue;
        }

        let mut style = TextStyleOverride::default();
        apply_style(&names, &table, record, &mut style);
        let administrator = alpha_field(&names, &table, record, "Administrator");
        let input = SongInput {
            title,
            alt_title: None,
            author: alpha_field(&names, &table, record, "Author"),
            copyright: alpha_field(&names, &table, record, "Copyright"),
            ccli_license: None,
            ccli_song_no: None,
            song_number: alpha_field(&names, &table, record, "Song Number"),
            notes: administrator.map(|value| format!("Administrator: {value}")),
            style,
            favorite: short_field(&names, &table, record, "Favorite")
                .is_some_and(|value| value != 0),
            slides,
        };
        if let Err(error) = crate::songs::validate_input(&input) {
            skipped_records += 1;
            push_warning(&mut warnings, format!("{}: {error}", input.title));
            continue;
        }
        if songs.len() >= MAX_RECORDS {
            return Err(AppError::msg(format!(
                "Impor dibatasi {MAX_RECORDS} lagu per operasi."
            )));
        }
        songs.push(input);
    }

    if songs.is_empty() {
        return Err(AppError::msg(
            "Tidak ada lagu yang dapat diimpor dari sumber EasyWorship ini.",
        ));
    }
    Ok(EasyWorshipLibrary {
        songs,
        source_records: table.record_count,
        skipped_records,
        warnings,
    })
}

fn parse_field_names(data: &[u8], expected: usize) -> AppResult<Vec<String>> {
    let strings = printable_strings(data);
    let start = strings
        .iter()
        .position(|value| value.eq_ignore_ascii_case("Title"))
        .ok_or_else(|| {
            AppError::msg(
                "Songs.VAL tidak berisi daftar field yang dikenal (Title tidak ditemukan).",
            )
        })?;
    if strings.len() < start + expected {
        return Err(AppError::msg(
            "Songs.VAL tidak memuat semua nama field yang dibutuhkan.",
        ));
    }
    let names = strings[start..start + expected].to_vec();
    let mut seen = std::collections::HashSet::new();
    for name in &names {
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err(AppError::msg(
                "Songs.VAL berisi nama field duplikat; struktur tabel tidak dapat dipetakan.",
            ));
        }
    }
    Ok(names)
}

fn printable_strings(data: &[u8]) -> Vec<String> {
    let mut strings = Vec::new();
    let mut start = None;
    for index in 0..=data.len() {
        let byte = data.get(index).copied().unwrap_or(0);
        if byte.is_ascii_graphic() || byte == b' ' {
            start.get_or_insert(index);
        } else if let Some(from) = start.take() {
            if index > from {
                let value = String::from_utf8_lossy(&data[from..index])
                    .trim()
                    .to_string();
                if (2..=80).contains(&value.len())
                    && !value.contains('\\')
                    && !value.contains('/')
                    && !value.contains(':')
                    && !value.to_ascii_lowercase().ends_with(".db")
                {
                    strings.push(value);
                }
            }
        }
    }
    strings
}

fn find_field(names: &[String], name: &str) -> Option<usize> {
    names
        .iter()
        .position(|value| value.eq_ignore_ascii_case(name))
}

fn alpha_field(
    names: &[String],
    table: &ParadoxTable<'_>,
    record: &[u8],
    name: &str,
) -> Option<String> {
    let index = find_field(names, name)?;
    let value = alpha_value(table.value(record, index));
    (!value.is_empty()).then_some(value)
}

fn short_field(
    names: &[String],
    table: &ParadoxTable<'_>,
    record: &[u8],
    name: &str,
) -> Option<i16> {
    let index = find_field(names, name)?;
    decode_short(table.value(record, index))
}

fn long_field(
    names: &[String],
    table: &ParadoxTable<'_>,
    record: &[u8],
    name: &str,
) -> Option<i32> {
    let index = find_field(names, name)?;
    decode_long(table.value(record, index))
}

fn logical_field(
    names: &[String],
    table: &ParadoxTable<'_>,
    record: &[u8],
    name: &str,
) -> Option<bool> {
    let index = find_field(names, name)?;
    let value = table.value(record, index);
    value.first().map(|byte| {
        if byte & 0x80 != 0 {
            (byte & 0x7f) != 0
        } else {
            *byte != 0
        }
    })
}

fn apply_style(
    names: &[String],
    table: &ParadoxTable<'_>,
    record: &[u8],
    style: &mut TextStyleOverride,
) {
    if logical_field(names, table, record, "Font Name Default") == Some(false) {
        if let Some(font) = alpha_field(names, table, record, "Font Name") {
            if let Some(supported) = FONT_FAMILIES
                .iter()
                .find(|family| family.eq_ignore_ascii_case(&font))
            {
                style.font_family = Some((*supported).to_string());
            }
        }
    }
    if let Some(value) = short_field(names, table, record, "Bold Text") {
        style.bold = Some(value != 0);
    }
    if let Some(value) = short_field(names, table, record, "Italic Text") {
        style.italic = Some(value != 0);
    }
    if let Some(value) = short_field(names, table, record, "Shadow Text") {
        style.shadow = Some(value != 0);
    }
    if let Some(value) = short_field(names, table, record, "Outline Text") {
        style.outline = Some(value != 0);
    }
    if logical_field(names, table, record, "Text Color Default") == Some(false) {
        if let Some(color) = long_field(names, table, record, "Text Color") {
            style.color = Some(colorref(color));
        }
    }
}

fn colorref(value: i32) -> String {
    let value = value as u32;
    format!(
        "#{:02X}{:02X}{:02X}",
        value & 0xff,
        (value >> 8) & 0xff,
        (value >> 16) & 0xff
    )
}

fn alpha_value(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    let mut value = String::with_capacity(end);
    for byte in &bytes[..end] {
        value.push(cp1252_char(*byte));
    }
    value.trim().to_string()
}

fn decode_short(bytes: &[u8]) -> Option<i16> {
    if bytes.len() < 2 {
        return None;
    }
    let mut scratch = [bytes[0], bytes[1]];
    if scratch[0] & 0x80 != 0 {
        scratch[0] &= 0x7f;
    } else if scratch != [0, 0] {
        scratch[0] |= 0x80;
    } else {
        return Some(0);
    }
    Some(i16::from_be_bytes(scratch))
}

fn decode_long(bytes: &[u8]) -> Option<i32> {
    if bytes.len() < 4 {
        return None;
    }
    let mut scratch = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if scratch[0] & 0x80 != 0 {
        scratch[0] &= 0x7f;
    } else if scratch != [0, 0, 0, 0] {
        scratch[0] |= 0x80;
    } else {
        return Some(0);
    }
    Some(i32::from_be_bytes(scratch))
}

fn read_memo(data: &[u8], kind: u8, mb: Option<&[u8]>) -> Result<Vec<u8>, String> {
    if !matches!(kind, 8 | 12) {
        return Err(format!(
            "kolom Words bukan memo (tipe field {kind}); format tidak didukung."
        ));
    }
    if data.len() < MEMO_LEADER {
        return Err("pointer memo terpotong.".into());
    }
    let leader = data.len() - MEMO_LEADER;
    let raw_offset = read_u32_le(data, leader);
    let size = read_u32_le(data, leader + 4) as usize;
    if size == 0 {
        return Ok(Vec::new());
    }
    if size <= leader {
        return Ok(data[..size].to_vec());
    }
    let mb = mb.ok_or_else(|| "Songs.MB tidak ditemukan untuk memo lirik.".to_string())?;
    let offset = (raw_offset & 0xffff_ff00) as usize;
    let index = (raw_offset & 0xff) as usize;
    if offset == 0 || offset >= mb.len() {
        return Err("offset memo di Songs.MB tidak valid.".into());
    }
    match mb[offset] {
        2 => {
            if offset + 9 > mb.len() {
                return Err("header blok memo tipe 2 terpotong.".into());
            }
            let stored = read_u32_le(mb, offset + 3) as usize;
            if stored != size {
                return Err(format!(
                    "ukuran memo tidak cocok (header {stored}, record {size})."
                ));
            }
            let start = offset + 9;
            let end = start
                .checked_add(size)
                .ok_or_else(|| "ukuran memo meluap.".to_string())?;
            if end > mb.len() {
                return Err("isi memo melewati akhir Songs.MB.".into());
            }
            Ok(mb[start..end].to_vec())
        }
        3 => {
            let pointer = offset + 12 + index * 5;
            if pointer + 5 > mb.len() {
                return Err("tabel pointer memo tipe 3 terpotong.".into());
            }
            let start_unit = mb[pointer] as usize;
            let length_units = mb[pointer + 1] as usize;
            let tail = mb[pointer + 4] as usize;
            if length_units == 0 || tail == 0 || tail > 16 {
                return Err("pointer memo tipe 3 tidak valid.".into());
            }
            let expected = (length_units - 1) * 16 + tail;
            if expected != size {
                return Err(format!(
                    "ukuran memo tidak cocok (pointer {expected}, record {size})."
                ));
            }
            let start = offset + start_unit * 16;
            let end = start
                .checked_add(expected)
                .ok_or_else(|| "ukuran memo meluap.".to_string())?;
            if end > mb.len() {
                return Err("isi memo melewati akhir Songs.MB.".into());
            }
            Ok(mb[start..end].to_vec())
        }
        other => Err(format!("tipe blok memo {other} tidak didukung.")),
    }
}

fn slides_from_rtf(data: &[u8]) -> Vec<SongSlideInput> {
    let lines = if data.starts_with(b"{\\rtf") {
        rtf_lines(data)
    } else {
        decode_text_lines(data)
    };
    let lines = normalize_lines(lines);
    let mut sections: Vec<Vec<String>> = Vec::new();
    let mut current = Vec::new();
    for line in lines {
        if line.is_empty() {
            if !current.is_empty() {
                sections.push(std::mem::take(&mut current));
            }
        } else {
            current.push(line);
        }
    }
    if !current.is_empty() {
        sections.push(current);
    }
    if sections.is_empty() {
        return Vec::new();
    }
    if sections.len() == 1 && sections[0].len() > 8 {
        let section = sections.remove(0);
        for chunk in section.chunks(4) {
            sections.push(chunk.to_vec());
        }
    }

    let mut slides = Vec::new();
    for section in sections {
        let (tag_type, tag_label, content_lines) = split_section(section);
        if content_lines.is_empty() {
            continue;
        }
        let mut content = content_lines.join("\n");
        content = content.trim().to_string();
        if content.is_empty() {
            continue;
        }
        let chunks = if content_lines.len() > 8 {
            content_lines
                .chunks(4)
                .map(|chunk| chunk.join("\n"))
                .collect::<Vec<_>>()
        } else {
            vec![content]
        };
        for chunk in chunks {
            let chunk = chunk.trim().to_string();
            if chunk.is_empty() {
                continue;
            }
            slides.push(SongSlideInput {
                tag_type: tag_type.to_string(),
                tag_label: tag_label.chars().take(100).collect(),
                content: chunk,
                style: TextStyleOverride::default(),
            });
        }
    }
    slides
}

fn split_section(section: Vec<String>) -> (&'static str, String, Vec<String>) {
    let Some(first) = section.first() else {
        return ("verse", String::new(), Vec::new());
    };
    if let Some(tag) = label_tag(first) {
        let label = first.trim().trim_end_matches(':').trim().to_string();
        return (tag, label, section[1..].to_vec());
    }
    ("verse", String::new(), section)
}

fn label_tag(line: &str) -> Option<&'static str> {
    let cleaned = line.trim().trim_end_matches(':').trim();
    if cleaned.is_empty() || cleaned.chars().count() > 40 {
        return None;
    }
    let lower = cleaned.to_ascii_lowercase();
    let candidates = [
        ("pre-chorus", "pre_chorus"),
        ("pre chorus", "pre_chorus"),
        ("prechorus", "pre_chorus"),
        ("chorus", "chorus"),
        ("refrain", "chorus"),
        ("reff", "chorus"),
        ("verse", "verse"),
        ("ayat", "verse"),
        ("bridge", "bridge"),
        ("tag", "tag"),
        ("intro", "intro"),
        ("ending", "ending"),
        ("outro", "ending"),
        ("custom", "custom"),
        ("slide", "slide"),
    ];
    for (prefix, tag) in candidates {
        if let Some(rest) = lower.strip_prefix(prefix) {
            let rest = rest.trim();
            if rest.is_empty()
                || rest
                    .chars()
                    .all(|ch| ch.is_ascii_digit() || matches!(ch, '.' | ' ' | '(' | ')' | 'x'))
            {
                return Some(tag);
            }
        }
    }
    None
}

fn normalize_lines(mut lines: Vec<String>) -> Vec<String> {
    while lines.first().is_some_and(|line| line.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    let mut normalized = Vec::with_capacity(lines.len());
    let mut previous_blank = false;
    for line in lines {
        let line = line.trim().to_string();
        if line.is_empty() {
            if !previous_blank {
                normalized.push(String::new());
                previous_blank = true;
            }
        } else {
            normalized.push(line);
            previous_blank = false;
        }
    }
    normalized
}

fn decode_text_lines(data: &[u8]) -> Vec<String> {
    let mut text = String::with_capacity(data.len());
    for byte in data {
        text.push(cp1252_char(*byte));
    }
    text.lines().map(|line| line.trim().to_string()).collect()
}

fn rtf_lines(data: &[u8]) -> Vec<String> {
    let mut output = String::new();
    let mut index = 0usize;
    let mut skip_stack: Vec<bool> = Vec::new();
    let mut skipping = false;

    while index < data.len() {
        match data[index] {
            b'{' => {
                let mut should_skip = skipping;
                let mut lookahead = index + 1;
                while lookahead < data.len() && data[lookahead].is_ascii_whitespace() {
                    lookahead += 1;
                }
                if lookahead < data.len() && data[lookahead] == b'\\' {
                    let mut word_start = lookahead + 1;
                    if word_start < data.len() && data[word_start] == b'*' {
                        should_skip = true;
                    } else {
                        while word_start < data.len() && data[word_start].is_ascii_alphabetic() {
                            word_start += 1;
                        }
                        let word = &data[lookahead + 1..word_start];
                        if is_skipped_destination(word) {
                            should_skip = true;
                        }
                    }
                }
                skip_stack.push(should_skip);
                skipping = should_skip;
                index += 1;
            }
            b'}' => {
                skip_stack.pop();
                skipping = *skip_stack.last().unwrap_or(&false);
                index += 1;
            }
            b'\\' => {
                index += 1;
                if index >= data.len() {
                    break;
                }
                match data[index] {
                    b'\\' | b'{' | b'}' => {
                        if !skipping {
                            output.push(data[index] as char);
                        }
                        index += 1;
                    }
                    b'\'' => {
                        if index + 2 < data.len() {
                            if let (Some(high), Some(low)) =
                                (hex_value(data[index + 1]), hex_value(data[index + 2]))
                            {
                                if !skipping {
                                    output.push(cp1252_char(high * 16 + low));
                                }
                                index += 3;
                                continue;
                            }
                        }
                        index += 1;
                    }
                    b'\r' | b'\n' => {
                        index += 1;
                    }
                    b'~' => {
                        if !skipping {
                            output.push(' ');
                        }
                        index += 1;
                    }
                    b'-' | b'_' => {
                        if !skipping && data[index] == b'_' {
                            output.push('-');
                        }
                        index += 1;
                    }
                    byte if byte.is_ascii_alphabetic() => {
                        let word_start = index;
                        while index < data.len() && data[index].is_ascii_alphabetic() {
                            index += 1;
                        }
                        let word = &data[word_start..index];
                        let mut parameter: Option<i32> = None;
                        let negative = index < data.len() && data[index] == b'-';
                        if negative {
                            index += 1;
                        }
                        let digits_start = index;
                        while index < data.len() && data[index].is_ascii_digit() {
                            index += 1;
                        }
                        if index > digits_start {
                            let mut value = 0i32;
                            for digit in &data[digits_start..index] {
                                value = value
                                    .saturating_mul(10)
                                    .saturating_add((digit - b'0') as i32);
                            }
                            parameter = Some(if negative { -value } else { value });
                        }
                        if index < data.len() && data[index] == b' ' {
                            index += 1;
                        }
                        if !skipping {
                            match word {
                                b"par" | b"line" | b"cell" | b"row" => output.push('\n'),
                                b"tab" => output.push('\t'),
                                b"u" => {
                                    let value = parameter.unwrap_or(0);
                                    let codepoint = if value < 0 {
                                        (value + 65536) as u32
                                    } else {
                                        value as u32
                                    };
                                    if let Some(ch) = char::from_u32(codepoint) {
                                        output.push(ch);
                                    }
                                    if index < data.len()
                                        && data[index] != b'\\'
                                        && data[index] != b'{'
                                        && data[index] != b'}'
                                    {
                                        index += 1;
                                    }
                                }
                                _ => {}
                            }
                        }
                        if is_skipped_destination(word) && !skip_stack.is_empty() {
                            *skip_stack.last_mut().expect("checked non-empty") = true;
                            skipping = true;
                        }
                    }
                    _ => {
                        index += 1;
                    }
                }
            }
            b'\r' | b'\n' => {
                index += 1;
            }
            byte => {
                if !skipping {
                    output.push(cp1252_char(byte));
                }
                index += 1;
            }
        }
    }
    output.lines().map(|line| line.trim().to_string()).collect()
}

fn is_skipped_destination(word: &[u8]) -> bool {
    matches!(
        word,
        b"fonttbl"
            | b"colortbl"
            | b"stylesheet"
            | b"info"
            | b"pict"
            | b"header"
            | b"footer"
            | b"footnote"
            | b"annotation"
            | b"object"
            | b"pnseclvl"
            | b"pntext"
            | b"listtable"
            | b"listoverridetable"
            | b"generator"
            | b"themedata"
            | b"colorschememapping"
            | b"latentstyles"
            | b"datastore"
            | b"xmlnstbl"
            | b"fldinst"
    )
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

pub(crate) fn cp1252_char(byte: u8) -> char {
    match byte {
        0x80 => '€',
        0x82 => '‚',
        0x83 => 'ƒ',
        0x84 => '„',
        0x85 => '…',
        0x86 => '†',
        0x87 => '‡',
        0x88 => 'ˆ',
        0x89 => '‰',
        0x8a => 'Š',
        0x8b => '‹',
        0x8c => 'Œ',
        0x8e => 'Ž',
        0x91 => '‘',
        0x92 => '’',
        0x93 => '“',
        0x94 => '”',
        0x95 => '•',
        0x96 => '–',
        0x97 => '—',
        0x98 => '˜',
        0x99 => '™',
        0x9a => 'š',
        0x9b => '›',
        0x9c => 'œ',
        0x9e => 'ž',
        0x9f => 'Ÿ',
        0x81 | 0x8d | 0x8f | 0x90 | 0x9d => '\u{FFFD}',
        _ => char::from(byte),
    }
}

fn read_u16_le(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([data[offset], data[offset + 1]])
}

fn read_u32_le(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        data[offset],
        data[offset + 1],
        data[offset + 2],
        data[offset + 3],
    ])
}

fn push_warning(warnings: &mut Vec<String>, message: String) {
    if warnings.len() < MAX_WARNINGS {
        warnings.push(message);
    } else if warnings.len() == MAX_WARNINGS {
        warnings.push("Peringatan lain disembunyikan.".into());
    }
}

fn schedule_text(data: &[u8], offset: usize, len: usize) -> String {
    let end = data.len().min(offset.saturating_add(len));
    if offset >= end {
        return String::new();
    }
    let slice = &data[offset..end];
    let end = slice
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(slice.len());
    let text: String = slice[..end].iter().map(|byte| cp1252_char(*byte)).collect();
    text.trim().to_string()
}

fn schedule_decompress(data: &[u8], label: &str) -> AppResult<Vec<u8>> {
    let decoder = ZlibDecoder::new(data);
    let mut output = Vec::new();
    decoder
        .take(MAX_SCHEDULE_RTF_BYTES as u64 + 1)
        .read_to_end(&mut output)
        .map_err(|error| AppError::msg(format!("{label} tidak dapat didekompresi: {error}.")))?;
    if output.len() > MAX_SCHEDULE_RTF_BYTES {
        return Err(AppError::msg(format!(
            "{label} melebihi batas ukuran hasil dekompresi."
        )));
    }
    Ok(output)
}

fn schedule_type_label(raw: u8) -> &'static str {
    match raw {
        2 => "Alkitab",
        3 => "PowerPoint",
        4 | 5 | 7 | 9 => "Media",
        6 => "DVD",
        8 => "Audio",
        _ => "tidak dikenal",
    }
}

fn read_schedule_song(
    data: &[u8],
    record: usize,
    table_end: usize,
    title: &str,
) -> AppResult<SongInput> {
    let blob_offset =
        u32::from_le_bytes(data[record + 0x320..record + 0x324].try_into().unwrap()) as usize;
    if blob_offset < table_end || blob_offset.saturating_add(4) > data.len() {
        return Err(AppError::msg("Offset lirik tidak valid."));
    }
    let blob_len =
        u32::from_le_bytes(data[blob_offset..blob_offset + 4].try_into().unwrap()) as usize;
    if blob_len == 0
        || blob_len > MAX_SCHEDULE_RTF_BYTES
        || blob_offset.saturating_add(4 + blob_len) > data.len()
    {
        return Err(AppError::msg("Panjang lirik tidak valid."));
    }
    let raw = schedule_decompress(&data[blob_offset + 4..blob_offset + 4 + blob_len], "Lirik")?;
    let slides = slides_from_rtf(&raw);
    if slides.is_empty() {
        return Err(AppError::msg("Lirik kosong."));
    }
    let author = schedule_text(data, record + 0x133, 51);
    let copyright = schedule_text(data, record + 0x166, 51);
    let song_number = schedule_text(data, record + 0x582, 12);
    let notes = schedule_text(data, record + 0x483, 255);
    let song = SongInput {
        title: title.to_owned(),
        alt_title: None,
        author: (!author.is_empty()).then_some(author),
        copyright: (!copyright.is_empty()).then_some(copyright),
        ccli_license: None,
        ccli_song_no: None,
        song_number: (!song_number.is_empty()).then_some(song_number),
        notes: (!notes.is_empty()).then_some(notes),
        style: TextStyleOverride::default(),
        favorite: false,
        slides,
    };
    crate::songs::validate_input(&song)?;
    Ok(song)
}

/// Reads only song items from an EasyWorship 2009 v5 schedule. The record
/// offsets below were recovered from the shipped reader (FUN_007ae870) and
/// verified against application-created samples; the file is never modified.
pub fn read_schedule(source: &str) -> AppResult<EasyWorshipSchedule> {
    let path = Path::new(source);
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("ews"))
        != Some(true)
    {
        return Err(AppError::msg(
            "Impor jadwal EasyWorship hanya mendukung berkas berekstensi .ews.",
        ));
    }
    let metadata = fs::metadata(path)
        .map_err(|_| AppError::msg(format!("File jadwal tidak ditemukan: {}.", path.display())))?;
    if metadata.len() > MAX_SCHEDULE_BYTES {
        return Err(AppError::msg(
            "File jadwal terlalu besar (maksimal 128 MB).",
        ));
    }
    let data = fs::read(path)
        .map_err(|error| AppError::msg(format!("File jadwal tidak dapat dibaca: {error}.")))?;
    if data.len() < EWS_HEADER_BYTES || !data.starts_with(b"EasyWorship Schedule File Version ") {
        return Err(AppError::msg(
            "Berkas ini bukan jadwal EasyWorship (.ews): header tidak dikenali.",
        ));
    }
    let label = &data[0x22..0x26];
    if label != b"   5" {
        return Err(AppError::msg(format!(
            "Versi jadwal .ews \"{}\" belum didukung (didukung: 5).",
            String::from_utf8_lossy(label).trim()
        )));
    }
    let version = f64::from_le_bytes(data[0x28..0x30].try_into().unwrap());
    if !version.is_finite() || !(2.2..=6.0).contains(&version) {
        return Err(AppError::msg(format!(
            "Versi jadwal .ews {version} tidak didukung."
        )));
    }
    let count = u32::from_le_bytes(data[0x38..0x3C].try_into().unwrap()) as usize;
    if count > MAX_SCHEDULE_ITEMS {
        return Err(AppError::msg("Jadwal .ews memuat terlalu banyak item."));
    }
    let record_size = u16::from_le_bytes(data[0x3C..0x3E].try_into().unwrap()) as usize;
    if record_size < EWS_RECORD_SIZE {
        return Err(AppError::msg(format!(
            "Ukuran record jadwal .ews ({record_size}) tidak didukung."
        )));
    }
    let table_end = EWS_HEADER_BYTES
        .checked_add(count.saturating_mul(record_size))
        .ok_or_else(|| AppError::msg("Struktur jadwal .ews tidak valid."))?;
    if table_end > data.len() {
        return Err(AppError::msg(
            "Daftar item jadwal .ews terpotong; berkas tidak dapat diimpor.",
        ));
    }

    let title = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(str::trim)
        .filter(|stem| !stem.is_empty())
        .unwrap_or("Jadwal EasyWorship")
        .to_string();
    let mut songs = Vec::new();
    let mut warnings = Vec::new();
    let mut items = Vec::with_capacity(count);
    for index in 0..count {
        let record = EWS_HEADER_BYTES + index * record_size;
        let fallback = format!("Item {}", index + 1);
        let item_title = {
            let value = schedule_text(&data, record, 51);
            if value.is_empty() {
                fallback.clone()
            } else {
                value
            }
        };
        let mut raw_type = data[record + 0x334];
        if raw_type == 0 {
            raw_type = if schedule_text(&data, record + 0x33, 51).is_empty() {
                1
            } else {
                3
            };
        }
        let status = if raw_type != 1 {
            let kind = schedule_type_label(raw_type);
            push_warning(
                &mut warnings,
                format!(
                    "Item {} \"{}\": tipe {} ({}) belum didukung dan dilewati.",
                    index + 1,
                    item_title,
                    raw_type - 1,
                    kind
                ),
            );
            EasyWorshipScheduleStatus::Unsupported { kind }
        } else {
            match read_schedule_song(&data, record, table_end, &item_title) {
                Ok(song) => {
                    let slides = song.slides.len();
                    songs.push(song);
                    EasyWorshipScheduleStatus::Song { slides }
                }
                Err(error) => {
                    let reason = error.to_string();
                    push_warning(
                        &mut warnings,
                        format!("Item {} \"{item_title}\" dilewati: {reason}", index + 1),
                    );
                    EasyWorshipScheduleStatus::Unreadable { reason }
                }
            }
        };
        items.push(EasyWorshipScheduleRow {
            position: index + 1,
            title: item_title,
            status,
        });
    }

    Ok(EasyWorshipSchedule {
        title,
        skipped_items: items.len() - songs.len(),
        songs,
        warnings,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    const TITLE: usize = 50;
    const AUTHOR: usize = 50;
    const WORDS: usize = 250;
    const FAVORITE: usize = 2;

    fn write_u16(data: &mut [u8], offset: usize, value: u16) {
        data[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    }

    fn write_u32(data: &mut [u8], offset: usize, value: u32) {
        data[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn build_table(records: &[Vec<u8>]) -> Vec<u8> {
        let record_size = TITLE + AUTHOR + WORDS + FAVORITE;
        let block_size = 4096usize;
        let records_per_block = (block_size - 6) / record_size;
        let blocks = records.len().div_ceil(records_per_block).max(1);
        let header_size = 2048usize;
        let mut data = vec![0u8; header_size + blocks * block_size];
        write_u16(&mut data, 0, record_size as u16);
        write_u16(&mut data, 2, header_size as u16);
        data[5] = 4;
        write_u32(&mut data, 6, records.len() as u32);
        write_u16(&mut data, 0x0c, blocks as u16);
        write_u16(&mut data, 0x0e, 1);
        write_u16(&mut data, 0x10, blocks as u16);
        write_u16(&mut data, 0x21, 4);
        write_u16(&mut data, 0x23, 1);
        data[0x39] = 12;
        for (index, (kind, size)) in [(1u8, TITLE), (1u8, AUTHOR), (12u8, WORDS), (3u8, FAVORITE)]
            .iter()
            .enumerate()
        {
            data[0x78 + index * 2] = *kind;
            data[0x79 + index * 2] = *size as u8;
        }
        for (index, record) in records.iter().enumerate() {
            let block = index / records_per_block;
            let within = index % records_per_block;
            let start = header_size + block * block_size + 6 + within * record_size;
            data[start..start + record_size].copy_from_slice(record);
        }
        data
    }

    fn build_val() -> Vec<u8> {
        let mut val = b"C:\\test\\Songs.DB\0".to_vec();
        for name in ["Title", "Author", "Words", "Favorite"] {
            val.extend_from_slice(name.as_bytes());
            val.push(0);
        }
        val
    }

    fn record(title: &str, author: &str, memo: &[u8], mb: &mut Vec<u8>) -> Vec<u8> {
        let mut record = vec![0u8; TITLE + AUTHOR + WORDS + FAVORITE];
        record[..title.len()].copy_from_slice(title.as_bytes());
        record[TITLE..TITLE + author.len()].copy_from_slice(author.as_bytes());
        let words = &mut record[TITLE + AUTHOR..TITLE + AUTHOR + WORDS];
        let leader = WORDS - MEMO_LEADER;
        if memo.len() <= leader {
            words[..memo.len()].copy_from_slice(memo);
            write_u32(words, leader + 4, memo.len() as u32);
        } else {
            let offset = 0x1000u32;
            if mb.len() < offset as usize + 4096 {
                mb.resize(offset as usize + 4096, 0);
            }
            let block = &mut mb[offset as usize..offset as usize + 4096];
            block[0] = 2;
            block[1] = 1;
            write_u32(block, 3, memo.len() as u32);
            block[9..9 + memo.len()].copy_from_slice(memo);
            write_u32(words, leader, offset | 0xff);
            write_u32(words, leader + 4, memo.len() as u32);
        }
        record[TITLE + AUTHOR + WORDS] = 0x80;
        record[TITLE + AUTHOR + WORDS + 1] = 0;
        record
    }

    fn sample_rtf() -> Vec<u8> {
        br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}{\colortbl;\red255\green0\blue0;}{\*\pnseclvl1\pndec}\pard\ql\plain\f0 Verse 1\par
Original fixture line one\par
Original fixture line two\par
Original fixture line three\par
Original fixture line four\par
\par
Chorus\par
Original fixture chorus\par
}".to_vec()
    }

    fn write_source(dir: &Path, table: &[u8], mb: &[u8], val: &[u8]) {
        fs::write(dir.join("Songs.DB"), table).unwrap();
        fs::write(dir.join("Songs.MB"), mb).unwrap();
        fs::write(dir.join("Songs.VAL"), val).unwrap();
    }

    #[test]
    fn reads_songs_from_folder_and_maps_slides() {
        let dir = TempDir::new().unwrap();
        let mut mb = Vec::new();
        let rtf = sample_rtf();
        let row = record("Fixture Song", "Fixture Author", &rtf, &mut mb);
        let table = build_table(&[row]);
        write_source(dir.path(), &table, &mb, &build_val());

        let library = read_library(dir.path().to_str().unwrap()).unwrap();
        assert_eq!(library.source_records, 1);
        assert_eq!(library.skipped_records, 0);
        assert_eq!(library.songs.len(), 1);
        let song = &library.songs[0];
        assert_eq!(song.title, "Fixture Song");
        assert_eq!(song.author.as_deref(), Some("Fixture Author"));
        assert_eq!(song.slides.len(), 2);
        assert_eq!(song.slides[0].tag_type, "verse");
        assert_eq!(song.slides[0].tag_label, "Verse 1");
        assert!(song.slides[0].content.contains("Original fixture line one"));
        assert_eq!(song.slides[1].tag_type, "chorus");
        assert_eq!(song.slides[1].content.trim(), "Original fixture chorus");
    }

    #[test]
    fn parses_rtf_escapes_and_unicode() {
        let lines =
            rtf_lines(br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}Caf\'e9 \u8212? ok\par Next\line Last}");
        assert_eq!(lines, vec!["Café — ok", "Next", "Last"]);
    }

    #[test]
    fn reads_type_three_memo_blocks() {
        let dir = TempDir::new().unwrap();
        let mut mb = vec![0u8; 4096];
        let offset = 0x1000usize;
        mb.resize(8192, 0);
        let rtf = sample_rtf();
        let length_units = rtf.len().div_ceil(16);
        let tail = rtf.len() - (length_units - 1) * 16;
        let block = &mut mb[offset..];
        block[0] = 3;
        block[1] = 64;
        let pointer = 12;
        block[pointer] = 21;
        block[pointer + 1] = length_units as u8;
        block[pointer + 4] = tail as u8;
        let data_start = offset + 21 * 16;
        mb[data_start..data_start + rtf.len()].copy_from_slice(&rtf);

        let row = {
            let mut record = vec![0u8; TITLE + AUTHOR + WORDS + FAVORITE];
            record[..12].copy_from_slice(b"Fixture Song");
            let words = &mut record[TITLE + AUTHOR..TITLE + AUTHOR + WORDS];
            let leader = WORDS - MEMO_LEADER;
            write_u32(words, leader, offset as u32);
            write_u32(words, leader + 4, rtf.len() as u32);
            record
        };
        let table = build_table(&[row]);
        write_source(dir.path(), &table, &mb, &build_val());

        let library = read_library(dir.path().to_str().unwrap()).unwrap();
        assert_eq!(library.songs.len(), 1);
        assert_eq!(library.songs[0].slides.len(), 2);
    }

    #[test]
    fn reads_dat_archive() {
        let dir = TempDir::new().unwrap();
        let mut mb = Vec::new();
        let rtf = sample_rtf();
        let row = record("Archive Song", "Archive Author", &rtf, &mut mb);
        let table = build_table(&[row]);
        let val = build_val();
        let path = dir.path().join("library.dat");
        let file = fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in [
            ("Data/Songs.DB", &table),
            ("Data/Songs.MB", &mb),
            ("Data/Songs.VAL", &val),
        ] {
            zip.start_file(name, options).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();

        let library = read_library(path.to_str().unwrap()).unwrap();
        assert_eq!(library.songs.len(), 1);
        assert_eq!(library.songs[0].title, "Archive Song");
    }

    #[test]
    fn rejects_inconsistent_record_size() {
        let mut mb = Vec::new();
        let row = record("Fixture Song", "Fixture Author", &sample_rtf(), &mut mb);
        let mut table = build_table(&[row]);
        table[0] = 10;
        let error = ParadoxTable::parse(&table).unwrap_err().to_string();
        assert!(error.contains("descriptor"));
    }

    #[test]
    #[ignore]
    fn probe_real_library_from_env() {
        let Ok(source) = std::env::var("ABW_EASYWORSHIP_SOURCE") else {
            eprintln!("ABW_EASYWORSHIP_SOURCE tidak diset; probe dilewati.");
            return;
        };
        let library = read_library(&source).unwrap();
        let slides: usize = library.songs.iter().map(|song| song.slides.len()).sum();
        println!(
            "records={} songs={} skipped={} slides={} warnings={}",
            library.source_records,
            library.songs.len(),
            library.skipped_records,
            slides,
            library.warnings.len()
        );
        assert!(library.source_records > 0);
        assert!(!library.songs.is_empty());
        assert!(library.songs.iter().all(|song| !song.slides.is_empty()));
    }

    #[test]
    #[ignore]
    fn probe_real_import_from_env() {
        let Ok(source) = std::env::var("ABW_EASYWORSHIP_SOURCE") else {
            eprintln!("ABW_EASYWORSHIP_SOURCE tidak diset; probe dilewati.");
            return;
        };
        let library = read_library(&source).unwrap();
        let unique: std::collections::HashSet<String> = library
            .songs
            .iter()
            .map(|song| song.title.trim().to_lowercase())
            .collect();
        let dir = TempDir::new().unwrap();
        let paths =
            crate::paths::DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
        let service = crate::service::WorshipService::open(paths).unwrap();
        let report = service
            .import_easyworship_songs(&library.songs, true)
            .unwrap();
        println!(
            "parsed={} unique={} imported={} duplicates={} invalid={} warnings={}",
            library.songs.len(),
            unique.len(),
            report.imported,
            report.duplicates,
            report.invalid,
            report.warnings.len()
        );
        assert_eq!(report.imported, unique.len());
        assert_eq!(
            report.duplicates,
            library.songs.len().saturating_sub(unique.len())
        );
        assert_eq!(report.invalid, 0);
        service.shutdown();
    }

    #[test]
    fn labels_are_not_lyrics() {
        assert_eq!(label_tag("Verse 1"), Some("verse"));
        assert_eq!(label_tag("CHORUS 2"), Some("chorus"));
        assert_eq!(label_tag("Pre-Chorus"), Some("pre_chorus"));
        assert_eq!(label_tag("Chorus of angels"), None);
        assert_eq!(label_tag("Come to my soul"), None);
    }

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    fn put_text(record: &mut [u8], offset: usize, value: &str, width: usize) {
        let bytes = value.as_bytes();
        let len = bytes.len().min(width - 1);
        record[offset..offset + len].copy_from_slice(&bytes[..len]);
    }

    type EwsFixtureEntry<'a> = (u8, &'a str, &'a str, &'a str, Option<&'a [u8]>);

    fn build_ews(entries: &[EwsFixtureEntry<'_>]) -> Vec<u8> {
        let header_len = 0x3E;
        let table_end = header_len + entries.len() * 0x718;
        let mut records = Vec::new();
        let mut blobs = Vec::new();
        let mut cursor = table_end;
        for (raw_type, title, author, file_name, rtf) in entries {
            let mut record = vec![0u8; 0x718];
            put_text(&mut record, 0, title, 51);
            put_text(&mut record, 0x33, file_name, 51);
            put_text(&mut record, 0x133, author, 51);
            put_text(&mut record, 0x166, "Public Domain (fixture)", 51);
            record[0x334] = *raw_type;
            if let Some(rtf) = rtf {
                record[0x320..0x324].copy_from_slice(&(cursor as u32).to_le_bytes());
                let compressed = zlib(rtf);
                cursor += 4 + compressed.len();
                let mut blob = Vec::with_capacity(4 + compressed.len());
                blob.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
                blob.extend_from_slice(&compressed);
                blobs.push(blob);
            }
            records.push(record);
        }
        let mut data = Vec::new();
        data.extend_from_slice(b"EasyWorship Schedule File Version ");
        data.extend_from_slice(b"   5");
        data.extend_from_slice(&[0x00, 0x1a]);
        data.extend_from_slice(&5.0f64.to_le_bytes());
        data.extend_from_slice(&5.0f64.to_le_bytes());
        data.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        data.extend_from_slice(&0x718u16.to_le_bytes());
        assert_eq!(data.len(), header_len);
        for record in records {
            data.extend_from_slice(&record);
        }
        for blob in blobs {
            data.extend_from_slice(&blob);
        }
        data
    }

    const FIXTURE_RTF: &[u8] = br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}Verse 1\par Original fixture line one\par Original fixture line two\par\par Chorus\par Original fixture chorus\par}";

    fn write_fixture(dir: &TempDir, name: &str, data: &[u8]) -> std::path::PathBuf {
        let path = dir.path().join(name);
        fs::write(&path, data).unwrap();
        path
    }

    #[test]
    fn reads_song_items_from_ews() {
        let dir = TempDir::new().unwrap();
        let data = build_ews(&[(1, "Fixture Song", "Fixture Author", "", Some(FIXTURE_RTF))]);
        let path = write_fixture(&dir, "Fixture Schedule.ews", &data);
        let schedule = read_schedule(path.to_str().unwrap()).unwrap();
        assert_eq!(schedule.title, "Fixture Schedule");
        assert_eq!(schedule.songs.len(), 1);
        assert_eq!(schedule.skipped_items, 0);
        let song = &schedule.songs[0];
        assert_eq!(song.title, "Fixture Song");
        assert_eq!(song.author.as_deref(), Some("Fixture Author"));
        assert_eq!(song.slides.len(), 2);
        assert!(song.slides[0].content.contains("Original fixture line one"));
        assert_eq!(song.slides[1].tag_type, "chorus");
    }

    #[test]
    fn reports_unsupported_ews_items_without_guessing() {
        let dir = TempDir::new().unwrap();
        let data = build_ews(&[
            (1, "Fixture Song", "Fixture Author", "", Some(FIXTURE_RTF)),
            (3, "Talk Slides", "", "talk.ppt", None),
        ]);
        let path = write_fixture(&dir, "Mixed.ews", &data);
        let schedule = read_schedule(path.to_str().unwrap()).unwrap();
        assert_eq!(schedule.songs.len(), 1);
        assert_eq!(schedule.skipped_items, 1);
        assert!(schedule
            .warnings
            .iter()
            .any(|warning| warning.contains("PowerPoint")));
    }

    #[test]
    fn classifies_ews_rows_and_continues_after_damaged_lyrics() {
        let dir = TempDir::new().unwrap();
        let mut data = build_ews(&[
            (1, "Opening", "", "", Some(FIXTURE_RTF)),
            (2, "Synthetic reference", "", "", None),
            (4, "Synthetic media", "", "demo.mp4", None),
            (1, "Damaged lyric", "", "", Some(FIXTURE_RTF)),
            (1, "Closing", "", "", Some(FIXTURE_RTF)),
        ]);
        let damaged_record = EWS_HEADER_BYTES + 3 * EWS_RECORD_SIZE;
        let offset = u32::from_le_bytes(
            data[damaged_record + 0x320..damaged_record + 0x324]
                .try_into()
                .unwrap(),
        ) as usize;
        // Invalidate the ZLIB header without shifting the next lyric record.
        data[offset + 4..offset + 6].fill(0xff);
        let path = write_fixture(&dir, "Synthetic.ews", &data);
        let preview = read_schedule(path.to_str().unwrap()).unwrap();

        assert_eq!(
            preview
                .songs
                .iter()
                .map(|song| song.title.as_str())
                .collect::<Vec<_>>(),
            ["Opening", "Closing"]
        );
        assert_eq!(preview.skipped_items, 3);
        assert_eq!(
            preview
                .items
                .iter()
                .map(|item| (item.position, item.title.as_str()))
                .collect::<Vec<_>>(),
            [
                (1, "Opening"),
                (2, "Synthetic reference"),
                (3, "Synthetic media"),
                (4, "Damaged lyric"),
                (5, "Closing"),
            ]
        );
        assert_eq!(
            preview.items[0].status,
            EasyWorshipScheduleStatus::Song { slides: 2 }
        );
        assert_eq!(
            preview.items[1].status,
            EasyWorshipScheduleStatus::Unsupported { kind: "Alkitab" }
        );
        assert_eq!(
            preview.items[2].status,
            EasyWorshipScheduleStatus::Unsupported { kind: "Media" }
        );
        assert!(matches!(
            &preview.items[3].status,
            EasyWorshipScheduleStatus::Unreadable { reason }
                if reason.contains("tidak dapat didekompresi")
        ));
        assert_eq!(
            preview.items[4].status,
            EasyWorshipScheduleStatus::Song { slides: 2 }
        );
        assert_eq!(fs::read(path).unwrap(), data);
    }

    #[test]
    fn includes_rows_beyond_the_ews_warning_log_limit() {
        let dir = TempDir::new().unwrap();
        let data = build_ews(&vec![
            (2, "Synthetic reference", "", "", None);
            MAX_WARNINGS + 8
        ]);
        let path = write_fixture(&dir, "Long Schedule.ews", &data);
        let preview = read_schedule(path.to_str().unwrap()).unwrap();
        assert_eq!(preview.skipped_items, MAX_WARNINGS + 8);
        assert_eq!(preview.items.last().unwrap().position, MAX_WARNINGS + 8);
        assert!(preview.songs.is_empty());
        assert_eq!(preview.warnings.len(), MAX_WARNINGS + 1);
        assert_eq!(
            preview.warnings.last().unwrap(),
            "Peringatan lain disembunyikan."
        );
    }

    #[test]
    #[ignore]
    fn probe_real_ews_from_env() {
        let Ok(source) = std::env::var("ABW_EWS_SOURCE") else {
            eprintln!("ABW_EWS_SOURCE tidak diset; probe dilewati.");
            return;
        };
        let schedule = read_schedule(&source).unwrap();
        println!(
            "title={} songs={} skipped={} warnings={} slides={}",
            schedule.title,
            schedule.songs.len(),
            schedule.skipped_items,
            schedule.warnings.len(),
            schedule
                .songs
                .iter()
                .map(|song| song.slides.len())
                .sum::<usize>()
        );
        assert!(!schedule.songs.is_empty());
        assert!(schedule.songs.iter().all(|song| !song.slides.is_empty()));
    }

    #[test]
    fn rejects_invalid_or_truncated_ews() {
        let dir = TempDir::new().unwrap();
        let path = write_fixture(&dir, "bad.ews", b"not a schedule");
        assert!(read_schedule(path.to_str().unwrap()).is_err());
        let mut data = build_ews(&[(1, "Fixture Song", "", "", Some(FIXTURE_RTF))]);
        data.truncate(0x3E + 0x100);
        let path = write_fixture(&dir, "truncated.ews", &data);
        assert!(read_schedule(path.to_str().unwrap()).is_err());
    }
}
