use crate::error::{new_id, now_iso, AppError, AppResult};
use crate::media;
use crate::models::{
    ItemAudioSnapshot, ItemSnapshot, ProjectExportOptions, ProjectExportReport,
    ProjectImportOptions, ProjectImportReport, ResolvedBackground, Schedule,
};
use crate::paths::{is_safe_archive_path, DataPaths};
use crate::schedule;
use crate::settings;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const PROJECT_FORMAT_VERSION: u32 = 1;
const MAX_ARCHIVE_UNCOMPRESSED: u64 = 4 * 1024 * 1024 * 1024;
const MAX_ARCHIVE_ENTRIES: usize = 20_000;
const MAX_MANIFEST_BYTES: u64 = 2 * 1024 * 1024;
const MAX_SCHEDULE_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
struct ProjectManifest {
    format_version: u32,
    app_version: String,
    project_id: String,
    title: String,
    created_at: String,
    schedule_file: String,
    assets: Vec<ManifestAsset>,
    missing_external_assets: Vec<ManifestMissingAsset>,
    licence_notices: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
struct ManifestAsset {
    path: String,
    sha256: String,
    size_bytes: u64,
    mime: Option<String>,
    original_name: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
struct ManifestMissingAsset {
    name: String,
    kind: String,
    sha256: Option<String>,
    reason: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PortableSchedule {
    format_version: u32,
    app_version: String,
    exported_at: String,
    title: String,
    service_date: Option<String>,
    operator: Option<String>,
    notes: Option<String>,
    items: Vec<PortableItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PortableItem {
    item_type: String,
    snapshot: ItemSnapshot,
    background_snapshot: Option<ResolvedBackground>,
    notes: Option<String>,
    audio: Option<ItemAudioSnapshot>,
    audio_volume: f32,
    audio_muted: bool,
    audio_loop: bool,
}

#[derive(Debug, Clone)]
struct AssetRef {
    stored_path: String,
    managed: bool,
    kind: String,
    sha256: Option<String>,
    name: String,
}

fn sanitize_name(name: &str) -> String {
    let mut result: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if result.len() > 90 {
        result.truncate(90);
    }
    if result.trim_matches('.').is_empty() {
        result = "asset".into();
    }
    result
}

fn resolve_ref(data: &DataPaths, reference: &AssetRef) -> Option<PathBuf> {
    if reference.managed {
        media::resolve_stored_path(data, &reference.stored_path, true)
    } else if Path::new(&reference.stored_path).is_absolute() {
        Some(PathBuf::from(&reference.stored_path))
    } else {
        None
    }
}

fn collect_refs(item: &PortableItem) -> Vec<AssetRef> {
    let mut refs = Vec::new();
    if let ItemSnapshot::Media(snapshot) = &item.snapshot {
        refs.push(AssetRef {
            stored_path: snapshot.path.clone(),
            managed: snapshot.managed,
            kind: snapshot.kind.clone(),
            sha256: snapshot.sha256.clone(),
            name: snapshot.name.clone(),
        });
    }
    if let Some(background) = &item.background_snapshot {
        if matches!(background.kind.as_str(), "image" | "video") {
            if let Some(path) = &background.asset_path {
                refs.push(AssetRef {
                    stored_path: path.clone(),
                    managed: background.asset_managed,
                    kind: background.kind.clone(),
                    sha256: background.sha256.clone(),
                    name: background.name.clone(),
                });
            }
        }
    }
    if let Some(audio) = &item.audio {
        refs.push(AssetRef {
            stored_path: audio.path.clone(),
            managed: audio.managed,
            kind: "audio".into(),
            sha256: audio.sha256.clone(),
            name: audio.name.clone(),
        });
    }
    refs
}

fn rewrite_item_paths(
    item: &mut PortableItem,
    data: &DataPaths,
    packed: &HashMap<String, (String, String)>,
) {
    if let ItemSnapshot::Media(snapshot) = &mut item.snapshot {
        if let Some(path) = resolve_ref(
            data,
            &AssetRef {
                stored_path: snapshot.path.clone(),
                managed: snapshot.managed,
                kind: snapshot.kind.clone(),
                sha256: None,
                name: snapshot.name.clone(),
            },
        ) {
            if let Some((archive_path, sha)) = packed.get(&path.display().to_string()) {
                snapshot.path = archive_path.clone();
                snapshot.managed = true;
                snapshot.sha256 = Some(sha.clone());
                snapshot.asset_id = None;
            }
        }
    }
    if let Some(background) = &mut item.background_snapshot {
        background.id = None;
        if matches!(background.kind.as_str(), "image" | "video") {
            if let Some(path) = &background.asset_path {
                if let Some(resolved) = resolve_ref(
                    data,
                    &AssetRef {
                        stored_path: path.clone(),
                        managed: background.asset_managed,
                        kind: background.kind.clone(),
                        sha256: None,
                        name: background.name.clone(),
                    },
                ) {
                    if let Some((archive_path, sha)) = packed.get(&resolved.display().to_string()) {
                        background.asset_path = Some(archive_path.clone());
                        background.asset_managed = true;
                        background.sha256 = Some(sha.clone());
                    }
                }
            }
        }
    }
    if let Some(audio) = &mut item.audio {
        audio.asset_id = None;
        if let Some(resolved) = resolve_ref(
            data,
            &AssetRef {
                stored_path: audio.path.clone(),
                managed: audio.managed,
                kind: "audio".into(),
                sha256: None,
                name: audio.name.clone(),
            },
        ) {
            if let Some((archive_path, sha)) = packed.get(&resolved.display().to_string()) {
                audio.path = archive_path.clone();
                audio.managed = true;
                audio.sha256 = Some(sha.clone());
            }
        }
    }
    if let ItemSnapshot::Song(snapshot) = &mut item.snapshot {
        snapshot.song_id = None;
    }
}

fn portable_items(schedule: &Schedule) -> Vec<PortableItem> {
    schedule
        .items
        .iter()
        .map(|item| {
            let mut snapshot = item.snapshot.clone();
            if let ItemSnapshot::Media(media) = &mut snapshot {
                media.asset_id = None;
            }
            if let ItemSnapshot::Song(song) = &mut snapshot {
                song.song_id = None;
            }
            let mut background = item.background_snapshot.clone();
            if let Some(background) = &mut background {
                background.id = None;
            }
            let mut audio = item.audio.clone();
            if let Some(audio) = &mut audio {
                audio.asset_id = None;
            }
            PortableItem {
                item_type: item.item_type.clone(),
                snapshot,
                background_snapshot: background,
                notes: item.notes.clone(),
                audio,
                audio_volume: item.audio_volume,
                audio_muted: item.audio_muted,
                audio_loop: item.audio_loop,
            }
        })
        .collect()
}

pub fn export_project(
    data: &DataPaths,
    conn: &rusqlite::Connection,
    options: &ProjectExportOptions,
) -> AppResult<ProjectExportReport> {
    let schedule = schedule::get_schedule(conn, data, &options.schedule_id)?;
    let mut items = portable_items(&schedule);
    let mut unique: HashMap<String, AssetRef> = HashMap::new();
    let mut missing: Vec<ManifestMissingAsset> = Vec::new();
    let mut warnings = Vec::new();
    let mut missing_names = HashSet::new();

    for item in &items {
        for reference in collect_refs(item) {
            let Some(resolved) = resolve_ref(data, &reference) else {
                let key = format!("{}|{}", reference.kind, reference.name);
                if missing_names.insert(key) {
                    missing.push(ManifestMissingAsset {
                        name: reference.name.clone(),
                        kind: reference.kind.clone(),
                        sha256: reference.sha256.clone(),
                        reason: "Path media tidak valid atau bukan path absolut.".into(),
                    });
                }
                warnings.push(format!(
                    "{} ({}) tidak dapat dipaketkan: path tidak valid.",
                    reference.name, reference.kind
                ));
                continue;
            };
            let key = resolved.display().to_string();
            if resolved.exists() {
                unique.entry(key).or_insert(reference);
            } else if missing_names.insert(format!("{}|{}", reference.kind, reference.name)) {
                missing.push(ManifestMissingAsset {
                    name: reference.name.clone(),
                    kind: reference.kind.clone(),
                    sha256: reference.sha256.clone(),
                    reason: "File tidak ditemukan saat ekspor.".into(),
                });
                warnings.push(format!(
                    "File {} tidak ditemukan dan tidak dipaketkan ke proyek.",
                    reference.name
                ));
            }
        }
    }

    let mut target = PathBuf::from(&options.target_path);
    if target
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("abw"))
        != Some(true)
    {
        target = PathBuf::from(format!("{}.abw", options.target_path));
    }
    let Some(parent) = target.parent() else {
        return Err(AppError::msg("Folder tujuan ekspor tidak valid."));
    };
    if !parent.exists() {
        return Err(AppError::msg(format!(
            "Folder tujuan ekspor tidak ditemukan: {}",
            parent.display()
        )));
    }
    let temp_path = parent.join(format!(".abw-{}.tmp", new_id()));
    let file = File::create(&temp_path).map_err(|e| {
        AppError::msg(format!(
            "Tidak dapat membuat file proyek: {e}. Periksa izin folder."
        ))
    })?;
    let mut zip = ZipWriter::new(file);
    let options_zip = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .unix_permissions(0o644);

    let mut packed: HashMap<String, (String, String)> = HashMap::new();
    let mut manifest_assets = Vec::new();
    if options.pack_media {
        if unique.len() > 2000 {
            let _ = fs::remove_file(&temp_path);
            return Err(AppError::msg(
                "Proyek memiliki lebih dari 2.000 aset media.",
            ));
        }
        for (index, (absolute, reference)) in unique.iter().enumerate() {
            if !manifest_asset_kind_allowed(&reference.kind) {
                warnings.push(format!(
                    "{} memiliki jenis media yang tidak didukung dan tidak dipaketkan.",
                    reference.name
                ));
                continue;
            }
            let path = Path::new(absolute);
            let size = fs::metadata(path)?.len();
            let sha = media::hash_file(path).map_err(AppError::msg)?;
            let file_name = sanitize_name(
                path.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("asset"),
            );
            let archive_path = format!("assets/{index}-{file_name}");
            zip.start_file(&archive_path, options_zip)
                .map_err(|e| AppError::msg(format!("Gagal menulis aset ke proyek: {e}")))?;
            let mut source = File::open(path)?;
            std::io::copy(&mut source, &mut zip)
                .map_err(|e| AppError::msg(format!("Gagal menyalin aset ke proyek: {e}")))?;
            manifest_assets.push(ManifestAsset {
                path: archive_path.clone(),
                sha256: sha.clone(),
                size_bytes: size,
                mime: mime_guess::from_path(path).first_raw().map(str::to_string),
                original_name: path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("asset")
                    .to_string(),
            });
            packed.insert(absolute.clone(), (archive_path, sha));
        }
    } else {
        for (absolute, reference) in &unique {
            if missing_names.insert(format!("{}|{}", reference.kind, reference.name)) {
                missing.push(ManifestMissingAsset {
                    name: reference.name.clone(),
                    kind: reference.kind.clone(),
                    sha256: reference.sha256.clone(),
                    reason: format!("Tidak dipaketkan (opsi Pack Media nonaktif): {absolute}"),
                });
            }
        }
    }

    for item in &mut items {
        rewrite_item_paths(item, data, &packed);
    }

    let portable = PortableSchedule {
        format_version: PROJECT_FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        exported_at: now_iso(),
        title: schedule.title.clone(),
        service_date: schedule.service_date.clone(),
        operator: schedule.operator.clone(),
        notes: schedule.notes.clone(),
        items,
    };
    let schedule_json = serde_json::to_string_pretty(&portable)?;
    zip.start_file("schedule.json", options_zip)
        .map_err(|e| AppError::msg(format!("Gagal menulis schedule.json: {e}")))?;
    zip.write_all(schedule_json.as_bytes())?;

    let manifest = ProjectManifest {
        format_version: PROJECT_FORMAT_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        project_id: new_id(),
        title: schedule.title.clone(),
        created_at: now_iso(),
        schedule_file: "schedule.json".into(),
        assets: manifest_assets,
        missing_external_assets: missing,
        licence_notices: vec![
            "Aset media disediakan oleh pengguna proyek. Pastikan hak penggunaan sebelum mendistribusikan proyek ini."
                .into(),
            "Lagu dan teks Alkitab dalam proyek tetap tunduk pada lisensi sumbernya masing-masing."
                .into(),
        ],
    };
    zip.start_file("manifest.json", options_zip)
        .map_err(|e| AppError::msg(format!("Gagal menulis manifest.json: {e}")))?;
    zip.write_all(serde_json::to_string_pretty(&manifest)?.as_bytes())?;
    zip.finish()
        .map_err(|e| AppError::msg(format!("Gagal menyelesaikan arsip proyek: {e}")))?;

    if target.exists() {
        fs::remove_file(&target).map_err(|e| {
            AppError::msg(format!(
                "Tidak dapat mengganti file proyek lama {}: {e}",
                target.display()
            ))
        })?;
    }
    fs::rename(&temp_path, &target).map_err(|e| {
        AppError::msg(format!(
            "Tidak dapat menyimpan file proyek ke {}: {e}",
            target.display()
        ))
    })?;
    let file_size_bytes = fs::metadata(&target)?.len();
    Ok(ProjectExportReport {
        path: target.display().to_string(),
        packed_assets: manifest.assets.len(),
        missing_assets: manifest
            .missing_external_assets
            .iter()
            .map(|asset| asset.name.clone())
            .collect(),
        warnings,
        file_size_bytes,
    })
}

fn manifest_asset_kind_allowed(kind: &str) -> bool {
    matches!(kind, "image" | "video" | "audio")
}

fn read_zip_entry_limited(
    archive: &mut ZipArchive<File>,
    name: &str,
    limit: u64,
) -> AppResult<Vec<u8>> {
    let mut entry = archive
        .by_name(name)
        .map_err(|_| AppError::msg(format!("Entri {name} tidak ditemukan dalam arsip proyek.")))?;
    if entry.size() > limit {
        return Err(AppError::msg(format!(
            "Entri {name} melebihi batas ukuran."
        )));
    }
    let mut bytes = Vec::with_capacity(entry.size().min(limit) as usize);
    entry
        .read_to_end(&mut bytes)
        .map_err(|e| AppError::msg(format!("Gagal membaca {name}: {e}")))?;
    Ok(bytes)
}

fn safe_archive_join(base: &Path, relative: &str) -> AppResult<PathBuf> {
    if relative.contains('\\') || !is_safe_archive_path(relative) {
        return Err(AppError::msg("Path aset dalam arsip tidak aman."));
    }
    let mut path = base.to_path_buf();
    for component in Path::new(relative).components() {
        if let std::path::Component::Normal(part) = component {
            path.push(part);
        } else {
            return Err(AppError::msg("Path aset dalam arsip tidak aman."));
        }
    }
    Ok(path)
}

fn validate_archive_entries(archive: &mut ZipArchive<File>) -> AppResult<HashSet<String>> {
    let mut names = HashSet::new();
    let mut total: u64 = 0;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(AppError::msg("Arsip proyek memiliki terlalu banyak entri."));
    }
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(|e| AppError::msg(format!("Entri arsip rusak: {e}")))?;
        let name = file.name().to_string();
        if file.is_dir() {
            continue;
        }
        if name.contains('\\') || name.contains('\0') || !is_safe_archive_path(&name) {
            return Err(AppError::msg(format!(
                "Arsip berisi path tidak aman: {name}"
            )));
        }
        if file
            .unix_mode()
            .is_some_and(|mode| mode & 0o170000 == 0o120000)
        {
            return Err(AppError::msg(format!(
                "Arsip berisi symlink yang tidak diizinkan: {name}"
            )));
        }
        if !names.insert(name.clone()) {
            return Err(AppError::msg(format!(
                "Arsip memiliki entri duplikat: {name}"
            )));
        }
        total = total.saturating_add(file.size());
        if total > MAX_ARCHIVE_UNCOMPRESSED {
            return Err(AppError::msg(
                "Ukuran arsip proyek setelah dekompresi melebihi 4 GB.",
            ));
        }
        if file.size() > 10 * 1024 * 1024
            && file.compressed_size() > 0
            && file.size() / file.compressed_size().max(1) > 1000
        {
            return Err(AppError::msg(
                "Rasio kompresi arsip mencurigakan; impor dibatalkan.",
            ));
        }
    }
    Ok(names)
}

fn validate_project_asset_path(path: &str, kind: &str, managed: bool) -> AppResult<()> {
    if path.contains("://") || path.contains('\0') {
        return Err(AppError::msg("Path media pada proyek tidak valid."));
    }
    if managed && !is_safe_archive_path(path) {
        return Err(AppError::msg(
            "Path media terkelola pada proyek tidak aman.",
        ));
    }
    if !managed && !Path::new(path).is_absolute() {
        return Err(AppError::msg(
            "Path media eksternal pada proyek harus berupa path absolut.",
        ));
    }
    let detected = media::kind_for_extension(Path::new(path)).ok_or_else(|| {
        AppError::msg(format!(
            "Proyek merujuk format media yang tidak didukung: {path}"
        ))
    })?;
    if detected != kind {
        return Err(AppError::msg(format!(
            "Jenis media tidak cocok dengan ekstensi file: {path}"
        )));
    }
    Ok(())
}

fn validate_portable_item(item: &PortableItem) -> AppResult<()> {
    item.snapshot.validate().map_err(AppError::msg)?;
    if item.snapshot.item_type() != item.item_type {
        return Err(AppError::msg("Jenis item proyek tidak konsisten."));
    }
    if !(0.0..=1.0).contains(&item.audio_volume) {
        return Err(AppError::msg("Volume audio item proyek tidak valid."));
    }
    if item
        .notes
        .as_ref()
        .is_some_and(|n| n.chars().count() > 20_000)
    {
        return Err(AppError::msg("Catatan item proyek terlalu panjang."));
    }
    if let ItemSnapshot::Media(snapshot) = &item.snapshot {
        validate_project_asset_path(&snapshot.path, &snapshot.kind, snapshot.managed)?;
    }
    if let Some(background) = &item.background_snapshot {
        if matches!(background.kind.as_str(), "image" | "video") {
            let path = background
                .asset_path
                .as_deref()
                .ok_or_else(|| AppError::msg("Latar proyek tidak memiliki berkas."))?;
            validate_project_asset_path(path, &background.kind, background.asset_managed)?;
        }
    }
    if let Some(audio) = &item.audio {
        validate_project_asset_path(&audio.path, "audio", audio.managed)?;
    }
    Ok(())
}

pub fn import_project(
    data: &DataPaths,
    conn: &mut rusqlite::Connection,
    options: &ProjectImportOptions,
) -> AppResult<ProjectImportReport> {
    let source = PathBuf::from(&options.source_path);
    if source
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("abw"))
        != Some(true)
    {
        return Err(AppError::msg("File proyek harus berekstensi .abw."));
    }
    let metadata = fs::metadata(&source)
        .map_err(|_| AppError::msg(format!("File proyek tidak ditemukan: {}", source.display())))?;
    if metadata.len() > MAX_ARCHIVE_UNCOMPRESSED {
        return Err(AppError::msg("File proyek terlalu besar."));
    }
    let file = File::open(&source)?;
    let mut archive = ZipArchive::new(file)
        .map_err(|e| AppError::msg(format!("Arsip proyek tidak valid: {e}")))?;
    let names = validate_archive_entries(&mut archive)?;
    if !names.contains("manifest.json") {
        return Err(AppError::msg("Proyek tidak memiliki manifest.json."));
    }
    let manifest_bytes = read_zip_entry_limited(&mut archive, "manifest.json", MAX_MANIFEST_BYTES)?;
    let manifest: ProjectManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| AppError::msg(format!("Manifest proyek tidak valid: {e}")))?;
    if manifest.format_version != PROJECT_FORMAT_VERSION {
        return Err(AppError::msg(format!(
            "Versi format proyek {} belum didukung.",
            manifest.format_version
        )));
    }
    if uuid::Uuid::parse_str(&manifest.project_id).is_err() {
        return Err(AppError::msg("ID proyek tidak valid."));
    }
    if manifest.title.trim().is_empty() || manifest.title.chars().count() > 300 {
        return Err(AppError::msg("Judul proyek tidak valid."));
    }
    if manifest.schedule_file != "schedule.json" || !names.contains(&manifest.schedule_file) {
        return Err(AppError::msg(
            "Manifest menunjuk schedule.json yang tidak ada.",
        ));
    }
    if manifest.assets.len() > 5000 {
        return Err(AppError::msg(
            "Manifest proyek memiliki terlalu banyak aset.",
        ));
    }
    let mut manifest_paths = HashSet::new();
    for asset in &manifest.assets {
        if !is_safe_archive_path(&asset.path)
            || asset.path.contains('\\')
            || !names.contains(&asset.path)
            || !manifest_paths.insert(asset.path.clone())
        {
            return Err(AppError::msg(format!(
                "Entri aset manifest tidak valid: {}",
                asset.path
            )));
        }
        if asset.sha256.len() != 64 || !asset.sha256.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(AppError::msg("Checksum aset proyek tidak valid."));
        }
        if asset.size_bytes > MAX_ARCHIVE_UNCOMPRESSED {
            return Err(AppError::msg("Ukuran aset proyek tidak valid."));
        }
    }
    let schedule_bytes =
        read_zip_entry_limited(&mut archive, &manifest.schedule_file, MAX_SCHEDULE_BYTES)?;
    let portable: PortableSchedule = serde_json::from_slice(&schedule_bytes)
        .map_err(|e| AppError::msg(format!("schedule.json tidak valid: {e}")))?;
    if portable.format_version != PROJECT_FORMAT_VERSION {
        return Err(AppError::msg("Versi schedule proyek tidak didukung."));
    }
    if portable.items.len() > 2000 {
        return Err(AppError::msg("Proyek memiliki lebih dari 2.000 item."));
    }
    for item in &portable.items {
        validate_portable_item(item)?;
    }
    let manifest_asset_map: HashMap<&str, &ManifestAsset> = manifest
        .assets
        .iter()
        .map(|asset| (asset.path.as_str(), asset))
        .collect();
    for item in &portable.items {
        let managed_paths = collect_managed_paths(item);
        for path in managed_paths {
            if path.starts_with("assets/") && !manifest_asset_map.contains_key(path.as_str()) {
                return Err(AppError::msg(format!(
                    "Proyek merujuk aset yang tidak tercantum dalam manifest: {path}"
                )));
            }
        }
    }

    let folder_name = format!("{}-{}", &manifest.project_id[..8], &new_id()[..8]);
    let folder = data.projects_dir.join(&folder_name);
    let mut extracted = 0usize;
    if !manifest.assets.is_empty() {
        fs::create_dir_all(&folder)?;
    }
    let result = (|| -> AppResult<ProjectImportReport> {
        for asset in &manifest.assets {
            let target = safe_archive_join(&folder, &asset.path)?;
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut entry = archive.by_name(&asset.path).map_err(|_| {
                AppError::msg(format!("Aset manifest tidak ditemukan: {}", asset.path))
            })?;
            let mut output = File::create(&target)?;
            let mut hasher = Sha256::new();
            let mut buffer = vec![0u8; 1024 * 1024];
            let mut written: u64 = 0;
            loop {
                let read = entry.read(&mut buffer)?;
                if read == 0 {
                    break;
                }
                written += read as u64;
                if written > asset.size_bytes.max(1) {
                    return Err(AppError::msg(format!(
                        "Ukuran aset {} melebihi manifest.",
                        asset.path
                    )));
                }
                hasher.update(&buffer[..read]);
                output.write_all(&buffer[..read])?;
            }
            if written != asset.size_bytes {
                return Err(AppError::msg(format!(
                    "Ukuran aset {} tidak sesuai manifest.",
                    asset.path
                )));
            }
            let digest = hex::encode(hasher.finalize());
            if digest != asset.sha256 {
                return Err(AppError::msg(format!(
                    "Checksum aset {} tidak cocok. File proyek mungkin rusak.",
                    asset.path
                )));
            }
            extracted += 1;
        }

        let mut items = portable.items;
        let mut warnings = Vec::new();
        for item in &mut items {
            rewrite_imported_paths(item, &folder_name, &manifest_asset_map)?;
        }
        let now = now_iso();
        let schedule_id = new_id();
        let tx = conn.transaction()?;
        tx.execute(
            "INSERT INTO schedules(id, title, service_date, operator, notes, file_path, is_draft,
                source_project_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?8, ?8)",
            params![
                schedule_id,
                &portable.title,
                &portable.service_date,
                &portable.operator,
                &portable.notes,
                source.display().to_string(),
                &manifest.project_id,
                now
            ],
        )?;
        for (index, item) in items.iter().enumerate() {
            let snapshot_json = serde_json::to_string(&item.snapshot)?;
            let background_json = item
                .background_snapshot
                .as_ref()
                .map(serde_json::to_string)
                .transpose()?;
            let audio_json = item.audio.as_ref().map(serde_json::to_string).transpose()?;
            tx.execute(
                "INSERT INTO schedule_items(id, schedule_id, position, item_type, resource_id,
                    snapshot_json, background_id, background_snapshot_json, notes, audio_asset_id,
                    audio_snapshot_json, audio_volume, audio_muted, audio_loop, created_at)
                 VALUES (?1, ?2, ?3, ?4, NULL, ?5, NULL, ?6, ?7, NULL, ?8, ?9, ?10, ?11, ?12)",
                params![
                    new_id(),
                    schedule_id,
                    index as i64,
                    &item.item_type,
                    snapshot_json,
                    background_json,
                    &item.notes,
                    audio_json,
                    item.audio_volume as f64,
                    item.audio_muted as i64,
                    item.audio_loop as i64,
                    now
                ],
            )?;
        }
        tx.commit()?;
        settings::set_active_schedule_id(conn, Some(&schedule_id))?;

        for missing in &manifest.missing_external_assets {
            warnings.push(format!(
                "Aset eksternal tidak tersedia saat ekspor: {} ({}).",
                missing.name, missing.reason
            ));
        }
        for notice in &manifest.licence_notices {
            warnings.push(format!("Catatan lisensi: {notice}"));
        }
        let missing = schedule::missing_assets(conn, data, &schedule_id)?;
        let missing_paths = missing.iter().map(|asset| asset.path.clone()).collect();
        Ok(ProjectImportReport {
            schedule_id,
            title: portable.title,
            item_count: items.len(),
            extracted_assets: extracted,
            missing_assets: missing_paths,
            warnings,
        })
    })();
    if result.is_err() && folder.exists() {
        let _ = fs::remove_dir_all(&folder);
    }
    result
}

