use crate::backgrounds;
use crate::db;
use crate::media;
use crate::models::{BackgroundInput, ItemSnapshot, SongInput, SongSlideInput, TextStyleOverride};
use crate::paths::DataPaths;
use crate::presentation::{OutputMode, PresentationEngine};
use crate::project;
use crate::schedule;
use crate::settings::AppSettings;
use crate::songs;
use image::{Rgb, RgbImage};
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

fn song_input(title: &str, first_line: &str) -> SongInput {
    SongInput {
        title: title.into(),
        alt_title: Some(format!("{title} (alt)")),
        author: Some("Original Test Author".into()),
        copyright: Some("Original fixture content".into()),
        ccli_license: None,
        ccli_song_no: None,
        song_number: Some("T-1".into()),
        notes: Some("Fixture song".into()),
        style: TextStyleOverride::default(),
        favorite: false,
        slides: vec![
            SongSlideInput {
                tag_type: "verse".into(),
                tag_label: "Verse 1".into(),
                content: format!("{first_line}\nOriginal fixture line two"),
                style: TextStyleOverride::default(),
            },
            SongSlideInput {
                tag_type: "chorus".into(),
                tag_label: "Chorus".into(),
                content: "Original fixture chorus".into(),
                style: TextStyleOverride::default(),
            },
            SongSlideInput {
                tag_type: "bridge".into(),
                tag_label: "Bridge".into(),
                content: "Original fixture bridge".into(),
                style: TextStyleOverride::default(),
            },
        ],
    }
}

fn create_image(dir: &TempDir) -> String {
    let path = dir.path().join("fixture-image.png");
    let mut image = RgbImage::new(640, 360);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        *pixel = Rgb([(x % 250) as u8, (y % 250) as u8, 140]);
    }
    image.save(&path).unwrap();
    path.display().to_string()
}

fn create_wav(dir: &TempDir) -> String {
    let path = dir.path().join("fixture-audio.wav");
    let sample_rate = 8_000u32;
    let frames = sample_rate;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + frames * 2).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(frames * 2).to_le_bytes());
    for i in 0..frames {
        let sample = (((i as f32 / sample_rate as f32) * 440.0 * std::f32::consts::TAU).sin()
            * 0.2
            * 32767.0) as i16;
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    fs::write(&path, bytes).unwrap();
    path.display().to_string()
}

fn create_bible(dir: &TempDir) -> String {
    let path = dir.path().join("bible.json");
    let payload = json!({
        "format_version": 1,
        "translation": {
            "code": "WFT",
            "name": "Workflow Fixture Bible",
            "language": "id",
            "copyright": "Original fixture content",
            "license": "Public Domain (test fixture)",
            "source": "Integration test generated"
        },
        "books": [
            {
                "code": "JHN",
                "name": "Yohanes",
                "aliases": ["Yoh", "John"],
                "canon_order": 43,
                "chapters": [
                    {"chapter": 3, "verses": [
                        {"verse": 16, "text": "Original fixture verse sixteen."},
                        {"verse": 17, "text": "Original fixture verse seventeen."},
                        {"verse": 18, "text": "Original fixture verse eighteen."}
                    ]}
                ]
            }
        ]
    });
    fs::write(&path, serde_json::to_string_pretty(&payload).unwrap()).unwrap();
    path.display().to_string()
}

