use eframe::egui::{
    self, Color32, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle, Visuals,
};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use worship_core::settings::{AppSettings, OperatorPalette};

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub panel_alt: Color32,
    pub raised: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub accent_soft: Color32,
    pub blue: Color32,
    pub live: Color32,
    pub ok: Color32,
    pub warning: Color32,
    pub danger: Color32,
    pub preview_bg: Color32,
    pub selection: Color32,
}

impl Palette {
    pub fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x0c, 0x10, 0x19),
            panel: Color32::from_rgb(0x13, 0x18, 0x23),
            panel_alt: Color32::from_rgb(0x18, 0x1f, 0x2c),
            raised: Color32::from_rgb(0x20, 0x29, 0x39),
            border: Color32::from_rgb(0x2a, 0x34, 0x46),
            border_soft: Color32::from_rgb(0x21, 0x29, 0x37),
            text: Color32::from_rgb(0xe8, 0xed, 0xf6),
            muted: Color32::from_rgb(0x99, 0xa5, 0xb8),
            faint: Color32::from_rgb(0x7a, 0x86, 0x99),
            accent: Color32::from_rgb(0xf0, 0xa5, 0x3c),
            on_accent: Color32::BLACK,
            accent_soft: Color32::from_rgb(0x3a, 0x2c, 0x1a),
            blue: Color32::from_rgb(0x62, 0x9c, 0xff),
            live: Color32::from_rgb(0xff, 0x5a, 0x6a),
            ok: Color32::from_rgb(0x4b, 0xc9, 0x94),
            warning: Color32::from_rgb(0xf0, 0xb4, 0x4d),
            danger: Color32::from_rgb(0xff, 0x6b, 0x73),
            preview_bg: Color32::from_rgb(0x09, 0x0c, 0x12),
            selection: Color32::from_rgb(0x28, 0x38, 0x54),
        }
    }

    pub fn light() -> Self {
        Self {
            bg: Color32::from_rgb(0xe9, 0xec, 0xf1),
            panel: Color32::from_rgb(0xf7, 0xf8, 0xfa),
            panel_alt: Color32::from_rgb(0xef, 0xf2, 0xf6),
            raised: Color32::from_rgb(0xe2, 0xe7, 0xee),
            border: Color32::from_rgb(0xc5, 0xcd, 0xd9),
            border_soft: Color32::from_rgb(0xdb, 0xe0, 0xe7),
            text: Color32::from_rgb(0x1a, 0x22, 0x30),
            muted: Color32::from_rgb(0x54, 0x61, 0x72),
            faint: Color32::from_rgb(0x6e, 0x79, 0x88),
            accent: Color32::from_rgb(0xb9, 0x6f, 0x0c),
            on_accent: Color32::WHITE,
            accent_soft: Color32::from_rgb(0xfb, 0xee, 0xdb),
            blue: Color32::from_rgb(0x1f, 0x64, 0xcf),
            live: Color32::from_rgb(0xc5, 0x2f, 0x43),
            ok: Color32::from_rgb(0x1f, 0x88, 0x5e),
            warning: Color32::from_rgb(0x9a, 0x67, 0x00),
            danger: Color32::from_rgb(0xb7, 0x21, 0x2c),
            preview_bg: Color32::from_rgb(0xcf, 0xd5, 0xde),
            selection: Color32::from_rgb(0xd4, 0xe2, 0xf8),
        }
    }
}

pub struct Theme {
    pub palette: Palette,
    pub operator: Palette,
    pub slide_families: Vec<String>,
    pub is_dark: bool,
}

