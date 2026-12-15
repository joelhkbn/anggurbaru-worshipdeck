#[cfg(test)]
use crate::error::now_iso;
use crate::models::{ActiveAlert, ResolvedBackground, TextStyle};
use serde::{Deserialize, Serialize};

pub const EVENT_AUDIENCE_STATE: &str = "presentation:audience";
pub const EVENT_CONTROL_STATE: &str = "presentation:control";
pub const EVENT_STAGE_PRIVATE: &str = "presentation:stage-private";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    Normal,
    Black,
    ClearText,
    Logo,
}

impl OutputMode {}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransitionConfig {
    pub kind: String,
    pub duration_ms: u32,
}

impl Default for TransitionConfig {
    fn default() -> Self {
        Self {
            kind: "cut".into(),
            duration_ms: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputConfig {
    pub transition: TransitionConfig,
    pub output_aspect: String,
    pub safe_margin_pct: f32,
    pub logo_path: Option<String>,
    pub master_volume: f32,
    pub min_font_px: u32,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            transition: TransitionConfig::default(),
            output_aspect: "auto".into(),
            safe_margin_pct: 5.0,
            logo_path: None,
            master_volume: 1.0,
            min_font_px: 24,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackState {
    pub status: String,
    pub volume: f32,
    pub muted: bool,
    pub generation: u64,
    pub error: Option<String>,
    pub duration_ms: Option<i64>,
    pub loop_playback: bool,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            status: "stopped".into(),
            volume: 1.0,
            muted: false,
            generation: 0,
            error: None,
            duration_ms: None,
            loop_playback: false,
        }
    }
}

impl PlaybackState {
    pub fn for_media(
        kind: &str,
        duration_ms: Option<i64>,
        volume: f32,
        loop_playback: bool,
    ) -> Self {
        let autoplay = kind == "video" || kind == "audio";
        Self {
            status: if autoplay { "playing" } else { "stopped" }.into(),
            volume,
            muted: false,
            generation: 1,
            error: None,
            duration_ms,
            loop_playback,
        }
    }

    pub fn for_audio(
        volume: f32,
        muted: bool,
        loop_playback: bool,
        duration_ms: Option<i64>,
    ) -> Self {
        Self {
            status: "playing".into(),
            volume,
            muted,
            generation: 1,
            error: None,
            duration_ms,
            loop_playback,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderSlide {
    pub content: String,
    pub tag_type: String,
    pub tag_label: String,
    pub reference: Option<String>,
    pub style: TextStyle,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderMedia {
    pub path: String,
    pub kind: String,
    pub mime: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub duration_ms: Option<i64>,
    pub fit: String,
    pub sha256: Option<String>,
    pub volume: f32,
    pub loop_playback: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderAudio {
    pub path: String,
    pub name: String,
    pub mime: Option<String>,
    pub duration_ms: Option<i64>,
    pub loop_playback: bool,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentedItem {
    pub item_type: String,
    pub title: String,
    pub slides: Vec<RenderSlide>,
    pub show_labels: bool,
    pub show_reference: bool,
    pub media: Option<RenderMedia>,
    pub background: Option<ResolvedBackground>,
    pub audio: Option<RenderAudio>,
    pub audio_volume: f32,
    pub audio_muted: bool,
    pub audio_loop: bool,
}

impl PresentedItem {
    pub fn slide_count(&self) -> usize {
        if self.item_type == "background" {
            return 0;
        }
        self.slides.len().max(1)
    }

    pub fn slide_at(&self, index: usize) -> Option<&RenderSlide> {
        self.slides.get(index)
    }
}

#[derive(Debug, Clone)]
struct PreviewEntry {
    item_id: String,
    slide_index: usize,
    presented: PresentedItem,
    background_override: Option<ResolvedBackground>,
}

#[derive(Debug, Clone)]
struct LiveEntry {
    item_id: String,
    slide_index: usize,
    presented: PresentedItem,
    background_override: Option<ResolvedBackground>,
    preview_background: Option<ResolvedBackground>,
    carried_background: Option<ResolvedBackground>,
    playback: PlaybackState,
    audio_playback: PlaybackState,
}

impl LiveEntry {
    fn effective_background(&self) -> Option<&ResolvedBackground> {
        self.background_override
            .as_ref()
            .or(self.preview_background.as_ref())
            .or(self.presented.background.as_ref())
            .or(self.carried_background.as_ref())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SlideSection {
    pub tag_type: String,
    pub tag_label: String,
    pub slide_index: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewSlideSummary {
    pub tag_type: String,
    pub tag_label: String,
    pub preview: String,
    #[serde(default)]
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSlideSummary {
    pub tag_label: String,
    pub content: String,
}

/// Resource previews are ad-hoc items that are not stored in the schedule.
/// They can still be sent live; next/previous schedule navigation is skipped.
pub fn resource_song_preview_id(song_id: &str) -> String {
    format!("__resource_song__{song_id}")
}

pub fn resource_scripture_preview_id(version_id: &str, reference: &str) -> String {
    format!("__resource_scripture__{version_id}:{reference}")
}

pub fn resource_media_preview_id(media_id: &str) -> String {
    format!("__resource_media__{media_id}")
}

pub fn is_resource_preview_id(item_id: &str) -> bool {
    item_id.starts_with("__resource_")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentedView {
    pub item_id: String,
    pub item_type: String,
    pub title: String,
    pub slide_index: usize,
    pub slide_count: usize,
    pub slide: Option<RenderSlide>,
    pub next_slide: Option<RenderSlide>,
    pub sections: Vec<SlideSection>,
    pub show_labels: bool,
    pub show_reference: bool,
    pub background: ResolvedBackground,
    pub media: Option<RenderMedia>,
    pub audio: Option<RenderAudio>,
    pub playback: PlaybackState,
    pub audio_playback: PlaybackState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudienceSnapshot {
    pub revision: u64,
    pub mode: OutputMode,
    pub live: Option<PresentedView>,
    pub logo_path: Option<String>,
    pub transition: TransitionConfig,
    pub output_aspect: String,
    pub safe_margin_pct: f32,
    pub master_volume: f32,
    pub min_font_px: u32,
    pub alert: Option<ActiveAlert>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlSnapshot {
    pub revision: u64,
    pub schedule_id: Option<String>,
    pub preview: Option<PresentedView>,
    pub preview_slides: Vec<PreviewSlideSummary>,
    pub live: Option<PresentedView>,
    /// In presentation order. The active index is `live.slide_index`.
    #[serde(default)]
    pub live_slides: Vec<LiveSlideSummary>,
    pub mode: OutputMode,
    pub transition: TransitionConfig,
    pub output_aspect: String,
    pub safe_margin_pct: f32,
    pub logo_path: Option<String>,
    pub alert: Option<ActiveAlert>,
    pub stage_alert: Option<ActiveAlert>,
    pub master_volume: f32,
    pub min_font_px: u32,
    pub can_go_live: bool,
    /// True saat operator memasang latar VJ pada output Live (menimpa latar item).
    #[serde(default)]
    pub vj_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StagePrivateSnapshot {
    pub revision: u64,
    pub notes: Option<String>,
    pub notes_enabled: bool,
    pub stage_alert: Option<ActiveAlert>,
    pub clock_24h: bool,
    pub item_title: Option<String>,
    pub slide_index: Option<usize>,
    pub slide_count: Option<usize>,
}

pub struct PresentationEngine {
    revision: u64,
    schedule_id: Option<String>,
    preview: Option<PreviewEntry>,
    live: Option<LiveEntry>,
    mode: OutputMode,
    alert: Option<ActiveAlert>,
    alert_queue: Vec<ActiveAlert>,
    stage_alert: Option<ActiveAlert>,
    stage_alert_queue: Vec<ActiveAlert>,
    global_background: ResolvedBackground,
    clear_on_slide_change: bool,
    config: OutputConfig,
}

impl Default for PresentationEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PresentationEngine {
    pub fn new() -> Self {
        Self {
            revision: 0,
            schedule_id: None,
            preview: None,
            live: None,
            mode: OutputMode::Normal,
            alert: None,
            alert_queue: Vec::new(),
            stage_alert: None,
            stage_alert_queue: Vec::new(),
            global_background: ResolvedBackground::default(),
            clear_on_slide_change: false,
            config: OutputConfig::default(),
        }
    }

    pub fn schedule_id(&self) -> Option<&str> {
        self.schedule_id.as_deref()
    }

    pub fn set_schedule(&mut self, schedule_id: Option<String>) {
        if self.schedule_id != schedule_id {
            self.schedule_id = schedule_id;
            self.bump();
        }
    }

    pub fn set_config(&mut self, config: OutputConfig) {
        self.config = config;
        self.bump();
    }

    pub fn set_global_background(&mut self, background: ResolvedBackground) {
        self.global_background = background;
        self.bump();
    }

    pub(crate) fn set_clear_on_slide_change(&mut self, enabled: bool) {
        self.clear_on_slide_change = enabled;
    }

    pub fn preview_item_id(&self) -> Option<&str> {
        self.preview.as_ref().map(|p| p.item_id.as_str())
    }

    pub fn live_item_id(&self) -> Option<&str> {
        self.live.as_ref().map(|l| l.item_id.as_str())
    }

    pub fn set_preview(&mut self, item_id: String, presented: PresentedItem, slide_index: usize) {
        let slide_index = slide_index.min(presented.slide_count().saturating_sub(1));
        let background_override = self
            .preview
            .as_ref()
            .filter(|entry| entry.item_id == item_id)
            .and_then(|entry| entry.background_override.clone());
        self.preview = Some(PreviewEntry {
            item_id,
            slide_index,
            presented,
            background_override,
        });
        self.bump();
    }

    pub fn select_preview_slide(&mut self, slide_index: usize) {
        if let Some(preview) = &mut self.preview {
            let max = preview.presented.slide_count().saturating_sub(1);
            let next = slide_index.min(max);
            if preview.slide_index != next {
                preview.slide_index = next;
                self.bump();
            }
        }
    }

    pub fn clear_preview(&mut self) {
        if self.preview.is_some() {
            self.preview = None;
            self.bump();
        }
    }

    pub fn set_preview_background(
        &mut self,
        background: Option<ResolvedBackground>,
    ) -> Result<(), String> {
        let preview = self
            .preview
            .as_mut()
            .ok_or("Pilih item di Preview terlebih dahulu.")?;
        preview.background_override = background;
        self.bump();
        Ok(())
    }

    pub fn go_live(&mut self) -> Result<String, String> {
        let Some(preview) = self.preview.clone() else {
            return Err("Pilih item di Preview sebelum menekan Go Live.".into());
        };
        self.install_live(preview.item_id, preview.presented, preview.slide_index);
        if let Some(live) = &mut self.live {
            live.preview_background = preview.background_override;
        }
        Ok(self
            .live
            .as_ref()
            .map(|l| l.item_id.clone())
            .unwrap_or_default())
    }

    pub fn go_live_item(&mut self, item_id: String, presented: PresentedItem, slide_index: usize) {
        self.install_live(item_id, presented, slide_index);
    }

    fn install_live(&mut self, item_id: String, presented: PresentedItem, slide_index: usize) {
        let slide_index = slide_index.min(presented.slide_count().saturating_sub(1));
        let playback = if let Some(media) = &presented.media {
            PlaybackState::for_media(
                &media.kind,
                media.duration_ms,
                media.volume,
                media.loop_playback,
            )
        } else {
            PlaybackState::default()
        };
        let audio_playback = if presented.audio.is_some() {
            PlaybackState::for_audio(
                presented.audio_volume,
                presented.audio_muted,
                presented.audio_loop,
                presented.audio.as_ref().and_then(|a| a.duration_ms),
            )
        } else {
            PlaybackState::default()
        };
        // A foreground video or image obscures its background. Do not carry
        // that hidden layer to the next song.
        let carried_background = self
            .live
            .as_ref()
            .filter(|live| {
                !live
                    .presented
                    .media
                    .as_ref()
                    .is_some_and(|m| matches!(m.kind.as_str(), "video" | "image"))
            })
            .and_then(LiveEntry::effective_background)
            .cloned();
        self.live = Some(LiveEntry {
            item_id,
            slide_index,
            presented,
            background_override: None,
            preview_background: None,
            carried_background,
            playback,
            audio_playback,
        });
        self.mode = OutputMode::Normal;
        self.bump();
    }

    pub fn clear_live(&mut self) {
        if self.live.is_some() {
            self.live = None;
            self.mode = OutputMode::Normal;
            self.bump();
        }
    }

    pub fn update_live_presented(&mut self, presented: PresentedItem) {
        if let Some(live) = &mut self.live {
            let max = presented.slide_count().saturating_sub(1);
            live.slide_index = live.slide_index.min(max);
            let old_media = live.presented.media.as_ref().map(|m| m.path.clone());
            let new_media = presented.media.as_ref().map(|m| m.path.clone());
            let old_audio = live.presented.audio.as_ref().map(|a| a.path.clone());
            let new_audio = presented.audio.as_ref().map(|a| a.path.clone());
            if old_media != new_media {
                live.playback = if let Some(media) = &presented.media {
                    PlaybackState::for_media(
                        &media.kind,
                        media.duration_ms,
                        media.volume,
                        media.loop_playback,
                    )
                } else {
                    PlaybackState::default()
                };
            }
            if old_audio != new_audio {
                live.audio_playback = if presented.audio.is_some() {
                    PlaybackState::for_audio(
                        presented.audio_volume,
                        presented.audio_muted,
                        presented.audio_loop,
                        presented.audio.as_ref().and_then(|a| a.duration_ms),
                    )
                } else {
                    PlaybackState::default()
                };
            }
            live.presented = presented;
            self.bump();
        }
    }

    pub fn update_preview_presented(&mut self, presented: PresentedItem) {
        if let Some(preview) = &mut self.preview {
            let max = presented.slide_count().saturating_sub(1);
            preview.slide_index = preview.slide_index.min(max);
            preview.presented = presented;
            self.bump();
        }
    }

    pub fn remove_item(&mut self, item_id: &str) {
        let mut changed = false;
        if self.preview.as_ref().is_some_and(|p| p.item_id == item_id) {
            self.preview = None;
            changed = true;
        }
        if self.live.as_ref().is_some_and(|l| l.item_id == item_id) {
            self.live = None;
            self.mode = OutputMode::Normal;
            changed = true;
        }
        if changed {
            self.bump();
        }
    }

    pub fn next_slide(&mut self) {
        if let Some(live) = &self.live {
            self.jump_slide(live.slide_index.saturating_add(2));
        }
    }

    pub fn previous_slide(&mut self) {
        if let Some(live) = &self.live {
            self.jump_slide(live.slide_index);
        }
    }

    pub fn first_slide(&mut self) {
        self.jump_slide(1);
    }

    pub fn last_slide(&mut self) {
        if let Some(live) = &self.live {
            self.jump_slide(live.presented.slide_count());
        }
    }

    pub fn jump_slide(&mut self, one_based: usize) {
        if let Some(live) = &mut self.live {
            let index = one_based.saturating_sub(1);
            let clamped = index.min(live.presented.slide_count().saturating_sub(1));
            if live.slide_index != clamped {
                live.slide_index = clamped;
                if self.clear_on_slide_change && self.mode == OutputMode::ClearText {
                    self.mode = OutputMode::Normal;
                }
                self.bump();
            }
        }
    }

    pub fn jump_section(&mut self, section: &str) -> Result<usize, String> {
        let key = normalize_section(section);
        if key.is_empty() {
            return Err("Bagian lagu tidak boleh kosong.".into());
        }
        let Some(live) = &self.live else {
            return Err("Belum ada item Live. Tekan Go Live terlebih dahulu.".into());
        };
        let matches: Vec<usize> = live
            .presented
            .slides
            .iter()
            .enumerate()
            .filter_map(|(index, slide)| slide_section_matches(slide, &key).then_some(index))
            .collect();
        if matches.is_empty() {
            return Err(format!(
                "Item Live tidak memiliki bagian \"{}\".",
                section.trim()
            ));
        }
        let next = matches
            .iter()
            .copied()
            .find(|index| *index > live.slide_index)
            .unwrap_or(matches[0]);
        self.jump_slide(next + 1);
        Ok(next)
    }

    pub fn set_output_mode(&mut self, mode: OutputMode) {
        if self.mode != mode {
            self.mode = mode;
            self.bump();
        }
    }

    /// Starts Latar Live Mandiri when no item is on air. Preview stays independent.
    pub fn set_vj_background(&mut self, background: ResolvedBackground) -> Result<(), String> {
        if self.live.is_none() {
            self.install_live(
                "__resource_background__".into(),
                PresentedItem {
                    item_type: "background".into(),
                    title: "Latar Live Mandiri".into(),
                    slides: Vec::new(),
                    show_labels: false,
                    show_reference: false,
                    media: None,
                    background: None,
                    audio: None,
                    audio_volume: 0.0,
                    audio_muted: true,
                    audio_loop: false,
                },
                0,
            );
        }
        if let Some(live) = &mut self.live {
            live.background_override = Some(background);
            self.bump();
        }
        Ok(())
    }

    pub fn clear_vj_background(&mut self) {
        if let Some(live) = &mut self.live {
            if live.presented.item_type == "background" {
                self.clear_live();
                return;
            }
            if live.background_override.is_some() {
                live.background_override = None;
                self.bump();
            }
        }
    }

    pub fn set_playback_status(&mut self, playing: bool) -> Result<(), String> {
        let Some(live) = &mut self.live else {
            return Err("Tidak ada media Live.".into());
        };
        if live.presented.media.is_none() {
            return Err("Item Live bukan media yang dapat diputar.".into());
        }
        live.playback.status = if playing { "playing" } else { "paused" }.into();
        live.playback.error = None;
        live.playback.generation += 1;
        self.bump();
        Ok(())
    }

    pub fn stop_playback(&mut self) -> Result<(), String> {
        let Some(live) = &mut self.live else {
            return Err("Tidak ada media Live.".into());
        };
        if live.presented.media.is_none() {
            return Err("Item Live bukan media yang dapat diputar.".into());
        }
        live.playback.status = "stopped".into();
        live.playback.error = None;
        live.playback.generation += 1;
        self.bump();
        Ok(())
    }

    pub fn set_playback_volume(&mut self, volume: f32, muted: bool) -> Result<(), String> {
        let Some(live) = &mut self.live else {
            return Err("Tidak ada media Live.".into());
        };
        if live.presented.media.is_none() {
            return Err("Item Live bukan media yang dapat diputar.".into());
        }
        live.playback.volume = volume.clamp(0.0, 1.0);
        live.playback.muted = muted;
        self.bump();
        Ok(())
    }

    pub fn report_media_error(&mut self, message: String) {
        if let Some(live) = &mut self.live {
            live.playback.status = "error".into();
            live.playback.error = Some(message);
            live.playback.generation += 1;
            self.bump();
        }
    }

    pub fn report_media_ended(&mut self) {
        if let Some(live) = &mut self.live {
            if live.playback.loop_playback {
                return;
            }
            if live.playback.status == "playing" {
                live.playback.status = "stopped".into();
                live.playback.generation += 1;
                self.bump();
            }
        }
    }

    pub fn set_audio_playing(&mut self, playing: bool) -> Result<(), String> {
        let Some(live) = &mut self.live else {
            return Err("Tidak ada audio latar Live.".into());
        };
        if live.presented.audio.is_none() {
            return Err("Item Live tidak memiliki audio latar.".into());
        }
        live.audio_playback.status = if playing { "playing" } else { "paused" }.into();
        live.audio_playback.generation += 1;
        self.bump();
        Ok(())
    }

    pub fn stop_audio(&mut self) -> Result<(), String> {
        let Some(live) = &mut self.live else {
            return Err("Tidak ada audio latar Live.".into());
        };
        if live.presented.audio.is_none() {
            return Err("Item Live tidak memiliki audio latar.".into());
        }
        live.audio_playback.status = "stopped".into();
        live.audio_playback.generation += 1;
        self.bump();
        Ok(())
    }

    pub fn set_audio_volume(&mut self, volume: f32, muted: bool) -> Result<(), String> {
        let Some(live) = &mut self.live else {
            return Err("Tidak ada audio latar Live.".into());
        };
        if live.presented.audio.is_none() {
            return Err("Item Live tidak memiliki audio latar.".into());
        }
        live.audio_playback.volume = volume.clamp(0.0, 1.0);
        live.audio_playback.muted = muted;
        self.bump();
        Ok(())
    }

    pub fn report_audio_error(&mut self, message: String) {
        if let Some(live) = &mut self.live {
            live.audio_playback.status = "error".into();
            live.audio_playback.error = Some(message);
            live.audio_playback.generation += 1;
            self.bump();
        }
    }

    pub fn report_audio_ended(&mut self) {
        if let Some(live) = &mut self.live {
            if live.audio_playback.loop_playback {
                return;
            }
            if live.audio_playback.status == "playing" {
                live.audio_playback.status = "stopped".into();
                live.audio_playback.generation += 1;
                self.bump();
            }
        }
    }

    pub fn trigger_alert(&mut self, alert: ActiveAlert) {
        if alert.private_stage_only {
            Self::push_alert(&mut self.stage_alert, &mut self.stage_alert_queue, alert);
        } else {
            Self::push_alert(&mut self.alert, &mut self.alert_queue, alert);
        }
        self.bump();
    }

    fn push_alert(
        active: &mut Option<ActiveAlert>,
        queue: &mut Vec<ActiveAlert>,
        alert: ActiveAlert,
    ) {
        match active.take() {
            None => *active = Some(alert),
            Some(current) => {
                if alert.priority >= current.priority {
                    queue.push(current);
                    queue.sort_by_key(|entry| std::cmp::Reverse(entry.priority));
                    *active = Some(alert);
                } else {
                    queue.push(alert);
                    queue.sort_by_key(|entry| std::cmp::Reverse(entry.priority));
                    *active = Some(current);
                }
            }
        }
    }

    pub fn hide_alert(&mut self) {
        if self.alert.take().is_some() {
            self.bump();
        }
    }

    pub fn hide_stage_alert(&mut self) {
        if self.stage_alert.take().is_some() {
            self.bump();
        }
    }

    pub fn next_alert(&mut self) {
        self.alert = if self.alert_queue.is_empty() {
            None
        } else {
            Some(self.alert_queue.remove(0))
        };
        self.bump();
    }

    pub fn next_stage_alert(&mut self) {
        self.stage_alert = if self.stage_alert_queue.is_empty() {
            None
        } else {
            Some(self.stage_alert_queue.remove(0))
        };
        self.bump();
    }

    pub fn clear_alerts(&mut self) {
        self.alert = None;
        self.alert_queue.clear();
        self.stage_alert = None;
        self.stage_alert_queue.clear();
        self.bump();
    }

    fn bump(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }

    fn preview_view(&self) -> Option<PresentedView> {
        self.preview.as_ref().map(|p| {
            self.build_view(
                &p.item_id,
                &p.presented,
                p.slide_index,
                &p.background_override
                    .clone()
                    .unwrap_or_else(|| self.preview_background(&p.presented)),
                PlaybackState::default(),
                PlaybackState::default(),
            )
        })
    }

    fn live_view(&self) -> Option<PresentedView> {
        self.live.as_ref().map(|l| {
            let bg = l.effective_background().unwrap_or(&self.global_background);
            self.build_view(
                &l.item_id,
                &l.presented,
                l.slide_index,
                bg,
                l.playback.clone(),
                l.audio_playback.clone(),
            )
        })
    }

    fn preview_background(&self, presented: &PresentedItem) -> ResolvedBackground {
        presented
            .background
            .clone()
            .unwrap_or_else(|| self.global_background.clone())
    }

    fn build_view(
        &self,
        item_id: &str,
        presented: &PresentedItem,
        slide_index: usize,
        background: &ResolvedBackground,
        playback: PlaybackState,
        audio_playback: PlaybackState,
    ) -> PresentedView {
        let count = presented.slide_count();
        let slide = presented.slide_at(slide_index).cloned();
        let next_slide = presented.slide_at(slide_index + 1).cloned();
        let mut sections: Vec<SlideSection> = Vec::new();
        for (index, entry) in presented.slides.iter().enumerate() {
            let same_as_previous = sections.last().is_some_and(|section: &SlideSection| {
                section.tag_type == entry.tag_type && section.tag_label == entry.tag_label
            });
            if !same_as_previous {
                sections.push(SlideSection {
                    tag_type: entry.tag_type.clone(),
                    tag_label: entry.tag_label.clone(),
                    slide_index: index,
                });
            }
        }
        PresentedView {
            item_id: item_id.to_string(),
            item_type: presented.item_type.clone(),
            title: presented.title.clone(),
            slide_index,
            slide_count: count,
            slide,
            next_slide,
            sections,
            show_labels: presented.show_labels,
            show_reference: presented.show_reference,
            background: background.clone(),
            media: presented.media.clone(),
            audio: presented.audio.clone(),
            playback,
            audio_playback,
        }
    }

    pub fn audience_snapshot(&self) -> AudienceSnapshot {
        AudienceSnapshot {
            revision: self.revision,
            mode: self.mode,
            live: self.live_view(),
            logo_path: self.config.logo_path.clone(),
            transition: self.config.transition.clone(),
            output_aspect: self.config.output_aspect.clone(),
            safe_margin_pct: self.config.safe_margin_pct,
            master_volume: self.config.master_volume,
            min_font_px: self.config.min_font_px,
            alert: self.alert.clone().filter(|a| !a.private_stage_only),
        }
    }

    pub fn control_snapshot(&self) -> ControlSnapshot {
        let live = self.live_view();
        let preview = self.preview_view();
        let preview_slides = self
            .preview
            .as_ref()
            .map(|entry| {
                entry
                    .presented
                    .slides
                    .iter()
                    .map(|slide| PreviewSlideSummary {
                        tag_type: slide.tag_type.clone(),
                        tag_label: slide.tag_label.clone(),
                        preview: summarize_slide(&slide.content),
                        content: slide.content.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let live_slides = self
            .live
            .iter()
            .flat_map(|entry| &entry.presented.slides)
            .map(|slide| LiveSlideSummary {
                tag_label: slide.tag_label.clone(),
                content: slide.content.clone(),
            })
            .collect();
        ControlSnapshot {
            revision: self.revision,
            schedule_id: self.schedule_id.clone(),
            preview,
            preview_slides,
            can_go_live: self.preview.is_some(),
            live,
            live_slides,
            mode: self.mode,
            transition: self.config.transition.clone(),
            output_aspect: self.config.output_aspect.clone(),
            safe_margin_pct: self.config.safe_margin_pct,
            logo_path: self.config.logo_path.clone(),
            alert: self.alert.clone(),
            stage_alert: self.stage_alert.clone(),
            master_volume: self.config.master_volume,
            min_font_px: self.config.min_font_px,
            vj_active: self
                .live
                .as_ref()
                .is_some_and(|live| live.background_override.is_some()),
        }
    }

    pub fn stage_private_snapshot(
        &self,
        notes: Option<String>,
        notes_enabled: bool,
        clock_24h: bool,
    ) -> StagePrivateSnapshot {
        StagePrivateSnapshot {
            revision: self.revision,
            notes,
            notes_enabled,
            stage_alert: self.stage_alert.clone(),
            clock_24h,
            item_title: self.live.as_ref().map(|l| l.presented.title.clone()),
            slide_index: self.live.as_ref().map(|l| l.slide_index),
            slide_count: self.live.as_ref().map(|l| l.presented.slide_count()),
        }
    }
}

fn summarize_slide(content: &str) -> String {
    let trimmed = content.trim();
    let mut preview: String = trimmed.chars().take(240).collect();
    if trimmed.chars().count() > 240 {
        preview.push('…');
    }
    preview
}

fn normalize_section(value: &str) -> String {
    let normalized = value.trim().to_lowercase().replace(['-', ' '], "_");
    match normalized.as_str() {
        "prechorus" => "pre_chorus".into(),
        "refrain" => "chorus".into(),
        "end" => "ending".into(),
        other => other.to_string(),
    }
}

fn slide_section_matches(slide: &RenderSlide, key: &str) -> bool {
    normalize_section(&slide.tag_type) == key
        || normalize_section(&slide.tag_label).starts_with(key)
}

#[cfg(test)]
pub fn make_alert(text: &str, category: &str, priority: i64, private: bool) -> ActiveAlert {
    ActiveAlert {
        id: crate::error::new_id(),
        text: text.to_string(),
        category: category.to_string(),
        priority,
        display_mode: "static".into(),
        private_stage_only: private,
        showed_at: now_iso(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{TextAlign, TextVAlign};

    fn slide(content: &str, label: &str) -> RenderSlide {
        slide_tagged(content, label, "verse")
    }

    fn slide_tagged(content: &str, label: &str, tag_type: &str) -> RenderSlide {
        RenderSlide {
            content: content.into(),
            tag_type: tag_type.into(),
            tag_label: label.into(),
            reference: None,
            style: TextStyle {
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
            },
        }
    }

    fn presented(slides: Vec<RenderSlide>, media: Option<RenderMedia>) -> PresentedItem {
        PresentedItem {
            item_type: if media.is_some() {
                "media".into()
            } else {
                "song".into()
            },
            title: "Item uji".into(),
            slides,
            show_labels: true,
            show_reference: false,
            media,
            background: None,
            audio: None,
            audio_volume: 1.0,
            audio_muted: false,
            audio_loop: true,
        }
    }

    fn song_item() -> PresentedItem {
        presented(
            vec![
                slide_tagged("Satu", "Verse 1", "verse"),
                slide_tagged("Dua", "Chorus", "chorus"),
            ],
            None,
        )
    }

    fn video_item() -> PresentedItem {
        presented(
            Vec::new(),
            Some(RenderMedia {
                path: "video.mp4".into(),
                kind: "video".into(),
                mime: Some("video/mp4".into()),
                width: Some(16),
                height: Some(9),
                duration_ms: Some(1_000),
                fit: "cover".into(),
                sha256: None,
                volume: 1.0,
                loop_playback: true,
            }),
        )
    }

    #[test]
    fn video_to_song_switch_clears_media_and_vj_override() {
        let mut engine = PresentationEngine::new();
        let global = ResolvedBackground {
            kind: "image".into(),
            asset_path: Some("global.png".into()),
            ..ResolvedBackground::default()
        };
        engine.set_global_background(global.clone());
        engine.go_live_item("video".into(), video_item(), 0);
        assert!(engine.live_view().unwrap().media.is_some());

        let vj = ResolvedBackground {
            kind: "color".into(),
            color: Some("#ff0000".into()),
            ..ResolvedBackground::default()
        };
        engine.set_vj_background(vj).unwrap();
        assert_eq!(engine.live_view().unwrap().background.kind, "color");

        engine.go_live_item("song".into(), song_item(), 0);
        let live = engine.live_view().unwrap();
        assert_eq!(live.item_id, "song");
        assert!(live.media.is_none());
        assert!(live.audio.is_none());
        assert_eq!(live.background.kind, "image");
        assert_eq!(live.background.asset_path.as_deref(), Some("global.png"));
    }

    #[test]
    fn preview_changes_never_touch_live() {
        let mut engine = PresentationEngine::new();
        engine.set_preview("a".into(), song_item(), 0);
        engine.go_live().unwrap();
        assert_eq!(engine.live_item_id(), Some("a"));
        assert_eq!(engine.audience_snapshot().live.unwrap().slide_index, 0);

        engine.set_preview("b".into(), song_item(), 1);
        engine.select_preview_slide(1);
        let audience = engine.audience_snapshot();
        assert_eq!(audience.live.as_ref().unwrap().item_id, "a");
        assert_eq!(audience.live.as_ref().unwrap().slide_index, 0);
        assert_eq!(
            engine
                .control_snapshot()
                .preview
                .as_ref()
                .unwrap()
                .slide_index,
            1
        );
    }

    #[test]
    fn slide_navigation_only_changes_live() {
        let mut engine = PresentationEngine::new();
        engine.set_preview("a".into(), song_item(), 0);
        engine.go_live().unwrap();
        engine.set_preview("b".into(), song_item(), 0);
        engine.next_slide();
        assert_eq!(engine.live_view().unwrap().slide_index, 1);
        assert_eq!(
            engine
                .control_snapshot()
                .preview
                .as_ref()
                .unwrap()
                .slide_index,
            0
        );
    }

    #[test]
    fn control_snapshot_exposes_preview_slide_summaries() {
        let mut engine = PresentationEngine::new();
        engine.set_preview("a".into(), song_item(), 0);
        let snapshot = engine.control_snapshot();
        assert_eq!(snapshot.preview_slides.len(), 2);
        assert_eq!(snapshot.preview_slides[0].tag_type, "verse");
        assert_eq!(snapshot.preview_slides[0].tag_label, "Verse 1");
        assert_eq!(snapshot.preview_slides[0].preview, "Satu");
        assert_eq!(snapshot.preview_slides[1].tag_label, "Chorus");
    }

    #[test]
    fn live_slide_list_tracks_exact_slide_independently_of_preview() {
        let mut engine = PresentationEngine::new();
        let song = presented(
            vec![
                slide_tagged("Baris pertama", "Verse 1", "verse"),
                slide_tagged("Bagian ulangan", "Chorus", "chorus"),
                slide_tagged("Bait kedua\nBaris berikutnya", "Verse 2", "verse"),
            ],
            None,
        );
        engine.set_preview("song".into(), song, 0);
        let control = serde_json::to_value(engine.control_snapshot()).unwrap();
        assert_eq!(control["liveSlides"], serde_json::json!([]));

        engine.go_live().unwrap();
        engine.set_preview("next".into(), song_item(), 1);
        engine.jump_slide(3);

        let control = engine.control_snapshot();
        let serialized = serde_json::to_value(&control).unwrap();
        assert_eq!(serialized["liveSlides"][0]["tagLabel"], "Verse 1");
        assert_eq!(serialized["liveSlides"][1]["tagLabel"], "Chorus");
        assert_eq!(serialized["liveSlides"][2]["tagLabel"], "Verse 2");
        assert_eq!(
            serialized["liveSlides"][2]["content"],
            "Bait kedua\nBaris berikutnya"
        );
        assert_eq!(serialized["liveSlides"].as_array().unwrap().len(), 3);
        assert_eq!(control.live.unwrap().slide_index, 2);
        let preview = control.preview.unwrap();
        assert_eq!(preview.item_id, "next");
        assert_eq!(preview.slide_index, 1);
        let audience = engine.audience_snapshot();
        assert_eq!(audience.live.as_ref().unwrap().slide_index, 2);
        assert!(serde_json::to_value(audience)
            .unwrap()
            .get("liveSlides")
            .is_none());

        engine.clear_live();
        let control = serde_json::to_value(engine.control_snapshot()).unwrap();
        assert_eq!(control["liveSlides"], serde_json::json!([]));
    }

    #[test]
    fn section_jump_cycles_live_and_keeps_preview_independent() {
        let mut engine = PresentationEngine::new();
        let item = presented(
            vec![
                slide_tagged("V1", "Verse 1", "verse"),
                slide_tagged("C1", "Chorus", "chorus"),
                slide_tagged("V2", "Verse 2", "verse"),
                slide_tagged("C2", "Chorus 2", "chorus"),
                slide_tagged("B", "Bridge", "bridge"),
            ],
            None,
        );
        engine.set_preview("a".into(), item, 0);
        engine.go_live().unwrap();

        let sections = engine.control_snapshot().live.unwrap().sections;
        assert_eq!(sections.len(), 5);
        assert_eq!(sections[1].tag_type, "chorus");

        assert_eq!(engine.jump_section("chorus").unwrap(), 1);
        assert_eq!(engine.jump_section("chorus").unwrap(), 3);
        assert_eq!(engine.jump_section("chorus").unwrap(), 1);
        assert_eq!(
            engine.jump_section("pre-chorus").unwrap_err(),
            "Item Live tidak memiliki bagian \"pre-chorus\"."
        );
        assert_eq!(engine.control_snapshot().preview.unwrap().slide_index, 0);
        assert_eq!(
            engine
                .control_snapshot()
                .live
                .unwrap()
                .slide
                .as_ref()
                .unwrap()
                .content,
            "C1"
        );
    }

    #[test]
    fn temporary_scripture_preview_is_go_live_capable() {
        let mut engine = PresentationEngine::new();
        engine.set_preview(resource_song_preview_id("demo"), song_item(), 0);
        assert!(engine.control_snapshot().can_go_live);
        // The application layer converts a temporary scripture preview into a
        // real schedule item before installing it live.
    }

    #[test]
    fn go_live_uses_preview_slide_and_sets_normal_mode() {
        let mut engine = PresentationEngine::new();
        engine.set_preview("a".into(), song_item(), 1);
        engine.set_output_mode(OutputMode::Black);
        engine.go_live().unwrap();
        let audience = engine.audience_snapshot();
        assert_eq!(audience.mode, OutputMode::Normal);
        assert_eq!(audience.live.as_ref().unwrap().slide_index, 1);
    }

    #[test]
    fn black_clear_logo_restore_exact_live_state() {
        let mut engine = PresentationEngine::new();
        engine.set_preview("a".into(), song_item(), 0);
        engine.go_live().unwrap();
        engine.next_slide();
        let before = engine.audience_snapshot();
        for mode in [OutputMode::Black, OutputMode::ClearText, OutputMode::Logo] {
            engine.set_output_mode(mode);
            let snap = engine.audience_snapshot();
            assert_eq!(snap.mode, mode);
            assert_eq!(snap.live.as_ref().unwrap().slide_index, 1);
            assert_eq!(
                snap.live.as_ref().unwrap().slide.as_ref().unwrap().content,
                "Dua"
            );
        }
        engine.set_output_mode(OutputMode::Normal);
        let after = engine.audience_snapshot();
        assert_eq!(
            after.live.as_ref().unwrap().slide_index,
            before.live.as_ref().unwrap().slide_index
        );
        assert_eq!(
            after.live.as_ref().unwrap().title,
            before.live.as_ref().unwrap().title
        );
    }

    #[test]
    fn preview_background_is_temporary_and_follows_go_live() {
        let mut engine = PresentationEngine::new();
        engine.go_live_item("live".into(), song_item(), 0);
        engine.set_preview("next".into(), song_item(), 1);
        let before = engine.audience_snapshot().live.unwrap().background.color;
        let mut background = engine.control_snapshot().preview.unwrap().background;
        background.color = Some("#123456".into());
        engine
            .set_preview_background(Some(background.clone()))
            .unwrap();
        let snapshot = serde_json::to_value(engine.control_snapshot()).unwrap();
        assert_eq!(snapshot["preview"]["background"]["color"], "#123456");
        assert_eq!(
            engine.audience_snapshot().live.unwrap().background.color,
            before
        );
        engine.go_live().unwrap();
        assert_eq!(
            engine.audience_snapshot().live.unwrap().background.color,
            background.color
        );
        engine
            .set_vj_background(crate::backgrounds::default_color("#456789"))
            .unwrap();
        engine.clear_vj_background();
        assert_eq!(
            engine.audience_snapshot().live.unwrap().background.color,
            background.color
        );
        engine.set_preview("later".into(), song_item(), 0);
        assert_eq!(
            engine.control_snapshot().preview.unwrap().background.color,
            before
        );
        engine.set_preview_background(Some(background)).unwrap();
        engine.set_preview_background(None).unwrap();
        assert_eq!(
            engine.control_snapshot().preview.unwrap().background.color,
            before
        );
    }

    #[test]
    fn vj_background_changes_only_live_background() {
        let mut engine = PresentationEngine::new();
        engine.set_preview("a".into(), song_item(), 0);
        engine.go_live().unwrap();
        engine.set_preview("b".into(), song_item(), 0);
        let preview_before = engine.control_snapshot().preview.unwrap();
        let vj = ResolvedBackground {
            id: Some("bg1".into()),
            name: "VJ".into(),
            kind: "color".into(),
            color: Some("#123456".into()),
            gradient: None,
            asset_path: None,
            asset_managed: false,
            mime: None,
            fit: "cover".into(),
            sha256: None,
        };
        engine.set_vj_background(vj.clone()).unwrap();
        let ctrl = engine.control_snapshot();
        assert_eq!(
            ctrl.live.as_ref().unwrap().background.color.as_deref(),
            Some("#123456")
        );
        assert_eq!(
            ctrl.live.as_ref().unwrap().slide.as_ref().unwrap().content,
            "Satu"
        );
        assert_eq!(
            ctrl.preview.unwrap().background.color,
            preview_before.background.color
        );
    }

    #[test]
    fn media_playback_controls() {
        let mut engine = PresentationEngine::new();
        let media = RenderMedia {
            path: "C:/x.mp4".into(),
            kind: "video".into(),
            mime: Some("video/mp4".into()),
            width: Some(1920),
            height: Some(1080),
            duration_ms: Some(10_000),
            fit: "contain".into(),
            sha256: None,
            volume: 1.0,
            loop_playback: false,
        };
        engine.set_preview("m".into(), presented(vec![], Some(media)), 0);
        engine.go_live().unwrap();
        assert_eq!(
            engine.control_snapshot().live.unwrap().playback.status,
            "playing"
        );
        engine.set_playback_status(false).unwrap();
        assert_eq!(
            engine.control_snapshot().live.unwrap().playback.status,
            "paused"
        );
        engine.set_playback_volume(0.25, true).unwrap();
        let p = engine.control_snapshot().live.unwrap().playback;
        assert!((p.volume - 0.25).abs() < 0.001);
        assert!(p.muted);
        engine.stop_playback().unwrap();
        assert_eq!(
            engine.control_snapshot().live.unwrap().playback.status,
            "stopped"
        );
        engine.report_media_error("Codec tidak didukung".into());
        assert_eq!(
            engine.control_snapshot().live.unwrap().playback.status,
            "error"
        );
    }

    #[test]
    fn stage_alert_never_appears_in_audience_snapshot() {
        let mut engine = PresentationEngine::new();
        engine.trigger_alert(make_alert("Untuk panggung saja", "stage", 5, true));
        let audience = engine.audience_snapshot();
        assert!(audience.alert.is_none());
        let ctrl = engine.control_snapshot();
        assert!(ctrl.stage_alert.is_some());
        engine.trigger_alert(make_alert("Untuk jemaat", "general", 1, false));
        assert!(engine.audience_snapshot().alert.is_some());
    }

    #[test]
    fn alert_queues_order_by_priority_and_isolate_stage_from_audience() {
        let mut engine = PresentationEngine::new();
        engine.trigger_alert(make_alert("Umum 10", "general", 10, false));
        engine.trigger_alert(make_alert("Umum 5", "message", 5, false));
        engine.trigger_alert(make_alert("Umum 30", "nursery", 30, false));

        assert_eq!(
            engine.audience_snapshot().alert.as_ref().unwrap().text,
            "Umum 30"
        );
        engine.next_alert();
        assert_eq!(
            engine.audience_snapshot().alert.as_ref().unwrap().text,
            "Umum 10"
        );
        engine.next_alert();
        assert_eq!(
            engine.audience_snapshot().alert.as_ref().unwrap().text,
            "Umum 5"
        );
        engine.next_alert();
        assert!(engine.audience_snapshot().alert.is_none());

        engine.trigger_alert(make_alert("Stage 1", "stage", 1, true));
        engine.trigger_alert(make_alert("Stage 9", "stage", 9, true));
        assert!(engine.audience_snapshot().alert.is_none());
        assert_eq!(
            engine.control_snapshot().stage_alert.as_ref().unwrap().text,
            "Stage 9"
        );
        engine.hide_stage_alert();
        assert!(engine.control_snapshot().stage_alert.is_none());
        engine.next_stage_alert();
        assert_eq!(
            engine.control_snapshot().stage_alert.as_ref().unwrap().text,
            "Stage 1"
        );

        engine.trigger_alert(make_alert("Umum baru", "general", 1, false));
        engine.clear_alerts();
        assert!(engine.audience_snapshot().alert.is_none());
        assert!(engine.control_snapshot().stage_alert.is_none());
    }

    #[test]
    fn removing_live_item_clears_live_but_not_other_items() {
        let mut engine = PresentationEngine::new();
        engine.set_preview("a".into(), song_item(), 0);
        engine.go_live().unwrap();
        engine.set_preview("b".into(), song_item(), 0);
        engine.remove_item("a");
        assert!(engine.audience_snapshot().live.is_none());
        assert_eq!(engine.preview_item_id(), Some("b"));
    }

    #[test]
    fn stale_preview_slide_is_clamped_after_item_update() {
        let mut engine = PresentationEngine::new();
        engine.set_preview("a".into(), song_item(), 1);
        engine.update_preview_presented(presented(vec![slide("Hanya", "Verse 1")], None));
        assert_eq!(engine.control_snapshot().preview.unwrap().slide_index, 0);
    }
}
