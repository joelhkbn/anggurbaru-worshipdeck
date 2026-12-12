use crate::db;
use crate::error::{new_id, now_iso, AppError, AppResult};
use crate::media;
use crate::models::{BackupRecord, LibraryExportReport, LibraryImportReport};
use crate::paths::{is_safe_archive_path, DataPaths};
use crate::settings::AppSettings;
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use walkdir::WalkDir;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Default)]
struct Gate {
    live: AtomicBool,
    cancelled: AtomicBool,
}

impl Gate {
    fn checkpoint(&self) -> AppResult<()> {
        while self.live.load(Ordering::Acquire) && !self.cancelled.load(Ordering::Acquire) {
            thread::park_timeout(Duration::from_millis(250));
        }
        if self.cancelled.load(Ordering::Acquire) {
            return Err(AppError::msg("Cadangan otomatis dibatalkan."));
        }
        Ok(())
    }

    fn copy_and_hash(&self, path: &Path, mut out: impl Write) -> AppResult<(String, u64)> {
        self.checkpoint()?;
        let mut file = File::open(path)?;
        let mut hash = Sha256::new();
        let mut buf = vec![0; 128 * 1024];
        let mut size = 0;
        loop {
            self.checkpoint()?;
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hash.update(&buf[..n]);
            out.write_all(&buf[..n])?;
            size += n as u64;
        }
        Ok((hex::encode(hash.finalize()), size))
    }
}

#[derive(Default)]
pub(crate) struct AutomaticBackup {
    gate: Arc<Gate>,
    job: Option<JoinHandle<AppResult<()>>>,
}

impl AutomaticBackup {
    pub fn start(&mut self, paths: &DataPaths) -> AppResult<()> {
        if self.poll()? {
            return Ok(());
        }
        self.gate.cancelled.store(false, Ordering::Release);
        let gate = self.gate.clone();
        let paths = paths.clone();
        self.job = Some(
            thread::Builder::new()
                .name("cadangan".into())
                .spawn(move || {
                    gate.checkpoint()?;
                    let mut conn = db::open(&paths.db_path)?;
                    let settings = crate::settings::load(&conn)?;
                    if due(&conn, &settings)? {
                        gate.checkpoint()?;
                        let path = default_backup_path(&paths, &settings, "auto");
                        write_backup(&mut conn, &paths, &path, "auto", &gate)?;
                        gate.checkpoint()?;
                        prune_auto_backups(&conn, settings.max_backup_count)?;
                    }
                    Ok(())
                })?,
        );
        Ok(())
    }

    pub fn set_live(&self, live: bool) {
        if self.gate.live.swap(live, Ordering::AcqRel) == live {
            return;
        }
        if !live {
            if let Some(job) = &self.job {
                job.thread().unpark();
            }
        }
    }

    pub fn poll(&mut self) -> AppResult<bool> {
        if self.job.as_ref().is_some_and(|job| job.is_finished()) {
            self.job
                .take()
                .unwrap()
                .join()
                .map_err(|_| AppError::msg("Proses cadangan otomatis terhenti."))??;
        }
        Ok(self.job.is_some())
    }

    pub fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            self.gate.cancelled.store(true, Ordering::Release);
            job.thread().unpark();
            let _ = job.join();
        }
    }
}

impl Drop for AutomaticBackup {
    fn drop(&mut self) {
        self.cancel();
    }
}

