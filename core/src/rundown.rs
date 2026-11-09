//! Rundown jadwal untuk operator — ekspor CSV dan HTML siap cetak.
//!
//! Mudah interoperabilitas dengan alur operator EasyWorship 2009 (Print Schedule /
//! Reports): hasilnya berupa ringkasan urutan item, slide, catatan panggung, latar,
//! audio, dan status aset. Tidak ada konten berhak cipta yang dibundel; semua data
//! berasal dari jadwal pengguna yang sudah dibuka.

use std::path::Path;

use crate::error::{AppError, AppResult};
use crate::models::{ItemSnapshot, Schedule, ScheduleItem};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RundownFormat {
    Csv,
    Html,
}

impl RundownFormat {
    pub fn extension(self) -> &'static str {
        match self {
            RundownFormat::Csv => "csv",
            RundownFormat::Html => "html",
        }
    }

    pub fn parse(value: &str) -> AppResult<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "csv" => Ok(RundownFormat::Csv),
            "html" | "htm" => Ok(RundownFormat::Html),
            _ => Err(AppError::msg(format!(
                "Format rundown tidak dikenal: \"{value}\". Gunakan csv atau html."
            ))),
        }
    }
}

/// Satu baris rundown. Item bertipe lagu/ayat dapat menghasilkan beberapa baris
/// (satu per slide) agar operator dapat mencetak seluruh teks yang akan ditayangkan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RundownRow {
    pub number: usize,
    pub kind: String,
    pub title: String,
    pub section: String,
    pub content: String,
    pub notes: String,
    pub background: String,
    pub audio: String,
    pub status: String,
}

fn kind_label(snapshot: &ItemSnapshot) -> &'static str {
    match snapshot {
        ItemSnapshot::Song(_) => "Lagu",
        ItemSnapshot::Scripture(_) => "Ayat",
        ItemSnapshot::Media(_) => "Media",
        ItemSnapshot::Blank(_) => "Blank",
        ItemSnapshot::Logo(_) => "Logo",
    }
}

fn status_label(item: &ScheduleItem) -> &'static str {
    match item.resource_status.as_str() {
        "ok" | "available" => "OK",
        "missing" => "Aset hilang",
        "error" => "Periksa",
        other if other.is_empty() => "OK",
        _ => "Periksa",
    }
}

fn background_label(item: &ScheduleItem) -> String {
    if item.background_is_auto {
        return "Otomatis".to_string();
    }
    match &item.background_snapshot {
        None => "—".to_string(),
        Some(bg) => {
            let kind = match bg.kind.as_str() {
                "color" => "Warna",
                "gradient" => "Gradasi",
                "image" => "Gambar",
                "video" => "Video",
                other => other,
            };
            let name = bg.name.trim();
            if name.is_empty() {
                kind.to_string()
            } else {
                format!("{kind}: {name}")
            }
        }
    }
}

fn audio_label(item: &ScheduleItem) -> String {
    match &item.audio {
        None => "—".to_string(),
        Some(audio) => {
            let name = audio.name.trim();
            let suffix = if audio.muted { " (bisu)" } else { "" };
            if name.is_empty() {
                format!("Audio{suffix}")
            } else {
                format!("{name}{suffix}")
            }
        }
    }
}

