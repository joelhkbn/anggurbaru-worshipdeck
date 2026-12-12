use crate::app::{
    AppAction, Dialog, NativeApp, NewScheduleForm, SettingsDraft, SongEditorForm, ToastKind,
};
use crate::platform;
use crate::theme::{self, parse_color};
use eframe::egui::{
    self, Align, Button, Color32, ComboBox, Frame, Margin, RichText, ScrollArea, Stroke, TextEdit,
    Ui,
};
use worship_core::models::{MonitorInfo, TextAlign, TextStyle, TextVAlign, FONT_FAMILIES};
use worship_core::service::WorshipService;

pub fn show(app: &mut NativeApp, ctx: &egui::Context) {
    let mut dialog = std::mem::replace(&mut app.dialog, Dialog::None);
    let escape =
        !matches!(dialog, Dialog::None) && ctx.input(|input| input.key_pressed(egui::Key::Escape));
    let mut close = false;
    match &mut dialog {
        Dialog::None => {}
        Dialog::Schedules => {
            close = schedules_dialog(app, ctx);
        }
        Dialog::NewSchedule(form) => {
            close = new_schedule_dialog(app, ctx, form);
        }
        Dialog::ScheduleInfo(form) => {
            close = crate::dialogs_extra::schedule_info_dialog(app, ctx, form);
        }
        Dialog::ConfirmScheduleDelete { id, title } => {
            close = crate::dialogs_extra::confirm_delete_schedule(app, ctx, id, title);
        }
        Dialog::ConfirmItemDelete { id, title } => {
            close = crate::dialogs_extra::confirm_delete_item(app, ctx, id, title);
        }
        Dialog::ConfirmItemsDelete { ids, count } => {
            close = crate::dialogs_extra::confirm_delete_items(app, ctx, ids, *count);
        }
        Dialog::ConfirmBackgroundsDelete { ids, count } => {
            close = crate::dialogs_extra::confirm_delete_backgrounds(app, ctx, ids, *count);
        }
        Dialog::SongEditor(form) => {
            close = song_editor_dialog(app, ctx, form);
        }
        Dialog::ConfirmSongDelete { id, title } => {
            close = confirm_delete_song(app, ctx, id, title);
        }
        Dialog::ItemSettings(form) => {
            close = crate::dialogs_extra::item_settings_dialog(app, ctx, form);
        }
        Dialog::BackgroundEditor(form) => {
            close = crate::dialogs_extra::background_editor_dialog(app, ctx, form);
        }
        Dialog::ConfirmBackgroundDelete { id, title } => {
            close = crate::dialogs_extra::confirm_delete_background(app, ctx, id, title);
        }
        Dialog::ConfirmMediaDelete { id, name } => {
            close = crate::dialogs_extra::confirm_delete_media(app, ctx, id, name);
        }
        Dialog::ConfirmAlertsClear => {
            close = crate::dialogs_extra::confirm_clear_alerts(app, ctx);
        }
        Dialog::ConfirmAlertDelete { id, name } => {
            close = crate::dialogs_extra::confirm_delete_alert(app, ctx, id, name);
        }
        Dialog::ConfirmLibraryRestore { path } => {
            close = crate::dialogs_extra::confirm_restore_library(app, ctx, path);
        }
        Dialog::ConfirmBibleVersionDelete { id, name } => {
            close = crate::dialogs_extra::confirm_delete_bible_version(app, ctx, id, name);
        }
        Dialog::Alerts => {
            close = crate::dialogs_extra::alerts_window(app, ctx);
        }
        Dialog::ImportBible {
            path,
            confirmed,
            error,
        } => {
            close = crate::dialogs_extra::import_bible_dialog(app, ctx, path, confirmed, error);
        }
        Dialog::EasyWorshipImport(form) => {
            close = crate::dialogs_extra::easyworship_import_dialog(app, ctx, form);
        }
        Dialog::EasyWorshipScheduleImport(form) => {
            close = crate::dialogs_extra::easyworship_schedule_import_dialog(app, ctx, form);
        }
        Dialog::EasyWorshipBibleImport(form) => {
            close = crate::dialogs_extra::easyworship_bible_import_dialog(app, ctx, form);
        }
        Dialog::BibleAttribution => {
            close = crate::dialogs_extra::bible_attribution_dialog(app, ctx);
        }
        Dialog::BibleCompare => {
            close = crate::dialogs_extra::bible_compare_dialog(app, ctx);
        }
        Dialog::Settings(draft) => {
            close = settings_dialog(app, ctx, draft);
        }
        Dialog::Check { report, screens } => {
            close = check_dialog(app, ctx, report, screens);
        }
        Dialog::About => {
            close = about_dialog(app, ctx);
        }
        Dialog::Shortcuts => {
            close = shortcuts_dialog(app, ctx);
        }
        Dialog::Guide { query, selected } => {
            close = guide_dialog(app, ctx, query, selected);
        }
    }
    if escape {
        close = true;
    }
    if !close && matches!(app.dialog, Dialog::None) {
        app.dialog = dialog;
    }
}

fn modal_frame(p: &theme::Palette) -> Frame {
    Frame::window(&egui::Style::default())
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .inner_margin(Margin::same(16))
}

