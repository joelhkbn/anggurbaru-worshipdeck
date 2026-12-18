use crate::alerts;
use crate::backgrounds;
use crate::backup;
use crate::db;
use crate::easyworship::{
    EasyWorshipImportReport, EasyWorshipLibrary, EasyWorshipSchedule,
    EasyWorshipScheduleImportReport,
};
use crate::error::{AppError, AppResult};
use crate::media;
use crate::models::*;
use crate::paths::{DataPaths, DataPathsInfo};
use crate::presentation::{
    is_resource_preview_id, resource_media_preview_id, resource_scripture_preview_id,
    resource_song_preview_id, AudienceSnapshot, ControlSnapshot, OutputConfig, OutputMode,
    PresentationEngine, PresentedItem, StagePrivateSnapshot, TransitionConfig,
};
use crate::project;
use crate::rundown;
use crate::schedule;
use crate::scripture;
use crate::settings::{self, AppSettings};
use crate::songs;
use rusqlite::{Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

/// Owns the native application state. The UI only talks to this service, never
/// to SQLite or the presentation engine directly.
pub struct WorshipService {
    pub paths: DataPaths,
    pub previous_session_crashed: bool,
    db: Mutex<Connection>,
    engine: Mutex<PresentationEngine>,
    automatic: Mutex<backup::AutomaticBackup>,
}

fn output_config(settings: &AppSettings) -> OutputConfig {
    OutputConfig {
        transition: TransitionConfig {
            kind: settings.transition.kind.clone(),
            duration_ms: settings.transition.duration_ms,
        },
        output_aspect: settings.output_aspect.clone(),
        safe_margin_pct: settings.safe_margin_pct,
        logo_path: settings.logo_path.clone(),
        master_volume: settings.master_volume,
        min_font_px: settings.auto_fit_min_px,
    }
}

fn copy_dir_contents(source: &Path, target: &Path) -> AppResult<()> {
    if !source.exists() {
        return Ok(());
    }
    for entry in walkdir::WalkDir::new(source).follow_links(false) {
        let entry = entry.map_err(|e| AppError::msg(format!("Gagal menyalin data: {e}")))?;
        if entry.file_type().is_symlink() {
            return Err(AppError::msg(format!(
                "Folder data berisi symlink dan tidak dapat dipindahkan: {}",
                entry.path().display()
            )));
        }
        let relative = entry
            .path()
            .strip_prefix(source)
            .map_err(|_| AppError::msg("Path data tidak valid."))?;
        let destination = target.join(relative);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&destination)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::copy(entry.path(), &destination)?;
        }
    }
    Ok(())
}

// Schedule snapshots resolve automatic backgrounds eagerly. Restore the
// distinction here so the engine can apply Kontinuitas Latar at Go Live.
fn prepare_for_engine(
    paths: &DataPaths,
    item: &ScheduleItem,
    settings: &AppSettings,
    global: &ResolvedBackground,
) -> AppResult<PresentedItem> {
    let mut presented = schedule::build_presented(paths, item, settings, global)?;
    if item.background_is_auto {
        presented.background = None;
    }
    Ok(presented)
}

impl WorshipService {
    pub fn open(paths: DataPaths) -> AppResult<Self> {
        paths.ensure_dirs()?;
        let mut conn = db::open(&paths.db_path)?;
        db::migrate(&mut conn)?;
        let issues = db::integrity_issues(&conn)?;
        if !issues.is_empty() {
            tracing::error!("Database integrity issues: {issues:?}");
        }
        let previous_session_crashed = settings::is_session_active(&conn).unwrap_or(false);
        settings::set_session_active(&conn, true)?;
        let settings = match settings::load(&conn) {
            Ok(settings) if settings.validate().is_ok() => settings,
            Ok(settings) => {
                tracing::warn!("Stored settings invalid; using defaults");
                let defaults = AppSettings::default();
                let _ = settings::save(&conn, &defaults);
                settings
            }
            Err(error) => {
                tracing::warn!("Could not read settings: {error}");
                AppSettings::default()
            }
        };
        let global_background = schedule::global_background_for_render(&conn, &paths, &settings)
            .unwrap_or_else(|error| {
                tracing::warn!("Cannot resolve global background: {error}");
                backgrounds::default_color(&settings.default_background_color)
            });

        let mut engine = PresentationEngine::new();
        engine.set_config(output_config(&settings));
        engine.set_clear_on_slide_change(settings.clear_on_slide_change);
        engine.set_global_background(global_background);

        Ok(Self {
            paths,
            previous_session_crashed,
            db: Mutex::new(conn),
            engine: Mutex::new(engine),
            automatic: Mutex::default(),
        })
    }