/// Susun baris-baris rundown dari sebuah jadwal. Pengurutan mengikuti `position`
/// item; jadwal dianggap sudah dimuat lengkap.
pub fn rows(schedule: &Schedule) -> Vec<RundownRow> {
    let mut items: Vec<&ScheduleItem> = schedule.items.iter().collect();
    items.sort_by_key(|item| item.position);

    let mut out = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let number = index + 1;
        let kind = kind_label(&item.snapshot).to_string();
        let title = item.snapshot.title().trim().to_string();
        let notes = item.notes.as_deref().unwrap_or("").trim().to_string();
        let background = background_label(item);
        let audio = audio_label(item);
        let status = status_label(item).to_string();

        let section_rows: Vec<(String, String)> = match &item.snapshot {
            ItemSnapshot::Song(song) => song
                .slides
                .iter()
                .map(|slide| {
                    let section = if slide.tag_label.trim().is_empty() {
                        "—".to_string()
                    } else {
                        slide.tag_label.trim().to_string()
                    };
                    let content = slide.content.trim().replace("\r", "");
                    (section, content)
                })
                .collect(),
            ItemSnapshot::Scripture(scripture) => {
                if scripture.slides.is_empty() {
                    let text = scripture
                        .verses
                        .iter()
                        .map(|v| format!("{}:{} {}", v.chapter, v.verse, v.text.trim()))
                        .collect::<Vec<_>>()
                        .join("\n");
                    vec![("—".to_string(), text)]
                } else {
                    scripture
                        .slides
                        .iter()
                        .map(|slide| {
                            let section = slide
                                .reference
                                .as_deref()
                                .map(|r| r.trim().to_string())
                                .unwrap_or_else(|| "—".to_string());
                            let content = slide.content.trim().replace("\r", "");
                            (section, content)
                        })
                        .collect()
                }
            }
            ItemSnapshot::Media(media) => {
                let mut label = match media.kind.as_str() {
                    "video" => "Video".to_string(),
                    "audio" => "Audio".to_string(),
                    "image" => "Gambar".to_string(),
                    other => other.to_string(),
                };
                if let Some(dur) = media.duration_ms.filter(|d| *d > 0) {
                    let secs = dur / 1000;
                    let mm = secs / 60;
                    let ss = secs % 60;
                    label.push_str(&format!(" ({mm:02}:{ss:02})"));
                }
                vec![(label, media.path.trim().to_string())]
            }
            ItemSnapshot::Blank(blank) => vec![("—".to_string(), blank.label.trim().to_string())],
            ItemSnapshot::Logo(logo) => vec![("—".to_string(), logo.label.trim().to_string())],
        };

        if section_rows.is_empty() {
            out.push(RundownRow {
                number,
                kind,
                title,
                section: "—".to_string(),
                content: String::new(),
                notes,
                background,
                audio,
                status,
            });
            continue;
        }

        for (section, content) in section_rows {
            out.push(RundownRow {
                number,
                kind: kind.clone(),
                title: title.clone(),
                section,
                content,
                notes: notes.clone(),
                background: background.clone(),
                audio: audio.clone(),
                status: status.clone(),
            });
        }
    }
    out
}

/// Render CSV. Memakai pemisah titik koma dan BOM UTF-8 supaya dibuka langsung
/// oleh Excel versi Indonesia tanpa mengubah pengaturan daerah.
pub fn to_csv(rows: &[RundownRow]) -> String {
    let mut out = String::from('\u{feff}');
    out.push_str("No;Jenis;Judul;Bagian;Isi;Catatan;Latar;Audio;Status\r\n");
    for row in rows {
        let cells = [
            row.number.to_string(),
            row.kind.clone(),
            row.title.clone(),
            row.section.clone(),
            row.content.clone(),
            row.notes.clone(),
            row.background.clone(),
            row.audio.clone(),
            row.status.clone(),
        ];
        let line = cells
            .iter()
            .map(|c| csv_field(c))
            .collect::<Vec<_>>()
            .join(";");
        out.push_str(&line);
        out.push_str("\r\n");
    }
    out
}

fn csv_field(value: &str) -> String {
    let needs_quote = value.contains([';', '"', '\n', '\r']);
    if needs_quote {
        let escaped = value.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        value.to_string()
    }
}

