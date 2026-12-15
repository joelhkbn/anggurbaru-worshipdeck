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

#[test]
fn export_scripture_logo_background_audio_and_html_escaping() {
    let (_dir, service) = temp_service();
    let bible_path = _dir.path().join("bible.json");
    fs::write(
        &bible_path,
        r#"{
            "format_version": 1,
            "translation": {
                "code": "TST",
                "name": "Alkitab Uji",
                "language": "id",
                "copyright": "Fixture",
                "license": "Public Domain",
                "source": "Test"
            },
            "books": [{
                "code": "JOH",
                "name": "Yohanes",
                "aliases": ["John"],
                "canon_order": 43,
                "chapters": [{
                    "chapter": 3,
                    "verses": [{"verse": 16, "text": "Karena begitu besar kasih <Allah> & dunia."}]
                }]
            }]
        }"#,
    )
    .unwrap();
    let bible = service
        .import_bible_json(bible_path.to_str().unwrap(), true)
        .unwrap();

    let wav_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/media/worship-test-audio.wav");
    let audio = if wav_path.exists() {
        Some(
            service
                .import_media(&[wav_path.display().to_string()], true)
                .unwrap()
                .assets
                .remove(0),
        )
    } else {
        None
    };

    let bg = service
        .create_background(&worship_core::models::BackgroundInput {
            name: "Biru <Tenang>".into(),
            kind: "color".into(),
            color: Some("#112233".into()),
            asset_id: None,
            gradient: None,
            fit: "cover".into(),
            is_global_default: false,
        })
        .unwrap();

    let schedule = service
        .create_schedule(
            "Ibadah <Khusus> & \"Doa\"",
            Some("2026-12-13".into()),
            Some("Op'1".into()),
            Some("Catatan <script>alert(1)</script>".into()),
        )
        .unwrap();
    let added = service
        .add_scripture_item(
            &schedule.id,
            &bible.id,
            "Yohanes 3:16",
            "one_per_slide",
            1,
            true,
            None,
        )
        .unwrap();
    service
        .set_item_background(&added.item_id, Some(&bg.id))
        .unwrap();
    if let Some(ref audio_asset) = audio {
        service
            .set_item_audio(&added.item_id, Some(&audio_asset.id), 0.75, true, false)
            .unwrap();
    }
    service
        .add_logo_item(&schedule.id, "Logo Gereja", Some(&added.item_id))
        .unwrap();

    let html_path = _dir.path().join("escaped.html");
    let csv_path = _dir.path().join("escaped.csv");
    service
        .export_schedule_rundown(&schedule.id, html_path.to_str().unwrap(), "html")
        .unwrap();
    service
        .export_schedule_rundown(&schedule.id, csv_path.to_str().unwrap(), "csv")
        .unwrap();

    let html = fs::read_to_string(&html_path).unwrap();
    assert!(!html.contains("<script>alert(1)</script>"));
    assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
    assert!(html.contains("Ibadah &lt;Khusus&gt; &amp; &quot;Doa&quot;"));
    assert!(html.contains("Op&#39;1"));
    assert!(html.contains("Yohanes 3:16"));
    assert!(html.contains("Logo Gereja"));
    assert!(html.contains("Warna: Biru &lt;Tenang&gt;"));
    if audio.is_some() {
        assert!(html.contains("(bisu)"));
    }

    let csv = fs::read_to_string(&csv_path).unwrap();
    assert!(csv.contains("Ayat;Yohanes 3:16;"));
    assert!(csv.contains("Logo;Logo Gereja;"));

    assert!(service
        .export_schedule_rundown(&schedule.id, csv_path.to_str().unwrap(), "xlsx")
        .is_err());
    assert!(service
        .export_schedule_rundown("missing-schedule", csv_path.to_str().unwrap(), "csv")
        .is_err());
}
