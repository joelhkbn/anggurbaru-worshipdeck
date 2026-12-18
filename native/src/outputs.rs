use crate::app::NativeApp;
use crate::platform;
use crate::render::{self, OutputPaint};
use eframe::egui::{
    self, Align, Align2, Color32, FontFamily, FontId, Frame, Layout, Margin, RichText, Sense,
    Stroke, Ui, Vec2, ViewportBuilder, ViewportId,
};
use worship_core::models::MonitorInfo;
use worship_core::presentation::OutputMode;

pub fn show(app: &mut NativeApp, ctx: &egui::Context) {
    if app.audience_open
        && !app.recovery.pending
        && app
            .monitor_for_key(app.audience_monitor.as_deref())
            .is_some()
    {
        show_audience(app, ctx);
    }
    if app.stage_open && app.monitor_for_key(app.stage_monitor.as_deref()).is_some() {
        show_stage(app, ctx);
    }
}

fn output_builder(
    title: &str,
    monitor: Option<&MonitorInfo>,
    pixels_per_point: f32,
    fullscreen: bool,
    viewport_id: &str,
) -> ViewportBuilder {
    let mut builder = ViewportBuilder::default()
        .with_title(title)
        .with_app_id(viewport_id)
        .with_resizable(!fullscreen)
        .with_decorations(!fullscreen)
        .with_active(false)
        .with_close_button(true);
    if let Some(monitor) = monitor {
        let ppp = pixels_per_point.max(0.5);
        if fullscreen {
            // Use egui's effective pixels-per-point (system DPI x UI zoom).
            // GetDpiForMonitor alone ignores the zoom factor and leaves the
            // window smaller than the monitor, shifting output text left.
            builder = builder
                .with_position([monitor.x as f32 / ppp, monitor.y as f32 / ppp])
                .with_inner_size([monitor.width as f32 / ppp, monitor.height as f32 / ppp])
                .with_always_on_top()
                .with_taskbar(false);
        } else {
            let width = (monitor.width as f32 / ppp * 0.72)
                .clamp(720.0, 1280.0)
                .min(monitor.width as f32 / ppp - 40.0);
            let height = width * 9.0 / 16.0;
            let x = monitor.x as f32 / ppp + (monitor.width as f32 / ppp - width) / 2.0;
            let y = monitor.y as f32 / ppp + (monitor.height as f32 / ppp - height) / 2.0;
            builder = builder
                .with_position([x, y])
                .with_inner_size([width, height])
                .with_window_level(egui::WindowLevel::Normal)
                .with_taskbar(true);
        }
    } else {
        builder = builder.with_inner_size([1280.0, 720.0]);
    }
    builder
}

/// Pixels-per-point used to express output viewport geometry in points.
///
/// A viewport that lands on another monitor must use *that* monitor's DPI
/// scale, multiplied by the UI zoom. Using the control window's value leaves
/// the output window at 80% of a 125% monitor, which clips the projected text.
fn viewport_scale(ctx: &egui::Context, monitor: Option<&MonitorInfo>) -> f32 {
    match monitor {
        Some(monitor) => (monitor.scale_factor as f32 * ctx.zoom_factor()).max(0.5),
        None => ctx.pixels_per_point().max(0.5),
    }
}

fn aspect_rect(rect: egui::Rect, aspect: &str) -> egui::Rect {
    let ratio = match aspect {
        "16:9" => Some(16.0 / 9.0),
        "4:3" => Some(4.0 / 3.0),
        _ => None,
    };
    let Some(ratio) = ratio else { return rect };
    let available = rect.width() / rect.height().max(1.0);
    if available > ratio {
        let width = rect.height() * ratio;
        egui::Rect::from_center_size(rect.center(), egui::vec2(width, rect.height()))
    } else {
        let height = rect.width() / ratio;
        egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), height))
    }
}

#[test]
fn standalone_background_has_no_stage_slide_number() {
    assert_eq!(
        stage_title("Latar Live Mandiri", 0, 0),
        "Latar Live Mandiri"
    );
    assert_eq!(stage_title("Lagu", 1, 3), "Lagu • slide 2 / 3");
}

fn stage_title(title: &str, index: usize, count: usize) -> String {
    if count == 0 {
        return title.to_owned();
    }
    format!("{title} • slide {} / {count}", index + 1)
}