const BACKUP_FORMAT_VERSION: u32 = 1;
const MAX_BACKUP_BYTES: u64 = 8 * 1024 * 1024 * 1024;
const MAX_BACKUP_FILES: usize = 20_000;
const DB_ENTRY: &str = "library.db";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
struct BackupManifest {
    format_version: u32,
    app_version: String,
    created_at: String,
    kind: String,
    app_schema_version: i64,
    database: BackupEntry,
    files: Vec<BackupEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
struct BackupEntry {
    path: String,
    sha256: String,
    size_bytes: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct LibraryCounts {
    pub songs: i64,
    pub media: i64,
    pub bible_versions: i64,
    pub schedules: i64,
}

fn backup_record_from_row(row: &Row<'_>) -> rusqlite::Result<BackupRecord> {
    Ok(BackupRecord {
        id: row.get(0)?,
        path: row.get(1)?,
        created_at: row.get(2)?,
        size_bytes: row.get(3)?,
        checksum: row.get(4)?,
        status: row.get(5)?,
        kind: row.get(6)?,
    })
}

pub fn list_backups(conn: &Connection) -> AppResult<Vec<BackupRecord>> {
    let mut stmt = conn.prepare(
        "SELECT id, path, created_at, size_bytes, checksum, status, kind
         FROM backup_records ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([], backup_record_from_row)?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

fn insert_record(conn: &Connection, record: &BackupRecord) -> AppResult<()> {
    conn.execute(
        "INSERT INTO backup_records(id, path, created_at, size_bytes, checksum, status, kind)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            record.id,
            record.path,
            record.created_at,
            record.size_bytes,
            record.checksum,
            record.status,
            record.kind
        ],
    )?;
    Ok(())
}

pub fn counts(conn: &Connection) -> AppResult<LibraryCounts> {
    Ok(LibraryCounts {
        songs: db::count_songs(conn)?,
        media: conn.query_row("SELECT COUNT(*) FROM media_assets", [], |row| row.get(0))?,
        bible_versions: conn
            .query_row("SELECT COUNT(*) FROM bible_versions", [], |row| row.get(0))?,
        schedules: conn.query_row("SELECT COUNT(*) FROM schedules", [], |row| row.get(0))?,
    })
}

fn relative_slash(base: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(base).ok()?;
    let parts: Vec<String> = relative
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().to_string()),
            _ => None,
        })
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn collect_files(data: &DataPaths, gate: &Gate) -> AppResult<(Vec<BackupEntry>, Vec<PathBuf>)> {
    let mut entries = Vec::new();
    let mut paths = Vec::new();
    let mut total_size = 0u64;
    for (prefix, directory) in [
        ("media", &data.media_dir),
        ("thumbnails", &data.thumbnails_dir),
        ("projects", &data.projects_dir),
    ] {
        if !directory.exists() {
            continue;
        }
        for entry in WalkDir::new(directory).follow_links(false).into_iter() {
            gate.checkpoint()?;
            let entry = entry.map_err(|e| AppError::msg(format!("Gagal memindai backup: {e}")))?;
            if entry.file_type().is_symlink() {
                return Err(AppError::msg(format!(
                    "Folder pustaka berisi symlink yang tidak dapat dibackup: {}",
                    entry.path().display()
                )));
            }
            if !entry.file_type().is_file() {
                continue;
            }
            let rel = relative_slash(directory, entry.path())
                .ok_or_else(|| AppError::msg("Path backup tidak valid."))?;
            let archive_path = format!("{prefix}/{rel}");
            let size = entry
                .metadata()
                .map_err(|e| AppError::msg(format!("Gagal membaca metadata backup: {e}")))?
                .len();
            total_size = total_size.saturating_add(size);
            if total_size > MAX_BACKUP_BYTES {
                return Err(AppError::msg(
                    "Pustaka terlalu besar untuk backup (maksimal 8 GB).",
                ));
            }
            if entries.len() >= MAX_BACKUP_FILES {
                return Err(AppError::msg(
                    "Pustaka memiliki lebih dari 20.000 berkas untuk backup.",
                ));
            }
            let sha256 = String::new();
            entries.push(BackupEntry {
                path: archive_path,
                sha256,
                size_bytes: size,
            });
            paths.push(entry.path().to_path_buf());
        }
    }
    Ok((entries, paths))
}

fn snapshot_database(conn: &Connection, target: &Path, gate: &Gate) -> AppResult<()> {
    let mut destination = Connection::open(target)?;
    {
        let backup = rusqlite::backup::Backup::new(conn, &mut destination)?;
        loop {
            gate.checkpoint()?;
            match backup.step(128)? {
                rusqlite::backup::StepResult::Done => break,
                rusqlite::backup::StepResult::More => thread::yield_now(),
                _ => thread::sleep(Duration::from_millis(5)),
            }
        }
    }
    gate.checkpoint()?;
    destination.execute_batch("PRAGMA foreign_keys = ON;")?;
    let integrity = db::integrity_issues(&destination)?;
    if !integrity.is_empty() {
        return Err(AppError::msg(format!(
            "Backup database gagal karena pemeriksaan integritas: {}",
            integrity.join("; ")
        )));
    }
    Ok(())
}

fn backup_options(compressed: bool) -> SimpleFileOptions {
    let method = if compressed {
        CompressionMethod::Deflated
    } else {
        CompressionMethod::Stored
    };
    SimpleFileOptions::default()
        .compression_method(method)
        .unix_permissions(0o644)
        .large_file(true)
}

fn target_with_extension(path: &Path) -> PathBuf {
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("abbackup"))
        == Some(true)
    {
        path.to_path_buf()
    } else {
        PathBuf::from(format!("{}.abbackup", path.display()))
    }
}

