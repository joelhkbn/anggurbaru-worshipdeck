use crate::db;
use crate::error::{AppError, AppResult};
use crate::models::TextStyle;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SETTINGS_KEY: &str = "app_settings";
pub const ACTIVE_SCHEDULE_KEY: &str = "active_schedule_id";
pub const SESSION_ACTIVE_KEY: &str = "session_active";
pub const WINDOW_GEOMETRY_KEY: &str = "main_window_geometry";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TransitionSettings {
    pub kind: String,
    pub duration_ms: u32,
}

impl Default for TransitionSettings {
    fn default() -> Self {
        Self {
            kind: "cut".into(),
            duration_ms: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WindowGeometry {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub maximized: bool,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            width: 1440,
            height: 900,
            x: 80,
            y: 60,
            maximized: false,
        }
    }
}

/// Colour scheme for the operator workspace, independent of slide backgrounds.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OperatorPalette {
    #[default]
    Anggur,
    Samudra,
    Hutan,
    Senja,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub language: String,
    pub theme: String,
    pub operator_palette: OperatorPalette,
    pub moving_gradient: bool,
    /// Operator animation policy: economy, balanced, or high.
    pub performance_mode: String,
    /// Restore text when the operator changes the active Live slide during Clear.
    pub clear_on_slide_change: bool,
    pub density: String,
    pub song_style: TextStyle,
    pub scripture_style: TextStyle,
    pub show_slide_labels: bool,
    pub auto_fit_min_px: u32,
    pub transition: TransitionSettings,
    pub output_aspect: String,
    pub safe_margin_pct: f32,
    pub logo_path: Option<String>,
    pub default_background_color: String,
    pub audience_monitor: Option<String>,
    pub stage_monitor: Option<String>,
    pub double_click_action: String,
    pub confirm_live_overwrite: bool,
    pub backup_dir: Option<String>,
    pub backup_auto_daily: bool,
    pub max_backup_count: u32,
    pub default_bible_version: Option<String>,
    pub show_reference_default: bool,
    pub stage_clock_24h: bool,
    pub stage_show_notes: bool,
    pub master_volume: f32,
    pub layout_locked: bool,
    pub ui_scale: f32,
}

impl Default for AppSettings {
    fn default() -> Self {
        let scripture_style = TextStyle {
            font_size_px: 48,
            ..TextStyle::default()
        };
        Self {
            language: "id".into(),
            theme: "dark".into(),
            operator_palette: OperatorPalette::default(),
            moving_gradient: true,
            performance_mode: "balanced".into(),
            clear_on_slide_change: false,
            density: "comfortable".into(),
            song_style: TextStyle::default(),
            scripture_style,
            show_slide_labels: true,
            auto_fit_min_px: 24,
            transition: TransitionSettings::default(),
            output_aspect: "auto".into(),
            safe_margin_pct: 5.0,
            logo_path: None,
            default_background_color: "#101322".into(),
            audience_monitor: None,
            stage_monitor: None,
            double_click_action: "add_and_preview".into(),
            confirm_live_overwrite: true,
            backup_dir: None,
            backup_auto_daily: true,
            max_backup_count: 10,
            default_bible_version: None,
            show_reference_default: true,
            stage_clock_24h: true,
            stage_show_notes: true,
            master_volume: 1.0,
            layout_locked: false,
            ui_scale: 1.0,
        }
    }
}

fn merge_json(base: &mut Value, overlay: Value) {
    match (base, overlay) {
        (Value::Object(base_map), Value::Object(overlay_map)) => {
            for (key, value) in overlay_map {
                if let Some(existing) = base_map.get_mut(&key) {
                    merge_json(existing, value);
                } else {
                    base_map.insert(key, value);
                }
            }
        }
        (base, overlay) => *base = overlay,
    }
}

