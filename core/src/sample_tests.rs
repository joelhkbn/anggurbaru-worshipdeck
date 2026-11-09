use crate::backgrounds;
use crate::db;
use crate::media;
use crate::models::{
    BackgroundInput, ProjectExportOptions, ProjectImportOptions, SongInput, SongSlideInput,
    TextStyleOverride,
};
use crate::paths::DataPaths;
use crate::project;
use crate::schedule;
use crate::songs;
use serde_json::json;
use std::fs;
use tempfile::TempDir;

struct Env {
    _dir: TempDir,
    paths: DataPaths,
    conn: rusqlite::Connection,
}

fn make_env() -> Env {
    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
    paths.ensure_dirs().unwrap();
    let mut conn = db::open(&paths.db_path).unwrap();
    db::migrate(&mut conn).unwrap();
    Env {
        _dir: dir,
        paths,
        conn,
    }
}

fn demo_song(
    title: &str,
    number: &str,
    verse: &str,
    chorus: &str,
    bridge: Option<&str>,
) -> SongInput {
    let mut slides = vec![
        SongSlideInput {
            tag_type: "verse".into(),
            tag_label: "Verse 1".into(),
            content: verse.into(),
            style: TextStyleOverride::default(),
        },
        SongSlideInput {
            tag_type: "chorus".into(),
            tag_label: "Chorus".into(),
            content: chorus.into(),
            style: TextStyleOverride::default(),
        },
    ];
    if let Some(bridge) = bridge {
        slides.push(SongSlideInput {
            tag_type: "bridge".into(),
            tag_label: "Bridge".into(),
            content: bridge.into(),
            style: TextStyleOverride::default(),
        });
    }
    SongInput {
        title: title.into(),
        alt_title: Some(format!("{title} (Demo)")),
        author: Some("Tim Contoh Anggur Baru".into()),
        copyright: Some("Original demo content - public domain".into()),
        ccli_license: None,
        ccli_song_no: None,
        song_number: Some(number.into()),
        notes: Some("Lagu contoh original; bukan lirik berhak cipta.".into()),
        style: TextStyleOverride::default(),
        favorite: title.contains("Fajar"),
        slides,
    }
}