fn schedules_dialog(app: &mut NativeApp, ctx: &egui::Context) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    if app.dirty_schedules {
        // Keep the list current without blocking this frame.
        if let Some(service) = app.service_ref() {
            if let Ok(list) = service.list_schedules() {
                app.schedule_list = list;
                app.dirty_schedules = false;
            }
        }
    }
    egui::Modal::new(egui::Id::unique("schedules-modal"))
        .frame(modal_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(520.0);
            ui.horizontal(|ui| {
                ui.heading("Jadwal");
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Tutup").clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(8.0);
            ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                if app.schedule_list.is_empty() {
                    ui.label(RichText::new("Belum ada jadwal tersimpan.").color(p.muted));
                }
                let list = app.schedule_list.clone();
                for summary in &list {
                    Frame::NONE
                        .fill(p.panel_alt)
                        .stroke(Stroke::new(1.0, p.border_soft))
                        .corner_radius(5.0)
                        .inner_margin(Margin::symmetric(10, 7))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(&summary.title).strong().color(p.text));
                                    let meta = format!(
                                        "{} • {} item{}",
                                        summary
                                            .service_date
                                            .clone()
                                            .unwrap_or_else(|| "tanpa tanggal".into()),
                                        summary.item_count,
                                        if summary.is_draft { " • draft" } else { "" }
                                    );
                                    ui.label(RichText::new(meta).small().color(p.muted));
                                });
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button("Buka").clicked() {
                                        app.request(AppAction::OpenSchedule(summary.id.clone()));
                                        close = true;
                                    }
                                });
                            });
                        });
                    ui.add_space(4.0);
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Buat jadwal baru…").clicked() {
                    app.dialog = Dialog::NewSchedule(NewScheduleForm {
                        title: format!("Ibadah {}", chrono::Local::now().format("%d-%m-%Y")),
                        service_date: chrono::Local::now().format("%Y-%m-%d").to_string(),
                        operator: String::new(),
                        notes: String::new(),
                    });
                    close = true;
                }
            });
        });
    close
}

fn new_schedule_dialog(
    app: &mut NativeApp,
    ctx: &egui::Context,
    form: &mut NewScheduleForm,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("new-schedule-modal"))
        .frame(modal_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(440.0);
            ui.heading("Jadwal Baru");
            ui.add_space(8.0);
            egui::Grid::new("new-schedule-grid")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Judul");
                    ui.add(TextEdit::singleline(&mut form.title).desired_width(300.0));
                    ui.end_row();
                    ui.label("Tanggal ibadah");
                    ui.add(TextEdit::singleline(&mut form.service_date).desired_width(160.0));
                    ui.end_row();
                    ui.label("Operator");
                    ui.add(TextEdit::singleline(&mut form.operator).desired_width(220.0));
                    ui.end_row();
                    ui.label("Catatan");
                    ui.add(
                        TextEdit::multiline(&mut form.notes)
                            .desired_width(300.0)
                            .desired_rows(3),
                    );
                    ui.end_row();
                });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        Button::new(RichText::new("Buat Jadwal").strong().color(p.on_accent))
                            .fill(p.accent),
                    )
                    .clicked()
                {
                    if form.title.trim().is_empty() {
                        app.error("Judul jadwal tidak boleh kosong.");
                    } else {
                        app.request(AppAction::CreateSchedule {
                            title: form.title.trim().to_string(),
                            service_date: Some(form.service_date.trim().to_string())
                                .filter(|v| !v.is_empty()),
                            operator: Some(form.operator.trim().to_string())
                                .filter(|v| !v.is_empty()),
                            notes: Some(form.notes.trim().to_string()).filter(|v| !v.is_empty()),
                        });
                        close = true;
                    }
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

fn labeled_field(ui: &mut Ui, label: &str, value: &mut String) {
    ui.label(RichText::new(label).small());
    ui.add(
        TextEdit::singleline(value)
            .desired_width(f32::INFINITY)
            .margin(egui::Margin::symmetric(7, 5)),
    );
    ui.add_space(4.0);
}

fn song_editor_dialog(app: &mut NativeApp, ctx: &egui::Context, form: &mut SongEditorForm) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    let mut open = true;
    let slides = WorshipService::parse_lyrics(&form.lyrics);
    egui::Window::new(if form.editing_id.is_some() {
        "Edit Lagu"
    } else {
        "Lagu Baru"
    })
    .open(&mut open)
    .default_size([760.0, 680.0])
    .min_width(620.0)
    .resizable(true)
    .collapsible(false)
    .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
    .show(ctx, |ui| {
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            close = true;
        }
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(520.0)
            .show(ui, |ui| {
                ui.columns(2, |columns| {
                    labeled_field(&mut columns[0], "Judul *", &mut form.title);
                    labeled_field(
                        &mut columns[0],
                        "Judul alternatif",
                        &mut form.alt_title,
                    );
                    labeled_field(&mut columns[0], "Penulis", &mut form.author);
                    labeled_field(&mut columns[0], "Hak cipta", &mut form.copyright);
                    labeled_field(&mut columns[0], "Catatan", &mut form.notes);
                    labeled_field(&mut columns[1], "Nomor lagu", &mut form.song_number);
                    labeled_field(&mut columns[1], "Lisensi CCLI", &mut form.ccli_license);
                    labeled_field(&mut columns[1], "No. CCLI lagu", &mut form.ccli_song_no);
                    columns[1].add_space(4.0);
                    columns[1].checkbox(&mut form.favorite, "Tandai favorit");
                });
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("LIRIK & BAGIAN").small().strong().color(p.accent));
                    ui.label(
                        RichText::new(format!(
                            "{} slide terdeteksi • gunakan [Verse 1], [Chorus], [Bridge]…",
                            slides.len()
                        ))
                        .small()
                        .color(p.muted),
                    );
                });
                ui.add(
                    TextEdit::multiline(&mut form.lyrics)
                        .code_editor()
                        .desired_rows(14)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);
                ui.collapsing(
                    RichText::new("Gaya lagu").color(p.text),
                    |ui| style_editor(ui, &mut form.style, &p),
                );
                if form.editing_id.is_none() {
                    ui.checkbox(
                        &mut form.allow_duplicate,
                        "Izinkan judul yang sama dengan lagu lain",
                    );
                }
                if let Some(error) = &form.error {
                    ui.add_space(4.0);
                    ui.label(RichText::new(error).color(p.danger));
                }
            });
        ui.add_space(8.0);
        ui.separator();
        ui.horizontal(|ui| {
            if ui
                .add(
                    Button::new(RichText::new("Simpan").strong().color(p.on_accent))
                        .fill(p.accent),
                )
                .clicked()
            {
                if form.title.trim().is_empty() {
                    form.error = Some("Judul lagu tidak boleh kosong.".into());
                } else if slides.is_empty() {
                    form.error = Some("Lirik lagu belum diisi.".into());
                } else if let Some(input) = form.to_input() {
                    if form.editing_id.is_none() && !form.allow_duplicate {
                        match app
                            .service_ref()
                            .map(|service| service.find_song_duplicate(input.title.as_str()))
                        {
                            Some(Ok(Some(existing))) => {
                                form.error = Some(format!(
                                    "Lagu dengan judul serupa sudah ada: {}. Centang izin duplikat untuk melanjutkan.",
                                    existing.title
                                ));
                            }
                            Some(Err(error)) => form.error = Some(error.to_string()),
                            _ => {
                                app.request(AppAction::SaveNewSong(
                                    Box::new(input),
                                    form.allow_duplicate,
                                ));
                                close = true;
                            }
                        }
                    } else if let Some(id) = form.editing_id.clone() {
                        app.request(AppAction::SaveSong(id, Box::new(input)));
                        close = true;
                    } else {
                        app.request(AppAction::SaveNewSong(
                            Box::new(input),
                            form.allow_duplicate,
                        ));
                        close = true;
                    }
                }
            }
            if ui.button("Batal").clicked() {
                close = true;
            }
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if form.editing_id.is_some() && ui.button("Hapus lagu…").clicked() {
                    if let Some(id) = form.editing_id.clone() {
                        app.open_delete_song_confirm(id);
                        close = true;
                    }
                }
            });
        });
    });
    if !open {
        close = true;
    }
    close
}