impl AppSettings {
    pub fn validate(&self) -> AppResult<()> {
        if !["id", "en"].contains(&self.language.as_str()) {
            return Err(AppError::msg("Bahasa antarmuka tidak didukung."));
        }
        if !["dark", "light"].contains(&self.theme.as_str()) {
            return Err(AppError::msg("Tema tidak dikenal."));
        }
        if !["economy", "balanced", "high"].contains(&self.performance_mode.as_str()) {
            return Err(AppError::msg("Mode performa tidak dikenal."));
        }
        if !["comfortable", "compact"].contains(&self.density.as_str()) {
            return Err(AppError::msg("Densitas antarmuka tidak dikenal."));
        }
        if !["auto", "16:9", "4:3"].contains(&self.output_aspect.as_str()) {
            return Err(AppError::msg("Rasio output harus auto, 16:9, atau 4:3."));
        }
        if !(0.0..=15.0).contains(&self.safe_margin_pct) {
            return Err(AppError::msg("Safe margin harus antara 0% dan 15%."));
        }
        if !(1.0..=1.75).contains(&self.ui_scale) {
            return Err(AppError::msg("Skala antarmuka harus antara 100% dan 175%."));
        }
        if self.auto_fit_min_px < 12 || self.auto_fit_min_px > 120 {
            return Err(AppError::msg(
                "Ukuran minimum auto-fit harus antara 12 dan 120 px.",
            ));
        }
        if self.transition.duration_ms > 5000 {
            return Err(AppError::msg("Durasi transisi maksimal 5000 ms."));
        }
        if !["cut", "fade"].contains(&self.transition.kind.as_str()) {
            return Err(AppError::msg("Jenis transisi tidak dikenal."));
        }
        if !["add_and_preview", "immediate_live"].contains(&self.double_click_action.as_str()) {
            return Err(AppError::msg("Aksi klik ganda resource tidak dikenal."));
        }
        if !(0.0..=1.0).contains(&self.master_volume) {
            return Err(AppError::msg("Volume utama harus antara 0 dan 1."));
        }
        if !(1..=100).contains(&self.max_backup_count) {
            return Err(AppError::msg(
                "Jumlah backup maksimum harus antara 1 dan 100.",
            ));
        }
        if self
            .logo_path
            .as_deref()
            .is_some_and(|p| p.trim().is_empty())
        {
            return Err(AppError::msg("Path logo tidak valid."));
        }
        self.song_style.validate().map_err(AppError::msg)?;
        self.scripture_style.validate().map_err(AppError::msg)?;
        if !crate::models::is_valid_color(&self.default_background_color) {
            return Err(AppError::msg(
                "Warna latar default tidak valid. Gunakan format #RRGGBB.",
            ));
        }
        Ok(())
    }
}

pub fn load(conn: &Connection) -> AppResult<AppSettings> {
    let default = AppSettings::default();
    let mut value = serde_json::to_value(&default)?;
    if let Some(raw) = db::get_setting(conn, SETTINGS_KEY)? {
        if let Ok(stored) = serde_json::from_str::<Value>(&raw) {
            merge_json(&mut value, stored);
        }
    }
    let settings: AppSettings = serde_json::from_value(value).map_err(|e| {
        AppError::msg(format!(
            "Pengaturan aplikasi tidak dapat dibaca: {e}. Pengaturan bawaan digunakan."
        ))
    })?;
    Ok(settings)
}

pub fn save(conn: &Connection, settings: &AppSettings) -> AppResult<AppSettings> {
    settings.validate()?;
    let json = serde_json::to_string(settings)?;
    db::put_setting(conn, SETTINGS_KEY, &json)?;
    Ok(settings.clone())
}

pub fn is_session_active(conn: &Connection) -> AppResult<bool> {
    Ok(db::get_setting(conn, SESSION_ACTIVE_KEY)?
        .map(|v| v == "true")
        .unwrap_or(false))
}

pub fn set_session_active(conn: &Connection, active: bool) -> AppResult<()> {
    db::put_setting(
        conn,
        SESSION_ACTIVE_KEY,
        if active { "true" } else { "false" },
    )
}

pub fn active_schedule_id(conn: &Connection) -> AppResult<Option<String>> {
    Ok(db::get_setting(conn, ACTIVE_SCHEDULE_KEY)?
        .and_then(|raw| serde_json::from_str::<String>(&raw).ok()))
}

pub fn set_active_schedule_id(conn: &Connection, id: Option<&str>) -> AppResult<()> {
    let raw = serde_json::to_string(&id)?;
    db::put_setting(conn, ACTIVE_SCHEDULE_KEY, &raw)?;
    Ok(())
}

