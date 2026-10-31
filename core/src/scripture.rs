use crate::error::{new_id, now_iso, AppError, AppResult};
use crate::models::{
    BibleBook, BibleVerseDisplay, BibleVersionSummary, ScriptureItemSnapshot, ScriptureResult,
    SnapshotSlide, TextStyleOverride,
};
use flate2::read::ZlibDecoder;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::Path;

const MAX_BIBLE_BYTES: u64 = 200 * 1024 * 1024;
const EWB_MAGIC: &[u8] = b"EasyWorship Bible Text";
const EWB_VERSION: u16 = 538;
const EWB_BOOK_COUNT: usize = 66;
const EWB_RECORD_SIZE: usize = 224;
const EWB_MAX_TEXT_BYTES: usize = 32 * 1024 * 1024;
const EWB_MAX_WARNINGS: usize = 40;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BibleMetadata {
    pub code: String,
    pub name: String,
    pub language: String,
    pub copyright: String,
    pub license: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EwbPreview {
    pub abbreviation: String,
    pub language: String,
    pub book_count: usize,
    pub verse_count: usize,
    pub warnings: Vec<String>,
}

// Record order in .ewb follows the 66-book Protestant canon. The file stores
// verse counts and zlib blocks per index, not book names, so the canonical
// code/name must come from this table.
const EWB_BOOKS: [(&str, &str, &str); EWB_BOOK_COUNT] = [
    ("GEN", "Kejadian", "Genesis"),
    ("EXO", "Keluaran", "Exodus"),
    ("LEV", "Imamat", "Leviticus"),
    ("NUM", "Bilangan", "Numbers"),
    ("DEU", "Ulangan", "Deuteronomy"),
    ("JOS", "Yosua", "Joshua"),
    ("JDG", "Hakim-Hakim", "Judges"),
    ("RUT", "Rut", "Ruth"),
    ("1SA", "1 Samuel", "1 Samuel"),
    ("2SA", "2 Samuel", "2 Samuel"),
    ("1KI", "1 Raja-Raja", "1 Kings"),
    ("2KI", "2 Raja-Raja", "2 Kings"),
    ("1CH", "1 Tawarikh", "1 Chronicles"),
    ("2CH", "2 Tawarikh", "2 Chronicles"),
    ("EZR", "Ezra", "Ezra"),
    ("NEH", "Nehemia", "Nehemiah"),
    ("EST", "Ester", "Esther"),
    ("JOB", "Ayub", "Job"),
    ("PSA", "Mazmur", "Psalms"),
    ("PRO", "Amsal", "Proverbs"),
    ("ECC", "Pengkhotbah", "Ecclesiastes"),
    ("SOL", "Kidung Agung", "Song of Solomon"),
    ("ISA", "Yesaya", "Isaiah"),
    ("JER", "Yeremia", "Jeremiah"),
    ("LAM", "Ratapan", "Lamentations"),
    ("EZE", "Yehezkiel", "Ezekiel"),
    ("DAN", "Daniel", "Daniel"),
    ("HOS", "Hosea", "Hosea"),
    ("JOE", "Yoel", "Joel"),
    ("AMO", "Amos", "Amos"),
    ("OBA", "Obaja", "Obadiah"),
    ("JON", "Yunus", "Jonah"),
    ("MIC", "Mikha", "Micah"),
    ("NAH", "Nahum", "Nahum"),
    ("HAB", "Habakuk", "Habakkuk"),
    ("ZEP", "Zefanya", "Zephaniah"),
    ("HAG", "Hagai", "Haggai"),
    ("ZEC", "Zakharia", "Zechariah"),
    ("MAL", "Maleakhi", "Malachi"),
    ("MAT", "Matius", "Matthew"),
    ("MAR", "Markus", "Mark"),
    ("LUK", "Lukas", "Luke"),
    ("JOH", "Yohanes", "John"),
    ("ACT", "Kisah Para Rasul", "Acts"),
    ("ROM", "Roma", "Romans"),
    ("1CO", "1 Korintus", "1 Corinthians"),
    ("2CO", "2 Korintus", "2 Corinthians"),
    ("GAL", "Galatia", "Galatians"),
    ("EPH", "Efesus", "Ephesians"),
    ("PHI", "Filipi", "Philippians"),
    ("COL", "Kolose", "Colossians"),
    ("1TH", "1 Tesalonika", "1 Thessalonians"),
    ("2TH", "2 Tesalonika", "2 Thessalonians"),
    ("1TI", "1 Timotius", "1 Timothy"),
    ("2TI", "2 Timotius", "2 Timothy"),
    ("TIT", "Titus", "Titus"),
    ("PHM", "Filemon", "Philemon"),
    ("HEB", "Ibrani", "Hebrews"),
    ("JAM", "Yakobus", "James"),
    ("1PE", "1 Petrus", "1 Peter"),
    ("2PE", "2 Petrus", "2 Peter"),
    ("1JO", "1 Yohanes", "1 John"),
    ("2JO", "2 Yohanes", "2 John"),
    ("3JO", "3 Yohanes", "3 John"),
    ("JUD", "Yudas", "Jude"),
    ("REV", "Wahyu", "Revelation"),
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BibleImport {
    #[serde(rename = "format_version", alias = "formatVersion")]
    format_version: u32,
    translation: TranslationImport,
    books: Vec<BookImport>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TranslationImport {
    code: String,
    name: String,
    language: String,
    copyright: String,
    license: String,
    source: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BookImport {
    code: String,
    name: String,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    canon_order: i64,
    chapters: Vec<ChapterImport>,
}

#[derive(Debug, Deserialize)]
struct ChapterImport {
    chapter: i64,
    verses: Vec<VerseImport>,
}

#[derive(Debug, Deserialize)]
struct VerseImport {
    verse: i64,
    text: String,
}

fn version_from_row(row: &Row<'_>) -> rusqlite::Result<BibleVersionSummary> {
    Ok(BibleVersionSummary {
        id: row.get(0)?,
        code: row.get(1)?,
        name: row.get(2)?,
        language: row.get(3)?,
        copyright: row.get(4)?,
        license: row.get(5)?,
        source: row.get(6)?,
        imported_at: row.get(7)?,
        book_count: row.get(8)?,
        verse_count: row.get(9)?,
    })
}

pub fn list_versions(conn: &Connection) -> AppResult<Vec<BibleVersionSummary>> {
    let mut stmt = conn.prepare(
        "SELECT v.id, v.code, v.name, v.language, v.copyright, v.license, v.source, v.imported_at,
                (SELECT COUNT(*) FROM bible_books b WHERE b.version_id = v.id),
                (SELECT COUNT(*) FROM bible_verses x WHERE x.version_id = v.id)
         FROM bible_versions v ORDER BY v.name COLLATE NOCASE",
    )?;
    let rows = stmt.query_map([], version_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get_version(conn: &Connection, id: &str) -> AppResult<BibleVersionSummary> {
    conn.query_row(
        "SELECT v.id, v.code, v.name, v.language, v.copyright, v.license, v.source, v.imported_at,
                (SELECT COUNT(*) FROM bible_books b WHERE b.version_id = v.id),
                (SELECT COUNT(*) FROM bible_verses x WHERE x.version_id = v.id)
         FROM bible_versions v WHERE v.id = ?1",
        [id],
        version_from_row,
    )
    .optional()?
    .ok_or_else(|| AppError::msg("Versi Alkitab tidak ditemukan. Impor ulang versi tersebut."))
}

pub fn delete_version(conn: &Connection, id: &str) -> AppResult<()> {
    let affected = conn.execute("DELETE FROM bible_versions WHERE id = ?1", [id])?;
    if affected == 0 {
        return Err(AppError::msg("Versi Alkitab tidak ditemukan."));
    }
    Ok(())
}

pub fn import_json(
    conn: &mut Connection,
    source_path: &str,
    license_confirmed: bool,
) -> AppResult<BibleVersionSummary> {
    if !license_confirmed {
        return Err(AppError::msg(
            "Impor Alkitab memerlukan konfirmasi bahwa Anda memiliki hak menggunakan teks dan metadata lisensinya.",
        ));
    }
    let path = Path::new(source_path);
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("json"))
        != Some(true)
    {
        return Err(AppError::msg(
            "Impor Alkitab saat ini hanya mendukung file JSON schema versi 1.",
        ));
    }
    let metadata = fs::metadata(path).map_err(|_| {
        AppError::msg(format!(
            "File Alkitab tidak ditemukan: {}. Pilih file JSON yang benar.",
            path.display()
        ))
    })?;
    if metadata.len() > 200 * 1024 * 1024 {
        return Err(AppError::msg(
            "File Alkitab terlalu besar (maksimal 200 MB).",
        ));
    }
    let raw = fs::read_to_string(path).map_err(|e| {
        AppError::msg(format!(
            "File Alkitab tidak dapat dibaca sebagai UTF-8: {e}."
        ))
    })?;
    let imported: BibleImport = serde_json::from_str(&raw)
        .map_err(|e| AppError::msg(format!("JSON Alkitab tidak valid: {e}.")))?;
    if imported.format_version != 1 {
        return Err(AppError::msg(format!(
            "Versi schema Alkitab {} belum didukung (didukung: 1).",
            imported.format_version
        )));
    }
    insert_import(conn, imported.translation, imported.books)
}

fn insert_import(
    conn: &mut Connection,
    meta: TranslationImport,
    books: Vec<BookImport>,
) -> AppResult<BibleVersionSummary> {
    for (label, value) in [
        ("kode", &meta.code),
        ("nama terjemahan", &meta.name),
        ("bahasa", &meta.language),
        ("hak cipta", &meta.copyright),
        ("lisensi", &meta.license),
        ("sumber", &meta.source),
    ] {
        if value.trim().is_empty() {
            return Err(AppError::msg(format!(
                "Metadata {label} wajib diisi. Paket Alkitab tanpa metadata lisensi ditolak."
            )));
        }
    }
    let code = meta.code.trim().to_uppercase();
    if !code
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        || code.len() > 24
    {
        return Err(AppError::msg(
            "Kode versi hanya boleh huruf, angka, garis bawah, atau tanda hubung (maksimal 24).",
        ));
    }
    if books.is_empty() {
        return Err(AppError::msg("Paket Alkitab tidak memiliki kitab."));
    }
    if books.len() > 100 {
        return Err(AppError::msg("Paket Alkitab melebihi 100 kitab."));
    }
    if conn
        .query_row(
            "SELECT id FROM bible_versions WHERE code = ?1",
            [&code],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .is_some()
    {
        return Err(AppError::msg(format!(
            "Versi Alkitab dengan kode {code} sudah diimpor. Hapus versi lama terlebih dahulu."
        )));
    }

    let mut total_verses = 0usize;
    let mut book_codes = HashSet::new();
    for book in &books {
        if book.code.trim().is_empty() || book.name.trim().is_empty() {
            return Err(AppError::msg("Setiap kitab harus memiliki kode dan nama."));
        }
        if !book_codes.insert(book.code.trim().to_uppercase()) {
            return Err(AppError::msg(format!("Kode kitab duplikat: {}", book.code)));
        }
        if book.chapters.is_empty() {
            return Err(AppError::msg(format!(
                "Kitab {} tidak memiliki pasal.",
                book.name
            )));
        }
        for chapter in &book.chapters {
            if chapter.chapter < 1 || chapter.chapter > 1000 {
                return Err(AppError::msg(format!(
                    "Nomor pasal tidak valid di kitab {}.",
                    book.name
                )));
            }
            if chapter.verses.is_empty() {
                return Err(AppError::msg(format!(
                    "Pasal {} di kitab {} tidak memiliki ayat.",
                    chapter.chapter, book.name
                )));
            }
            let mut seen = HashSet::new();
            for verse in &chapter.verses {
                if verse.verse < 1 || verse.verse > 1000 {
                    return Err(AppError::msg(format!(
                        "Nomor ayat tidak valid di {} {}.",
                        book.name, chapter.chapter
                    )));
                }
                if !seen.insert(verse.verse) {
                    return Err(AppError::msg(format!(
                        "Ayat duplikat di {} {}:{}.",
                        book.name, chapter.chapter, verse.verse
                    )));
                }
                if verse.text.trim().is_empty() {
                    return Err(AppError::msg(format!(
                        "Teks ayat kosong di {} {}:{}.",
                        book.name, chapter.chapter, verse.verse
                    )));
                }
                if verse.text.chars().count() > 50_000 {
                    return Err(AppError::msg("Teks ayat melebihi 50.000 karakter."));
                }
                total_verses += 1;
            }
        }
    }
    if total_verses > 150_000 {
        return Err(AppError::msg("Paket Alkitab melebihi 150.000 ayat."));
    }

    let version_id = new_id();
    let now = now_iso();
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO bible_versions(id, code, name, language, copyright, license, source, imported_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            version_id,
            code,
            meta.name.trim(),
            meta.language.trim(),
            meta.copyright.trim(),
            meta.license.trim(),
            meta.source.trim(),
            now
        ],
    )?;
    for (book_index, book) in books.iter().enumerate() {
        let book_id = new_id();
        let canon = if book.canon_order > 0 {
            book.canon_order
        } else {
            (book_index + 1) as i64
        };
        let aliases = if book.aliases.is_empty() {
            serde_json::to_string(&vec![book.name.clone(), book.code.clone()])?
        } else {
            serde_json::to_string(&book.aliases)?
        };
        tx.execute(
            "INSERT INTO bible_books(id, version_id, book_code, name, aliases_json, canon_order)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                book_id,
                version_id,
                book.code.trim().to_uppercase(),
                book.name.trim(),
                aliases,
                canon
            ],
        )?;
        for chapter in &book.chapters {
            for verse in &chapter.verses {
                tx.execute(
                    "INSERT INTO bible_verses(id, version_id, book_id, chapter, verse, text)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        new_id(),
                        version_id,
                        book_id,
                        chapter.chapter,
                        verse.verse,
                        verse.text.trim()
                    ],
                )?;
            }
        }
    }
    tx.commit()?;
    get_version(conn, &version_id)
}

struct ParsedEwb {
    abbreviation: String,
    language: String,
    books: Vec<BookImport>,
    warnings: Vec<String>,
}

fn ewb_warn(warnings: &mut Vec<String>, message: String) {
    if warnings.len() < EWB_MAX_WARNINGS {
        warnings.push(message);
    } else if warnings.len() == EWB_MAX_WARNINGS {
        warnings.push("Peringatan lain disembunyikan.".into());
    }
}

fn decode_cp1252(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| crate::easyworship::cp1252_char(*byte))
        .collect()
}

fn decode_cp1252_cstr(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    decode_cp1252(&bytes[..end]).trim().to_string()
}

fn decompress_zlib_block(data: &[u8], limit: usize, label: &str) -> AppResult<Vec<u8>> {
    let decoder = ZlibDecoder::new(data);
    let mut output = Vec::new();
    decoder
        .take(limit as u64 + 1)
        .read_to_end(&mut output)
        .map_err(|error| AppError::msg(format!("{label} tidak dapat didekompresi: {error}.")))?;
    if output.len() > limit {
        return Err(AppError::msg(format!(
            "{label} melebihi batas ukuran hasil dekompresi."
        )));
    }
    Ok(output)
}

pub fn preview_ewb(source_path: &str) -> AppResult<EwbPreview> {
    let parsed = parse_ewb(source_path)?;
    let verse_count = parsed
        .books
        .iter()
        .flat_map(|book| book.chapters.iter())
        .map(|chapter| chapter.verses.len())
        .sum();
    Ok(EwbPreview {
        abbreviation: parsed.abbreviation,
        language: parsed.language,
        book_count: parsed.books.len(),
        verse_count,
        warnings: parsed.warnings,
    })
}

pub fn import_ewb(
    conn: &mut Connection,
    source_path: &str,
    metadata: BibleMetadata,
    license_confirmed: bool,
) -> AppResult<BibleVersionSummary> {
    if !license_confirmed {
        return Err(AppError::msg(
            "Impor Alkitab memerlukan konfirmasi bahwa Anda memiliki hak menggunakan teks dan metadata lisensinya.",
        ));
    }
    let parsed = parse_ewb(source_path)?;
    let language = if metadata.language.trim().is_empty() {
        parsed.language
    } else {
        metadata.language
    };
    insert_import(
        conn,
        TranslationImport {
            code: metadata.code,
            name: metadata.name,
            language,
            copyright: metadata.copyright,
            license: metadata.license,
            source: metadata.source,
        },
        parsed.books,
    )
}

fn parse_ewb(source_path: &str) -> AppResult<ParsedEwb> {
    let path = Path::new(source_path);
    if path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case("ewb"))
        != Some(true)
    {
        return Err(AppError::msg(
            "Impor Alkitab EasyWorship hanya mendukung berkas berekstensi .ewb.",
        ));
    }
    let metadata = fs::metadata(path)
        .map_err(|_| AppError::msg(format!("File Alkitab tidak ditemukan: {}.", path.display())))?;
    if metadata.len() > MAX_BIBLE_BYTES {
        return Err(AppError::msg(
            "File Alkitab terlalu besar (maksimal 200 MB).",
        ));
    }
    let data = fs::read(path)
        .map_err(|error| AppError::msg(format!("File Alkitab tidak dapat dibaca: {error}.")))?;
    parse_ewb_bytes(&data)
}

fn parse_ewb_bytes(data: &[u8]) -> AppResult<ParsedEwb> {
    if data.len() < 28 + EWB_RECORD_SIZE * EWB_BOOK_COUNT + 12 {
        return Err(AppError::msg(
            "File .ewb terlalu pendek atau tidak lengkap.",
        ));
    }
    if !data.starts_with(EWB_MAGIC) {
        return Err(AppError::msg(
            "Berkas ini bukan Alkitab EasyWorship (.ewb): header tidak dikenali.",
        ));
    }
    let version = read_u16_le(data, 22);
    if version != EWB_VERSION {
        return Err(AppError::msg(format!(
            "Versi .ewb {version} belum didukung (didukung: {EWB_VERSION})."
        )));
    }
    let meta_len = read_u32_le(data, 24) as usize;
    if !(4..=4096).contains(&meta_len) {
        return Err(AppError::msg("Metadata .ewb tidak valid."));
    }
    let table_offset = 28usize
        .checked_add(meta_len)
        .ok_or_else(|| AppError::msg("Metadata .ewb tidak valid."))?;
    let table_end = table_offset
        .checked_add(EWB_RECORD_SIZE * EWB_BOOK_COUNT)
        .ok_or_else(|| AppError::msg("Struktur .ewb tidak valid."))?;
    if table_end + 4 > data.len() {
        return Err(AppError::msg(
            "Tabel kitab .ewb terpotong; berkas tidak dapat diimpor.",
        ));
    }
    let language = decode_cp1252_cstr(&data[28 + 4..table_offset]);

    let marker_len = read_u32_le(data, table_end) as usize;
    if marker_len == 0 || marker_len > 4096 || table_end + 4 + marker_len > data.len() {
        return Err(AppError::msg("Penanda versi .ewb tidak valid."));
    }
    let marker = decompress_zlib_block(
        &data[table_end + 4..table_end + 4 + marker_len],
        4096,
        "Penanda versi .ewb",
    )?;
    let marker = decode_cp1252_cstr(&marker);
    let abbreviation = marker
        .strip_prefix("ezFree")
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| AppError::msg("Penanda versi .ewb tidak dikenali."))?
        .to_uppercase();
    let text_start = table_end + 4 + marker_len;

    let mut warnings = Vec::new();
    let mut books = Vec::with_capacity(EWB_BOOK_COUNT);
    for (index, (code, name, english)) in EWB_BOOKS.iter().enumerate() {
        let record = table_offset + index * EWB_RECORD_SIZE;
        let chapter_count = data[record + 0x33] as usize;
        if !(1..=150).contains(&chapter_count) {
            return Err(AppError::msg(format!(
                "Jumlah pasal {} pada kitab {name} tidak valid.",
                chapter_count
            )));
        }
        let declared = &data[record + 0x34..record + 0x34 + chapter_count];
        let offset = read_u32_le(data, record + 0xD0) as usize;
        let block_len = read_u32_le(data, record + 0xD8) as usize;
        if block_len < 10 || offset < text_start {
            return Err(AppError::msg(format!(
                "Blok teks kitab {name} pada .ewb tidak valid."
            )));
        }
        let end = offset
            .checked_add(block_len)
            .ok_or_else(|| AppError::msg(format!("Blok teks kitab {name} tidak valid.")))?;
        if end > data.len() {
            return Err(AppError::msg(format!(
                "Blok teks kitab {name} melewati akhir berkas .ewb."
            )));
        }
        let trailer_len = read_u32_le(data, end - 6) as usize;
        let text = decompress_zlib_block(
            &data[offset..end - 10],
            EWB_MAX_TEXT_BYTES,
            &format!("Teks kitab {name}"),
        )?;
        if trailer_len != text.len() {
            ewb_warn(
                &mut warnings,
                format!(
                    "{name}: panjang teks {} tidak cocok dengan metadata {}.",
                    text.len(),
                    trailer_len
                ),
            );
        }
        let chapters = parse_ewb_text(
            &decode_cp1252(&text),
            name,
            chapter_count,
            declared,
            &mut warnings,
        )?;
        books.push(BookImport {
            code: (*code).to_string(),
            name: (*name).to_string(),
            aliases: vec![(*english).to_string(), (*code).to_string()],
            canon_order: (index + 1) as i64,
            chapters,
        });
    }
    Ok(ParsedEwb {
        abbreviation,
        language,
        books,
        warnings,
    })
}

