use crate::error::{new_id, now_iso, AppError, AppResult};
use crate::models::{
    ImportReport, SnapshotSlide, Song, SongFilter, SongInput, SongItemSnapshot, SongSlide,
    SongSlideInput, TextStyleOverride, SLIDE_TAGS,
};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

const SONG_BUNDLE_FORMAT: &str = "anggur-baru-song-bundle";

fn parse_style(raw: Option<String>) -> TextStyleOverride {
    raw.and_then(|value| serde_json::from_str(&value).ok())
        .unwrap_or_default()
}

fn row_to_song(row: &Row<'_>) -> rusqlite::Result<Song> {
    Ok(Song {
        id: row.get(0)?,
        title: row.get(1)?,
        alt_title: row.get(2)?,
        author: row.get(3)?,
        copyright: row.get(4)?,
        ccli_license: row.get(5)?,
        ccli_song_no: row.get(6)?,
        song_number: row.get(7)?,
        notes: row.get(8)?,
        style: parse_style(row.get(9)?),
        favorite: row.get::<_, i64>(10)? != 0,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
        slides: Vec::new(),
    })
}

const SONG_COLUMNS: &str = "id, title, alt_title, author, copyright, ccli_license, ccli_song_no, song_number, notes, style_json, favorite, created_at, updated_at";

pub fn validate_input(input: &SongInput) -> AppResult<()> {
    if input.title.trim().is_empty() {
        return Err(AppError::msg("Judul lagu wajib diisi."));
    }
    if input.title.chars().count() > 300 {
        return Err(AppError::msg("Judul lagu maksimal 300 karakter."));
    }
    if input.slides.is_empty() {
        return Err(AppError::msg("Lagu harus memiliki minimal satu slide."));
    }
    if input.slides.len() > 500 {
        return Err(AppError::msg("Lagu maksimal memiliki 500 slide."));
    }
    input.style.validate().map_err(AppError::msg)?;
    for (index, slide) in input.slides.iter().enumerate() {
        if !SLIDE_TAGS.contains(&slide.tag_type.as_str()) {
            return Err(AppError::msg(format!(
                "Jenis bagian slide {} tidak dikenal.",
                index + 1
            )));
        }
        if slide.tag_label.chars().count() > 100 {
            return Err(AppError::msg(format!(
                "Label slide {} maksimal 100 karakter.",
                index + 1
            )));
        }
        if slide.content.trim().is_empty() {
            return Err(AppError::msg(format!(
                "Slide {} tidak boleh kosong.",
                index + 1
            )));
        }
        if slide.content.chars().count() > 20_000 {
            return Err(AppError::msg(format!(
                "Slide {} melebihi 20.000 karakter.",
                index + 1
            )));
        }
        slide.style.validate().map_err(AppError::msg)?;
    }
    for (label, value) in [
        ("Judul alternatif", &input.alt_title),
        ("Penulis", &input.author),
        ("Hak cipta", &input.copyright),
        ("Lisensi CCLI", &input.ccli_license),
        ("Nomor lagu CCLI", &input.ccli_song_no),
        ("Nomor lagu", &input.song_number),
        ("Catatan", &input.notes),
    ] {
        if value.as_ref().is_some_and(|v| v.chars().count() > 2000) {
            return Err(AppError::msg(format!("{label} maksimal 2.000 karakter.")));
        }
    }
    Ok(())
}