    fn db(&self) -> AppResult<MutexGuard<'_, Connection>> {
        self.db.lock().map_err(|_| {
            AppError::msg(
                "Akses database sedang bermasalah. Simpan pekerjaan lalu mulai ulang aplikasi.",
            )
        })
    }

    fn engine(&self) -> AppResult<MutexGuard<'_, PresentationEngine>> {
        self.engine.lock().map_err(|_| {
            AppError::msg(
                "Mesin presentasi sedang bermasalah. Mulai ulang aplikasi sebelum Go Live.",
            )
        })
    }

    pub fn shutdown(&self) {
        self.automatic().cancel();
        if let Ok(conn) = self.db() {
            let _ = settings::set_session_active(&conn, false);
        }
    }

    // -----------------------------------------------------------------------
    // Startup, settings, data location
    // -----------------------------------------------------------------------

    pub fn startup_info(&self) -> AppResult<StartupInfo> {
        let conn = self.db()?;
        let draft = schedule::most_recent_draft(&conn)?;
        let active = settings::active_schedule_id(&conn)?;
        let schema_version = db::schema_version(&conn)?;
        let mut integrity_issues = db::integrity_issues(&conn)?;
        integrity_issues.extend(db::foreign_key_issues(&conn)?);
        Ok(StartupInfo {
            previous_session_crashed: self.previous_session_crashed,
            draft_schedule_id: draft.as_ref().map(|d| d.id.clone()),
            draft_schedule_title: draft.map(|d| d.title),
            active_schedule_id: active,
            data_paths: self.paths.info(),
            app_version: env!("CARGO_PKG_VERSION").into(),
            schema_version,
            integrity_issues,
        })
    }

    pub fn settings(&self) -> AppResult<AppSettings> {
        let conn = self.db()?;
        settings::load(&conn)
    }

    pub fn save_settings(&self, settings: AppSettings) -> AppResult<AppSettings> {
        {
            let conn = self.db()?;
            settings::save(&conn, &settings)?;
        }
        self.refresh_engine_config()?;
        self.refresh_presented()?;
        Ok(settings)
    }

    pub fn save_transition(
        &self,
        transition: settings::TransitionSettings,
    ) -> AppResult<settings::TransitionSettings> {
        {
            let conn = self.db()?;
            let mut current = settings::load(&conn)?;
            current.transition = transition.clone();
            settings::save(&conn, &current)?;
        }
        self.refresh_engine_config()?;
        Ok(transition)
    }

    pub fn data_paths(&self) -> DataPathsInfo {
        self.paths.info()
    }

    pub fn integrity_issues(&self) -> AppResult<Vec<String>> {
        let conn = self.db()?;
        let mut issues = db::integrity_issues(&conn)?;
        issues.extend(db::foreign_key_issues(&conn)?);
        Ok(issues)
    }

    pub fn change_data_dir(&self, target_dir: &str, copy_existing: bool) -> AppResult<String> {
        let _guard = self.interrupt_backup();
        if self.engine()?.live_item_id().is_some() {
            return Err(AppError::msg(
                "Hentikan siaran Live sebelum memindahkan folder data.",
            ));
        }
        let target_raw = PathBuf::from(target_dir.trim());
        if !target_raw.is_absolute() {
            return Err(AppError::msg("Folder data baru harus berupa path absolut."));
        }
        let current_root =
            fs::canonicalize(&self.paths.root).unwrap_or_else(|_| self.paths.root.clone());
        let target = if target_raw.exists() {
            fs::canonicalize(&target_raw)?
        } else {
            let Some(parent) = target_raw.parent() else {
                return Err(AppError::msg("Folder induk tidak valid."));
            };
            if !parent.exists() {
                fs::create_dir_all(parent)?;
            }
            let parent = fs::canonicalize(parent)?;
            parent.join(
                target_raw
                    .file_name()
                    .ok_or_else(|| AppError::msg("Nama folder tidak valid."))?,
            )
        };
        if target.starts_with(&current_root) || current_root.starts_with(&target) {
            return Err(AppError::msg(
                "Folder data baru tidak boleh berada di dalam folder data yang sedang aktif.",
            ));
        }
        if target.exists() {
            let mut entries = fs::read_dir(&target)?;
            if entries.next().is_some() {
                return Err(AppError::msg(
                    "Folder tujuan harus kosong agar data lama tidak tertimpa.",
                ));
            }
        } else {
            fs::create_dir_all(&target)?;
        }
        let new_paths = DataPaths::from_root(target.clone(), self.paths.config_dir.clone());
        new_paths.ensure_dirs()?;
        if copy_existing {
            {
                let source = self.db()?;
                let mut destination = rusqlite::Connection::open(&new_paths.db_path)?;
                {
                    let backup = rusqlite::backup::Backup::new(&source, &mut destination)?;
                    backup.run_to_completion(100, Duration::from_millis(5), None)?;
                }
                let issues = db::integrity_issues(&destination)?;
                if !issues.is_empty() {
                    return Err(AppError::msg(format!(
                        "Salinan database ke folder baru gagal diverifikasi: {}",
                        issues.join("; ")
                    )));
                }
            }
            copy_dir_contents(&self.paths.media_dir, &new_paths.media_dir)?;
            copy_dir_contents(&self.paths.thumbnails_dir, &new_paths.thumbnails_dir)?;
            copy_dir_contents(&self.paths.projects_dir, &new_paths.projects_dir)?;
        }
        new_paths.write_data_location()?;
        Ok(new_paths.root.display().to_string())
    }

    fn automatic(&self) -> MutexGuard<'_, backup::AutomaticBackup> {
        self.automatic.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Poll without waiting. A requested check runs on a separate SQLite connection.
    /// Returns true while a worker is running or paused by Live.
    pub fn poll_automatic_backup(&self, check: bool) -> AppResult<bool> {
        let live = self.engine()?.live_item_id().is_some();
        let mut worker = self.automatic();
        worker.set_live(live);
        if check {
            worker.start(&self.paths)?;
        }
        worker.poll()
    }

    /// Cancel before changing managed files. The worker never takes service locks.
    fn interrupt_backup(&self) -> MutexGuard<'_, backup::AutomaticBackup> {
        let mut worker = self.automatic();
        worker.cancel();
        worker
    }

    pub fn auto_backup_if_due(&self) -> AppResult<Option<BackupRecord>> {
        if self.engine()?.live_item_id().is_some() {
            return Ok(None);
        }
        let _guard = self.interrupt_backup();
        let mut conn = self.db()?;
        let settings = settings::load(&conn)?;
        backup::auto_backup_if_due(&mut conn, &self.paths, &settings)
    }

    // -----------------------------------------------------------------------
    // Engine configuration and presented items
    // -----------------------------------------------------------------------

    pub fn refresh_engine_config(&self) -> AppResult<AppSettings> {
        let (settings, global) = {
            let conn = self.db()?;
            let settings = settings::load(&conn)?;
            let global = schedule::global_background_for_render(&conn, &self.paths, &settings)?;
            (settings, global)
        };
        {
            let mut engine = self.engine()?;
            engine.set_config(output_config(&settings));
            engine.set_clear_on_slide_change(settings.clear_on_slide_change);
            engine.set_global_background(global);
        }
        Ok(settings)
    }

    pub fn refresh_presented(&self) -> AppResult<()> {
        let (preview_id, live_id) = {
            let engine = self.engine()?;
            (
                engine.preview_item_id().map(str::to_string),
                engine.live_item_id().map(str::to_string),
            )
        };
        let (preview, live) = {
            let conn = self.db()?;
            let settings = settings::load(&conn)?;
            let global = schedule::global_background_for_render(&conn, &self.paths, &settings)?;
            let build = |id: &Option<String>| -> Option<PresentedItem> {
                let id = id.as_deref()?;
                if is_resource_preview_id(id) {
                    return None;
                }
                let item = match schedule::get_item(&conn, &self.paths, id) {
                    Ok(item) => item,
                    Err(error) => {
                        tracing::warn!("Cannot refresh presented item {id}: {error}");
                        return None;
                    }
                };
                match prepare_for_engine(&self.paths, &item, &settings, &global) {
                    Ok(presented) => Some(presented),
                    Err(error) => {
                        tracing::warn!("Cannot rebuild presented item {id}: {error}");
                        None
                    }
                }
            };
            (build(&preview_id), build(&live_id))
        };
        let mut engine = self.engine()?;
        if let Some(preview) = preview {
            engine.update_preview_presented(preview);
        }
        if let Some(live) = live {
            engine.update_live_presented(live);
        }
        Ok(())
    }

    fn build_presented_by_id(&self, item_id: &str) -> AppResult<(String, PresentedItem)> {
        let conn = self.db()?;
        let item = schedule::get_item(&conn, &self.paths, item_id)?;
        let settings = settings::load(&conn)?;
        let global = schedule::global_background_for_render(&conn, &self.paths, &settings)?;
        let presented = prepare_for_engine(&self.paths, &item, &settings, &global)?;
        Ok((item.schedule_id, presented))
    }

    fn install_auto_preview(&self, live_id: &str) -> AppResult<()> {
        if is_resource_preview_id(live_id) {
            // Resource previews are not schedule items; keep the preview so the
            // operator can still see and advance it after going live.
            return Ok(());
        }
        let (live_schedule_id, next) = {
            let conn = self.db()?;
            let live_schedule_id = schedule::get_item(&conn, &self.paths, live_id)?.schedule_id;
            let next = schedule::next_item(&conn, &self.paths, live_id)?;
            let settings = settings::load(&conn)?;
            let global = schedule::global_background_for_render(&conn, &self.paths, &settings)?;
            let next = match next {
                Some(next) => {
                    let presented = prepare_for_engine(&self.paths, &next, &settings, &global)?;
                    Some((next.id, presented))
                }
                None => None,
            };
            (live_schedule_id, next)
        };
        let mut engine = self.engine()?;
        if engine.schedule_id() != Some(live_schedule_id.as_str())
            || engine.live_item_id() != Some(live_id)
        {
            return Ok(());
        }
        if let Some((id, presented)) = next {
            engine.set_preview(id, presented, 0);
        } else {
            engine.clear_preview();
        }
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Snapshots
    // -----------------------------------------------------------------------

    pub fn control_snapshot(&self) -> AppResult<ControlSnapshot> {
        Ok(self.engine()?.control_snapshot())
    }

    pub fn audience_snapshot(&self) -> AppResult<AudienceSnapshot> {
        Ok(self.engine()?.audience_snapshot())
    }

    pub fn stage_snapshot(&self) -> AppResult<StagePrivateSnapshot> {
        let live_id = self.engine()?.live_item_id().map(str::to_string);
        let (notes, notes_enabled, clock_24h) = {
            let conn = self.db()?;
            let settings = settings::load(&conn)?;
            let notes = if settings.stage_show_notes {
                match live_id.as_deref() {
                    Some(item_id) => conn
                        .query_row(
                            "SELECT notes FROM schedule_items WHERE id = ?1",
                            [item_id],
                            |row| row.get::<_, Option<String>>(0),
                        )
                        .optional()?
                        .flatten()
                        .filter(|n| !n.trim().is_empty()),
                    None => None,
                }
            } else {
                None
            };
            (notes, settings.stage_show_notes, settings.stage_clock_24h)
        };
        Ok(self
            .engine()?
            .stage_private_snapshot(notes, notes_enabled, clock_24h))
    }

    pub fn live_notes(&self) -> AppResult<Option<String>> {
        let live_id = self.engine()?.live_item_id().map(str::to_string);
        let conn = self.db()?;
        let Some(item_id) = live_id else {
            return Ok(None);
        };
        Ok(conn
            .query_row(
                "SELECT notes FROM schedule_items WHERE id = ?1",
                [item_id],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten()
            .filter(|notes| !notes.trim().is_empty()))
    }

    // -----------------------------------------------------------------------
    // Songs
    // -----------------------------------------------------------------------

    pub fn list_songs(&self, filter: &SongFilter) -> AppResult<Vec<Song>> {
        let conn = self.db()?;
        songs::list(&conn, filter)
    }

    pub fn get_song(&self, id: &str) -> AppResult<Song> {
        let conn = self.db()?;
        songs::get(&conn, id)
    }

    pub fn find_song_duplicate(&self, title: &str) -> AppResult<Option<Song>> {
        let conn = self.db()?;
        songs::find_duplicate(&conn, title, None)
    }

    pub fn create_song(&self, input: &SongInput, allow_duplicate: bool) -> AppResult<Song> {
        let mut conn = self.db()?;
        songs::create(&mut conn, input, allow_duplicate)
    }

    pub fn merge_song(&self, existing_id: &str, input: &SongInput) -> AppResult<Song> {
        let mut conn = self.db()?;
        songs::merge_into(&mut conn, existing_id, input)
    }

    pub fn update_song(&self, id: &str, input: &SongInput) -> AppResult<Song> {
        let mut conn = self.db()?;
        songs::update(&mut conn, id, input)
    }

    pub fn delete_song(&self, id: &str) -> AppResult<()> {
        let conn = self.db()?;
        songs::delete(&conn, id)
    }

    pub fn set_song_favorite(&self, id: &str, favorite: bool) -> AppResult<()> {
        let conn = self.db()?;
        songs::set_favorite(&conn, id, favorite)
    }

    pub fn parse_lyrics(text: &str) -> Vec<SongSlideInput> {
        songs::parse_lyrics(text)
    }

    pub fn export_songs_json(&self, target_path: &str, song_ids: &[String]) -> AppResult<usize> {
        let conn = self.db()?;
        songs::export_bundle(&conn, song_ids, target_path)
    }

    pub fn import_songs_json(
        &self,
        source_path: &str,
        duplicate_policy: &str,
    ) -> AppResult<ImportReport> {
        let mut conn = self.db()?;
        songs::import_bundle(&mut conn, source_path, duplicate_policy)
    }

    /// Reads an EasyWorship 2009 library without touching the source files or
    /// using BDE. The returned songs are only written when the caller confirms
    /// the import.
    pub fn preview_easyworship(&self, source: &str) -> AppResult<EasyWorshipLibrary> {
        crate::easyworship::read_library(source)
    }

    pub fn import_easyworship_songs(
        &self,
        songs: &[SongInput],
        skip_duplicates: bool,
    ) -> AppResult<EasyWorshipImportReport> {
        if songs.is_empty() {
            return Err(AppError::msg("Tidak ada lagu yang dipilih untuk diimpor."));
        }
        let mut conn = self.db()?;
        let mut existing: HashSet<String> = {
            let mut stmt = conn.prepare(
                "SELECT lower(title) FROM songs
                 UNION
                 SELECT lower(alt_title) FROM songs
                 WHERE alt_title IS NOT NULL AND trim(alt_title) <> ''",
            )?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<HashSet<_>>>()?
        };
        let mut report = EasyWorshipImportReport::default();
        for input in songs {
            let key = input.title.trim().to_lowercase();
            if skip_duplicates && existing.contains(&key) {
                report.duplicates += 1;
                continue;
            }
            match songs::create(&mut conn, input, !skip_duplicates) {
                Ok(_) => {
                    existing.insert(key);
                    report.imported += 1;
                }
                Err(error) => {
                    report.invalid += 1;
                    if report.warnings.len() < 40 {
                        report.warnings.push(format!("{}: {error}", input.title));
                    } else if report.warnings.len() == 40 {
                        report
                            .warnings
                            .push("Peringatan lain disembunyikan.".into());
                    }
                }
            }
        }
        Ok(report)
    }

    /// Parses an EasyWorship `.ews` schedule without writing anything.
    pub fn preview_easyworship_schedule(&self, source: &str) -> AppResult<EasyWorshipSchedule> {
        crate::easyworship::read_schedule(source)
    }

    /// Imports the song items of an EasyWorship `.ews` schedule into a new
    /// Worship Deck schedule. Unsupported item types are reported, not guessed.
    pub fn import_easyworship_schedule(
        &self,
        source: &str,
        reuse_existing: bool,
        confirmed: bool,
    ) -> AppResult<EasyWorshipScheduleImportReport> {
        if !confirmed {
            return Err(AppError::msg(
                "Impor jadwal memerlukan konfirmasi bahwa Anda berhak menggunakan lirik di dalamnya.",
            ));
        }
        let parsed = crate::easyworship::read_schedule(source)?;
        if parsed.songs.is_empty() {
            return Err(AppError::msg(
                "Jadwal .ews tidak memiliki lagu yang dapat diimpor. Item Alkitab, media, PowerPoint, DVD, dan audio belum didukung.",
            ));
        }
        let mut conn = self.db()?;
        let settings = settings::load(&conn)?;
        let file_name = Path::new(source)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("jadwal.ews");
        let notes = format!("Diimpor dari {file_name} (EasyWorship .ews).");
        let schedule =
            schedule::create(&conn, &self.paths, &parsed.title, None, None, Some(notes))?;
        let mut report = EasyWorshipScheduleImportReport {
            schedule_id: schedule.id.clone(),
            skipped_items: parsed.skipped_items,
            warnings: parsed.warnings,
            ..EasyWorshipScheduleImportReport::default()
        };
        // Different arrangements can share a title, even within the same source.
        type Arrangement<'a> = (String, Vec<(&'a str, &'a str, &'a str)>);
        let mut song_ids: HashMap<Arrangement<'_>, String> = HashMap::new();
        let mut after_item: Option<String> = None;
        for song in &parsed.songs {
            let key = (
                song.title.trim().to_lowercase(),
                song.slides
                    .iter()
                    .map(|slide| {
                        (
                            slide.tag_type.as_str(),
                            slide.tag_label.trim(),
                            slide.content.trim(),
                        )
                    })
                    .collect(),
            );
            let song_id = if let Some(existing) = song_ids.get(&key) {
                report.reused_songs += 1;
                existing.clone()
            } else {
                let existing = if reuse_existing {
                    let mut stmt = conn.prepare(
                        "SELECT id FROM songs WHERE lower(trim(title)) = lower(trim(?1))
                         ORDER BY created_at, id",
                    )?;
                    let candidates =
                        stmt.query_map([&song.title], |row| row.get::<_, String>(0))?;
                    let mut matching = None;
                    for candidate in candidates {
                        let id = candidate?;
                        let saved = songs::get(&conn, &id)?;
                        if saved
                            .slides
                            .iter()
                            .map(|slide| {
                                (
                                    slide.tag_type.as_str(),
                                    slide.tag_label.trim(),
                                    slide.content.trim(),
                                )
                            })
                            .eq(key.1.iter().copied())
                        {
                            matching = Some(id);
                            break;
                        }
                    }
                    matching
                } else {
                    None
                };
                if let Some(existing) = existing {
                    song_ids.insert(key, existing.clone());
                    report.reused_songs += 1;
                    existing
                } else {
                    match songs::create(&mut conn, song, true) {
                        Ok(created) => {
                            song_ids.insert(key, created.id.clone());
                            report.created_songs += 1;
                            created.id
                        }
                        Err(error) => {
                            report.skipped_items += 1;
                            if report.warnings.len() < 40 {
                                report.warnings.push(format!("{}: {error}", song.title));
                            }
                            continue;
                        }
                    }
                }
            };
            match schedule::add_song(
                &mut conn,
                &self.paths,
                &schedule.id,
                &song_id,
                after_item.as_deref(),
                settings.show_slide_labels,
            ) {
                Ok(result) => {
                    after_item = Some(result.item_id);
                    report.imported_items += 1;
                }
                Err(error) => {
                    report.skipped_items += 1;
                    if report.warnings.len() < 40 {
                        report.warnings.push(format!("{}: {error}", song.title));
                    }
                }
            }
        }
        if report.warnings.len() >= 40 {
            report
                .warnings
                .push("Peringatan lain disembunyikan.".into());
        }
        Ok(report)
    }

    // -----------------------------------------------------------------------
    // Schedules
    // -----------------------------------------------------------------------

    pub fn list_schedules(&self) -> AppResult<Vec<ScheduleSummary>> {
        let conn = self.db()?;
        schedule::list_schedules(&conn)
    }

    pub fn create_schedule(
        &self,
        title: &str,
        service_date: Option<String>,
        operator: Option<String>,
        notes: Option<String>,
    ) -> AppResult<Schedule> {
        let conn = self.db()?;
        schedule::create(&conn, &self.paths, title, service_date, operator, notes)
    }

    pub fn get_schedule(&self, id: &str) -> AppResult<Schedule> {
        let conn = self.db()?;
        schedule::get_schedule(&conn, &self.paths, id)
    }

    pub fn current_schedule(&self) -> AppResult<Option<Schedule>> {
        let id = self.engine()?.schedule_id().map(str::to_string);
        let Some(id) = id else {
            return Ok(None);
        };
        let conn = self.db()?;
        Ok(Some(schedule::get_schedule(&conn, &self.paths, &id)?))
    }

    /// Selects the operator's schedule while preserving the current live presentation.
    pub fn open_schedule(&self, id: &str, _force: bool) -> AppResult<Schedule> {
        let schedule = {
            let conn = self.db()?;
            let schedule = schedule::get_schedule(&conn, &self.paths, id)?;
            settings::set_active_schedule_id(&conn, Some(id))?;
            schedule
        };
        {
            let mut engine = self.engine()?;
            if engine.schedule_id() != Some(id) {
                engine.clear_preview();
            }
            engine.set_schedule(Some(id.to_string()));
        }
        Ok(schedule)
    }

    pub fn save_schedule(&self, id: &str) -> AppResult<Schedule> {
        let conn = self.db()?;
        schedule::save(&conn, &self.paths, id)
    }

    pub fn update_schedule_metadata(&self, id: &str, patch: &SchedulePatch) -> AppResult<Schedule> {
        let mut conn = self.db()?;
        schedule::update_metadata(&mut conn, &self.paths, id, patch)
    }

    pub fn delete_schedule(&self, id: &str, force: bool) -> AppResult<()> {
        let (current, live_id) = {
            let engine = self.engine()?;
            (
                engine.schedule_id().map(str::to_string),
                engine.live_item_id().map(str::to_string),
            )
        };
        let deleting_live = {
            let conn = self.db()?;
            let deleting_live = match live_id.as_deref().filter(|id| !is_resource_preview_id(id)) {
                Some(live_id) => schedule::get_item(&conn, &self.paths, live_id)?.schedule_id == id,
                None => false,
            };
            if deleting_live && !force {
                return Err(AppError::msg(
                    "Jadwal ini sedang LIVE. Hentikan siaran atau konfirmasi penghapusan.",
                ));
            }
            schedule::delete(&conn, id)?;
            if settings::active_schedule_id(&conn)?.as_deref() == Some(id) {
                settings::set_active_schedule_id(&conn, None)?;
            }
            deleting_live
        };
        if deleting_live || current.as_deref() == Some(id) {
            let mut engine = self.engine()?;
            if deleting_live {
                engine.clear_live();
            }
            if current.as_deref() == Some(id) {
                engine.clear_preview();
                engine.set_schedule(None);
            }
        }
        Ok(())
    }

    pub fn add_song_item(
        &self,
        schedule_id: &str,
        song_id: &str,
        after_item_id: Option<&str>,
    ) -> AppResult<AddItemResult> {
        let mut conn = self.db()?;
        let settings = settings::load(&conn)?;
        schedule::add_song(
            &mut conn,
            &self.paths,
            schedule_id,
            song_id,
            after_item_id,
            settings.show_slide_labels,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_scripture_item(
        &self,
        schedule_id: &str,
        version_id: &str,
        reference: &str,
        split_mode: &str,
        verses_per_slide: u32,
        show_reference: bool,
        after_item_id: Option<&str>,
    ) -> AppResult<AddItemResult> {
        let mut conn = self.db()?;
        schedule::add_scripture(
            &mut conn,
            &self.paths,
            schedule_id,
            version_id,
            reference,
            split_mode,
            verses_per_slide,
            show_reference,
            after_item_id,
        )
    }

    pub fn add_media_item(
        &self,
        schedule_id: &str,
        asset_id: &str,
        fit: &str,
        loop_playback: bool,
        after_item_id: Option<&str>,
    ) -> AppResult<AddItemResult> {
        let mut conn = self.db()?;
        schedule::add_media(
            &mut conn,
            &self.paths,
            schedule_id,
            asset_id,
            fit,
            loop_playback,
            after_item_id,
        )
    }

    pub fn add_blank_item(
        &self,
        schedule_id: &str,
        label: &str,
        after_item_id: Option<&str>,
    ) -> AppResult<AddItemResult> {
        let mut conn = self.db()?;
        schedule::add_blank(&mut conn, &self.paths, schedule_id, label, after_item_id)
    }

    pub fn add_logo_item(
        &self,
        schedule_id: &str,
        label: &str,
        after_item_id: Option<&str>,
    ) -> AppResult<AddItemResult> {
        let mut conn = self.db()?;
        schedule::add_logo(&mut conn, &self.paths, schedule_id, label, after_item_id)
    }

    pub fn duplicate_item(&self, item_id: &str) -> AppResult<AddItemResult> {
        let mut conn = self.db()?;
        schedule::duplicate_item(&mut conn, &self.paths, item_id)
    }

    pub fn delete_item(&self, item_id: &str) -> AppResult<Schedule> {
        let schedule = {
            let mut conn = self.db()?;
            schedule::delete_item(&mut conn, &self.paths, item_id)?
        };
        self.engine()?.remove_item(item_id);
        Ok(schedule)
    }

    pub fn reorder_items(&self, schedule_id: &str, ordered_ids: &[String]) -> AppResult<Schedule> {
        let mut conn = self.db()?;
        schedule::reorder(&mut conn, &self.paths, schedule_id, ordered_ids)
    }

    pub fn update_item_notes(
        &self,
        item_id: &str,
        notes: Option<String>,
    ) -> AppResult<ScheduleItem> {
        let mut conn = self.db()?;
        schedule::update_notes(&mut conn, &self.paths, item_id, notes)
    }

    pub fn set_item_background(
        &self,
        item_id: &str,
        background_id: Option<&str>,
    ) -> AppResult<ScheduleItem> {
        let item = {
            let mut conn = self.db()?;
            schedule::set_background(&mut conn, &self.paths, item_id, background_id)?
        };
        self.refresh_presented()?;
        Ok(item)
    }

    pub fn set_item_audio(
        &self,
        item_id: &str,
        asset_id: Option<&str>,
        volume: f32,
        muted: bool,
        loop_playback: bool,
    ) -> AppResult<ScheduleItem> {
        let item = {
            let mut conn = self.db()?;
            schedule::set_audio(
                &mut conn,
                &self.paths,
                item_id,
                asset_id,
                volume,
                muted,
                loop_playback,
            )?
        };
        self.refresh_presented()?;
        Ok(item)
    }

    pub fn save_item_to_library(&self, item_id: &str) -> AppResult<Song> {
        let mut conn = self.db()?;
        schedule::save_to_library(&mut conn, &self.paths, item_id)
    }

    pub fn missing_assets(&self, schedule_id: &str) -> AppResult<Vec<MissingAsset>> {
        let conn = self.db()?;
        schedule::missing_assets(&conn, &self.paths, schedule_id)
    }

    pub fn check_schedule(&self, schedule_id: &str) -> AppResult<ScheduleCheckReport> {
        let conn = self.db()?;
        schedule::check(&conn, &self.paths, schedule_id)
    }

    pub fn relink_item_asset(
        &self,
        item_id: &str,
        target: &str,
        new_path: &str,
    ) -> AppResult<ScheduleItem> {
        let _guard = self.interrupt_backup();
        let item = {
            let mut conn = self.db()?;
            schedule::relink_item_asset(&mut conn, &self.paths, item_id, target, new_path)?
        };
        self.refresh_presented()?;
        Ok(item)
    }

    pub fn scan_relink_folder(folder: &str) -> AppResult<Vec<schedule::RelinkCandidate>> {
        let root = Path::new(folder);
        if !root.is_dir() {
            return Err(AppError::msg("Folder relink tidak ditemukan."));
        }
        let mut candidates = Vec::new();
        for entry in walkdir::WalkDir::new(root)
            .follow_links(false)
            .max_depth(6)
            .into_iter()
            .filter_map(Result::ok)
        {
            if !entry.file_type().is_file() {
                continue;
            }
            let Some(kind) = media::kind_for_extension(entry.path()) else {
                continue;
            };
            let sha = media::hash_file(entry.path()).map_err(AppError::msg)?;
            candidates.push(schedule::RelinkCandidate {
                path: entry.path().display().to_string(),
                file_name: entry.file_name().to_string_lossy().to_string(),
                sha256: sha,
                kind: kind.to_string(),
            });
            if candidates.len() >= 2000 {
                break;
            }
        }
        if candidates.is_empty() {
            return Err(AppError::msg(
                "Tidak ada file media yang didukung di folder relink.",
            ));
        }
        Ok(candidates)
    }

    pub fn bulk_relink_assets(
        &self,
        schedule_id: &str,
        folder: &str,
    ) -> AppResult<BulkRelinkReport> {
        let candidates = Self::scan_relink_folder(folder)?;
        let _guard = self.interrupt_backup();
        let report = {
            let mut conn = self.db()?;
            schedule::bulk_relink(&mut conn, &self.paths, schedule_id, &candidates)?
        };
        self.refresh_presented()?;
        Ok(report)
    }

    // -----------------------------------------------------------------------
    // Presentation
    // -----------------------------------------------------------------------

    pub fn preview_item(&self, item_id: &str, slide_index: usize) -> AppResult<()> {
        let (item_schedule, presented) = self.build_presented_by_id(item_id)?;
        {
            let mut engine = self.engine()?;
            engine.set_schedule(Some(item_schedule));
            engine.set_preview(item_id.to_string(), presented, slide_index);
        }
        Ok(())
    }

    pub fn preview_slide(&self, slide_index: usize) -> AppResult<()> {
        self.engine()?.select_preview_slide(slide_index);
        Ok(())
    }

    /// Loads a Bible result into Preview without touching the schedule.
    pub fn preview_scripture(
        &self,
        version_id: &str,
        reference: &str,
        split_mode: &str,
        verses_per_slide: u32,
        show_reference: bool,
    ) -> AppResult<()> {
        let snapshot = {
            let conn = self.db()?;
            scripture::build_snapshot(
                &conn,
                version_id,
                reference,
                split_mode,
                verses_per_slide,
                show_reference,
            )?
        };
        let item_id = resource_scripture_preview_id(version_id, &snapshot.reference);
        self.preview_snapshot(
            item_id,
            ItemSnapshot::Scripture(snapshot),
            Some(version_id.to_string()),
        )
    }

    /// Loads a song into Preview without adding it to the schedule.
    pub fn preview_song(&self, song_id: &str) -> AppResult<()> {
        let snapshot = {
            let conn = self.db()?;
            let song = songs::get(&conn, song_id)?;
            let settings = settings::load(&conn)?;
            let mut snapshot = songs::snapshot(&song);
            snapshot.show_labels = settings.show_slide_labels;
            snapshot
        };
        self.preview_snapshot(
            resource_song_preview_id(song_id),
            ItemSnapshot::Song(snapshot),
            Some(song_id.to_string()),
        )
    }

    /// Loads a media asset into Preview without adding it to the schedule.
    pub fn preview_media(&self, asset_id: &str) -> AppResult<()> {
        let asset = {
            let conn = self.db()?;
            let asset = media::get_asset(&conn, &self.paths, asset_id)?;
            if asset.missing {
                return Err(AppError::msg(format!(
                    "File media \"{}\" tidak ditemukan. Relink media terlebih dahulu.",
                    asset.name
                )));
            }
            asset
        };
        let snapshot = media::media_snapshot(&asset, "cover", false, 1.0);
        self.preview_snapshot(
            resource_media_preview_id(asset_id),
            ItemSnapshot::Media(snapshot),
            Some(asset_id.to_string()),
        )
    }

    fn preview_snapshot(
        &self,
        item_id: String,
        snapshot: ItemSnapshot,
        resource_id: Option<String>,
    ) -> AppResult<()> {
        let presented = {
            let conn = self.db()?;
            let settings = settings::load(&conn)?;
            let global = schedule::global_background_for_render(&conn, &self.paths, &settings)?;
            let item = ScheduleItem {
                id: item_id.clone(),
                schedule_id: String::new(),
                position: 0,
                item_type: snapshot.item_type().into(),
                resource_id,
                snapshot,
                background_id: None,
                background_snapshot: None,
                background_is_auto: true,
                notes: None,
                audio: None,
                audio_volume: 1.0,
                audio_muted: false,
                audio_loop: true,
                resource_status: "ok".into(),
                missing_paths: Vec::new(),
                load_warning: None,
                created_at: String::new(),
            };
            prepare_for_engine(&self.paths, &item, &settings, &global)?
        };
        self.engine()?.set_preview(item_id, presented, 0);
        Ok(())
    }

    pub fn go_live(&self) -> AppResult<String> {
        let live_id = self.engine()?.go_live().map_err(AppError::msg)?;
        self.automatic().set_live(true);
        self.install_auto_preview(&live_id)?;
        Ok(live_id)
    }

    pub fn go_live_item(&self, item_id: &str) -> AppResult<()> {
        let (schedule_id, presented) = self.build_presented_by_id(item_id)?;
        {
            let mut engine = self.engine()?;
            engine.set_schedule(Some(schedule_id));
            engine.go_live_item(item_id.to_string(), presented, 0);
        }
        self.automatic().set_live(true);
        self.install_auto_preview(item_id)?;
        Ok(())
    }

    pub fn go_live_next_item(&self) -> AppResult<()> {
        let live_id = self
            .engine()?
            .live_item_id()
            .map(str::to_string)
            .ok_or_else(|| AppError::msg("Belum ada item Live."))?;
        let next_id = {
            let conn = self.db()?;
            let next = schedule::next_item(&conn, &self.paths, &live_id)?
                .ok_or_else(|| AppError::msg("Tidak ada item berikutnya pada jadwal."))?;
            next.id
        };
        let (_, presented) = self.build_presented_by_id(&next_id)?;
        self.engine()?.go_live_item(next_id.clone(), presented, 0);
        self.install_auto_preview(&next_id)?;
        Ok(())
    }

    pub fn go_live_previous_item(&self) -> AppResult<()> {
        let live_id = self
            .engine()?
            .live_item_id()
            .map(str::to_string)
            .ok_or_else(|| AppError::msg("Belum ada item Live."))?;
        let previous_id = {
            let conn = self.db()?;
            let previous = schedule::previous_item(&conn, &self.paths, &live_id)?
                .ok_or_else(|| AppError::msg("Tidak ada item sebelumnya pada jadwal."))?;
            previous.id
        };
        let (_, presented) = self.build_presented_by_id(&previous_id)?;
        self.engine()?
            .go_live_item(previous_id.clone(), presented, 0);
        self.install_auto_preview(&previous_id)?;
        Ok(())
    }

    pub fn live_next_slide(&self) -> AppResult<()> {
        self.engine()?.next_slide();
        Ok(())
    }

    pub fn live_previous_slide(&self) -> AppResult<()> {
        self.engine()?.previous_slide();
        Ok(())
    }

    pub fn live_first_slide(&self) -> AppResult<()> {
        self.engine()?.first_slide();
        Ok(())
    }

    pub fn live_last_slide(&self) -> AppResult<()> {
        self.engine()?.last_slide();
        Ok(())
    }

    pub fn live_jump_slide(&self, slide_number: usize) -> AppResult<()> {
        self.engine()?.jump_slide(slide_number);
        Ok(())
    }

    pub fn live_jump_section(&self, section: &str) -> AppResult<usize> {
        self.engine()?.jump_section(section).map_err(AppError::msg)
    }

    pub fn set_output_mode(&self, mode: &str) -> AppResult<()> {
        let mode = match mode {
            "normal" => OutputMode::Normal,
            "black" => OutputMode::Black,
            "clear_text" => OutputMode::ClearText,
            "logo" => OutputMode::Logo,
            _ => return Err(AppError::msg("Mode output tidak dikenal.")),
        };
        self.engine()?.set_output_mode(mode);
        Ok(())
    }

    pub fn stop_live(&self) -> AppResult<()> {
        self.engine()?.clear_live();
        self.automatic().set_live(false);
        Ok(())
    }

    fn resolve_operator_background(
        &self,
        background_id: &str,
    ) -> AppResult<crate::models::ResolvedBackground> {
        let conn = self.db()?;
        let background = backgrounds::get(&conn, &self.paths, background_id)?;
        if background.missing {
            return Err(AppError::msg(
                "Berkas latar tidak ditemukan. Relink media latar terlebih dahulu.",
            ));
        }
        let resolved = backgrounds::resolved_from_background(&background);
        Ok(backgrounds::to_render(&self.paths, &resolved))
    }

    pub fn set_preview_background(&self, background_id: Option<&str>) -> AppResult<()> {
        let background = background_id
            .map(|id| self.resolve_operator_background(id))
            .transpose()?;
        self.engine()?
            .set_preview_background(background)
            .map_err(AppError::msg)
    }

    /// Shows the chosen Latar over the current Live item, or starts Latar Live
    /// Mandiri with an empty slide list. The Jadwal and Preview stay independent.
    pub fn set_vj_background(&self, background_id: &str) -> AppResult<()> {
        let background = self.resolve_operator_background(background_id)?;
        self.engine()?
            .set_vj_background(background)
            .map_err(AppError::msg)?;
        self.automatic().set_live(true);
        Ok(())
    }

    /// Restores the prepared Latar or stops Latar Live Mandiri.
    pub fn clear_vj_background(&self) -> AppResult<()> {
        self.engine()?.clear_vj_background();
        let live = self.engine()?.live_item_id().is_some();
        self.automatic().set_live(live);
        Ok(())
    }

    pub fn set_live_media_playing(&self, playing: bool) -> AppResult<()> {
        self.engine()?
            .set_playback_status(playing)
            .map_err(AppError::msg)
    }

    pub fn stop_live_media(&self) -> AppResult<()> {
        self.engine()?.stop_playback().map_err(AppError::msg)
    }

    pub fn set_live_media_volume(&self, volume: f32, muted: bool) -> AppResult<()> {
        self.engine()?
            .set_playback_volume(volume, muted)
            .map_err(AppError::msg)
    }

    pub fn set_live_audio_playing(&self, playing: bool) -> AppResult<()> {
        self.engine()?
            .set_audio_playing(playing)
            .map_err(AppError::msg)
    }

    pub fn stop_live_audio(&self) -> AppResult<()> {
        self.engine()?.stop_audio().map_err(AppError::msg)
    }

    pub fn set_live_audio_volume(&self, volume: f32, muted: bool) -> AppResult<()> {
        self.engine()?
            .set_audio_volume(volume, muted)
            .map_err(AppError::msg)
    }

    pub fn report_media_ended(&self) -> AppResult<()> {
        self.engine()?.report_media_ended();
        Ok(())
    }

    pub fn report_audio_ended(&self) -> AppResult<()> {
        self.engine()?.report_audio_ended();
        Ok(())
    }

    pub fn report_media_error(&self, message: &str) -> AppResult<()> {
        self.engine()?
            .report_media_error(message.chars().take(500).collect());
        Ok(())
    }

    pub fn report_audio_error(&self, message: &str) -> AppResult<()> {
        self.engine()?
            .report_audio_error(message.chars().take(500).collect());
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Alerts
    // -----------------------------------------------------------------------

    pub fn list_alerts(&self) -> AppResult<Vec<AlertMessage>> {
        let conn = self.db()?;
        alerts::list(&conn)
    }

    pub fn create_alert(&self, input: &AlertInput) -> AppResult<AlertMessage> {
        let conn = self.db()?;
        alerts::create(&conn, input)
    }

    pub fn delete_alert(&self, id: &str) -> AppResult<()> {
        let conn = self.db()?;
        alerts::delete(&conn, id)
    }

    pub fn trigger_alert(&self, id: &str) -> AppResult<()> {
        let active = {
            let conn = self.db()?;
            let message = alerts::get(&conn, id)?;
            ActiveAlert::from(&message)
        };
        self.engine()?.trigger_alert(active);
        Ok(())
    }

    pub fn trigger_custom_alert(&self, input: &AlertInput, save_preset: bool) -> AppResult<()> {
        let active = {
            let conn = self.db()?;
            if save_preset {
                alerts::create(&conn, input)?;
            }
            alerts::active_from_input(input)?
        };
        self.engine()?.trigger_alert(active);
        Ok(())
    }

    pub fn hide_alert(&self) -> AppResult<()> {
        self.engine()?.hide_alert();
        Ok(())
    }

    pub fn next_alert(&self) -> AppResult<()> {
        self.engine()?.next_alert();
        Ok(())
    }

    pub fn hide_stage_alert(&self) -> AppResult<()> {
        self.engine()?.hide_stage_alert();
        Ok(())
    }

    pub fn next_stage_alert(&self) -> AppResult<()> {
        self.engine()?.next_stage_alert();
        Ok(())
    }

    pub fn clear_alerts(&self) -> AppResult<()> {
        self.engine()?.clear_alerts();
        Ok(())
    }

    // -----------------------------------------------------------------------
    // Scripture
    // -----------------------------------------------------------------------

    pub fn list_bible_versions(&self) -> AppResult<Vec<BibleVersionSummary>> {
        let conn = self.db()?;
        scripture::list_versions(&conn)
    }

    pub fn import_bible_json(
        &self,
        source_path: &str,
        license_confirmed: bool,
    ) -> AppResult<BibleVersionSummary> {
        let mut conn = self.db()?;
        scripture::import_json(&mut conn, source_path, license_confirmed)
    }

    pub fn preview_easyworship_bible(&self, source_path: &str) -> AppResult<scripture::EwbPreview> {
        scripture::preview_ewb(source_path)
    }

    pub fn import_easyworship_bible(
        &self,
        source_path: &str,
        metadata: scripture::BibleMetadata,
        license_confirmed: bool,
    ) -> AppResult<BibleVersionSummary> {
        let mut conn = self.db()?;
        scripture::import_ewb(&mut conn, source_path, metadata, license_confirmed)
    }

    pub fn delete_bible_version(&self, id: &str) -> AppResult<()> {
        let conn = self.db()?;
        scripture::delete_version(&conn, id)
    }

    pub fn list_bible_books(&self, version_id: &str) -> AppResult<Vec<BibleBook>> {
        let conn = self.db()?;
        scripture::list_books(&conn, version_id)
    }

    pub fn search_bible_books(&self, version_id: &str, query: &str) -> AppResult<Vec<BibleBook>> {
        let conn = self.db()?;
        scripture::autocomplete_books(&conn, version_id, query, 12)
    }

    pub fn lookup_scripture(
        &self,
        version_id: &str,
        reference: &str,
    ) -> AppResult<ScriptureResult> {
        let conn = self.db()?;
        scripture::lookup(&conn, version_id, reference)
    }

    pub fn search_scripture(
        &self,
        version_id: &str,
        input: &str,
    ) -> AppResult<scripture::ScriptureSearch> {
        let conn = self.db()?;
        scripture::search(&conn, version_id, input, 50)
    }

    /// Runs a search on its own SQLite connection so the UI thread never blocks
    /// on a whole-Bible text scan.
    pub fn spawn_scripture_search(
        &self,
        version_id: String,
        input: String,
        limit: usize,
    ) -> std::sync::mpsc::Receiver<Result<scripture::ScriptureSearch, String>> {
        let (sender, receiver) = std::sync::mpsc::channel();
        let db_path = self.paths.db_path.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let conn = db::open(&db_path).map_err(|error| error.to_string())?;
                scripture::search(&conn, &version_id, &input, limit)
                    .map_err(|error| error.to_string())
            })();
            let _ = sender.send(result);
        });
        receiver
    }

    pub fn bible_chapter(
        &self,
        version_id: &str,
        book_code: &str,
        chapter: i64,
        focus: &[i64],
        query: Option<&str>,
    ) -> AppResult<scripture::BibleChapterView> {
        let conn = self.db()?;
        scripture::chapter_view(&conn, version_id, book_code, chapter, focus, query)
    }

    // -----------------------------------------------------------------------
    // Media
    // -----------------------------------------------------------------------

    pub fn list_media(&self, filter: &MediaFilter) -> AppResult<Vec<MediaAsset>> {
        let conn = self.db()?;
        media::list_assets(&conn, &self.paths, filter)
    }

    pub fn get_media_asset(&self, id: &str) -> AppResult<MediaAsset> {
        let conn = self.db()?;
        media::get_asset(&conn, &self.paths, id)
    }

    pub fn list_background_assets(&self) -> AppResult<Vec<MediaAsset>> {
        let conn = self.db()?;
        media::list_catalog_assets(&conn, &self.paths, &MediaFilter::default(), true)
    }

    pub fn import_media(
        &self,
        paths: &[String],
        copy_to_library: bool,
    ) -> AppResult<MediaImportReport> {
        self.import_assets(paths, copy_to_library, false)
    }

    pub fn import_backgrounds(&self, paths: &[String]) -> AppResult<MediaImportReport> {
        self.import_assets(paths, true, true)
    }

    fn import_assets(
        &self,
        paths: &[String],
        copy_to_library: bool,
        as_background: bool,
    ) -> AppResult<MediaImportReport> {
        let files = media::expand_inputs(paths)?;
        let _guard = self.interrupt_backup();
        let mut report = MediaImportReport {
            assets: Vec::new(),
            warnings: Vec::new(),
            errors: Vec::new(),
        };
        let mut prepared = Vec::new();
        for file in files {
            if as_background
                && !matches!(
                    media::kind_for_extension(Path::new(&file)),
                    Some("image" | "video")
                )
            {
                report.errors.push(MediaImportError {
                    path: file,
                    message: "Latar memerlukan gambar atau video.".into(),
                });
                continue;
            }
            match media::prepare_asset(&self.paths, &file, copy_to_library) {
                Ok(asset) => prepared.push((file, asset)),
                Err(message) => report.errors.push(MediaImportError {
                    path: file,
                    message,
                }),
            }
        }
        if !prepared.is_empty() {
            let mut conn = self.db()?;
            for (path, asset) in prepared {
                let warnings = asset.warnings.clone();
                let result = (|| {
                    let tx = conn.transaction()?;
                    let (stored, warning) = media::insert_prepared(&tx, &self.paths, asset)?;
                    tx.execute(
                        "UPDATE media_assets SET background_only = ?2 WHERE id = ?1",
                        rusqlite::params![stored.id, as_background],
                    )?;
                    if as_background {
                        tx.execute(
                            "INSERT INTO backgrounds(id, name, kind, asset_id, fit, created_at)
                             SELECT ?1, name, kind, id, 'cover', ?3 FROM media_assets WHERE id = ?2
                               AND NOT EXISTS (SELECT 1 FROM backgrounds WHERE asset_id = ?2 AND kind = media_assets.kind)",
                            rusqlite::params![crate::error::new_id(), stored.id, crate::error::now_iso()],
                        )?;
                    }
                    tx.commit()?;
                    Ok::<_, AppError>((stored, warning))
                })();
                match result {
                    Ok((stored, warning)) => {
                        report.assets.push(stored);
                        report.warnings.extend(warnings);
                        if let Some(warning) = warning {
                            report.warnings.push(warning);
                        }
                    }
                    Err(error) => report.errors.push(MediaImportError {
                        path,
                        message: error.to_string(),
                    }),
                }
            }
        }
        Ok(report)
    }

    pub fn delete_media(&self, id: &str) -> AppResult<()> {
        let _guard = self.interrupt_backup();
        let conn = self.db()?;
        media::delete_asset(&conn, &self.paths, id)
    }

    pub fn media_usage_count(&self, id: &str) -> AppResult<i64> {
        let conn = self.db()?;
        media::asset_usage_count(&conn, id)
    }

    // -----------------------------------------------------------------------
    // Backgrounds
    // -----------------------------------------------------------------------

    pub fn list_backgrounds(&self) -> AppResult<Vec<Background>> {
        let conn = self.db()?;
        backgrounds::list(&conn, &self.paths)
    }

    pub fn create_background(&self, input: &BackgroundInput) -> AppResult<Background> {
        let background = {
            let mut conn = self.db()?;
            backgrounds::create(&mut conn, &self.paths, input)?
        };
        self.refresh_engine_config()?;
        Ok(background)
    }

    pub fn update_background(&self, id: &str, input: &BackgroundInput) -> AppResult<Background> {
        let background = {
            let mut conn = self.db()?;
            backgrounds::update(&mut conn, &self.paths, id, input)?
        };
        self.refresh_engine_config()?;
        self.refresh_presented()?;
        Ok(background)
    }

    pub fn delete_background(&self, id: &str) -> AppResult<()> {
        {
            let conn = self.db()?;
            backgrounds::delete(&conn, id)?;
        }
        self.refresh_engine_config()?;
        Ok(())
    }

    pub fn set_global_background(&self, id: &str) -> AppResult<Background> {
        let background = {
            let mut conn = self.db()?;
            backgrounds::set_global_default(&mut conn, &self.paths, id)?
        };
        self.refresh_engine_config()?;
        Ok(background)
    }

    // -----------------------------------------------------------------------
    // Projects, backups, libraries
    // -----------------------------------------------------------------------

    pub fn export_project(
        &self,
        schedule_id: &str,
        target_path: &str,
        pack_media: bool,
    ) -> AppResult<ProjectExportReport> {
        let conn = self.db()?;
        project::export_project(
            &self.paths,
            &conn,
            &ProjectExportOptions {
                schedule_id: schedule_id.to_string(),
                target_path: target_path.to_string(),
                pack_media,
            },
        )
    }

    /// Ekspor rundown jadwal (CSV atau HTML siap cetak) untuk operator.
    pub fn export_schedule_rundown(
        &self,
        schedule_id: &str,
        target_path: &str,
        format: &str,
    ) -> AppResult<String> {
        let format = rundown::RundownFormat::parse(format)?;
        let conn = self.db()?;
        let schedule = schedule::get_schedule(&conn, &self.paths, schedule_id)?;
        let target = PathBuf::from(target_path);
        rundown::export(&schedule, &target, format)?;
        Ok(target.display().to_string())
    }

    pub fn import_project(&self, source_path: &str) -> AppResult<ProjectImportReport> {
        let _guard = self.interrupt_backup();
        if self.engine()?.live_item_id().is_some() {
            return Err(AppError::msg(
                "Hentikan siaran Live sebelum mengimpor proyek jadwal.",
            ));
        }
        let report = {
            let mut conn = self.db()?;
            project::import_project(
                &self.paths,
                &mut conn,
                &ProjectImportOptions {
                    source_path: source_path.to_string(),
                },
            )?
        };
        {
            let mut engine = self.engine()?;
            engine.clear_preview();
            engine.clear_live();
            engine.set_schedule(Some(report.schedule_id.clone()));
        }
        Ok(report)
    }

    pub fn create_backup_now(&self) -> AppResult<BackupRecord> {
        let _guard = self.interrupt_backup();
        let mut conn = self.db()?;
        let settings = settings::load(&conn)?;
        backup::create_library_backup(&mut conn, &self.paths, &settings, "manual")
    }

    pub fn list_backups(&self) -> AppResult<Vec<BackupRecord>> {
        let conn = self.db()?;
        backup::list_backups(&conn)
    }

    pub fn restore_backup_file(&self, source_path: &str) -> AppResult<LibraryImportReport> {
        let _guard = self.interrupt_backup();
        if self.engine()?.live_item_id().is_some() {
            return Err(AppError::msg(
                "Hentikan siaran Live sebelum memulihkan pustaka dari backup.",
            ));
        }
        let report = {
            let mut conn = self.db()?;
            backup::restore_backup(&mut conn, &self.paths, source_path)?
        };
        self.refresh_engine_config()?;
        {
            let mut engine = self.engine()?;
            engine.clear_preview();
            engine.clear_live();
            engine.set_schedule(None);
        }
        Ok(report)
    }

    pub fn export_library(&self, target_path: &str) -> AppResult<LibraryExportReport> {
        let _guard = self.interrupt_backup();
        let mut conn = self.db()?;
        backup::export_library(&mut conn, &self.paths, target_path)
    }

    pub fn import_library(&self, source_path: &str) -> AppResult<LibraryImportReport> {
        self.restore_backup_file(source_path)
    }
}

