use crate::assets::{fit_rect, texture_size, ImageStore};
use crate::theme::{color_with_alpha, font_family_for, parse_color, Palette, Theme};
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align, Align2, Color32, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke,
    TextureHandle, Vec2,
};
use worship_core::models::{ActiveAlert, ResolvedBackground, TextAlign, TextStyle, TextVAlign};
use worship_core::presentation::{OutputMode, PresentedView, RenderSlide};

pub struct OutputPaint<'a> {
    pub view: Option<&'a PresentedView>,
    pub mode: OutputMode,
    pub standby: bool,
    pub alert: Option<&'a ActiveAlert>,
    pub logo_path: Option<&'a str>,
    pub background_video: Option<&'a TextureHandle>,
    pub media_video: Option<&'a TextureHandle>,
    pub transition_alpha: f32,
    pub now: f64,
    pub thumbnail: bool,
    pub safe_margin_pct: f32,
    pub min_font_px: u32,
}

pub fn paint_output(
    painter: &Painter,
    rect: Rect,
    params: &OutputPaint<'_>,
    images: &mut ImageStore,
    ctx: &egui::Context,
    theme: &Theme,
) {
    let p = theme.palette;
    painter.rect_filled(rect, 0.0, Color32::BLACK);
    if rect.width() < 8.0 || rect.height() < 8.0 {
        return;
    }
    let view = params.view;
    let is_blank = view.is_some_and(|v| v.item_type == "blank");
    let is_logo_item = view.is_some_and(|v| v.item_type == "logo");

    paint_background(
        painter,
        rect,
        view.map(|v| &v.background),
        params.background_video,
        images,
        ctx,
        p,
    );

    if !is_blank && !is_logo_item {
        if let Some(view) = view {
            if let Some(media) = &view.media {
                let alpha = params.transition_alpha.clamp(0.0, 1.0);
                let tint = Color32::from_white_alpha((alpha * 255.0) as u8);
                match media.kind.as_str() {
                    "image" => {
                        if let Some(texture) = images.texture(ctx, &media.path) {
                            let size = texture_size(&texture);
                            let dest = fit_rect(rect, size, &media.fit);
                            painter.image(
                                texture.id(),
                                dest,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                tint,
                            );
                        }
                    }
                    "video" => {
                        if let Some(texture) = params.media_video {
                            let size = texture_size(texture);
                            let dest = fit_rect(rect, size, &media.fit);
                            painter.image(
                                texture.id(),
                                dest,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                tint,
                            );
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    if params.mode == OutputMode::Normal && !is_blank && !is_logo_item && !params.standby {
        if let Some(view) = view {
            if let Some(slide) = &view.slide {
                if !matches!(view.item_type.as_str(), "media" | "blank" | "logo") {
                    let safe = safe_rect(rect, params.safe_margin_pct);
                    paint_slide_text(
                        painter,
                        safe,
                        slide,
                        view,
                        params.transition_alpha,
                        theme,
                        params.thumbnail,
                        params.min_font_px,
                    );
                }
            }
        }
    }

    if params.standby || (view.is_none() && params.mode == OutputMode::Normal) {
        paint_brand(painter, rect, images, theme, params.thumbnail);
    }

    if params.mode == OutputMode::Logo || is_logo_item {
        paint_logo(
            painter,
            rect,
            params.logo_path,
            images,
            ctx,
            theme,
            params.thumbnail,
        );
    }

    if params.mode == OutputMode::Black || (is_blank && params.mode != OutputMode::Logo) {
        painter.rect_filled(rect, 0.0, Color32::BLACK);
    }

    if matches!(params.mode, OutputMode::Normal | OutputMode::ClearText)
        && !is_blank
        && !is_logo_item
    {
        if let Some(alert) = params.alert {
            paint_alert(painter, rect, alert, theme, params.now, params.thumbnail);
        }
    }
}

fn safe_rect(rect: Rect, margin_pct: f32) -> Rect {
    let inset = rect.width() * (margin_pct.clamp(0.0, 15.0) / 100.0);
    rect.shrink2(Vec2::new(inset, inset * 0.72))
}

fn paint_background(
    painter: &Painter,
    rect: Rect,
    background: Option<&ResolvedBackground>,
    video: Option<&TextureHandle>,
    images: &mut ImageStore,
    ctx: &egui::Context,
    p: Palette,
) {
    let Some(background) = background else {
        painter.rect_filled(rect, 0.0, Color32::from_rgb(0x10, 0x13, 0x22));
        return;
    };
    match background.kind.as_str() {
        "image" => {
            painter.rect_filled(rect, 0.0, Color32::BLACK);
            if let Some(path) = background.asset_path.as_deref() {
                if let Some(texture) = images.texture(ctx, path) {
                    let size = texture_size(&texture);
                    let dest = fit_rect(rect, size, &background.fit);
                    painter.image(
                        texture.id(),
                        dest,
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
        }
        "video" => {
            painter.rect_filled(rect, 0.0, Color32::BLACK);
            if let Some(texture) = video {
                let size = texture_size(texture);
                let dest = fit_rect(rect, size, &background.fit);
                painter.image(
                    texture.id(),
                    dest,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
        }
        "gradient" => {
            if let Some(gradient) = &background.gradient {
                paint_gradient(
                    painter,
                    rect,
                    parse_color(&gradient.from),
                    parse_color(&gradient.to),
                    gradient.angle_deg as f32,
                );
            } else {
                painter.rect_filled(rect, 0.0, p.preview_bg);
            }
        }
        _ => {
            painter.rect_filled(
                rect,
                0.0,
                background
                    .color
                    .as_deref()
                    .map(parse_color)
                    .unwrap_or(Color32::from_rgb(0x10, 0x13, 0x22)),
            );
        }
    }
}

fn paint_gradient(painter: &Painter, rect: Rect, from: Color32, to: Color32, angle_deg: f32) {
    let angle = angle_deg.to_radians();
    let dir = Vec2::new(angle.cos(), angle.sin());
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ];
    let projections: Vec<f32> = corners
        .iter()
        .map(|corner| (*corner - rect.center()).dot(dir))
        .collect();
    let min = projections.iter().copied().fold(f32::INFINITY, f32::min);
    let max = projections
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    let span = (max - min).max(0.001);
    let steps = 8usize;
    let mut mesh = egui::Mesh::default();
    let mut rows = Vec::with_capacity(steps + 1);
    for yi in 0..=steps {
        let y = rect.top() + rect.height() * yi as f32 / steps as f32;
        let mut row = Vec::with_capacity(steps + 1);
        for xi in 0..=steps {
            let x = rect.left() + rect.width() * xi as f32 / steps as f32;
            let pos = Pos2::new(x, y);
            let t = ((pos - rect.center()).dot(dir) - min) / span;
            let color = lerp_color(from, to, t.clamp(0.0, 1.0));
            mesh.colored_vertex(pos, color);
            row.push(mesh.vertices.len() as u32 - 1);
        }
        rows.push(row);
    }
    for yi in 0..steps {
        for xi in 0..steps {
            let a = rows[yi][xi];
            let b = rows[yi][xi + 1];
            let c = rows[yi + 1][xi];
            let d = rows[yi + 1][xi + 1];
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    painter.add(Shape::mesh(mesh));
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_slide_text(
    painter: &Painter,
    rect: Rect,
    slide: &RenderSlide,
    view: &PresentedView,
    alpha: f32,
    theme: &Theme,
    compact: bool,
    min_font_px: u32,
) {
    let style = &slide.style;
    let available_width = rect.width();
    if available_width < 12.0 || rect.height() < 12.0 {
        return;
    }
    let label_size = (rect.height() * 0.021).clamp(8.0, 34.0);
    let reference_size = (rect.height() * 0.022).clamp(8.0, 34.0);
    let label_height = if view.show_labels && !slide.tag_label.is_empty() && !compact {
        label_size * 1.55
    } else {
        0.0
    };
    let reference_height = if view.show_reference
        && slide
            .reference
            .as_deref()
            .is_some_and(|r| !r.trim().is_empty())
        && !compact
    {
        reference_size * 1.6
    } else {
        0.0
    };

    let colors_alpha = alpha.clamp(0.0, 1.0);
    if label_height > 0.0 {
        let color = Color32::from_rgba_unmultiplied(240, 165, 60, (255.0 * colors_alpha) as u8);
        painter.text(
            Pos2::new(rect.left(), rect.top()),
            Align2::LEFT_TOP,
            slide.tag_label.to_uppercase(),
            FontId::new(label_size, FontFamily::Proportional),
            color,
        );
    }

    let text_rect = Rect::from_min_max(
        Pos2::new(rect.left(), rect.top() + label_height),
        Pos2::new(rect.right(), rect.bottom() - reference_height),
    );
    let min_px = (min_font_px as f32 * rect.height() / 1080.0).max(5.0);
    let family = loaded_family(&style.font_family, theme);
    let face = font_family_for(&family, style.bold, style.italic);
    let target = style.font_size_px.max(12) as f32 * rect.height() / 1080.0;
    let mut size = target.max(min_px);
    let mut galley = layout_slide(
        painter,
        slide,
        style,
        face.clone(),
        size,
        text_rect.width(),
        colors_alpha,
    );
    let mut guard = 0;
    while galley.size().y > text_rect.height() && size > min_px && guard < 48 {
        size = (size * 0.93).max(min_px);
        galley = layout_slide(
            painter,
            slide,
            style,
            face.clone(),
            size,
            text_rect.width(),
            colors_alpha,
        );
        guard += 1;
    }

    let x = match style.align {
        TextAlign::Left => text_rect.left(),
        TextAlign::Center => text_rect.center().x,
        TextAlign::Right => text_rect.right(),
    };
    let y = match style.valign {
        TextVAlign::Top => text_rect.top(),
        TextVAlign::Middle => text_rect.center().y - galley.size().y / 2.0,
        TextVAlign::Bottom => text_rect.bottom() - galley.size().y,
    };
    let pos = Pos2::new(x, y);
    let bounds = galley.rect.translate(pos.to_vec2());

    if let Some(background) = style
        .background_color
        .as_deref()
        .and_then(|value| (!value.trim().is_empty()).then_some(value))
    {
        let color = color_with_alpha(parse_color(background), colors_alpha);
        let pad = size * 0.16;
        painter.rect_filled(bounds.expand(pad), (size * 0.08).min(14.0), color);
    }

    let fill = color_with_alpha(parse_color(&style.color), colors_alpha);
    if style.shadow {
        let color = Color32::from_black_alpha((140.0 * colors_alpha) as u8);
        painter.galley_with_override_text_color(
            pos + Vec2::new(size * 0.035, size * 0.06),
            galley.clone(),
            color,
        );
    }
    if style.outline {
        let stroke = (size * 0.028).clamp(1.0, 3.2);
        let color = Color32::from_black_alpha((210.0 * colors_alpha) as u8);
        for (dx, dy) in [
            (-1.0, 0.0),
            (1.0, 0.0),
            (0.0, -1.0),
            (0.0, 1.0),
            (-0.7, -0.7),
            (0.7, -0.7),
            (-0.7, 0.7),
            (0.7, 0.7),
        ] {
            painter.galley_with_override_text_color(
                pos + Vec2::new(dx * stroke, dy * stroke),
                galley.clone(),
                color,
            );
        }
    }
    painter.galley_with_override_text_color(pos, galley, fill);

    if reference_height > 0.0 {
        if let Some(reference) = slide.reference.as_deref() {
            let color =
                Color32::from_rgba_unmultiplied(230, 234, 242, (200.0 * colors_alpha) as u8);
            painter.text(
                Pos2::new(rect.right(), rect.bottom()),
                Align2::RIGHT_BOTTOM,
                reference,
                FontId::new(reference_size, FontFamily::Proportional),
                color,
            );
        }
    }
}

fn loaded_family(requested: &str, theme: &Theme) -> String {
    if theme
        .slide_families
        .iter()
        .any(|family| family.eq_ignore_ascii_case(requested))
    {
        requested.to_string()
    } else {
        "Segoe UI".to_string()
    }
}

fn layout_slide(
    painter: &Painter,
    slide: &RenderSlide,
    style: &TextStyle,
    family: FontFamily,
    size: f32,
    wrap_width: f32,
    alpha: f32,
) -> std::sync::Arc<egui::Galley> {
    let color = color_with_alpha(parse_color(&style.color), alpha);
    let mut job = LayoutJob::simple(
        slide.content.clone(),
        FontId::new(size, family),
        color,
        wrap_width,
    );
    job.halign = match style.align {
        TextAlign::Left => Align::LEFT,
        TextAlign::Center => Align::Center,
        TextAlign::Right => Align::RIGHT,
    };
    job.wrap = TextWrapping {
        max_width: wrap_width,
        ..Default::default()
    };
    job.break_on_newline = true;
    if let Some(section) = job.sections.first_mut() {
        if style.underline {
            section.format.underline = Stroke::new((size * 0.045).max(1.0), color);
        }
        section.format.line_height = Some(size * 1.16);
    }
    painter.layout_job(job)
}

fn paint_brand(
    painter: &Painter,
    rect: Rect,
    images: &mut ImageStore,
    theme: &Theme,
    compact: bool,
) {
    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(40));
    let logo_size = (rect.height() * 0.30).clamp(48.0, 300.0);
    if let Some(texture) = &images.logo {
        let size = texture_size(texture);
        let dest = fit_rect(
            Rect::from_center_size(
                rect.center() - Vec2::new(0.0, logo_size * 0.20),
                Vec2::splat(logo_size),
            ),
            size,
            "contain",
        );
        painter.image(
            texture.id(),
            dest,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    if !compact {
        let name_size = (rect.height() * 0.036).clamp(16.0, 54.0);
        let name_y = rect.center().y + logo_size * 0.52 + name_size * 0.9;
        painter.text(
            Pos2::new(rect.center().x, name_y),
            Align2::CENTER_CENTER,
            "Anggur Baru",
            FontId::new(name_size, FontFamily::Proportional),
            theme.palette.text,
        );
        painter.text(
            Pos2::new(rect.center().x, name_y + name_size * 0.95),
            Align2::CENTER_CENTER,
            "WORSHIP DECK",
            FontId::new(
                (rect.height() * 0.015).clamp(9.0, 22.0),
                FontFamily::Proportional,
            ),
            theme.palette.accent,
        );
    }
}

fn paint_logo(
    painter: &Painter,
    rect: Rect,
    logo_path: Option<&str>,
    images: &mut ImageStore,
    ctx: &egui::Context,
    theme: &Theme,
    compact: bool,
) {
    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(180));
    let custom = logo_path
        .filter(|path| !path.trim().is_empty())
        .and_then(|path| images.custom_logo(ctx, Some(path)));
    let texture = custom.as_ref().or(images.logo.as_ref());
    if let Some(texture) = texture {
        let size = texture_size(texture);
        let area = rect.shrink(rect.width().min(rect.height()) * 0.10);
        let dest = fit_rect(area, size, "contain");
        painter.image(
            texture.id(),
            dest,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
        if custom.is_none() && !compact {
            painter.text(
                Pos2::new(rect.center().x, dest.bottom() + rect.height() * 0.05),
                Align2::CENTER_TOP,
                "ANGGUR BARU",
                FontId::new(
                    (rect.height() * 0.025).clamp(12.0, 34.0),
                    FontFamily::Proportional,
                ),
                theme.palette.accent,
            );
        }
    }
}

fn paint_alert(
    painter: &Painter,
    rect: Rect,
    alert: &ActiveAlert,
    theme: &Theme,
    now: f64,
    compact: bool,
) {
    let height = (rect.height() * 0.115).clamp(26.0, 150.0);
    let band = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - height),
        rect.right_bottom(),
    );
    let p = theme.palette;
    let (bg, label) = match alert.category.as_str() {
        "nursery" => (Color32::from_rgb(0x2c, 0x66, 0xa8), "NURSERY"),
        "message" => (Color32::from_rgb(0x9a, 0x62, 0x15), "PESAN"),
        "stage" => (Color32::from_rgb(0x5b, 0x3d, 0x86), "PANGGUNG"),
        _ => (Color32::from_rgb(0x2d, 0x4f, 0x7c), "INFO"),
    };
    painter.rect_filled(band, 0.0, bg);
    painter.rect_filled(
        Rect::from_min_max(
            band.left_top(),
            Pos2::new(band.left() + height * 0.12, band.bottom()),
        ),
        0.0,
        Color32::WHITE,
    );
    let font_size = if compact {
        (height * 0.35).clamp(8.0, 18.0)
    } else {
        (height * 0.42).clamp(12.0, 54.0)
    };
    let label_width = if compact { 0.0 } else { height * 2.6 };
    if !compact {
        painter.text(
            Pos2::new(band.left() + height * 0.35, band.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::new((height * 0.18).clamp(9.0, 24.0), FontFamily::Proportional),
            Color32::from_rgba_unmultiplied(255, 255, 255, 220),
        );
    }
    let text_area = Rect::from_min_max(
        Pos2::new(band.left() + height * 0.35 + label_width, band.top()),
        Pos2::new(band.right() - height * 0.35, band.bottom()),
    );
    if alert.display_mode == "scroll" {
        let clip = painter.with_clip_rect(text_area);
        let galley = clip.layout_no_wrap(
            alert.text.clone(),
            FontId::new(font_size, FontFamily::Proportional),
            Color32::WHITE,
        );
        let width = galley.size().x + text_area.width();
        let offset = (now * 90.0) as f32 % width.max(1.0);
        clip.galley(
            Pos2::new(
                text_area.right() - offset,
                band.center().y - galley.size().y / 2.0,
            ),
            galley.clone(),
            Color32::WHITE,
        );
        clip.galley(
            Pos2::new(
                text_area.right() - offset + width,
                band.center().y - galley.size().y / 2.0,
            ),
            galley,
            Color32::WHITE,
        );
    } else {
        let mut job = LayoutJob::simple(
            alert.text.clone(),
            FontId::new(font_size, FontFamily::Proportional),
            Color32::WHITE,
            text_area.width(),
        );
        job.halign = Align::Center;
        job.wrap.max_width = text_area.width();
        let galley = painter.layout_job(job);
        painter.galley(
            Pos2::new(
                text_area.center().x - galley.size().x / 2.0,
                band.center().y - galley.size().y / 2.0,
            ),
            galley,
            Color32::WHITE,
        );
    }
    let _ = p;
}

#[cfg(test)]
mod tests {
    use super::*;
    use worship_core::models::{
        ActiveAlert, Gradient, ResolvedBackground, TextAlign, TextStyle, TextVAlign,
    };
    use worship_core::presentation::{PlaybackState, SlideSection};
    use worship_core::settings::AppSettings;

    fn sample_view(content: &str, item_type: &str) -> PresentedView {
        PresentedView {
            item_id: "item-1".into(),
            item_type: item_type.into(),
            title: "Lagu Uji".into(),
            slide_index: 0,
            slide_count: 1,
            slide: Some(RenderSlide {
                content: content.into(),
                tag_type: "verse".into(),
                tag_label: "Verse 1".into(),
                reference: Some("Yohanes 3:16".into()),
                style: TextStyle {
                    font_family: "Segoe UI".into(),
                    font_size_px: 72,
                    bold: true,
                    italic: false,
                    underline: true,
                    color: "#FFFFFF".into(),
                    outline: true,
                    shadow: true,
                    align: TextAlign::Center,
                    valign: TextVAlign::Middle,
                    background_color: Some("#112233".into()),
                },
            }),
            next_slide: None,
            sections: vec![SlideSection {
                tag_type: "verse".into(),
                tag_label: "Verse 1".into(),
                slide_index: 0,
            }],
            show_labels: true,
            show_reference: true,
            background: ResolvedBackground {
                id: Some("bg".into()),
                name: "Gradasi".into(),
                kind: "gradient".into(),
                color: None,
                gradient: Some(Gradient {
                    from: "#101830".into(),
                    to: "#281430".into(),
                    angle_deg: 135,
                }),
                asset_path: None,
                asset_managed: false,
                mime: None,
                fit: "cover".into(),
                sha256: None,
            },
            media: None,
            audio: None,
            playback: PlaybackState::default(),
            audio_playback: PlaybackState::default(),
        }
    }

    #[test]
    fn safe_rect_clamps_margin_bounds_and_loaded_family_falls_back() {
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1080.0));
        assert_eq!(safe_rect(rect, -5.0), rect);
        assert_eq!(safe_rect(rect, 15.0), safe_rect(rect, 99.0));

        let theme = Theme::new(&AppSettings::default(), vec!["Arial".into()]);
        assert_eq!(loaded_family("arial", &theme), "arial");
        assert_eq!(loaded_family("Missing Font", &theme), "Segoe UI");
    }

    #[test]
    fn paint_output_renders_all_modes_long_text_and_alerts_without_panic() {
        let ctx = egui::Context::default();
        let theme = Theme::new(&AppSettings::default(), vec!["Segoe UI".into()]);
        let mut images = ImageStore::new(&ctx);
        let long_lyrics = (1..=14)
            .map(|n| format!("Baris pujian panjang nomor {n} untuk menguji auto fit"))
            .collect::<Vec<_>>()
            .join("\n");
        let song_view = sample_view(&long_lyrics, "song");
        let blank_view = sample_view("", "blank");
        let logo_view = sample_view("", "logo");
        let scroll_alert = ActiveAlert {
            id: "a1".into(),
            text: "Pengumuman panjang berjalan di layar audiens".into(),
            category: "nursery".into(),
            priority: 10,
            display_mode: "scroll".into(),
            private_stage_only: false,
            showed_at: "now".into(),
        };
        let static_alert = ActiveAlert {
            display_mode: "static".into(),
            category: "message".into(),
            ..scroll_alert.clone()
        };

        let mut pass = ctx.run_pass(Default::default(), |ctx| {
            egui::Area::new(egui::Id::unique("render-test")).show(ctx, |ui| {
                let painter = ui.painter();
                // Tiny rect exits early without panicking.
                paint_output(
                    painter,
                    Rect::from_min_size(Pos2::ZERO, Vec2::new(4.0, 4.0)),
                    &OutputPaint {
                        view: Some(&song_view),
                        mode: OutputMode::Normal,
                        standby: false,
                        alert: None,
                        logo_path: None,
                        background_video: None,
                        media_video: None,
                        transition_alpha: 1.0,
                        now: 1.5,
                        thumbnail: false,
                        safe_margin_pct: 5.0,
                        min_font_px: 20,
                    },
                    &mut images,
                    ctx,
                    &theme,
                );

                let full = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0));
                for (view, mode, standby, alert, compact) in [
                    (
                        Some(&song_view),
                        OutputMode::Normal,
                        false,
                        Some(&scroll_alert),
                        false,
                    ),
                    (
                        Some(&song_view),
                        OutputMode::ClearText,
                        false,
                        Some(&static_alert),
                        true,
                    ),
                    (Some(&song_view), OutputMode::Black, false, None, false),
                    (Some(&song_view), OutputMode::Logo, false, None, false),
                    (Some(&blank_view), OutputMode::Normal, false, None, false),
                    (Some(&logo_view), OutputMode::Normal, false, None, false),
                    (None, OutputMode::Normal, true, None, false),
                ] {
                    paint_output(
                        painter,
                        full,
                        &OutputPaint {
                            view,
                            mode,
                            standby,
                            alert,
                            logo_path: None,
                            background_video: None,
                            media_video: None,
                            transition_alpha: 0.8,
                            now: 2.0,
                            thumbnail: compact,
                            safe_margin_pct: 5.0,
                            min_font_px: 24,
                        },
                        &mut images,
                        ctx,
                        &theme,
                    );
                }
            });
        });
        pass.textures_delta.clear();
    }
}
