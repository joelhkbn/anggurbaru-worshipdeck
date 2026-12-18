use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const APP_IDENTIFIER: &str = "id.anggurbaru.worshipdeck";

// Keep a 32-bit process from sharing the default SQLite library and crash
// marker with a concurrently running 64-bit copy. There is no auto-migration.
const APP_DATA_IDENTIFIER: &str = if cfg!(all(windows, target_arch = "x86")) {
    "id.anggurbaru.worshipdeck.x86"
} else {
    APP_IDENTIFIER
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataPathsInfo {
    pub root: String,
    pub database: String,
    pub media_dir: String,
    pub thumbnails_dir: String,
    pub backups_dir: String,
    pub projects_dir: String,
    pub logs_dir: String,
    pub config_dir: String,
}

#[derive(Debug, Clone)]
pub struct DataPaths {
    pub root: PathBuf,
    pub db_path: PathBuf,
    pub media_dir: PathBuf,
    pub thumbnails_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub projects_dir: PathBuf,
    pub logs_dir: PathBuf,
    pub config_dir: PathBuf,
    pub bootstrap_file: PathBuf,
}

#[derive(Debug, Serialize, Deserialize)]
struct DataLocation {
    data_dir: String,
}

fn app_data_dir() -> AppResult<PathBuf> {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return Ok(PathBuf::from(appdata).join(APP_DATA_IDENTIFIER));
    }
    if let Some(home) = std::env::var_os("USERPROFILE") {
        return Ok(PathBuf::from(home)
            .join("AppData")
            .join("Roaming")
            .join(APP_DATA_IDENTIFIER));
    }
    Err(AppError::msg(
        "Folder data pengguna tidak ditemukan. Set ABW_DATA_DIR untuk memilih folder data.",
    ))
}

impl DataPaths {
    /// Resolves the same data location used by the previous desktop shell so an
    /// existing library opens without migration.
    pub fn resolve() -> AppResult<Self> {
        let app_data = app_data_dir()?;
        let config_dir = app_data.clone();
        let bootstrap_file = config_dir.join("data-location.json");

        let root = if let Ok(overridden) = std::env::var("ABW_DATA_DIR") {
            if overridden.trim().is_empty() {
                app_data
            } else {
                PathBuf::from(overridden)
            }
        } else if bootstrap_file.exists() {
            let raw = fs::read_to_string(&bootstrap_file)?;
            let location: DataLocation = serde_json::from_str(&raw).map_err(|_| {
                AppError::msg(format!(
                    "Berkas lokasi data rusak: {}. Hapus berkas tersebut untuk memakai lokasi bawaan.",
                    bootstrap_file.display()
                ))
            })?;
            PathBuf::from(location.data_dir)
        } else {
            app_data
        };

        Ok(Self::from_root(root, config_dir))
    }

    pub fn from_root(root: PathBuf, config_dir: PathBuf) -> Self {
        let bootstrap_file = config_dir.join("data-location.json");
        Self {
            db_path: root.join("library.db"),
            media_dir: root.join("media"),
            thumbnails_dir: root.join("thumbnails"),
            backups_dir: root.join("backups"),
            projects_dir: root.join("projects"),
            logs_dir: root.join("logs"),
            root,
            config_dir,
            bootstrap_file,
        }
    }

    pub fn ensure_dirs(&self) -> AppResult<()> {
        for dir in [
            &self.root,
            &self.media_dir,
            &self.thumbnails_dir,
            &self.backups_dir,
            &self.projects_dir,
            &self.logs_dir,
            &self.config_dir,
        ] {
            fs::create_dir_all(dir).map_err(|e| {
                AppError::msg(format!(
                    "Tidak dapat membuat folder data {}: {e}. Periksa izin folder.",
                    dir.display()
                ))
            })?;
        }
        Ok(())
    }

    pub fn info(&self) -> DataPathsInfo {
        DataPathsInfo {
            root: self.root.display().to_string(),
            database: self.db_path.display().to_string(),
            media_dir: self.media_dir.display().to_string(),
            thumbnails_dir: self.thumbnails_dir.display().to_string(),
            backups_dir: self.backups_dir.display().to_string(),
            projects_dir: self.projects_dir.display().to_string(),
            logs_dir: self.logs_dir.display().to_string(),
            config_dir: self.config_dir.display().to_string(),
        }
    }

    pub fn write_data_location(&self) -> AppResult<()> {
        fs::create_dir_all(&self.config_dir)?;
        let payload = DataLocation {
            data_dir: self.root.display().to_string(),
        };
        let json = serde_json::to_string_pretty(&payload)?;
        let tmp = self.bootstrap_file.with_extension("json.tmp");
        fs::write(&tmp, json)?;
        fs::rename(&tmp, &self.bootstrap_file)?;
        Ok(())
    }
}

pub fn is_safe_archive_path(name: &str) -> bool {
    if name.is_empty() || name.len() > 512 {
        return false;
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return false;
    }
    if name.contains('\0') {
        return false;
    }
    let bytes = name.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' {
        return false;
    }
    let path = Path::new(name);
    if path.is_absolute() {
        return false;
    }
    for component in path.components() {
        match component {
            std::path::Component::Normal(_) => {}
            _ => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn architecture_default_keeps_x86_and_x64_libraries_apart() {
        assert_eq!(APP_IDENTIFIER, "id.anggurbaru.worshipdeck");
        #[cfg(all(windows, target_arch = "x86"))]
        assert_eq!(APP_DATA_IDENTIFIER, "id.anggurbaru.worshipdeck.x86");
        #[cfg(not(all(windows, target_arch = "x86")))]
        assert_eq!(APP_DATA_IDENTIFIER, APP_IDENTIFIER);
    }

    #[test]
    fn archive_paths_reject_traversal_and_absolute_paths() {
        assert!(is_safe_archive_path("assets/image.png"));
        assert!(is_safe_archive_path("schedule.json"));
        assert!(!is_safe_archive_path("../evil.txt"));
        assert!(!is_safe_archive_path("assets/../../evil.txt"));
        assert!(!is_safe_archive_path("C:/Windows/evil.txt"));
        assert!(!is_safe_archive_path("/etc/passwd"));
        assert!(!is_safe_archive_path("\\\\server\\share\\x"));
        assert!(!is_safe_archive_path(""));
    }
}