#[cfg(test)]
mod easyworship_import_tests {
    use super::*;
    use crate::models::{SongFilter, SongInput, SongSlideInput, TextStyleOverride};
    use tempfile::TempDir;

    #[test]
    fn automatic_backup_waits_for_stop_live_and_preserves_preview() {
        let dir = TempDir::new().unwrap();
        let service = WorshipService::open(DataPaths::from_root(
            dir.path().join("data"),
            dir.path().join("config"),
        ))
        .unwrap();
        let song = service.create_song(&input("Pembuka"), false).unwrap();
        service.preview_song(&song.id).unwrap();
        service.go_live().unwrap();
        assert!(service.poll_automatic_backup(true).unwrap());
        service.preview_song(&song.id).unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert!(service.poll_automatic_backup(false).unwrap());
        assert!(service.list_backups().unwrap().is_empty());
        service.stop_live().unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while service.poll_automatic_backup(false).unwrap() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(service.list_backups().unwrap().len(), 1);
        assert!(service.control_snapshot().unwrap().preview.is_some());
    }

    #[test]
    fn standalone_vj_and_automatic_songs_respect_background_priority() {
        let dir = TempDir::new().unwrap();
        let service = WorshipService::open(DataPaths::from_root(
            dir.path().join("data"),
            dir.path().join("config"),
        ))
        .unwrap();
        let color = |value: &str| {
            service
                .create_background(&BackgroundInput {
                    name: value.into(),
                    kind: "color".into(),
                    color: Some(value.into()),
                    asset_id: None,
                    gradient: None,
                    fit: "cover".into(),
                    is_global_default: false,
                })
                .unwrap()
                .id
        };
        let a = color("#990033");
        let b = color("#2244aa");
        let c = color("#118855");
        let song = service.create_song(&input("Pembuka"), false).unwrap();
        let schedule = service.create_schedule("Ibadah", None, None, None).unwrap();
        service.open_schedule(&schedule.id, false).unwrap();
        let one = service
            .add_song_item(&schedule.id, &song.id, None)
            .unwrap()
            .item_id;
        let two = service
            .add_song_item(&schedule.id, &song.id, Some(&one))
            .unwrap()
            .item_id;
        service.set_item_background(&two, Some(&b)).unwrap();
        service.preview_item(&one, 0).unwrap();
        let preview = service.control_snapshot().unwrap().preview.unwrap();
        service.set_vj_background(&a).unwrap();
        let control = service.control_snapshot().unwrap();
        assert!(control.vj_active && control.live_slides.is_empty());
        let live = control.live.unwrap();
        assert_eq!(live.item_type, "background");
        assert_eq!(live.slide_count, 0);
        assert!(live.slide.is_none() && live.media.is_none());
        assert_eq!(control.preview.unwrap().item_id, one);
        service.set_vj_background(&b).unwrap();
        let live_id = || {
            service
                .audience_snapshot()
                .unwrap()
                .live
                .unwrap()
                .background
                .id
                .unwrap()
        };
        assert_eq!(live_id(), b);
        assert_eq!(
            service
                .control_snapshot()
                .unwrap()
                .preview
                .unwrap()
                .background
                .color,
            preview.background.color
        );
        service.clear_vj_background().unwrap();
        assert!(service.audience_snapshot().unwrap().live.is_none());
        service.set_vj_background(&a).unwrap();
        service.go_live().unwrap();
        assert_eq!(live_id(), a);
        service.go_live().unwrap();
        assert_eq!(live_id(), b);
        service.preview_item(&two, 0).unwrap();
        service.set_preview_background(Some(&c)).unwrap();
        service.go_live().unwrap();
        assert_eq!(live_id(), c);
        service.preview_song(&song.id).unwrap();
        service.go_live().unwrap();
        assert_eq!(live_id(), c);
        service.stop_live().unwrap();
        service.set_vj_background(&a).unwrap();
        service.stop_live().unwrap();
        assert!(service.audience_snapshot().unwrap().live.is_none());
    }