impl Theme {
    pub fn new(settings: &AppSettings, slide_families: Vec<String>) -> Self {
        let is_dark = settings.theme != "light";
        let palette = if is_dark {
            Palette::dark()
        } else {
            Palette::light()
        };
        let [first, second, accent] = gradient_colors(settings.operator_palette, is_dark);
        let mut operator = palette;
        operator.bg = palette.bg.lerp_to_gamma(first, 0.18);
        operator.panel = palette.panel.lerp_to_gamma(first, 0.14);
        operator.panel_alt = palette.panel_alt.lerp_to_gamma(second, 0.16);
        operator.raised = palette.raised.lerp_to_gamma(first, 0.22);
        operator.selection = palette.selection.lerp_to_gamma(first, 0.42);
        operator.accent = accent;
        operator.accent_soft = operator.panel.lerp_to_gamma(accent, 0.16);
        Self {
            palette: Palette::dark(),
            operator,
            is_dark,
            slide_families,
        }
    }
}

fn gradient_colors(choice: OperatorPalette, dark: bool) -> [Color32; 3] {
    use OperatorPalette::*;
    let (a, b, bright, deep) = match choice {
        Anggur => (0x7943ba, 0xb53976, 0xffcf85, 0x884198),
        Samudra => (0x2356c6, 0x099fae, 0x79e5ff, 0x006689),
        Hutan => (0x007866, 0x89a540, 0xa1efb3, 0x176347),
        Senja => (0xbe415c, 0xe88926, 0xffb886, 0xa23d21),
    };
    let rgb = |n: u32| Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8);
    [rgb(a), rgb(b), rgb(if dark { bright } else { deep })]
}

#[test]
fn gradient_budget_prioritizes_live_video() {
    assert_eq!(gradient_interval("economy", false), None);
    assert_eq!(gradient_interval("high", true), Some(0));
    assert!(gradient_interval("balanced", true) > gradient_interval("balanced", false));
}

fn gradient_interval(mode: &str, live: bool) -> Option<u64> {
    match mode {
        "economy" => None,
        "high" => Some(0),
        _ if live => Some(120),
        _ => Some(33),
    }
}

pub fn schedule_gradient(ctx: &egui::Context, settings: &AppSettings, live: bool) {
    if settings.moving_gradient {
        if let Some(ms) = gradient_interval(&settings.performance_mode, live) {
            ctx.request_repaint_after(std::time::Duration::from_millis(ms));
        }
    }
}

/// Paint a slowly shifting wash behind operator controls using one mesh.
pub fn paint_gradient(ui: &egui::Ui, rect: egui::Rect, settings: &AppSettings, strength: f32) {
    if !rect.is_positive() || !rect.is_finite() {
        return;
    }
    let dark = settings.theme != "light";
    let [a, b, _] = gradient_colors(settings.operator_palette, dark);
    let phase = if settings.moving_gradient && settings.performance_mode != "economy" {
        ui.input(|i| (i.time * 0.35).rem_euclid(std::f64::consts::TAU) as f32)
    } else {
        0.0
    };
    let mut mesh = egui::Mesh::default();
    const COLS: u32 = 24;
    for row in 0..=4 {
        let y = row as f32 / 4.0;
        for col in 0..=COLS {
            let x = col as f32 / COLS as f32;
            let wave = x * 6.8 + y * 1.9;
            let blend = 0.5 + 0.5 * (wave + phase).sin();
            let glow = 0.68 + 0.32 * (wave * 1.6 - phase).cos();
            let opacity = strength * glow * if dark { 1.0 } else { 0.55 };
            let color = a.lerp_to_gamma(b, blend).gamma_multiply(opacity);
            mesh.colored_vertex(rect.lerp_inside(egui::vec2(x, y)), color);
            if row > 0 && col > 0 {
                let i = row * (COLS + 1) + col;
                mesh.add_triangle(i - COLS - 2, i - COLS - 1, i);
                mesh.add_triangle(i - COLS - 2, i, i - 1);
            }
        }
    }
    ui.painter().add(mesh);
}