fn confirm_delete_song(app: &mut NativeApp, ctx: &egui::Context, id: &str, title: &str) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-song-delete"))
        .frame(modal_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.heading("Hapus lagu?");
            ui.add_space(4.0);
            ui.label(format!(
                "Lagu \"{title}\" akan dihapus dari pustaka. Item jadwal yang sudah ada tetap menyimpan snapshot liriknya."
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        Button::new(RichText::new("Hapus").color(Color32::WHITE))
                            .fill(p.danger),
                    )
                    .clicked()
                {
                    app.request(AppAction::DeleteSong(id.to_string()));
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SettingsPage {
    Display,
    Live,
    Audience,
    Stage,
    Songs,
    Scripture,
    Performance,
    Storage,
}

impl SettingsPage {
    const ALL: [(Self, &'static str); 8] = [
        (Self::Display, "Tampilan"),
        (Self::Live, "Live & Transisi"),
        (Self::Audience, "Audiens"),
        (Self::Stage, "Panggung"),
        (Self::Songs, "Lagu"),
        (Self::Scripture, "Alkitab"),
        (Self::Performance, "Performa"),
        (Self::Storage, "Penyimpanan"),
    ];

    fn navigation(&mut self, ui: &mut Ui) {
        for (page, label) in Self::ALL {
            ui.selectable_value(self, page, label);
        }
    }
}

fn settings_body_height(available: f32, viewport: f32) -> f32 {
    (available - 66.0).min(viewport - 145.0).max(115.0)
}

#[test]
fn settings_reserves_visible_space_for_title_and_actions() {
    for viewport in [400.0, 580.0, 800.0] {
        assert!(settings_body_height(900.0, viewport) <= viewport - 130.0);
    }
}

fn settings_dialog(app: &mut NativeApp, ctx: &egui::Context, draft: &mut SettingsDraft) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    let mut open = true;
    let page_id = egui::Id::unique("operator-settings-page");
    let mut page = ctx
        .data(|data| data.get_temp(page_id))
        .unwrap_or(SettingsPage::Display);
    egui::Window::new("Pengaturan Worship Deck")
        .open(&mut open)
        .default_size([690.0, 470.0])
        .min_width(340.0)
        .resizable(true)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
            let sidebar = ui.available_width() >= 610.0 && ui.available_height() >= 350.0;
            if !sidebar {
                ui.horizontal_wrapped(|ui| page.navigation(ui));
                ui.separator();
            }
            let navigation_height = ui.min_rect().height();
            let height = settings_body_height(
                ui.available_height(),
                ctx.content_rect().height() - navigation_height,
            );
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), height),
                egui::Layout::left_to_right(Align::Min),
                |ui| {
                    if sidebar {
                        ui.allocate_ui_with_layout(
                            egui::vec2(134.0, height),
                            egui::Layout::top_down_justified(Align::Min),
                            |ui| {
                                page.navigation(ui);
                            },
                        );
                        ui.separator();
                    }
                    ui.vertical(|ui| {
                        ui.set_height(height);
                        ScrollArea::both()
                            .id_salt(("settings-scroll", page))
                            .auto_shrink([false, false])
                            .max_height(height)
                            .show(ui, |ui| {
                                ui.push_id(page, |ui| settings_page(app, ui, draft, page));
                            });
                    });
                },
            );
            ctx.data_mut(|data| data.insert_temp(page_id, page));
            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                let save = ui
                    .add(
                        Button::new(RichText::new("Simpan").strong().color(p.on_accent))
                            .fill(p.accent),
                    )
                    .clicked();
                let apply = ui.button("Terapkan").clicked();
                if save || apply {
                    draft.settings.logo_path =
                        Some(draft.logo_path.trim().to_string()).filter(|value| !value.is_empty());
                    match draft.settings.validate() {
                        Ok(()) => {
                            app.request(AppAction::SaveSettings(Box::new(draft.settings.clone())));
                            close = save;
                        }
                        Err(error) => app.error(error),
                    }
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    if !open {
        close = true;
    }
    close
}

fn settings_page(app: &mut NativeApp, ui: &mut Ui, draft: &mut SettingsDraft, page: SettingsPage) {
    let p = app.theme.operator;
    match page {
        SettingsPage::Display => {
            egui::Grid::new("display-settings")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Tema");
                    ComboBox::from_id_salt("theme")
                        .selected_text(match draft.settings.theme.as_str() {
                            "light" => "Terang",
                            _ => "Gelap",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut draft.settings.theme, "dark".into(), "Gelap");
                            ui.selectable_value(
                                &mut draft.settings.theme,
                                "light".into(),
                                "Terang",
                            );
                        });
                    ui.end_row();
                    ui.label("Palet operator");
                    ui.horizontal(|ui| {
                        use worship_core::settings::OperatorPalette::*;
                        for (palette, name) in [
                            (Anggur, "Anggur"),
                            (Samudra, "Samudra"),
                            (Hutan, "Hutan"),
                            (Senja, "Senja"),
                        ] {
                            ui.selectable_value(
                                &mut draft.settings.operator_palette,
                                palette,
                                name,
                            );
                        }
                    });
                    ui.end_row();
                    ui.label("Gradasi");
                    ui.add_enabled(
                        draft.settings.performance_mode != "economy",
                        egui::Checkbox::new(
                            &mut draft.settings.moving_gradient,
                            "Gradasi bergerak",
                        ),
                    )
                    .on_disabled_hover_text(
                        "Mode Hemat membekukan gradasi. Ubah mode di Performa.",
                    );
                    ui.end_row();
                    ui.label("Contoh");
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(300.0, 76.0), egui::Sense::hover());
                    let sample = theme::Theme::new(&draft.settings, Vec::new()).operator;
                    ui.painter().rect_filled(rect, 0, sample.bg);
                    let live = app
                        .control
                        .as_ref()
                        .is_some_and(|state| state.live.is_some());
                    theme::schedule_gradient(ui.ctx(), &draft.settings, live);
                    theme::paint_gradient(ui, rect, &draft.settings, 0.52);
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "Anggur Baru",
                        egui::FontId::proportional(15.0),
                        sample.text,
                    );
                    ui.end_row();
                    ui.label("Skala antarmuka");
                    ComboBox::from_id_salt("ui-scale")
                        .selected_text(format!("{:.0}%", draft.settings.ui_scale * 100.0))
                        .show_ui(ui, |ui| {
                            for scale in [1.0_f32, 1.1, 1.25, 1.5, 1.75] {
                                ui.selectable_value(
                                    &mut draft.settings.ui_scale,
                                    scale,
                                    format!("{:.0}%", scale * 100.0),
                                );
                            }
                        });
                    ui.end_row();
                });
        }
        SettingsPage::Live => {
            egui::Grid::new("output-settings")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Transisi");
                    ComboBox::from_id_salt("transition")
                        .selected_text(if draft.settings.transition.kind == "fade" {
                            "Fade"
                        } else {
                            "Cut"
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut draft.settings.transition.kind,
                                "cut".into(),
                                "Cut",
                            );
                            ui.selectable_value(
                                &mut draft.settings.transition.kind,
                                "fade".into(),
                                "Fade",
                            );
                        });
                    ui.end_row();
                    ui.label("Durasi transisi");
                    ui.add(
                        egui::Slider::new(&mut draft.settings.transition.duration_ms, 0..=5000)
                            .suffix(" ms"),
                    );
                    ui.end_row();
                    ui.label("Volume utama");
                    ui.add(
                        egui::Slider::new(&mut draft.settings.master_volume, 0.0..=1.0)
                            .show_value(true),
                    );
                    ui.end_row();
                });
            ui.add_space(10.0);
            ui.checkbox(
                &mut draft.settings.clear_on_slide_change,
                "Batalkan Clear saat pindah slide",
            )
            .on_hover_text("Teks muncul kembali ketika slide Live berubah.");
        }
        SettingsPage::Audience => {
            egui::Grid::new("audience-settings")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Rasio output");
                    ComboBox::from_id_salt("aspect")
                        .selected_text(match draft.settings.output_aspect.as_str() {
                            "16:9" => "16:9",
                            "4:3" => "4:3",
                            _ => "Otomatis",
                        })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut draft.settings.output_aspect,
                                "auto".into(),
                                "Otomatis",
                            );
                            ui.selectable_value(
                                &mut draft.settings.output_aspect,
                                "16:9".into(),
                                "16:9",
                            );
                            ui.selectable_value(
                                &mut draft.settings.output_aspect,
                                "4:3".into(),
                                "4:3",
                            );
                        });
                    ui.end_row();
                    ui.label("Margin aman");
                    ui.add(
                        egui::Slider::new(&mut draft.settings.safe_margin_pct, 0.0..=15.0)
                            .suffix(" %"),
                    );
                    ui.end_row();
                    ui.label("Logo kustom");
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut draft.logo_path)
                                .desired_width(200.0)
                                .hint_text("Kosongkan untuk logo bawaan"),
                        );
                        if ui.button("Pilih…").clicked() {
                            if let Some(path) = platform::pick_file(
                                "Pilih logo",
                                "Gambar",
                                &["png", "jpg", "jpeg", "webp", "bmp"],
                            ) {
                                draft.logo_path = path.display().to_string();
                            }
                        }
                    });
                    ui.end_row();
                    ui.label("Monitor audiens");
                    monitor_combo(
                        ui,
                        &app.monitors,
                        &mut draft.settings.audience_monitor,
                        "aud",
                    );
                    ui.end_row();
                    ui.label("Auto-fit minimum");
                    ui.add(
                        egui::DragValue::new(&mut draft.settings.auto_fit_min_px)
                            .range(12..=120)
                            .suffix(" px"),
                    );
                    ui.end_row();
                });
        }
        SettingsPage::Stage => {
            egui::Grid::new("stage-settings")
                .num_columns(2)
                .spacing([12.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Monitor panggung");
                    monitor_combo(
                        ui,
                        &app.monitors,
                        &mut draft.settings.stage_monitor,
                        "stage",
                    );
                    ui.end_row();
                });
            ui.add_space(10.0);
            ui.checkbox(
                &mut draft.settings.stage_show_notes,
                "Tampilkan catatan di panggung",
            );
            ui.checkbox(&mut draft.settings.stage_clock_24h, "Gunakan format 24 jam");
        }
        SettingsPage::Songs => {
            ui.checkbox(
                &mut draft.settings.show_slide_labels,
                "Tampilkan label bagian lagu",
            );
            ui.add_space(10.0);
            style_editor(ui, &mut draft.settings.song_style, &p);
        }
        SettingsPage::Scripture => {
            style_editor(ui, &mut draft.settings.scripture_style, &p);
        }
        SettingsPage::Performance => {
            ui.label(RichText::new("Mode performa").strong());
            for (value, label, description) in [
                ("economy", "Hemat", "Bekukan gradasi ruang kerja."),
                ("balanced", "Seimbang", "Kurangi gerakan gradasi saat Live."),
                ("high", "Performa tinggi", "Ikuti laju penyegaran layar."),
            ] {
                ui.add_space(5.0);
                ui.radio_value(
                    &mut draft.settings.performance_mode,
                    value.to_owned(),
                    label,
                )
                .on_hover_text(description);
            }
            if !draft.settings.moving_gradient {
                ui.separator();
                ui.label("Gradasi bergerak dinonaktifkan di Tampilan.");
            }
        }
        SettingsPage::Storage => {
            ui.label(RichText::new("CADANGAN").small().strong().color(p.accent));
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(
                    &mut draft.settings.backup_auto_daily,
                    "Cadangkan otomatis setiap hari",
                );
                ui.add(
                    egui::DragValue::new(&mut draft.settings.max_backup_count)
                        .range(1..=100)
                        .suffix(" berkas"),
                );
                if ui.button("Cadangkan sekarang").clicked() {
                    if let Some(service) = app.service_ref() {
                        match service.create_backup_now() {
                            Ok(record) => app.toast(
                                format!("Cadangan dibuat: {}", record.path),
                                ToastKind::Success,
                            ),
                            Err(error) => app.error(error),
                        }
                    }
                }
            });
            ui.add_space(10.0);
            ui.separator();
            ui.label(RichText::new("DATA").small().strong().color(p.accent));
            ui.label(
                RichText::new(
                    app.data_paths
                        .as_ref()
                        .map(|p| p.root.display().to_string())
                        .unwrap_or_default(),
                )
                .small()
                .color(p.muted),
            );
            ui.horizontal(|ui| {
                if ui.button("Buka folder data").clicked() {
                    app.request(AppAction::OpenDataFolder);
                }
            });
        }
    }
}