    #[test]
    fn clear_cancellation_requires_opt_in_and_a_real_slide_change() {
        let dir = TempDir::new().unwrap();
        let service = WorshipService::open(DataPaths::from_root(
            dir.path().join("data"),
            dir.path().join("config"),
        ))
        .unwrap();
        let mut song = input("Lagu");
        song.slides.push(SongSlideInput {
            tag_type: "chorus".into(),
            tag_label: "Chorus".into(),
            content: "Bagian kedua".into(),
            style: TextStyleOverride::default(),
        });
        let song = service.create_song(&song, false).unwrap();
        service.preview_song(&song.id).unwrap();
        service.go_live().unwrap();
        let mode = || service.audience_snapshot().unwrap().mode;
        service.set_output_mode("clear_text").unwrap();
        service.live_next_slide().unwrap();
        assert_eq!(mode(), OutputMode::ClearText);
        let mut value = serde_json::to_value(service.settings().unwrap()).unwrap();
        value["clearOnSlideChange"] = true.into();
        service
            .save_settings(serde_json::from_value(value).unwrap())
            .unwrap();
        service.live_next_slide().unwrap();
        assert_eq!(mode(), OutputMode::ClearText);
        service.live_first_slide().unwrap();
        assert_eq!(mode(), OutputMode::Normal);
        service.set_output_mode("clear_text").unwrap();
        service.live_jump_section("chorus").unwrap();
        assert_eq!(mode(), OutputMode::Normal);
        service.set_output_mode("black").unwrap();
        service.live_jump_slide(1).unwrap();
        assert_eq!(mode(), OutputMode::Black);
    }

