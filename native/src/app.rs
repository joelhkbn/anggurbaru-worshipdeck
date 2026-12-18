use crate::assets::{ImageStore, VideoTexture};
use crate::media::{MediaEvent, MediaPlayer, PlayerStatus};
use crate::platform;
use crate::theme::{self, Theme};
use crate::workspace;
use eframe::egui;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use worship_core::easyworship::{EasyWorshipLibrary, EasyWorshipSchedule};
use worship_core::models::*;
use worship_core::paths::DataPaths;
use worship_core::presentation::{ControlSnapshot, OutputMode, PresentedView};
use worship_core::scripture::{
    BibleChapterView, BibleMetadata, EwbPreview, ScriptureSearch, ScriptureSearchMatch,
};
use worship_core::service::WorshipService;
use worship_core::settings::AppSettings;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResourceTab {
    Songs,
    Scriptures,
    Media,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum LiveBrowserTab {
    #[default]
    Monitor,
    Backgrounds,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
    pub until: Instant,
}

fn live_needs_schedule_reload(
    cached_schedule: Option<&str>,
    active_schedule: Option<&str>,
) -> bool {
    cached_schedule != active_schedule
}

#[cfg(test)]
mod live_update_tests {
    use super::live_needs_schedule_reload;

    #[test]
    fn live_navigation_reuses_the_loaded_schedule() {
        assert!(!live_needs_schedule_reload(Some("ibadah"), Some("ibadah")));
        assert!(!live_needs_schedule_reload(None, None));
        assert!(live_needs_schedule_reload(Some("ibadah"), Some("lain")));
        assert!(live_needs_schedule_reload(None, Some("ibadah")));
        assert!(live_needs_schedule_reload(Some("ibadah"), None));
    }
}

pub struct NewScheduleForm {
    pub title: String,
    pub service_date: String,
    pub operator: String,
    pub notes: String,
}

pub struct SettingsDraft {
    pub settings: AppSettings,
    pub logo_path: String,
}

pub struct SongEditorForm {
    pub editing_id: Option<String>,
    pub title: String,
    pub alt_title: String,
    pub author: String,
    pub copyright: String,
    pub ccli_license: String,
    pub ccli_song_no: String,
    pub song_number: String,
    pub notes: String,
    pub favorite: bool,
    pub lyrics: String,
    pub style: TextStyle,
    pub existing_slide_styles: Vec<TextStyleOverride>,
    pub allow_duplicate: bool,
    pub error: Option<String>,
}

impl SongEditorForm {
    pub fn new(settings: &AppSettings) -> Self {
        Self {
            editing_id: None,
            title: String::new(),
            alt_title: String::new(),
            author: String::new(),
            copyright: String::new(),
            ccli_license: String::new(),
            ccli_song_no: String::new(),
            song_number: String::new(),
            notes: String::new(),
            favorite: false,
            lyrics: "[Verse 1]\n".into(),
            style: settings.song_style.clone(),
            existing_slide_styles: Vec::new(),
            allow_duplicate: false,
            error: None,
        }
    }

    pub fn from_song(settings: &AppSettings, song: &Song) -> Self {
        let mut lyrics = String::new();
        for (index, slide) in song.slides.iter().enumerate() {
            let label = if slide.tag_label.trim().is_empty() {
                format!("Bagian {}", index + 1)
            } else {
                slide.tag_label.clone()
            };
            lyrics.push('[');
            lyrics.push_str(&label);
            lyrics.push_str("]\n");
            lyrics.push_str(&slide.content);
            lyrics.push_str("\n\n");
        }
        if lyrics.trim().is_empty() {
            lyrics.push_str("[Verse 1]\n");
        }
        Self {
            editing_id: Some(song.id.clone()),
            title: song.title.clone(),
            alt_title: song.alt_title.clone().unwrap_or_default(),
            author: song.author.clone().unwrap_or_default(),
            copyright: song.copyright.clone().unwrap_or_default(),
            ccli_license: song.ccli_license.clone().unwrap_or_default(),
            ccli_song_no: song.ccli_song_no.clone().unwrap_or_default(),
            song_number: song.song_number.clone().unwrap_or_default(),
            notes: song.notes.clone().unwrap_or_default(),
            favorite: song.favorite,
            lyrics,
            style: settings.song_style.with_overrides(&song.style),
            existing_slide_styles: song.slides.iter().map(|s| s.style.clone()).collect(),
            allow_duplicate: false,
            error: None,
        }
    }

    pub fn to_input(&self) -> Option<SongInput> {
        if self.title.trim().is_empty() {
            return None;
        }
        let mut slides = WorshipService::parse_lyrics(&self.lyrics);
        if slides.is_empty() {
            return None;
        }
        for (index, slide) in slides.iter_mut().enumerate() {
            if let Some(style) = self.existing_slide_styles.get(index) {
                slide.style = style.clone();
            }
        }
        Some(SongInput {
            title: self.title.trim().to_string(),
            alt_title: non_empty(&self.alt_title),
            author: non_empty(&self.author),
            copyright: non_empty(&self.copyright),
            ccli_license: non_empty(&self.ccli_license),
            ccli_song_no: non_empty(&self.ccli_song_no),
            song_number: non_empty(&self.song_number),
            notes: non_empty(&self.notes),
            style: style_to_override(&self.style),
            favorite: self.favorite,
            slides,
        })
    }
}

fn non_empty(value: &str) -> Option<String> {
    Some(value.trim().to_string()).filter(|text| !text.is_empty())
}

fn style_to_override(style: &TextStyle) -> TextStyleOverride {
    TextStyleOverride {
        font_family: Some(style.font_family.clone()),
        font_size_px: Some(style.font_size_px),
        bold: Some(style.bold),
        italic: Some(style.italic),
        underline: Some(style.underline),
        color: Some(style.color.clone()),
        outline: Some(style.outline),
        shadow: Some(style.shadow),
        align: Some(style.align),
        valign: Some(style.valign),
        background_color: style.background_color.clone(),
    }
}

pub struct EasyWorshipImportForm {
    pub path: String,
    pub preview: Option<EasyWorshipLibrary>,
    pub confirmed: bool,
    pub skip_duplicates: bool,
    pub error: Option<String>,
}

impl EasyWorshipImportForm {
    pub fn new() -> Self {
        Self {
            path: String::new(),
            preview: None,
            confirmed: false,
            skip_duplicates: true,
            error: None,
        }
    }
}

pub struct EasyWorshipScheduleImportForm {
    pub path: String,
    pub preview: Option<EasyWorshipSchedule>,
    pub confirmed: bool,
    pub reuse_existing: bool,
    pub error: Option<String>,
}

impl EasyWorshipScheduleImportForm {
    pub fn new() -> Self {
        Self {
            path: String::new(),
            preview: None,
            confirmed: false,
            reuse_existing: true,
            error: None,
        }
    }
}

pub struct EasyWorshipBibleImportForm {
    pub path: String,
    pub preview: Option<EwbPreview>,
    pub code: String,
    pub name: String,
    pub language: String,
    pub copyright: String,
    pub license: String,
    pub source: String,
    pub confirmed: bool,
    pub error: Option<String>,
}

impl EasyWorshipBibleImportForm {
    pub fn new() -> Self {
        Self {
            path: String::new(),
            preview: None,
            code: String::new(),
            name: String::new(),
            language: String::new(),
            copyright: String::new(),
            license: String::new(),
            source: String::new(),
            confirmed: false,
            error: None,
        }
    }

    pub fn metadata(&self) -> BibleMetadata {
        BibleMetadata {
            code: self.code.clone(),
            name: self.name.clone(),
            language: self.language.clone(),
            copyright: self.copyright.clone(),
            license: self.license.clone(),
            source: self.source.clone(),
        }
    }
}

pub struct ScheduleInfoForm {
    pub id: String,
    pub title: String,
    pub service_date: String,
    pub operator: String,
    pub notes: String,
}

pub struct ItemSettingsForm {
    pub item_id: String,
    pub title: String,
    pub item_type: String,
    pub notes: String,
    pub background_id: Option<String>,
    pub audio_id: Option<String>,
    pub audio_volume: f32,
    pub audio_muted: bool,
    pub audio_loop: bool,
}

pub struct BackgroundForm {
    pub editing_id: Option<String>,
    pub name: String,
    pub kind: String,
    pub color: String,
    pub gradient_from: String,
    pub gradient_to: String,
    pub gradient_angle: i32,
    pub fit: String,
    pub asset_id: Option<String>,
    pub is_global_default: bool,
}

impl BackgroundForm {
    pub fn new() -> Self {
        Self {
            editing_id: None,
            name: "Latar Baru".into(),
            kind: "color".into(),
            color: "#101322".into(),
            gradient_from: "#0f1120".into(),
            gradient_to: "#3a2448".into(),
            gradient_angle: 135,
            fit: "cover".into(),
            asset_id: None,
            is_global_default: false,
        }
    }

    pub fn from_background(background: &Background) -> Self {
        Self {
            editing_id: Some(background.id.clone()),
            name: background.name.clone(),
            kind: background.kind.clone(),
            color: background.color.clone().unwrap_or_else(|| "#101322".into()),
            gradient_from: background
                .gradient
                .as_ref()
                .map(|g| g.from.clone())
                .unwrap_or_else(|| "#0f1120".into()),
            gradient_to: background
                .gradient
                .as_ref()
                .map(|g| g.to.clone())
                .unwrap_or_else(|| "#3a2448".into()),
            gradient_angle: background
                .gradient
                .as_ref()
                .map(|g| g.angle_deg)
                .unwrap_or(135),
            fit: background.fit.clone(),
            asset_id: background.asset_id.clone(),
            is_global_default: background.is_global_default,
        }
    }

    pub fn to_input(&self) -> BackgroundInput {
        let gradient = (self.kind == "gradient").then(|| Gradient {
            angle_deg: self.gradient_angle,
            from: self.gradient_from.clone(),
            to: self.gradient_to.clone(),
        });
        BackgroundInput {
            name: self.name.trim().to_string(),
            kind: self.kind.clone(),
            asset_id: if matches!(self.kind.as_str(), "image" | "video") {
                self.asset_id.clone()
            } else {
                None
            },
            color: (self.kind == "color").then(|| self.color.clone()),
            gradient,
            fit: self.fit.clone(),
            is_global_default: self.is_global_default,
        }
    }
}

pub enum Dialog {
    None,
    Schedules,
    NewSchedule(NewScheduleForm),
    ScheduleInfo(ScheduleInfoForm),
    ConfirmScheduleDelete {
        id: String,
        title: String,
    },
    ConfirmItemDelete {
        id: String,
        title: String,
    },
    ConfirmItemsDelete {
        ids: Vec<String>,
        count: usize,
    },
    ConfirmBackgroundsDelete {
        ids: Vec<String>,
        count: usize,
    },
    SongEditor(SongEditorForm),
    ConfirmSongDelete {
        id: String,
        title: String,
    },
    ItemSettings(ItemSettingsForm),
    BackgroundEditor(BackgroundForm),
    ConfirmBackgroundDelete {
        id: String,
        title: String,
    },
    ConfirmMediaDelete {
        id: String,
        name: String,
    },
    ConfirmAlertsClear,
    ConfirmAlertDelete {
        id: String,
        name: String,
    },
    ConfirmLibraryRestore {
        path: String,
    },
    ConfirmBibleVersionDelete {
        id: String,
        name: String,
    },
    Alerts,
    ImportBible {
        path: String,
        confirmed: bool,
        error: Option<String>,
    },
    EasyWorshipImport(EasyWorshipImportForm),
    EasyWorshipScheduleImport(EasyWorshipScheduleImportForm),
    EasyWorshipBibleImport(EasyWorshipBibleImportForm),
    BibleAttribution,
    BibleCompare,
    Settings(Box<SettingsDraft>),
    Check {
        report: ScheduleCheckReport,
        screens: crate::dialogs::ScreenCheck,
    },
    About,
    Shortcuts,
    Guide {
        query: String,
        selected: usize,
    },
}

pub enum AppAction {
    SaveSchedule,
    CreateSchedule {
        title: String,
        service_date: Option<String>,
        operator: Option<String>,
        notes: Option<String>,
    },
    OpenSchedule(String),
    DeleteSchedule(String),
    AddSong(String),
    AddScripture,
    PreviewScripture,
    PreviewSong(String),
    PreviewMedia(String),
    AddMedia(String),
    AddBlank,
    AddLogo,
    PreviewItem(String),
    DuplicateItem(String),
    MoveItem {
        id: String,
        delta: i32,
    },
    DeleteItem(String),
    DeleteItems(Vec<String>),
    DeleteBackgrounds(Vec<String>),
    GoLive,
    StopLive,
    GoLiveItem(String),
    NextItem,
    PreviousItem,
    NextSlide,
    PreviousSlide,
    FirstSlide,
    LastSlide,
    JumpSection(String),
    JumpSlide(usize),
    BulkRelink {
        schedule_id: String,
        folder: String,
    },
    ExportSongsJson {
        target_path: String,
        song_ids: Vec<String>,
    },
    ImportSongsJson {
        source_path: String,
        duplicate_policy: String,
    },
    SetMode(OutputMode),
    CheckSchedule,
    UpdateScheduleInfo(Box<ScheduleInfoForm>),
    SaveNewSong(Box<SongInput>, bool),
    SaveSong(String, Box<SongInput>),
    DeleteSong(String),
    SetSongFavorite(String, bool),
    SaveItemSettings(Box<ItemSettingsForm>),
    ResetItemBackground(String),
    RelinkItem {
        item_id: String,
        target: String,
        new_path: String,
    },
    SaveBackground(Option<String>, Box<BackgroundInput>),
    DeleteBackground(String),
    DeleteMedia(String),
    ImportBible(String),
    ImportEasyWorship {
        songs: Vec<SongInput>,
        skip_duplicates: bool,
    },
    ImportEasyWorshipSchedule {
        path: String,
        reuse_existing: bool,
        confirmed: bool,
    },
    ImportEasyWorshipBible {
        path: String,
        metadata: BibleMetadata,
        confirmed: bool,
    },
    ImportProject(String),
    ExportProject {
        schedule_id: String,
        target_path: String,
    },
    ExportScheduleRundown {
        schedule_id: String,
        target_path: String,
        format: String,
    },
    ImportLibrary(String),
    ExportLibrary(String),
    SaveItemToLibrary(String),
    ImportMedia,
    ImportBackgrounds,
    SetGlobalBackground(String),
    SetVjBackground(String),
    SetPreviewBackground(Option<String>),
    ClearVj,
    SaveSettings(Box<AppSettings>),
    SaveTransition(worship_core::settings::TransitionSettings),
    LocateItem(String),
    OpenDataFolder,
    Quit,
}

pub struct NativeApp {
    pub theme: Theme,
    pub service: Option<WorshipService>,
    pub fatal: Option<String>,
    pub settings: AppSettings,
    pub startup: Option<StartupInfo>,
    pub monitors: Vec<MonitorInfo>,
    pub data_paths: Option<DataPaths>,

    pub schedule: Option<Schedule>,
    pub schedule_list: Vec<ScheduleSummary>,
    pub selected_item_id: Option<String>,
    pub schedule_selection: Vec<String>,
    pub schedule_anchor: Option<String>,
    /// Schedule row that should be scrolled into view on the next frame
    /// (set after adding/duplicating an item so the operator sees it).
    pub schedule_scroll_to: Option<String>,
    pub control: Option<Arc<ControlSnapshot>>,
    pub live_notes: Option<String>,
    pub mobile_remote: crate::mobile_remote::MobileRemote,

    pub resource_tab: ResourceTab,
    pub live_browser_tab: LiveBrowserTab,
    pub preview_slide_display: workspace::SlideDisplay,
    pub live_slide_display: workspace::SlideDisplay,
    pub vj_one_click: bool,
    pub songs: Vec<Song>,
    pub song_search: String,
    pub favorites_only: bool,
    pub selected_song_id: Option<String>,
    pub media_assets: Vec<MediaAsset>,
    pub background_assets: Vec<MediaAsset>,
    pub media_search: String,
    pub media_kind: Option<String>,
    pub selected_media_id: Option<String>,
    pub backgrounds: Vec<Background>,
    pub selected_background_id: Option<String>,
    pub background_selection: Vec<String>,
    pub background_anchor: Option<String>,
    pub bible_versions: Vec<BibleVersionSummary>,
    pub selected_bible_id: Option<String>,
    pub scripture_reference: String,
    pub scripture_result: Option<ScriptureResult>,
    pub scripture_chapter: Option<BibleChapterView>,
    pub scripture_matches: Vec<ScriptureSearchMatch>,
    pub scripture_match_index: usize,
    pub scripture_selected: Vec<i64>,
    /// Anchor for Shift-click range selection; the plain-clicked verse.
    pub scripture_select_anchor: Option<i64>,
    /// True when the current selection comes from a manual click, so a
    /// multi-verse selection is presented as one combined slide.
    pub scripture_manual_selection: bool,
    pub scripture_search_due: Option<Instant>,
    pub scripture_search_rx: Option<Receiver<Result<ScriptureSearch, String>>>,
    pub scripture_search_active: Option<(String, String)>,
    pub scripture_search_pending: Option<(String, String)>,
    pub scripture_scroll_to: Option<i64>,
    /// Request to scroll the chapter body back to its first row (used when the
    /// inline comparison is toggled so the comparison stays in view).
    pub scripture_scroll_top: bool,
    pub scripture_notice: Option<String>,
    pub scripture_compare: bool,
    pub scripture_compare_id: Option<String>,
    pub scripture_compare_result: Option<ScriptureResult>,
    pub scripture_compare_note: Option<String>,
    pub scripture_split: bool,
    pub scripture_verses_per_slide: u32,
    pub scripture_show_reference: bool,

    pub images: ImageStore,
    pub live_video: VideoTexture,
    pub live_background_video: VideoTexture,
    pub preview_poster: VideoTexture,
    pub preview_poster_player: Option<MediaPlayer>,
    pub preview_poster_key: Option<String>,
    pub live_media: Option<MediaPlayer>,
    pub live_media_key: Option<String>,
    pub live_audio: Option<MediaPlayer>,
    pub live_audio_key: Option<String>,
    pub live_background: Option<MediaPlayer>,
    pub live_background_key: Option<String>,
    pub live_fade_started: Option<Instant>,
    pub last_live_key: Option<(String, usize)>,
    pub live_fade_duration_ms: u32,
    pub last_backup_check: Option<Instant>,
    backup_running: bool,
    pub theme_dirty: bool,
    pub layout_epoch: u32,
    pub applied_ui_scale: f32,
    pub audience_open: bool,
    pub recovery: AudienceRecovery,
    last_screen_check: Option<Instant>,
    pub stage_open: bool,
    pub audience_fullscreen: bool,
    pub stage_fullscreen: bool,
    pub audience_mode_transition: bool,
    pub stage_mode_transition: bool,
    pub audience_monitor: Option<String>,
    pub stage_monitor: Option<String>,

    pub alerts: Vec<AlertMessage>,
    pub alert_text: String,
    pub alert_category: String,
    pub alert_priority: i64,
    pub alert_display_mode: String,
    pub alert_private_stage: bool,
    pub dialog: Dialog,
    pub toast: Option<Toast>,
    pub pending_actions: Vec<AppAction>,
    pub dirty_songs: bool,
    pub dirty_media: bool,
    pub dirty_backgrounds: bool,
    pub dirty_schedules: bool,
    pub last_snapshot_error: Option<Instant>,
}

impl NativeApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let loaded_families = theme::install_fonts(&cc.egui_ctx);
        let mut settings = AppSettings::default();
        let mut service = None;
        let mut fatal = None;
        let mut startup = None;
        let mut data_paths = None;

        match initialize() {
            Ok((opened, loaded_settings, info, paths)) => {
                settings = loaded_settings;
                service = Some(opened);
                startup = Some(info);
                data_paths = Some(paths);
            }
            Err(error) => fatal = Some(error),
        }
        let monitors = platform::list_monitors().unwrap_or_default();

        let primary = monitors.iter().find(|m| m.is_primary).cloned();
        let non_primary = monitors.iter().find(|m| !m.is_primary).cloned();
        let has_second_monitor = non_primary.is_some();
        let audience_monitor = settings
            .audience_monitor
            .clone()
            .or_else(|| non_primary.as_ref().map(|m| m.key.clone()))
            .or_else(|| primary.as_ref().map(|m| m.key.clone()));
        let stage_monitor = settings
            .stage_monitor
            .clone()
            .or_else(|| {
                monitors
                    .iter()
                    .filter(|m| audience_monitor.as_ref() != Some(&m.key))
                    .find(|m| !m.is_primary)
                    .map(|m| m.key.clone())
            })
            .or_else(|| {
                monitors
                    .iter()
                    .find(|m| audience_monitor.as_ref() != Some(&m.key))
                    .map(|m| m.key.clone())
            })
            .or_else(|| primary.as_ref().map(|m| m.key.clone()));

        let native_theme = Theme::new(&settings, loaded_families);
        theme::apply(&cc.egui_ctx, &native_theme);
        let ui_scale = settings.ui_scale;
        cc.egui_ctx.set_zoom_factor(ui_scale);

        let mut app = Self {
            theme: native_theme,
            service,
            fatal,
            settings,
            startup,
            monitors,
            data_paths,
            schedule: None,
            schedule_list: Vec::new(),
            selected_item_id: None,
            schedule_selection: Vec::new(),
            schedule_anchor: None,
            schedule_scroll_to: None,
            control: None,
            live_notes: None,
            mobile_remote: crate::mobile_remote::MobileRemote::default(),
            resource_tab: ResourceTab::Songs,
            live_browser_tab: LiveBrowserTab::default(),
            preview_slide_display: workspace::SlideDisplay::Full,
            live_slide_display: workspace::SlideDisplay::Grid,
            vj_one_click: false,
            songs: Vec::new(),
            song_search: String::new(),
            favorites_only: false,
            selected_song_id: None,
            media_assets: Vec::new(),
            background_assets: Vec::new(),
            media_search: String::new(),
            media_kind: None,
            selected_media_id: None,
            backgrounds: Vec::new(),
            selected_background_id: None,
            background_selection: Vec::new(),
            background_anchor: None,
            bible_versions: Vec::new(),
            selected_bible_id: None,
            scripture_reference: String::new(),
            scripture_result: None,
            scripture_chapter: None,
            scripture_matches: Vec::new(),
            scripture_match_index: 0,
            scripture_selected: Vec::new(),
            scripture_select_anchor: None,
            scripture_manual_selection: false,
            scripture_search_due: None,
            scripture_search_rx: None,
            scripture_search_active: None,
            scripture_search_pending: None,
            scripture_scroll_to: None,
            scripture_scroll_top: false,
            scripture_notice: None,
            scripture_compare: false,
            scripture_compare_id: None,
            scripture_compare_result: None,
            scripture_compare_note: None,
            scripture_split: false,
            scripture_verses_per_slide: 2,
            scripture_show_reference: true,
            images: ImageStore::new(&cc.egui_ctx),
            live_video: VideoTexture::default(),
            live_background_video: VideoTexture::default(),
            preview_poster: VideoTexture::default(),
            preview_poster_player: None,
            preview_poster_key: None,
            live_media: None,
            live_media_key: None,
            live_audio: None,
            live_audio_key: None,
            live_background: None,
            live_background_key: None,
            live_fade_started: None,
            last_live_key: None,
            live_fade_duration_ms: 0,
            last_backup_check: None,
            backup_running: false,
            theme_dirty: false,
            layout_epoch: 0,
            applied_ui_scale: ui_scale,
            audience_open: false,
            recovery: AudienceRecovery::default(),
            last_screen_check: None,
            stage_open: false,
            audience_fullscreen: has_second_monitor,
            stage_fullscreen: has_second_monitor,
            audience_mode_transition: false,
            stage_mode_transition: false,
            audience_monitor,
            stage_monitor,
            alerts: Vec::new(),
            alert_text: String::new(),
            alert_category: "message".into(),
            alert_priority: 50,
            alert_display_mode: "static".into(),
            alert_private_stage: false,
            dialog: Dialog::None,
            toast: None,
            pending_actions: Vec::new(),
            dirty_songs: true,
            dirty_media: true,
            dirty_backgrounds: true,
            dirty_schedules: true,
            last_snapshot_error: None,
        };
        if app.service.is_some() {
            app.reload_schedules();
            app.reload_settings_dependents();
            app.open_initial_schedule();
            app.load_all_libraries();
            app.refresh_snapshot();
            if app
                .startup
                .as_ref()
                .is_some_and(|s| s.previous_session_crashed)
            {
                app.toast(
                    "Sesi sebelumnya tidak ditutup normal. Jadwal terakhir dipulihkan.",
                    ToastKind::Info,
                );
            }
            if let Some(info) = &app.startup {
                if !info.integrity_issues.is_empty() {
                    app.toast(
                        format!(
                            "Pemeriksaan database menemukan {} masalah.",
                            info.integrity_issues.len()
                        ),
                        ToastKind::Error,
                    );
                }
            }
        }
        app
    }

    pub fn request(&mut self, action: AppAction) {
        self.pending_actions.push(action);
    }

    pub fn toast(&mut self, text: impl Into<String>, kind: ToastKind) {
        self.toast = Some(Toast {
            text: text.into(),
            kind,
            until: Instant::now()
                + Duration::from_secs(if kind == ToastKind::Error { 7 } else { 4 }),
        });
    }

    pub fn error(&mut self, error: impl std::fmt::Display) {
        self.toast(error.to_string(), ToastKind::Error);
    }

    fn service(&self) -> Option<&WorshipService> {
        self.service.as_ref()
    }

    fn reload_settings_dependents(&mut self) {
        self.theme = Theme::new(
            &self.settings,
            std::mem::take(&mut self.theme.slide_families),
        );
        self.theme_dirty = true;
    }

    pub fn load_all_libraries(&mut self) {
        self.reload_songs();
        self.reload_media();
        self.reload_backgrounds();
        self.reload_bibles();
    }

    pub fn reload_songs(&mut self) {
        let Some(service) = self.service() else {
            return;
        };
        let filter = SongFilter {
            search: (!self.song_search.trim().is_empty())
                .then(|| self.song_search.trim().to_string()),
            favorites_only: self.favorites_only,
        };
        match service.list_songs(&filter) {
            Ok(songs) => {
                if !songs
                    .iter()
                    .any(|s| Some(&s.id) == self.selected_song_id.as_ref())
                {
                    self.selected_song_id = songs.first().map(|s| s.id.clone());
                }
                self.songs = songs;
                self.dirty_songs = false;
            }
            Err(error) => self.error(error),
        }
    }

    pub fn reload_media(&mut self) {
        let Some(service) = self.service() else {
            return;
        };
        let filter = MediaFilter {
            search: (!self.media_search.trim().is_empty())
                .then(|| self.media_search.trim().to_string()),
            kind: self.media_kind.clone(),
        };
        match service.list_media(&filter) {
            Ok(media) => {
                if !media
                    .iter()
                    .any(|m| Some(&m.id) == self.selected_media_id.as_ref())
                {
                    self.selected_media_id = media.first().map(|m| m.id.clone());
                }
                self.media_assets = media;
                self.dirty_media = false;
            }
            Err(error) => self.error(error),
        }
    }

    pub fn reload_backgrounds(&mut self) {
        if let Some(service) = self.service_ref() {
            match service.list_background_assets() {
                Ok(assets) => self.background_assets = assets,
                Err(error) => self.error(error),
            }
        }
        let Some(service) = self.service() else {
            return;
        };
        match service.list_backgrounds() {
            Ok(backgrounds) => {
                if !backgrounds
                    .iter()
                    .any(|b| Some(&b.id) == self.selected_background_id.as_ref())
                {
                    self.selected_background_id = backgrounds.first().map(|b| b.id.clone());
                }
                self.backgrounds = backgrounds;
                self.dirty_backgrounds = false;
            }
            Err(error) => self.error(error),
        }
    }

    pub fn reload_bibles(&mut self) {
        let Some(service) = self.service() else {
            return;
        };
        match service.list_bible_versions() {
            Ok(versions) => {
                if !versions
                    .iter()
                    .any(|v| Some(&v.id) == self.selected_bible_id.as_ref())
                {
                    self.selected_bible_id = versions
                        .iter()
                        .find(|v| Some(&v.id) == self.settings.default_bible_version.as_ref())
                        .map(|v| v.id.clone())
                        .or_else(|| versions.first().map(|v| v.id.clone()));
                }
                self.bible_versions = versions;
                self.reset_scripture_view();
                if self.selected_bible_id.is_some() {
                    self.run_scripture_search();
                }
            }
            Err(error) => self.error(error),
        }
    }

    pub fn reload_schedules(&mut self) {
        let Some(service) = self.service() else {
            return;
        };
        match service.list_schedules() {
            Ok(list) => {
                self.schedule_list = list;
                self.dirty_schedules = false;
            }
            Err(error) => self.error(error),
        }
    }

    fn open_initial_schedule(&mut self) {
        let info = self.startup.clone();
        let target = info
            .as_ref()
            .and_then(|info| {
                if info.previous_session_crashed {
                    info.draft_schedule_id
                        .clone()
                        .or_else(|| info.active_schedule_id.clone())
                } else {
                    info.active_schedule_id
                        .clone()
                        .or_else(|| info.draft_schedule_id.clone())
                }
            })
            .or_else(|| self.schedule_list.first().map(|s| s.id.clone()));
        if let Some(id) = target {
            self.open_schedule_by_id(&id, true);
        }
        self.reload_schedule();
        if self
            .control
            .as_ref()
            .and_then(|c| c.preview.as_ref())
            .is_none()
        {
            if let Some(first) = self.schedule.as_ref().and_then(|s| s.items.first()) {
                let first_id = first.id.clone();
                self.preview_item(&first_id);
            }
        }
    }

    pub fn open_schedule_by_id(&mut self, id: &str, force: bool) {
        let Some(service) = self.service() else {
            return;
        };
        match service.open_schedule(id, force) {
            Ok(schedule) => {
                self.schedule = Some(schedule);
                self.selected_item_id = None;
                self.live_notes = None;
                self.dialog = Dialog::None;
                self.dirty_schedules = true;
                self.refresh_snapshot();
                self.reload_schedule();
                if self
                    .control
                    .as_ref()
                    .and_then(|c| c.preview.as_ref())
                    .is_none()
                {
                    if let Some(first) = self.schedule.as_ref().and_then(|s| s.items.first()) {
                        let first_id = first.id.clone();
                        self.preview_item(&first_id);
                    }
                }
            }
            Err(error) => self.error(error),
        }
    }

    pub fn reload_schedule(&mut self) {
        let (schedule, live_notes) = {
            let Some(service) = self.service() else {
                return;
            };
            (
                service.current_schedule().ok().flatten(),
                service.live_notes().unwrap_or(None),
            )
        };
        let next_selected = schedule.as_ref().and_then(|schedule| {
            if schedule
                .items
                .iter()
                .any(|item| Some(&item.id) == self.selected_item_id.as_ref())
            {
                self.selected_item_id.clone()
            } else {
                schedule.items.first().map(|item| item.id.clone())
            }
        });
        self.schedule = schedule;
        self.selected_item_id = next_selected;
        self.live_notes = live_notes;
        self.refresh_snapshot();
    }

    fn refresh_after_live_change(&mut self) {
        self.refresh_snapshot();
        let cached = self.schedule.as_ref().map(|schedule| schedule.id.as_str());
        let active = self
            .control
            .as_ref()
            .and_then(|control| control.schedule_id.as_deref());
        if live_needs_schedule_reload(cached, active) {
            self.reload_schedule();
        } else {
            self.live_notes = self
                .service_ref()
                .and_then(|service| service.live_notes().ok().flatten());
        }
    }

    pub fn refresh_snapshot(&mut self) {
        let Some(service) = self.service() else {
            return;
        };
        match service.control_snapshot() {
            Ok(snapshot) => {
                self.control = Some(Arc::new(snapshot));
            }
            Err(error) => {
                if self
                    .last_snapshot_error
                    .is_none_or(|time| time.elapsed() > Duration::from_secs(5))
                {
                    self.last_snapshot_error = Some(Instant::now());
                    self.error(error);
                }
            }
        }
    }

    pub fn schedule_id(&self) -> Option<String> {
        self.schedule.as_ref().map(|s| s.id.clone())
    }

    pub fn selected_item(&self) -> Option<&ScheduleItem> {
        let id = self.selected_item_id.as_deref()?;
        self.schedule
            .as_ref()?
            .items
            .iter()
            .find(|item| item.id == id)
    }

    pub fn preview_item(&mut self, item_id: &str) {
        let Some(service) = self.service() else {
            return;
        };
        match service.preview_item(item_id, 0) {
            Ok(()) => {
                self.selected_item_id = Some(item_id.to_string());
                self.refresh_snapshot();
            }
            Err(error) => self.error(error),
        }
    }

    pub fn add_song_to_schedule(&mut self, song_id: &str) {
        let Some(schedule_id) = self.schedule_id() else {
            self.error("Buka atau buat jadwal terlebih dahulu.");
            return;
        };
        let Some(service) = self.service() else {
            return;
        };
        let after = self.selected_item_id.clone();
        match service.add_song_item(&schedule_id, song_id, after.as_deref()) {
            Ok(result) => {
                self.schedule = Some(result.schedule);
                self.selected_item_id = Some(result.item_id.clone());
                self.schedule_scroll_to = Some(result.item_id.clone());
                self.refresh_snapshot();
                self.preview_item(&result.item_id);
                self.dirty_schedules = true;
            }
            Err(error) => self.error(error),
        }
    }

    /// Split mode used when staging the current Bible selection.
    ///
    /// A manual multi-verse selection is always shown as one combined slide
    /// (`Kejadian 18:1-2` with both verses on it). Search results and whole
    /// chapters keep following the operator's split settings.
    fn scripture_split_request(&self) -> (&'static str, u32) {
        let count = self.scripture_selected.len();
        if self.scripture_manual_selection && count > 1 {
            ("multiple", count.min(10) as u32)
        } else if self.scripture_split {
            ("multiple", self.scripture_verses_per_slide.clamp(1, 10))
        } else {
            ("one_per_slide", 1)
        }
    }

    pub fn preview_scripture_result(&mut self) {
        let Some(result) = self.scripture_result.clone() else {
            self.error("Cari ayat terlebih dahulu.");
            return;
        };
        let version_id = result.version_id.clone();
        let Some(service) = self.service() else {
            return;
        };
        let scene = self.scripture_split_request();
        match service.preview_scripture(
            &version_id,
            &result.reference,
            scene.0,
            scene.1,
            self.scripture_show_reference,
        ) {
            Ok(()) => {
                self.selected_item_id = None;
                self.refresh_snapshot();
            }
            Err(error) => self.error(error),
        }
    }

    pub fn add_scripture_to_schedule(&mut self) {
        let Some(schedule_id) = self.schedule_id() else {
            self.error("Buka atau buat jadwal terlebih dahulu.");
            return;
        };
        let Some(result) = self.scripture_result.clone() else {
            self.error("Cari ayat terlebih dahulu.");
            return;
        };
        let version_id = result.version_id.clone();
        let Some(service) = self.service() else {
            return;
        };
        let after = self.selected_item_id.clone();
        let scene = self.scripture_split_request();
        match service.add_scripture_item(
            &schedule_id,
            &version_id,
            &result.reference,
            scene.0,
            scene.1,
            self.scripture_show_reference,
            after.as_deref(),
        ) {
            Ok(result) => {
                self.schedule = Some(result.schedule);
                self.selected_item_id = Some(result.item_id.clone());
                self.schedule_scroll_to = Some(result.item_id.clone());
                self.refresh_snapshot();
                self.preview_item(&result.item_id);
                self.dirty_schedules = true;
            }
            Err(error) => self.error(error),
        }
    }

    pub fn add_media_to_schedule(&mut self, asset_id: &str) {
        let Some(schedule_id) = self.schedule_id() else {
            self.error("Buka atau buat jadwal terlebih dahulu.");
            return;
        };
        let Some(service) = self.service() else {
            return;
        };
        let fit = "cover";
        let after = self.selected_item_id.clone();
        match service.add_media_item(&schedule_id, asset_id, fit, false, after.as_deref()) {
            Ok(result) => {
                self.schedule = Some(result.schedule);
                self.selected_item_id = Some(result.item_id.clone());
                self.schedule_scroll_to = Some(result.item_id.clone());
                self.refresh_snapshot();
                self.preview_item(&result.item_id);
                self.dirty_schedules = true;
            }
            Err(error) => self.error(error),
        }
    }

    pub fn add_blank_or_logo(&mut self, logo: bool) {
        let Some(schedule_id) = self.schedule_id() else {
            self.error("Buka atau buat jadwal terlebih dahulu.");
            return;
        };
        let Some(service) = self.service() else {
            return;
        };
        let after = self.selected_item_id.clone();
        let result = if logo {
            service.add_logo_item(&schedule_id, "Logo", after.as_deref())
        } else {
            service.add_blank_item(&schedule_id, "Blank", after.as_deref())
        };
        match result {
            Ok(result) => {
                self.schedule = Some(result.schedule);
                self.selected_item_id = Some(result.item_id.clone());
                self.schedule_scroll_to = Some(result.item_id.clone());
                self.refresh_snapshot();
                self.preview_item(&result.item_id);
                self.dirty_schedules = true;
                self.toast(
                    if logo {
                        "Logo ditambahkan ke jadwal."
                    } else {
                        "Blank ditambahkan ke jadwal."
                    },
                    ToastKind::Success,
                );
            }
            Err(error) => self.error(error),
        }
    }

    pub fn request_scripture_search(&mut self) {
        self.scripture_search_due = Some(Instant::now() + Duration::from_millis(180));
    }

    fn clear_scripture_actions(&mut self) {
        self.scripture_selected.clear();
        self.scripture_select_anchor = None;
        self.scripture_manual_selection = false;
        self.scripture_result = None;
        self.scripture_compare_result = None;
        self.scripture_compare_note = None;
    }

    pub fn reset_scripture_view(&mut self) {
        self.clear_scripture_actions();
        self.scripture_chapter = None;
        self.scripture_matches.clear();
        self.scripture_match_index = 0;
        self.scripture_search_due = None;
        self.scripture_search_rx = None;
        self.scripture_search_active = None;
        self.scripture_search_pending = None;
        self.scripture_scroll_to = None;
        self.scripture_notice = None;
    }

    pub fn run_scripture_search(&mut self) {
        self.scripture_search_due = None;
        let Some(version_id) = self.selected_bible_id.clone() else {
            self.error("Impor versi Alkitab terlebih dahulu.");
            return;
        };
        let input = self.scripture_reference.trim().to_string();
        if input.is_empty() {
            self.reset_scripture_view();
            return;
        }
        self.queue_scripture_search(version_id, input);
    }

    fn queue_scripture_search(&mut self, version_id: String, input: String) {
        if self.scripture_search_active.as_ref() == Some(&(version_id.clone(), input.clone())) {
            self.scripture_search_pending = None;
            return;
        }
        if self.scripture_search_rx.is_some() {
            self.scripture_search_pending = Some((version_id, input));
            return;
        }
        let Some(service) = self.service() else {
            return;
        };
        let receiver = service.spawn_scripture_search(version_id.clone(), input.clone(), 50);
        self.scripture_search_rx = Some(receiver);
        self.scripture_search_active = Some((version_id, input));
    }

    pub fn poll_scripture_search(&mut self) {
        let Some(receiver) = self.scripture_search_rx.as_ref() else {
            return;
        };
        let received = match receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                Some(Err("Pencarian Alkitab dihentikan.".to_string()))
            }
        };
        let Some(result) = received else {
            return;
        };
        self.scripture_search_rx = None;
        let active = self.scripture_search_active.take();
        if let Some((version_id, input)) = active {
            let current_version = self.selected_bible_id.clone().unwrap_or_default();
            let current_input = self.scripture_reference.trim().to_string();
            if version_id == current_version && input == current_input {
                self.apply_scripture_search(&input, result);
            }
        }
        if let Some((version_id, input)) = self.scripture_search_pending.take() {
            self.queue_scripture_search(version_id, input);
        }
    }

    fn apply_scripture_search(&mut self, input: &str, result: Result<ScriptureSearch, String>) {
        let search = match result {
            Ok(search) => search,
            Err(error) => {
                if let Some(view) = self.scripture_chapter.as_mut() {
                    view.query = None;
                }
                self.clear_scripture_actions();
                self.scripture_matches.clear();
                self.scripture_match_index = 0;
                self.scripture_notice = Some(error);
                return;
            }
        };
        for warning in &search.warnings {
            self.toast(warning.clone(), ToastKind::Info);
        }
        let warnings = search.warnings.clone();
        self.scripture_matches = search.matches;
        self.scripture_match_index = 0;
        let Some(view) = search.chapter else {
            if let Some(view) = self.scripture_chapter.as_mut() {
                view.query = None;
            }
            self.clear_scripture_actions();
            self.scripture_matches.clear();
            self.scripture_match_index = 0;
            self.scripture_notice = Some(format!("Tidak ditemukan: “{input}”"));
            return;
        };
        let mut selected = if !view.focus_verses.is_empty() {
            view.focus_verses.clone()
        } else if let Some(result) = search.result.as_ref() {
            result
                .verses
                .iter()
                .filter(|verse| verse.chapter == view.chapter)
                .map(|verse| verse.verse)
                .collect()
        } else {
            Vec::new()
        };
        // A chapter-only reference ("Kejadian 18") resolves to every verse in
        // the chapter. Preselect just the first verse so Pratinjau does not
        // silently stage a whole chapter; "Seluruh pasal" remains available.
        let chapter_only =
            !input.contains(':') && view.verses.len() > 1 && selected.len() == view.verses.len();
        if chapter_only {
            selected = vec![view.verses[0].verse];
        }
        self.scripture_notice = if selected.is_empty() {
            warnings.first().cloned()
        } else {
            None
        };
        self.scripture_selected = selected;
        self.scripture_select_anchor = self.scripture_selected.first().copied();
        self.scripture_manual_selection = false;
        // A narrowed chapter-only reference must also narrow the staged result;
        // Pratinjau/+ Jadwal read `scripture_result.reference`, not the selection.
        self.scripture_result = if chapter_only {
            Some(view.result_for(&self.scripture_selected))
        } else {
            search.result
        };
        self.scripture_scroll_to = self.scripture_selected.first().copied();
        self.scripture_chapter = Some(view);
        self.refresh_scripture_compare();
    }

    pub fn load_scripture_chapter(
        &mut self,
        book_code: &str,
        chapter: i64,
        focus: &[i64],
        query: Option<&str>,
        scroll: bool,
    ) {
        let version_id = self
            .scripture_chapter
            .as_ref()
            .map(|view| view.version_id.clone())
            .or_else(|| self.selected_bible_id.clone());
        let Some(version_id) = version_id else {
            return;
        };
        let fetched = {
            let Some(service) = self.service() else {
                return;
            };
            service.bible_chapter(&version_id, book_code, chapter, focus, query)
        };
        match fetched {
            Ok(view) => {
                let selected: Vec<i64> = if view.focus_verses.is_empty() {
                    view.verses
                        .first()
                        .map(|verse| vec![verse.verse])
                        .unwrap_or_default()
                } else {
                    view.focus_verses.clone()
                };
                self.scripture_notice = None;
                self.scripture_selected = selected;
                self.scripture_select_anchor = self.scripture_selected.first().copied();
                self.scripture_manual_selection = false;
                self.scripture_result = if self.scripture_selected.is_empty() {
                    None
                } else {
                    Some(view.result_for(&self.scripture_selected))
                };
                self.scripture_scroll_to = if scroll {
                    self.scripture_selected.first().copied()
                } else {
                    None
                };
                self.scripture_chapter = Some(view);
                self.refresh_scripture_compare();
            }
            Err(error) => self.scripture_notice = Some(error.to_string()),
        }
    }

    pub fn navigate_scripture_chapter(&mut self, delta: i64) {
        let Some(view) = self.scripture_chapter.clone() else {
            return;
        };
        let target = view.chapter + delta;
        if target < 1 || target > view.chapter_count.max(view.chapter) {
            return;
        }
        self.load_scripture_chapter(&view.book_code, target, &[1], None, true);
    }

    pub fn jump_scripture_match(&mut self, index: usize) {
        let Some(found) = self.scripture_matches.get(index).cloned() else {
            return;
        };
        self.scripture_match_index = index;
        let query = self.scripture_reference.trim().to_string();
        let query = if query.is_empty() { None } else { Some(query) };
        self.load_scripture_chapter(
            &found.book_code,
            found.chapter,
            &[found.verse],
            query.as_deref(),
            true,
        );
    }

    /// Handle a click on a verse row.
    ///
    /// * plain click: replaces the selection, but clicking the verse directly
    ///   before/after a contiguous selection extends that selection, so two
    ///   consecutive clicks produce `Kejadian 18:1-2`.
    /// * `extend` (Shift): selects the whole range from the anchor.
    /// * `toggle` (Ctrl): adds/removes one verse without clearing the rest.
    pub fn scripture_click_verse(&mut self, verse: i64, extend: bool, toggle: bool) {
        let Some(view) = self.scripture_chapter.clone() else {
            return;
        };
        self.scripture_notice = None;
        let available: Vec<i64> = view.verses.iter().map(|item| item.verse).collect();
        let mut selected: Vec<i64> = self
            .scripture_selected
            .iter()
            .copied()
            .filter(|item| available.contains(item))
            .collect();
        selected.sort_unstable();
        selected.dedup();

        if toggle {
            if let Some(position) = selected.iter().position(|item| *item == verse) {
                if selected.len() > 1 {
                    selected.remove(position);
                }
            } else {
                selected.push(verse);
            }
            self.scripture_select_anchor = Some(verse);
        } else if extend {
            let anchor = self
                .scripture_select_anchor
                .filter(|item| available.contains(item))
                .unwrap_or(verse);
            let (low, high) = if anchor <= verse {
                (anchor, verse)
            } else {
                (verse, anchor)
            };
            selected = available
                .iter()
                .copied()
                .filter(|item| *item >= low && *item <= high)
                .collect();
        } else if self.scripture_manual_selection && selected.contains(&verse) {
            // Keep the selected range when clicking one of its verses again.
        } else {
            let contiguous = selected.windows(2).all(|pair| pair[1] == pair[0] + 1);
            let adjacent = if selected.is_empty() {
                false
            } else if contiguous {
                verse == selected[0] - 1 || verse == selected[selected.len() - 1] + 1
            } else {
                false
            };
            if adjacent {
                selected.push(verse);
            } else {
                selected = vec![verse];
                self.scripture_select_anchor = Some(verse);
            }
        }

        selected.sort_unstable();
        selected.dedup();
        if selected.is_empty() {
            selected.push(verse);
        }
        self.scripture_selected = selected;
        self.scripture_manual_selection = true;
        self.scripture_result = Some(view.result_for(&self.scripture_selected));
        self.refresh_scripture_compare();
    }

    /// Select every verse of the chapter on screen. This is the explicit way to
    /// stage a whole chapter; it keeps the operator's split setting instead of
    /// forcing a combined slide.
    pub fn select_scripture_chapter_all(&mut self) {
        let Some(view) = self.scripture_chapter.clone() else {
            return;
        };
        if view.verses.is_empty() {
            return;
        }
        self.scripture_notice = None;
        self.scripture_selected = view.verses.iter().map(|verse| verse.verse).collect();
        self.scripture_select_anchor = self.scripture_selected.first().copied();
        self.scripture_manual_selection = false;
        self.scripture_result = Some(view.result_for(&self.scripture_selected));
        self.scripture_scroll_top = true;
        self.refresh_scripture_compare();
    }

    /// True when the on-screen chapter has more verses than the selection.
    pub fn scripture_chapter_has_unselected(&self) -> bool {
        self.scripture_chapter
            .as_ref()
            .is_some_and(|view| view.verses.len() > self.scripture_selected.len())
    }

    pub fn refresh_scripture_compare(&mut self) {
        self.scripture_compare_result = None;
        self.scripture_compare_note = None;
        if !self.scripture_compare || self.scripture_selected.is_empty() {
            return;
        }
        let Some(view) = self.scripture_chapter.clone() else {
            return;
        };
        let primary_id = view.version_id.clone();
        let compare_id = self
            .scripture_compare_id
            .clone()
            .filter(|id| id != &primary_id)
            .or_else(|| {
                self.bible_versions
                    .iter()
                    .find(|version| version.id != primary_id)
                    .map(|version| version.id.clone())
            });
        self.scripture_compare_id = compare_id.clone();
        let Some(compare_id) = compare_id else {
            self.scripture_compare_note =
                Some("Hanya ada satu versi Alkitab; impor versi kedua.".into());
            return;
        };
        let fetched = {
            let Some(service) = self.service() else {
                return;
            };
            let primary_order = service
                .list_bible_books(&primary_id)
                .ok()
                .and_then(|books| {
                    books
                        .into_iter()
                        .find(|book| book.book_code == view.book_code)
                        .map(|book| book.canon_order)
                });
            let compare_book_code = service
                .list_bible_books(&compare_id)
                .ok()
                .and_then(|books| {
                    books
                        .iter()
                        .find(|book| book.name.eq_ignore_ascii_case(&view.book_name))
                        .or_else(|| books.iter().find(|book| book.book_code == view.book_code))
                        .or_else(|| {
                            primary_order.and_then(|order| {
                                books.iter().find(|book| book.canon_order == order)
                            })
                        })
                        .map(|book| book.book_code.clone())
                })
                .unwrap_or_else(|| view.book_code.clone());
            service.bible_chapter(
                &compare_id,
                &compare_book_code,
                view.chapter,
                &self.scripture_selected,
                view.query.as_deref(),
            )
        };
        match fetched {
            Ok(compare) => {
                let result = compare.result_for(&self.scripture_selected);
                if result.verses.is_empty() {
                    self.scripture_compare_note =
                        Some(format!("{} tidak memuat ayat ini.", compare.version_name));
                } else {
                    self.scripture_compare_result = Some(result);
                }
            }
            Err(error) => {
                self.scripture_compare_note = Some(format!("Pembanding: {error}"));
            }
        }
    }

    pub fn selected_song(&self) -> Option<&Song> {
        let id = self.selected_song_id.as_deref()?;
        self.songs.iter().find(|song| song.id == id)
    }

    pub fn open_song_editor(&mut self, id: Option<String>) {
        let Some(service) = self.service() else {
            return;
        };
        let form = match id {
            Some(id) => match service.get_song(&id) {
                Ok(song) => SongEditorForm::from_song(&self.settings, &song),
                Err(error) => {
                    self.error(error);
                    return;
                }
            },
            None => SongEditorForm::new(&self.settings),
        };
        self.dialog = Dialog::SongEditor(form);
    }

    pub fn open_delete_song_confirm(&mut self, id: String) {
        let Some(song) = self.songs.iter().find(|song| song.id == id).cloned() else {
            self.error("Lagu tidak ditemukan.");
            return;
        };
        self.dialog = Dialog::ConfirmSongDelete {
            id: song.id,
            title: song.title,
        };
    }

    pub fn set_selected_song_favorite(&mut self, favorite: bool) {
        if let Some(id) = self.selected_song_id.clone() {
            self.request(AppAction::SetSongFavorite(id, favorite));
        }
    }

    pub fn open_schedule_info(&mut self) {
        let Some(schedule) = self.schedule.clone() else {
            self.error("Buka jadwal terlebih dahulu.");
            return;
        };
        self.dialog = Dialog::ScheduleInfo(ScheduleInfoForm {
            id: schedule.id,
            title: schedule.title,
            service_date: schedule.service_date.unwrap_or_default(),
            operator: schedule.operator.unwrap_or_default(),
            notes: schedule.notes.unwrap_or_default(),
        });
    }

    pub fn open_delete_schedule_confirm(&mut self, id: String, title: String) {
        self.dialog = Dialog::ConfirmScheduleDelete { id, title };
    }

    pub fn open_delete_item_confirm(&mut self, id: String) {
        let title = self
            .schedule
            .as_ref()
            .and_then(|schedule| schedule.items.iter().find(|item| item.id == id))
            .map(|item| item.snapshot.title().to_string())
            .unwrap_or_else(|| "Item jadwal".into());
        self.dialog = Dialog::ConfirmItemDelete { id, title };
    }

    pub fn open_item_settings(&mut self) {
        let Some(item) = self.selected_item().cloned() else {
            self.error("Pilih item jadwal terlebih dahulu.");
            return;
        };
        self.dialog = Dialog::ItemSettings(ItemSettingsForm {
            item_id: item.id.clone(),
            title: item.snapshot.title().to_string(),
            item_type: item.item_type.clone(),
            notes: item.notes.clone().unwrap_or_default(),
            background_id: item.background_id.clone(),
            audio_id: item.audio.as_ref().and_then(|audio| audio.asset_id.clone()),
            audio_volume: item.audio_volume,
            audio_muted: item.audio_muted,
            audio_loop: item.audio_loop,
        });
    }

    pub fn open_background_editor(&mut self, id: Option<String>) {
        let form = match id {
            Some(id) => match self
                .backgrounds
                .iter()
                .find(|background| background.id == id)
            {
                Some(background) => BackgroundForm::from_background(background),
                None => {
                    self.error("Latar tidak ditemukan.");
                    return;
                }
            },
            None => BackgroundForm::new(),
        };
        self.dialog = Dialog::BackgroundEditor(form);
    }

    pub fn open_delete_background_confirm(&mut self, id: String) {
        let Some(background) = self.backgrounds.iter().find(|b| b.id == id).cloned() else {
            self.error("Latar tidak ditemukan.");
            return;
        };
        self.dialog = Dialog::ConfirmBackgroundDelete {
            id: background.id,
            title: background.name,
        };
    }

    pub fn reload_alerts(&mut self) {
        let Some(service) = self.service() else {
            return;
        };
        match service.list_alerts() {
            Ok(alerts) => self.alerts = alerts,
            Err(error) => self.error(error),
        }
    }

    pub fn open_alert_center(&mut self) {
        self.reload_alerts();
        self.dialog = Dialog::Alerts;
    }

    pub fn trigger_alert_now(&mut self, save_preset: bool) {
        let input = AlertInput {
            text: self.alert_text.trim().to_string(),
            category: self.alert_category.clone(),
            priority: self.alert_priority,
            display_mode: self.alert_display_mode.clone(),
            private_stage_only: self.alert_private_stage,
        };
        if input.text.is_empty() {
            self.error("Teks alert tidak boleh kosong.");
            return;
        }
        let Some(service) = self.service() else {
            return;
        };
        match service.trigger_custom_alert(&input, save_preset) {
            Ok(()) => {
                if save_preset {
                    self.reload_alerts();
                }
                self.alert_text.clear();
                self.refresh_snapshot();
                self.toast("Alert ditampilkan.", ToastKind::Success);
            }
            Err(error) => self.error(error),
        }
    }

    pub fn process_actions(&mut self) -> bool {
        let actions = std::mem::take(&mut self.pending_actions);
        let had_actions = !actions.is_empty();
        for action in actions {
            if matches!(
                action,
                AppAction::GoLive | AppAction::GoLiveItem(_) | AppAction::SetVjBackground(_)
            ) {
                self.check_audience(true);
            }
            if !self.recovery.allows(&action) {
                self.error("Konfirmasi tujuan Audiens di menu Layar.");
                continue;
            }
            match action {
                AppAction::SaveSchedule => {
                    if let Some(id) = self.schedule_id() {
                        if let Some(service) = self.service() {
                            match service.save_schedule(&id) {
                                Ok(schedule) => {
                                    self.schedule = Some(schedule);
                                    self.toast("Jadwal disimpan.", ToastKind::Success);
                                }
                                Err(error) => self.error(error),
                            }
                        }
                    }
                }
                AppAction::CreateSchedule {
                    title,
                    service_date,
                    operator,
                    notes,
                } => {
                    if title.trim().is_empty() {
                        self.error("Judul jadwal tidak boleh kosong.");
                        continue;
                    }
                    let Some(service) = self.service() else {
                        continue;
                    };
                    match service.create_schedule(
                        title.trim(),
                        service_date.filter(|v| !v.trim().is_empty()),
                        operator.filter(|v| !v.trim().is_empty()),
                        notes.filter(|v| !v.trim().is_empty()),
                    ) {
                        Ok(schedule) => {
                            self.dirty_schedules = true;
                            self.reload_schedules();
                            self.open_schedule_by_id(&schedule.id, true);
                        }
                        Err(error) => self.error(error),
                    }
                }
                AppAction::OpenSchedule(id) => self.open_schedule_by_id(&id, false),
                AppAction::DeleteSchedule(id) => {
                    if let Some(service) = self.service() {
                        let result = service.delete_schedule(&id, false);
                        match result {
                            Ok(()) => {
                                self.dirty_schedules = true;
                                self.reload_schedules();
                                if self.schedule.as_ref().is_some_and(|s| s.id == id) {
                                    self.schedule = None;
                                    self.selected_item_id = None;
                                    self.refresh_snapshot();
                                }
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::AddSong(id) => self.add_song_to_schedule(&id),
                AppAction::AddScripture => self.add_scripture_to_schedule(),
                AppAction::PreviewScripture => self.preview_scripture_result(),
                AppAction::PreviewSong(id) => {
                    if let Some(service) = self.service() {
                        match service.preview_song(&id) {
                            Ok(()) => {
                                self.selected_song_id = Some(id);
                                self.selected_item_id = None;
                                self.refresh_snapshot();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::PreviewMedia(id) => {
                    if let Some(service) = self.service() {
                        match service.preview_media(&id) {
                            Ok(()) => {
                                self.selected_media_id = Some(id);
                                self.selected_item_id = None;
                                self.refresh_snapshot();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::AddMedia(id) => self.add_media_to_schedule(&id),
                AppAction::AddBlank => self.add_blank_or_logo(false),
                AppAction::AddLogo => self.add_blank_or_logo(true),
                AppAction::PreviewItem(id) => self.preview_item(&id),
                AppAction::DuplicateItem(id) => {
                    if let Some(service) = self.service() {
                        match service.duplicate_item(&id) {
                            Ok(result) => {
                                self.schedule = Some(result.schedule);
                                self.selected_item_id = Some(result.item_id.clone());
                                self.schedule_scroll_to = Some(result.item_id.clone());
                                self.dirty_schedules = true;
                                self.preview_item(&result.item_id);
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::MoveItem { id, delta } => {
                    if let Some(service) = self.service() {
                        let Some(schedule) = self.schedule.clone() else {
                            continue;
                        };
                        let mut ids: Vec<String> =
                            schedule.items.iter().map(|item| item.id.clone()).collect();
                        let Some(position) = ids.iter().position(|candidate| candidate == &id)
                        else {
                            continue;
                        };
                        let target = position as i64 + delta as i64;
                        if target < 0 || target >= ids.len() as i64 {
                            continue;
                        }
                        ids.swap(position, target as usize);
                        match service.reorder_items(&schedule.id, &ids) {
                            Ok(updated) => {
                                self.schedule = Some(updated);
                                self.selected_item_id = Some(id);
                                self.dirty_schedules = true;
                                self.refresh_snapshot();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::DeleteItem(id) => {
                    if let Some(service) = self.service() {
                        match service.delete_item(&id) {
                            Ok(schedule) => {
                                self.schedule = Some(schedule);
                                self.selected_item_id = None;
                                self.schedule_selection.clear();
                                self.schedule_anchor = None;
                                self.dirty_schedules = true;
                                self.refresh_snapshot();
                                self.reload_schedule();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::DeleteItems(ids) => {
                    let (last_schedule, deleted, failed) = {
                        let Some(service) = self.service() else {
                            continue;
                        };
                        let mut last_schedule = None;
                        let mut deleted = 0usize;
                        let mut failed = 0usize;
                        for id in &ids {
                            match service.delete_item(id) {
                                Ok(schedule) => {
                                    last_schedule = Some(schedule);
                                    deleted += 1;
                                }
                                Err(error) => {
                                    failed += 1;
                                    tracing::warn!("Bulk delete item {id} failed: {error}");
                                }
                            }
                        }
                        (last_schedule, deleted, failed)
                    };
                    if let Some(schedule) = last_schedule {
                        self.schedule = Some(schedule);
                    }
                    self.selected_item_id = None;
                    self.schedule_selection.clear();
                    self.schedule_anchor = None;
                    self.dirty_schedules = true;
                    self.refresh_snapshot();
                    self.reload_schedule();
                    self.toast(
                        if failed == 0 {
                            format!("{deleted} item dihapus.")
                        } else {
                            format!("{deleted} item dihapus; {failed} gagal.")
                        },
                        if failed == 0 {
                            ToastKind::Success
                        } else {
                            ToastKind::Info
                        },
                    );
                }
                AppAction::GoLive => {
                    let Some(service) = self.service() else {
                        continue;
                    };
                    match service.go_live() {
                        Ok(_) => {
                            if !self.audience_open
                                && self.monitors.iter().any(|monitor| !monitor.is_primary)
                            {
                                self.request_audience(true);
                            }
                            self.refresh_after_live_change();
                        }
                        Err(error) => self.error(error),
                    }
                }
                AppAction::StopLive => {
                    if let Some(service) = self.service() {
                        if let Err(error) = service.stop_live() {
                            self.error(error);
                        }
                        self.refresh_after_live_change();
                    }
                }
                AppAction::GoLiveItem(id) => {
                    if let Some(service) = self.service() {
                        if let Err(error) = service.go_live_item(&id) {
                            self.error(error);
                        }
                        self.refresh_after_live_change();
                    }
                }
                AppAction::NextItem => {
                    if let Some(service) = self.service() {
                        if let Err(error) = service.go_live_next_item() {
                            self.error(error);
                        }
                        self.refresh_after_live_change();
                    }
                }
                AppAction::PreviousItem => {
                    if let Some(service) = self.service() {
                        if let Err(error) = service.go_live_previous_item() {
                            self.error(error);
                        }
                        self.refresh_after_live_change();
                    }
                }
                AppAction::NextSlide
                | AppAction::PreviousSlide
                | AppAction::FirstSlide
                | AppAction::LastSlide => {
                    if let Some(service) = self.service() {
                        let result = match action {
                            AppAction::NextSlide => service.live_next_slide(),
                            AppAction::PreviousSlide => service.live_previous_slide(),
                            AppAction::FirstSlide => service.live_first_slide(),
                            _ => service.live_last_slide(),
                        };
                        if let Err(error) = result {
                            self.error(error);
                        }
                        self.refresh_snapshot();
                    }
                }
                AppAction::JumpSection(section) => {
                    if let Some(service) = self.service() {
                        if let Err(error) = service.live_jump_section(&section) {
                            self.error(error);
                        }
                        self.refresh_snapshot();
                    }
                }
                AppAction::JumpSlide(number) => {
                    if let Some(service) = self.service() {
                        if let Err(error) = service.live_jump_slide(number) {
                            self.error(error);
                        }
                        self.refresh_snapshot();
                    }
                }
                AppAction::BulkRelink {
                    schedule_id,
                    folder,
                } => {
                    if let Some(service) = self.service() {
                        match service.bulk_relink_assets(&schedule_id, &folder) {
                            Ok(report) => {
                                let remaining = report.remaining.len();
                                self.schedule = Some(report.schedule);
                                self.dirty_schedules = true;
                                self.refresh_snapshot();
                                self.toast(
                                    format!(
                                        "{} aset disambungkan ulang, {remaining} masih hilang.",
                                        report.relinked
                                    ),
                                    if remaining == 0 {
                                        ToastKind::Success
                                    } else {
                                        ToastKind::Info
                                    },
                                );
                                if !report.warnings.is_empty() {
                                    self.toast(
                                        format!(
                                            "Peringatan relink: {}",
                                            report.warnings.join(" · ")
                                        ),
                                        ToastKind::Info,
                                    );
                                }
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ExportSongsJson {
                    target_path,
                    song_ids,
                } => {
                    if let Some(service) = self.service() {
                        match service.export_songs_json(&target_path, &song_ids) {
                            Ok(count) => self.toast(
                                format!("{count} lagu diekspor ke JSON."),
                                ToastKind::Success,
                            ),
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ImportSongsJson {
                    source_path,
                    duplicate_policy,
                } => {
                    if let Some(service) = self.service() {
                        match service.import_songs_json(&source_path, &duplicate_policy) {
                            Ok(report) => {
                                self.load_all_libraries();
                                self.toast(
                                    format!("{} lagu diimpor.", report.imported.len()),
                                    ToastKind::Success,
                                );
                                if !report.warnings.is_empty() {
                                    self.toast(
                                        format!(
                                            "Peringatan impor: {}",
                                            report.warnings.join(" · ")
                                        ),
                                        ToastKind::Info,
                                    );
                                }
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::SetMode(mode) => {
                    if let Some(service) = self.service() {
                        let name = match mode {
                            OutputMode::Normal => "normal",
                            OutputMode::Black => "black",
                            OutputMode::ClearText => "clear_text",
                            OutputMode::Logo => "logo",
                        };
                        if let Err(error) = service.set_output_mode(name) {
                            self.error(error);
                        }
                        self.refresh_snapshot();
                    }
                }
                AppAction::CheckSchedule => {
                    if let (Some(id), Some(service)) = (self.schedule_id(), self.service()) {
                        match service.check_schedule(&id) {
                            Ok(report) => {
                                self.dialog = Dialog::Check {
                                    report,
                                    screens: crate::dialogs::ScreenCheck::capture(self),
                                };
                            }
                            Err(error) => self.error(error),
                        }
                    } else {
                        self.error("Buka jadwal untuk memeriksa konsistensi.");
                    }
                }
                AppAction::SaveNewSong(input, allow_duplicate) => {
                    if let Some(service) = self.service() {
                        match service.create_song(&input, allow_duplicate) {
                            Ok(song) => {
                                self.dirty_songs = true;
                                self.reload_songs();
                                self.selected_song_id = Some(song.id.clone());
                                self.resource_tab = ResourceTab::Songs;
                                self.dialog = Dialog::None;
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::SaveSong(id, input) => {
                    if let Some(service) = self.service() {
                        match service.update_song(&id, &input) {
                            Ok(song) => {
                                self.dirty_songs = true;
                                self.reload_songs();
                                self.selected_song_id = Some(song.id.clone());
                                self.resource_tab = ResourceTab::Songs;
                                self.dialog = Dialog::None;
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::DeleteSong(id) => {
                    if let Some(service) = self.service() {
                        match service.delete_song(&id) {
                            Ok(()) => {
                                self.dirty_songs = true;
                                self.reload_songs();
                                self.dialog = Dialog::None;
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::SetSongFavorite(id, favorite) => {
                    if let Some(service) = self.service() {
                        match service.set_song_favorite(&id, favorite) {
                            Ok(()) => {
                                self.dirty_songs = true;
                                self.reload_songs();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::SaveItemSettings(form) => {
                    if let Some(service) = self.service() {
                        let notes =
                            Some(form.notes.trim().to_string()).filter(|text| !text.is_empty());
                        let mut result =
                            service.update_item_notes(&form.item_id, notes).map(|_| ());
                        if result.is_ok() {
                            result = service
                                .set_item_background(&form.item_id, form.background_id.as_deref())
                                .map(|_| ());
                        }
                        if result.is_ok() {
                            result = service
                                .set_item_audio(
                                    &form.item_id,
                                    form.audio_id.as_deref(),
                                    form.audio_volume,
                                    form.audio_muted,
                                    form.audio_loop,
                                )
                                .map(|_| ());
                        }
                        match result {
                            Ok(()) => {
                                self.dialog = Dialog::None;
                                self.reload_schedule();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ResetItemBackground(item_id) => {
                    if let Some(service) = self.service() {
                        match service.set_item_background(&item_id, None) {
                            Ok(_) => {
                                self.reload_schedule();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::RelinkItem {
                    item_id,
                    target,
                    new_path,
                } => {
                    if let Some(service) = self.service() {
                        match service.relink_item_asset(&item_id, &target, &new_path) {
                            Ok(_) => {
                                self.reload_schedule();
                                self.dialog = Dialog::None;
                                self.toast("Aset item berhasil direlink.", ToastKind::Success);
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::SaveBackground(editing_id, input) => {
                    if let Some(service) = self.service() {
                        let result = if let Some(id) = editing_id {
                            service.update_background(&id, &input).map(|_| ())
                        } else {
                            service.create_background(&input).map(|_| ())
                        };
                        match result {
                            Ok(()) => {
                                self.dirty_backgrounds = true;
                                self.reload_backgrounds();
                                self.dialog = Dialog::None;
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::DeleteBackground(id) => {
                    if let Some(service) = self.service() {
                        match service.delete_background(&id) {
                            Ok(()) => {
                                self.dirty_backgrounds = true;
                                self.reload_backgrounds();
                                self.dialog = Dialog::None;
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::DeleteBackgrounds(ids) => {
                    let (deleted, failed) = {
                        let Some(service) = self.service() else {
                            continue;
                        };
                        let mut deleted = 0usize;
                        let mut failed = 0usize;
                        for id in &ids {
                            match service.delete_background(id) {
                                Ok(()) => deleted += 1,
                                Err(error) => {
                                    failed += 1;
                                    tracing::warn!("Bulk delete background {id} failed: {error}");
                                }
                            }
                        }
                        (deleted, failed)
                    };
                    self.dirty_backgrounds = true;
                    self.reload_backgrounds();
                    if self
                        .selected_background_id
                        .as_ref()
                        .is_some_and(|id| ids.contains(id))
                    {
                        self.selected_background_id = None;
                    }
                    self.background_selection.clear();
                    self.background_anchor = None;
                    self.toast(
                        if failed == 0 {
                            format!("{deleted} latar dihapus.")
                        } else {
                            format!("{deleted} latar dihapus; {failed} gagal.")
                        },
                        if failed == 0 {
                            ToastKind::Success
                        } else {
                            ToastKind::Info
                        },
                    );
                }
                AppAction::DeleteMedia(id) => {
                    if let Some(service) = self.service() {
                        match service.delete_media(&id) {
                            Ok(()) => {
                                self.dirty_media = true;
                                self.reload_media();
                                self.dialog = Dialog::None;
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ImportBible(path) => {
                    if let Some(service) = self.service() {
                        match service.import_bible_json(&path, true) {
                            Ok(version) => {
                                self.selected_bible_id = Some(version.id.clone());
                                self.reload_bibles();
                                self.resource_tab = ResourceTab::Scriptures;
                                self.dialog = Dialog::None;
                                self.toast(
                                    format!("Alkitab {} diimpor.", version.name),
                                    ToastKind::Success,
                                );
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ImportEasyWorship {
                    songs,
                    skip_duplicates,
                } => {
                    let total = songs.len();
                    if let Some(service) = self.service() {
                        match service.import_easyworship_songs(&songs, skip_duplicates) {
                            Ok(report) => {
                                for warning in &report.warnings {
                                    tracing::warn!("EasyWorship import: {warning}");
                                }
                                self.dirty_songs = true;
                                self.reload_songs();
                                self.resource_tab = ResourceTab::Songs;
                                let mut summary =
                                    format!("{} dari {} lagu diimpor", report.imported, total);
                                if report.duplicates > 0 {
                                    summary.push_str(&format!(
                                        "; {} duplikat dilewati",
                                        report.duplicates
                                    ));
                                }
                                if report.invalid > 0 {
                                    summary.push_str(&format!("; {} tidak valid", report.invalid));
                                }
                                self.toast(
                                    format!("Impor EasyWorship selesai: {summary}."),
                                    if report.imported > 0 {
                                        ToastKind::Success
                                    } else {
                                        ToastKind::Info
                                    },
                                );
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ImportEasyWorshipSchedule {
                    path,
                    reuse_existing,
                    confirmed,
                } => {
                    if let Some(service) = self.service() {
                        match service.import_easyworship_schedule(&path, reuse_existing, confirmed)
                        {
                            Ok(report) => {
                                for warning in &report.warnings {
                                    tracing::warn!("EasyWorship schedule import: {warning}");
                                }
                                self.dirty_schedules = true;
                                self.reload_schedules();
                                if report.created_songs > 0 {
                                    self.dirty_songs = true;
                                    self.reload_songs();
                                }
                                let live_active = self
                                    .control
                                    .as_ref()
                                    .is_some_and(|control| control.live.is_some());
                                let mut summary = format!(
                                    "{} lagu masuk jadwal ({} baru, {} dipakai ulang)",
                                    report.imported_items,
                                    report.created_songs,
                                    report.reused_songs
                                );
                                if report.skipped_items > 0 {
                                    summary.push_str(&format!(
                                        "; {} item dilewati",
                                        report.skipped_items
                                    ));
                                }
                                if live_active {
                                    self.dialog = Dialog::None;
                                    self.toast(
                                        format!(
                                            "Jadwal EasyWorship diimpor: {summary}. Buka dari daftar jadwal setelah siaran berakhir."
                                        ),
                                        ToastKind::Success,
                                    );
                                } else {
                                    self.open_schedule_by_id(&report.schedule_id, false);
                                    self.toast(
                                        format!("Jadwal EasyWorship diimpor: {summary}."),
                                        if report.imported_items > 0 {
                                            ToastKind::Success
                                        } else {
                                            ToastKind::Info
                                        },
                                    );
                                }
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ImportEasyWorshipBible {
                    path,
                    metadata,
                    confirmed,
                } => {
                    if let Some(service) = self.service() {
                        match service.import_easyworship_bible(&path, metadata, confirmed) {
                            Ok(version) => {
                                self.selected_bible_id = Some(version.id.clone());
                                self.reload_bibles();
                                self.resource_tab = ResourceTab::Scriptures;
                                self.dialog = Dialog::None;
                                self.toast(
                                    format!("Alkitab EasyWorship {} diimpor.", version.name),
                                    ToastKind::Success,
                                );
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ImportProject(path) => {
                    if let Some(service) = self.service() {
                        match service.import_project(&path) {
                            Ok(report) => {
                                self.dirty_schedules = true;
                                self.reload_schedules();
                                self.open_schedule_by_id(&report.schedule_id, true);
                                self.load_all_libraries();
                                let warnings = report.warnings.len();
                                self.toast(
                                    if warnings > 0 {
                                        format!(
                                            "Proyek diimpor dengan {warnings} peringatan. {} item.",
                                            report.item_count
                                        )
                                    } else {
                                        format!("Proyek diimpor: {} item.", report.item_count)
                                    },
                                    ToastKind::Success,
                                );
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ExportProject {
                    schedule_id,
                    target_path,
                } => {
                    if let Some(service) = self.service() {
                        match service.export_project(&schedule_id, &target_path, true) {
                            Ok(report) => self.toast(
                                format!(
                                    "Proyek diekspor: {} media dipaketkan.",
                                    report.packed_assets
                                ),
                                ToastKind::Success,
                            ),
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ExportScheduleRundown {
                    schedule_id,
                    target_path,
                    format,
                } => {
                    if let Some(service) = self.service() {
                        match service.export_schedule_rundown(&schedule_id, &target_path, &format) {
                            Ok(path) => {
                                self.toast(format!("Rundown diekspor: {path}"), ToastKind::Success)
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ImportLibrary(path) => {
                    if let Some(service) = self.service() {
                        match service.import_library(&path) {
                            Ok(report) => {
                                self.reload_settings_dependents();
                                self.load_all_libraries();
                                self.dirty_schedules = true;
                                self.reload_schedules();
                                self.open_initial_schedule();
                                self.toast("Pustaka dipulihkan dari cadangan.", ToastKind::Success);
                                if report.restart_recommended {
                                    self.toast(
                                        "Mulai ulang aplikasi disarankan agar semua data dimuat ulang."
                                            .to_string(),
                                        ToastKind::Info,
                                    );
                                }
                                if !report.warnings.is_empty() {
                                    self.toast(
                                        format!(
                                            "Peringatan restore: {}",
                                            report.warnings.join(" · ")
                                        ),
                                        ToastKind::Info,
                                    );
                                }
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ExportLibrary(target_path) => {
                    if let Some(service) = self.service() {
                        match service.export_library(&target_path) {
                            Ok(report) => self.toast(
                                format!("Pustaka diekspor: {} lagu.", report.song_count),
                                ToastKind::Success,
                            ),
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::SaveItemToLibrary(item_id) => {
                    if let Some(service) = self.service() {
                        match service.save_item_to_library(&item_id) {
                            Ok(song) => {
                                self.dirty_songs = true;
                                self.reload_songs();
                                self.selected_song_id = Some(song.id);
                                self.toast("Item disimpan ke pustaka lagu.", ToastKind::Success);
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::UpdateScheduleInfo(form) => {
                    if let Some(service) = self.service() {
                        let patch = SchedulePatch {
                            title: Some(form.title.trim().to_string())
                                .filter(|text| !text.is_empty()),
                            service_date: Some(form.service_date.trim().to_string())
                                .filter(|text| !text.is_empty()),
                            operator: Some(form.operator.trim().to_string())
                                .filter(|text| !text.is_empty()),
                            notes: Some(form.notes.trim().to_string())
                                .filter(|text| !text.is_empty()),
                        };
                        match service.update_schedule_metadata(&form.id, &patch) {
                            Ok(schedule) => {
                                self.schedule = Some(schedule);
                                self.dirty_schedules = true;
                                self.dialog = Dialog::None;
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ImportMedia => {
                    self.resource_tab = ResourceTab::Media;
                    self.import_media(false);
                }
                AppAction::ImportBackgrounds => self.import_media(true),
                AppAction::SetGlobalBackground(id) => {
                    if let Some(service) = self.service() {
                        match service.set_global_background(&id) {
                            Ok(_) => {
                                self.dirty_backgrounds = true;
                                self.reload_backgrounds();
                                self.refresh_snapshot();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::SetPreviewBackground(id) => {
                    if let Some(service) = self.service_ref() {
                        match service.set_preview_background(id.as_deref()) {
                            Ok(()) => self.refresh_snapshot(),
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::SetVjBackground(id) => {
                    let starting = self.control.as_ref().is_some_and(|c| c.live.is_none());
                    if let Some(service) = self.service() {
                        match service.set_vj_background(&id) {
                            Ok(()) => {
                                if starting && self.monitors.iter().any(|m| !m.is_primary) {
                                    self.request_audience(true);
                                }
                                self.refresh_after_live_change();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::ClearVj => {
                    if let Some(service) = self.service() {
                        match service.clear_vj_background() {
                            Ok(()) => {
                                self.refresh_after_live_change();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::SaveTransition(transition) => {
                    if let Some(service) = self.service() {
                        match service.save_transition(transition) {
                            Ok(saved) => {
                                self.settings.transition = saved;
                                self.refresh_snapshot();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::SaveSettings(settings) => {
                    if let Some(service) = self.service() {
                        match service.save_settings(*settings) {
                            Ok(saved) => {
                                self.settings = saved;
                                self.reload_settings_dependents();
                                self.refresh_snapshot();
                            }
                            Err(error) => self.error(error),
                        }
                    }
                }
                AppAction::LocateItem(id) => {
                    self.selected_item_id = Some(id.clone());
                    self.dialog = Dialog::None;
                    self.preview_item(&id);
                }
                AppAction::OpenDataFolder => {
                    if let Some(paths) = &self.data_paths {
                        if let Err(error) = platform::reveal_in_explorer(&paths.root) {
                            self.error(error);
                        }
                    }
                }
                AppAction::Quit => {
                    if let Some(service) = self.service() {
                        service.shutdown();
                    }
                    std::process::exit(0);
                }
            }
        }
        had_actions
    }

    fn import_media(&mut self, as_background: bool) {
        let files = if as_background {
            platform::pick_background_files()
        } else {
            platform::pick_files("Impor media ke pustaka")
        };
        let Some(files) = files else {
            return;
        };
        let paths: Vec<String> = files
            .iter()
            .map(|path| path.display().to_string())
            .collect();
        let Some(service) = self.service() else {
            return;
        };
        let report = if as_background {
            service.import_backgrounds(&paths)
        } else {
            service.import_media(&paths, true)
        };
        let label = if as_background { "latar" } else { "media" };
        match report {
            Ok(report) => {
                let imported = report.assets.len();
                let errors = report.errors.len();
                self.dirty_media = true;
                self.reload_media();
                self.reload_backgrounds();
                if errors > 0 {
                    self.toast(
                        format!("{imported} {label} diimpor, {errors} gagal."),
                        ToastKind::Error,
                    );
                } else if let Some(warning) = report.warnings.first() {
                    self.toast(
                        format!("{imported} {label} diimpor. {warning}"),
                        ToastKind::Info,
                    );
                } else {
                    self.toast(
                        format!("{imported} {label} diimpor ke pustaka."),
                        ToastKind::Success,
                    );
                }
            }
            Err(error) => self.error(error),
        }
    }

    pub fn toggle_live_media(&mut self) {
        let Some(control) = self.control.clone() else {
            return;
        };
        let Some(view) = control.live.as_ref() else {
            return;
        };
        let Some(media) = view.media.as_ref() else {
            return;
        };
        if !matches!(media.kind.as_str(), "video" | "audio") {
            return;
        }
        let playing = view.playback.status == "playing";
        if let Some(service) = self.service_ref() {
            if let Err(error) = service.set_live_media_playing(!playing) {
                self.error(error);
                return;
            }
        }
        if let Some(player) = &mut self.live_media {
            if matches!(player.status, PlayerStatus::Error(_)) {
                self.live_media = None;
                self.live_media_key = None;
            } else if playing {
                player.pause();
            } else {
                player.play();
            }
        }
        self.refresh_snapshot();
    }

    pub fn stop_live_media(&mut self) {
        if let Some(service) = self.service_ref() {
            if let Err(error) = service.stop_live_media() {
                self.error(error);
                return;
            }
        }
        if let Some(player) = &mut self.live_media {
            player.stop();
        }
        self.refresh_snapshot();
    }

    pub fn set_live_media_volume(&mut self, volume: f32, muted: bool) {
        if let Some(service) = self.service_ref() {
            if let Err(error) = service.set_live_media_volume(volume, muted) {
                self.error(error);
                return;
            }
        }
        if let Some(player) = &mut self.live_media {
            player.set_volume(volume * self.settings.master_volume);
            player.set_muted(muted);
        }
        self.refresh_snapshot();
    }

    pub fn toggle_live_audio(&mut self) {
        let Some(control) = self.control.clone() else {
            return;
        };
        let Some(view) = control.live.as_ref() else {
            return;
        };
        if view.audio.is_none() {
            return;
        }
        let playing = view.audio_playback.status == "playing";
        if let Some(service) = self.service_ref() {
            if let Err(error) = service.set_live_audio_playing(!playing) {
                self.error(error);
                return;
            }
        }
        if let Some(player) = &mut self.live_audio {
            if matches!(player.status, PlayerStatus::Error(_)) {
                self.live_audio = None;
                self.live_audio_key = None;
            } else if playing {
                player.pause();
            } else {
                player.play();
            }
        }
        self.refresh_snapshot();
    }

    pub fn stop_live_audio(&mut self) {
        if let Some(service) = self.service_ref() {
            if let Err(error) = service.stop_live_audio() {
                self.error(error);
                return;
            }
        }
        if let Some(player) = &mut self.live_audio {
            player.stop();
        }
        self.refresh_snapshot();
    }

    pub fn set_live_audio_volume(&mut self, volume: f32, muted: bool) {
        if let Some(service) = self.service_ref() {
            if let Err(error) = service.set_live_audio_volume(volume, muted) {
                self.error(error);
                return;
            }
        }
        if let Some(player) = &mut self.live_audio {
            player.set_volume(volume * self.settings.master_volume);
            player.set_muted(muted);
        }
        self.refresh_snapshot();
    }

    fn sync_media(&mut self, ctx: &egui::Context) {
        let Some(control) = self.control.clone() else {
            return;
        };
        let live = &control.live;
        let preview = &control.preview;
        let master = self.settings.master_volume;
        let black_like = matches!(control.mode, OutputMode::Black | OutputMode::Logo);

        let live_media_key = live.as_ref().and_then(live_media_key);
        if live_media_key != self.live_media_key {
            self.live_media = None;
            self.live_media_key = live_media_key.clone();
            self.live_video.clear();
            if let (Some(view), Some(_)) = (live.as_ref(), live_media_key.as_ref()) {
                if let Some(media) = &view.media {
                    self.live_media = Some(MediaPlayer::start_with_repaint(
                        &media.path,
                        view.playback.status == "playing" && !black_like,
                        view.playback.muted,
                        view.playback.volume * master,
                        view.playback.loop_playback,
                        Some(ctx.clone()),
                    ));
                }
            }
        }

        let live_audio_key = live.as_ref().and_then(|view| {
            view.audio
                .as_ref()
                .map(|audio| format!("{}|{}|{}", view.item_id, audio.path, audio.loop_playback))
        });
        if live_audio_key != self.live_audio_key {
            self.live_audio = None;
            self.live_audio_key = live_audio_key.clone();
            if let (Some(view), Some(_)) = (live.as_ref(), live_audio_key.as_ref()) {
                if let Some(audio) = &view.audio {
                    self.live_audio = Some(MediaPlayer::start(
                        &audio.path,
                        view.audio_playback.status == "playing" && !black_like,
                        view.audio_playback.muted,
                        view.audio_playback.volume * master,
                        audio.loop_playback,
                    ));
                }
            }
        }

        let live_bg_key = live.as_ref().and_then(background_video_key);
        if live_bg_key != self.live_background_key {
            self.live_background = None;
            self.live_background_key = live_bg_key.clone();
            if let Some(path) = live_bg_key.as_ref() {
                self.live_background_video.seq = 0;
                // Background/VJ videos loop by default; foreground media videos
                // are forced to play once in the core presentation model.
                self.live_background = Some(MediaPlayer::start_background(path, ctx.clone()));
            } else {
                self.live_background_video.clear();
            }
        }

        let preview_video = preview.as_ref().and_then(|view| {
            view.media
                .as_ref()
                .filter(|media| media.kind == "video")
                .map(|media| (view.item_id.clone(), media.path.clone()))
        });
        let poster_key = preview_video
            .as_ref()
            .map(|(item_id, path)| format!("{item_id}|{path}"));
        if poster_key != self.preview_poster_key {
            self.preview_poster_player = None;
            self.preview_poster_key = poster_key.clone();
            self.preview_poster.clear();
            if let Some((_, path)) = preview_video.as_ref() {
                let has_thumbnail =
                    self.background_assets
                        .iter()
                        .chain(&self.media_assets)
                        .any(|asset| {
                            (asset.path == *path
                                || asset.managed_path.as_deref() == Some(path.as_str())
                                || asset.source_path.as_deref() == Some(path.as_str()))
                                && asset.thumbnail_path.is_some()
                        });
                if !has_thumbnail {
                    self.preview_poster_player =
                        Some(MediaPlayer::start(path, true, true, 0.0, false));
                }
            }
        }
        let mut events: Vec<(&'static str, MediaEvent)> = Vec::new();
        if let Some(player) = &mut self.live_media {
            for event in player.poll() {
                events.push(("live-media", event));
            }
            if let Some(frame) = player.take_frame() {
                let seq = player.frame_seq();
                self.live_video.sync(ctx, Some(frame), seq);
            }
        }
        if let Some(player) = &mut self.live_audio {
            for event in player.poll() {
                events.push(("live-audio", event));
            }
        }
        if let Some(player) = &mut self.live_background {
            for event in player.poll() {
                events.push(("live-background", event));
            }
            if let Some(frame) = player.take_frame() {
                let seq = player.frame_seq();
                self.live_background_video.sync(ctx, Some(frame), seq);
            }
        }
        let mut poster_done = false;
        if let Some(player) = &mut self.preview_poster_player {
            for _event in player.poll() {}
            if let Some(frame) = player.take_frame() {
                let seq = player.frame_seq();
                self.preview_poster.sync(ctx, Some(frame), seq);
                poster_done = true;
            } else if matches!(
                player.status,
                PlayerStatus::Error(_) | PlayerStatus::Ended | PlayerStatus::Stopped
            ) {
                poster_done = true;
            }
        }
        if poster_done {
            if let Some(mut player) = self.preview_poster_player.take() {
                player.close();
            }
        }
        if let Some(player) = &mut self.live_media {
            if let Some(view) = &live {
                reconcile_player(
                    player,
                    if black_like {
                        "paused"
                    } else {
                        &view.playback.status
                    },
                    view.playback.volume * master,
                    view.playback.muted,
                );
            }
        }
        if let Some(player) = &mut self.live_audio {
            if let Some(view) = &live {
                reconcile_player(
                    player,
                    if black_like {
                        "paused"
                    } else {
                        &view.audio_playback.status
                    },
                    view.audio_playback.volume * master,
                    view.audio_playback.muted,
                );
            }
        }
        if let Some(player) = &mut self.live_background {
            reconcile_player(
                player,
                if black_like { "paused" } else { "playing" },
                0.0,
                true,
            );
        }
        if live.is_none() {
            self.live_video.clear();
            self.live_background_video.clear();
        }

        let mut needs_snapshot = false;
        for (kind, event) in events {
            match (kind, event) {
                ("live-media", MediaEvent::Ended) => {
                    if let Some(service) = self.service_ref() {
                        let _ = service.report_media_ended();
                    }
                    needs_snapshot = true;
                }
                ("live-media", MediaEvent::Error(message)) => {
                    if let Some(service) = self.service_ref() {
                        let _ = service.report_media_error(&message);
                    }
                    self.toast(format!("Media Live: {message}"), ToastKind::Error);
                    needs_snapshot = true;
                }
                ("live-audio", MediaEvent::Ended) => {
                    if let Some(service) = self.service_ref() {
                        let _ = service.report_audio_ended();
                    }
                    needs_snapshot = true;
                }
                ("live-audio", MediaEvent::Error(message)) => {
                    if let Some(service) = self.service_ref() {
                        let _ = service.report_audio_error(&message);
                    }
                    self.toast(format!("Audio Live: {message}"), ToastKind::Error);
                    needs_snapshot = true;
                }
                ("live-background", MediaEvent::Error(message)) => {
                    self.toast(
                        format!("Video Latar gagal diputar: {message}"),
                        ToastKind::Error,
                    );
                }
                _ => {}
            }
        }
        if needs_snapshot {
            self.refresh_snapshot();
        }
        // Audio-only playback produces no frames, so no other code path would
        // schedule a repaint and the Live transport clock would stay frozen
        // until the next mouse or keyboard event.
        let ticking = [self.live_media.as_ref(), self.live_audio.as_ref()]
            .into_iter()
            .flatten()
            .any(|player| matches!(player.status, PlayerStatus::Loading | PlayerStatus::Playing));
        if ticking {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn update_transition_state(&mut self) {
        let Some(control) = self.control.clone() else {
            return;
        };
        let key = control
            .live
            .as_ref()
            .map(|live| (live.item_id.clone(), live.slide_index));
        if self.last_live_key != key {
            self.last_live_key = key;
            self.live_fade_duration_ms = if control.transition.kind == "fade" {
                control.transition.duration_ms
            } else {
                0
            };
            self.live_fade_started = (self.live_fade_duration_ms > 0).then(Instant::now);
        }
    }

    pub fn live_fade_alpha(&self) -> f32 {
        if self.live_fade_duration_ms == 0 {
            return 1.0;
        }
        let Some(started) = self.live_fade_started else {
            return 1.0;
        };
        (started.elapsed().as_secs_f32() * 1000.0 / self.live_fade_duration_ms as f32)
            .clamp(0.0, 1.0)
    }

    pub fn on_tick(&mut self, ctx: &egui::Context) {
        if (self.applied_ui_scale - self.settings.ui_scale).abs() > 0.001 {
            ctx.set_zoom_factor(self.settings.ui_scale);
            self.applied_ui_scale = self.settings.ui_scale;
        }
        if let Some(due) = self.scripture_search_due {
            let now = Instant::now();
            if now >= due {
                self.run_scripture_search();
            } else {
                ctx.request_repaint_after(due - now);
            }
        }
        self.poll_scripture_search();
        if self.dirty_songs {
            self.reload_songs();
        }
        if self.dirty_media {
            self.reload_media();
        }
        if self.dirty_backgrounds {
            self.reload_backgrounds();
        }
        if self.dirty_schedules {
            self.reload_schedules();
        }
        self.update_transition_state();
        self.sync_media(ctx);
        // Let the first frame reach the operator before any backup I/O.
        let check = ctx.cumulative_frame_nr() > 0
            && self
                .last_backup_check
                .is_none_or(|at| at.elapsed() > Duration::from_secs(3600));
        if check || self.backup_running {
            if check {
                self.last_backup_check = Some(Instant::now());
            }
            if let Some(service) = self.service_ref() {
                match service.poll_automatic_backup(check) {
                    Ok(running) => self.backup_running = running,
                    Err(error) => {
                        self.backup_running = false;
                        self.error(format!("Cadangan otomatis gagal. {error}"));
                    }
                }
            }
        }
        if self.live_fade_duration_ms > 0
            && self.live_fade_started.is_some_and(|started| {
                started.elapsed().as_millis() < self.live_fade_duration_ms as u128
            })
        {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        if self.preview_poster_player.is_some() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        theme::schedule_gradient(
            ctx,
            &self.settings,
            self.control.as_ref().is_some_and(|c| c.live.is_some()),
        );
    }

    pub fn reserved_stage(&self) -> Option<&str> {
        if self.stage_open || self.settings.stage_monitor.is_some() {
            self.stage_monitor.as_deref()
        } else {
            None
        }
    }

    pub fn set_stage_open(&mut self, open: bool) {
        if open
            && self
                .monitor_for_key(self.stage_monitor.as_deref())
                .is_none()
        {
            self.error("Monitor Panggung tidak terdeteksi.");
            return;
        }
        if open && self.audience_open && self.stage_monitor == self.audience_monitor {
            self.error("Pilih monitor Panggung yang terpisah dari Audiens.");
            return;
        }
        self.stage_open = open;
        if open {
            self.toast(
                "Monitor panggung terbuka — tekan Esc untuk menutupnya.",
                ToastKind::Info,
            );
        }
    }

    pub fn set_layout_locked(&mut self, locked: bool) {
        if self.settings.layout_locked == locked {
            return;
        }
        let previous = self.settings.layout_locked;
        self.settings.layout_locked = locked;
        if let Some(service) = self.service() {
            match service.save_settings(self.settings.clone()) {
                Ok(saved) => self.settings = saved,
                Err(error) => {
                    self.settings.layout_locked = previous;
                    self.error(error);
                    return;
                }
            }
        }
        self.toast(
            if locked {
                "Tata letak dikunci. Garis pemisah tidak dapat digeser."
            } else {
                "Tata letak bebas. Seret garis pemisah untuk mengatur kolom."
            },
            ToastKind::Info,
        );
    }

    pub fn reset_layout(&mut self) {
        self.layout_epoch = self.layout_epoch.wrapping_add(1);
        if self.settings.layout_locked {
            self.settings.layout_locked = false;
            if let Some(service) = self.service() {
                if let Err(error) = service.save_settings(self.settings.clone()) {
                    self.error(error);
                }
            }
        }
        self.toast("Tata letak diatur ulang ke ukuran awal.", ToastKind::Info);
    }

    pub fn monitor_for_key(&self, key: Option<&str>) -> Option<&MonitorInfo> {
        key.and_then(|key| self.monitors.iter().find(|m| m.key == key))
    }

    pub fn asset_thumbnail(
        &mut self,
        ctx: &egui::Context,
        asset_id: &str,
    ) -> Option<egui::TextureHandle> {
        let asset = self
            .background_assets
            .iter()
            .chain(&self.media_assets)
            .find(|asset| asset.id == asset_id)?;
        self.images
            .video_thumbnail(ctx, &self.data_paths.as_ref()?.thumbnails_dir, asset)
    }

    pub fn service_ref(&self) -> Option<&WorshipService> {
        self.service.as_ref()
    }
}

fn live_media_key(view: &PresentedView) -> Option<String> {
    let media = view.media.as_ref()?;
    if !matches!(media.kind.as_str(), "video" | "audio") {
        return None;
    }
    Some(format!(
        "{}|{}|{}|{}",
        view.item_id, media.path, media.kind, media.loop_playback
    ))
}

fn background_video_key(view: &PresentedView) -> Option<String> {
    if view.background.kind != "video" {
        return None;
    }
    view.background.asset_path.clone()
}

fn reconcile_player(player: &mut MediaPlayer, status: &str, volume: f32, muted: bool) {
    if (player.volume - volume).abs() > 0.001 {
        player.set_volume(volume);
    }
    if player.muted != muted {
        player.set_muted(muted);
    }
    match status {
        "playing" => {
            if matches!(
                player.status,
                PlayerStatus::Ready | PlayerStatus::Paused | PlayerStatus::Stopped
            ) {
                player.play();
            }
        }
        "paused" => {
            if player.status == PlayerStatus::Playing {
                player.pause();
            }
        }
        "stopped" => {
            if matches!(
                player.status,
                PlayerStatus::Playing | PlayerStatus::Paused | PlayerStatus::Ended
            ) {
                player.stop();
            }
        }
        _ => {}
    }
}

impl eframe::App for NativeApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(fatal) = self.fatal.clone() {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::NONE
                        .fill(self.theme.operator.bg)
                        .inner_margin(24.0),
                )
                .show(ui, |ui| {
                    ui.heading("Anggur Baru Worship Deck tidak dapat dimulai");
                    ui.add_space(10.0);
                    ui.label(fatal);
                    ui.add_space(16.0);
                    if ui.button("Keluar").clicked() {
                        std::process::exit(1);
                    }
                });
            return;
        }
        self.check_audience(false);
        self.on_tick(&ctx);
        workspace::draw(self, ui);
        crate::dialogs::show(self, &ctx);
        self.mobile_remote.draw(&ctx);
        if matches!(self.dialog, Dialog::None) && !ctx.egui_wants_keyboard_input() {
            self.handle_shortcuts(&ctx);
        }
        let pending_local_action = self.process_actions();
        let mobile_direction = self.mobile_remote.tick(
            self.control.as_deref(),
            !pending_local_action && matches!(self.dialog, Dialog::None),
        );
        if let Some(direction) = mobile_direction {
            use crate::mobile_remote::Direction;
            self.request(match direction {
                Direction::Previous => AppAction::PreviousSlide,
                Direction::Forward => AppAction::NextSlide,
            });
            self.process_actions();
            self.mobile_remote.tick(self.control.as_deref(), false);
        }
        if pending_local_action || mobile_direction.is_some() {
            self.update_transition_state();
            ctx.request_repaint();
        }
        if self.theme_dirty {
            theme::apply(&ctx, &self.theme);
            self.theme_dirty = false;
        }
        self.draw_toast(&ctx);
        crate::outputs::show(self, &ctx);
        ctx.request_repaint_after(Duration::from_millis(120));
    }

    fn on_exit(&mut self) {
        if let Some(service) = &self.service {
            service.shutdown();
        }
    }
}

impl NativeApp {
    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let Some(control) = self.control.clone() else {
            return;
        };
        let has_live = control.live.is_some();
        let can_go_live = control.can_go_live;
        let has_schedule = self.schedule.is_some();
        let mode = control.mode;
        let no_focus = ctx.memory(|memory| memory.focused().is_none());
        let mut requested: Vec<AppAction> = Vec::new();
        ctx.input_mut(|input| {
            use egui::{Key, Modifiers};
            if input.consume_key(Modifiers::NONE, Key::F7) {
                self.request_audience(!self.audience_open);
            }
            if input.consume_key(Modifiers::NONE, Key::F8) {
                let open = !self.stage_open;
                self.set_stage_open(open);
            }
            if self.stage_open && input.consume_key(Modifiers::NONE, Key::Escape) {
                self.set_stage_open(false);
            }
            if has_schedule && input.consume_key(Modifiers::CTRL, Key::S) {
                requested.push(AppAction::SaveSchedule);
            }
            if has_schedule && no_focus {
                let moving = self.selected_item_id.clone();
                if input.consume_key(Modifiers::ALT, Key::ArrowUp) {
                    if let Some(id) = moving.clone() {
                        requested.push(AppAction::MoveItem { id, delta: -1 });
                    }
                }
                if input.consume_key(Modifiers::ALT, Key::ArrowDown) {
                    if let Some(id) = moving {
                        requested.push(AppAction::MoveItem { id, delta: 1 });
                    }
                }
            }
            if has_live && input.consume_key(Modifiers::CTRL, Key::B) {
                requested.push(AppAction::SetMode(if mode == OutputMode::Black {
                    OutputMode::Normal
                } else {
                    OutputMode::Black
                }));
            }
            if has_live && input.consume_key(Modifiers::CTRL | Modifiers::SHIFT, Key::C) {
                // Ctrl+C belongs to the system clipboard so selected verse text
                // can be copied; Clear uses Ctrl+Shift+C instead.
                requested.push(AppAction::SetMode(if mode == OutputMode::ClearText {
                    OutputMode::Normal
                } else {
                    OutputMode::ClearText
                }));
            }
            if has_live && input.consume_key(Modifiers::CTRL, Key::L) {
                requested.push(AppAction::SetMode(if mode == OutputMode::Logo {
                    OutputMode::Normal
                } else {
                    OutputMode::Logo
                }));
            }
            if can_go_live && input.consume_key(Modifiers::NONE, Key::F5) {
                requested.push(AppAction::GoLive);
            }
            if has_live && input.consume_key(Modifiers::NONE, Key::F6) {
                requested.push(AppAction::StopLive);
            }
            if has_live {
                if input.consume_key(Modifiers::NONE, Key::PageDown) {
                    requested.push(AppAction::NextItem);
                }
                if input.consume_key(Modifiers::NONE, Key::PageUp) {
                    requested.push(AppAction::PreviousItem);
                }
                if input.consume_key(Modifiers::NONE, Key::N)
                    || input.consume_key(Modifiers::NONE, Key::ArrowDown)
                {
                    requested.push(AppAction::NextSlide);
                }
                if input.consume_key(Modifiers::NONE, Key::P)
                    || input.consume_key(Modifiers::NONE, Key::ArrowUp)
                {
                    requested.push(AppAction::PreviousSlide);
                }
                if no_focus {
                    if input.consume_key(Modifiers::NONE, Key::Space) {
                        requested.push(AppAction::NextSlide);
                    }
                    if input.consume_key(Modifiers::NONE, Key::Backspace) {
                        requested.push(AppAction::PreviousSlide);
                    }
                }
                if input.consume_key(Modifiers::NONE, Key::Home) {
                    requested.push(AppAction::FirstSlide);
                }
                if input.consume_key(Modifiers::NONE, Key::End) {
                    requested.push(AppAction::LastSlide);
                }
                for (key, section) in [
                    (Key::V, "verse"),
                    (Key::C, "chorus"),
                    (Key::B, "bridge"),
                    (Key::T, "tag"),
                    (Key::I, "intro"),
                    (Key::E, "ending"),
                    (Key::R, "pre_chorus"),
                ] {
                    if input.consume_key(Modifiers::NONE, key) {
                        requested.push(AppAction::JumpSection(section.to_string()));
                    }
                }
            }
        });
        for action in requested {
            self.request(action);
        }
    }

    fn draw_toast(&mut self, ctx: &egui::Context) {
        let Some(toast) = &self.toast else { return };
        if Instant::now() >= toast.until {
            self.toast = None;
            return;
        }
        let p = self.theme.operator;
        let (fill, stroke) = match toast.kind {
            ToastKind::Info => (p.panel_alt, p.blue),
            ToastKind::Success => (p.panel_alt, p.ok),
            ToastKind::Error => (p.panel_alt, p.danger),
        };
        egui::Area::new(egui::Id::unique("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -52.0])
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(fill)
                    .stroke(egui::Stroke::new(1.0, stroke))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(16, 10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.colored_label(
                                stroke,
                                match toast.kind {
                                    ToastKind::Info => "●",
                                    ToastKind::Success => "✓",
                                    ToastKind::Error => "!",
                                },
                            );
                            ui.label(egui::RichText::new(&toast.text).color(p.text));
                        });
                    });
            });
    }
}

fn initialize() -> Result<(WorshipService, AppSettings, StartupInfo, DataPaths), String> {
    let paths = DataPaths::resolve().map_err(|e| e.to_string())?;
    paths.ensure_dirs().map_err(|e| e.to_string())?;
    worship_core::logging::init(&paths).map_err(|e| e.to_string())?;
    let service = WorshipService::open(paths.clone()).map_err(|e| e.to_string())?;
    let settings = service.settings().map_err(|e| e.to_string())?;
    let startup = service.startup_info().map_err(|e| e.to_string())?;
    Ok((service, settings, startup, paths))
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    fn screen(key: &str, primary: bool) -> MonitorInfo {
        MonitorInfo {
            key: key.into(),
            name: key.into(),
            width: 1280,
            height: 720,
            x: 0,
            y: 0,
            scale_factor: 1.0,
            is_primary: primary,
        }
    }
    #[test]
    fn reconnect_requires_fresh_confirmation_and_rejects_wrong_screens() {
        let mut r = AudienceRecovery::default();
        let screens = [
            screen("operator", true),
            screen("stage", false),
            screen("projector", false),
            screen("desk", false),
        ];
        r.observe(&screens[..2], Some("projector"));
        r.observe(&screens, Some("projector"));
        assert!(r.pending);
        for key in ["operator", "stage", "desk", "missing"] {
            r.choice = Some(key.into());
            assert_eq!(
                r.confirm(&screens, Some("stage"), |m| m.key == "desk"),
                None
            );
        }
        r.choice = Some("projector".into());
        assert_eq!(
            r.confirm(&screens[..2], Some("stage"), |m| m.key == "desk"),
            None
        );
        assert!(r.pending);
        r.choice = Some("projector".into());
        assert_eq!(
            r.confirm(&screens, Some("stage"), |m| m.key == "desk")
                .as_deref(),
            Some("projector")
        );
        assert!(!r.pending);
        r.observe(&[], Some("projector"));
        r.choice = Some("operator".into());
        r.primary_ack = true;
        assert_eq!(
            r.confirm(&screens, Some("stage"), |m| m.key == "desk")
                .as_deref(),
            Some("operator")
        );
    }
    #[test]
    fn rejected_confirmation_invalidates_prior_primary_consent() {
        let mut recovery = AudienceRecovery {
            pending: true,
            choice: Some("P".into()),
            primary_ack: true,
        };
        let displays = [screen("P", true)];
        assert!(recovery.confirm(&displays, None, |_| true).is_none());
        assert!(recovery.pending);
        assert!(recovery.confirm(&displays, None, |_| false).is_none());
        assert!(recovery.choice.is_none());
        assert!(!recovery.primary_ack);
    }

    #[test]
    fn live_navigation_remains_available_during_loss() {
        use AppAction::*;
        let mut r = AudienceRecovery::default();
        r.observe(&[], Some("projector"));
        for a in [
            GoLive,
            GoLiveItem("x".into()),
            SetVjBackground("x".into()),
            ClearVj,
        ] {
            assert!(!r.allows(&a));
        }
        assert!(
            r.allows(&NextSlide)
                && r.allows(&PreviousSlide)
                && r.allows(&JumpSlide(3))
                && r.allows(&StopLive)
        );
        assert!(r.allows(&PreviewSong("x".into())));
        assert!(r.allows(&OpenSchedule("other".into())));
    }
}

#[derive(Default)]
pub struct AudienceRecovery {
    pub pending: bool,
    pub choice: Option<String>,
    pub primary_ack: bool,
}

impl AudienceRecovery {
    fn observe(&mut self, screens: &[MonitorInfo], target: Option<&str>) {
        if !screens.iter().any(|m| Some(m.key.as_str()) == target) {
            self.pending = true;
        }
        if !screens
            .iter()
            .any(|m| Some(m.key.as_str()) == self.choice.as_deref())
        {
            self.choice = None;
            self.primary_ack = false;
        }
    }

    fn allows(&self, action: &AppAction) -> bool {
        !self.pending
            || !matches!(
                action,
                AppAction::GoLive
                    | AppAction::GoLiveItem(_)
                    | AppAction::SetVjBackground(_)
                    | AppAction::ClearVj
            )
    }

    pub fn confirm(
        &mut self,
        screens: &[MonitorInfo],
        stage: Option<&str>,
        operator: impl Fn(&MonitorInfo) -> bool,
    ) -> Option<String> {
        // A failed validation consumes the selection and any primary-screen consent.
        let choice = self.choice.take()?;
        let primary_ack = std::mem::take(&mut self.primary_ack);
        let m = screens.iter().find(|m| m.key == choice)?;
        if !self.pending
            || Some(choice.as_str()) == stage
            || operator(m)
            || (m.is_primary && !primary_ack)
        {
            return None;
        }
        *self = Self::default();
        Some(m.key.clone())
    }
}

impl NativeApp {
    fn check_audience(&mut self, force: bool) {
        if !force
            && self
                .last_screen_check
                .is_some_and(|t| t.elapsed() < Duration::from_millis(300))
        {
            return;
        }
        self.last_screen_check = Some(Instant::now());
        let fresh = platform::list_monitors().unwrap_or_default();
        let pending = self.recovery.pending;
        self.recovery
            .observe(&fresh, self.audience_monitor.as_deref());
        if self.stage_open && self.stage_monitor == self.audience_monitor && self.audience_open {
            self.recovery.pending = true;
        }
        if self.recovery.pending {
            self.audience_open = false;
            if !pending {
                self.error("Audiens terputus. Pilih tujuan di Layar.");
            }
        }
        if self.stage_open
            && !fresh
                .iter()
                .any(|m| Some(&m.key) == self.stage_monitor.as_ref())
        {
            self.stage_open = false;
            self.error("Monitor Panggung tidak terdeteksi.");
        }
        self.monitors = fresh;
    }

    pub fn request_audience(&mut self, open: bool) {
        if open {
            self.check_audience(true);
        }
        if open && self.stage_open && self.stage_monitor == self.audience_monitor {
            self.recovery.pending = true;
        }
        self.audience_open = open && !self.recovery.pending;
        if open && self.recovery.pending {
            self.error("Pilih tujuan Audiens di Layar.");
        }
    }

    pub fn confirm_audience(&mut self) {
        self.check_audience(true);
        let Some(rect) = platform::operator_bounds() else {
            self.error("Layar operator tidak terdeteksi.");
            return;
        };
        let stage = self.reserved_stage().map(str::to_owned);
        let Some(key) = self
            .recovery
            .confirm(&self.monitors, stage.as_deref(), |m| {
                platform::overlaps_operator(m, &rect)
            })
        else {
            self.error("Pilih monitor terpisah dari operator dan Panggung.");
            return;
        };
        self.audience_monitor = Some(key);
        self.audience_mode_transition = true;
        self.audience_open = true;
    }
}