fn monitor_combo(
    ui: &mut Ui,
    monitors: &[worship_core::models::MonitorInfo],
    value: &mut Option<String>,
    prefix: &str,
) {
    let selected = value
        .as_deref()
        .and_then(|key| monitors.iter().find(|m| m.key == key))
        .map(|m| m.name.clone())
        .unwrap_or_else(|| "Otomatis".into());
    ComboBox::from_id_salt(format!("monitor-{prefix}"))
        .selected_text(selected)
        .width(220.0)
        .show_ui(ui, |ui| {
            if ui.selectable_label(value.is_none(), "Otomatis").clicked() {
                *value = None;
            }
            for monitor in monitors {
                if ui
                    .selectable_label(value.as_deref() == Some(&monitor.key), &monitor.name)
                    .clicked()
                {
                    *value = Some(monitor.key.clone());
                }
            }
        });
}

fn style_editor(ui: &mut Ui, style: &mut TextStyle, p: &theme::Palette) {
    egui::Grid::new(egui::Id::unique(("style", style as *const _ as usize)))
        .num_columns(3)
        .spacing([10.0, 7.0])
        .show(ui, |ui| {
            ui.label("Jenis huruf");
            ComboBox::from_id_salt(("font", style as *const _ as usize))
                .selected_text(&style.font_family)
                .show_ui(ui, |ui| {
                    for family in FONT_FAMILIES {
                        ui.selectable_value(&mut style.font_family, family.to_string(), *family);
                    }
                });
            ui.end_row();
            ui.label("Ukuran");
            ui.add(egui::Slider::new(&mut style.font_size_px, 12..=400).suffix(" px"));
            ui.end_row();
            ui.label("Gaya");
            ui.horizontal(|ui| {
                ui.checkbox(&mut style.bold, "B");
                ui.checkbox(&mut style.italic, "I");
                ui.checkbox(&mut style.underline, "U");
                ui.checkbox(&mut style.outline, "Outline");
                ui.checkbox(&mut style.shadow, "Shadow");
            });
            ui.end_row();
            ui.label("Warna teks");
            color_field(ui, &mut style.color);
            ui.end_row();
            ui.label("Perataan");
            ComboBox::from_id_salt(("align", style as *const _ as usize))
                .selected_text(match style.align {
                    TextAlign::Left => "Kiri",
                    TextAlign::Center => "Tengah",
                    TextAlign::Right => "Kanan",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut style.align, TextAlign::Left, "Kiri");
                    ui.selectable_value(&mut style.align, TextAlign::Center, "Tengah");
                    ui.selectable_value(&mut style.align, TextAlign::Right, "Kanan");
                });
            ui.end_row();
            ui.label("Vertikal");
            ComboBox::from_id_salt(("valign", style as *const _ as usize))
                .selected_text(match style.valign {
                    TextVAlign::Top => "Atas",
                    TextVAlign::Middle => "Tengah",
                    TextVAlign::Bottom => "Bawah",
                })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut style.valign, TextVAlign::Top, "Atas");
                    ui.selectable_value(&mut style.valign, TextVAlign::Middle, "Tengah");
                    ui.selectable_value(&mut style.valign, TextVAlign::Bottom, "Bawah");
                });
            ui.end_row();
            ui.label("Latar teks");
            ui.horizontal(|ui| {
                let mut enabled = style.background_color.is_some();
                if ui.checkbox(&mut enabled, "Aktif").changed() {
                    style.background_color = if enabled {
                        Some("#00000000".into())
                    } else {
                        None
                    };
                }
                if let Some(color) = &mut style.background_color {
                    color_field(ui, color);
                }
            });
            ui.end_row();
        });
    let _ = p;
}

