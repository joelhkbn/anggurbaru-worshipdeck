use serde::{Deserialize, Serialize};

pub const SLIDE_TAGS: &[&str] = &[
    "intro",
    "verse",
    "pre_chorus",
    "chorus",
    "bridge",
    "tag",
    "ending",
    "slide",
    "custom",
];

pub const FONT_FAMILIES: &[&str] = &[
    "Segoe UI",
    "Arial",
    "Georgia",
    "Times New Roman",
    "Verdana",
    "Tahoma",
    "Trebuchet MS",
    "Courier New",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextVAlign {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyleOverride {
    pub font_family: Option<String>,
    pub font_size_px: Option<u32>,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    pub color: Option<String>,
    pub outline: Option<bool>,
    pub shadow: Option<bool>,
    pub align: Option<TextAlign>,
    pub valign: Option<TextVAlign>,
    pub background_color: Option<String>,
}

impl TextStyleOverride {
    pub fn validate(&self) -> Result<(), String> {
        if let Some(family) = &self.font_family {
            if family.trim().is_empty()
                || family.len() > 80
                || !FONT_FAMILIES
                    .iter()
                    .any(|f| f.eq_ignore_ascii_case(family.trim()))
            {
                return Err(format!("Jenis huruf tidak didukung: {family}"));
            }
        }
        if let Some(size) = self.font_size_px {
            if !(12..=400).contains(&size) {
                return Err("Ukuran huruf harus antara 12 dan 400 px.".into());
            }
        }
        for color in [&self.color, &self.background_color].into_iter().flatten() {
            if !is_valid_color(color) {
                return Err(format!(
                    "Warna tidak valid: {color}. Gunakan format #RRGGBB."
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextStyle {
    pub font_family: String,
    pub font_size_px: u32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub color: String,
    pub outline: bool,
    pub shadow: bool,
    pub align: TextAlign,
    pub valign: TextVAlign,
    pub background_color: Option<String>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_family: "Segoe UI".into(),
            font_size_px: 64,
            bold: false,
            italic: false,
            underline: false,
            color: "#FFFFFF".into(),
            outline: true,
            shadow: false,
            align: TextAlign::Center,
            valign: TextVAlign::Middle,
            background_color: None,
        }
    }
}

impl TextStyle {
    pub fn with_overrides(&self, o: &TextStyleOverride) -> Self {
        let mut next = self.clone();
        if let Some(v) = &o.font_family {
            next.font_family = v.clone();
        }
        if let Some(v) = o.font_size_px {
            next.font_size_px = v;
        }
        if let Some(v) = o.bold {
            next.bold = v;
        }
        if let Some(v) = o.italic {
            next.italic = v;
        }
        if let Some(v) = o.underline {
            next.underline = v;
        }
        if let Some(v) = &o.color {
            next.color = v.clone();
        }
        if let Some(v) = o.outline {
            next.outline = v;
        }
        if let Some(v) = o.shadow {
            next.shadow = v;
        }
        if let Some(v) = o.align {
            next.align = v;
        }
        if let Some(v) = o.valign {
            next.valign = v;
        }
        if let Some(v) = &o.background_color {
            next.background_color = Some(v.clone());
        }
        next
    }

    pub fn validate(&self) -> Result<(), String> {
        let o = TextStyleOverride {
            font_family: Some(self.font_family.clone()),
            font_size_px: Some(self.font_size_px),
            bold: None,
            italic: None,
            underline: None,
            color: Some(self.color.clone()),
            outline: None,
            shadow: None,
            align: None,
            valign: None,
            background_color: self.background_color.clone(),
        };
        o.validate()
    }
}

pub fn is_valid_color(color: &str) -> bool {
    let value = color.trim();
    let Some(hex) = value.strip_prefix('#') else {
        return false;
    };
    (hex.len() == 6 || hex.len() == 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongSlide {
    pub id: String,
    pub position: i64,
    pub tag_type: String,
    pub tag_label: String,
    pub content: String,
    pub style: TextStyleOverride,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongSlideInput {
    pub tag_type: String,
    pub tag_label: String,
    pub content: String,
    #[serde(default)]
    pub style: TextStyleOverride,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Song {
    pub id: String,
    pub title: String,
    pub alt_title: Option<String>,
    pub author: Option<String>,
    pub copyright: Option<String>,
    pub ccli_license: Option<String>,
    pub ccli_song_no: Option<String>,
    pub song_number: Option<String>,
    pub notes: Option<String>,
    pub style: TextStyleOverride,
    pub favorite: bool,
    pub created_at: String,
    pub updated_at: String,
    pub slides: Vec<SongSlide>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongInput {
    pub title: String,
    pub alt_title: Option<String>,
    pub author: Option<String>,
    pub copyright: Option<String>,
    pub ccli_license: Option<String>,
    pub ccli_song_no: Option<String>,
    pub song_number: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub style: TextStyleOverride,
    #[serde(default)]
    pub favorite: bool,
    pub slides: Vec<SongSlideInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct SongFilter {
    pub search: Option<String>,
    pub favorites_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotSlide {
    pub content: String,
    pub tag_type: String,
    pub tag_label: String,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub style: TextStyleOverride,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SongItemSnapshot {
    pub song_id: Option<String>,
    pub title: String,
    pub slides: Vec<SnapshotSlide>,
    #[serde(default)]
    pub style: TextStyleOverride,
    #[serde(default = "default_true")]
    pub show_labels: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptureVerseData {
    pub chapter: i64,
    pub verse: i64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptureItemSnapshot {
    pub version_code: String,
    pub version_name: String,
    pub reference: String,
    pub show_reference: bool,
    pub split_mode: String,
    #[serde(default)]
    pub verses_per_slide: u32,
    pub verses: Vec<ScriptureVerseData>,
    pub slides: Vec<SnapshotSlide>,
    #[serde(default)]
    pub style: TextStyleOverride,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaItemSnapshot {
    pub asset_id: Option<String>,
    pub name: String,
    pub kind: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub managed: bool,
    pub mime: Option<String>,
    pub duration_ms: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub sha256: Option<String>,
    pub fit: String,
    pub loop_playback: bool,
    pub volume: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlankItemSnapshot {
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogoItemSnapshot {
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ItemSnapshot {
    Song(SongItemSnapshot),
    Scripture(ScriptureItemSnapshot),
    Media(MediaItemSnapshot),
    Blank(BlankItemSnapshot),
    Logo(LogoItemSnapshot),
}

impl ItemSnapshot {
    pub fn item_type(&self) -> &'static str {
        match self {
            ItemSnapshot::Song(_) => "song",
            ItemSnapshot::Scripture(_) => "scripture",
            ItemSnapshot::Media(_) => "media",
            ItemSnapshot::Blank(_) => "blank",
            ItemSnapshot::Logo(_) => "logo",
        }
    }

    pub fn title(&self) -> &str {
        match self {
            ItemSnapshot::Song(s) => &s.title,
            ItemSnapshot::Scripture(s) => &s.reference,
            ItemSnapshot::Media(s) => &s.name,
            ItemSnapshot::Blank(s) => &s.label,
            ItemSnapshot::Logo(s) => &s.label,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        match self {
            ItemSnapshot::Song(s) => {
                if s.title.trim().is_empty() {
                    return Err("Judul lagu pada item tidak boleh kosong.".into());
                }
                if s.slides.is_empty() {
                    return Err("Item lagu harus memiliki minimal satu slide.".into());
                }
                if s.slides.len() > 500 {
                    return Err("Item lagu melebihi 500 slide.".into());
                }
                s.style.validate()?;
                for slide in &s.slides {
                    if slide.content.len() > 20000 {
                        return Err("Isi slide terlalu panjang (maksimal 20.000 karakter).".into());
                    }
                    slide.style.validate()?;
                }
            }
            ItemSnapshot::Scripture(s) => {
                if s.reference.trim().is_empty() {
                    return Err("Referensi ayat tidak boleh kosong.".into());
                }
                if s.slides.is_empty() {
                    return Err("Item ayat harus memiliki minimal satu slide.".into());
                }
                s.style.validate()?;
                for slide in &s.slides {
                    slide.style.validate()?;
                }
            }
            ItemSnapshot::Media(s) => {
                if s.path.trim().is_empty() {
                    return Err("Path media pada item tidak boleh kosong.".into());
                }
                if !["image", "video", "audio"].contains(&s.kind.as_str()) {
                    return Err("Jenis media tidak dikenal.".into());
                }
            }
            ItemSnapshot::Blank(_) | ItemSnapshot::Logo(_) => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemAudioSnapshot {
    pub asset_id: Option<String>,
    pub name: String,
    pub path: String,
    pub managed: bool,
    pub mime: Option<String>,
    pub sha256: Option<String>,
    pub duration_ms: Option<i64>,
    pub volume: f32,
    pub muted: bool,
    pub loop_playback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleItem {
    pub id: String,
    pub schedule_id: String,
    pub position: i64,
    pub item_type: String,
    pub resource_id: Option<String>,
    pub snapshot: ItemSnapshot,
    pub background_id: Option<String>,
    pub background_snapshot: Option<ResolvedBackground>,
    pub background_is_auto: bool,
    pub notes: Option<String>,
    pub audio: Option<ItemAudioSnapshot>,
    pub audio_volume: f32,
    pub audio_muted: bool,
    pub audio_loop: bool,
    pub resource_status: String,
    pub missing_paths: Vec<String>,
    pub load_warning: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleSummary {
    pub id: String,
    pub title: String,
    pub service_date: Option<String>,
    pub operator: Option<String>,
    pub notes: Option<String>,
    pub is_draft: bool,
    pub item_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: String,
    pub title: String,
    pub service_date: Option<String>,
    pub operator: Option<String>,
    pub notes: Option<String>,
    pub file_path: Option<String>,
    pub is_draft: bool,
    pub created_at: String,
    pub updated_at: String,
    pub items: Vec<ScheduleItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct SchedulePatch {
    pub title: Option<String>,
    pub service_date: Option<String>,
    pub operator: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaAsset {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub source_path: Option<String>,
    pub managed_path: Option<String>,
    pub path: String,
    pub managed: bool,
    pub mime: Option<String>,
    pub duration_ms: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub sha256: Option<String>,
    pub thumbnail_path: Option<String>,
    pub missing: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct MediaFilter {
    pub search: Option<String>,
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaImportError {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaImportReport {
    pub assets: Vec<MediaAsset>,
    pub warnings: Vec<String>,
    pub errors: Vec<MediaImportError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gradient {
    pub angle_deg: i32,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedBackground {
    pub id: Option<String>,
    pub name: String,
    pub kind: String,
    pub color: Option<String>,
    pub gradient: Option<Gradient>,
    pub asset_path: Option<String>,
    pub asset_managed: bool,
    pub mime: Option<String>,
    pub fit: String,
    pub sha256: Option<String>,
}

impl Default for ResolvedBackground {
    fn default() -> Self {
        Self {
            id: None,
            name: "Latar global".into(),
            kind: "color".into(),
            color: Some("#101322".into()),
            gradient: None,
            asset_path: None,
            asset_managed: false,
            mime: None,
            fit: "cover".into(),
            sha256: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Background {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub asset_id: Option<String>,
    pub color: Option<String>,
    pub gradient: Option<Gradient>,
    pub fit: String,
    pub is_global_default: bool,
    pub asset_path: Option<String>,
    pub stored_asset_path: Option<String>,
    pub asset_managed: bool,
    pub sha256: Option<String>,
    pub missing: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundInput {
    pub name: String,
    pub kind: String,
    pub asset_id: Option<String>,
    pub color: Option<String>,
    pub gradient: Option<Gradient>,
    pub fit: String,
    pub is_global_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BibleVersionSummary {
    pub id: String,
    pub code: String,
    pub name: String,
    pub language: String,
    pub copyright: String,
    pub license: String,
    pub source: String,
    pub imported_at: String,
    pub book_count: i64,
    pub verse_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BibleBook {
    pub id: String,
    pub version_id: String,
    pub book_code: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub canon_order: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BibleVerseDisplay {
    pub book_code: String,
    pub book_name: String,
    pub chapter: i64,
    pub verse: i64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptureResult {
    pub version_id: String,
    pub version_code: String,
    pub version_name: String,
    pub reference: String,
    pub verses: Vec<BibleVerseDisplay>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertMessage {
    pub id: String,
    pub text: String,
    pub category: String,
    pub priority: i64,
    pub display_mode: String,
    pub private_stage_only: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlertInput {
    pub text: String,
    pub category: String,
    pub priority: i64,
    pub display_mode: String,
    pub private_stage_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveAlert {
    pub id: String,
    pub text: String,
    pub category: String,
    pub priority: i64,
    pub display_mode: String,
    pub private_stage_only: bool,
    pub showed_at: String,
}

impl From<&AlertMessage> for ActiveAlert {
    fn from(value: &AlertMessage) -> Self {
        Self {
            id: value.id.clone(),
            text: value.text.clone(),
            category: value.category.clone(),
            priority: value.priority,
            display_mode: value.display_mode.clone(),
            private_stage_only: value.private_stage_only,
            showed_at: crate::error::now_iso(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub key: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub scale_factor: f64,
    pub is_primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupRecord {
    pub id: String,
    pub path: String,
    pub created_at: String,
    pub size_bytes: i64,
    pub checksum: Option<String>,
    pub status: String,
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupInfo {
    pub previous_session_crashed: bool,
    pub draft_schedule_id: Option<String>,
    pub draft_schedule_title: Option<String>,
    pub active_schedule_id: Option<String>,
    pub data_paths: crate::paths::DataPathsInfo,
    pub app_version: String,
    pub schema_version: i64,
    pub integrity_issues: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub imported: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingAsset {
    pub item_id: String,
    pub item_title: String,
    pub path: String,
    pub kind: String,
    pub sha256: Option<String>,
    pub file_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleCheckIssue {
    pub item_id: Option<String>,
    pub item_position: Option<i64>,
    pub item_title: Option<String>,
    pub item_type: Option<String>,
    pub severity: String,
    pub code: String,
    pub message: String,
    pub path: Option<String>,
    pub file_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleCheckReport {
    pub schedule_id: String,
    pub item_count: usize,
    pub issues: Vec<ScheduleCheckIssue>,
    pub error_count: usize,
    pub warning_count: usize,
    pub info_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddItemResult {
    pub schedule: Schedule,
    pub item_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkRelinkReport {
    pub relinked: usize,
    pub remaining: Vec<MissingAsset>,
    pub warnings: Vec<String>,
    pub schedule: Schedule,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectExportOptions {
    pub schedule_id: String,
    pub target_path: String,
    pub pack_media: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectImportOptions {
    pub source_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectExportReport {
    pub path: String,
    pub packed_assets: usize,
    pub missing_assets: Vec<String>,
    pub warnings: Vec<String>,
    pub file_size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectImportReport {
    pub schedule_id: String,
    pub title: String,
    pub item_count: usize,
    pub extracted_assets: usize,
    pub missing_assets: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryExportReport {
    pub path: String,
    pub size_bytes: u64,
    pub song_count: i64,
    pub media_count: i64,
    pub bible_version_count: i64,
    pub schedule_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryImportReport {
    pub pre_restore_backup: Option<String>,
    pub warnings: Vec<String>,
    pub restart_recommended: bool,
}