    #[test]
    fn another_schedule_can_be_prepared_while_the_current_schedule_is_live() {
        let dir = TempDir::new().unwrap();
        let service = WorshipService::open(DataPaths::from_root(
            dir.path().join("data"),
            dir.path().join("config"),
        ))
        .unwrap();
        let a = service.create_schedule("A", None, None, None).unwrap();
        let b = service.create_schedule("B", None, None, None).unwrap();
        let a1 = service.add_blank_item(&a.id, "A1", None).unwrap().item_id;
        let a2 = service
            .add_blank_item(&a.id, "A2", Some(&a1))
            .unwrap()
            .item_id;
        let b1 = service.add_blank_item(&b.id, "B1", None).unwrap().item_id;
        let b2 = service
            .add_blank_item(&b.id, "B2", Some(&b1))
            .unwrap()
            .item_id;

        service.open_schedule(&a.id, false).unwrap();
        service.go_live_item(&a1).unwrap();
        let audience_before = service.audience_snapshot().unwrap();
        service.open_schedule(&b.id, false).unwrap();
        assert_eq!(service.current_schedule().unwrap().unwrap().id, b.id);
        assert!(service.control_snapshot().unwrap().preview.is_none());
        service.preview_item(&b1, 0).unwrap();
        let audience_after = service.audience_snapshot().unwrap();
        assert_eq!(
            audience_after.live.unwrap().item_id,
            audience_before.live.unwrap().item_id
        );
        assert_eq!(audience_after.mode, audience_before.mode);
        assert_eq!(
            service.control_snapshot().unwrap().preview.unwrap().item_id,
            b1
        );

        service.go_live_next_item().unwrap();
        assert_eq!(
            service.audience_snapshot().unwrap().live.unwrap().item_id,
            a2
        );
        assert_eq!(
            service.control_snapshot().unwrap().preview.unwrap().item_id,
            b1
        );
        service.go_live_previous_item().unwrap();
        assert_eq!(
            service.audience_snapshot().unwrap().live.unwrap().item_id,
            a1
        );
        assert_eq!(
            service.control_snapshot().unwrap().preview.unwrap().item_id,
            b1
        );

        service.go_live().unwrap();
        let control = service.control_snapshot().unwrap();
        assert_eq!(control.live.unwrap().item_id, b1);
        assert_eq!(control.preview.unwrap().item_id, b2);
    }