fn color_field(ui: &mut Ui, value: &mut String) {
    let mut color = parse_color(value);
    if ui.color_edit_button_srgba(&mut color).changed() {
        *value = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
    }
    ui.add(
        TextEdit::singleline(value)
            .desired_width(90.0)
            .char_limit(9),
    );
}

#[derive(Debug, PartialEq, Eq)]
enum ScreenRoute {
    Unknown,
    SingleDisplay,
    Missing,
    DiffersFromSetting,
    Primary,
    SharesAudience,
    Detected(String),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ScreenCheck {
    audience: ScreenRoute,
    stage: Option<ScreenRoute>,
}

impl ScreenCheck {
    pub fn capture(app: &NativeApp) -> Self {
        let fresh = platform::list_monitors().unwrap_or_default();
        let audience = app.monitor_for_key(app.audience_monitor.as_deref());
        let stage = app.monitor_for_key(app.stage_monitor.as_deref());
        check_screens(
            &fresh,
            audience.map(|m| m.key.as_str()),
            stage.map(|m| m.key.as_str()),
            app.settings.audience_monitor.as_deref(),
            app.settings.stage_monitor.as_deref(),
            app.stage_open,
        )
    }

    fn show(&self, ui: &mut Ui, p: &theme::Palette) {
        ui.add_space(8.0);
        Frame::NONE
            .fill(p.panel_alt)
            .stroke(Stroke::new(1.0, p.border_soft))
            .corner_radius(4.0)
            .inner_margin(Margin::symmetric(9, 7))
            .show(ui, |ui| {
                ui.label(RichText::new("Tujuan layar").strong().color(p.text));
                self.audience.show(ui, p, "Audiens");
                if let Some(stage) = &self.stage {
                    stage.show(ui, p, "Panggung");
                }
                ui.label(
                    RichText::new("Pemeriksaan ini tidak membuka layar atau mengubah Live. Pastikan posisi layar fisik sebelum ibadah.")
                        .small()
                        .color(p.muted),
                );
            });
        ui.add_space(6.0);
    }
}

impl ScreenRoute {
    fn show(&self, ui: &mut Ui, p: &theme::Palette, label: &str) {
        let (detail, color) = match self {
            Self::Unknown => ("Layar belum bisa dideteksi. Periksa pengaturan layar Windows.", p.warning),
            Self::SingleDisplay => ("Windows mendeteksi satu layar. Sambungkan proyektor dan pilih Perluas (Extend) jika butuh layar terpisah.", p.warning),
            Self::Missing => ("Tujuan saat ini tidak terdeteksi. Periksa sambungan dan pengaturan monitor.", p.warning),
            Self::DiffersFromSetting => ("Tujuan saat ini berbeda dari monitor di pengaturan. Pastikan tujuan sebelum tayang.", p.warning),
            Self::Primary => ("Tujuan saat ini adalah layar utama. Pastikan itu memang layar audiens.", p.warning),
            Self::SharesAudience => ("Tujuannya sama dengan layar audiens. Jangan gunakan layar ini untuk catatan panggung.", p.warning),
            Self::Detected(name) => (name.as_str(), p.text),
        };
        ui.label(
            RichText::new(format!("{label}: {detail}"))
                .small()
                .color(color),
        );
    }
}

fn check_screens(
    fresh: &[MonitorInfo],
    actual_audience: Option<&str>,
    actual_stage: Option<&str>,
    configured_audience: Option<&str>,
    configured_stage: Option<&str>,
    stage_open: bool,
) -> ScreenCheck {
    let find = |key: Option<&str>| fresh.iter().find(|m| Some(m.key.as_str()) == key);
    let audience = match find(actual_audience) {
        _ if fresh.is_empty() => ScreenRoute::Unknown,
        _ if fresh.len() == 1 => ScreenRoute::SingleDisplay,
        None => ScreenRoute::Missing,
        Some(_) if configured_audience.is_some() && configured_audience != actual_audience => {
            ScreenRoute::DiffersFromSetting
        }
        Some(m) if m.is_primary => ScreenRoute::Primary,
        Some(m) => ScreenRoute::Detected(m.name.clone()),
    };
    let stage = (stage_open || configured_stage.is_some()).then(|| match find(actual_stage) {
        _ if fresh.is_empty() => ScreenRoute::Unknown,
        None => ScreenRoute::Missing,
        Some(_) if actual_stage == actual_audience => ScreenRoute::SharesAudience,
        Some(_) if configured_stage.is_some() && configured_stage != actual_stage => {
            ScreenRoute::DiffersFromSetting
        }
        Some(m) => ScreenRoute::Detected(m.name.clone()),
    });
    ScreenCheck { audience, stage }
}

#[cfg(test)]
mod screen_checks {
    use super::*;

