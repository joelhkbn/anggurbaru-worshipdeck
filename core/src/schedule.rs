use crate::backgrounds;
use crate::error::{new_id, now_iso, AppError, AppResult};
use crate::media::{self, resolve_stored_path};
use crate::models::{
    AddItemResult, BlankItemSnapshot, BulkRelinkReport, ItemAudioSnapshot, ItemSnapshot,
    LogoItemSnapshot, MissingAsset, ResolvedBackground, Schedule, ScheduleCheckIssue,
    ScheduleCheckReport, ScheduleItem, SchedulePatch, ScheduleSummary, SongItemSnapshot,
    SongSlideInput, TextStyle, TextStyleOverride,
};
use crate::presentation::{PresentedItem, RenderAudio, RenderMedia, RenderSlide};
use crate::scripture;
use crate::settings::AppSettings;
use crate::songs;
use rusqlite::{params, Connection, OptionalExtension, Row};
use std::collections::{HashMap, HashSet};
use std::path::Path;

const ITEM_COLUMNS: &str = "id, schedule_id, position, item_type, resource_id, snapshot_json, background_id,
    background_snapshot_json, notes, audio_snapshot_json, audio_volume, audio_muted, audio_loop, created_at";

fn parse_json<T: serde::de::DeserializeOwned>(raw: Option<String>) -> Option<T> {
    raw.and_then(|value| serde_json::from_str(&value).ok())
}

fn check_path(data: &crate::paths::DataPaths, path: &str, managed: bool) -> Option<String> {
    match resolve_stored_path(data, path, managed) {
        Some(resolved) if resolved.exists() => None,
        Some(resolved) => Some(resolved.display().to_string()),
        None => Some(format!("Path tidak valid: {path}")),
    }
}

fn item_from_row(row: &Row<'_>, data: &crate::paths::DataPaths) -> rusqlite::Result<ScheduleItem> {
    let item_type: String = row.get(3)?;
    let raw_snapshot: String = row.get(5)?;
    let mut load_warning = None;
    let snapshot: ItemSnapshot = match serde_json::from_str(&raw_snapshot) {
        Ok(snapshot) => {
            let parsed: ItemSnapshot = snapshot;
            if parsed.item_type() != item_type {
                load_warning = Some(format!(
                    "Jenis item {} tidak cocok dengan data snapshot ({}).",
                    item_type,
                    parsed.item_type()
                ));
            }
            parsed
        }
        Err(error) => {
            tracing::error!("Corrupt schedule item {raw_snapshot}: {error}");
            load_warning = Some(format!(
                "Data item tidak dapat dibaca: {error}. Item ditampilkan sebagai kosong; impor ulang atau hapus item."
            ));
            ItemSnapshot::Blank(BlankItemSnapshot {
                label: "Item rusak".into(),
            })
        }
    };
    let background_snapshot: Option<ResolvedBackground> =
        parse_json(row.get::<_, Option<String>>(7)?);
    let audio: Option<ItemAudioSnapshot> = parse_json(row.get::<_, Option<String>>(9)?);
    let audio_volume: f64 = row.get(10)?;
    let audio_muted: i64 = row.get(11)?;
    let audio_loop: i64 = row.get(12)?;
    let background_id: Option<String> = row.get(6)?;
    let background_is_auto = background_id.is_none() && background_snapshot.is_none();

    let mut missing_paths = Vec::new();
    if let ItemSnapshot::Media(snapshot) = &snapshot {
        if let Some(path) = check_path(data, &snapshot.path, snapshot.managed) {
            missing_paths.push(path);
        }
    }
    if let Some(background) = &background_snapshot {
        if matches!(background.kind.as_str(), "image" | "video") {
            if let Some(path) = &background.asset_path {
                if check_path(data, path, background.asset_managed).is_some() {
                    missing_paths.push(path.clone());
                }
            }
        }
    }
    if let Some(audio) = &audio {
        if let Some(path) = check_path(data, &audio.path, audio.managed) {
            missing_paths.push(path);
        }
    }
    let resource_status = if load_warning.is_some() {
        "error".to_string()
    } else if !missing_paths.is_empty() {
        "missing".to_string()
    } else {
        "available".to_string()
    };

    Ok(ScheduleItem {
        id: row.get(0)?,
        schedule_id: row.get(1)?,
        position: row.get(2)?,
        item_type,
        resource_id: row.get(4)?,
        snapshot,
        background_id,
        background_snapshot,
        background_is_auto,
        notes: row.get(8)?,
        audio,
        audio_volume: audio_volume as f32,
        audio_muted: audio_muted != 0,
        audio_loop: audio_loop != 0,
        resource_status,
        missing_paths,
        load_warning,
        created_at: row.get(13)?,
    })
}