    fn input(title: &str) -> SongInput {
        SongInput {
            title: title.into(),
            alt_title: None,
            author: Some("Fixture Author".into()),
            copyright: Some("Original test fixture".into()),
            ccli_license: None,
            ccli_song_no: None,
            song_number: None,
            notes: None,
            style: TextStyleOverride::default(),
            favorite: false,
            slides: vec![SongSlideInput {
                tag_type: "verse".into(),
                tag_label: "Verse 1".into(),
                content: "Original fixture line".into(),
                style: TextStyleOverride::default(),
            }],
        }
    }

    #[test]
    fn easyworship_import_skips_or_keeps_duplicates() {
        let dir = TempDir::new().unwrap();
        let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
        let service = WorshipService::open(paths).unwrap();
        let songs = vec![input("Alpha Fixture"), input("Beta Fixture")];

        let report = service.import_easyworship_songs(&songs, true).unwrap();
        assert_eq!(report.imported, 2);
        assert_eq!(report.duplicates, 0);

        let report = service.import_easyworship_songs(&songs, true).unwrap();
        assert_eq!(report.imported, 0);
        assert_eq!(report.duplicates, 2);

        let report = service
            .import_easyworship_songs(&songs[..1], false)
            .unwrap();
        assert_eq!(report.imported, 1);
        assert_eq!(service.list_songs(&SongFilter::default()).unwrap().len(), 3);
        service.shutdown();
    }