    fn monitor(key: &str, is_primary: bool) -> MonitorInfo {
        MonitorInfo {
            key: key.to_owned(),
            name: key.to_owned(),
            width: 1280,
            height: 720,
            x: 0,
            y: 0,
            scale_factor: 1.0,
            is_primary,
        }
    }

    #[test]
    fn audience_route_uses_current_detection_and_does_not_guess_a_replacement() {
        use ScreenRoute::*;
        let fresh = [monitor("A", true), monitor("B", false), monitor("C", false)];
        let (a, b, c) = (Some("A"), Some("B"), Some("C"));
        assert_eq!(check_screens(&[], b, c, b, c, false).audience, Unknown);
        assert_eq!(
            check_screens(&fresh[..1], a, a, None, None, false).audience,
            SingleDisplay
        );
        assert_eq!(
            check_screens(&fresh[..2], c, a, c, a, false).audience,
            Missing
        );
        assert_eq!(
            check_screens(&fresh, b, c, c, c, false).audience,
            DiffersFromSetting
        );
        assert_eq!(check_screens(&fresh, a, c, a, c, true).audience, Primary);
        assert_eq!(
            check_screens(&fresh, b, c, b, c, true).audience,
            Detected("B".into())
        );
    }

    #[test]
    fn stage_warning_is_independent_of_audience_status() {
        use ScreenRoute::*;
        let fresh = [monitor("A", true), monitor("B", false), monitor("C", false)];
        let (a, b, c) = (Some("A"), Some("B"), Some("C"));
        assert_eq!(
            check_screens(&fresh, b, b, b, b, false).stage,
            Some(SharesAudience)
        );
        assert_eq!(
            check_screens(&fresh, b, b, None, None, true).stage,
            Some(SharesAudience)
        );
        assert_eq!(
            check_screens(&fresh[..2], b, c, None, None, true).stage,
            Some(Missing)
        );
        assert_eq!(
            check_screens(&fresh, b, a, b, c, true).stage,
            Some(DiffersFromSetting)
        );
        assert_eq!(
            check_screens(&fresh, b, c, b, c, true).stage,
            Some(Detected("C".into()))
        );
        assert_eq!(
            check_screens(&fresh[..2], b, a, None, None, false).stage,
            None
        );
        assert_eq!(
            check_screens(&[], b, a, None, None, true).stage,
            Some(Unknown)
        );
    }
}

fn check_dialog(
    app: &mut NativeApp,
    ctx: &egui::Context,
    report: &mut worship_core::models::ScheduleCheckReport,
    screens: &ScreenCheck,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    let mut locate: Option<String> = None;
    egui::Modal::new(egui::Id::unique("schedule-check-modal"))
        .frame(modal_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(620.0);
            ui.horizontal(|ui| {
                ui.heading("Periksa Jadwal");
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Tutup").clicked() {
                        close = true;
                    }
                });
            });
            ui.label(
                RichText::new(format!(
                    "{} item • {} error • {} peringatan • {} info",
                    report.item_count, report.error_count, report.warning_count, report.info_count
                ))
                .small()
                .color(p.muted),
            );
            screens.show(ui, &p);
            let has_missing = report
                .issues
                .iter()
                .any(|issue| issue.path.is_some() && issue.item_id.is_some());
            if has_missing {
                ui.horizontal(|ui| {
                    if ui
                        .button("Relink massal dari folder…")
                        .on_hover_text(
                            "Cocokkan isi dan jenis berkas. Untuk aset lama tanpa hash, gunakan satu berkas dengan nama dan jenis yang sama.",
                        )
                        .clicked()
                    {
                        if let Some(folder) = platform::pick_folder("Folder sumber media") {
                            if let Some(id) = app.schedule_id() {
                                app.request(AppAction::BulkRelink {
                                    schedule_id: id,
                                    folder: folder.display().to_string(),
                                });
                            }
                            close = true;
                        }
                    }
                    ui.label(
                        RichText::new("Atau gunakan Relink… per item.")
                            .small()
                            .color(p.faint),
                    );
                });
            }
            ui.add_space(6.0);
            if report.issues.is_empty() {
                ui.label(
                    RichText::new("Jadwal konsisten. Tidak ada masalah yang ditemukan.")
                        .color(p.ok),
                );
            } else {
                ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
                    for issue in &report.issues {
                        let color = match issue.severity.as_str() {
                            "error" => p.danger,
                            "warning" => p.warning,
                            _ => p.blue,
                        };
                        Frame::NONE
                            .fill(p.panel_alt)
                            .stroke(Stroke::new(1.0, p.border_soft))
                            .corner_radius(4.0)
                            .inner_margin(Margin::symmetric(9, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(issue.severity.to_uppercase())
                                            .small()
                                            .strong()
                                            .color(color),
                                    );
                                    if let Some(position) = issue.item_position {
                                        ui.label(
                                            RichText::new(format!("#{}", position + 1))
                                                .small()
                                                .color(p.faint),
                                        );
                                    }
                                    if let Some(title) = &issue.item_title {
                                        ui.label(RichText::new(title).small().color(p.text));
                                    }
                                    ui.with_layout(
                                        egui::Layout::right_to_left(Align::Center),
                                        |ui| {
                                            if let Some(id) = &issue.item_id {
                                                if issue.path.is_some()
                                                    && ui.button("Relink…").clicked()
                                                {
                                                    if let Some(path) = platform::pick_file(
                                                        "Relink aset jadwal",
                                                        "Media",
                                                        &[
                                                            "png", "jpg", "jpeg", "webp", "bmp",
                                                            "mp4", "m4v", "mov", "mp3", "wav",
                                                            "m4a", "aac",
                                                        ],
                                                    ) {
                                                        if let Some(target) = &issue.path {
                                                            app.request(AppAction::RelinkItem {
                                                                item_id: id.clone(),
                                                                target: target.clone(),
                                                                new_path: path
                                                                    .display()
                                                                    .to_string(),
                                                            });
                                                            close = true;
                                                        }
                                                    }
                                                }
                                                if ui.button("Buka item").clicked() {
                                                    locate = Some(id.clone());
                                                }
                                            }
                                        },
                                    );
                                });
                                ui.label(RichText::new(&issue.message).size(11.5).color(p.text));
                                if let Some(path) = &issue.path {
                                    ui.label(
                                        RichText::new(path).small().monospace().color(p.faint),
                                    );
                                }
                            });
                        ui.add_space(3.0);
                    }
                });
            }
        });
    if let Some(id) = locate {
        app.request(AppAction::LocateItem(id));
        close = true;
    }
    close
}