#[test]
#[ignore]
fn generate_sample_project_files() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let sample_dir = workspace.join("sample-project");
    fs::create_dir_all(&sample_dir).unwrap();
    let media_dir = workspace.join("fixtures").join("media");
    let mut env = make_env();

    let bible_payload = json!({
        "format_version": 1,
        "translation": {
            "code": "DEMO",
            "name": "Alkitab Contoh (bukan terjemahan resmi)",
            "language": "id",
            "copyright": "Konten contoh original milik proyek Anggur Baru Worship Deck",
            "license": "Public Domain (data dummy untuk demonstrasi)",
            "source": "Sample project Anggur Baru Worship Deck"
        },
        "books": [
            {
                "code": "JHN",
                "name": "Yohanes",
                "aliases": ["Yoh", "John"],
                "canon_order": 43,
                "chapters": [
                    {"chapter": 3, "verses": [
                        {"verse": 16, "text": "Ini adalah teks contoh ayat enam belas untuk demonstrasi aplikasi. Bukan kutipan Alkitab."},
                        {"verse": 17, "text": "Ini adalah teks contoh ayat tujuh belas untuk demonstrasi aplikasi."},
                        {"verse": 18, "text": "Ini adalah teks contoh ayat delapan belas untuk demonstrasi aplikasi."}
                    ]}
                ]
            },
            {
                "code": "ROM",
                "name": "Roma",
                "aliases": ["Rom", "Romans"],
                "canon_order": 45,
                "chapters": [
                    {"chapter": 8, "verses": [
                        {"verse": 28, "text": "Ini adalah teks contoh ayat dua puluh delapan untuk demonstrasi aplikasi."}
                    ]}
                ]
            }
        ]
    });
    let bible_path = sample_dir.join("sample-bible.json");
    fs::write(
        &bible_path,
        serde_json::to_string_pretty(&bible_payload).unwrap(),
    )
    .unwrap();
    let version =
        crate::scripture::import_json(&mut env.conn, bible_path.to_str().unwrap(), true).unwrap();

    let song_one = songs::create(
        &mut env.conn,
        &demo_song(
            "Fajar Baru (Contoh)",
            "DEMO-1",
            "Pagi baru mulai bernyanyi\nHarapan bangkit di dalam hati",
            "Kita bersyukur bersama\nDalam kasih yang nyata",
            Some("Langkah kita teguh\nMembawa terang bagi sesama"),
        ),
        false,
    )
    .unwrap();
    let song_two = songs::create(
        &mut env.conn,
        &demo_song(
            "Sinar Kasih (Contoh)",
            "DEMO-2",
            "Sinar kasih menerangi jalan\nMembawa damai di setiap hati",
            "Bersama kita melangkah\nDalam terang yang abadi",
            None,
        ),
        false,
    )
    .unwrap();

    let media_files = [
        media_dir.join("worship-test-image.png"),
        media_dir.join("worship-test-video.mp4"),
        media_dir.join("worship-test-audio.mp3"),
        media_dir.join("worship-test-audio.wav"),
    ]
    .map(|path| path.display().to_string())
    .to_vec();
    let media_report = media::import_files(&env.paths, &mut env.conn, &media_files, true).unwrap();
    let image = media_report
        .assets
        .iter()
        .find(|asset| asset.kind == "image")
        .unwrap()
        .clone();
    let video = media_report
        .assets
        .iter()
        .find(|asset| asset.kind == "video")
        .unwrap()
        .clone();
    let audio = media_report
        .assets
        .iter()
        .find(|asset| asset.kind == "audio" && asset.name.ends_with(".mp3"))
        .unwrap()
        .clone();
    let wav_audio = media_report
        .assets
        .iter()
        .find(|asset| asset.kind == "audio" && asset.name.ends_with(".wav"))
        .unwrap()
        .clone();

    let schedule = schedule::create(
        &env.conn,
        &env.paths,
        "Contoh Ibadah (Demo)",
        Some("2026-11-01".into()),
        Some("Operator Demo".into()),
        Some("Proyek contoh Anggur Baru Worship Deck. Semua konten original/dummy.".into()),
    )
    .unwrap();

    let background = backgrounds::create(
        &mut env.conn,
        &env.paths,
        &BackgroundInput {
            name: "Gradient Demo".into(),
            kind: "gradient".into(),
            asset_id: None,
            color: None,
            gradient: Some(crate::models::Gradient {
                angle_deg: 135,
                from: "#1a0f26".into(),
                to: "#5a1a45".into(),
            }),
            fit: "cover".into(),
            is_global_default: true,
        },
    )
    .unwrap();

    schedule::add_song(
        &mut env.conn,
        &env.paths,
        &schedule.id,
        &song_one.id,
        None,
        true,
    )
    .unwrap();
    schedule::add_scripture(
        &mut env.conn,
        &env.paths,
        &schedule.id,
        &version.id,
        "Yoh 3:16-18",
        "one_per_slide",
        1,
        true,
        None,
    )
    .unwrap();
    schedule::add_media(
        &mut env.conn,
        &env.paths,
        &schedule.id,
        &image.id,
        "cover",
        false,
        None,
    )
    .unwrap();
    schedule::add_media(
        &mut env.conn,
        &env.paths,
        &schedule.id,
        &video.id,
        "contain",
        false,
        None,
    )
    .unwrap();
    schedule::add_media(
        &mut env.conn,
        &env.paths,
        &schedule.id,
        &audio.id,
        "contain",
        true,
        None,
    )
    .unwrap();
    schedule::add_media(
        &mut env.conn,
        &env.paths,
        &schedule.id,
        &wav_audio.id,
        "contain",
        true,
        None,
    )
    .unwrap();
    schedule::add_song(
        &mut env.conn,
        &env.paths,
        &schedule.id,
        &song_two.id,
        None,
        true,
    )
    .unwrap();
    schedule::add_blank(&mut env.conn, &env.paths, &schedule.id, "Jeda Demo", None).unwrap();
    schedule::add_logo(
        &mut env.conn,
        &env.paths,
        &schedule.id,
        "Logo / Standby",
        None,
    )
    .unwrap();

    let items = schedule::get_schedule(&env.conn, &env.paths, &schedule.id)
        .unwrap()
        .items;
    let first_song_item = items.iter().find(|item| item.item_type == "song").unwrap();
    schedule::set_background(
        &mut env.conn,
        &env.paths,
        &first_song_item.id,
        Some(&background.id),
    )
    .unwrap();
    schedule::set_audio(
        &mut env.conn,
        &env.paths,
        &first_song_item.id,
        Some(&audio.id),
        0.8,
        false,
        true,
    )
    .unwrap();
    schedule::update_notes(
        &mut env.conn,
        &env.paths,
        &first_song_item.id,
        Some("Catatan presenter demo (privat).".into()),
    )
    .unwrap();
    schedule::update_notes(
        &mut env.conn,
        &env.paths,
        &items
            .iter()
            .find(|item| item.item_type == "scripture")
            .unwrap()
            .id,
        Some("Bawa Alkitab cetak sebagai cadangan.".into()),
    )
    .unwrap();
    schedule::save(&env.conn, &env.paths, &schedule.id).unwrap();

    let project_path = sample_dir.join("Anggur_Baru_Sample.abw");
    let export = project::export_project(
        &env.paths,
        &env.conn,
        &ProjectExportOptions {
            schedule_id: schedule.id.clone(),
            target_path: project_path.display().to_string(),
            pack_media: true,
        },
    )
    .unwrap();
    assert!(export.missing_assets.is_empty());

    let song_bundle_path = sample_dir.join("sample-songs.json");
    songs::export_bundle(
        &env.conn,
        &[song_one.id.clone(), song_two.id.clone()],
        song_bundle_path.to_str().unwrap(),
    )
    .unwrap();

    fs::write(
        sample_dir.join("README.md"),
        "# Anggur Baru Worship Deck - Sample Project\n\n\
This folder contains an original, license-safe demonstration project:\n\
\n\
- `Anggur_Baru_Sample.abw` - portable schedule with packed original media (PNG, MP4 H.264/AAC, MP3, WAV).\n\
- `sample-songs.json` - two original demo songs (dummy lyrics, not copyrighted worship lyrics).\n\
- `sample-bible.json` - a tiny dummy Bible dataset with explicit license/source metadata. It is NOT a real Bible translation.\n\
\n\
All demo text and media are original fixtures created for this project. No copyrighted song lyrics, CCLI/SongSelect content, or Bible translation text is bundled.\n\
\n\
Open the `.abw` file from the app menu: File > Import .abw Project. The project includes packed media and passes checksum validation on import.\n",
    )
    .unwrap();

    let mut target = make_env();
    let import = project::import_project(
        &target.paths,
        &mut target.conn,
        &ProjectImportOptions {
            source_path: project_path.display().to_string(),
        },
    )
    .unwrap();
    assert_eq!(import.item_count, 9);
    assert!(
        import.missing_assets.is_empty(),
        "{:?}",
        import.missing_assets
    );
    println!("Sample project generated at {}", project_path.display());
}

#[test]
fn sample_project_abw_imports_cleanly() {
    let workspace = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let project_path = workspace
        .join("sample-project")
        .join("Anggur_Baru_Sample.abw");
    if !project_path.exists() {
        return;
    }
    let mut target = make_env();
    let import = project::import_project(
        &target.paths,
        &mut target.conn,
        &ProjectImportOptions {
            source_path: project_path.display().to_string(),
        },
    )
    .expect("sample project must import cleanly");
    assert_eq!(import.item_count, 9);
    assert!(
        import.missing_assets.is_empty(),
        "assets missing: {:?}",
        import.missing_assets
    );
    let substantive_warnings: Vec<_> = import
        .warnings
        .iter()
        .filter(|w| !w.starts_with("Catatan lisensi:"))
        .collect();
    assert!(
        substantive_warnings.is_empty(),
        "unexpected warnings: {:?}",
        substantive_warnings
    );
    assert_eq!(import.warnings.len(), 2, "expected license notices");
    let schedule = schedule::get_schedule(&target.conn, &target.paths, &import.schedule_id)
        .expect("imported schedule must be readable");
    assert_eq!(schedule.items.len(), 9);
}