const FAMILY_FILES: &[(&str, &str, &str, &str)] = &[
    ("Segoe UI", "segoeui.ttf", "segoeuib.ttf", "segoeuii.ttf"),
    ("Arial", "arial.ttf", "arialbd.ttf", "ariali.ttf"),
    ("Georgia", "georgia.ttf", "georgiab.ttf", "georgiai.ttf"),
    ("Times New Roman", "times.ttf", "timesbd.ttf", "timesi.ttf"),
    ("Verdana", "verdana.ttf", "verdanab.ttf", "verdanai.ttf"),
    ("Tahoma", "tahoma.ttf", "tahomabd.ttf", "tahoma.ttf"),
    ("Trebuchet MS", "trebuc.ttf", "trebucbd.ttf", "trebucit.ttf"),
    ("Courier New", "cour.ttf", "courbd.ttf", "couri.ttf"),
];

const BOLD_ITALIC_FILES: &[(&str, &str)] = &[
    ("Segoe UI", "segoeuiz.ttf"),
    ("Arial", "arialbi.ttf"),
    ("Georgia", "georgiaz.ttf"),
    ("Times New Roman", "timesbi.ttf"),
    ("Verdana", "verdanaz.ttf"),
    ("Tahoma", "tahomabd.ttf"),
    ("Trebuchet MS", "trebucbi.ttf"),
    ("Courier New", "courbi.ttf"),
];

pub fn install_fonts(ctx: &egui::Context) -> Vec<String> {
    let mut fonts = FontDefinitions::default();
    let fallback_names: Vec<String> = fonts.font_data.keys().cloned().collect();
    let mut loaded = Vec::new();
    let symbol_key = "ui-symbols";
    let symbol_loaded = std::fs::read("C:/Windows/Fonts/seguisym.ttf")
        .ok()
        .map(|bytes| {
            fonts.font_data.insert(
                symbol_key.to_string(),
                Arc::new(FontData::from_owned(bytes)),
            );
            true
        })
        .unwrap_or(false);

    let add_face = |fonts: &mut FontDefinitions, key: String, file: &str| -> bool {
        let path = Path::new("C:/Windows/Fonts").join(file);
        let Ok(bytes) = std::fs::read(&path) else {
            return false;
        };
        fonts
            .font_data
            .insert(key.clone(), Arc::new(FontData::from_owned(bytes)));
        true
    };

    for (family, regular, bold, italic) in FAMILY_FILES {
        let regular_key = format!("slide-{family}-regular");
        if !add_face(&mut fonts, regular_key.clone(), regular) {
            continue;
        }
        let bold_key = format!("slide-{family}-bold");
        let bold_loaded = add_face(&mut fonts, bold_key.clone(), bold);
        let italic_key = format!("slide-{family}-italic");
        let italic_loaded = add_face(&mut fonts, italic_key.clone(), italic);
        let bold_italic_file = BOLD_ITALIC_FILES
            .iter()
            .find(|(name, _)| name == family)
            .map(|(_, file)| *file)
            .unwrap_or(bold);
        let bold_italic_key = format!("slide-{family}-bold-italic");
        let bold_italic_loaded = add_face(&mut fonts, bold_italic_key.clone(), bold_italic_file);

        for (name, key) in [
            (family.to_string(), regular_key.clone()),
            (
                format!("{family} Bold"),
                if bold_loaded {
                    bold_key.clone()
                } else {
                    regular_key.clone()
                },
            ),
            (
                format!("{family} Italic"),
                if italic_loaded {
                    italic_key
                } else {
                    regular_key.clone()
                },
            ),
            (
                format!("{family} Bold Italic"),
                if bold_italic_loaded {
                    bold_italic_key.clone()
                } else if bold_loaded {
                    bold_key.clone()
                } else {
                    regular_key.clone()
                },
            ),
        ] {
            let mut chain = vec![key];
            if symbol_loaded {
                chain.push(symbol_key.to_string());
            }
            chain.extend(fallback_names.iter().cloned());
            fonts.families.insert(FontFamily::Name(name.into()), chain);
        }
        loaded.push(family.to_string());
    }

    if let Some(ui_regular) = fonts
        .font_data
        .keys()
        .find(|k| *k == "slide-Segoe UI-regular")
        .cloned()
    {
        let mut chain = vec![ui_regular];
        if symbol_loaded {
            chain.push(symbol_key.to_string());
        }
        chain.extend(fallback_names.iter().cloned());
        fonts.families.insert(FontFamily::Proportional, chain);
    }

    ctx.set_fonts(fonts);
    loaded
}