struct GuideTopic {
    title: &'static str,
    body: &'static str,
    quick: bool,
    searchable: String,
}

impl GuideTopic {
    fn matches(&self, query: &str) -> bool {
        query
            .split_whitespace()
            .all(|word| self.searchable.contains(&word.to_lowercase()))
    }
}

fn guide_topics() -> &'static [GuideTopic] {
    static TOPICS: std::sync::LazyLock<Vec<GuideTopic>> = std::sync::LazyLock::new(|| {
        let mut topics = Vec::new();
        for (quick, document) in [
            (false, include_str!("../../docs/PANDUAN.md")),
            (true, include_str!("../../docs/CEPAT.md")),
        ] {
            for section in document.split("\n## ").skip(1) {
                if let Some((title, body)) = section.split_once('\n') {
                    topics.push(GuideTopic {
                        title: title.trim(),
                        body: body.trim(),
                        quick,
                        searchable: section.to_lowercase(),
                    });
                }
            }
        }
        topics
    });
    &TOPICS
}

fn guide_dialog(
    app: &NativeApp,
    ctx: &egui::Context,
    query: &mut String,
    selected: &mut usize,
) -> bool {
    let mut open = true;
    let p = app.theme.operator;
    egui::Window::new("Panduan")
        .open(&mut open)
        .default_size([790.0, 500.0])
        .min_size([350.0, 210.0])
        .resizable(true)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            let search = ui.add(
                TextEdit::singleline(query)
                    .hint_text("Cari topik atau langkah…")
                    .desired_width(f32::INFINITY),
            );
            let topics = guide_topics();
            let matches: Vec<_> = topics
                .iter()
                .enumerate()
                .filter(|(_, topic)| topic.matches(query))
                .collect();
            ui.separator();
            let Some(&(first, _)) = matches.first() else {
                ui.label("Topik tidak ditemukan.");
                return;
            };
            if search.changed() || !matches.iter().any(|(index, _)| index == selected) {
                *selected = first;
            }
            let height = ui.available_height().max(110.0);
            let sidebar = (ui.available_width() * 0.31).clamp(120.0, 235.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    egui::vec2(sidebar, height),
                    egui::Layout::top_down_justified(Align::Min),
                    |ui| {
                        let mut nav = ScrollArea::vertical()
                            .id_salt("guide-index")
                            .max_height(height)
                            .auto_shrink([false, false]);
                        if search.changed() {
                            nav = nav.vertical_scroll_offset(0.0);
                        }
                        nav.show(ui, |ui| {
                            let mut group = None;
                            for (index, topic) in matches {
                                if group != Some(topic.quick) {
                                    group = Some(topic.quick);
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(if topic.quick {
                                            "LEMBAR CEPAT"
                                        } else {
                                            "PANDUAN"
                                        })
                                        .small()
                                        .strong()
                                        .color(p.accent),
                                    );
                                }
                                ui.selectable_value(selected, index, topic.title);
                            }
                        });
                    },
                );
                ui.separator();
                let topic = &topics[*selected];
                ui.vertical(|ui| {
                    ScrollArea::vertical()
                        .id_salt(("guide-steps", *selected))
                        .max_height(height)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.heading(topic.title);
                            ui.add_space(6.0);
                            for line in topic.body.lines() {
                                if line.trim().is_empty() {
                                    ui.add_space(7.0);
                                } else {
                                    ui.add(
                                        egui::Label::new(RichText::new(line).size(14.0))
                                            .wrap()
                                            .selectable(true),
                                    );
                                }
                            }
                        });
                });
            });
        });
    !open
}