pub fn list(conn: &Connection, filter: &SongFilter) -> AppResult<Vec<Song>> {
    let search = filter.search.as_deref().unwrap_or("").trim().to_lowercase();
    let mut stmt = conn.prepare(&format!(
        "SELECT {SONG_COLUMNS} FROM songs
         WHERE (?1 = '' OR instr(lower(title), ?1) > 0 OR instr(lower(coalesce(alt_title, '')), ?1) > 0 OR instr(lower(coalesce(author, '')), ?1) > 0)
           AND (?2 = 0 OR favorite = 1)
         ORDER BY favorite DESC, title COLLATE NOCASE ASC"
    ))?;
    let rows = stmt.query_map(params![search, filter.favorites_only as i64], row_to_song)?;
    let mut songs: Vec<Song> = rows.collect::<rusqlite::Result<_>>()?;

    if songs.is_empty() {
        return Ok(songs);
    }
    let mut slide_stmt = conn.prepare(
        "SELECT id, song_id, position, tag_type, tag_label, content, style_json
         FROM song_slides ORDER BY song_id, position",
    )?;
    let mut slide_rows = slide_stmt.query([])?;
    let by_id: HashMap<String, usize> = songs
        .iter()
        .enumerate()
        .map(|(index, song)| (song.id.clone(), index))
        .collect();
    while let Some(row) = slide_rows.next()? {
        let song_id: String = row.get(1)?;
        if let Some(index) = by_id.get(&song_id).copied() {
            songs[index].slides.push(SongSlide {
                id: row.get(0)?,
                position: row.get(2)?,
                tag_type: row.get(3)?,
                tag_label: row.get(4)?,
                content: row.get(5)?,
                style: parse_style(row.get(6)?),
            });
        }
    }
    Ok(songs)
}

pub fn get(conn: &Connection, id: &str) -> AppResult<Song> {
    let mut song = conn
        .query_row(
            &format!("SELECT {SONG_COLUMNS} FROM songs WHERE id = ?1"),
            [id],
            row_to_song,
        )
        .optional()?
        .ok_or_else(|| AppError::msg("Lagu tidak ditemukan. Mungkin sudah dihapus."))?;
    let mut stmt = conn.prepare(
        "SELECT id, song_id, position, tag_type, tag_label, content, style_json
         FROM song_slides WHERE song_id = ?1 ORDER BY position",
    )?;
    let rows = stmt.query_map([id], |row| {
        Ok(SongSlide {
            id: row.get(0)?,
            position: row.get(2)?,
            tag_type: row.get(3)?,
            tag_label: row.get(4)?,
            content: row.get(5)?,
            style: parse_style(row.get(6)?),
        })
    })?;
    song.slides = rows.collect::<rusqlite::Result<_>>()?;
    Ok(song)
}

pub fn find_duplicate(
    conn: &Connection,
    title: &str,
    exclude_id: Option<&str>,
) -> AppResult<Option<Song>> {
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM songs
             WHERE (title = ?1 COLLATE NOCASE OR coalesce(alt_title, '') = ?1 COLLATE NOCASE)
               AND (?2 IS NULL OR id <> ?2)
             LIMIT 1",
            params![title.trim(), exclude_id],
            |row| row.get(0),
        )
        .optional()?;
    match id {
        Some(id) => Ok(Some(get(conn, &id)?)),
        None => Ok(None),
    }
}

pub fn create(conn: &mut Connection, input: &SongInput, allow_duplicate: bool) -> AppResult<Song> {
    validate_input(input)?;
    if !allow_duplicate && find_duplicate(conn, &input.title, None)?.is_some() {
        return Err(AppError::msg(format!(
            "Lagu dengan judul \"{}\" sudah ada. Pilih gabungkan atau simpan sebagai lagu baru.",
            input.title.trim()
        )));
    }
    let id = new_id();
    let now = now_iso();
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO songs(id, title, alt_title, author, copyright, ccli_license, ccli_song_no,
                           song_number, notes, style_json, favorite, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
        params![
            id,
            input.title.trim(),
            clean(&input.alt_title),
            clean(&input.author),
            clean(&input.copyright),
            clean(&input.ccli_license),
            clean(&input.ccli_song_no),
            clean(&input.song_number),
            clean(&input.notes),
            serde_json::to_string(&input.style)?,
            input.favorite as i64,
            now
        ],
    )?;
    insert_slides(&tx, &id, &input.slides)?;
    tx.commit()?;
    get(conn, &id)
}

