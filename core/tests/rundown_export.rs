//! Tes integrasi ekspor rundown jadwal (CSV dan HTML).

use std::fs;
use tempfile::TempDir;
use worship_core::models::{SongInput, SongSlideInput, TextStyleOverride};
use worship_core::paths::DataPaths;
use worship_core::service::WorshipService;

fn temp_service() -> (TempDir, WorshipService) {
    let dir = TempDir::new().unwrap();
    let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
    let service = WorshipService::open(paths).unwrap();
    (dir, service)
}

fn make_song_input(title: &str) -> SongInput {
    SongInput {
        title: title.to_string(),
        alt_title: None,
        author: Some("Penulis Uji".to_string()),
        copyright: None,
        ccli_license: Some("12345678".to_string()),
        ccli_song_no: Some("99999".to_string()),
        song_number: Some("T-01".to_string()),
        notes: Some("Catatan uji".to_string()),
        style: TextStyleOverride::default(),
        favorite: false,
        slides: vec![
            SongSlideInput {
                tag_type: "verse".to_string(),
                tag_label: "Verse 1".to_string(),
                content: "Baris pertama lirik.".to_string(),
                style: TextStyleOverride::default(),
            },
            SongSlideInput {
                tag_type: "chorus".to_string(),
                tag_label: "Chorus".to_string(),
                content: "Baris kedua lirik.".to_string(),
                style: TextStyleOverride::default(),
            },
        ],
    }
}

#[test]
fn export_csv_and_html_roundtrip() {
    let (_dir, service) = temp_service();

    let song = service
        .create_song(&make_song_input("Fajar Baru"), true)
        .unwrap();
    let schedule = service
        .create_schedule("Ibadah Uji", None, Some("Operator A".to_string()), None)
        .unwrap();
    service.add_song_item(&schedule.id, &song.id, None).unwrap();

    let csv_path = format!("{}/rundown.csv", _dir.path().to_string_lossy());
    let html_path = format!("{}/rundown.html", _dir.path().to_string_lossy());

    let out_csv = service
        .export_schedule_rundown(&schedule.id, &csv_path, "csv")
        .unwrap();
    let out_html = service
        .export_schedule_rundown(&schedule.id, &html_path, "html")
        .unwrap();

    assert_eq!(out_csv, csv_path);
    assert_eq!(out_html, html_path);

    let csv = fs::read_to_string(&csv_path).unwrap();
    let html = fs::read_to_string(&html_path).unwrap();

    // CSV validasi
    assert!(csv.starts_with('\u{feff}'));
    assert!(csv.contains("No;Jenis"));
    assert!(csv.contains("Verse 1"));
    assert!(csv.contains("Chorus"));
    assert!(csv.contains("Baris pertama lirik."));
    assert!(csv.contains("Fajar Baru"));
    assert!(csv.contains("Lagu"));
    assert!(csv.contains("OK"));

    // HTML validasi
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(html.contains("Ibadah Uji"));
    assert!(html.contains("Operator A"));
    assert!(html.contains("Verse 1"));
    assert!(html.contains("Chorus"));
    assert!(html.contains("class=\"no\">1</td>"));
}

#[test]
fn export_blank_and_media_item() {
    let (_dir, service) = temp_service();
    let schedule = service
        .create_schedule("Ibadah Campuran", None, None, None)
        .unwrap();
    service
        .add_blank_item(&schedule.id, "Transparan", None)
        .unwrap();

    let path = format!("{}/mixed.csv", _dir.path().to_string_lossy());
    service
        .export_schedule_rundown(&schedule.id, &path, "csv")
        .unwrap();
    let csv = fs::read_to_string(&path).unwrap();
    assert!(csv.contains("Blank"));
    assert!(csv.contains("Transparan"));
}