pub fn apply(ctx: &egui::Context, theme: &Theme) {
    let p = theme.operator;
    let mut visuals = if theme.is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.panel_fill = p.panel;
    visuals.window_fill = p.panel_alt;
    visuals.extreme_bg_color = p.preview_bg;
    visuals.faint_bg_color = p.panel_alt;
    visuals.code_bg_color = p.preview_bg;
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.bg_fill = p.panel;
    visuals.widgets.noninteractive.weak_bg_fill = p.panel_alt;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border_soft);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.inactive.bg_fill = p.raised;
    visuals.widgets.inactive.weak_bg_fill = p.panel_alt;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.hovered.bg_fill = p.selection;
    visuals.widgets.hovered.weak_bg_fill = p.selection;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.blue);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.active.bg_fill = p.blue;
    visuals.widgets.active.weak_bg_fill = p.blue;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.blue);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    visuals.widgets.open.bg_fill = p.selection;
    visuals.widgets.open.weak_bg_fill = p.selection;
    visuals.selection.bg_fill = p.selection;
    visuals.selection.stroke = Stroke::new(1.0, p.blue);
    visuals.hyperlink_color = p.blue;
    visuals.override_text_color = Some(p.text);
    ctx.set_visuals_of(
        if theme.is_dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        },
        visuals,
    );

    for mode in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(mode, |style| {
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(10.0, 5.0);
            style.spacing.interact_size.y = 26.0;
            style.text_styles = BTreeMap::from([
                (TextStyle::Heading, FontId::proportional(20.0)),
                (TextStyle::Body, FontId::proportional(13.5)),
                (TextStyle::Button, FontId::proportional(13.5)),
                (TextStyle::Small, FontId::proportional(11.5)),
                (TextStyle::Monospace, FontId::monospace(12.5)),
            ]);
            style.animation_time = 0.12;
        });
    }
    ctx.set_theme(if theme.is_dark {
        egui::ThemePreference::Dark
    } else {
        egui::ThemePreference::Light
    });
}

pub fn parse_color(value: &str) -> Color32 {
    let trimmed = value.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        match hex.len() {
            6 => {
                if let (Ok(r), Ok(g), Ok(b)) = (
                    u8::from_str_radix(&hex[0..2], 16),
                    u8::from_str_radix(&hex[2..4], 16),
                    u8::from_str_radix(&hex[4..6], 16),
                ) {
                    return Color32::from_rgb(r, g, b);
                }
            }
            8 => {
                if let (Ok(r), Ok(g), Ok(b), Ok(a)) = (
                    u8::from_str_radix(&hex[0..2], 16),
                    u8::from_str_radix(&hex[2..4], 16),
                    u8::from_str_radix(&hex[4..6], 16),
                    u8::from_str_radix(&hex[6..8], 16),
                ) {
                    return Color32::from_rgba_unmultiplied(r, g, b, a);
                }
            }
            _ => {}
        }
    }
    Color32::WHITE
}

pub fn color_with_alpha(color: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (color.a() as f32 * alpha.clamp(0.0, 1.0)) as u8,
    )
}

pub fn font_family_for(family: &str, bold: bool, italic: bool) -> FontFamily {
    if bold && italic {
        FontFamily::Name(format!("{family} Bold Italic").into())
    } else if bold {
        FontFamily::Name(format!("{family} Bold").into())
    } else if italic {
        FontFamily::Name(format!("{family} Italic").into())
    } else {
        FontFamily::Name(family.to_string().into())
    }
}