    fn write_schedule_fixture(path: &Path, entries: &[(&str, &[u8])]) {
        use flate2::write::ZlibEncoder;
        use std::io::Write;

        let table_end = 0x3E + entries.len() * 0x718;
        let mut records = Vec::new();
        let mut blobs = Vec::new();
        for (title, rtf) in entries {
            let mut encoder = ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            encoder.write_all(rtf).unwrap();
            let compressed = encoder.finish().unwrap();
            let mut record = vec![0u8; 0x718];
            record[..title.len()].copy_from_slice(title.as_bytes());
            let author = b"Fixture Author\0\0";
            record[0x133..0x133 + author.len()].copy_from_slice(author);
            let copyright = b"Fixture Copyright\0\0";
            record[0x166..0x166 + copyright.len()].copy_from_slice(copyright);
            let offset = (table_end + blobs.len()) as u32;
            record[0x320..0x324].copy_from_slice(&offset.to_le_bytes());
            record[0x334] = 1;
            records.extend_from_slice(&record);
            blobs.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
            blobs.extend_from_slice(&compressed);
        }
        let mut data = Vec::new();
        data.extend_from_slice(b"EasyWorship Schedule File Version ");
        data.extend_from_slice(b"   5");
        data.extend_from_slice(&[0x00, 0x1a]);
        data.extend_from_slice(&5.0f64.to_le_bytes());
        data.extend_from_slice(&5.0f64.to_le_bytes());
        data.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        data.extend_from_slice(&0x718u16.to_le_bytes());
        data.extend_from_slice(&records);
        data.extend_from_slice(&blobs);
        std::fs::write(path, data).unwrap();
    }