pub fn create_backup(
    conn: &mut Connection,
    data: &DataPaths,
    target_path: &Path,
    kind: &str,
) -> AppResult<BackupRecord> {
    write_backup(conn, data, target_path, kind, &Gate::default())
}
fn write_backup(
    conn: &mut Connection,
    data: &DataPaths,
    target_path: &Path,
    kind: &str,
    gate: &Gate,
) -> AppResult<BackupRecord> {
    let target = target_with_extension(target_path);
    let Some(parent) = target.parent() else {
        return Err(AppError::msg("Folder backup tidak valid."));
    };
    fs::create_dir_all(parent).map_err(|e| {
        AppError::msg(format!(
            "Folder backup tidak dapat dibuat ({}): {e}",
            parent.display()
        ))
    })?;
    if !parent.is_dir() {
        return Err(AppError::msg("Folder backup bukan direktori."));
    }
    let temp_dir = tempfile::Builder::new()
        .prefix(".abw-backup-")
        .tempdir_in(&data.backups_dir)
        .map_err(|e| AppError::msg(format!("Tidak dapat membuat folder sementara backup: {e}")))?;
    let db_copy = temp_dir.path().join(DB_ENTRY);
    snapshot_database(conn, &db_copy, gate)?;
    gate.checkpoint()?;
    let schema_version = db::schema_version(conn)?;
    let created_at = now_iso();
    let (mut files, file_paths) = collect_files(data, gate)?;

    let mut temp_zip = tempfile::Builder::new()
        .prefix(".abw-backup-")
        .suffix(".tmp")
        .tempfile_in(parent)
        .map_err(|e| {
            AppError::msg(format!(
                "Tidak dapat membuat file backup di {}: {e}",
                parent.display()
            ))
        })?;
    let mut zip = ZipWriter::new(temp_zip.as_file_mut());
    zip.start_file(DB_ENTRY, backup_options(true))
        .map_err(|e| AppError::msg(format!("Gagal menulis database ke backup: {e}")))?;
    let (db_sha, db_size) = gate.copy_and_hash(&db_copy, &mut zip)?;
    for (entry, source) in files.iter_mut().zip(file_paths.iter()) {
        gate.checkpoint()?;
        zip.start_file(&entry.path, backup_options(false))
            .map_err(|e| AppError::msg(format!("Gagal menulis {} ke backup: {e}", entry.path)))?;
        let (sha, size) = gate.copy_and_hash(source, &mut zip)?;
        if entry.size_bytes != size {
            return Err(AppError::msg("Ukuran berkas berubah selama pencadangan."));
        }
        entry.sha256 = sha;
    }
    let manifest = BackupManifest {
        format_version: BACKUP_FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        created_at: created_at.clone(),
        kind: kind.to_string(),
        app_schema_version: schema_version,
        database: BackupEntry {
            path: DB_ENTRY.into(),
            sha256: db_sha,
            size_bytes: db_size,
        },
        files,
    };
    zip.start_file("manifest.json", backup_options(true))
        .map_err(|e| AppError::msg(format!("Gagal menulis manifest backup: {e}")))?;
    zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
    zip.finish()
        .map_err(|e| AppError::msg(format!("Gagal menyelesaikan file backup: {e}")))?;
    let (checksum, size) = gate.copy_and_hash(temp_zip.path(), std::io::sink())?;
    gate.checkpoint()?;
    temp_zip.persist(&target).map_err(|e| {
        AppError::msg(format!(
            "Tidak dapat menyimpan backup ke {}: {e}",
            target.display()
        ))
    })?;
    let size_bytes = size as i64;
    let record = BackupRecord {
        id: new_id(),
        path: target.display().to_string(),
        created_at,
        size_bytes,
        checksum: Some(checksum),
        status: "ok".into(),
        kind: kind.into(),
    };
    insert_record(conn, &record)?;
    Ok(record)
}