/// Render HTML siap cetak. Tidak memuat JavaScript atau aset eksternal; dapat
/// dibuka di peramban apa pun dan dicetak melalui Ctrl+P.
pub fn to_html(schedule: &Schedule, rows: &[RundownRow]) -> String {
    let title = html_escape(&schedule.title);
    let date = schedule
        .service_date
        .as_deref()
        .map(html_escape)
        .unwrap_or_else(|| "—".to_string());
    let operator = schedule
        .operator
        .as_deref()
        .map(html_escape)
        .unwrap_or_else(|| "—".to_string());
    let notes = schedule
        .notes
        .as_deref()
        .map(html_escape)
        .unwrap_or_default();
    let generated = crate::error::now_iso();

    let mut body = String::new();
    body.push_str("<!DOCTYPE html>\n<html lang=\"id\">\n<head>\n");
    body.push_str("<meta charset=\"utf-8\">\n");
    body.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    body.push_str(&format!("<title>Rundown — {title}</title>\n"));
    body.push_str("<style>\n");
    body.push_str("*{box-sizing:border-box}body{font-family:'Segoe UI',Arial,sans-serif;");
    body.push_str("color:#1b1b1b;margin:0;padding:24px;background:#fff}\n");
    body.push_str("header h1{margin:0 0 4px;font-size:22px}\n");
    body.push_str("header .meta{font-size:13px;color:#555;margin-bottom:4px}\n");
    body.push_str("header .notes{font-size:13px;color:#333;margin-top:8px;white-space:pre-wrap}\n");
    body.push_str("table{width:100%;border-collapse:collapse;margin-top:16px;font-size:12px}\n");
    body.push_str(
        "th,td{border:1px solid #c9c9c9;padding:6px 8px;text-align:left;vertical-align:top}\n",
    );
    body.push_str("th{background:#f1f1f1}\n");
    body.push_str("tr.warn td{background:#fff3cd}\n");
    body.push_str("tr.miss td{background:#f8d7da}\n");
    body.push_str(".no{text-align:center;width:34px}\n");
    body.push_str(".content{white-space:pre-wrap;max-width:38ch}\n");
    body.push_str("footer{margin-top:14px;font-size:11px;color:#777}\n");
    body.push_str(
        "@media print{body{padding:0}header{page-break-after:avoid}tr{page-break-inside:avoid}}\n",
    );
    body.push_str("</style>\n</head>\n<body>\n");
    body.push_str("<header>\n");
    body.push_str(&format!("<h1>{title}</h1>\n"));
    body.push_str(&format!(
        "<div class=\"meta\">Tanggal: {date} · Operator: {operator} · Item: {}</div>\n",
        schedule.items.len()
    ));
    if !notes.is_empty() {
        body.push_str(&format!("<div class=\"notes\">{notes}</div>\n"));
    }
    body.push_str("</header>\n");

    body.push_str("<table>\n<thead>\n<tr>");
    for header in [
        "No", "Jenis", "Judul", "Bagian", "Isi", "Catatan", "Latar", "Audio", "Status",
    ] {
        body.push_str(&format!("<th>{header}</th>"));
    }
    body.push_str("</tr>\n</thead>\n<tbody>\n");

    for row in rows {
        let row_class = match row.status.as_str() {
            "Aset hilang" => " class=\"miss\"",
            "Periksa" => " class=\"warn\"",
            _ => "",
        };
        body.push_str(&format!("<tr{row_class}>"));
        body.push_str(&format!(
            "<td class=\"no\">{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"content\">{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td>\n",
            row.number,
            html_escape(&row.kind),
            html_escape(&row.title),
            html_escape(&row.section),
            html_escape(&row.content),
            html_escape(&row.notes),
            html_escape(&row.background),
            html_escape(&row.audio),
            html_escape(&row.status),
        ));
        body.push_str("</tr>\n");
    }

    body.push_str("</tbody>\n</table>\n");
    body.push_str(&format!(
        "<footer>Dibuat oleh Anggur Baru Worship Deck pada {generated}. Cetak melalui Ctrl+P.</footer>\n"
    ));
    body.push_str("</body>\n</html>\n");
    body
}