    #[test]
    fn imports_easyworship_schedule_and_reuses_songs() {
        let dir = TempDir::new().unwrap();
        let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
        let service = WorshipService::open(paths).unwrap();
        let source = dir.path().join("Fixture Service.ews");
        write_schedule_fixture(
            &source,
            &[(
                "Schedule Fixture",
                br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}Verse 1\par Original fixture line one\par Original fixture line two\par\par Chorus\par Original fixture chorus\par}",
            )],
        );
        let source = source.to_str().unwrap();

        let report = service
            .import_easyworship_schedule(source, true, true)
            .unwrap();
        assert_eq!(report.imported_items, 1);
        assert_eq!(report.created_songs, 1);
        assert_eq!(report.reused_songs, 0);
        assert_eq!(report.skipped_items, 0);
        let schedule = service.get_schedule(&report.schedule_id).unwrap();
        assert_eq!(schedule.items.len(), 1);
        assert_eq!(schedule.items[0].item_type, "song");
        assert_eq!(service.list_songs(&SongFilter::default()).unwrap().len(), 1);

        let report = service
            .import_easyworship_schedule(source, true, true)
            .unwrap();
        assert_eq!(report.imported_items, 1);
        assert_eq!(report.created_songs, 0);
        assert_eq!(report.reused_songs, 1);
        assert_eq!(service.list_songs(&SongFilter::default()).unwrap().len(), 1);

        assert!(service
            .import_easyworship_schedule(source, true, false)
            .is_err());
        service.shutdown();
    }

    #[test]
    fn preserves_same_title_arrangements_in_easyworship_schedule() {
        const TITLE: &str = "Schedule Fixture";
        const A: &[u8] = br"{\rtf1\ansi Verse 1\par Fixture arrangement alpha\par}";
        const B: &[u8] = br"{\rtf1\ansi Verse 1\par Fixture arrangement beta\par}";
        for reuse_existing in [false, true] {
            let dir = TempDir::new().unwrap();
            let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
            let service = WorshipService::open(paths).unwrap();
            let source = dir.path().join("Three Songs.ews");
            write_schedule_fixture(&source, &[(TITLE, A), (TITLE, B), (TITLE, A)]);
            let source = source.to_str().unwrap();
            let preview = service.preview_easyworship_schedule(source).unwrap();
            assert_eq!(preview.songs.len(), 3);
            assert_eq!(
                preview.songs[0].slides[0].content,
                "Fixture arrangement alpha"
            );
            assert_eq!(
                preview.songs[1].slides[0].content,
                "Fixture arrangement beta"
            );
            assert_eq!(
                preview.songs[2].slides[0].content,
                preview.songs[0].slides[0].content
            );
            assert!(service
                .list_songs(&SongFilter::default())
                .unwrap()
                .is_empty());
            assert!(service.list_schedules().unwrap().is_empty());

            let mut different = preview.songs[0].clone();
            different.slides[0].content = "Existing unrelated lyrics".into();
            let different = service.create_song(&different, true).unwrap();
            let same = service.create_song(&preview.songs[0], true).unwrap();
            let report = service
                .import_easyworship_schedule(source, reuse_existing, true)
                .unwrap();
            assert_eq!(report.imported_items, 3);
            assert_eq!(report.created_songs, if reuse_existing { 1 } else { 2 });
            assert_eq!(report.reused_songs, if reuse_existing { 2 } else { 1 });
            assert_eq!(report.skipped_items, 0);
            let schedule = service.get_schedule(&report.schedule_id).unwrap();
            let items = &schedule.items;
            assert_eq!(items.len(), 3);
            for (item, expected) in items.iter().zip(&preview.songs) {
                let ItemSnapshot::Song(song) = &item.snapshot else {
                    panic!("Expected a song snapshot");
                };
                assert_eq!(song.slides.len(), expected.slides.len());
                for (saved, source) in song.slides.iter().zip(&expected.slides) {
                    assert_eq!(saved.content, source.content);
                    assert_eq!(saved.tag_type, source.tag_type);
                    assert_eq!(saved.tag_label, source.tag_label);
                }
                assert_ne!(item.resource_id.as_deref(), Some(different.id.as_str()));
            }
            assert_eq!(items[0].resource_id, items[2].resource_id);
            assert_ne!(items[0].resource_id, items[1].resource_id);
            assert_eq!(
                items[0].resource_id.as_deref() == Some(same.id.as_str()),
                reuse_existing
            );
            assert_eq!(
                service.get_song(&different.id).unwrap().slides[0].content,
                "Existing unrelated lyrics"
            );
            service.shutdown();
        }
    }

    #[test]
    fn visual_media_can_move_to_backgrounds_without_changing_asset_identity() {
        let dir = TempDir::new().unwrap();
        let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
        let service = WorshipService::open(paths).unwrap();
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/media/worship-test-video.mp4");
        let asset = service
            .import_media(&[fixture.display().to_string()], true)
            .unwrap()
            .assets
            .remove(0);
        assert_eq!(
            service.list_media(&MediaFilter::default()).unwrap().len(),
            1
        );
        {
            let conn = service.db().unwrap();
            conn.execute_batch("ALTER TABLE media_assets DROP COLUMN background_only; DELETE FROM schema_migrations WHERE version = 2;").unwrap();
        }
        service.shutdown();
        let service = WorshipService::open(service.paths.clone()).unwrap();
        assert!(service
            .list_media(&MediaFilter::default())
            .unwrap()
            .is_empty());
        assert_eq!(
            service.list_backgrounds().unwrap()[0].asset_id.as_deref(),
            Some(asset.id.as_str())
        );
        assert_eq!(service.get_media_asset(&asset.id).unwrap().path, asset.path);
        assert_eq!(service.list_background_assets().unwrap()[0].id, asset.id);
        let image =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/media/worship-test-image.jpg");
        let imported = service
            .import_backgrounds(&[image.display().to_string()])
            .unwrap();
        assert_eq!(imported.assets.len(), 1);
        assert_eq!(service.list_backgrounds().unwrap().len(), 2);
        service
            .import_backgrounds(&[image.display().to_string()])
            .unwrap();
        assert_eq!(service.list_backgrounds().unwrap().len(), 2);
        assert!(service
            .list_media(&MediaFilter::default())
            .unwrap()
            .is_empty());
    }

    #[test]
    fn bible_preview_add_then_go_live() {
        let dir = TempDir::new().unwrap();
        let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
        let service = WorshipService::open(paths).unwrap();
        let bible = dir.path().join("fixture.json");
        std::fs::write(
            &bible,
            r#"{"format_version":1,"translation":{"code":"TST","name":"Fixture Bible","language":"id","copyright":"Fixture","license":"Fixture","source":"Fixture"},"books":[{"code":"JOH","name":"Yohanes","aliases":["John"],"canon_order":43,"chapters":[{"chapter":3,"verses":[{"verse":16,"text":"Teks uji ayat."}]}]}]}"#,
        )
        .unwrap();
        let version = service
            .import_bible_json(bible.to_str().unwrap(), true)
            .unwrap();
        let schedule = service
            .create_schedule("Fixture", None, None, None)
            .unwrap();

        let search = service
            .spawn_scripture_search(version.id.clone(), "Yohanes 3:16".into(), 50)
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
            .unwrap();
        assert_eq!(search.result.unwrap().reference, "Yohanes 3:16");

        service
            .preview_scripture(&version.id, "Yohanes 3:16", "one_per_slide", 1, true)
            .unwrap();
        let control = service.control_snapshot().unwrap();
        let preview = control.preview.expect("temporary scripture preview");
        assert_eq!(
            preview.item_id,
            resource_scripture_preview_id(&version.id, "Yohanes 3:16")
        );
        assert!(control.can_go_live);
        assert_eq!(service.get_schedule(&schedule.id).unwrap().items.len(), 0);

        service.go_live().unwrap();
        let control = service.control_snapshot().unwrap();
        assert_eq!(
            control.live.as_ref().unwrap().item_id,
            resource_scripture_preview_id(&version.id, "Yohanes 3:16")
        );
        assert!(
            control.preview.is_some(),
            "resource preview must stay visible after going live"
        );

        let added = service
            .add_scripture_item(
                &schedule.id,
                &version.id,
                "Yohanes 3:16",
                "one_per_slide",
                1,
                true,
                None,
            )
            .unwrap();
        assert_eq!(service.get_schedule(&schedule.id).unwrap().items.len(), 1);
        service.preview_item(&added.item_id, 0).unwrap();
        assert!(service.control_snapshot().unwrap().can_go_live);
        service.go_live().unwrap();
        assert_eq!(
            service.control_snapshot().unwrap().live.unwrap().item_id,
            added.item_id
        );
        service.shutdown();
    }
}