fn build_env() -> (Env, String) {
    let mut env = make_env();
    let song_one = songs::create(
        &mut env.conn,
        &song_input("Fixture Song One", "First fixture line"),
        false,
    )
    .unwrap();
    let song_two = songs::create(
        &mut env.conn,
        &song_input("Fixture Song Two", "Second fixture line"),
        false,
    )
    .unwrap();
    let bible_path = create_bible(&env._dir);
    let version = crate::scripture::import_json(&mut env.conn, &bible_path, true).unwrap();
    let image_report =
        media::import_files(&env.paths, &mut env.conn, &[create_image(&env._dir)], true).unwrap();
    let image_asset = image_report.assets.into_iter().next().unwrap();
    let audio_report =
        media::import_files(&env.paths, &mut env.conn, &[create_wav(&env._dir)], true).unwrap();
    let audio_asset = audio_report.assets.into_iter().next().unwrap();
    let schedule = schedule::create(
        &env.conn,
        &env.paths,
        "Fixture Service",
        Some("2026-11-01".into()),
        Some("Integration Test".into()),
        Some("Workflow schedule notes".into()),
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
        &image_asset.id,
        "cover",
        false,
        None,
    )
    .unwrap();
    schedule::add_media(
        &mut env.conn,
        &env.paths,
        &schedule.id,
        &audio_asset.id,
        "contain",
        false,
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
    schedule::add_blank(&mut env.conn, &env.paths, &schedule.id, "Interlude", None).unwrap();
    schedule::add_logo(
        &mut env.conn,
        &env.paths,
        &schedule.id,
        "Standby Logo",
        None,
    )
    .unwrap();
    // Attach background + audio + private notes to the first song.
    let background = backgrounds::create(
        &mut env.conn,
        &env.paths,
        &BackgroundInput {
            name: "Fixture Wine Gradient".into(),
            kind: "gradient".into(),
            asset_id: None,
            color: None,
            gradient: Some(crate::models::Gradient {
                angle_deg: 135,
                from: "#22102c".into(),
                to: "#5a1a45".into(),
            }),
            fit: "cover".into(),
            is_global_default: true,
        },
    )
    .unwrap();
    let first_item = schedule::get_schedule(&env.conn, &env.paths, &schedule.id)
        .unwrap()
        .items[0]
        .clone();
    schedule::set_background(
        &mut env.conn,
        &env.paths,
        &first_item.id,
        Some(&background.id),
    )
    .unwrap();
    schedule::set_audio(
        &mut env.conn,
        &env.paths,
        &first_item.id,
        Some(&audio_asset.id),
        0.7,
        false,
        true,
    )
    .unwrap();
    schedule::update_notes(
        &mut env.conn,
        &env.paths,
        &first_item.id,
        Some("PRIVATE-PRESENTER-SECRET".into()),
    )
    .unwrap();
    (env, schedule.id)
}

fn presented_for(
    env: &Env,
    item: &crate::models::ScheduleItem,
    settings: &AppSettings,
) -> crate::presentation::PresentedItem {
    let global = schedule::global_background_for_render(&env.conn, &env.paths, settings).unwrap();
    schedule::build_presented(&env.paths, item, settings, &global).unwrap()
}

#[test]
fn full_schedule_workflow_persists_and_restores_after_reopen() {
    let (env, schedule_id) = build_env();
    let saved = schedule::save(&env.conn, &env.paths, &schedule_id).unwrap();
    assert!(!saved.is_draft);
    assert_eq!(saved.items.len(), 7);
    assert_eq!(saved.items[0].snapshot.item_type(), "song");
    assert_eq!(saved.items[1].snapshot.item_type(), "scripture");
    assert_eq!(saved.items[2].snapshot.item_type(), "media");
    assert_eq!(saved.items[3].snapshot.item_type(), "media");
    assert_eq!(saved.items[4].snapshot.item_type(), "song");
    assert_eq!(saved.items[5].snapshot.item_type(), "blank");
    assert_eq!(saved.items[6].snapshot.item_type(), "logo");
    match &saved.items[1].snapshot {
        ItemSnapshot::Scripture(scripture) => {
            assert_eq!(scripture.reference, "Yohanes 3:16-18");
            assert_eq!(scripture.slides.len(), 3);
            assert!(scripture.slides[0].content.contains("verse sixteen"));
        }
        _ => panic!("expected scripture"),
    }
    assert!(!saved.items[0].background_is_auto);
    assert!(saved.items[0].audio.is_some());
    assert_eq!(saved.items[0].resource_status, "available");
    assert!(saved.items[2].missing_paths.is_empty());

    let db_path = env.paths.db_path.clone();
    let schemas = env.conn;
    drop(schemas);
    let mut reopened = db::open(&db_path).unwrap();
    db::migrate(&mut reopened).unwrap();
    assert!(db::integrity_issues(&reopened).unwrap().is_empty());
    let restored = schedule::get_schedule(&reopened, &env.paths, &schedule_id).unwrap();
    assert_eq!(restored.title, "Fixture Service");
    assert_eq!(restored.items.len(), 7);
    assert_eq!(
        restored.items[0].notes.as_deref(),
        Some("PRIVATE-PRESENTER-SECRET")
    );
    assert!(restored
        .items
        .iter()
        .all(|item| item.resource_status == "available"));
}

#[test]
fn engine_go_live_preview_isolation_and_output_modes_with_real_schedule() {
    let (env, schedule_id) = build_env();
    let schedule = schedule::get_schedule(&env.conn, &env.paths, &schedule_id).unwrap();
    let settings = AppSettings::default();
    let mut engine = PresentationEngine::new();
    let global = schedule::global_background_for_render(&env.conn, &env.paths, &settings).unwrap();
    engine.set_global_background(global.clone());

    let first = presented_for(&env, &schedule.items[0], &settings);
    engine.set_preview(schedule.items[0].id.clone(), first, 0);
    let live_id = engine.go_live().unwrap();
    assert_eq!(live_id, schedule.items[0].id);
    let next = schedule::next_item(&env.conn, &env.paths, &live_id)
        .unwrap()
        .unwrap();
    let next_presented = presented_for(&env, &next, &settings);
    engine.set_preview(next.id.clone(), next_presented, 0);
    assert_eq!(engine.preview_item_id(), Some(next.id.as_str()));
    assert_eq!(engine.live_item_id(), Some(live_id.as_str()));

    // Preview changes must never touch Live.
    let before = engine.audience_snapshot().live.unwrap();
    engine.select_preview_slide(2);
    let after = engine.audience_snapshot().live.unwrap();
    assert_eq!(after.item_id, live_id);
    assert_eq!(after.slide_index, before.slide_index);
    assert_eq!(engine.control_snapshot().preview.unwrap().slide_index, 2);

    // Live slide navigation is independent from Preview.
    engine.next_slide();
    assert_eq!(engine.audience_snapshot().live.unwrap().slide_index, 1);
    assert_eq!(engine.control_snapshot().preview.unwrap().slide_index, 2);

    // Black/Clear/Logo preserve the live item and restore the exact slide.
    let preserved = engine.audience_snapshot();
    for mode in [
        OutputMode::Black,
        OutputMode::ClearText,
        OutputMode::Logo,
        OutputMode::Normal,
    ] {
        engine.set_output_mode(mode);
        let snapshot = engine.audience_snapshot();
        assert_eq!(snapshot.mode, mode);
        assert_eq!(snapshot.live.as_ref().unwrap().item_id, live_id);
        assert_eq!(
            snapshot.live.as_ref().unwrap().slide_index,
            preserved.live.as_ref().unwrap().slide_index
        );
        assert_eq!(
            snapshot.live.as_ref().unwrap().background.kind,
            preserved.live.as_ref().unwrap().background.kind
        );
    }
}

#[test]
fn audience_snapshot_never_contains_private_notes_or_stage_alerts() {
    let (env, schedule_id) = build_env();
    let schedule = schedule::get_schedule(&env.conn, &env.paths, &schedule_id).unwrap();
    let settings = AppSettings::default();
    let mut engine = PresentationEngine::new();
    let presented = presented_for(&env, &schedule.items[0], &settings);
    engine.set_preview(schedule.items[0].id.clone(), presented, 0);
    engine.go_live().unwrap();
    engine.trigger_alert(crate::presentation::make_alert(
        "STAGE-PRIVATE-ALERT",
        "stage",
        10,
        true,
    ));
    engine.trigger_alert(crate::presentation::make_alert(
        "Public alert text",
        "general",
        5,
        false,
    ));
    let audience_json = serde_json::to_string(&engine.audience_snapshot()).unwrap();
    assert!(!audience_json.contains("PRIVATE-PRESENTER-SECRET"));
    assert!(!audience_json.contains("STAGE-PRIVATE-ALERT"));
    assert!(audience_json.contains("Public alert text"));
    let control_json = serde_json::to_string(&engine.control_snapshot()).unwrap();
    assert!(!control_json.contains("PRIVATE-PRESENTER-SECRET"));
    let stage = engine.stage_private_snapshot(Some("PRIVATE-PRESENTER-SECRET".into()), true, true);
    let stage_json = serde_json::to_string(&stage).unwrap();
    assert!(stage_json.contains("PRIVATE-PRESENTER-SECRET"));
    assert!(stage_json.contains("STAGE-PRIVATE-ALERT"));
}

#[test]
fn draft_and_session_marker_survive_abnormal_termination() {
    let (env, schedule_id) = build_env();
    crate::settings::set_session_active(&env.conn, true).unwrap();
    let db_path = env.paths.db_path.clone();
    drop(env.conn);
    let mut reopened = db::open(&db_path).unwrap();
    db::migrate(&mut reopened).unwrap();
    assert!(db::integrity_issues(&reopened).unwrap().is_empty());
    assert!(crate::settings::is_session_active(&reopened).unwrap());
    let draft = schedule::most_recent_draft(&reopened).unwrap().unwrap();
    assert_eq!(draft.id, schedule_id);
    assert_eq!(draft.item_count, 7);
}

#[test]
fn workflow_project_roundtrip_with_media_and_text() {
    let (env, schedule_id) = build_env();
    let target = env._dir.path().join("workflow.abw");
    let export = project::export_project(
        &env.paths,
        &env.conn,
        &crate::models::ProjectExportOptions {
            schedule_id: schedule_id.clone(),
            target_path: target.display().to_string(),
            pack_media: true,
        },
    )
    .unwrap();
    assert!(export.packed_assets >= 2);
    assert!(export.missing_assets.is_empty());

    let mut target_env = make_env();
    let import = project::import_project(
        &target_env.paths,
        &mut target_env.conn,
        &crate::models::ProjectImportOptions {
            source_path: target.display().to_string(),
        },
    )
    .unwrap();
    assert_eq!(import.item_count, 7);
    assert!(import.missing_assets.is_empty());
    let imported =
        schedule::get_schedule(&target_env.conn, &target_env.paths, &import.schedule_id).unwrap();
    assert_eq!(imported.items.len(), 7);
    assert_eq!(imported.items[1].snapshot.item_type(), "scripture");
    assert!(imported.items[2].missing_paths.is_empty());
    assert!(imported.items[0].background_snapshot.is_some());
    assert!(imported.items[0].audio.is_some());
    let settings = AppSettings::default();
    let presented = presented_for(&target_env, &imported.items[0], &settings);
    assert_eq!(presented.slides.len(), 3);
    assert!(presented.audio.is_some());
}

#[test]
fn operator_prepares_and_runs_a_service_across_two_schedules() {
    use crate::service::WorshipService;

    let dir = tempfile::tempdir().unwrap();
    let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
    let service = WorshipService::open(paths).unwrap();
    let opening = service
        .create_song(&song_input("Lagu Pembuka", "Baris pembuka"), false)
        .unwrap();
    let closing = service
        .create_song(&song_input("Lagu Penutup", "Baris penutup"), false)
        .unwrap();
    let bible = service
        .import_bible_json(&create_bible(&dir), true)
        .unwrap();
    let video = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../fixtures/media/worship-test-video.mp4")
        .to_string_lossy()
        .into_owned();
    let media = service
        .import_media(std::slice::from_ref(&video), true)
        .unwrap();
    assert!(media.errors.is_empty(), "{:?}", media.errors);
    let media = &media.assets[0];
    let background = service.import_backgrounds(&[video]).unwrap();
    assert!(background.errors.is_empty(), "{:?}", background.errors);
    let make_background = |name: &str, color: &str, asset_id: Option<String>| {
        service
            .create_background(&BackgroundInput {
                name: name.into(),
                kind: if asset_id.is_some() { "video" } else { "color" }.into(),
                asset_id,
                color: Some(color.into()),
                gradient: None,
                fit: "cover".into(),
                is_global_default: false,
            })
            .unwrap()
            .id
    };
    let video_background = make_background(
        "Video Pembuka",
        "#121621",
        Some(background.assets[0].id.clone()),
    );
    let vj_background = make_background("Latar VJ", "#442244", None);
    let closing_background = make_background("Latar Penutup", "#224444", None);
    let first = service
        .create_schedule("Ibadah Pagi", None, None, None)
        .unwrap();
    let second = service
        .create_schedule("Ibadah Sore", None, None, None)
        .unwrap();
    service.open_schedule(&first.id, false).unwrap();

    let preview = || service.control_snapshot().unwrap().preview.unwrap();
    let audience = || service.audience_snapshot().unwrap();
    let live = || audience().live.unwrap();

    service.preview_song(&opening.id).unwrap();
    assert_eq!(preview().title, opening.title);
    let opening_item = service.add_song_item(&first.id, &opening.id, None).unwrap();
    service
        .preview_scripture(&bible.id, "Yoh 3:16-18", "one_per_slide", 1, true)
        .unwrap();
    assert_eq!(preview().slide_count, 3);
    let scripture_item = service
        .add_scripture_item(
            &first.id,
            &bible.id,
            "Yoh 3:16-18",
            "one_per_slide",
            1,
            true,
            Some(&opening_item.item_id),
        )
        .unwrap();
    service.preview_media(&media.id).unwrap();
    assert_eq!(preview().media.unwrap().kind, "video");
    assert!(audience().live.is_none());
    assert_eq!(service.current_schedule().unwrap().unwrap().items.len(), 2);
    let media_item = service
        .add_media_item(
            &first.id,
            &media.id,
            "contain",
            false,
            Some(&scripture_item.item_id),
        )
        .unwrap();

    service.preview_item(&opening_item.item_id, 0).unwrap();
    service
        .set_preview_background(Some(&video_background))
        .unwrap();
    assert_eq!(
        preview().background.id.as_deref(),
        Some(video_background.as_str())
    );
    assert!(audience().live.is_none());
    assert_eq!(service.go_live().unwrap(), opening_item.item_id);
    assert_eq!(live().background.kind, "video");
    assert_eq!(preview().item_id, scripture_item.item_id);
    assert_eq!(service.control_snapshot().unwrap().live_slides.len(), 3);
    service.live_jump_slide(3).unwrap();
    assert_eq!(live().slide_index, 2);

    service.set_vj_background(&vj_background).unwrap();
    assert_eq!(
        live().background.id.as_deref(),
        Some(vj_background.as_str())
    );
    assert_eq!(live().slide_index, 2);
    service.clear_vj_background().unwrap();
    service.set_output_mode("clear_text").unwrap();
    assert_eq!(audience().mode, OutputMode::ClearText);
    assert_eq!(
        live().background.id.as_deref(),
        Some(video_background.as_str())
    );
    service.set_output_mode("normal").unwrap();
    assert_eq!(audience().mode, OutputMode::Normal);
    assert_eq!(live().slide_index, 2);

    service.go_live_next_item().unwrap();
    assert_eq!(live().item_id, scripture_item.item_id);
    service.live_jump_slide(2).unwrap();
    assert_eq!(live().slide_index, 1);

    service.open_schedule(&second.id, false).unwrap();
    assert_eq!(live().item_id, scripture_item.item_id);
    assert_eq!(live().slide_index, 1);
    assert!(service.control_snapshot().unwrap().preview.is_none());
    let closing_item = service
        .add_song_item(&second.id, &closing.id, None)
        .unwrap();
    service.preview_item(&closing_item.item_id, 0).unwrap();
    service
        .set_preview_background(Some(&closing_background))
        .unwrap();
    assert_eq!(live().item_id, scripture_item.item_id);
    service.go_live_next_item().unwrap();
    assert_eq!(live().item_id, media_item.item_id);
    assert_eq!(live().media.unwrap().kind, "video");
    assert_eq!(preview().item_id, closing_item.item_id);
    assert_eq!(
        preview().background.id.as_deref(),
        Some(closing_background.as_str())
    );

    assert_eq!(service.go_live().unwrap(), closing_item.item_id);
    assert_eq!(
        live().background.id.as_deref(),
        Some(closing_background.as_str())
    );
    service.stop_live().unwrap();
    assert!(audience().live.is_none());
    assert_eq!(service.current_schedule().unwrap().unwrap().id, second.id);
}