#[test]
fn guide_search_finds_operator_steps_in_both_offline_documents() {
    let topics = guide_topics();
    assert_eq!(topics[0].title, "Mulai di sini");
    assert!(topics
        .iter()
        .any(|t| t.matches("proyektor SEBELUM") && t.quick));
    assert!(topics.iter().any(|t| t.matches("go live") && !t.quick));
    assert!(topics
        .iter()
        .all(|t| !t.body.is_empty() && !t.body.contains("## ")));
    assert!(topics.iter().all(|t| !t.matches("qwertyzzz")));
}

fn about_dialog(app: &mut NativeApp, ctx: &egui::Context) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("about-modal"))
        .frame(modal_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(440.0);
            ui.vertical_centered(|ui| {
                ui.heading("Anggur Baru Worship Deck");
                ui.label(
                    RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                        .small()
                        .color(p.muted),
                );
            });
            ui.add_space(10.0);
            ui.label("Aplikasi presentasi ibadah yang bekerja tanpa internet.");
            ui.add_space(8.0);
            egui::Grid::new("about-grid")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Data").small().color(p.muted));
                    ui.label(
                        RichText::new(
                            app.data_paths
                                .as_ref()
                                .map(|p| p.root.display().to_string())
                                .unwrap_or_default(),
                        )
                        .small(),
                    );
                    ui.end_row();
                });
            ui.add_space(12.0);
            if ui.button("Tutup").clicked() {
                close = true;
            }
        });
    close
}

fn shortcuts_dialog(app: &mut NativeApp, ctx: &egui::Context) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    let rows = [
        ("N / ↓ / Space", "Slide Live berikutnya"),
        ("P / ↑ / Backspace", "Slide Live sebelumnya"),
        ("Home / End", "Slide pertama / terakhir"),
        ("PageDown / PageUp", "Item Live berikutnya / sebelumnya"),
        (
            "V / C / B / T / I / E / R",
            "Lompat ke Verse/Chorus/Bridge/Tag/Intro/Ending/Pre-Chorus",
        ),
        ("F5", "Go Live dari Preview"),
        ("F6", "Hentikan Live"),
        ("Ctrl+S", "Simpan jadwal"),
        ("Alt+↑ / Alt+↓", "Naikkan / turunkan item jadwal terpilih"),
        ("Ctrl+B", "Blackout on/off"),
        ("Ctrl+Shift+C", "Clear text on/off"),
        ("Ctrl+L", "Logo on/off"),
        ("F7", "Tampilkan/sembunyikan output audiens"),
        ("F8", "Tampilkan/sembunyikan monitor panggung"),
        ("Esc", "Tutup dialog aktif atau monitor panggung"),
    ];
    egui::Modal::new(egui::Id::unique("shortcuts-modal"))
        .frame(modal_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(520.0);
            ui.horizontal(|ui| {
                ui.heading("Pintasan Papan Tuts");
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Tutup").clicked() {
                        close = true;
                    }
                });
            });
            ui.add_space(8.0);
            egui::ScrollArea::vertical()
                .id_salt("shortcuts-scroll")
                .max_height((ui.available_height() - 56.0).max(160.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    egui::Grid::new("shortcuts-grid")
                        .num_columns(2)
                        .spacing([18.0, 7.0])
                        .show(ui, |ui| {
                            for (keys, action) in rows {
                                ui.label(RichText::new(keys).monospace().strong().color(p.accent));
                                ui.label(action);
                                ui.end_row();
                            }
                        });
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(
                            "Pintasan nonaktif saat fokus berada di kolom teks atau dialog terbuka.",
                        )
                        .small()
                        .color(p.muted),
                    );
                });
        });
    close
}