pub fn update(conn: &mut Connection, id: &str, input: &SongInput) -> AppResult<Song> {
    validate_input(input)?;
    if get(conn, id).is_err() {
        return Err(AppError::msg("Lagu tidak ditemukan. Muat ulang pustaka."));
    }
    if let Some(other) = find_duplicate(conn, &input.title, Some(id))? {
        return Err(AppError::msg(format!(
            "Judul \"{}\" sudah dipakai lagu lain ({}). Gunakan judul berbeda.",
            input.title.trim(),
            other.title
        )));
    }
    let tx = conn.transaction()?;
    tx.execute(
        "UPDATE songs SET title=?2, alt_title=?3, author=?4, copyright=?5, ccli_license=?6,
                ccli_song_no=?7, song_number=?8, notes=?9, style_json=?10, favorite=?11, updated_at=?12
         WHERE id=?1",
        params![
            id,
            input.title.trim(),
            clean(&input.alt_title),
            clean(&input.author),
            clean(&input.copyright),
            clean(&input.ccli_license),
            clean(&input.ccli_song_no),
            clean(&input.song_number),
            clean(&input.notes),
            serde_json::to_string(&input.style)?,
            input.favorite as i64,
            now_iso()
        ],
    )?;
    tx.execute("DELETE FROM song_slides WHERE song_id = ?1", [id])?;
    insert_slides(&tx, id, &input.slides)?;
    tx.commit()?;
    get(conn, id)
}

fn insert_slides(conn: &Connection, song_id: &str, slides: &[SongSlideInput]) -> AppResult<()> {
    for (index, slide) in slides.iter().enumerate() {
        conn.execute(
            "INSERT INTO song_slides(id, song_id, position, tag_type, tag_label, content, style_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                new_id(),
                song_id,
                index as i64,
                slide.tag_type,
                slide.tag_label.trim(),
                slide.content.trim(),
                serde_json::to_string(&slide.style)?
            ],
        )?;
    }
    Ok(())
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    let affected = conn.execute("DELETE FROM songs WHERE id = ?1", [id])?;
    if affected == 0 {
        return Err(AppError::msg("Lagu tidak ditemukan atau sudah dihapus."));
    }
    Ok(())
}

pub fn set_favorite(conn: &Connection, id: &str, favorite: bool) -> AppResult<()> {
    let affected = conn.execute(
        "UPDATE songs SET favorite = ?2, updated_at = ?3 WHERE id = ?1",
        params![id, favorite as i64, now_iso()],
    )?;
    if affected == 0 {
        return Err(AppError::msg("Lagu tidak ditemukan."));
    }
    Ok(())
}

pub fn snapshot(song: &Song) -> SongItemSnapshot {
    SongItemSnapshot {
        song_id: Some(song.id.clone()),
        title: song.title.clone(),
        slides: song
            .slides
            .iter()
            .map(|slide| SnapshotSlide {
                content: slide.content.clone(),
                tag_type: slide.tag_type.clone(),
                tag_label: slide.tag_label.clone(),
                reference: None,
                style: slide.style.clone(),
            })
            .collect(),
        style: song.style.clone(),
        show_labels: true,
    }
}