fn html_escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Tulis rundown jadwal ke berkas sesuai format yang diminta.
pub fn export(schedule: &Schedule, target: &Path, format: RundownFormat) -> AppResult<()> {
    let rows = rows(schedule);
    let content = match format {
        RundownFormat::Csv => to_csv(&rows),
        RundownFormat::Html => to_html(schedule, &rows),
    };
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(target, content)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{
        BlankItemSnapshot, ItemSnapshot, MediaItemSnapshot, Schedule, ScheduleItem, SnapshotSlide,
        SongItemSnapshot,
    };

    fn song_item(title: &str, slides: &[(&str, &str)]) -> ScheduleItem {
        let snapshot = ItemSnapshot::Song(SongItemSnapshot {
            song_id: None,
            title: title.to_string(),
            slides: slides
                .iter()
                .map(|(label, content)| SnapshotSlide {
                    content: (*content).to_string(),
                    tag_type: "verse".to_string(),
                    tag_label: (*label).to_string(),
                    reference: None,
                    style: Default::default(),
                })
                .collect(),
            style: Default::default(),
            show_labels: true,
        });
        ScheduleItem {
            id: "i1".into(),
            schedule_id: "s1".into(),
            position: 1,
            item_type: "song".into(),
            resource_id: None,
            snapshot,
            background_id: None,
            background_snapshot: None,
            background_is_auto: true,
            notes: Some("cuing; penting".into()),
            audio: None,
            audio_volume: 1.0,
            audio_muted: false,
            audio_loop: false,
            resource_status: "ok".into(),
            missing_paths: Vec::new(),
            load_warning: None,
            created_at: "now".into(),
        }
    }

    fn blank_item(label: &str, pos: i64) -> ScheduleItem {
        ScheduleItem {
            id: format!("b{pos}"),
            schedule_id: "s1".into(),
            position: pos,
            item_type: "blank".into(),
            resource_id: None,
            snapshot: ItemSnapshot::Blank(BlankItemSnapshot {
                label: label.to_string(),
            }),
            background_id: None,
            background_snapshot: None,
            background_is_auto: true,
            notes: None,
            audio: None,
            audio_volume: 1.0,
            audio_muted: false,
            audio_loop: false,
            resource_status: "ok".into(),
            missing_paths: Vec::new(),
            load_warning: None,
            created_at: "now".into(),
        }
    }

    fn media_item(name: &str, dur_ms: i64, pos: i64) -> ScheduleItem {
        ScheduleItem {
            id: format!("m{pos}"),
            schedule_id: "s1".into(),
            position: pos,
            item_type: "media".into(),
            resource_id: None,
            snapshot: ItemSnapshot::Media(MediaItemSnapshot {
                asset_id: None,
                name: name.to_string(),
                kind: "video".to_string(),
                path: "C:/clip.mp4".to_string(),
                managed: true,
                mime: Some("video/mp4".to_string()),
                duration_ms: Some(dur_ms),
                width: Some(1920),
                height: Some(1080),
                sha256: None,
                fit: "contain".to_string(),
                loop_playback: false,
                volume: 1.0,
            }),
            background_id: None,
            background_snapshot: None,
            background_is_auto: true,
            notes: None,
            audio: None,
            audio_volume: 1.0,
            audio_muted: false,
            audio_loop: false,
            resource_status: "missing".into(),
            missing_paths: vec!["C:/clip.mp4".into()],
            load_warning: None,
            created_at: "now".into(),
        }
    }

    fn schedule() -> Schedule {
        Schedule {
            id: "s1".into(),
            title: "Ibadah Contoh".into(),
            service_date: Some("2026-11-10".into()),
            operator: Some("Joel".into()),
            notes: Some("Persiapkan slide transparan".into()),
            file_path: None,
            is_draft: false,
            created_at: "now".into(),
            updated_at: "now".into(),
            items: vec![
                song_item(
                    "Fajar Baru",
                    &[("Verse 1", "Pagi baru mulai"), ("Chorus", "Kita bersama")],
                ),
                blank_item("Transparan", 2),
                media_item("intro.mp4", 65000, 3),
            ],
        }
    }

    #[test]
    fn rows_split_song_slides() {
        let rows = rows(&schedule());
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].section, "Verse 1");
        assert_eq!(rows[1].section, "Chorus");
        assert_eq!(rows[2].kind, "Blank");
        assert_eq!(rows[3].kind, "Media");
        assert_eq!(rows[3].status, "Aset hilang");
        assert!(rows[3].section.contains("01:05"));
    }

    #[test]
    fn csv_has_bom_and_semicolon() {
        let csv = to_csv(&rows(&schedule()));
        assert!(csv.starts_with('\u{feff}'));
        assert!(csv.contains("No;Jenis"));
        assert!(csv.contains("Verse 1;"));
        assert!(csv.contains("\"cuing; penting\";"));
    }

    #[test]
    fn html_escapes_and_marks_warnings() {
        let rows = rows(&schedule());
        let html = to_html(&schedule(), &rows);
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("Ibadah Contoh"));
        assert!(html.contains("class=\"miss\""));
    }

    #[test]
    fn format_parse_roundtrip() {
        assert_eq!(RundownFormat::parse("csv").unwrap(), RundownFormat::Csv);
        assert_eq!(RundownFormat::parse("HTML").unwrap(), RundownFormat::Html);
        assert!(RundownFormat::parse("pdf").is_err());
    }
}