fn collect_managed_paths(item: &PortableItem) -> Vec<String> {
    let mut paths = Vec::new();
    if let ItemSnapshot::Media(snapshot) = &item.snapshot {
        if snapshot.managed {
            paths.push(snapshot.path.clone());
        }
    }
    if let Some(background) = &item.background_snapshot {
        if background.asset_managed {
            if let Some(path) = &background.asset_path {
                paths.push(path.clone());
            }
        }
    }
    if let Some(audio) = &item.audio {
        if audio.managed {
            paths.push(audio.path.clone());
        }
    }
    paths
}

fn rewrite_imported_paths(
    item: &mut PortableItem,
    folder_name: &str,
    manifest: &HashMap<&str, &ManifestAsset>,
) -> AppResult<()> {
    let map_path = |path: &str, managed: bool| -> AppResult<Option<(String, Option<String>)>> {
        if !managed {
            return Ok(None);
        }
        let Some(asset) = manifest.get(path) else {
            return Ok(None);
        };
        Ok(Some((
            format!("projects/{folder_name}/{}", asset.path),
            Some(asset.sha256.clone()),
        )))
    };
    if let ItemSnapshot::Media(snapshot) = &mut item.snapshot {
        snapshot.asset_id = None;
        if let Some((path, sha)) = map_path(&snapshot.path, snapshot.managed)? {
            snapshot.path = path;
            snapshot.managed = true;
            if sha.is_some() {
                snapshot.sha256 = sha;
            }
        }
    }
    if let Some(background) = &mut item.background_snapshot {
        background.id = None;
        if let Some(path) = background.asset_path.clone() {
            if let Some((new_path, sha)) = map_path(&path, background.asset_managed)? {
                background.asset_path = Some(new_path);
                background.asset_managed = true;
                if sha.is_some() {
                    background.sha256 = sha;
                }
            }
        }
    }
    if let Some(audio) = &mut item.audio {
        audio.asset_id = None;
        if let Some((path, sha)) = map_path(&audio.path, audio.managed)? {
            audio.path = path;
            audio.managed = true;
            if sha.is_some() {
                audio.sha256 = sha;
            }
        }
    }
    if let ItemSnapshot::Song(snapshot) = &mut item.snapshot {
        snapshot.song_id = None;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::models::{AddItemResult, SongInput, SongSlideInput, TextStyleOverride};
    use image::{Rgb, RgbImage};
    use tempfile::tempdir;

    struct Env {
        _dir: tempfile::TempDir,
        paths: DataPaths,
        conn: rusqlite::Connection,
    }

    fn make_env() -> Env {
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

    fn create_song(env: &mut Env) -> String {
        let input = SongInput {
            title: "Lagu Proyek".into(),
            alt_title: None,
            author: Some("Penulis Uji".into()),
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
                content: "Baris satu\nBaris dua".into(),
                style: TextStyleOverride::default(),
            }],
        };
        crate::songs::create(&mut env.conn, &input, false)
            .unwrap()
            .id
    }

    fn add_media_item(env: &mut Env, schedule_id: &str, copy: bool) -> AddItemResult {
        let path = env._dir.path().join("proyek.png");
        if !path.exists() {
            let mut image = RgbImage::new(320, 180);
            for (_, _, pixel) in image.enumerate_pixels_mut() {
                *pixel = Rgb([30, 40, 50]);
            }
            image.save(&path).unwrap();
        }
        let report = media::import_files(
            &env.paths,
            &mut env.conn,
            &[path.display().to_string()],
            copy,
        )
        .unwrap();
        let asset = report.assets.into_iter().next().unwrap();
        schedule::add_media(
            &mut env.conn,
            &env.paths,
            schedule_id,
            &asset.id,
            "contain",
            false,
            None,
        )
        .unwrap()
    }

    fn build_project_env() -> (Env, String) {
        let mut env = make_env();
        let song_id = create_song(&mut env);
        let schedule = schedule::create(
            &env.conn,
            &env.paths,
            "Ibadah Proyek",
            Some("2026-12-25".into()),
            Some("Operator".into()),
            Some("Catatan".into()),
        )
        .unwrap();
        schedule::add_song(
            &mut env.conn,
            &env.paths,
            &schedule.id,
            &song_id,
            None,
            true,
        )
        .unwrap();
        add_media_item(&mut env, &schedule.id, true);
        schedule::add_blank(&mut env.conn, &env.paths, &schedule.id, "Jeda", None).unwrap();
        (env, schedule.id)
    }

    #[test]
    fn project_roundtrip_packs_media_and_preserves_order() {
        let (env, schedule_id) = build_project_env();
        let target = env._dir.path().join("ibadah.abw");
        let report = export_project(
            &env.paths,
            &env.conn,
            &ProjectExportOptions {
                schedule_id: schedule_id.clone(),
                target_path: target.display().to_string(),
                pack_media: true,
            },
        )
        .unwrap();
        assert_eq!(report.packed_assets, 1);
        assert!(target.exists());

        let mut target_env = make_env();
        let import_report = import_project(
            &target_env.paths,
            &mut target_env.conn,
            &ProjectImportOptions {
                source_path: target.display().to_string(),
            },
        )
        .unwrap();
        assert_eq!(import_report.item_count, 3);
        assert_eq!(import_report.extracted_assets, 1);
        assert!(import_report.missing_assets.is_empty());
        let imported = schedule::get_schedule(
            &target_env.conn,
            &target_env.paths,
            &import_report.schedule_id,
        )
        .unwrap();
        assert_eq!(imported.title, "Ibadah Proyek");
        assert_eq!(imported.items.len(), 3);
        assert_eq!(imported.items[0].item_type, "song");
        assert_eq!(imported.items[1].item_type, "media");
        assert!(imported.items[1].missing_paths.is_empty());
        assert_eq!(imported.items[0].audio_volume, 1.0);
    }

    #[test]
    fn project_without_pack_keeps_external_paths_and_reports_missing() {
        let mut env = make_env();
        let schedule =
            schedule::create(&env.conn, &env.paths, "Eksternal", None, None, None).unwrap();
        add_media_item(&mut env, &schedule.id, false);
        let target = env._dir.path().join("eksternal.abw");
        let export = export_project(
            &env.paths,
            &env.conn,
            &ProjectExportOptions {
                schedule_id: schedule.id.clone(),
                target_path: target.display().to_string(),
                pack_media: false,
            },
        )
        .unwrap();
        assert_eq!(export.packed_assets, 0);
        assert!(!export.missing_assets.is_empty());
        let mut target_env = make_env();
        let imported = import_project(
            &target_env.paths,
            &mut target_env.conn,
            &ProjectImportOptions {
                source_path: target.display().to_string(),
            },
        )
        .unwrap();
        assert_eq!(imported.item_count, 1);
        assert!(imported.extracted_assets == 0);
    }

    #[test]
    fn rejects_traversal_entries() {
        let mut env = make_env();
        let path = env._dir.path().join("evil.abw");
        let file = File::create(&path).unwrap();
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default();
        zip.start_file("../evil.txt", opts).unwrap();
        zip.write_all(b"evil").unwrap();
        zip.start_file("manifest.json", opts).unwrap();
        zip.write_all(b"{}").unwrap();
        zip.finish().unwrap();
        let error = import_project(
            &env.paths,
            &mut env.conn,
            &ProjectImportOptions {
                source_path: path.display().to_string(),
            },
        )
        .unwrap_err();
        assert!(error.to_string().contains("path tidak aman"));
    }

    #[test]
    fn rejects_checksum_mismatch() {
        let (env, schedule_id) = build_project_env();
        let target = env._dir.path().join("checksum.abw");
        export_project(
            &env.paths,
            &env.conn,
            &ProjectExportOptions {
                schedule_id,
                target_path: target.display().to_string(),
                pack_media: true,
            },
        )
        .unwrap();
        let bytes = fs::read(&target).unwrap();
        let mut archive = ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        let temp = env._dir.path().join("tampered.abw");
        {
            let output = File::create(&temp).unwrap();
            let mut writer = ZipWriter::new(output);
            let opts = SimpleFileOptions::default();
            for index in 0..archive.len() {
                let mut entry = archive.by_index(index).unwrap();
                let name = entry.name().to_string();
                let mut data = Vec::new();
                entry.read_to_end(&mut data).unwrap();
                if name.starts_with("assets/") {
                    data = b"different-data".to_vec();
                }
                writer.start_file(name, opts).unwrap();
                writer.write_all(&data).unwrap();
            }
            writer.finish().unwrap();
        }
        let mut target_env = make_env();
        let error = import_project(
            &target_env.paths,
            &mut target_env.conn,
            &ProjectImportOptions {
                source_path: temp.display().to_string(),
            },
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("Checksum") || error.to_string().contains("Ukuran"),
            "{error}"
        );
    }

    #[test]
    fn rejects_symlink_entries() {
        let mut env = make_env();
        let path = env._dir.path().join("symlink.abw");
        let fixture = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests")
            .join("fixtures")
            .join("symlink-project.zip");
        std::fs::copy(&fixture, &path).unwrap();
        let error = import_project(
            &env.paths,
            &mut env.conn,
            &ProjectImportOptions {
                source_path: path.display().to_string(),
            },
        )
        .unwrap_err();
        assert!(error.to_string().contains("symlink"), "{error}");
    }

    #[test]
    fn rejects_unsupported_extension_in_project() {
        let mut env = make_env();
        let schedule = schedule::create(&env.conn, &env.paths, "Bad", None, None, None).unwrap();
        let snapshot = ItemSnapshot::Media(crate::models::MediaItemSnapshot {
            asset_id: None,
            name: "bad".into(),
            kind: "image".into(),
            path: "C:/tmp/bad.exe".into(),
            managed: false,
            mime: None,
            duration_ms: None,
            width: None,
            height: None,
            sha256: None,
            fit: "contain".into(),
            loop_playback: false,
            volume: 1.0,
        });
        let tx = env.conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO schedule_items(id, schedule_id, position, item_type, resource_id, snapshot_json, background_id, background_snapshot_json, notes, audio_asset_id, audio_snapshot_json, audio_volume, audio_muted, audio_loop, created_at)
             VALUES ('x', ?1, 0, 'media', NULL, ?2, NULL, NULL, NULL, NULL, NULL, 1.0, 0, 1, 'now')",
            params![schedule.id, serde_json::to_string(&snapshot).unwrap()],
        ).unwrap();
        tx.commit().unwrap();
        let target = env._dir.path().join("bad.abw");
        export_project(
            &env.paths,
            &env.conn,
            &ProjectExportOptions {
                schedule_id: schedule.id,
                target_path: target.display().to_string(),
                pack_media: true,
            },
        )
        .unwrap();
        let mut target_env = make_env();
        let error = import_project(
            &target_env.paths,
            &mut target_env.conn,
            &ProjectImportOptions {
                source_path: target.display().to_string(),
            },
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("tidak didukung")
                || error.to_string().contains("tidak cocok"),
            "{error}"
        );
    }

    #[test]
    fn manifest_requires_valid_version() {
        let mut env = make_env();
        let path = env._dir.path().join("badmanifest.abw");
        let file = File::create(&path).unwrap();
        let mut zip = ZipWriter::new(file);
        let opts = SimpleFileOptions::default();
        zip.start_file("manifest.json", opts).unwrap();
        zip.write_all(br#"{"format_version":99}"#).unwrap();
        zip.start_file("schedule.json", opts).unwrap();
        zip.write_all(b"{}").unwrap();
        zip.finish().unwrap();
        let error = import_project(
            &env.paths,
            &mut env.conn,
            &ProjectImportOptions {
                source_path: path.display().to_string(),
            },
        )
        .unwrap_err();
        assert!(
            error.to_string().contains("tidak valid") || error.to_string().contains("versi"),
            "{error}"
        );
    }

    #[test]
    fn portable_manifest_does_not_store_absolute_paths() {
        let (env, schedule_id) = build_project_env();
        let target = env._dir.path().join("private.abw");
        export_project(
            &env.paths,
            &env.conn,
            &ProjectExportOptions {
                schedule_id,
                target_path: target.display().to_string(),
                pack_media: true,
            },
        )
        .unwrap();
        let file = File::open(&target).unwrap();
        let mut archive = ZipArchive::new(file).unwrap();
        let mut manifest = String::new();
        archive
            .by_name("manifest.json")
            .unwrap()
            .read_to_string(&mut manifest)
            .unwrap();
        assert!(!manifest.contains(env._dir.path().to_str().unwrap()));
        assert!(manifest.contains("assets/"));
        let mut schedule_json = String::new();
        archive
            .by_name("schedule.json")
            .unwrap()
            .read_to_string(&mut schedule_json)
            .unwrap();
        assert!(!schedule_json.contains(env._dir.path().to_str().unwrap()));
    }
}