fn parse_ewb_text(
    text: &str,
    book_name: &str,
    declared_chapters: usize,
    declared_verses: &[u8],
    warnings: &mut Vec<String>,
) -> AppResult<Vec<ChapterImport>> {
    let mut chapters: BTreeMap<i64, BTreeMap<i64, String>> = BTreeMap::new();
    let mut last_key: Option<(i64, i64)> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Some((chapter, verse, body)) = parse_ewb_verse_line(line) else {
            if let Some(key) = last_key {
                if let Some(previous) = chapters
                    .get_mut(&key.0)
                    .and_then(|verses| verses.get_mut(&key.1))
                {
                    previous.push(' ');
                    previous.push_str(line);
                    continue;
                }
            }
            ewb_warn(
                warnings,
                format!("{book_name}: baris tanpa format pasal:ayat dilewati."),
            );
            continue;
        };
        if !(1..=1000).contains(&chapter) || !(1..=1000).contains(&verse) {
            ewb_warn(
                warnings,
                format!("{book_name}: nomor {chapter}:{verse} di luar batas dan dilewati."),
            );
            continue;
        }
        let body = body.trim();
        if body.is_empty() {
            ewb_warn(
                warnings,
                format!("{book_name} {chapter}:{verse}: teks kosong dilewati."),
            );
            continue;
        }
        let entry = chapters
            .entry(chapter)
            .or_default()
            .entry(verse)
            .or_default();
        if entry.is_empty() {
            entry.push_str(body);
        } else {
            entry.push(' ');
            entry.push_str(body);
            ewb_warn(
                warnings,
                format!("{book_name} {chapter}:{verse}: ayat ganda digabungkan."),
            );
        }
        last_key = Some((chapter, verse));
    }
    if chapters.is_empty() {
        return Err(AppError::msg(format!(
            "Kitab {book_name} tidak memiliki ayat yang dapat dibaca."
        )));
    }
    if chapters.len() != declared_chapters {
        ewb_warn(
            warnings,
            format!(
                "{book_name}: {} pasal terbaca, metadata .ewb menyatakan {declared_chapters}.",
                chapters.len()
            ),
        );
    }
    let mut result = Vec::with_capacity(chapters.len());
    for (chapter, verses) in chapters {
        let actual = verses.len();
        if let Some(declared) = declared_verses.get((chapter - 1) as usize) {
            if *declared as usize != actual {
                ewb_warn(
                    warnings,
                    format!(
                        "{book_name} {chapter}: {actual} ayat terbaca, metadata .ewb menyatakan {declared}."
                    ),
                );
            }
        }
        result.push(ChapterImport {
            chapter,
            verses: verses
                .into_iter()
                .map(|(verse, text)| VerseImport { verse, text })
                .collect(),
        });
    }
    Ok(result)
}