pub fn backup_directory(data: &DataPaths, settings: &AppSettings) -> PathBuf {
    settings
        .backup_dir
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| data.backups_dir.clone())
}

fn default_backup_path(data: &DataPaths, settings: &AppSettings, kind: &str) -> PathBuf {
    let directory = backup_directory(data, settings);
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    directory.join(format!("{kind}-{stamp}.abbackup"))
}

pub fn create_library_backup(
    conn: &mut Connection,
    data: &DataPaths,
    settings: &AppSettings,
    kind: &str,
) -> AppResult<BackupRecord> {
    let path = default_backup_path(data, settings, kind);
    let record = create_backup(conn, data, &path, kind)?;
    if kind == "auto" {
        prune_auto_backups(conn, settings.max_backup_count)?;
    }
    Ok(record)
}

fn prune_auto_backups(conn: &Connection, keep: u32) -> AppResult<()> {
    let mut stmt = conn.prepare(
        "SELECT id, path FROM backup_records WHERE kind = 'auto' AND status = 'ok'
         ORDER BY created_at DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut entries = Vec::new();
    for row in rows {
        entries.push(row?);
    }
    for (id, path) in entries.into_iter().skip(keep as usize) {
        let _ = fs::remove_file(&path);
        conn.execute("DELETE FROM backup_records WHERE id = ?1", [id])?;
    }
    Ok(())
}

pub fn auto_backup_if_due(
    conn: &mut Connection,
    data: &DataPaths,
    settings: &AppSettings,
) -> AppResult<Option<BackupRecord>> {
    if !due(conn, settings)? {
        return Ok(None);
    }
    Ok(Some(create_library_backup(conn, data, settings, "auto")?))
}
fn due(conn: &Connection, settings: &AppSettings) -> AppResult<bool> {
    if !settings.backup_auto_daily {
        return Ok(false);
    }
    let last: Option<String> = conn
        .query_row(
            "SELECT created_at FROM backup_records WHERE status = 'ok' AND kind IN ('auto', 'manual')
             ORDER BY created_at DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(last) = last {
        if let Ok(date) = chrono::DateTime::parse_from_rfc3339(&last) {
            let age = chrono::Utc::now().signed_duration_since(date.with_timezone(&chrono::Utc));
            if age.num_hours() < 24 {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

pub fn export_library(
    conn: &mut Connection,
    data: &DataPaths,
    target_path: &str,
) -> AppResult<LibraryExportReport> {
    let counts = counts(conn)?;
    let record = create_backup(conn, data, Path::new(target_path), "export")?;
    Ok(LibraryExportReport {
        path: record.path,
        size_bytes: record.size_bytes as u64,
        song_count: counts.songs,
        media_count: counts.media,
        bible_version_count: counts.bible_versions,
        schedule_count: counts.schedules,
    })
}

fn validate_backup_entries(archive: &mut ZipArchive<File>) -> AppResult<(Vec<String>, u64)> {
    let mut names = Vec::new();
    let mut total = 0u64;
    if archive.len() > MAX_BACKUP_FILES + 2 {
        return Err(AppError::msg("Arsip backup memiliki terlalu banyak entri."));
    }
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(|e| AppError::msg(format!("Entri backup rusak: {e}")))?;
        if file.is_dir() {
            continue;
        }
        let name = file.name().to_string();
        if name.contains('\\') || !is_safe_archive_path(&name) {
            return Err(AppError::msg(format!(
                "Backup berisi path tidak aman: {name}"
            )));
        }
        if file
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(AppError::msg(format!("Backup berisi symlink: {name}")));
        }
        if names.contains(&name) {
            return Err(AppError::msg(format!(
                "Backup memiliki entri duplikat: {name}"
            )));
        }
        total = total.saturating_add(file.size());
        if total > MAX_BACKUP_BYTES {
            return Err(AppError::msg("Backup terlalu besar setelah dekompresi."));
        }
        names.push(name);
    }
    Ok((names, total))
}

fn safe_extract_path(base: &Path, relative: &str) -> AppResult<PathBuf> {
    if relative.contains('\\') || !is_safe_archive_path(relative) {
        return Err(AppError::msg("Path backup tidak aman."));
    }
    let mut path = base.to_path_buf();
    for component in Path::new(relative).components() {
        if let Component::Normal(part) = component {
            path.push(part);
        } else {
            return Err(AppError::msg("Path backup tidak aman."));
        }
    }
    Ok(path)
}

fn read_entry_limited(
    archive: &mut ZipArchive<File>,
    name: &str,
    limit: u64,
) -> AppResult<Vec<u8>> {
    let mut entry = archive
        .by_name(name)
        .map_err(|_| AppError::msg(format!("Entri backup {name} tidak ditemukan.")))?;
    if entry.size() > limit {
        return Err(AppError::msg(format!("Entri backup {name} terlalu besar.")));
    }
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn replace_directory(target: &Path, source: Option<&Path>) -> AppResult<()> {
    let trash = target.with_file_name(format!(
        ".{}-old-{}",
        target
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("dir"),
        new_id()
    ));
    let had_old = target.exists();
    if had_old {
        fs::rename(target, &trash).map_err(|e| {
            AppError::msg(format!(
                "Tidak dapat mengganti folder {}: {e}. Tutup aplikasi lain yang memakai folder ini.",
                target.display()
            ))
        })?;
    }
    let copy_result = (|| -> AppResult<()> {
        fs::create_dir_all(target)?;
        if let Some(source) = source {
            if source.exists() {
                copy_dir(source, target)?;
            }
        }
        Ok(())
    })();
    match copy_result {
        Ok(()) => {
            if had_old {
                let _ = fs::remove_dir_all(&trash);
            }
            Ok(())
        }
        Err(error) => {
            let _ = fs::remove_dir_all(target);
            if had_old {
                let _ = fs::rename(&trash, target);
            }
            Err(error)
        }
    }
}

fn copy_dir(source: &Path, target: &Path) -> AppResult<()> {
    for entry in WalkDir::new(source).follow_links(false).into_iter() {
        let entry = entry.map_err(|e| AppError::msg(format!("Gagal menyalin restore: {e}")))?;
        if entry.file_type().is_symlink() {
            return Err(AppError::msg("Backup berisi symlink yang tidak diizinkan."));
        }
        let relative = entry
            .path()
            .strip_prefix(source)
            .map_err(|_| AppError::msg("Path restore tidak valid."))?;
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

pub fn restore_backup(
    conn: &mut Connection,
    data: &DataPaths,
    source_path: &str,
) -> AppResult<LibraryImportReport> {
    let source = PathBuf::from(source_path);
    let extension_ok = source
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("abbackup"))
        == Some(true);
    if !extension_ok {
        return Err(AppError::msg("File restore harus berekstensi .abbackup."));
    }
    let metadata = fs::metadata(&source)
        .map_err(|_| AppError::msg(format!("File backup tidak ditemukan: {}", source.display())))?;
    if metadata.len() > MAX_BACKUP_BYTES {
        return Err(AppError::msg("File backup terlalu besar."));
    }
    let file = File::open(&source)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| AppError::msg(format!("Arsip backup tidak valid: {e}")))?;
    let (names, _) = validate_backup_entries(&mut archive)?;
    if !names.iter().any(|name| name == "manifest.json") {
        return Err(AppError::msg("Backup tidak memiliki manifest.json."));
    }
    let manifest_bytes = read_entry_limited(&mut archive, "manifest.json", 5 * 1024 * 1024)?;
    let manifest: BackupManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| AppError::msg(format!("Manifest backup tidak valid: {e}")))?;
    if manifest.format_version != BACKUP_FORMAT_VERSION {
        return Err(AppError::msg("Versi backup belum didukung."));
    }
    if manifest.database.path != DB_ENTRY || !names.iter().any(|name| name == DB_ENTRY) {
        return Err(AppError::msg("Backup tidak memiliki database utama."));
    }
    let current_schema = db::schema_version(conn)?;
    if manifest.app_schema_version > current_schema {
        return Err(AppError::msg(format!(
            "Backup dibuat oleh versi aplikasi yang lebih baru (schema {} > {}). Perbarui aplikasi terlebih dahulu.",
            manifest.app_schema_version, current_schema
        )));
    }
    let mut file_names = std::collections::HashSet::new();
    for entry in &manifest.files {
        if !is_safe_archive_path(&entry.path)
            || entry.path.contains('\\')
            || !names.iter().any(|name| name == &entry.path)
            || !file_names.insert(entry.path.clone())
        {
            return Err(AppError::msg(format!(
                "Entri file backup tidak valid: {}",
                entry.path
            )));
        }
        if !(entry.path.starts_with("media/")
            || entry.path.starts_with("thumbnails/")
            || entry.path.starts_with("projects/"))
        {
            return Err(AppError::msg(format!(
                "Entri backup di luar folder pustaka: {}",
                entry.path
            )));
        }
    }

    let temp_dir = tempfile::Builder::new()
        .prefix(".abw-restore-")
        .tempdir_in(&data.backups_dir)
        .map_err(|e| AppError::msg(format!("Tidak dapat membuat folder restore: {e}")))?;
    let db_copy = temp_dir.path().join(DB_ENTRY);
    extract_verified_entry(&mut archive, DB_ENTRY, &db_copy, &manifest.database)?;
    for entry in &manifest.files {
        let destination = safe_extract_path(temp_dir.path(), &entry.path)?;
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        extract_verified_entry(&mut archive, &entry.path, &destination, entry)?;
    }

    {
        let check = Connection::open(&db_copy)?;
        let integrity = db::integrity_issues(&check)?;
        if !integrity.is_empty() {
            return Err(AppError::msg(format!(
                "Database backup rusak: {}",
                integrity.join("; ")
            )));
        }
        let foreign = db::foreign_key_issues(&check)?;
        if !foreign.is_empty() {
            return Err(AppError::msg(format!(
                "Relasi database backup tidak konsisten: {}",
                foreign.join("; ")
            )));
        }
        let schema = db::schema_version(&check).unwrap_or(0);
        if schema != manifest.app_schema_version {
            return Err(AppError::msg(
                "Versi schema database backup tidak cocok dengan manifest.",
            ));
        }
    }

    let pre_restore =
        create_library_backup(conn, data, &crate::settings::load(conn)?, "pre-restore")?;
    replace_directory(&data.media_dir, Some(&temp_dir.path().join("media")))?;
    replace_directory(
        &data.thumbnails_dir,
        Some(&temp_dir.path().join("thumbnails")),
    )?;
    replace_directory(&data.projects_dir, Some(&temp_dir.path().join("projects")))?;

    let source_db = Connection::open(&db_copy)?;
    {
        let backup = rusqlite::backup::Backup::new(&source_db, conn)?;
        backup.run_to_completion(100, Duration::from_millis(5), None)?;
    }
    db::migrate(conn)?;
    let integrity = db::integrity_issues(conn)?;
    if !integrity.is_empty() {
        return Err(AppError::msg(format!(
            "Restore berhasil menyalin file tetapi database gagal diverifikasi: {}. Gunakan backup pra-restore di {}.",
            integrity.join("; "),
            pre_restore.path
        )));
    }
    let record = BackupRecord {
        id: new_id(),
        path: source.display().to_string(),
        created_at: now_iso(),
        size_bytes: metadata.len() as i64,
        checksum: media::hash_file(&source).ok(),
        status: "ok".into(),
        kind: "restore".into(),
    };
    insert_record(conn, &record)?;
    Ok(LibraryImportReport {
        pre_restore_backup: Some(pre_restore.path),
        warnings: vec![
            "Restore mengganti pustaka aktif dengan isi backup. Mulai ulang aplikasi disarankan agar semua panel memuat data baru."
                .into(),
        ],
        restart_recommended: true,
    })
}

fn extract_verified_entry(
    archive: &mut ZipArchive<File>,
    name: &str,
    destination: &Path,
    expected: &BackupEntry,
) -> AppResult<()> {
    let mut entry = archive
        .by_name(name)
        .map_err(|_| AppError::msg(format!("Entri backup {name} tidak ditemukan.")))?;
    if entry.size() != expected.size_bytes {
        return Err(AppError::msg(format!(
            "Ukuran entri backup {name} tidak sesuai manifest."
        )));
    }
    let mut output = File::create(destination)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    let mut written = 0u64;
    loop {
        let read = entry.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        written += read as u64;
        if written > expected.size_bytes {
            return Err(AppError::msg(format!(
                "Entri backup {name} lebih besar dari manifest."
            )));
        }
        hasher.update(&buffer[..read]);
        output.write_all(&buffer[..read])?;
    }
    let digest = hex::encode(hasher.finalize());
    if digest != expected.sha256 {
        return Err(AppError::msg(format!(
            "Checksum entri backup {name} tidak cocok."
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::models::{SongInput, SongSlideInput, TextStyleOverride};
    use image::{Rgb, RgbImage};
    use tempfile::tempdir;

    fn setup() -> (tempfile::TempDir, DataPaths, AppSettings, Connection) {
        let dir = tempdir().unwrap();
        let paths = DataPaths::from_root(dir.path().join("data"), dir.path().join("config"));
        paths.ensure_dirs().unwrap();
        let mut conn = db::open(&paths.db_path).unwrap();
        db::migrate(&mut conn).unwrap();
        let settings = AppSettings::default();
        (dir, paths, settings, conn)
    }

    fn add_song(conn: &mut Connection) -> String {
        let input = SongInput {
            title: "Lagu Backup".into(),
            alt_title: None,
            author: None,
            copyright: None,
            ccli_license: None,
            ccli_song_no: None,
            song_number: None,
            notes: None,
            style: TextStyleOverride::default(),
            favorite: false,
            slides: vec![SongSlideInput {
                tag_type: "verse".into(),
                tag_label: "Verse 1".into(),
                content: "Baris".into(),
                style: TextStyleOverride::default(),
            }],
        };
        crate::songs::create(conn, &input, false).unwrap().id
    }

    fn add_managed_media(dir: &tempfile::TempDir, paths: &DataPaths, conn: &mut Connection) {
        let source = dir.path().join("backup-media.png");
        let mut image = RgbImage::new(200, 100);
        for (_, _, pixel) in image.enumerate_pixels_mut() {
            *pixel = Rgb([90, 20, 20]);
        }
        image.save(&source).unwrap();
        crate::media::import_files(paths, conn, &[source.display().to_string()], true).unwrap();
    }

    #[test]
    fn backup_and_restore_roundtrip() {
        let (dir, paths, settings, mut conn) = setup();
        let song_id = add_song(&mut conn);
        add_managed_media(&dir, &paths, &mut conn);
        let backup = create_library_backup(&mut conn, &paths, &settings, "manual").unwrap();
        assert_eq!(backup.status, "ok");
        assert!(Path::new(&backup.path).exists());

        crate::songs::delete(&conn, &song_id).unwrap();
        let report = restore_backup(&mut conn, &paths, &backup.path).unwrap();
        assert!(report.pre_restore_backup.is_some());
        crate::songs::get(&conn, &song_id).unwrap();
        let listed = crate::media::list_assets(&conn, &paths, &Default::default()).unwrap();
        assert_eq!(listed.len(), 1);
        assert!(!listed[0].missing);
        assert!(db::integrity_issues(&conn).unwrap().is_empty());
    }

    #[test]
    fn restore_rejects_checksum_tampering() {
        let (_dir, paths, settings, mut conn) = setup();
        add_song(&mut conn);
        let backup = create_library_backup(&mut conn, &paths, &settings, "manual").unwrap();
        let bytes = fs::read(&backup.path).unwrap();
        let mut archive = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let tampered = paths.backups_dir.join("tampered.abbackup");
        {
            let output = File::create(&tampered).unwrap();
            let mut writer = ZipWriter::new(output);
            for index in 0..archive.len() {
                let mut entry = archive.by_index(index).unwrap();
                let name = entry.name().to_string();
                let mut data = Vec::new();
                entry.read_to_end(&mut data).unwrap();
                if name == DB_ENTRY {
                    data = b"garbage".to_vec();
                }
                writer
                    .start_file(name, SimpleFileOptions::default())
                    .unwrap();
                writer.write_all(&data).unwrap();
            }
            writer.finish().unwrap();
        }
        let error = restore_backup(&mut conn, &paths, tampered.to_str().unwrap()).unwrap_err();
        assert!(
            error.to_string().contains("Ukuran") || error.to_string().contains("Checksum"),
            "{error}"
        );
    }

    #[test]
    fn restore_rejects_path_traversal() {
        let (_dir, paths, _settings, mut conn) = setup();
        let path = paths.backups_dir.join("evil.abbackup");
        let file = File::create(&path).unwrap();
        let mut zip = ZipWriter::new(file);
        zip.start_file("../evil.txt", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"x").unwrap();
        zip.start_file("manifest.json", SimpleFileOptions::default())
            .unwrap();
        zip.write_all(b"{}").unwrap();
        zip.finish().unwrap();
        let error = restore_backup(&mut conn, &paths, path.to_str().unwrap()).unwrap_err();
        assert!(error.to_string().contains("path tidak aman"), "{error}");
    }

    #[test]
    fn automatic_worker_pauses_resumes_and_cleans_cancelled_archives() {
        let (_dir, paths, _, conn) = setup();
        let mut worker = AutomaticBackup::default();
        worker.set_live(true);
        worker.start(&paths).unwrap();
        worker.start(&paths).unwrap();
        assert!(worker.poll().unwrap());
        assert!(list_backups(&conn).unwrap().is_empty());
        worker.set_live(false);
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while worker.poll().unwrap() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(list_backups(&conn).unwrap().len(), 1);
        conn.execute("DELETE FROM backup_records", []).unwrap();
        fs::write(paths.media_dir.join("video.bin"), vec![1; 8 * 1024 * 1024]).unwrap();
        worker.start(&paths).unwrap();
        while !fs::read_dir(&paths.backups_dir)
            .unwrap()
            .flatten()
            .any(|e| e.path().extension().is_some_and(|s| s == "tmp"))
        {
            assert!(worker.poll().unwrap() && std::time::Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        worker.set_live(true);
        worker.cancel();
        assert!(!worker.poll().unwrap());
        assert!(list_backups(&conn).unwrap().is_empty());
        assert_eq!(fs::read_dir(&paths.backups_dir).unwrap().count(), 1);
    }

    #[test]
    fn auto_backup_respects_daily_window() {
        let (_dir, paths, settings, mut conn) = setup();
        assert!(auto_backup_if_due(&mut conn, &paths, &settings)
            .unwrap()
            .is_some());
        assert!(auto_backup_if_due(&mut conn, &paths, &settings)
            .unwrap()
            .is_none());
    }

    #[test]
    fn backup_manifest_and_record_are_consistent() {
        let (_dir, paths, settings, mut conn) = setup();
        add_song(&mut conn);
        let backup = create_library_backup(&mut conn, &paths, &settings, "manual").unwrap();
        let records = list_backups(&conn).unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].path, backup.path);
        let file = File::open(&backup.path).unwrap();
        let mut archive = ZipArchive::new(file).unwrap();
        let mut manifest = String::new();
        archive
            .by_name("manifest.json")
            .unwrap()
            .read_to_string(&mut manifest)
            .unwrap();
        assert!(manifest.contains("\"format_version\": 1"));
        assert!(manifest.contains(DB_ENTRY));
    }
}