fn show_audience(app: &mut NativeApp, ctx: &egui::Context) {
    let control = app.control.clone();
    let theme = &app.theme;
    let live_video = app.live_video.handle.clone();
    let live_bg = app.live_background_video.handle.clone();
    let monitor = app
        .monitor_for_key(app.audience_monitor.as_deref())
        .cloned();
    let pixels_per_point = viewport_scale(ctx, monitor.as_ref());
    let audience_fullscreen = app.audience_fullscreen;
    let builder = output_builder(
        "Audience — Anggur Baru Worship Deck",
        monitor.as_ref(),
        pixels_per_point,
        audience_fullscreen,
        "audience",
    );
    let logo_path = app.settings.logo_path.clone();
    let safe_margin = app.settings.safe_margin_pct;
    let min_font = app.settings.auto_fit_min_px;
    let fade = app.live_fade_alpha();
    let images = &mut app.images;
    let closing = ctx.show_viewport_immediate(
        ViewportId::from_hash_of("worship-audience"),
        builder,
        |ui, _class| {
            ctx_close_requested(ui) || {
                let full_rect = ui.max_rect();
                let rect = aspect_rect(
                    full_rect,
                    control
                        .as_ref()
                        .map(|c| c.output_aspect.as_str())
                        .unwrap_or("auto"),
                );
                let painter = ui.painter_at(full_rect);
                painter.rect_filled(full_rect, 0.0, Color32::BLACK);
                if let Some(control) = &control {
                    render::paint_output(
                        &ui.painter_at(rect),
                        rect,
                        &OutputPaint {
                            view: control.live.as_ref(),
                            mode: control.mode,
                            standby: control.live.is_none(),
                            alert: control.alert.as_ref(),
                            logo_path: logo_path.as_deref(),
                            background_video: live_bg.as_ref(),
                            media_video: live_video.as_ref(),
                            transition_alpha: fade,
                            now: ui.ctx().input(|i| i.time),
                            thumbnail: false,
                            safe_margin_pct: safe_margin,
                            min_font_px: min_font,
                        },
                        images,
                        ui.ctx(),
                        theme,
                    );
                }
                let scrolling = control
                    .as_ref()
                    .and_then(|c| c.alert.as_ref())
                    .is_some_and(|a| a.display_mode == "scroll");
                ui.ctx().request_repaint_after(
                    if live_video.is_some() || live_bg.is_some() || scrolling || fade < 1.0 {
                        std::time::Duration::from_millis(16)
                    } else {
                        std::time::Duration::from_millis(250)
                    },
                );
                false
            }
        },
    );
    if closing {
        if app.audience_mode_transition {
            // Changing decorations/size recreates the native viewport and can
            // emit a close request for the old window; keep the output alive.
            app.audience_mode_transition = false;
        } else {
            app.audience_open = false;
        }
    }
    if app.audience_open && audience_fullscreen {
        if let Some(monitor) = monitor.as_ref() {
            platform::raise_output_window("Audience — Anggur Baru Worship Deck", monitor);
        }
    }
}

fn show_stage(app: &mut NativeApp, ctx: &egui::Context) {
    let control = app.control.clone();
    let stage = app
        .service_ref()
        .and_then(|service| service.stage_snapshot().ok());
    let theme = &app.theme;
    let live_video = app.live_video.handle.clone();
    let live_bg = app.live_background_video.handle.clone();
    let monitor = app.monitor_for_key(app.stage_monitor.as_deref()).cloned();
    let pixels_per_point = viewport_scale(ctx, monitor.as_ref());
    let stage_fullscreen = app.stage_fullscreen;
    let builder = output_builder(
        "Panggung — Anggur Baru Worship Deck",
        monitor.as_ref(),
        pixels_per_point,
        stage_fullscreen,
        "stage",
    );
    let safe_margin = app.settings.safe_margin_pct;
    let stage_clock_24h = app.settings.stage_clock_24h;
    let min_font = app.settings.auto_fit_min_px;
    let fade = app.live_fade_alpha();
    let images = &mut app.images;
    let closing = ctx.show_viewport_immediate(
        ViewportId::from_hash_of("worship-stage"),
        builder,
        |ui, _class| {
            ctx_close_requested(ui) || ui.input(|i| i.key_pressed(egui::Key::Escape)) || {
                draw_stage(
                    ui,
                    control.as_deref(),
                    stage.as_ref(),
                    images,
                    theme,
                    live_video.as_ref(),
                    live_bg.as_ref(),
                    safe_margin,
                    stage_clock_24h,
                    min_font,
                    fade,
                );
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(250));
                false
            }
        },
    );
    if closing {
        if app.stage_mode_transition {
            app.stage_mode_transition = false;
        } else {
            app.stage_open = false;
        }
    }
    if app.stage_open && stage_fullscreen {
        if let Some(monitor) = monitor.as_ref() {
            platform::raise_output_window("Panggung — Anggur Baru Worship Deck", monitor);
        }
    }
}