fn parse_ewb_verse_line(line: &str) -> Option<(i64, i64, &str)> {
    let (reference, body) = line.split_once(' ')?;
    let (chapter, verse) = reference.split_once(':')?;
    Some((chapter.parse().ok()?, verse.parse().ok()?, body))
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

fn aliases_from_json(raw: &str) -> Vec<String> {
    serde_json::from_str(raw).unwrap_or_default()
}

fn book_from_row(row: &Row<'_>) -> rusqlite::Result<BibleBook> {
    let aliases_json: String = row.get(4)?;
    Ok(BibleBook {
        id: row.get(0)?,
        version_id: row.get(1)?,
        book_code: row.get(2)?,
        name: row.get(3)?,
        aliases: aliases_from_json(&aliases_json),
        canon_order: row.get(5)?,
    })
}

pub fn list_books(conn: &Connection, version_id: &str) -> AppResult<Vec<BibleBook>> {
    let mut stmt = conn.prepare(
        "SELECT id, version_id, book_code, name, aliases_json, canon_order
         FROM bible_books WHERE version_id = ?1 ORDER BY canon_order, name",
    )?;
    let rows = stmt.query_map([version_id], book_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn autocomplete_books(
    conn: &Connection,
    version_id: &str,
    query: &str,
    limit: usize,
) -> AppResult<Vec<BibleBook>> {
    let books = list_books(conn, version_id)?;
    let needle = compact(query);
    let mut results = Vec::new();
    for book in books {
        let names = std::iter::once(&book.name)
            .chain(book.aliases.iter())
            .chain(std::iter::once(&book.book_code));
        let matched =
            needle.is_empty() || names.clone().any(|name| compact(name).starts_with(&needle));
        if matched {
            results.push(book);
        }
        if results.len() >= limit {
            break;
        }
    }
    Ok(results)
}

fn compact(value: &str) -> String {
    value
        .to_lowercase()
        .replace(['.', '–', '—'], "")
        .split_whitespace()
        .collect::<String>()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedRange {
    pub start_chapter: i64,
    pub start_verse: Option<i64>,
    pub end_chapter: i64,
    pub end_verse: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct ParsedBook {
    pub book_id: String,
    pub book_code: String,
    pub book_name: String,
    pub ranges: Vec<ParsedRange>,
}

#[derive(Debug, Clone)]
pub struct ParsedReference {
    pub parts: Vec<ParsedBook>,
}

fn parse_positive(value: &str, what: &str) -> Result<i64, String> {
    if value.is_empty() || !value.chars().all(|c| c.is_ascii_digit()) {
        return Err(format!("{what} harus berupa angka."));
    }
    let number = value
        .parse::<i64>()
        .map_err(|_| format!("{what} tidak valid."))?;
    if !(1..=1000).contains(&number) {
        return Err(format!("{what} harus antara 1 dan 1000."));
    }
    Ok(number)
}

fn parse_verse_spec(chapter: i64, spec: &str) -> Result<ParsedRange, String> {
    if spec.is_empty() {
        return Err("Sebutkan ayat setelah tanda titik dua, misalnya Yohanes 3:16.".into());
    }
    if let Some((start, end)) = spec.split_once('-') {
        let start_verse = parse_positive(start, "Ayat awal")?;
        if end.is_empty() {
            return Err("Ayat akhir setelah tanda hubung tidak boleh kosong.".into());
        }
        if let Some((end_chapter_raw, end_verse_raw)) = end.split_once(':') {
            let end_chapter = parse_positive(end_chapter_raw, "Pasal akhir")?;
            let end_verse = parse_positive(end_verse_raw, "Ayat akhir")?;
            if end_chapter < chapter || (end_chapter == chapter && end_verse < start_verse) {
                return Err("Rentang ayat terbalik. Periksa urutan pasal/ayat.".into());
            }
            Ok(ParsedRange {
                start_chapter: chapter,
                start_verse: Some(start_verse),
                end_chapter,
                end_verse: Some(end_verse),
            })
        } else {
            let end_verse = parse_positive(end, "Ayat akhir")?;
            if end_verse < start_verse {
                return Err(
                    "Rentang ayat terbalik. Ayat akhir harus lebih besar atau sama.".into(),
                );
            }
            Ok(ParsedRange {
                start_chapter: chapter,
                start_verse: Some(start_verse),
                end_chapter: chapter,
                end_verse: Some(end_verse),
            })
        }
    } else {
        let verse = parse_positive(spec, "Ayat")?;
        Ok(ParsedRange {
            start_chapter: chapter,
            start_verse: Some(verse),
            end_chapter: chapter,
            end_verse: Some(verse),
        })
    }
}

fn parse_body(body: &str) -> Result<Vec<ParsedRange>, String> {
    if body.is_empty() {
        return Err("Sebutkan pasal setelah nama kitab, misalnya Yohanes 3:16.".into());
    }
    let mut ranges = Vec::new();
    let mut current_chapter: Option<i64> = None;
    for component in body.split(',').filter(|part| !part.is_empty()) {
        if let Some((chapter_raw, verse_raw)) = component.split_once(':') {
            let chapter = parse_positive(chapter_raw, "Pasal")?;
            current_chapter = Some(chapter);
            ranges.push(parse_verse_spec(chapter, verse_raw)?);
        } else if let Some(chapter) = current_chapter {
            ranges.push(parse_verse_spec(chapter, component)?);
        } else if let Some((start_raw, end_raw)) = component.split_once('-') {
            let start_chapter = parse_positive(start_raw, "Pasal awal")?;
            let end_chapter = parse_positive(end_raw, "Pasal akhir")?;
            if end_chapter < start_chapter {
                return Err("Rentang pasal terbalik. Periksa urutan pasal.".into());
            }
            ranges.push(ParsedRange {
                start_chapter,
                start_verse: None,
                end_chapter,
                end_verse: None,
            });
        } else {
            let chapter = parse_positive(component, "Pasal")?;
            ranges.push(ParsedRange {
                start_chapter: chapter,
                start_verse: None,
                end_chapter: chapter,
                end_verse: None,
            });
        }
    }
    if ranges.is_empty() {
        return Err("Tidak ada pasal/ayat yang dapat dibaca dari referensi.".into());
    }
    Ok(ranges)
}

fn match_book<'a>(segment: &str, books: &'a [BibleBook]) -> Option<(&'a BibleBook, String)> {
    let mut best: Option<(usize, &BibleBook, String)> = None;
    for book in books {
        let names = std::iter::once(book.name.as_str())
            .chain(book.aliases.iter().map(String::as_str))
            .chain(std::iter::once(book.book_code.as_str()));
        for alias in names {
            let alias_compact = compact(alias);
            if alias_compact.is_empty() || !segment.starts_with(&alias_compact) {
                continue;
            }
            let rest = &segment[alias_compact.len()..];
            if !rest.is_empty() && !rest.starts_with(|c: char| c.is_ascii_digit()) {
                continue;
            }
            if best
                .as_ref()
                .map(|(length, _, _)| alias_compact.len() > *length)
                .unwrap_or(true)
            {
                best = Some((alias_compact.len(), book, rest.to_string()));
            }
        }
    }
    best.map(|(_, book, rest)| (book, rest))
}

pub fn parse_reference(input: &str, books: &[BibleBook]) -> Result<ParsedReference, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Referensi ayat masih kosong. Contoh: Yohanes 3:16-18.".into());
    }
    if trimmed.len() > 500 {
        return Err("Referensi ayat terlalu panjang.".into());
    }
    let normalized = trimmed.replace(['–', '—'], "-");

    #[derive(Debug)]
    struct Segment {
        compact: String,
        inherit_book: bool,
    }

    // Semicolons start a continuation range; commas either continue the current range
    // or start a new book when they are followed by a recognizable book name.
    let mut segments: Vec<Segment> = Vec::new();
    for (group_index, group) in normalized.split(';').enumerate() {
        for (chunk_index, chunk) in group.split(',').enumerate() {
            let piece = compact(chunk);
            if piece.is_empty() {
                continue;
            }
            if chunk_index == 0 {
                segments.push(Segment {
                    compact: piece,
                    inherit_book: group_index > 0,
                });
            } else if match_book(&piece, books).is_some() {
                segments.push(Segment {
                    compact: piece,
                    inherit_book: false,
                });
            } else if let Some(last) = segments.last_mut() {
                last.compact.push(',');
                last.compact.push_str(&piece);
            }
        }
    }
    if segments.is_empty() {
        return Err("Tidak ada referensi yang dapat dibaca.".into());
    }

    let mut parts: Vec<ParsedBook> = Vec::new();
    for segment in segments {
        let matched = match_book(&segment.compact, books);
        let target_book = match matched {
            Some((book, body)) => (
                book.id.clone(),
                book.book_code.clone(),
                book.name.clone(),
                body,
            ),
            None if segment.inherit_book && !parts.is_empty() => {
                let last = parts.last().unwrap();
                (
                    last.book_id.clone(),
                    last.book_code.clone(),
                    last.book_name.clone(),
                    segment.compact.clone(),
                )
            }
            None => {
                return Err(format!(
                    "Nama kitab pada \"{}\" tidak dikenali. Gunakan nama atau singkatan kitab yang tersedia, misalnya Yohanes 3:16.",
                    segment.compact
                ));
            }
        };

        let ranges =
            parse_body(&target_book.3).map_err(|e| format!("Untuk {}: {e}", target_book.2))?;
        if !ranges.is_empty() {
            if let Some(existing) = parts.iter_mut().find(|part| part.book_id == target_book.0) {
                existing.ranges.extend(ranges);
            } else {
                parts.push(ParsedBook {
                    book_id: target_book.0,
                    book_code: target_book.1,
                    book_name: target_book.2,
                    ranges,
                });
            }
        }
    }

    if parts.is_empty() {
        return Err("Tidak ada referensi yang dapat dibaca.".into());
    }
    Ok(ParsedReference { parts })
}

fn verse_from_row(
    row: &Row<'_>,
    book_name: &str,
    book_code: &str,
) -> rusqlite::Result<BibleVerseDisplay> {
    Ok(BibleVerseDisplay {
        book_code: book_code.to_string(),
        book_name: book_name.to_string(),
        chapter: row.get(0)?,
        verse: row.get(1)?,
        text: row.get(2)?,
    })
}

fn range_label(range: &ParsedRange) -> String {
    match (range.start_verse, range.end_verse) {
        (None, None) => {
            if range.start_chapter == range.end_chapter {
                format!("Pasal {}", range.start_chapter)
            } else {
                format!("Pasal {}-{}", range.start_chapter, range.end_chapter)
            }
        }
        (Some(start), Some(end)) => {
            if range.start_chapter == range.end_chapter {
                if start == end {
                    format!("{}:{}", range.start_chapter, start)
                } else {
                    format!("{}:{}-{}", range.start_chapter, start, end)
                }
            } else {
                format!(
                    "{}:{}-{}:{}",
                    range.start_chapter, start, range.end_chapter, end
                )
            }
        }
        _ => "Rentang tidak valid".into(),
    }
}

fn resolve_part(
    conn: &Connection,
    version_id: &str,
    part: &ParsedBook,
    warnings: &mut Vec<String>,
) -> AppResult<Vec<BibleVerseDisplay>> {
    let mut found = Vec::new();
    for range in &part.ranges {
        match (range.start_verse, range.end_verse) {
            (None, None) => {
                let mut stmt = conn.prepare(
                    "SELECT chapter, verse, text FROM bible_verses
                     WHERE version_id = ?1 AND book_id = ?2 AND chapter BETWEEN ?3 AND ?4
                     ORDER BY chapter, verse",
                )?;
                let rows = stmt.query_map(
                    params![
                        version_id,
                        part.book_id,
                        range.start_chapter,
                        range.end_chapter
                    ],
                    |row| verse_from_row(row, &part.book_name, &part.book_code),
                )?;
                let rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
                if rows.is_empty() {
                    return Err(AppError::msg(format!(
                        "{} tidak ditemukan dalam versi Alkitab ini.",
                        range_label(range)
                    )));
                }
                found.extend(rows);
            }
            (Some(start_verse), Some(end_verse)) => {
                let before_range = found.len();
                let expected = if range.start_chapter == range.end_chapter {
                    Some(end_verse - start_verse + 1)
                } else {
                    None
                };
                for chapter in range.start_chapter..=range.end_chapter {
                    let from = if chapter == range.start_chapter {
                        start_verse
                    } else {
                        1
                    };
                    let to = if chapter == range.end_chapter {
                        end_verse
                    } else {
                        1000
                    };
                    let mut stmt = conn.prepare(
                        "SELECT chapter, verse, text FROM bible_verses
                         WHERE version_id = ?1 AND book_id = ?2 AND chapter = ?3 AND verse BETWEEN ?4 AND ?5
                         ORDER BY verse",
                    )?;
                    let rows = stmt.query_map(
                        params![version_id, part.book_id, chapter, from, to],
                        |row| verse_from_row(row, &part.book_name, &part.book_code),
                    )?;
                    found.extend(rows.collect::<rusqlite::Result<Vec<_>>>()?);
                }
                let resolved_count = found.len() - before_range;
                if resolved_count == 0 {
                    return Err(AppError::msg(format!(
                        "{} tidak ditemukan dalam versi Alkitab ini.",
                        range_label(range)
                    )));
                }
                if let Some(expected) = expected {
                    if (resolved_count as i64) < expected {
                        warnings.push(format!(
                            "{} tidak lengkap pada versi ini; hanya {}/{} ayat yang tersedia.",
                            range_label(range),
                            resolved_count,
                            expected
                        ));
                    }
                }
            }
            _ => return Err(AppError::msg("Rentang ayat tidak valid.")),
        }
    }
    Ok(found)
}

pub fn lookup(conn: &Connection, version_id: &str, reference: &str) -> AppResult<ScriptureResult> {
    let version = get_version(conn, version_id)?;
    let books = list_books(conn, version_id)?;
    let parsed = parse_reference(reference, &books).map_err(AppError::msg)?;
    let mut warnings = Vec::new();
    let mut verses: Vec<BibleVerseDisplay> = Vec::new();
    let mut seen = HashSet::new();
    for part in &parsed.parts {
        for verse in resolve_part(conn, version_id, part, &mut warnings)? {
            let key = (verse.book_code.clone(), verse.chapter, verse.verse);
            if seen.insert(key) {
                verses.push(verse);
            }
        }
    }
    if verses.is_empty() {
        return Err(AppError::msg(
            "Tidak ada ayat yang ditemukan untuk referensi tersebut.",
        ));
    }
    warnings.dedup();
    let label = reference_for_verses(&verses);
    Ok(ScriptureResult {
        version_id: version.id,
        version_code: version.code,
        version_name: version.name,
        reference: label,
        verses,
        warnings,
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BibleChapterView {
    pub version_id: String,
    pub version_code: String,
    pub version_name: String,
    pub book_code: String,
    pub book_name: String,
    pub chapter: i64,
    pub chapter_count: i64,
    pub verses: Vec<BibleVerseDisplay>,
    pub focus_verses: Vec<i64>,
    pub query: Option<String>,
    pub warnings: Vec<String>,
}

impl BibleChapterView {
    pub fn result_for(&self, verses: &[i64]) -> ScriptureResult {
        let focus: Vec<BibleVerseDisplay> = if verses.is_empty() {
            self.verses.clone()
        } else {
            self.verses
                .iter()
                .filter(|verse| verses.contains(&verse.verse))
                .cloned()
                .collect()
        };
        let reference = reference_for_verses(&focus);
        ScriptureResult {
            version_id: self.version_id.clone(),
            version_code: self.version_code.clone(),
            version_name: self.version_name.clone(),
            reference,
            verses: focus,
            warnings: self.warnings.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptureSearchMatch {
    pub book_code: String,
    pub book_name: String,
    pub chapter: i64,
    pub verse: i64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptureSearch {
    pub query: String,
    pub matches: Vec<ScriptureSearchMatch>,
    pub chapter: Option<BibleChapterView>,
    pub result: Option<ScriptureResult>,
    pub warnings: Vec<String>,
}

pub fn chapter_view(
    conn: &Connection,
    version_id: &str,
    book_code: &str,
    chapter: i64,
    focus: &[i64],
    query: Option<&str>,
) -> AppResult<BibleChapterView> {
    let version = get_version(conn, version_id)?;
    let book_code = book_code.trim().to_uppercase();
    let (book_id, resolved_code, book_name): (String, String, String) = conn
        .query_row(
            "SELECT id, book_code, name FROM bible_books
             WHERE version_id = ?1 AND book_code = ?2",
            params![version_id, book_code],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| {
            AppError::msg(format!(
                "Kitab {book_code} tidak ditemukan pada versi Alkitab ini."
            ))
        })?;
    let mut stmt = conn.prepare(
        "SELECT chapter, verse, text FROM bible_verses
         WHERE version_id = ?1 AND book_id = ?2 AND chapter = ?3
         ORDER BY verse",
    )?;
    let verses: Vec<BibleVerseDisplay> = stmt
        .query_map(params![version_id, book_id, chapter], |row| {
            Ok(BibleVerseDisplay {
                book_code: resolved_code.clone(),
                book_name: book_name.clone(),
                chapter: row.get(0)?,
                verse: row.get(1)?,
                text: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    if verses.is_empty() {
        return Err(AppError::msg(format!(
            "Pasal {chapter} tidak tersedia pada versi Alkitab ini."
        )));
    }
    let chapter_count: i64 = conn.query_row(
        "SELECT COALESCE(MAX(chapter), 0) FROM bible_verses
         WHERE version_id = ?1 AND book_id = ?2",
        params![version_id, book_id],
        |row| row.get(0),
    )?;
    let focus_verses: Vec<i64> = focus
        .iter()
        .copied()
        .filter(|verse| verses.iter().any(|item| item.verse == *verse))
        .collect();
    Ok(BibleChapterView {
        version_id: version.id,
        version_code: version.code,
        version_name: version.name,
        book_code: resolved_code,
        book_name,
        chapter,
        chapter_count,
        verses,
        focus_verses,
        query: query.map(str::to_string),
        warnings: Vec::new(),
    })
}

fn search_text(
    conn: &Connection,
    version_id: &str,
    query: &str,
    limit: usize,
    books: &[BibleBook],
) -> AppResult<Vec<ScriptureSearchMatch>> {
    if limit == 0 || books.is_empty() {
        return Ok(Vec::new());
    }
    let escaped = query
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let pattern = format!("%{escaped}%");
    let mut stmt = conn.prepare(
        "SELECT chapter, verse, text FROM bible_verses
         WHERE version_id = ?1 AND book_id = ?2 AND text LIKE ?3 ESCAPE '\\'
         ORDER BY chapter, verse
         LIMIT ?4",
    )?;
    let mut matches = Vec::new();
    for book in books {
        if matches.len() >= limit {
            break;
        }
        let remaining = limit - matches.len();
        let rows = stmt.query_map(
            params![version_id, book.id, pattern, remaining as i64],
            |row| {
                Ok(ScriptureSearchMatch {
                    book_code: book.book_code.clone(),
                    book_name: book.name.clone(),
                    chapter: row.get(0)?,
                    verse: row.get(1)?,
                    text: row.get(2)?,
                })
            },
        )?;
        for row in rows {
            matches.push(row?);
        }
    }
    Ok(matches)
}

pub fn search(
    conn: &Connection,
    version_id: &str,
    input: &str,
    limit: usize,
) -> AppResult<ScriptureSearch> {
    let query = input.trim().to_string();
    if query.is_empty() {
        return Ok(ScriptureSearch {
            query,
            matches: Vec::new(),
            chapter: None,
            result: None,
            warnings: Vec::new(),
        });
    }
    let books = list_books(conn, version_id)?;
    if let Ok(parsed) = parse_reference(&query, &books) {
        if let Some(part) = parsed.parts.first() {
            if let Some(range) = part.ranges.first() {
                let chapter = range.start_chapter;
                let focus: Vec<i64> = part
                    .ranges
                    .iter()
                    .filter(|range| range.start_chapter == chapter && range.end_chapter == chapter)
                    .flat_map(|range| match (range.start_verse, range.end_verse) {
                        (Some(start), Some(end)) => (start..=end).collect::<Vec<_>>(),
                        (Some(start), None) => vec![start],
                        _ => Vec::new(),
                    })
                    .collect();
                let view = chapter_view(conn, version_id, &part.book_code, chapter, &focus, None)?;
                let (result, warnings) = match lookup(conn, version_id, &query) {
                    Ok(result) => {
                        let warnings = result.warnings.clone();
                        (Some(result), warnings)
                    }
                    Err(error) => (None, vec![error.to_string()]),
                };
                return Ok(ScriptureSearch {
                    query,
                    matches: Vec::new(),
                    chapter: Some(view),
                    result,
                    warnings,
                });
            }
        }
    }

    let matches = search_text(conn, version_id, &query, limit, &books)?;
    let chapter = if let Some(first) = matches.first() {
        chapter_view(
            conn,
            version_id,
            &first.book_code,
            first.chapter,
            &[first.verse],
            Some(&query),
        )
        .ok()
    } else {
        None
    };
    let result = chapter
        .as_ref()
        .map(|view| view.result_for(&view.focus_verses));
    Ok(ScriptureSearch {
        query,
        matches,
        chapter,
        result,
        warnings: Vec::new(),
    })
}

#[derive(Default)]
struct RefGroup {
    book_name: String,
    chapter: i64,
    start: i64,
    end: i64,
}

pub fn reference_for_verses(verses: &[BibleVerseDisplay]) -> String {
    if verses.is_empty() {
        return String::new();
    }
    let mut groups: Vec<RefGroup> = Vec::new();
    for verse in verses {
        if let Some(last) = groups.last_mut() {
            if last.book_name == verse.book_name
                && last.chapter == verse.chapter
                && verse.verse == last.end + 1
            {
                last.end = verse.verse;
                continue;
            }
        }
        groups.push(RefGroup {
            book_name: verse.book_name.clone(),
            chapter: verse.chapter,
            start: verse.verse,
            end: verse.verse,
        });
    }

    let mut output = String::new();
    let mut current_book = String::new();
    let mut previous_chapter: Option<i64> = None;
    for group in &groups {
        let same_book = group.book_name == current_book;
        if !same_book {
            if !output.is_empty() {
                output.push_str("; ");
            }
            output.push_str(&group.book_name);
            output.push(' ');
            output.push_str(&group.chapter.to_string());
            output.push(':');
            previous_chapter = Some(group.chapter);
            current_book = group.book_name.clone();
        } else if previous_chapter != Some(group.chapter) {
            output.push_str("; ");
            output.push_str(&group.chapter.to_string());
            output.push(':');
            previous_chapter = Some(group.chapter);
        } else {
            output.push_str(", ");
        }
        if group.start == group.end {
            output.push_str(&group.start.to_string());
        } else {
            output.push_str(&format!("{}-{}", group.start, group.end));
        }
    }
    output
}

pub fn split_into_slides(
    verses: &[BibleVerseDisplay],
    split_mode: &str,
    verses_per_slide: u32,
) -> AppResult<Vec<SnapshotSlide>> {
    if !["one_per_slide", "multiple"].contains(&split_mode) {
        return Err(AppError::msg(
            "Mode pemecahan ayat harus 'one_per_slide' atau 'multiple'.",
        ));
    }
    if !(1..=10).contains(&verses_per_slide) {
        return Err(AppError::msg(
            "Jumlah ayat per slide harus antara 1 dan 10.",
        ));
    }
    let group_size = if split_mode == "one_per_slide" {
        1
    } else {
        verses_per_slide as usize
    };
    if verses.is_empty() {
        return Err(AppError::msg("Tidak ada ayat untuk dijadikan slide."));
    }
    let mut groups: Vec<Vec<&BibleVerseDisplay>> = Vec::new();
    for verse in verses {
        let start_new = match groups.last() {
            None => true,
            Some(group) => {
                group.len() >= group_size || group.last().unwrap().chapter != verse.chapter
            }
        };
        if start_new {
            groups.push(vec![verse]);
        } else {
            groups.last_mut().unwrap().push(verse);
        }
    }

    Ok(groups
        .into_iter()
        .map(|group| {
            let reference =
                reference_for_verses(&group.iter().map(|v| (*v).clone()).collect::<Vec<_>>());
            let content = if group.len() == 1 {
                group[0].text.clone()
            } else {
                group
                    .iter()
                    .map(|verse| format!("{} {}", verse.verse, verse.text))
                    .collect::<Vec<_>>()
                    .join("\n")
            };
            SnapshotSlide {
                content,
                tag_type: "slide".into(),
                tag_label: reference.clone(),
                reference: Some(reference),
                style: TextStyleOverride::default(),
            }
        })
        .collect())
}

pub fn build_snapshot(
    conn: &Connection,
    version_id: &str,
    reference: &str,
    split_mode: &str,
    verses_per_slide: u32,
    show_reference: bool,
) -> AppResult<ScriptureItemSnapshot> {
    let result = lookup(conn, version_id, reference)?;
    let slides = split_into_slides(&result.verses, split_mode, verses_per_slide)?;
    Ok(ScriptureItemSnapshot {
        version_code: result.version_code.clone(),
        version_name: result.version_name.clone(),
        reference: result.reference.clone(),
        show_reference,
        split_mode: split_mode.into(),
        verses_per_slide: verses_per_slide.max(1),
        verses: result
            .verses
            .iter()
            .map(|v| crate::models::ScriptureVerseData {
                chapter: v.chapter,
                verse: v.verse,
                text: v.text.clone(),
            })
            .collect(),
        slides,
        style: TextStyleOverride::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use serde_json::json;
    use tempfile::tempdir;

    fn fixture_books() -> Vec<BibleBook> {
        vec![
            BibleBook {
                id: "b1".into(),
                version_id: "v1".into(),
                book_code: "JHN".into(),
                name: "Yohanes".into(),
                aliases: vec!["Yoh".into(), "John".into(), "Jn".into()],
                canon_order: 43,
            },
            BibleBook {
                id: "b2".into(),
                version_id: "v1".into(),
                book_code: "ROM".into(),
                name: "Roma".into(),
                aliases: vec!["Rom".into(), "Romans".into()],
                canon_order: 45,
            },
            BibleBook {
                id: "b3".into(),
                version_id: "v1".into(),
                book_code: "1JN".into(),
                name: "1 Yohanes".into(),
                aliases: vec!["1 Yoh".into()],
                canon_order: 62,
            },
        ]
    }

    #[test]
    fn parses_common_references() {
        let books = fixture_books();
        let parsed = parse_reference("Yoh 3:16", &books).unwrap();
        assert_eq!(parsed.parts[0].book_name, "Yohanes");
        assert_eq!(parsed.parts[0].ranges[0].start_verse, Some(16));

        let parsed = parse_reference("Yohanes 3:16-18", &books).unwrap();
        assert_eq!(parsed.parts[0].ranges[0].end_verse, Some(18));

        let parsed = parse_reference("1 Yoh 3:1-2", &books).unwrap();
        assert_eq!(parsed.parts[0].book_code, "1JN");

        let parsed = parse_reference("John 3:16,18-19", &books).unwrap();
        assert_eq!(parsed.parts[0].ranges.len(), 2);
        assert_eq!(parsed.parts[0].ranges[1].start_verse, Some(18));

        let parsed = parse_reference("Yoh 3:16-4:2", &books).unwrap();
        assert_eq!(parsed.parts[0].ranges[0].end_chapter, 4);
        assert_eq!(parsed.parts[0].ranges[0].end_verse, Some(2));

        let parsed = parse_reference("Yoh 3; 4:1-2; Rom 8:28", &books).unwrap();
        assert_eq!(parsed.parts.len(), 2);
        assert_eq!(parsed.parts[0].book_name, "Yohanes");
        assert_eq!(parsed.parts[0].ranges.len(), 2);
        assert_eq!(parsed.parts[1].book_name, "Roma");

        let parsed = parse_reference("Yoh 3-4", &books).unwrap();
        assert_eq!(parsed.parts[0].ranges[0].start_verse, None);
        assert_eq!(parsed.parts[0].ranges[0].end_chapter, 4);
    }

    #[test]
    fn rejects_bad_references() {
        let books = fixture_books();
        assert!(parse_reference("", &books).is_err());
        assert!(parse_reference("TidakAda 1:1", &books).is_err());
        assert!(parse_reference("Yoh 3:", &books).is_err());
        assert!(parse_reference("Yoh 3:18-16", &books).is_err());
        assert!(parse_reference("Yoh 0:1", &books).is_err());
        assert!(parse_reference("Yoh 3:1;", &books).is_ok());
    }

    fn sample_payload() -> serde_json::Value {
        json!({
            "format_version": 1,
            "translation": {
                "code": "DEMO",
                "name": "Alkitab Demo",
                "language": "id",
                "copyright": "Contoh data uji milik proyek",
                "license": "Public Domain (dummy)",
                "source": "Fixture internal"
            },
            "books": [
                {
                    "code": "JHN",
                    "name": "Yohanes",
                    "aliases": ["Yoh", "John"],
                    "canon_order": 43,
                    "chapters": [
                        {"chapter": 3, "verses": [
                            {"verse": 16, "text": "Teks contoh ayat enam belas."},
                            {"verse": 17, "text": "Teks contoh ayat tujuh belas."},
                            {"verse": 18, "text": "Teks contoh ayat delapan belas."}
                        ]}
                    ]
                },
                {
                    "code": "ROM",
                    "name": "Roma",
                    "aliases": ["Rom"],
                    "canon_order": 45,
                    "chapters": [
                        {"chapter": 8, "verses": [
                            {"verse": 28, "text": "Teks contoh Roma dua puluh delapan."}
                        ]}
                    ]
                }
            ]
        })
    }

    fn imported_conn() -> (tempfile::TempDir, Connection, BibleVersionSummary) {
        let dir = tempdir().unwrap();
        let mut conn = db::open(&dir.path().join("t.db")).unwrap();
        db::migrate(&mut conn).unwrap();
        let path = dir.path().join("bible.json");
        fs::write(
            &path,
            serde_json::to_string_pretty(&sample_payload()).unwrap(),
        )
        .unwrap();
        let version = import_json(&mut conn, path.to_str().unwrap(), true).unwrap();
        (dir, conn, version)
    }

    #[test]
    fn imports_and_queries_bible_with_reference_parser() {
        let (_dir, conn, version) = imported_conn();
        assert_eq!(version.verse_count, 4);
        let result = lookup(&conn, &version.id, "Yoh 3:16").unwrap();
        assert_eq!(result.verses.len(), 1);
        assert_eq!(result.verses[0].text, "Teks contoh ayat enam belas.");
        assert_eq!(result.reference, "Yohanes 3:16");

        let result = lookup(&conn, &version.id, "Yoh 3:16-18, Rom 8:28").unwrap();
        assert_eq!(result.verses.len(), 4);
        assert_eq!(result.reference, "Yohanes 3:16-18; Roma 8:28");

        let result = lookup(&conn, &version.id, "Yoh 3:16-18; 3:18").unwrap();
        assert_eq!(result.verses.len(), 3);
        assert_eq!(result.reference, "Yohanes 3:16-18");

        let result = lookup(&conn, &version.id, "Yoh 3").unwrap();
        assert_eq!(result.verses.len(), 3);
        let result = lookup(&conn, &version.id, "Yoh 4:1").unwrap_err();
        assert!(result.to_string().contains("tidak ditemukan"));
    }

    #[test]
    fn chapter_view_and_keyword_search() {
        let (_dir, conn, version) = imported_conn();
        let view = chapter_view(&conn, &version.id, "JHN", 3, &[16], None).unwrap();
        assert_eq!(view.book_name, "Yohanes");
        assert_eq!(view.chapter, 3);
        assert_eq!(view.chapter_count, 3);
        assert_eq!(view.verses.len(), 3);
        assert_eq!(view.focus_verses, vec![16]);

        let missing_verse = search(&conn, &version.id, "Yoh 3:99", 20).unwrap();
        assert!(missing_verse.chapter.is_some());
        assert!(missing_verse.result.is_none());
        assert!(!missing_verse.warnings.is_empty());

        let reference = search(&conn, &version.id, "Yoh 3:16", 20).unwrap();
        assert!(reference.chapter.is_some());
        assert_eq!(reference.result.unwrap().verses.len(), 1);

        let keyword = search(&conn, &version.id, "enam", 20).unwrap();
        assert_eq!(keyword.matches.len(), 1);
        let chapter = keyword.chapter.expect("chapter view");
        assert_eq!(chapter.query.as_deref(), Some("enam"));
        assert_eq!(chapter.focus_verses, vec![16]);
        assert_eq!(keyword.result.unwrap().reference, "Yohanes 3:16");

        let multi = search(&conn, &version.id, "Yoh 3:16-18, Rom 8:28", 20).unwrap();
        assert_eq!(multi.chapter.expect("first chapter").book_code, "JHN");
        let multi_result = multi.result.expect("full reference result");
        assert_eq!(multi_result.verses.len(), 4);
        assert_eq!(multi_result.reference, "Yohanes 3:16-18; Roma 8:28");

        let empty = search(&conn, &version.id, "zzzz", 20).unwrap();
        assert!(empty.matches.is_empty());
        assert!(empty.chapter.is_none());
    }

    #[test]
    fn autocomplete_matches_alias() {
        let (_dir, conn, version) = imported_conn();
        let matcher = autocomplete_books(&conn, &version.id, "joh", 10).unwrap();
        assert_eq!(matcher.len(), 1);
        assert_eq!(matcher[0].name, "Yohanes");
        let matcher = autocomplete_books(&conn, &version.id, "rom", 10).unwrap();
        assert_eq!(matcher[0].name, "Roma");
    }

    #[test]
    fn split_modes_respect_verse_boundaries() {
        let (_dir, conn, version) = imported_conn();
        let result = lookup(&conn, &version.id, "Yoh 3:16-18").unwrap();
        let one = split_into_slides(&result.verses, "one_per_slide", 1).unwrap();
        assert_eq!(one.len(), 3);
        let two = split_into_slides(&result.verses, "multiple", 2).unwrap();
        assert_eq!(two.len(), 2);
        assert!(two[0].content.contains("16 Teks contoh"));
        assert_eq!(two[0].reference.as_deref(), Some("Yohanes 3:16-17"));
        let snapshot =
            build_snapshot(&conn, &version.id, "Yoh 3:16-18", "one_per_slide", 1, true).unwrap();
        assert_eq!(snapshot.slides.len(), 3);
        assert_eq!(snapshot.reference, "Yohanes 3:16-18");
    }

    #[test]
    fn import_requires_license_and_metadata() {
        let dir = tempdir().unwrap();
        let mut conn = db::open(&dir.path().join("t.db")).unwrap();
        db::migrate(&mut conn).unwrap();
        let path = dir.path().join("bible.json");
        fs::write(&path, serde_json::to_string(&sample_payload()).unwrap()).unwrap();
        assert!(import_json(&mut conn, path.to_str().unwrap(), false).is_err());

        let mut bad = sample_payload();
        bad["translation"]["license"] = json!("");
        fs::write(&path, serde_json::to_string(&bad).unwrap()).unwrap();
        let error = import_json(&mut conn, path.to_str().unwrap(), true).unwrap_err();
        assert!(error.to_string().contains("lisensi"));

        fs::write(&path, serde_json::to_string(&sample_payload()).unwrap()).unwrap();
        import_json(&mut conn, path.to_str().unwrap(), true).unwrap();
        let error = import_json(&mut conn, path.to_str().unwrap(), true).unwrap_err();
        assert!(error.to_string().contains("sudah diimpor"));
    }

    #[test]
    #[ignore]
    fn probes_bundled_ayt_and_web_packages() {
        let dir = tempdir().unwrap();
        let mut conn = db::open(&dir.path().join("bible.db")).unwrap();
        db::migrate(&mut conn).unwrap();
        let base = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("bibles");
        for (code, expected_verses) in [("AYT", 31_102), ("WEB", 31_098)] {
            let path = base.join(format!("{code}.json"));
            assert!(path.exists(), "missing {}", path.display());
            let version = import_json(&mut conn, path.to_str().unwrap(), true).unwrap();
            assert_eq!(version.code, code);
            assert_eq!(version.book_count, 66);
            assert_eq!(version.verse_count, expected_verses);
            if code == "AYT" {
                assert!(version.license.contains("non-komersial"));
            } else {
                assert!(version.license.contains("Public Domain"));
            }
            let result = lookup(&conn, &version.id, "Yohanes 3:16").unwrap();
            assert_eq!(result.verses.len(), 1);
            assert_eq!(result.verses[0].chapter, 3);
            assert_eq!(result.verses[0].verse, 16);
        }
    }

    #[test]
    fn reference_label_groups_consecutive_verses() {
        let verses = vec![
            BibleVerseDisplay {
                book_code: "JHN".into(),
                book_name: "Yohanes".into(),
                chapter: 3,
                verse: 16,
                text: "a".into(),
            },
            BibleVerseDisplay {
                book_code: "JHN".into(),
                book_name: "Yohanes".into(),
                chapter: 3,
                verse: 17,
                text: "b".into(),
            },
            BibleVerseDisplay {
                book_code: "JHN".into(),
                book_name: "Yohanes".into(),
                chapter: 3,
                verse: 20,
                text: "c".into(),
            },
            BibleVerseDisplay {
                book_code: "JHN".into(),
                book_name: "Yohanes".into(),
                chapter: 4,
                verse: 1,
                text: "d".into(),
            },
            BibleVerseDisplay {
                book_code: "ROM".into(),
                book_name: "Roma".into(),
                chapter: 8,
                verse: 28,
                text: "e".into(),
            },
        ];
        assert_eq!(
            reference_for_verses(&verses),
            "Yohanes 3:16-17, 20; 4:1; Roma 8:28"
        );
    }

    fn ewb_zlib(data: &[u8]) -> Vec<u8> {
        use std::io::Write;
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    fn build_ewb_fixture() -> Vec<u8> {
        let mut texts = Vec::new();
        for index in 0..EWB_BOOK_COUNT {
            texts.push(
                format!("1:1 Public-domain fixture verse {}.\r\n\r\n", index + 1).into_bytes(),
            );
        }
        let marker = ewb_zlib(b"ezFreeTST");
        let header_len = 28 + 60;
        let table_end = header_len + EWB_BOOK_COUNT * EWB_RECORD_SIZE;
        let mut cursor = table_end + 4 + marker.len();
        let mut starts = Vec::new();
        let mut blocks = Vec::new();
        for text in &texts {
            let compressed = ewb_zlib(text);
            let mut block = compressed;
            block.extend_from_slice(&[0u8; 4]);
            block.extend_from_slice(&(text.len() as u32).to_le_bytes());
            block.extend_from_slice(&8u16.to_le_bytes());
            starts.push(cursor);
            cursor += block.len();
            blocks.push(block);
        }
        let mut data = Vec::new();
        data.extend_from_slice(EWB_MAGIC);
        data.extend_from_slice(&EWB_VERSION.to_le_bytes());
        data.extend_from_slice(&60u32.to_le_bytes());
        let mut meta = vec![0u8; 60];
        meta[0..4].copy_from_slice(&224u32.to_le_bytes());
        meta[4..10].copy_from_slice(b"Test\0\0");
        meta[56..60].copy_from_slice(&2u32.to_le_bytes());
        data.extend_from_slice(&meta);
        for index in 0..EWB_BOOK_COUNT {
            let mut record = vec![0u8; EWB_RECORD_SIZE];
            record[0x33] = 1;
            record[0x34] = 1;
            record[0xD0..0xD4].copy_from_slice(&(starts[index] as u32).to_le_bytes());
            record[0xD8..0xDC].copy_from_slice(&(blocks[index].len() as u32).to_le_bytes());
            data.extend_from_slice(&record);
        }
        data.extend_from_slice(&(marker.len() as u32).to_le_bytes());
        data.extend_from_slice(&marker);
        for block in &blocks {
            data.extend_from_slice(block);
        }
        data.extend_from_slice(&(table_end as u64).to_le_bytes());
        data.extend_from_slice(b"ezwBible");
        data
    }

    fn write_ewb_fixture(dir: &std::path::Path, data: &[u8]) -> std::path::PathBuf {
        let path = dir.join("fixture.ewb");
        fs::write(&path, data).unwrap();
        path
    }

    #[test]
    fn reads_and_imports_ewb_fixture() {
        let dir = tempdir().unwrap();
        let data = build_ewb_fixture();
        let path = write_ewb_fixture(dir.path(), &data);
        let preview = preview_ewb(path.to_str().unwrap()).unwrap();
        assert_eq!(preview.abbreviation, "TST");
        assert_eq!(preview.language, "Test");
        assert_eq!(preview.book_count, 66);
        assert_eq!(preview.verse_count, 66);

        let mut conn = db::open(&dir.path().join("bible.db")).unwrap();
        db::migrate(&mut conn).unwrap();
        let metadata = BibleMetadata {
            code: "TST".into(),
            name: "Fixture Bible".into(),
            language: "Test".into(),
            copyright: "Public Domain (fixture)".into(),
            license: "Public Domain".into(),
            source: "Internal fixture".into(),
        };
        let version = import_ewb(&mut conn, path.to_str().unwrap(), metadata, true).unwrap();
        assert_eq!(version.book_count, 66);
        assert_eq!(version.verse_count, 66);
        let result = lookup(&conn, &version.id, "Genesis 1:1").unwrap();
        assert_eq!(result.verses[0].book_name, "Kejadian");
        assert!(result.verses[0].text.contains("fixture verse 1"));
    }

    #[test]
    #[ignore]
    fn probe_real_ewb_from_env() {
        let Ok(source) = std::env::var("ABW_EWB_SOURCE") else {
            eprintln!("ABW_EWB_SOURCE tidak diset; probe dilewati.");
            return;
        };
        let preview = preview_ewb(&source).unwrap();
        println!(
            "abbr={} language={} books={} verses={} warnings={}",
            preview.abbreviation,
            preview.language,
            preview.book_count,
            preview.verse_count,
            preview.warnings.len()
        );
        assert_eq!(preview.book_count, 66);
        assert!(preview.verse_count > 30_000);
    }

    #[test]
    fn ewb_requires_confirmation_and_valid_magic() {
        let dir = tempdir().unwrap();
        let data = build_ewb_fixture();
        let path = write_ewb_fixture(dir.path(), &data);
        let mut conn = db::open(&dir.path().join("bible.db")).unwrap();
        db::migrate(&mut conn).unwrap();
        let metadata = BibleMetadata {
            code: "TST".into(),
            name: "Fixture Bible".into(),
            language: "Test".into(),
            copyright: "Public Domain (fixture)".into(),
            license: "Public Domain".into(),
            source: "Internal fixture".into(),
        };
        assert!(import_ewb(&mut conn, path.to_str().unwrap(), metadata.clone(), false).is_err());
        let bad = dir.path().join("bad.ewb");
        fs::write(&bad, b"not a bible").unwrap();
        assert!(preview_ewb(bad.to_str().unwrap()).is_err());
        assert!(import_ewb(&mut conn, bad.to_str().unwrap(), metadata, true).is_err());
    }
}