fn clean(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

pub fn parse_lyrics(text: &str) -> Vec<SongSlideInput> {
    let mut slides = Vec::new();
    let mut current_tag: (String, String) = ("slide".into(), String::new());
    let mut lines: Vec<String> = Vec::new();

    fn flush(slides: &mut Vec<SongSlideInput>, tag: &(String, String), lines: &mut Vec<String>) {
        while lines.last().is_some_and(|line| line.trim().is_empty()) {
            lines.pop();
        }
        while lines.first().is_some_and(|line| line.trim().is_empty()) {
            lines.remove(0);
        }
        if lines.is_empty() {
            return;
        }
        slides.push(SongSlideInput {
            tag_type: tag.0.clone(),
            tag_label: tag.1.clone(),
            content: lines.join("\n"),
            style: TextStyleOverride::default(),
        });
        lines.clear();
    }

    for raw_line in text.replace("\r\n", "\n").replace('\r', "\n").lines() {
        let trimmed = raw_line.trim();
        let is_tag = trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() > 2;
        if is_tag {
            flush(&mut slides, &current_tag, &mut lines);
            let inner = trimmed[1..trimmed.len() - 1].trim();
            current_tag = classify_tag(inner);
            continue;
        }
        if trimmed.is_empty() {
            flush(&mut slides, &current_tag, &mut lines);
        } else {
            lines.push(raw_line.trim_end().to_string());
        }
    }
    flush(&mut slides, &current_tag, &mut lines);

    for (index, slide) in slides.iter_mut().enumerate() {
        if slide.tag_type == "slide" && slide.tag_label.is_empty() {
            slide.tag_label = format!("Bagian {}", index + 1);
        }
    }
    slides
}

fn classify_tag(label: &str) -> (String, String) {
    let lower = label.to_lowercase();
    let tag_type = if lower.starts_with("pre-chorus") || lower.starts_with("pre chorus") {
        "pre_chorus"
    } else if lower.starts_with("chorus") || lower.starts_with("refrain") {
        "chorus"
    } else if lower.starts_with("verse") {
        "verse"
    } else if lower.starts_with("bridge") {
        "bridge"
    } else if lower.starts_with("intro") {
        "intro"
    } else if lower.starts_with("ending") || lower == "end" {
        "ending"
    } else if lower.starts_with("tag") {
        "tag"
    } else if lower.starts_with("slide") || lower.starts_with("free") {
        "slide"
    } else {
        "custom"
    };
    (tag_type.into(), label.trim().to_string())
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SongBundle {
    format: String,
    format_version: u32,
    exported_at: String,
    app_version: String,
    songs: Vec<BundleSong>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BundleSong {
    title: String,
    alt_title: Option<String>,
    author: Option<String>,
    copyright: Option<String>,
    ccli_license: Option<String>,
    ccli_song_no: Option<String>,
    song_number: Option<String>,
    notes: Option<String>,
    #[serde(default)]
    style: TextStyleOverride,
    #[serde(default)]
    favorite: bool,
    slides: Vec<SongSlideInput>,
}

impl From<Song> for BundleSong {
    fn from(song: Song) -> Self {
        Self {
            title: song.title,
            alt_title: song.alt_title,
            author: song.author,
            copyright: song.copyright,
            ccli_license: song.ccli_license,
            ccli_song_no: song.ccli_song_no,
            song_number: song.song_number,
            notes: song.notes,
            style: song.style,
            favorite: song.favorite,
            slides: song
                .slides
                .into_iter()
                .map(|slide| SongSlideInput {
                    tag_type: slide.tag_type,
                    tag_label: slide.tag_label,
                    content: slide.content,
                    style: slide.style,
                })
                .collect(),
        }
    }
}

impl BundleSong {
    fn into_input(self) -> SongInput {
        SongInput {
            title: self.title,
            alt_title: self.alt_title,
            author: self.author,
            copyright: self.copyright,
            ccli_license: self.ccli_license,
            ccli_song_no: self.ccli_song_no,
            song_number: self.song_number,
            notes: self.notes,
            style: self.style,
            favorite: self.favorite,
            slides: self.slides,
        }
    }
}

pub fn export_bundle(
    conn: &Connection,
    song_ids: &[String],
    target_path: &str,
) -> AppResult<usize> {
    let songs = if song_ids.is_empty() {
        list(conn, &SongFilter::default())?
    } else {
        let mut songs = Vec::new();
        for id in song_ids {
            songs.push(get(conn, id)?);
        }
        songs
    };
    let bundle = SongBundle {
        format: SONG_BUNDLE_FORMAT.into(),
        format_version: 1,
        exported_at: now_iso(),
        app_version: env!("CARGO_PKG_VERSION").into(),
        songs: songs.into_iter().map(BundleSong::from).collect(),
    };
    let path = Path::new(target_path);
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("json"))
        != Some(true)
    {
        return Err(AppError::msg(
            "Ekspor lagu harus menggunakan ekstensi .json.",
        ));
    }
    let json = serde_json::to_string_pretty(&bundle)?;
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json).map_err(|e| {
        AppError::msg(format!(
            "Tidak dapat menulis file ekspor {}: {e}. Periksa izin folder.",
            path.display()
        ))
    })?;
    fs::rename(&tmp, path)?;
    Ok(bundle.songs.len())
}

pub fn import_bundle(
    conn: &mut Connection,
    source_path: &str,
    duplicate_policy: &str,
) -> AppResult<ImportReport> {
    let path = Path::new(source_path);
    let metadata = fs::metadata(path).map_err(|_| {
        AppError::msg(format!(
            "File lagu tidak ditemukan: {}. Pilih file JSON yang benar.",
            path.display()
        ))
    })?;
    if metadata.len() > 50 * 1024 * 1024 {
        return Err(AppError::msg(
            "File impor lagu terlalu besar (maksimal 50 MB).",
        ));
    }
    let raw = fs::read_to_string(path)
        .map_err(|e| AppError::msg(format!("File lagu tidak dapat dibaca sebagai UTF-8: {e}.")))?;
    let bundle: SongBundle = serde_json::from_str(&raw)
        .map_err(|e| AppError::msg(format!("Format JSON lagu tidak valid: {e}.")))?;
    if bundle.format != SONG_BUNDLE_FORMAT {
        return Err(AppError::msg(
            "File bukan bundel lagu Anggur Baru Worship Deck.",
        ));
    }
    if bundle.format_version != 1 {
        return Err(AppError::msg(format!(
            "Versi bundel lagu {} belum didukung.",
            bundle.format_version
        )));
    }
    if !matches!(duplicate_policy, "skip" | "keep_both") {
        return Err(AppError::msg(
            "Kebijakan duplikat harus 'skip' atau 'keep_both'.",
        ));
    }

    let mut report = ImportReport {
        imported: Vec::new(),
        warnings: Vec::new(),
    };
    for bundle_song in bundle.songs {
        let title = bundle_song.title.clone();
        let input = bundle_song.into_input();
        if let Err(error) = validate_input(&input) {
            report
                .warnings
                .push(format!("\"{title}\" dilewati: {error}"));
            continue;
        }
        if duplicate_policy == "skip" && find_duplicate(conn, &title, None)?.is_some() {
            report
                .warnings
                .push(format!("\"{title}\" dilewati karena judul sudah ada."));
            continue;
        }
        match create(conn, &input, duplicate_policy == "keep_both") {
            Ok(_) => report.imported.push(title),
            Err(error) => report
                .warnings
                .push(format!("\"{title}\" gagal diimpor: {error}")),
        }
    }
    Ok(report)
}

pub fn merge_into(conn: &mut Connection, existing_id: &str, input: &SongInput) -> AppResult<Song> {
    let existing = get(conn, existing_id)?;
    let mut merged = SongInput {
        title: existing.title.clone(),
        alt_title: existing.alt_title.clone(),
        author: existing.author.clone().or_else(|| input.author.clone()),
        copyright: existing
            .copyright
            .clone()
            .or_else(|| input.copyright.clone()),
        ccli_license: existing
            .ccli_license
            .clone()
            .or_else(|| input.ccli_license.clone()),
        ccli_song_no: existing
            .ccli_song_no
            .clone()
            .or_else(|| input.ccli_song_no.clone()),
        song_number: existing
            .song_number
            .clone()
            .or_else(|| input.song_number.clone()),
        notes: existing.notes.clone(),
        style: existing.style.clone(),
        favorite: existing.favorite,
        slides: existing
            .slides
            .iter()
            .map(|slide| SongSlideInput {
                tag_type: slide.tag_type.clone(),
                tag_label: slide.tag_label.clone(),
                content: slide.content.clone(),
                style: slide.style.clone(),
            })
            .collect(),
    };
    merged.slides.extend(input.slides.clone());
    update(conn, existing_id, &merged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use tempfile::tempdir;

    fn conn() -> (tempfile::TempDir, Connection) {
        let dir = tempdir().unwrap();
        let mut conn = db::open(&dir.path().join("t.db")).unwrap();
        db::migrate(&mut conn).unwrap();
        (dir, conn)
    }

    fn input(title: &str) -> SongInput {
        SongInput {
            title: title.into(),
            alt_title: None,
            author: Some("Penulis Uji".into()),
            copyright: None,
            ccli_license: None,
            ccli_song_no: None,
            song_number: None,
            notes: None,
            style: TextStyleOverride::default(),
            favorite: false,
            slides: vec![
                SongSlideInput {
                    tag_type: "verse".into(),
                    tag_label: "Verse 1".into(),
                    content: "Baris satu\nBaris dua".into(),
                    style: TextStyleOverride::default(),
                },
                SongSlideInput {
                    tag_type: "chorus".into(),
                    tag_label: "Chorus".into(),
                    content: "Reff".into(),
                    style: TextStyleOverride::default(),
                },
            ],
        }
    }

    #[test]
    fn lyrics_parser_handles_tags_and_blank_line_slides() {
        let slides = parse_lyrics(
            "[Verse 1]\nLine 1\nLine 2\n[Chorus]\nChorus A\n\nChorus B\n[Bridge]\nBridge line",
        );
        assert_eq!(slides.len(), 4);
        assert_eq!(slides[0].tag_type, "verse");
        assert_eq!(slides[0].tag_label, "Verse 1");
        assert_eq!(slides[0].content, "Line 1\nLine 2");
        assert_eq!(slides[1].tag_type, "chorus");
        assert_eq!(slides[1].content, "Chorus A");
        assert_eq!(slides[2].content, "Chorus B");
        assert_eq!(slides[3].tag_type, "bridge");
    }

    #[test]
    fn lyrics_parser_defaults_and_custom_tags() {
        let slides = parse_lyrics("Baris satu\n\nBaris dua\n[Instrumental]\nInstrumental");
        assert_eq!(slides[0].content, "Baris satu");
        assert_eq!(slides[0].tag_type, "slide");
        assert_eq!(slides[0].tag_label, "Bagian 1");
        assert_eq!(slides[1].tag_type, "slide");
        assert_eq!(slides[1].tag_label, "Bagian 2");
        assert_eq!(slides[2].tag_type, "custom");
        assert_eq!(slides[2].tag_label, "Instrumental");
    }

    #[test]
    fn crud_roundtrip() {
        let (_dir, mut conn) = conn();
        let song = create(&mut conn, &input("Lagu Uji"), false).unwrap();
        assert_eq!(song.slides.len(), 2);
        assert_eq!(song.slides[0].content, "Baris satu\nBaris dua");

        let mut changed = input("Lagu Uji");
        changed.slides[0].content = "Baris baru".into();
        let updated = update(&mut conn, &song.id, &changed).unwrap();
        assert_eq!(updated.slides[0].content, "Baris baru");
        assert_eq!(updated.slides[0].content.lines().count(), 1);

        let listed = list(&conn, &SongFilter::default()).unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].slides.len(), 2);

        set_favorite(&conn, &song.id, true).unwrap();
        let favorites = list(
            &conn,
            &SongFilter {
                search: None,
                favorites_only: true,
            },
        )
        .unwrap();
        assert_eq!(favorites.len(), 1);

        delete(&conn, &song.id).unwrap();
        assert!(get(&conn, &song.id).is_err());
    }

    #[test]
    fn duplicate_titles_are_rejected_when_requested() {
        let (_dir, mut conn) = conn();
        create(&mut conn, &input("Sama"), false).unwrap();
        let error = create(&mut conn, &input("sama"), false).unwrap_err();
        assert!(error.to_string().contains("sudah ada"));
        assert!(create(&mut conn, &input("Sama"), true).is_ok());
        assert_eq!(
            find_duplicate(&conn, "SAMA", None).unwrap().unwrap().title,
            "Sama"
        );
    }

    #[test]
    fn merge_appends_slides_to_existing_song() {
        let (_dir, mut conn) = conn();
        let existing = create(&mut conn, &input("Gabung"), false).unwrap();
        let merged = merge_into(&mut conn, &existing.id, &input("Lain")).unwrap();
        assert_eq!(merged.slides.len(), 4);
        assert_eq!(merged.title, "Gabung");
    }

    #[test]
    fn json_bundle_roundtrip_and_duplicate_policy() {
        let dir = tempdir().unwrap();
        let (_a, mut source_conn) = conn();
        create(&mut source_conn, &input("Satu"), false).unwrap();
        create(&mut source_conn, &input("Dua"), false).unwrap();
        let export = dir.path().join("songs.json");
        assert_eq!(
            export_bundle(&source_conn, &[], export.to_str().unwrap()).unwrap(),
            2
        );
        let (_b, mut target) = conn();
        let report = import_bundle(&mut target, export.to_str().unwrap(), "skip").unwrap();
        assert_eq!(report.imported.len(), 2);
        let report2 = import_bundle(&mut target, export.to_str().unwrap(), "skip").unwrap();
        assert_eq!(report2.imported.len(), 0);
        assert_eq!(report2.warnings.len(), 2);
        let report3 = import_bundle(&mut target, export.to_str().unwrap(), "keep_both").unwrap();
        assert_eq!(report3.imported.len(), 2);
    }

    #[test]
    fn five_hundred_songs_list_quickly() {
        let (_dir, conn) = conn();
        let tx = conn.unchecked_transaction().unwrap();
        let now = crate::error::now_iso();
        for index in 0..500 {
            tx.execute(
                "INSERT INTO songs(id, title, alt_title, author, copyright, ccli_license, ccli_song_no,
                                   song_number, notes, style_json, favorite, created_at, updated_at)
                 VALUES (?1, ?2, NULL, 'Fixture Author', NULL, NULL, NULL, NULL, NULL, '{}', 0, ?3, ?3)",
                rusqlite::params![format!("song-{index}"), format!("Fixture Song {index:03}"), now],
            )
            .unwrap();
            tx.execute(
                "INSERT INTO song_slides(id, song_id, position, tag_type, tag_label, content, style_json)
                 VALUES (?1, ?2, 0, 'verse', 'Verse 1', 'Original fixture line', '{}')",
                rusqlite::params![format!("slide-{index}"), format!("song-{index}")],
            )
            .unwrap();
        }
        tx.commit().unwrap();
        let started = std::time::Instant::now();
        let listed = list(&conn, &SongFilter::default()).unwrap();
        let elapsed = started.elapsed();
        println!("PERF list 500 songs: {elapsed:?}");
        assert_eq!(listed.len(), 500);
        assert!(
            elapsed.as_millis() < 2000,
            "listing 500 songs took {elapsed:?}"
        );
        let searched = list(
            &conn,
            &SongFilter {
                search: Some("499".into()),
                favorites_only: false,
            },
        )
        .unwrap();
        assert_eq!(searched.len(), 1);
    }

    #[test]
    fn invalid_song_input_is_rejected() {
        let (_dir, mut conn) = conn();
        let mut bad = input("X");
        bad.slides.clear();
        assert!(create(&mut conn, &bad, false).is_err());
        let mut bad = input("X");
        bad.slides[0].tag_type = "nonsense".into();
        assert!(create(&mut conn, &bad, false).is_err());
    }
}