fn ctx_close_requested(ui: &Ui) -> bool {
    ui.input(|i| i.viewport().close_requested())
}

#[allow(clippy::too_many_arguments)]
fn draw_stage(
    ui: &mut Ui,
    control: Option<&worship_core::presentation::ControlSnapshot>,
    stage: Option<&worship_core::presentation::StagePrivateSnapshot>,
    images: &mut crate::assets::ImageStore,
    theme: &crate::theme::Theme,
    live_video: Option<&egui::TextureHandle>,
    live_bg: Option<&egui::TextureHandle>,
    safe_margin: f32,
    clock_24h: bool,
    min_font_px: u32,
    fade: f32,
) {
    let p = theme.palette;
    let bg = Color32::from_rgb(0x07, 0x0a, 0x10);
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, bg);
    let live = control.and_then(|c| c.live.as_ref());
    let mode = control.map(|c| c.mode).unwrap_or(OutputMode::Normal);
    let margin = (rect.width() * 0.035).clamp(18.0, 64.0);
    let content = rect.shrink(margin);
    let header_height = (rect.height() * 0.075).clamp(44.0, 92.0);
    let header = egui::Rect::from_min_size(content.min, Vec2::new(content.width(), header_height));
    let clock = if clock_24h {
        chrono::Local::now().format("%H:%M").to_string()
    } else {
        chrono::Local::now().format("%I:%M %p").to_string()
    };
    ui.painter().text(
        header.left_top(),
        Align2::LEFT_TOP,
        "PANGGUNG",
        FontId::new(
            (header_height * 0.20).clamp(10.0, 20.0),
            FontFamily::Proportional,
        ),
        p.accent,
    );
    if let Some(live) = live {
        ui.painter().text(
            header.left_top() + Vec2::new(0.0, header_height * 0.30),
            Align2::LEFT_TOP,
            stage_title(&live.title, live.slide_index, live.slide_count),
            FontId::new(
                (header_height * 0.34).clamp(15.0, 34.0),
                FontFamily::Proportional,
            ),
            p.text,
        );
    }
    ui.painter().text(
        header.right_top(),
        Align2::RIGHT_TOP,
        clock,
        FontId::monospace((header_height * 0.55).clamp(22.0, 54.0)),
        p.text,
    );
    let status = match mode {
        OutputMode::Black => "BLACKOUT",
        OutputMode::ClearText => "TEKS BERSIH",
        OutputMode::Logo => "LOGO",
        OutputMode::Normal => "",
    };
    if !status.is_empty() {
        ui.painter().text(
            egui::Pos2::new(header.right(), header.bottom() - (header_height * 0.30)),
            Align2::RIGHT_BOTTOM,
            status,
            FontId::new(
                (header_height * 0.17).clamp(9.0, 18.0),
                FontFamily::Proportional,
            ),
            p.warning,
        );
    }
    ui.painter().line_segment(
        [
            egui::Pos2::new(content.left(), header.bottom() + 6.0),
            egui::Pos2::new(content.right(), header.bottom() + 6.0),
        ],
        Stroke::new(1.0, p.border),
    );

    let body_top = header.bottom() + 20.0;
    let body = egui::Rect::from_min_max(egui::Pos2::new(content.left(), body_top), content.max);
    let left_width = body.width() * 0.61;
    let gap = 18.0;
    let stage_rect =
        egui::Rect::from_min_size(body.min, Vec2::new(left_width, left_width * 9.0 / 16.0))
            .intersect(body);
    let right_left = body.left() + left_width + gap;
    let right_width = (body.right() - right_left).max(120.0);
    let next_rect = egui::Rect::from_min_size(
        egui::Pos2::new(right_left, body.top()),
        Vec2::new(right_width, right_width * 9.0 / 16.0),
    )
    .intersect(body);

    if let Some(live) = live {
        let painter = ui.painter_at(stage_rect);
        render::paint_output(
            &painter,
            stage_rect,
            &OutputPaint {
                view: Some(live),
                mode: OutputMode::Normal,
                standby: false,
                alert: None,
                logo_path: None,
                background_video: live_bg,
                media_video: live_video,
                transition_alpha: fade,
                now: ui.ctx().input(|i| i.time),
                thumbnail: false,
                safe_margin_pct: safe_margin,
                min_font_px,
            },
            images,
            ui.ctx(),
            theme,
        );
        ui.painter().text(
            egui::Pos2::new(stage_rect.left(), stage_rect.top() - 4.0),
            Align2::LEFT_BOTTOM,
            "SEKARANG",
            FontId::new(10.0, FontFamily::Proportional),
            p.muted,
        );
        let next_view = live.next_slide.as_ref().map(|next_slide| {
            let mut next_view = live.clone();
            next_view.slide = Some(next_slide.clone());
            next_view.slide_index = (live.slide_index + 1).min(live.slide_count.saturating_sub(1));
            next_view.next_slide = None;
            next_view
        });
        let next_painter = ui.painter_at(next_rect);
        if let Some(next_view) = &next_view {
            render::paint_output(
                &next_painter,
                next_rect,
                &OutputPaint {
                    view: Some(next_view),
                    mode: OutputMode::Normal,
                    standby: false,
                    alert: None,
                    logo_path: None,
                    background_video: None,
                    media_video: None,
                    transition_alpha: 1.0,
                    now: ui.ctx().input(|i| i.time),
                    thumbnail: false,
                    safe_margin_pct: safe_margin,
                    min_font_px,
                },
                images,
                ui.ctx(),
                theme,
            );
        } else {
            next_painter.rect_filled(next_rect, 2.0, Color32::from_rgb(0x0d, 0x12, 0x1b));
            next_painter.text(
                next_rect.center(),
                Align2::CENTER_CENTER,
                "Tidak ada slide berikutnya",
                FontId::new(11.0, FontFamily::Proportional),
                p.faint,
            );
        }
        ui.painter().text(
            egui::Pos2::new(next_rect.left(), next_rect.top() - 4.0),
            Align2::LEFT_BOTTOM,
            "BERIKUTNYA",
            FontId::new(10.0, FontFamily::Proportional),
            p.muted,
        );

        let notes_rect = egui::Rect::from_min_max(
            egui::Pos2::new(right_left, next_rect.bottom() + 25.0),
            body.max,
        );
        if stage.is_some_and(|stage| stage.notes_enabled)
            && stage.and_then(|stage| stage.notes.as_deref()).is_some()
        {
            let notes = stage.and_then(|stage| stage.notes.as_deref()).unwrap_or("");
            ui.painter().rect_filled(
                notes_rect,
                egui::CornerRadius::same(6),
                Color32::from_rgb(0x10, 0x17, 0x22),
            );
            ui.painter().rect_stroke(
                notes_rect,
                egui::CornerRadius::same(6),
                Stroke::new(1.0, p.border),
                egui::StrokeKind::Inside,
            );
            let notes_text = egui::Rect::from_min_max(
                notes_rect.min + Vec2::new(10.0, 8.0),
                notes_rect.max - Vec2::new(10.0, 8.0),
            );
            let mut job = egui::text::LayoutJob::simple(
                notes.to_string(),
                FontId::new(14.0, FontFamily::Proportional),
                p.text,
                notes_text.width(),
            );
            job.wrap.max_width = notes_text.width();
            let galley = ui.painter().layout_job(job);
            ui.painter().text(
                notes_rect.left_top() + Vec2::new(10.0, 5.0),
                Align2::LEFT_TOP,
                "CATATAN",
                FontId::new(9.5, FontFamily::Proportional),
                p.accent,
            );
            let painter = ui.painter_at(notes_text);
            painter.galley(notes_text.left_top() + Vec2::new(0.0, 12.0), galley, p.text);
        }
    } else {
        let painter = ui.painter_at(stage_rect);
        render::paint_output(
            &painter,
            stage_rect,
            &OutputPaint {
                view: None,
                mode: OutputMode::Normal,
                standby: true,
                alert: None,
                logo_path: None,
                background_video: live_bg,
                media_video: None,
                transition_alpha: 1.0,
                now: ui.ctx().input(|i| i.time),
                thumbnail: false,
                safe_margin_pct: safe_margin,
                min_font_px,
            },
            images,
            ui.ctx(),
            theme,
        );
    }

    ui.painter().text(
        header.right_bottom(),
        Align2::RIGHT_BOTTOM,
        if status.is_empty() {
            "ESC  tutup monitor".to_string()
        } else {
            format!("{status}  •  ESC  tutup monitor")
        },
        FontId::new(
            (header_height * 0.15).clamp(9.0, 16.0),
            FontFamily::Proportional,
        ),
        p.muted,
    );
    if let Some(alert) = stage.and_then(|stage| stage.stage_alert.as_ref()) {
        let alert_height = (rect.height() * 0.10).clamp(34.0, 80.0);
        let band = egui::Rect::from_min_max(
            egui::Pos2::new(content.left(), rect.bottom() - margin - alert_height),
            egui::Pos2::new(content.right(), rect.bottom() - margin),
        );
        ui.painter().rect_filled(
            band,
            egui::CornerRadius::same(6),
            Color32::from_rgb(0x8a, 0x39, 0x1f),
        );
        ui.painter().text(
            band.center(),
            Align2::CENTER_CENTER,
            &alert.text,
            FontId::new(
                (band.height() * 0.40).clamp(12.0, 30.0),
                FontFamily::Proportional,
            ),
            Color32::WHITE,
        );
    }
    let _ = (
        Layout::top_down(Align::Min),
        Frame::NONE,
        Margin::same(0),
        RichText::new(""),
        Sense::hover(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aspect_rect_letterboxes_and_pillarboxes() {
        let wide = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1000.0, 500.0));
        let sixteen = aspect_rect(wide, "16:9");
        assert!((sixteen.width() / sixteen.height() - 16.0 / 9.0).abs() < 0.001);
        let tall = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500.0, 1000.0));
        let four_three = aspect_rect(tall, "4:3");
        assert!((four_three.width() / four_three.height() - 4.0 / 3.0).abs() < 0.001);
        assert_eq!(aspect_rect(wide, "auto"), wide);
    }

    #[test]
    fn output_scale_follows_the_target_monitor_dpi() {
        let monitor = MonitorInfo {
            key: "display1".into(),
            name: "DISPLAY1 (1920x1200)".into(),
            width: 1920,
            height: 1200,
            x: -1920,
            y: 0,
            scale_factor: 1.25,
            is_primary: false,
        };
        let ctx = egui::Context::default();
        // The control window may live on a 100% monitor; the output window must
        // still be expressed in the target monitor's points.
        let scale = viewport_scale(&ctx, Some(&monitor));
        assert!((scale - 1.25).abs() < 0.001, "unzoomed scale {scale}");

        ctx.set_zoom_factor(1.5);
        // The zoom factor only becomes active at the start of the next pass.
        let mut pass = ctx.run_pass(Default::default(), |_| {});
        pass.textures_delta.clear();
        let scale = viewport_scale(&ctx, Some(&monitor));
        assert!((scale - 1.875).abs() < 0.001, "zoomed scale {scale}");

        let builder = output_builder("Output", Some(&monitor), scale, true, "audience");
        let size = builder.inner_size.expect("fullscreen size");
        assert!((size.x * scale - 1920.0).abs() < 0.01);
        assert!((size.y * scale - 1200.0).abs() < 0.01);
    }

    #[test]
    fn windowed_output_is_centered_on_the_monitor_in_egui_points() {
        let monitor = MonitorInfo {
            key: "display2".into(),
            name: "DISPLAY2 (2400x1500)".into(),
            width: 2400,
            height: 1500,
            x: -1920,
            y: 0,
            scale_factor: 1.25,
            is_primary: false,
        };
        let ppp = 1.375;
        let builder = output_builder("Output", Some(&monitor), ppp, false, "audience");
        let size = builder.inner_size.expect("windowed size");
        let position = builder.position.expect("windowed position");
        assert!(size.x * ppp <= 2400.0);
        assert!(size.y * ppp <= 1500.0);
        let center_x = (position.x + size.x * 0.5) * ppp;
        let center_y = (position.y + size.y * 0.5) * ppp;
        assert!((center_x - (-1920.0 + 1200.0)).abs() < 1.0);
        assert!((center_y - 750.0).abs() < 1.0);

        let builder = output_builder("Output", Some(&monitor), ppp, true, "audience");
        let size = builder.inner_size.expect("fullscreen size");
        let position = builder.position.expect("fullscreen position");
        assert!((size.x * ppp - 2400.0).abs() < 0.01);
        assert!((size.y * ppp - 1500.0).abs() < 0.01);
        assert!((position.x * ppp - (-1920.0)).abs() < 0.01);
        assert!((position.y * ppp).abs() < 0.01);
    }
}
