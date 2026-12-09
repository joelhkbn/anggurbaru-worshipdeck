use crate::app::{
    AppAction, Dialog, NativeApp, NewScheduleForm, SettingsDraft, SongEditorForm, ToastKind,
};
use crate::platform;
use crate::theme::{self, parse_color};
use eframe::egui::{
    self, Align, Button, Color32, ComboBox, Frame, Margin, RichText, ScrollArea, Stroke, TextEdit,
    Ui,
};
use worship_core::models::{TextAlign, TextStyle, TextVAlign, FONT_FAMILIES};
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
        Dialog::Check(report) => {
            close = check_dialog(app, ctx, report);
        }
        Dialog::About => {
            close = about_dialog(app, ctx);
        }
        Dialog::Shortcuts => {
            close = shortcuts_dialog(app, ctx);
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
    let p = app.theme.palette;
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
            ui.label(
                RichText::new("Pilih jadwal untuk dibuka. Jadwal tersimpan lokal di pustaka.")
                    .small()
                    .color(p.muted),
            );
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
    let p = app.theme.palette;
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
                        Button::new(RichText::new("Buat Jadwal").strong().color(Color32::BLACK))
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
    let p = app.theme.palette;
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
                    Button::new(RichText::new("Simpan").strong().color(Color32::BLACK))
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
    let p = app.theme.palette;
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

fn settings_dialog(app: &mut NativeApp, ctx: &egui::Context, draft: &mut SettingsDraft) -> bool {
    let mut close = false;
    let p = app.theme.palette;
    let mut open = true;
    egui::Window::new("Pengaturan Worship Deck")
        .open(&mut open)
        .default_size([660.0, 700.0])
        .min_width(560.0)
        .resizable(true)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                close = true;
            }
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(560.0)
                .show(ui, |ui| {
                    ui.label(RichText::new("TAMPILAN").small().strong().color(p.accent));
                    egui::Grid::new("display-settings")
                        .num_columns(3)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label("Tema");
                            ComboBox::from_id_salt("theme")
                                .selected_text(match draft.settings.theme.as_str() {
                                    "light" => "Terang",
                                    _ => "Gelap",
                                })
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut draft.settings.theme,
                                        "dark".into(),
                                        "Gelap",
                                    );
                                    ui.selectable_value(
                                        &mut draft.settings.theme,
                                        "light".into(),
                                        "Terang",
                                    );
                                });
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
                            ui.label("Label bagian");
                            ui.checkbox(
                                &mut draft.settings.show_slide_labels,
                                "Tampilkan Verse/Chorus",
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
                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(RichText::new("OUTPUT").small().strong().color(p.accent));
                    egui::Grid::new("output-settings")
                        .num_columns(3)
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
                                egui::Slider::new(
                                    &mut draft.settings.transition.duration_ms,
                                    0..=5000,
                                )
                                .suffix(" ms"),
                            );
                            ui.end_row();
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
                            ui.label("Safe margin");
                            ui.add(
                                egui::Slider::new(&mut draft.settings.safe_margin_pct, 0.0..=15.0)
                                    .suffix(" %"),
                            );
                            ui.end_row();
                            ui.label("Volume utama");
                            ui.add(
                                egui::Slider::new(&mut draft.settings.master_volume, 0.0..=1.0)
                                    .show_value(true),
                            );
                            ui.end_row();
                            ui.label("Logo kustom");
                            ui.horizontal(|ui| {
                                ui.add(
                                    TextEdit::singleline(&mut draft.logo_path)
                                        .desired_width(260.0)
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
                    ui.separator();
                    ui.label(
                        RichText::new("PANGGUNG / FOLDBACK")
                            .small()
                            .strong()
                            .color(p.accent),
                    );
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut draft.settings.stage_show_notes, "Tampilkan catatan");
                        ui.checkbox(&mut draft.settings.stage_clock_24h, "Jam 24 jam");
                    });
                    ui.add_space(10.0);
                    ui.separator();
                    ui.collapsing(RichText::new("Tipografi lagu").color(p.text), |ui| {
                        style_editor(ui, &mut draft.settings.song_style, &p);
                    });
                    ui.collapsing(RichText::new("Tipografi ayat").color(p.text), |ui| {
                        style_editor(ui, &mut draft.settings.scripture_style, &p);
                    });
                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(RichText::new("CADANGAN").small().strong().color(p.accent));
                    ui.horizontal(|ui| {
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
                });
            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add(
                        Button::new(RichText::new("Simpan").strong().color(Color32::BLACK))
                            .fill(p.accent),
                    )
                    .clicked()
                {
                    draft.settings.logo_path =
                        Some(draft.logo_path.trim().to_string()).filter(|value| !value.is_empty());
                    match draft.settings.validate() {
                        Ok(()) => {
                            app.request(AppAction::SaveSettings(Box::new(draft.settings.clone())));
                            close = true;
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

fn check_dialog(
    app: &mut NativeApp,
    ctx: &egui::Context,
    report: &mut worship_core::models::ScheduleCheckReport,
) -> bool {
    let mut close = false;
    let p = app.theme.palette;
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

fn about_dialog(app: &mut NativeApp, ctx: &egui::Context) -> bool {
    let mut close = false;
    let p = app.theme.palette;
    egui::Modal::new(egui::Id::unique("about-modal"))
        .frame(modal_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(440.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("✦").size(36.0).color(p.accent));
                ui.heading("Anggur Baru Worship Deck");
                ui.label(
                    RichText::new("Native edition 2.0 • Rust + Media Foundation")
                        .small()
                        .color(p.muted),
                );
            });
            ui.add_space(10.0);
            ui.label(
                "Aplikasi presentasi ibadah native untuk operator tunggal. Schedule, Preview, dan Live dipisahkan; output audiens dan panggung berjalan di jendela native terpisah.",
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Offline sepenuhnya: tidak ada cloud, telemetry, atau API key. Konten lagu/Alkitab/media sepenuhnya milik pengguna.",
                )
                .small()
                .color(p.muted),
            );
            ui.add_space(8.0);
            egui::Grid::new("about-grid")
                .num_columns(2)
                .spacing([12.0, 4.0])
                .show(ui, |ui| {
                    ui.label(RichText::new("Versi").small().color(p.muted));
                    ui.label(RichText::new(env!("CARGO_PKG_VERSION")).small());
                    ui.end_row();
                    ui.label(RichText::new("Core").small().color(p.muted));
                    ui.label(RichText::new("worship_core 2.0").small());
                    ui.end_row();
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
    let p = app.theme.palette;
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