pub fn load_window_geometry(conn: &Connection) -> AppResult<WindowGeometry> {
    Ok(db::get_setting(conn, WINDOW_GEOMETRY_KEY)?
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default())
}

pub fn save_window_geometry(conn: &Connection, geometry: &WindowGeometry) -> AppResult<()> {
    let raw = serde_json::to_string(geometry)?;
    db::put_setting(conn, WINDOW_GEOMETRY_KEY, &raw)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use tempfile::tempdir;

    fn conn() -> (tempfile::TempDir, Connection) {
        let dir = tempdir().unwrap();
        let mut conn = db::open(&dir.path().join("t.db")).unwrap();
        db::migrate(&mut conn).unwrap();
        (dir, conn)
    }

    #[test]
    fn live_preferences_preserve_old_settings_and_round_trip_all_modes() {
        let (dir, conn) = conn();
        db::put_setting(&conn, SETTINGS_KEY, r#"{"theme":"light"}"#).unwrap();
        let mut value = serde_json::to_value(load(&conn).unwrap()).unwrap();
        assert_eq!(value["performanceMode"], "balanced");
        assert_eq!(value["clearOnSlideChange"], false);
        value["clearOnSlideChange"] = true.into();
        for mode in ["economy", "high", "balanced"] {
            value["performanceMode"] = mode.into();
            save(&conn, &serde_json::from_value(value.clone()).unwrap()).unwrap();
            let reopened = db::open(&dir.path().join("t.db")).unwrap();
            let saved = serde_json::to_value(load(&reopened).unwrap()).unwrap();
            assert_eq!(saved, value);
        }
        value["performanceMode"] = "unknown".into();
        assert!(save(&conn, &serde_json::from_value(value).unwrap()).is_err());
    }

    #[test]
    fn operator_palette_and_motion_survive_reopen_and_legacy_settings() {
        let (_dir, conn) = conn();
        db::put_setting(&conn, SETTINGS_KEY, r#"{"theme":"light"}"#).unwrap();
        let settings = load(&conn).unwrap();
        let mut value = serde_json::to_value(settings).unwrap();
        assert_eq!(value["operatorPalette"], "anggur");
        assert_eq!(value["movingGradient"], true);
        value["operatorPalette"] = "samudra".into();
        value["movingGradient"] = false.into();
        save(&conn, &serde_json::from_value(value).unwrap()).unwrap();
        let saved = serde_json::to_value(load(&conn).unwrap()).unwrap();
        assert_eq!(saved["theme"], "light");
        assert_eq!(saved["operatorPalette"], "samudra");
        assert_eq!(saved["movingGradient"], false);
    }

    #[test]
    fn defaults_are_serializable_and_valid() {
        let settings = AppSettings::default();
        settings.validate().unwrap();
        let json = serde_json::to_string(&settings).unwrap();
        let parsed: AppSettings = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.language, "id");
        assert_eq!(parsed.song_style.font_family, "Segoe UI");
        assert!(!parsed.layout_locked);
        assert!((parsed.ui_scale - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn stored_settings_merge_with_defaults() {
        let (_dir, conn) = conn();
        db::put_setting(
            &conn,
            SETTINGS_KEY,
            r#"{"theme":"light","songStyle":{"fontSizePx":80}}"#,
        )
        .unwrap();
        let settings = load(&conn).unwrap();
        assert_eq!(settings.theme, "light");
        assert_eq!(settings.song_style.font_size_px, 80);
        assert_eq!(settings.song_style.font_family, "Segoe UI");
        assert_eq!(settings.safe_margin_pct, 5.0);
    }

    #[test]
    fn rejects_invalid_settings() {
        let (_dir, conn) = conn();
        let settings = AppSettings {
            safe_margin_pct: 40.0,
            ..Default::default()
        };
        assert!(save(&conn, &settings).is_err());
        let settings = AppSettings {
            safe_margin_pct: 4.0,
            default_background_color: "notacolor".into(),
            ..Default::default()
        };
        assert!(save(&conn, &settings).is_err());
    }

    #[test]
    fn active_schedule_setting_roundtrip() {
        let (_dir, conn) = conn();
        set_active_schedule_id(&conn, Some("abc")).unwrap();
        assert_eq!(active_schedule_id(&conn).unwrap().as_deref(), Some("abc"));
    }
}