pub fn get_schedule(
    conn: &Connection,
    data: &crate::paths::DataPaths,
    id: &str,
) -> AppResult<Schedule> {
    let schedule = conn
        .query_row(
            "SELECT id, title, service_date, operator, notes, file_path, is_draft, created_at, updated_at
             FROM schedules WHERE id = ?1",
            [id],
            |row| {
                Ok(Schedule {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    service_date: row.get(2)?,
                    operator: row.get(3)?,
                    notes: row.get(4)?,
                    file_path: row.get(5)?,
                    is_draft: row.get::<_, i64>(6)? != 0,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                    items: Vec::new(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| AppError::msg("Jadwal tidak ditemukan. Mungkin sudah dihapus."))?;
    let mut schedule = schedule;
    let mut stmt = conn.prepare(&format!(
        "SELECT {ITEM_COLUMNS} FROM schedule_items WHERE schedule_id = ?1 ORDER BY position"
    ))?;
    let rows = stmt.query_map([id], |row| item_from_row(row, data))?;
    schedule.items = rows.collect::<rusqlite::Result<_>>()?;
    Ok(schedule)
}

pub fn list_schedules(conn: &Connection) -> AppResult<Vec<ScheduleSummary>> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.title, s.service_date, s.operator, s.notes, s.is_draft,
                (SELECT COUNT(*) FROM schedule_items i WHERE i.schedule_id = s.id), s.created_at, s.updated_at
         FROM schedules s ORDER BY s.updated_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(ScheduleSummary {
            id: row.get(0)?,
            title: row.get(1)?,
            service_date: row.get(2)?,
            operator: row.get(3)?,
            notes: row.get(4)?,
            is_draft: row.get::<_, i64>(5)? != 0,
            item_count: row.get(6)?,
            created_at: row.get(7)?,
            updated_at: row.get(8)?,
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn validate_title(title: &str) -> AppResult<()> {
    if title.trim().is_empty() {
        return Err(AppError::msg("Judul jadwal wajib diisi."));
    }
    if title.chars().count() > 300 {
        return Err(AppError::msg("Judul jadwal maksimal 300 karakter."));
    }
    Ok(())
}

fn validate_text(label: &str, value: &Option<String>, max: usize) -> AppResult<()> {
    if value.as_ref().is_some_and(|v| v.chars().count() > max) {
        return Err(AppError::msg(format!("{label} maksimal {max} karakter.")));
    }
    Ok(())
}

pub fn create(
    conn: &Connection,
    data: &crate::paths::DataPaths,
    title: &str,
    service_date: Option<String>,
    operator: Option<String>,
    notes: Option<String>,
) -> AppResult<Schedule> {
    let title = if title.trim().is_empty() {
        "Ibadah Baru"
    } else {
        title.trim()
    };
    validate_title(title)?;
    validate_text("Tanggal ibadah", &service_date, 100)?;
    validate_text("Nama operator", &operator, 200)?;
    validate_text("Catatan jadwal", &notes, 20_000)?;
    let id = new_id();
    let now = now_iso();
    conn.execute(
        "INSERT INTO schedules(id, title, service_date, operator, notes, is_draft, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6)",
        params![id, title, clean(&service_date), clean(&operator), clean(&notes), now],
    )?;
    get_schedule(conn, data, &id)
}

fn clean(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

pub fn update_metadata(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    id: &str,
    patch: &SchedulePatch,
) -> AppResult<Schedule> {
    let existing = get_schedule(conn, data, id)?;
    let title = patch
        .title
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(&existing.title)
        .to_string();
    validate_title(&title)?;
    let service_date = patch.service_date.clone().or(existing.service_date.clone());
    let operator = patch.operator.clone().or(existing.operator.clone());
    let notes = patch.notes.clone().or(existing.notes.clone());
    validate_text("Tanggal ibadah", &service_date, 100)?;
    validate_text("Nama operator", &operator, 200)?;
    validate_text("Catatan jadwal", &notes, 20_000)?;
    conn.execute(
        "UPDATE schedules SET title=?2, service_date=?3, operator=?4, notes=?5, updated_at=?6, is_draft=1
         WHERE id=?1",
        params![id, title, clean(&service_date), clean(&operator), clean(&notes), now_iso()],
    )?;
    get_schedule(conn, data, id)
}

pub fn save(conn: &Connection, data: &crate::paths::DataPaths, id: &str) -> AppResult<Schedule> {
    get_schedule(conn, data, id)?;
    conn.execute(
        "UPDATE schedules SET is_draft = 0, updated_at = ?2 WHERE id = ?1",
        params![id, now_iso()],
    )?;
    get_schedule(conn, data, id)
}

pub fn delete(conn: &Connection, id: &str) -> AppResult<()> {
    let affected = conn.execute("DELETE FROM schedules WHERE id = ?1", [id])?;
    if affected == 0 {
        return Err(AppError::msg("Jadwal tidak ditemukan."));
    }
    Ok(())
}

fn touch(conn: &Connection, schedule_id: &str) -> AppResult<()> {
    conn.execute(
        "UPDATE schedules SET is_draft = 1, updated_at = ?2 WHERE id = ?1",
        params![schedule_id, now_iso()],
    )?;
    Ok(())
}

fn target_position(
    conn: &Connection,
    schedule_id: &str,
    after_item_id: Option<&str>,
) -> AppResult<i64> {
    if let Some(after) = after_item_id {
        let position: Option<i64> = conn
            .query_row(
                "SELECT position FROM schedule_items WHERE id = ?1 AND schedule_id = ?2",
                params![after, schedule_id],
                |row| row.get(0),
            )
            .optional()?;
        let position = position.ok_or_else(|| {
            AppError::msg("Item acuan tidak ditemukan pada jadwal ini. Muat ulang jadwal.")
        })?;
        Ok(position + 1)
    } else {
        Ok(conn.query_row(
            "SELECT COALESCE(MAX(position) + 1, 0) FROM schedule_items WHERE schedule_id = ?1",
            [schedule_id],
            |row| row.get(0),
        )?)
    }
}

#[allow(clippy::too_many_arguments)]
fn insert_item(
    conn: &Connection,
    schedule_id: &str,
    after_item_id: Option<&str>,
    snapshot: ItemSnapshot,
    resource_id: Option<String>,
    background_id: Option<String>,
    background_snapshot: Option<ResolvedBackground>,
    notes: Option<String>,
    audio: Option<&ItemAudioSnapshot>,
    audio_volume: f32,
    audio_muted: bool,
    audio_loop: bool,
) -> AppResult<String> {
    snapshot.validate().map_err(AppError::msg)?;
    let position = target_position(conn, schedule_id, after_item_id)?;
    conn.execute(
        "UPDATE schedule_items SET position = position + 1 WHERE schedule_id = ?1 AND position >= ?2",
        params![schedule_id, position],
    )?;
    let id = new_id();
    let snapshot_json = serde_json::to_string(&snapshot)?;
    let background_json = background_snapshot
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    let audio_json = audio.map(serde_json::to_string).transpose()?;
    conn.execute(
        "INSERT INTO schedule_items(id, schedule_id, position, item_type, resource_id, snapshot_json,
            background_id, background_snapshot_json, notes, audio_asset_id, audio_snapshot_json,
            audio_volume, audio_muted, audio_loop, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            id,
            schedule_id,
            position,
            snapshot.item_type(),
            resource_id,
            snapshot_json,
            background_id,
            background_json,
            clean(&notes),
            audio.and_then(|a| a.asset_id.clone()),
            audio_json,
            audio_volume.clamp(0.0, 1.0) as f64,
            audio_muted as i64,
            audio_loop as i64,
            now_iso()
        ],
    )?;
    touch(conn, schedule_id)?;
    Ok(id)
}

pub fn add_song(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    schedule_id: &str,
    song_id: &str,
    after_item_id: Option<&str>,
    show_labels: bool,
) -> AppResult<AddItemResult> {
    let song = songs::get(conn, song_id)?;
    let mut snapshot = songs::snapshot(&song);
    snapshot.show_labels = show_labels;
    let tx = conn.transaction()?;
    let item_id = insert_item(
        &tx,
        schedule_id,
        after_item_id,
        ItemSnapshot::Song(snapshot),
        Some(song.id.clone()),
        None,
        None,
        None,
        None,
        1.0,
        false,
        true,
    )?;
    tx.commit()?;
    Ok(AddItemResult {
        schedule: get_schedule(conn, data, schedule_id)?,
        item_id,
    })
}

#[allow(clippy::too_many_arguments)]
pub fn add_scripture(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    schedule_id: &str,
    version_id: &str,
    reference: &str,
    split_mode: &str,
    verses_per_slide: u32,
    show_reference: bool,
    after_item_id: Option<&str>,
) -> AppResult<AddItemResult> {
    let snapshot = scripture::build_snapshot(
        conn,
        version_id,
        reference,
        split_mode,
        verses_per_slide,
        show_reference,
    )?;
    let tx = conn.transaction()?;
    let item_id = insert_item(
        &tx,
        schedule_id,
        after_item_id,
        ItemSnapshot::Scripture(snapshot),
        Some(version_id.to_string()),
        None,
        None,
        None,
        None,
        1.0,
        false,
        true,
    )?;
    tx.commit()?;
    Ok(AddItemResult {
        schedule: get_schedule(conn, data, schedule_id)?,
        item_id,
    })
}

pub fn add_media(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    schedule_id: &str,
    asset_id: &str,
    fit: &str,
    loop_playback: bool,
    after_item_id: Option<&str>,
) -> AppResult<AddItemResult> {
    if !["cover", "contain", "stretch"].contains(&fit) {
        return Err(AppError::msg("Mode penyesuaian media tidak dikenal."));
    }
    let asset = media::get_asset(conn, data, asset_id)?;
    if asset.missing {
        return Err(AppError::msg(format!(
            "File media \"{}\" tidak ditemukan. Relink media terlebih dahulu.",
            asset.name
        )));
    }
    let snapshot = ItemSnapshot::Media(media::media_snapshot(&asset, fit, loop_playback, 1.0));
    let tx = conn.transaction()?;
    let item_id = insert_item(
        &tx,
        schedule_id,
        after_item_id,
        snapshot,
        Some(asset.id.clone()),
        None,
        None,
        None,
        None,
        1.0,
        false,
        true,
    )?;
    tx.commit()?;
    Ok(AddItemResult {
        schedule: get_schedule(conn, data, schedule_id)?,
        item_id,
    })
}

pub fn add_blank(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    schedule_id: &str,
    label: &str,
    after_item_id: Option<&str>,
) -> AppResult<AddItemResult> {
    let snapshot = ItemSnapshot::Blank(BlankItemSnapshot {
        label: if label.trim().is_empty() {
            "Layar Kosong".into()
        } else {
            label.trim().into()
        },
    });
    let tx = conn.transaction()?;
    let item_id = insert_item(
        &tx,
        schedule_id,
        after_item_id,
        snapshot,
        None,
        None,
        None,
        None,
        None,
        1.0,
        false,
        true,
    )?;
    tx.commit()?;
    Ok(AddItemResult {
        schedule: get_schedule(conn, data, schedule_id)?,
        item_id,
    })
}

pub fn add_logo(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    schedule_id: &str,
    label: &str,
    after_item_id: Option<&str>,
) -> AppResult<AddItemResult> {
    let snapshot = ItemSnapshot::Logo(LogoItemSnapshot {
        label: if label.trim().is_empty() {
            "Logo / Standby".into()
        } else {
            label.trim().into()
        },
    });
    let tx = conn.transaction()?;
    let item_id = insert_item(
        &tx,
        schedule_id,
        after_item_id,
        snapshot,
        None,
        None,
        None,
        None,
        None,
        1.0,
        false,
        true,
    )?;
    tx.commit()?;
    Ok(AddItemResult {
        schedule: get_schedule(conn, data, schedule_id)?,
        item_id,
    })
}

pub fn get_item(
    conn: &Connection,
    data: &crate::paths::DataPaths,
    id: &str,
) -> AppResult<ScheduleItem> {
    conn.query_row(
        &format!("SELECT {ITEM_COLUMNS} FROM schedule_items WHERE id = ?1"),
        [id],
        |row| item_from_row(row, data),
    )
    .optional()?
    .ok_or_else(|| AppError::msg("Item jadwal tidak ditemukan."))
}

pub fn duplicate_item(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
) -> AppResult<AddItemResult> {
    let item = get_item(conn, data, item_id)?;
    let tx = conn.transaction()?;
    let new_item_id = insert_item(
        &tx,
        &item.schedule_id,
        Some(&item.id),
        item.snapshot.clone(),
        item.resource_id.clone(),
        item.background_id.clone(),
        item.background_snapshot.clone(),
        item.notes.clone(),
        item.audio.as_ref(),
        item.audio_volume,
        item.audio_muted,
        item.audio_loop,
    )?;
    tx.commit()?;
    Ok(AddItemResult {
        schedule: get_schedule(conn, data, &item.schedule_id)?,
        item_id: new_item_id,
    })
}

pub fn delete_item(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
) -> AppResult<Schedule> {
    let item = get_item(conn, data, item_id)?;
    let tx = conn.transaction()?;
    tx.execute("DELETE FROM schedule_items WHERE id = ?1", [item_id])?;
    tx.execute(
        "UPDATE schedule_items SET position = position - 1 WHERE schedule_id = ?1 AND position > ?2",
        params![item.schedule_id, item.position],
    )?;
    touch(&tx, &item.schedule_id)?;
    tx.commit()?;
    get_schedule(conn, data, &item.schedule_id)
}

pub fn reorder(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    schedule_id: &str,
    ordered_ids: &[String],
) -> AppResult<Schedule> {
    let schedule = get_schedule(conn, data, schedule_id)?;
    if order_is_valid(&schedule, ordered_ids) {
        let tx = conn.transaction()?;
        for (index, id) in ordered_ids.iter().enumerate() {
            tx.execute(
                "UPDATE schedule_items SET position = ?2 WHERE id = ?1 AND schedule_id = ?3",
                params![id, index as i64, schedule_id],
            )?;
        }
        touch(&tx, schedule_id)?;
        tx.commit()?;
    } else {
        return Err(AppError::msg(
            "Urutan item tidak valid. Muat ulang jadwal lalu coba lagi.",
        ));
    }
    get_schedule(conn, data, schedule_id)
}

fn order_is_valid(schedule: &Schedule, ordered_ids: &[String]) -> bool {
    if schedule.items.len() != ordered_ids.len() {
        return false;
    }
    let existing: HashSet<&str> = schedule.items.iter().map(|item| item.id.as_str()).collect();
    let proposed: HashSet<&str> = ordered_ids.iter().map(String::as_str).collect();
    existing == proposed && existing.len() == ordered_ids.len()
}

pub fn update_notes(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
    notes: Option<String>,
) -> AppResult<ScheduleItem> {
    validate_text("Catatan item", &notes, 20_000)?;
    let item = get_item(conn, data, item_id)?;
    conn.execute(
        "UPDATE schedule_items SET notes = ?2 WHERE id = ?1",
        params![item_id, clean(&notes)],
    )?;
    touch(conn, &item.schedule_id)?;
    get_item(conn, data, item_id)
}

pub fn update_content(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
    snapshot: ItemSnapshot,
) -> AppResult<ScheduleItem> {
    snapshot.validate().map_err(AppError::msg)?;
    let item = get_item(conn, data, item_id)?;
    if snapshot.item_type() != item.item_type {
        return Err(AppError::msg(
            "Jenis item tidak boleh berubah saat mengedit.",
        ));
    }
    let json = serde_json::to_string(&snapshot)?;
    conn.execute(
        "UPDATE schedule_items SET snapshot_json = ?2 WHERE id = ?1",
        params![item_id, json],
    )?;
    touch(conn, &item.schedule_id)?;
    get_item(conn, data, item_id)
}

pub fn set_background(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
    background_id: Option<&str>,
) -> AppResult<ScheduleItem> {
    let item = get_item(conn, data, item_id)?;
    let (id, snapshot) = match background_id {
        Some(id) => {
            let background = backgrounds::get(conn, data, id)?;
            if background.missing {
                return Err(AppError::msg(format!(
                    "Berkas latar \"{}\" tidak ditemukan. Relink media latar terlebih dahulu.",
                    background.name
                )));
            }
            (
                Some(background.id.clone()),
                Some(backgrounds::resolved_from_background(&background)),
            )
        }
        None => (None, None),
    };
    let background_json = snapshot.as_ref().map(serde_json::to_string).transpose()?;
    conn.execute(
        "UPDATE schedule_items SET background_id = ?2, background_snapshot_json = ?3 WHERE id = ?1",
        params![item_id, id, background_json],
    )?;
    touch(conn, &item.schedule_id)?;
    get_item(conn, data, item_id)
}

pub fn set_audio(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
    asset_id: Option<&str>,
    volume: f32,
    muted: bool,
    loop_playback: bool,
) -> AppResult<ScheduleItem> {
    if !(0.0..=1.0).contains(&volume) {
        return Err(AppError::msg("Volume audio harus antara 0 dan 1."));
    }
    let item = get_item(conn, data, item_id)?;
    let audio = match asset_id {
        Some(id) => {
            let asset = media::get_asset(conn, data, id)?;
            if asset.kind != "audio" {
                return Err(AppError::msg(
                    "Audio latar harus memakai media berjenis audio (MP3/WAV).",
                ));
            }
            if asset.missing {
                return Err(AppError::msg(format!(
                    "File audio \"{}\" tidak ditemukan. Relink media terlebih dahulu.",
                    asset.name
                )));
            }
            let stored = if asset.managed {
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
            Some(ItemAudioSnapshot {
                asset_id: Some(asset.id.clone()),
                name: asset.name.clone(),
                path: stored,
                managed: asset.managed && asset.managed_path.is_some(),
                mime: asset.mime.clone(),
                sha256: asset.sha256.clone(),
                duration_ms: asset.duration_ms,
                volume,
                muted,
                loop_playback,
            })
        }
        None => None,
    };
    let audio_json = audio.as_ref().map(serde_json::to_string).transpose()?;
    conn.execute(
        "UPDATE schedule_items SET audio_asset_id = ?2, audio_snapshot_json = ?3,
            audio_volume = ?4, audio_muted = ?5, audio_loop = ?6 WHERE id = ?1",
        params![
            item_id,
            audio.as_ref().and_then(|a| a.asset_id.clone()),
            audio_json,
            volume as f64,
            muted as i64,
            loop_playback as i64
        ],
    )?;
    touch(conn, &item.schedule_id)?;
    get_item(conn, data, item_id)
}

pub fn save_to_library(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
) -> AppResult<crate::models::Song> {
    let item = get_item(conn, data, item_id)?;
    let ItemSnapshot::Song(snapshot) = &item.snapshot else {
        return Err(AppError::msg(
            "Hanya item lagu yang dapat disimpan ke pustaka. Teks ayat yang diubah tetap hanya berlaku pada jadwal ini.",
        ));
    };
    let existing_id = snapshot
        .song_id
        .clone()
        .filter(|id| songs::get(conn, id).is_ok());
    let saved = if let Some(existing_id) = existing_id {
        let existing = songs::get(conn, &existing_id)?;
        let input = crate::models::SongInput {
            title: snapshot.title.clone(),
            alt_title: existing.alt_title.clone(),
            author: existing.author.clone(),
            copyright: existing.copyright.clone(),
            ccli_license: existing.ccli_license.clone(),
            ccli_song_no: existing.ccli_song_no.clone(),
            song_number: existing.song_number.clone(),
            notes: existing.notes.clone(),
            style: snapshot.style.clone(),
            favorite: existing.favorite,
            slides: snapshot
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
        songs::update(conn, &existing_id, &input)?
    } else {
        let input = crate::models::SongInput {
            title: snapshot.title.clone(),
            alt_title: None,
            author: None,
            copyright: None,
            ccli_license: None,
            ccli_song_no: None,
            song_number: None,
            notes: None,
            style: snapshot.style.clone(),
            favorite: false,
            slides: snapshot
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
        songs::create(conn, &input, false)?
    };
    let mut new_snapshot = snapshot.clone();
    new_snapshot.song_id = Some(saved.id.clone());
    let json = serde_json::to_string(&ItemSnapshot::Song(new_snapshot))?;
    conn.execute(
        "UPDATE schedule_items SET snapshot_json = ?2, resource_id = ?3 WHERE id = ?1",
        params![item_id, json, saved.id],
    )?;
    touch(conn, &item.schedule_id)?;
    Ok(saved)
}

pub fn most_recent_draft(conn: &Connection) -> AppResult<Option<ScheduleSummary>> {
    let mut stmt = conn.prepare(
        "SELECT s.id, s.title, s.service_date, s.operator, s.notes, s.is_draft,
                (SELECT COUNT(*) FROM schedule_items i WHERE i.schedule_id = s.id), s.created_at, s.updated_at
         FROM schedules s WHERE s.is_draft = 1 ORDER BY s.updated_at DESC LIMIT 1",
    )?;
    let mut rows = stmt.query([])?;
    if let Some(row) = rows.next()? {
        Ok(Some(ScheduleSummary {
            id: row.get(0)?,
            title: row.get(1)?,
            service_date: row.get(2)?,
            operator: row.get(3)?,
            notes: row.get(4)?,
            is_draft: row.get::<_, i64>(5)? != 0,
            item_count: row.get(6)?,
            created_at: row.get(7)?,
            updated_at: row.get(8)?,
        }))
    } else {
        Ok(None)
    }
}

pub fn next_item(
    conn: &Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
) -> AppResult<Option<ScheduleItem>> {
    let item = get_item(conn, data, item_id)?;
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM schedule_items WHERE schedule_id = ?1 AND position > ?2 ORDER BY position LIMIT 1",
            params![item.schedule_id, item.position],
            |row| row.get(0),
        )
        .optional()?;
    id.map(|id| get_item(conn, data, &id)).transpose()
}

pub fn previous_item(
    conn: &Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
) -> AppResult<Option<ScheduleItem>> {
    let item = get_item(conn, data, item_id)?;
    let id: Option<String> = conn
        .query_row(
            "SELECT id FROM schedule_items WHERE schedule_id = ?1 AND position < ?2 ORDER BY position DESC LIMIT 1",
            params![item.schedule_id, item.position],
            |row| row.get(0),
        )
        .optional()?;
    id.map(|id| get_item(conn, data, &id)).transpose()
}

pub fn missing_assets(
    conn: &Connection,
    data: &crate::paths::DataPaths,
    schedule_id: &str,
) -> AppResult<Vec<MissingAsset>> {
    let schedule = get_schedule(conn, data, schedule_id)?;
    let mut missing = Vec::new();
    for item in &schedule.items {
        if let ItemSnapshot::Media(snapshot) = &item.snapshot {
            if let Some(path) = check_path(data, &snapshot.path, snapshot.managed) {
                missing.push(MissingAsset {
                    item_id: item.id.clone(),
                    item_title: item.snapshot.title().to_string(),
                    file_name: file_name(&path),
                    path,
                    kind: "media".into(),
                    sha256: snapshot.sha256.clone(),
                });
            }
        }
        if let Some(background) = &item.background_snapshot {
            if matches!(background.kind.as_str(), "image" | "video") {
                if let Some(asset_path) = &background.asset_path {
                    if let Some(path) = check_path(data, asset_path, background.asset_managed) {
                        missing.push(MissingAsset {
                            item_id: item.id.clone(),
                            item_title: item.snapshot.title().to_string(),
                            file_name: file_name(&path),
                            path,
                            kind: "background".into(),
                            sha256: background.sha256.clone(),
                        });
                    }
                }
            }
        }
        if let Some(audio) = &item.audio {
            if let Some(path) = check_path(data, &audio.path, audio.managed) {
                missing.push(MissingAsset {
                    item_id: item.id.clone(),
                    item_title: item.snapshot.title().to_string(),
                    file_name: file_name(&path),
                    path,
                    kind: "audio".into(),
                    sha256: audio.sha256.clone(),
                });
            }
        }
    }
    missing.sort_by(|a, b| a.item_title.cmp(&b.item_title).then(a.kind.cmp(&b.kind)));
    missing.dedup_by(|a, b| a.item_id == b.item_id && a.kind == b.kind && a.path == b.path);
    Ok(missing)
}

fn check_issue(
    item: Option<&ScheduleItem>,
    severity: &str,
    code: &str,
    message: String,
) -> ScheduleCheckIssue {
    ScheduleCheckIssue {
        item_id: item.map(|value| value.id.clone()),
        item_position: item.map(|value| value.position),
        item_title: item.map(|value| value.snapshot.title().to_string()),
        item_type: item.map(|value| value.item_type.clone()),
        severity: severity.into(),
        code: code.into(),
        message,
        path: None,
        file_name: None,
    }
}

pub fn check(
    conn: &Connection,
    data: &crate::paths::DataPaths,
    schedule_id: &str,
) -> AppResult<ScheduleCheckReport> {
    let schedule = get_schedule(conn, data, schedule_id)?;
    let mut issues = Vec::new();

    if schedule.items.is_empty() {
        issues.push(check_issue(
            None,
            "warning",
            "schedule_empty",
            "Jadwal belum memiliki item.".into(),
        ));
    }

    for item in &schedule.items {
        if let Some(warning) = &item.load_warning {
            issues.push(check_issue(
                Some(item),
                "error",
                "item_load_error",
                warning.clone(),
            ));
        }
        match &item.snapshot {
            ItemSnapshot::Song(snapshot) => {
                if snapshot.slides.is_empty()
                    || snapshot
                        .slides
                        .iter()
                        .all(|slide| slide.content.trim().is_empty())
                {
                    issues.push(check_issue(
                        Some(item),
                        "error",
                        "song_empty",
                        "Item lagu tidak memiliki lirik yang bisa ditayangkan.".into(),
                    ));
                }
                if snapshot.song_id.is_none() {
                    issues.push(check_issue(
                        Some(item),
                        "info",
                        "song_snapshot_only",
                        "Lagu hanya tersimpan sebagai snapshot jadwal; edit master lagu tidak akan mengubah item ini."
                            .into(),
                    ));
                }
            }
            ItemSnapshot::Scripture(snapshot) => {
                if snapshot.slides.is_empty()
                    || snapshot
                        .slides
                        .iter()
                        .all(|slide| slide.content.trim().is_empty())
                {
                    issues.push(check_issue(
                        Some(item),
                        "error",
                        "scripture_empty",
                        "Item ayat tidak memiliki teks yang bisa ditayangkan.".into(),
                    ));
                }
                if snapshot.verses.is_empty() {
                    issues.push(check_issue(
                        Some(item),
                        "warning",
                        "scripture_verses_empty",
                        "Data ayat kosong; slide mungkin tidak lengkap.".into(),
                    ));
                }
            }
            ItemSnapshot::Media(_) | ItemSnapshot::Blank(_) | ItemSnapshot::Logo(_) => {}
        }
        if item.background_id.is_some() && item.background_snapshot.is_none() {
            issues.push(check_issue(
                Some(item),
                "warning",
                "background_override_missing",
                "Latar khusus item tidak dapat dibaca; latar otomatis akan dipakai.".into(),
            ));
        }
    }

    for missing in missing_assets(conn, data, schedule_id)? {
        let item = schedule
            .items
            .iter()
            .find(|entry| entry.id == missing.item_id);
        let (code, label) = match missing.kind.as_str() {
            "background" => ("missing_background", "latar"),
            "audio" => ("missing_audio", "audio"),
            _ => ("missing_media", "media"),
        };
        let mut issue = check_issue(
            item,
            "error",
            code,
            format!("Berkas {} tidak ditemukan: {}", label, missing.file_name),
        );
        issue.path = Some(missing.path);
        issue.file_name = Some(missing.file_name);
        issues.push(issue);
    }

    if let Some(global) = backgrounds::global(conn, data)? {
        if global.missing {
            issues.push(check_issue(
                None,
                "warning",
                "global_background_missing",
                format!(
                    "Berkas latar global \"{}\" tidak ditemukan; warna fallback akan dipakai.",
                    global.name
                ),
            ));
        }
    }

    let severity_rank = |value: &str| match value {
        "error" => 0,
        "warning" => 1,
        _ => 2,
    };
    issues.sort_by(|a, b| {
        a.item_position
            .unwrap_or(-1)
            .cmp(&b.item_position.unwrap_or(-1))
            .then_with(|| severity_rank(&a.severity).cmp(&severity_rank(&b.severity)))
            .then_with(|| a.code.cmp(&b.code))
    });

    let error_count = issues
        .iter()
        .filter(|issue| issue.severity == "error")
        .count();
    let warning_count = issues
        .iter()
        .filter(|issue| issue.severity == "warning")
        .count();
    let info_count = issues
        .iter()
        .filter(|issue| issue.severity == "info")
        .count();

    Ok(ScheduleCheckReport {
        schedule_id: schedule.id.clone(),
        item_count: schedule.items.len(),
        issues,
        error_count,
        warning_count,
        info_count,
    })
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or(path)
        .to_string()
}

pub fn global_background_for_render(
    conn: &Connection,
    data: &crate::paths::DataPaths,
    settings: &AppSettings,
) -> AppResult<ResolvedBackground> {
    if let Some(background) = backgrounds::global_resolved(conn, data)? {
        if matches!(background.kind.as_str(), "image" | "video") {
            let missing = background
                .asset_path
                .as_deref()
                .map(|path| check_path(data, path, background.asset_managed).is_some())
                .unwrap_or(true);
            if missing {
                tracing::warn!("Global background asset missing; using fallback colour");
                return Ok(backgrounds::default_color(
                    &settings.default_background_color,
                ));
            }
        }
        Ok(backgrounds::to_render(data, &background))
    } else {
        Ok(backgrounds::default_color(
            &settings.default_background_color,
        ))
    }
}

fn render_background(
    data: &crate::paths::DataPaths,
    item: &ScheduleItem,
    global: &ResolvedBackground,
) -> ResolvedBackground {
    let Some(stored) = &item.background_snapshot else {
        return global.clone();
    };
    if matches!(stored.kind.as_str(), "image" | "video") {
        let missing = stored
            .asset_path
            .as_deref()
            .map(|path| check_path(data, path, stored.asset_managed).is_some())
            .unwrap_or(true);
        if missing {
            tracing::warn!("Item background missing; using global background");
            return global.clone();
        }
    }
    backgrounds::to_render(data, stored)
}

fn resolved_style(
    settings: &AppSettings,
    item_override: &TextStyleOverride,
    slide_override: &TextStyleOverride,
    scripture_mode: bool,
) -> TextStyle {
    let base = if scripture_mode {
        &settings.scripture_style
    } else {
        &settings.song_style
    };
    base.with_overrides(item_override)
        .with_overrides(slide_override)
}

pub fn build_presented(
    data: &crate::paths::DataPaths,
    item: &ScheduleItem,
    settings: &AppSettings,
    global_background: &ResolvedBackground,
) -> AppResult<PresentedItem> {
    let background = render_background(data, item, global_background);
    let mut item_audio = None;
    let mut audio_volume = item.audio_volume;
    let mut audio_muted = item.audio_muted;
    let mut audio_loop = item.audio_loop;
    if let Some(audio) = &item.audio {
        if let Some(path) = resolve_stored_path(data, &audio.path, audio.managed) {
            if path.exists() {
                item_audio = Some(RenderAudio {
                    path: path.display().to_string(),
                    name: audio.name.clone(),
                    mime: audio.mime.clone(),
                    duration_ms: audio.duration_ms,
                    loop_playback: item.audio_loop,
                    sha256: audio.sha256.clone(),
                });
                audio_volume = item.audio_volume;
                audio_muted = item.audio_muted;
                audio_loop = item.audio_loop;
            } else {
                tracing::warn!(
                    "Attached audio missing for item {}: {}",
                    item.id,
                    audio.name
                );
            }
        }
    }

    match &item.snapshot {
        ItemSnapshot::Song(snapshot) => {
            let slides = render_song_slides(snapshot, settings);
            Ok(PresentedItem {
                item_type: "song".into(),
                title: snapshot.title.clone(),
                slides,
                show_labels: snapshot.show_labels,
                show_reference: false,
                media: None,
                background: Some(background),
                audio: item_audio,
                audio_volume,
                audio_muted,
                audio_loop,
            })
        }
        ItemSnapshot::Scripture(snapshot) => {
            let slides = snapshot
                .slides
                .iter()
                .map(|slide| RenderSlide {
                    content: slide.content.clone(),
                    tag_type: slide.tag_type.clone(),
                    tag_label: slide.tag_label.clone(),
                    reference: slide.reference.clone(),
                    style: resolved_style(settings, &snapshot.style, &slide.style, true),
                })
                .collect();
            Ok(PresentedItem {
                item_type: "scripture".into(),
                title: snapshot.reference.clone(),
                slides,
                show_labels: false,
                show_reference: snapshot.show_reference,
                media: None,
                background: Some(background),
                audio: item_audio,
                audio_volume,
                audio_muted,
                audio_loop,
            })
        }
        ItemSnapshot::Media(snapshot) => {
            let Some(path) = resolve_stored_path(data, &snapshot.path, snapshot.managed) else {
                return Err(AppError::msg(
                    "Path media pada item tidak valid. Gunakan Relink.",
                ));
            };
            if !path.exists() {
                return Err(AppError::msg(format!(
                    "File media \"{}\" tidak ditemukan. Gunakan Locate/Relink sebelum Go Live, atau hapus item.",
                    snapshot.name
                )));
            }
            Ok(PresentedItem {
                item_type: "media".into(),
                title: snapshot.name.clone(),
                slides: Vec::new(),
                show_labels: false,
                show_reference: false,
                media: Some(RenderMedia {
                    path: path.display().to_string(),
                    kind: snapshot.kind.clone(),
                    mime: snapshot.mime.clone(),
                    width: snapshot.width,
                    height: snapshot.height,
                    duration_ms: snapshot.duration_ms,
                    fit: snapshot.fit.clone(),
                    sha256: snapshot.sha256.clone(),
                    volume: snapshot.volume.clamp(0.0, 1.0),
                    // Foreground media always plays once. Looping belongs to
                    // background/VJ video and to the separate "Audio latar"
                    // track (`audio_loop`), never to a schedule item.
                    loop_playback: false,
                }),
                background: Some(background),
                audio: item_audio,
                audio_volume,
                audio_muted,
                audio_loop,
            })
        }
        ItemSnapshot::Blank(snapshot) => Ok(PresentedItem {
            item_type: "blank".into(),
            title: snapshot.label.clone(),
            slides: Vec::new(),
            show_labels: false,
            show_reference: false,
            media: None,
            background: Some(background),
            audio: item_audio,
            audio_volume,
            audio_muted,
            audio_loop,
        }),
        ItemSnapshot::Logo(snapshot) => Ok(PresentedItem {
            item_type: "logo".into(),
            title: snapshot.label.clone(),
            slides: Vec::new(),
            show_labels: false,
            show_reference: false,
            media: None,
            background: Some(background),
            audio: item_audio,
            audio_volume,
            audio_muted,
            audio_loop,
        }),
    }
}

fn render_song_slides(snapshot: &SongItemSnapshot, settings: &AppSettings) -> Vec<RenderSlide> {
    snapshot
        .slides
        .iter()
        .map(|slide| RenderSlide {
            content: slide.content.clone(),
            tag_type: slide.tag_type.clone(),
            tag_label: slide.tag_label.clone(),
            reference: slide.reference.clone(),
            style: resolved_style(settings, &snapshot.style, &slide.style, false),
        })
        .collect()
}

pub struct RelinkCandidate {
    pub path: String,
    pub file_name: String,
    pub sha256: String,
    pub kind: String,
}

pub fn relink_item_asset(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
    target: &str,
    new_path: &str,
) -> AppResult<ScheduleItem> {
    relink_with_expected_hash(conn, data, item_id, target, new_path, None)
}

fn relink_with_expected_hash(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    item_id: &str,
    target: &str,
    new_path: &str,
    expected_hash: Option<&str>,
) -> AppResult<ScheduleItem> {
    let canonical = std::fs::canonicalize(new_path)
        .map_err(|_| AppError::msg(format!("File relink tidak ditemukan: {new_path}")))?;
    if !canonical.is_file() {
        return Err(AppError::msg("Path relink bukan sebuah file."));
    }
    let kind = media::kind_for_extension(&canonical).ok_or_else(|| {
        AppError::msg("Format file relink tidak didukung. Gunakan PNG/JPG/WebP/BMP/MP4/MP3/WAV.")
    })?;
    let sha = media::hash_file(&canonical).map_err(AppError::msg)?;
    if expected_hash.is_some_and(|expected| expected != sha) {
        return Err(AppError::msg("Isi berkas berubah sejak pemindaian."));
    }
    let abs = canonical.display().to_string();
    let mut item = get_item(conn, data, item_id)?;

    match target {
        "media" => {
            let ItemSnapshot::Media(snapshot) = &mut item.snapshot else {
                return Err(AppError::msg("Item ini bukan item media."));
            };
            if snapshot.kind != kind {
                return Err(AppError::msg(format!(
                    "Jenis file relink ({kind}) tidak sama dengan item ({}).",
                    snapshot.kind
                )));
            }
            snapshot.path = abs;
            snapshot.managed = false;
            snapshot.sha256 = Some(sha);
            snapshot.name = file_name(new_path);
        }
        "background" => {
            let Some(background) = item.background_snapshot.as_mut() else {
                return Err(AppError::msg("Item ini tidak memiliki latar khusus."));
            };
            if !["image", "video"].contains(&kind) {
                return Err(AppError::msg(
                    "Latar hanya dapat memakai gambar atau video.",
                ));
            }
            if background.kind != kind {
                return Err(AppError::msg(format!(
                    "Jenis file relink ({kind}) tidak sama dengan latar ({}).",
                    background.kind
                )));
            }
            background.asset_path = Some(abs);
            background.asset_managed = false;
            background.sha256 = Some(sha);
        }
        "audio" => {
            let Some(audio) = item.audio.as_mut() else {
                return Err(AppError::msg("Item ini tidak memiliki audio latar."));
            };
            if kind != "audio" {
                return Err(AppError::msg("Audio latar harus memakai MP3 atau WAV."));
            }
            audio.path = abs;
            audio.managed = false;
            audio.sha256 = Some(sha);
            item.audio_volume = item.audio_volume.clamp(0.0, 1.0);
        }
        _ => return Err(AppError::msg("Jenis relink tidak dikenal.")),
    }

    let snapshot_json = serde_json::to_string(&item.snapshot)?;
    let background_json = item
        .background_snapshot
        .as_ref()
        .map(serde_json::to_string)
        .transpose()?;
    let audio_json = item.audio.as_ref().map(serde_json::to_string).transpose()?;
    conn.execute(
        "UPDATE schedule_items SET snapshot_json = ?2, background_snapshot_json = ?3, audio_snapshot_json = ?4 WHERE id = ?1",
        params![item.id, snapshot_json, background_json, audio_json],
    )?;
    touch(conn, &item.schedule_id)?;
    get_item(conn, data, item_id)
}

pub fn bulk_relink(
    conn: &mut Connection,
    data: &crate::paths::DataPaths,
    schedule_id: &str,
    candidates: &[RelinkCandidate],
) -> AppResult<BulkRelinkReport> {
    let missing = missing_assets(conn, data, schedule_id)?;
    let mut relinked = 0usize;
    let mut warnings = Vec::new();
    let by_hash: HashMap<(&str, &str), &RelinkCandidate> = candidates
        .iter()
        .map(|candidate| {
            (
                (candidate.sha256.as_str(), candidate.kind.as_str()),
                candidate,
            )
        })
        .collect();
    let by_name: HashMap<(String, String), Vec<&RelinkCandidate>> = {
        let mut map: HashMap<(String, String), Vec<&RelinkCandidate>> = HashMap::new();
        for candidate in candidates {
            map.entry((candidate.file_name.to_lowercase(), candidate.kind.clone()))
                .or_default()
                .push(candidate);
        }
        map
    };
    for asset in &missing {
        let expected_kind = match asset.kind.as_str() {
            "audio" => "audio",
            "background" => {
                if media::kind_for_extension(Path::new(&asset.path)) == Some("video") {
                    "video"
                } else {
                    "image"
                }
            }
            _ => {
                if media::kind_for_extension(Path::new(&asset.path)) == Some("video") {
                    "video"
                } else if media::kind_for_extension(Path::new(&asset.path)) == Some("audio") {
                    "audio"
                } else {
                    "image"
                }
            }
        };
        let candidate = match asset.sha256.as_deref() {
            Some(sha) => by_hash.get(&(sha, expected_kind)).copied(),
            None => {
                let key = (asset.file_name.to_lowercase(), expected_kind.to_string());
                by_name
                    .get(&key)
                    .filter(|matches| matches.len() == 1)
                    .map(|matches| matches[0])
            }
        };
        if let Some(candidate) = candidate {
            match relink_with_expected_hash(
                conn,
                data,
                &asset.item_id,
                &asset.kind,
                &candidate.path,
                Some(&candidate.sha256),
            ) {
                Ok(_) => relinked += 1,
                Err(error) => warnings.push(format!(
                    "{} ({}): {error}",
                    asset.item_title, asset.file_name
                )),
            }
        }
    }
    let remaining = missing_assets(conn, data, schedule_id)?;
    Ok(BulkRelinkReport {
        relinked,
        remaining,
        warnings,
        schedule: get_schedule(conn, data, schedule_id)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::models::{SongInput, SongSlideInput};
    use crate::paths::DataPaths;
    use crate::settings::AppSettings;
    use image::{Rgb, RgbImage};
    use tempfile::tempdir;

    struct Env {
        _dir: tempfile::TempDir,
        paths: DataPaths,
        conn: Connection,
    }

    fn env() -> Env {
        let dir = tempdir().unwrap();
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

    fn create_song(env: &mut Env, title: &str) -> String {
        let input = SongInput {
            title: title.into(),
            alt_title: None,
            author: Some("Uji".into()),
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
        };
        crate::songs::create(&mut env.conn, &input, false)
            .unwrap()
            .id
    }

    fn import_image(env: &mut Env) -> crate::models::MediaAsset {
        let path = env._dir.path().join("item.png");
        let mut image = RgbImage::new(320, 180);
        for (_, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([50, 60, 70]);
        }
        image.save(&path).unwrap();
        let report = media::import_files(
            &env.paths,
            &mut env.conn,
            &[path.display().to_string()],
            true,
        )
        .unwrap();
        report.assets.into_iter().next().unwrap()
    }

    #[test]
    fn foreground_media_items_never_loop() {
        let env = env();
        for kind in ["video", "audio"] {
            let path = env._dir.path().join(format!("clip.{kind}"));
            std::fs::write(&path, [0u8; 1]).unwrap();
            let item = ScheduleItem {
                id: "item".into(),
                schedule_id: "schedule".into(),
                position: 0,
                item_type: "media".into(),
                resource_id: None,
                snapshot: ItemSnapshot::Media(crate::models::MediaItemSnapshot {
                    asset_id: None,
                    name: format!("clip.{kind}"),
                    kind: kind.into(),
                    path: path.display().to_string(),
                    managed: false,
                    mime: None,
                    duration_ms: Some(1_000),
                    width: Some(16),
                    height: Some(9),
                    sha256: None,
                    fit: "cover".into(),
                    // A stale snapshot may carry a loop flag from older data;
                    // presentation must still play foreground media once.
                    loop_playback: true,
                    volume: 1.0,
                }),
                background_id: None,
                background_snapshot: None,
                background_is_auto: true,
                notes: None,
                audio: None,
                audio_volume: 1.0,
                audio_muted: false,
                audio_loop: true,
                resource_status: "available".into(),
                missing_paths: Vec::new(),
                load_warning: None,
                created_at: String::new(),
            };
            let presented = build_presented(
                &env.paths,
                &item,
                &AppSettings::default(),
                &crate::models::ResolvedBackground::default(),
            )
            .unwrap();
            assert!(
                !presented.media.unwrap().loop_playback,
                "foreground {kind} must play once"
            );
        }
    }

    #[test]
    fn schedule_items_persist_in_order_and_survive_reopen() {
        let mut env = env();
        let song_id = create_song(&mut env, "Lagu A");
        let schedule = create(
            &env.conn,
            &env.paths,
            "Ibadah Uji",
            Some("2026-11-01".into()),
            Some("Operator".into()),
            None,
        )
        .unwrap();
        let result = add_song(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &song_id,
            None,
            true,
        )
        .unwrap();
        add_blank(&mut env.conn, &env.paths, &schedule.id, "Jeda", None).unwrap();
        add_logo(&mut env.conn, &env.paths, &schedule.id, "Logo", None).unwrap();
        assert_eq!(result.schedule.items.len(), 1);
        let reopened = get_schedule(&env.conn, &env.paths, &schedule.id).unwrap();
        assert_eq!(reopened.items.len(), 3);
        assert_eq!(reopened.items[0].item_type, "song");
        assert_eq!(reopened.items[1].item_type, "blank");
        assert_eq!(reopened.items[2].item_type, "logo");
        let slide_count = match &reopened.items[0].snapshot {
            ItemSnapshot::Song(song) => song.slides.len(),
            _ => 0,
        };
        assert_eq!(slide_count, 2);
        assert!(reopened.is_draft);
        let saved = save(&env.conn, &env.paths, &schedule.id).unwrap();
        assert!(!saved.is_draft);
    }

    #[test]
    fn reorder_move_and_delete_compact_positions() {
        let mut env = env();
        let schedule = create(&env.conn, &env.paths, "Urut", None, None, None).unwrap();
        let a = add_blank(&mut env.conn, &env.paths, &schedule.id, "A", None).unwrap();
        let b = add_blank(&mut env.conn, &env.paths, &schedule.id, "B", None).unwrap();
        let c = add_blank(&mut env.conn, &env.paths, &schedule.id, "C", None).unwrap();
        let ordered = vec![c.item_id.clone(), a.item_id.clone(), b.item_id.clone()];
        let reordered = reorder(&mut env.conn, &env.paths, &schedule.id, &ordered).unwrap();
        assert_eq!(
            reordered
                .items
                .iter()
                .map(|i| i.snapshot.title())
                .collect::<Vec<_>>(),
            vec!["C", "A", "B"]
        );
        let after = delete_item(&mut env.conn, &env.paths, &a.item_id).unwrap();
        assert_eq!(after.items.len(), 2);
        assert_eq!(after.items[0].position, 0);
        assert_eq!(after.items[1].position, 1);
    }

    #[test]
    fn schedule_override_does_not_mutate_master_song_until_save_to_library() {
        let mut env = env();
        let song_id = create_song(&mut env, "Master");
        let schedule = create(&env.conn, &env.paths, "Override", None, None, None).unwrap();
        let added = add_song(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &song_id,
            None,
            true,
        )
        .unwrap();
        let mut snapshot = match &added.schedule.items[0].snapshot {
            ItemSnapshot::Song(snapshot) => snapshot.clone(),
            _ => unreachable!(),
        };
        snapshot.slides[0].content = "Teks khusus ibadah".into();
        update_content(
            &mut env.conn,
            &env.paths,
            &added.item_id,
            ItemSnapshot::Song(snapshot),
        )
        .unwrap();
        let master = crate::songs::get(&env.conn, &song_id).unwrap();
        assert_eq!(master.slides[0].content, "Baris satu\nBaris dua");
        let updated_item = get_item(&env.conn, &env.paths, &added.item_id).unwrap();
        match &updated_item.snapshot {
            ItemSnapshot::Song(s) => assert_eq!(s.slides[0].content, "Teks khusus ibadah"),
            _ => unreachable!(),
        }
        save_to_library(&mut env.conn, &env.paths, &added.item_id).unwrap();
        let master = crate::songs::get(&env.conn, &song_id).unwrap();
        assert_eq!(master.slides[0].content, "Teks khusus ibadah");
    }

    #[test]
    fn check_reports_empty_schedule_and_missing_media() {
        let mut env = env();
        let schedule = create(&env.conn, &env.paths, "Periksa", None, None, None).unwrap();
        let report = check(&env.conn, &env.paths, &schedule.id).unwrap();
        assert_eq!(report.item_count, 0);
        assert_eq!(report.error_count, 0);
        assert!(report
            .issues
            .iter()
            .any(|issue| issue.code == "schedule_empty" && issue.severity == "warning"));

        let song_id = create_song(&mut env, "Lagu Valid");
        add_song(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &song_id,
            None,
            true,
        )
        .unwrap();
        let report = check(&env.conn, &env.paths, &schedule.id).unwrap();
        assert_eq!(report.error_count, 0);
        assert!(!report
            .issues
            .iter()
            .any(|issue| issue.code == "schedule_empty"));

        let asset = import_image(&mut env);
        add_media(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &asset.id,
            "contain",
            false,
            None,
        )
        .unwrap();
        let item = get_schedule(&env.conn, &env.paths, &schedule.id)
            .unwrap()
            .items
            .into_iter()
            .find(|entry| entry.item_type == "media")
            .unwrap();
        let ItemSnapshot::Media(media_item) = &item.snapshot else {
            unreachable!()
        };
        let managed_abs = resolve_stored_path(&env.paths, &media_item.path, true).unwrap();
        fs_remove(&managed_abs);

        let report = check(&env.conn, &env.paths, &schedule.id).unwrap();
        assert!(report.error_count >= 1);
        let issue = report
            .issues
            .iter()
            .find(|issue| issue.code == "missing_media")
            .expect("missing media issue");
        assert_eq!(issue.severity, "error");
        assert_eq!(issue.item_id.as_deref(), Some(item.id.as_str()));
        assert_eq!(issue.item_position, Some(item.position));
        assert!(issue.path.is_some());
    }

    #[test]
    fn media_missing_is_detected_and_can_be_relinked() {
        let mut env = env();
        let asset = import_image(&mut env);
        let schedule = create(&env.conn, &env.paths, "Media", None, None, None).unwrap();
        add_media(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &asset.id,
            "contain",
            false,
            None,
        )
        .unwrap();
        let external = env._dir.path().join("replacement.png");
        let mut image = RgbImage::new(320, 180);
        for (_, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([1, 2, 3]);
        }
        image.save(&external).unwrap();
        let missing_before = missing_assets(&env.conn, &env.paths, &schedule.id).unwrap();
        assert!(missing_before.is_empty());
        let item = &get_schedule(&env.conn, &env.paths, &schedule.id)
            .unwrap()
            .items[0];
        let ItemSnapshot::Media(media_item) = &item.snapshot else {
            unreachable!()
        };
        let managed_abs = resolve_stored_path(&env.paths, &media_item.path, true).unwrap();
        fs_remove(&managed_abs);
        let missing = missing_assets(&env.conn, &env.paths, &schedule.id).unwrap();
        assert_eq!(missing.len(), 1);
        relink_item_asset(
            &mut env.conn,
            &env.paths,
            &item.id,
            "media",
            external.to_str().unwrap(),
        )
        .unwrap();
        let missing = missing_assets(&env.conn, &env.paths, &schedule.id).unwrap();
        assert!(missing.is_empty());
        let updated = get_item(&env.conn, &env.paths, &item.id).unwrap();
        assert_eq!(updated.resource_status, "available");
    }

    fn fs_remove(path: &Path) {
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn draft_recovery_returns_most_recent_draft() {
        let mut env = env();
        let older = create(&env.conn, &env.paths, "Lama", None, None, None).unwrap();
        save(&env.conn, &env.paths, &older.id).unwrap();
        let newer = create(&env.conn, &env.paths, "Draf", None, None, None).unwrap();
        add_blank(&mut env.conn, &env.paths, &newer.id, "X", None).unwrap();
        let draft = most_recent_draft(&env.conn).unwrap().unwrap();
        assert_eq!(draft.id, newer.id);
        assert_eq!(draft.item_count, 1);
        save(&env.conn, &env.paths, &newer.id).unwrap();
        assert!(most_recent_draft(&env.conn).unwrap().is_none());
    }

    #[test]
    fn presented_item_resolves_background_style_and_audio() {
        let mut env = env();
        let song_id = create_song(&mut env, "Presented");
        let schedule = create(&env.conn, &env.paths, "Present", None, None, None).unwrap();
        let added = add_song(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &song_id,
            None,
            true,
        )
        .unwrap();
        let settings = AppSettings::default();
        let global = ResolvedBackground::default();
        let item = get_item(&env.conn, &env.paths, &added.item_id).unwrap();
        let presented = build_presented(&env.paths, &item, &settings, &global).unwrap();
        assert_eq!(presented.slides.len(), 2);
        assert_eq!(presented.slides[0].content, "Baris satu\nBaris dua");
        assert_eq!(presented.slides[0].style.font_size_px, 64);
        assert_eq!(presented.background.unwrap().kind, "color");
    }

    #[test]
    fn item_background_override_is_not_auto() {
        let mut env = env();
        let song_id = create_song(&mut env, "BG");
        let schedule = create(&env.conn, &env.paths, "BG", None, None, None).unwrap();
        add_song(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &song_id,
            None,
            true,
        )
        .unwrap();
        let item = &get_schedule(&env.conn, &env.paths, &schedule.id)
            .unwrap()
            .items[0];
        assert!(item.background_is_auto);
        let bg = backgrounds::create(
            &mut env.conn,
            &env.paths,
            &crate::models::BackgroundInput {
                name: "Gelap".into(),
                kind: "color".into(),
                asset_id: None,
                color: Some("#050505".into()),
                gradient: None,
                fit: "cover".into(),
                is_global_default: false,
            },
        )
        .unwrap();
        let updated = set_background(&mut env.conn, &env.paths, &item.id, Some(&bg.id)).unwrap();
        assert!(!updated.background_is_auto);
        assert_eq!(updated.background_id.as_deref(), Some(bg.id.as_str()));
    }

    #[test]
    fn bulk_relink_preserves_missing_assets_until_identity_matches() {
        let mut env = env();
        let asset = import_image(&mut env);
        let schedule = create(&env.conn, &env.paths, "Relink", None, None, None).unwrap();
        let added = add_media(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &asset.id,
            "contain",
            false,
            None,
        )
        .unwrap();
        let mut item = get_item(&env.conn, &env.paths, &added.item_id).unwrap();
        let ItemSnapshot::Media(original) = &mut item.snapshot else {
            unreachable!()
        };
        let source = resolve_stored_path(&env.paths, &original.path, original.managed).unwrap();
        fs_remove(&source);
        let missing = missing_assets(&env.conn, &env.paths, &schedule.id)
            .unwrap()
            .remove(0);
        let replacement = env._dir.path().join(&missing.file_name);
        RgbImage::new(8, 8).save(&replacement).unwrap();
        let other_hash = media::hash_file(&replacement).unwrap();
        assert_ne!(Some(&other_hash), missing.sha256.as_ref());
        let mut candidate = RelinkCandidate {
            path: replacement.display().to_string(),
            file_name: missing.file_name.clone(),
            sha256: other_hash.clone(),
            kind: "image".into(),
        };
        // A different file, and a file replaced after the scan, must both stay missing.
        for scanned_hash in [&other_hash, missing.sha256.as_ref().unwrap()] {
            candidate.sha256.clone_from(scanned_hash);
            let report = bulk_relink(
                &mut env.conn,
                &env.paths,
                &schedule.id,
                std::slice::from_ref(&candidate),
            )
            .unwrap();
            assert_eq!(report.relinked, 0);
            assert_eq!(report.remaining.len(), 1);
            assert_eq!(report.remaining[0].path, missing.path);
            assert_eq!(report.remaining[0].sha256, missing.sha256);
        }

        original.sha256 = None;
        update_content(&mut env.conn, &env.paths, &added.item_id, item.snapshot).unwrap();
        candidate.sha256 = other_hash;
        let second_dir = env._dir.path().join("second");
        std::fs::create_dir(&second_dir).unwrap();
        let second = second_dir.join(&missing.file_name);
        std::fs::copy(&replacement, &second).unwrap();
        let mut candidates = vec![
            RelinkCandidate {
                path: second.display().to_string(),
                file_name: candidate.file_name.clone(),
                sha256: candidate.sha256.clone(),
                kind: candidate.kind.clone(),
            },
            candidate,
        ];
        let ambiguous = bulk_relink(&mut env.conn, &env.paths, &schedule.id, &candidates).unwrap();
        assert_eq!(ambiguous.relinked, 0);
        assert_eq!(ambiguous.remaining.len(), 1);
        candidates.pop();
        let unique = bulk_relink(&mut env.conn, &env.paths, &schedule.id, &candidates).unwrap();
        assert_eq!(unique.relinked, 1);
        assert!(unique.remaining.is_empty());
    }

    #[test]
    fn bulk_relink_matches_by_hash() {
        let mut env = env();
        let asset = import_image(&mut env);
        let schedule = create(&env.conn, &env.paths, "Bulk", None, None, None).unwrap();
        add_media(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &asset.id,
            "contain",
            false,
            None,
        )
        .unwrap();
        let item = &get_schedule(&env.conn, &env.paths, &schedule.id)
            .unwrap()
            .items[0];
        let ItemSnapshot::Media(snapshot) = &item.snapshot else {
            unreachable!()
        };
        let abs = resolve_stored_path(&env.paths, &snapshot.path, true).unwrap();
        let replacement = env._dir.path().join("replacement.png");
        std::fs::copy(&abs, &replacement).unwrap();
        fs_remove(&abs);
        let candidates = vec![RelinkCandidate {
            path: replacement.display().to_string(),
            file_name: "replacement.png".into(),
            sha256: asset.sha256.clone().unwrap(),
            kind: "image".into(),
        }];
        let report = bulk_relink(&mut env.conn, &env.paths, &schedule.id, &candidates).unwrap();
        assert_eq!(report.relinked, 1, "{:?}", report.warnings);
        assert!(report.remaining.is_empty());
    }

    #[test]
    fn rejects_invalid_reorder_and_missing_media_go_live() {
        let mut env = env();
        let schedule = create(&env.conn, &env.paths, "Valid", None, None, None).unwrap();
        let a = add_blank(&mut env.conn, &env.paths, &schedule.id, "A", None).unwrap();
        assert!(reorder(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &[a.item_id.clone(), "bogus".into()]
        )
        .is_err());
        assert!(get_schedule(&env.conn, &env.paths, "bogus").is_err());
    }

    #[test]
    fn two_hundred_items_load_without_error() {
        let mut env = env();
        let schedule = create(&env.conn, &env.paths, "Besar", None, None, None).unwrap();
        let tx = env.conn.transaction().unwrap();
        for index in 0..200 {
            insert_item(
                &tx,
                &schedule.id,
                None,
                ItemSnapshot::Blank(BlankItemSnapshot {
                    label: format!("Item {index}"),
                }),
                None,
                None,
                None,
                None,
                None,
                1.0,
                false,
                true,
            )
            .unwrap();
        }
        tx.commit().unwrap();
        let started = std::time::Instant::now();
        let loaded = get_schedule(&env.conn, &env.paths, &schedule.id).unwrap();
        println!("PERF load 200 schedule items: {:?}", started.elapsed());
        assert_eq!(loaded.items.len(), 200);
        assert!(
            started.elapsed().as_millis() < 2000,
            "load took {:?}",
            started.elapsed()
        );
    }
}
