use crate::app::{
    AppAction, Dialog, EasyWorshipBibleImportForm, EasyWorshipImportForm,
    EasyWorshipScheduleImportForm, LiveBrowserTab, NativeApp, NewScheduleForm, ResourceTab,
    SettingsDraft,
};
use crate::hints::{DisabledHint, NEED_ITEM, NEED_LIVE, NEED_SCHEDULE};
use crate::platform;
use crate::render::{self, OutputPaint};
use crate::theme;
use eframe::egui::{
    self, Align, Align2, Button, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin,
    Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use worship_core::models::{BibleVersionSummary, ScheduleItem, ScriptureResult};
use worship_core::presentation::is_resource_preview_id;
use worship_core::presentation::OutputMode;
use worship_core::scripture::BibleChapterView;

pub fn draw(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    let epoch = app.layout_epoch;
    let locked = app.settings.layout_locked;
    egui::Panel::top("chrome")
        .frame(
            Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(10, 4)),
        )
        .show(ui, |ui| {
            let rect = ui.max_rect().expand2(egui::vec2(10.0, 4.0));
            theme::paint_gradient(
                ui,
                Rect::from_min_size(rect.min, egui::vec2(rect.width(), 82.0)),
                &app.settings,
                0.43,
            );
            draw_chrome(app, ui);
        });
    egui::Panel::bottom("status")
        .exact_size(27.0)
        .frame(
            Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border_soft))
                .inner_margin(Margin::symmetric(10, 2)),
        )
        .show(ui, |ui| {
            theme::paint_gradient(
                ui,
                ui.max_rect().expand2(egui::vec2(10.0, 2.0)),
                &app.settings,
                0.24,
            );
            draw_status(app, ui);
        });
    egui::Panel::left(egui::Id::unique(("workspace-left", epoch)))
        .resizable(!locked)
        .show_separator_line(true)
        .default_size(290.0)
        .min_size(270.0)
        .max_size(420.0)
        .frame(
            Frame::NONE
                .fill(p.bg)
                .stroke(Stroke::new(1.0, p.border_soft)),
        )
        .show(ui, |ui| draw_left(app, ui));
    let live_width = (ui.available_width() * 0.49).clamp(340.0, 560.0);
    egui::Panel::right(egui::Id::unique(("workspace-live-wide", epoch)))
        .resizable(!locked)
        .show_separator_line(true)
        .default_size(live_width)
        .min_size(300.0)
        .max_size((ui.available_width() - 280.0).clamp(340.0, 650.0))
        .frame(
            Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border_soft))
                .inner_margin(Margin::same(10)),
        )
        .show(ui, |ui| {
            theme::paint_gradient(ui, ui.max_rect().expand(9.0), &app.settings, 0.10);
            draw_live(app, ui);
        });
    egui::CentralPanel::default()
        .frame(
            Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border_soft))
                .inner_margin(Margin::same(10)),
        )
        .show(ui, |ui| {
            theme::paint_gradient(ui, ui.max_rect().expand(9.0), &app.settings, 0.12);
            draw_preview(app, ui);
        });
}

fn draw_chrome(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    ui.horizontal(|ui| {
        ui.style_mut().visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        ui.style_mut().visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
        ui.style_mut().visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        ui.menu_button("Berkas", |ui| {
            if ui.button("Jadwal baru…").clicked() {
                app.dialog = Dialog::NewSchedule(NewScheduleForm {
                    title: default_schedule_title(),
                    service_date: default_service_date(),
                    operator: String::new(),
                    notes: String::new(),
                });
                ui.close();
            }
            if ui.button("Buka jadwal…").clicked() {
                app.dirty_schedules = true;
                app.dialog = Dialog::Schedules;
                ui.close();
            }
            if ui
                .add_enabled(
                    app.schedule.is_some(),
                    Button::new("Simpan jadwal (Ctrl+S)"),
                )
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.request(AppAction::SaveSchedule);
                ui.close();
            }
            ui.separator();
            if ui.button("Cadangkan pustaka sekarang").clicked() {
                if let Some(service) = app.service_ref() {
                    match service.create_backup_now() {
                        Ok(record) => app.toast(
                            format!("Cadangan dibuat: {}", record.path),
                            crate::app::ToastKind::Success,
                        ),
                        Err(error) => app.error(error),
                    }
                }
                ui.close();
            }
            if ui.button("Ekspor pustaka…").clicked() {
                if let Some(path) = platform::save_file(
                    "Ekspor pustaka",
                    "worship-library.abbackup",
                    "Cadangan Worship Deck",
                    &["abbackup"],
                ) {
                    app.request(AppAction::ExportLibrary(path.display().to_string()));
                }
                ui.close();
            }
            if ui.button("Impor / pulihkan pustaka…").clicked() {
                if let Some(path) =
                    platform::pick_file("Pulihkan pustaka", "Cadangan Worship Deck", &["abbackup"])
                {
                    app.dialog = Dialog::ConfirmLibraryRestore {
                        path: path.display().to_string(),
                    };
                }
                ui.close();
            }
            if ui.button("Ekspor proyek jadwal…").clicked() {
                if let Some(id) = app.schedule_id() {
                    if let Some(path) = platform::save_file(
                        "Ekspor proyek jadwal",
                        "ibadah.abw",
                        "Proyek Worship Deck",
                        &["abw"],
                    ) {
                        app.request(AppAction::ExportProject {
                            schedule_id: id,
                            target_path: path.display().to_string(),
                        });
                    }
                } else {
                    app.error("Buka jadwal sebelum mengekspor proyek.");
                }
                ui.close();
            }
            if ui.button("Impor proyek jadwal…").clicked() {
                if let Some(path) =
                    platform::pick_file("Impor proyek jadwal", "Proyek Worship Deck", &["abw"])
                {
                    app.request(AppAction::ImportProject(path.display().to_string()));
                }
                ui.close();
            }
            if ui
                .add_enabled(
                    app.schedule.is_some(),
                    Button::new("Cetak rundown jadwal (HTML)…"),
                )
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                if let (Some(id), Some(path)) = (
                    app.schedule_id(),
                    platform::save_file(
                        "Cetak rundown jadwal",
                        "rundown-ibahan.html",
                        "Dokumen HTML",
                        &["html"],
                    ),
                ) {
                    app.request(AppAction::ExportScheduleRundown {
                        schedule_id: id,
                        target_path: path.display().to_string(),
                        format: "html".to_string(),
                    });
                }
                ui.close();
            }
            if ui
                .add_enabled(
                    app.schedule.is_some(),
                    Button::new("Ekspor rundown jadwal (CSV)…"),
                )
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                if let (Some(id), Some(path)) = (
                    app.schedule_id(),
                    platform::save_file(
                        "Ekspor rundown jadwal",
                        "rundown-ibahan.csv",
                        "Berkas CSV",
                        &["csv"],
                    ),
                ) {
                    app.request(AppAction::ExportScheduleRundown {
                        schedule_id: id,
                        target_path: path.display().to_string(),
                        format: "csv".to_string(),
                    });
                }
                ui.close();
            }
            ui.separator();
            if ui.button("Buka folder data").clicked() {
                app.request(AppAction::OpenDataFolder);
                ui.close();
            }
            ui.separator();
            if ui.button("Keluar").clicked() {
                app.request(AppAction::Quit);
                ui.close();
            }
        });
        ui.menu_button("Jadwal", |ui| {
            let has_schedule = app.schedule.is_some();
            if ui
                .add_enabled(has_schedule, Button::new("Info jadwal…"))
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.open_schedule_info();
                ui.close();
            }
            if ui
                .add_enabled(has_schedule, Button::new("Hapus jadwal…"))
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                if let Some(schedule) = app.schedule.clone() {
                    app.open_delete_schedule_confirm(schedule.id, schedule.title);
                }
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(has_schedule, Button::new("Tambah lagu dari pustaka"))
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.resource_tab = ResourceTab::Songs;
                ui.close();
            }
            if ui
                .add_enabled(has_schedule, Button::new("Tambah ayat"))
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.resource_tab = ResourceTab::Scriptures;
                ui.close();
            }
            if ui
                .add_enabled(has_schedule, Button::new("Tambah media"))
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.resource_tab = ResourceTab::Media;
                ui.close();
            }
            if ui
                .add_enabled(has_schedule, Button::new("Tambah blank"))
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.request(AppAction::AddBlank);
                ui.close();
            }
            if ui
                .add_enabled(has_schedule, Button::new("Tambah logo"))
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.request(AppAction::AddLogo);
                ui.close();
            }
            ui.separator();
            let has_item = app.selected_item_id.is_some();
            if ui
                .add_enabled(has_item, Button::new("Catatan, latar & audio item…"))
                .disabled_hint(NEED_ITEM)
                .clicked()
            {
                app.open_item_settings();
                ui.close();
            }
            if ui
                .add_enabled(has_item, Button::new("Reset latar item ke otomatis"))
                .disabled_hint(NEED_ITEM)
                .clicked()
            {
                if let Some(id) = app.selected_item_id.clone() {
                    app.request(AppAction::ResetItemBackground(id));
                }
                ui.close();
            }
            if ui
                .add_enabled(has_item, Button::new("Simpan item ke pustaka lagu"))
                .disabled_hint(NEED_ITEM)
                .clicked()
            {
                if let Some(id) = app.selected_item_id.clone() {
                    app.request(AppAction::SaveItemToLibrary(id));
                }
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(has_schedule, Button::new("Periksa jadwal…"))
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.request(AppAction::CheckSchedule);
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(has_schedule, Button::new("Pilih semua item"))
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                let ids: Vec<String> = app
                    .schedule
                    .as_ref()
                    .map(|schedule| schedule.items.iter().map(|item| item.id.clone()).collect())
                    .unwrap_or_default();
                app.schedule_anchor = ids.first().cloned();
                app.selected_item_id = ids.first().cloned();
                app.schedule_selection = ids;
                ui.close();
            }
            if app.schedule_selection.len() > 1 {
                let count = app.schedule_selection.len();
                if ui.button(format!("Hapus {count} item terpilih…")).clicked() {
                    app.dialog = Dialog::ConfirmItemsDelete {
                        ids: app.schedule_selection.clone(),
                        count,
                    };
                    ui.close();
                }
            }
            ui.label(
                RichText::new("Ctrl/Shift+klik untuk memilih beberapa item jadwal.")
                    .small()
                    .color(p.faint),
            );
            ui.separator();
            if ui.button("Impor jadwal EasyWorship (.ews)…").clicked() {
                app.dialog =
                    Dialog::EasyWorshipScheduleImport(EasyWorshipScheduleImportForm::new());
                ui.close();
            }
        });
        ui.menu_button("Lagu", |ui| {
            if ui.button("Lagu baru…").clicked() {
                app.open_song_editor(None);
                ui.close();
            }
            if ui.button("Impor lagu EasyWorship 2009…").clicked() {
                app.dialog = Dialog::EasyWorshipImport(EasyWorshipImportForm::new());
                ui.close();
            }
            let has_song = app.selected_song_id.is_some();
            if ui.button("Impor lagu dari berkas JSON…").clicked() {
                if let Some(path) = platform::pick_file("Impor lagu", "Bundel lagu JSON", &["json"])
                {
                    app.request(AppAction::ImportSongsJson {
                        source_path: path.display().to_string(),
                        duplicate_policy: "skip".to_string(),
                    });
                }
                ui.close();
            }
            if ui
                .add_enabled(has_song, Button::new("Ekspor lagu terpilih (JSON)…"))
                .disabled_hint("Pilih lagu dulu.")
                .clicked()
            {
                if let (Some(id), Some(path)) = (
                    app.selected_song_id.clone(),
                    platform::save_file("Ekspor lagu", "lagu.json", "Bundel lagu JSON", &["json"]),
                ) {
                    app.request(AppAction::ExportSongsJson {
                        target_path: path.display().to_string(),
                        song_ids: vec![id],
                    });
                }
                ui.close();
            }
            if ui
                .add_enabled(has_song, Button::new("Edit lagu terpilih…"))
                .disabled_hint("Pilih lagu dulu.")
                .clicked()
            {
                let id = app.selected_song_id.clone();
                app.open_song_editor(id);
                ui.close();
            }
            let selected_favorite = app
                .selected_song()
                .map(|song| song.favorite)
                .unwrap_or(false);
            if ui
                .add_enabled(
                    has_song,
                    Button::new(if selected_favorite {
                        "Hapus dari favorit"
                    } else {
                        "Tandai favorit"
                    }),
                )
                .disabled_hint("Pilih lagu dulu.")
                .clicked()
            {
                app.set_selected_song_favorite(!selected_favorite);
                ui.close();
            }
            if ui
                .add_enabled(has_song, Button::new("Hapus lagu…"))
                .disabled_hint("Pilih lagu dulu.")
                .clicked()
            {
                if let Some(id) = app.selected_song_id.clone() {
                    app.open_delete_song_confirm(id);
                }
                ui.close();
            }
            ui.separator();
            if ui.button("Tambah lagu terpilih ke jadwal").clicked() {
                if let Some(id) = app.selected_song_id.clone() {
                    app.request(AppAction::AddSong(id));
                } else {
                    app.error("Pilih lagu di katalog terlebih dahulu.");
                }
                ui.close();
            }
            if ui.button("Muat ulang pustaka lagu").clicked() {
                app.dirty_songs = true;
                ui.close();
            }
        });
        ui.menu_button("Alkitab", |ui| {
            if ui.button("Impor teks Alkitab JSON…").clicked() {
                import_bible_file(app);
                ui.close();
            }
            if ui.button("Impor Alkitab EasyWorship (.ewb)…").clicked() {
                app.dialog = Dialog::EasyWorshipBibleImport(EasyWorshipBibleImportForm::new());
                ui.close();
            }
            ui.separator();
            if platform::bundled_bible_path("AYT").is_some()
                && ui.button("Impor AYT — Alkitab Yang Terbuka…").clicked()
            {
                import_bundled_bible(app, "AYT");
                ui.close();
            }
            if platform::bundled_bible_path("WEB").is_some()
                && ui.button("Impor WEB — World English Bible…").clicked()
            {
                import_bundled_bible(app, "WEB");
                ui.close();
            }
            ui.separator();
            if ui.button("Atribusi Alkitab…").clicked() {
                app.dialog = Dialog::BibleAttribution;
                ui.close();
            }
            if ui.button("Buka pencarian Alkitab").clicked() {
                app.resource_tab = ResourceTab::Scriptures;
                ui.close();
            }
        });
        ui.menu_button("Media", |ui| {
            if ui.button("Impor media…").clicked() {
                app.request(AppAction::ImportMedia);
                ui.close();
            }
            if ui.button("Buka katalog media").clicked() {
                app.resource_tab = ResourceTab::Media;
                ui.close();
            }
        });
        ui.menu_button("Live", |ui| {
            let live = app.control.as_ref().and_then(|c| c.live.as_ref());
            let has_live = live.is_some();
            let can_advance = live.is_some_and(|v| v.slide_index + 1 < v.slide_count);
            let can_return = live.is_some_and(|v| v.slide_index > 0);
            let can_go_live = app.control.as_ref().is_some_and(|c| c.can_go_live);
            if ui
                .add_enabled(can_go_live, Button::new("Go Live"))
                .disabled_hint("Belum ada item siap di Preview.")
                .clicked()
            {
                app.request(AppAction::GoLive);
                ui.close();
            }
            if ui
                .add_enabled(has_live, Button::new("Hentikan Live"))
                .disabled_hint(NEED_LIVE)
                .clicked()
            {
                app.request(AppAction::StopLive);
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(can_advance, Button::new("Slide berikutnya"))
                .disabled_hint("Tidak ada slide berikutnya di Live.")
                .clicked()
            {
                app.request(AppAction::NextSlide);
                ui.close();
            }
            if ui
                .add_enabled(can_return, Button::new("Slide sebelumnya"))
                .disabled_hint("Tidak ada slide sebelumnya di Live.")
                .clicked()
            {
                app.request(AppAction::PreviousSlide);
                ui.close();
            }
            ui.separator();
            if ui
                .add_enabled(has_live, Button::new("Black"))
                .disabled_hint(NEED_LIVE)
                .clicked()
            {
                app.request(AppAction::SetMode(OutputMode::Black));
                ui.close();
            }
            if ui
                .add_enabled(has_live, Button::new("Clear"))
                .disabled_hint(NEED_LIVE)
                .clicked()
            {
                app.request(AppAction::SetMode(OutputMode::ClearText));
                ui.close();
            }
            if ui
                .add_enabled(has_live, Button::new("Logo"))
                .disabled_hint(NEED_LIVE)
                .clicked()
            {
                app.request(AppAction::SetMode(OutputMode::Logo));
                ui.close();
            }
            ui.separator();
            if ui.button("Pusat alert…").clicked() {
                app.open_alert_center();
                ui.close();
            }
            ui.separator();
            if ui
                .button(if app.audience_open {
                    "Sembunyikan output audiens"
                } else {
                    "Tampilkan output audiens"
                })
                .clicked()
            {
                app.request_audience(!app.audience_open);
                ui.close();
            }
            if ui
                .button(if app.stage_open {
                    "Sembunyikan monitor panggung"
                } else {
                    "Tampilkan monitor panggung"
                })
                .clicked()
            {
                let open = !app.stage_open;
                app.set_stage_open(open);
                ui.close();
            }
            ui.label(
                RichText::new("Mode layar penuh ada di menu Layar pada panel Live.")
                    .small()
                    .color(p.faint),
            );
        });
        let tools_name = if app.mobile_remote.running() {
            "Alat · Remote aktif"
        } else {
            "Alat"
        };
        ui.menu_button(tools_name, |ui| {
            if ui.button("Remote HP (Mobile Hotspot)").clicked() {
                app.mobile_remote.open = true;
                ui.close();
            }
            if ui.button("Pengaturan…").clicked() {
                open_settings(app);
                ui.close();
            }
            ui.separator();
            let mut locked = app.settings.layout_locked;
            if ui.checkbox(&mut locked, "Kunci tata letak").changed() {
                app.set_layout_locked(locked);
            }
            if ui.button("Atur ulang tata letak").clicked() {
                app.reset_layout();
                ui.close();
            }
            ui.label(
                RichText::new("Seret garis pemisah untuk mengubah ukuran kolom.")
                    .small()
                    .color(p.faint),
            );
            ui.separator();
            if ui.button("Periksa integritas database").clicked() {
                if let Some(service) = app.service_ref() {
                    match service.integrity_issues() {
                        Ok(issues) if issues.is_empty() => {
                            app.toast("Database sehat.", crate::app::ToastKind::Success)
                        }
                        Ok(issues) => app.toast(
                            format!("{} masalah database ditemukan.", issues.len()),
                            crate::app::ToastKind::Error,
                        ),
                        Err(error) => app.error(error),
                    }
                }
                ui.close();
            }
        });
        ui.menu_button("Bantuan", |ui| {
            if ui.button("Panduan").clicked() {
                app.dialog = Dialog::Guide {
                    query: String::new(),
                    selected: 0,
                };
                ui.close();
            }
            if ui.button("Pintasan papan tuts…").clicked() {
                app.dialog = Dialog::Shortcuts;
                ui.close();
            }
            if ui.button("Tentang").clicked() {
                app.dialog = Dialog::About;
                ui.close();
            }
        });
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.spacing_mut().button_padding.x = 7.0;
        if toolbar_button(ui, "Baru", "Jadwal baru", true, "").clicked() {
            app.dialog = Dialog::NewSchedule(NewScheduleForm {
                title: default_schedule_title(),
                service_date: default_service_date(),
                operator: String::new(),
                notes: String::new(),
            });
        }
        if toolbar_button(ui, "Buka", "Buka jadwal", true, "").clicked() {
            app.dirty_schedules = true;
            app.dialog = Dialog::Schedules;
        }
        if toolbar_button(
            ui,
            "Simpan",
            "Simpan jadwal (Ctrl+S)",
            app.schedule.is_some(),
            NEED_SCHEDULE,
        )
        .clicked()
        {
            app.request(AppAction::SaveSchedule);
        }
        ui.separator();
        if toolbar_button(ui, "Alert", "Pusat alert", true, "").clicked() {
            app.open_alert_center();
        }
        ui.separator();
        if toolbar_button(ui, "⚙", "Pengaturan", true, "").clicked() {
            open_settings(app);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let live = app.control.as_ref().and_then(|c| c.live.as_ref()).is_some();
            let mode = app
                .control
                .as_ref()
                .map(|c| c.mode)
                .unwrap_or(OutputMode::Normal);
            if mode_button(ui, "Black", mode == OutputMode::Black, live).clicked() {
                app.request(AppAction::SetMode(if mode == OutputMode::Black {
                    OutputMode::Normal
                } else {
                    OutputMode::Black
                }));
            }
            if mode_button(ui, "Clear", mode == OutputMode::ClearText, live).clicked() {
                app.request(AppAction::SetMode(if mode == OutputMode::ClearText {
                    OutputMode::Normal
                } else {
                    OutputMode::ClearText
                }));
            }
            if mode_button(ui, "Logo", mode == OutputMode::Logo, live).clicked() {
                app.request(AppAction::SetMode(if mode == OutputMode::Logo {
                    OutputMode::Normal
                } else {
                    OutputMode::Logo
                }));
            }
            let can_go_live = app.control.as_ref().is_some_and(|c| c.can_go_live);
            draw_transition_menu(app, ui);
            let (live_label, live_action, live_enabled) = primary_live_control(live, can_go_live);
            // A disabled button must not keep the accent fill, or it still looks
            // clickable while doing nothing.
            let (go_fill, go_text) = if live_enabled {
                (app.theme.operator.accent, app.theme.operator.on_accent)
            } else {
                (app.theme.operator.panel_alt, app.theme.operator.muted)
            };
            if ui
                .add_enabled(
                    live_enabled,
                    Button::new(RichText::new(live_label).strong().color(go_text))
                        .fill(go_fill)
                        .corner_radius(4.0),
                )
                .on_hover_text("Tayangkan item Preview ke Live (F5)")
                .disabled_hint("Belum ada item siap di Preview. Pilih item jadwal atau ayat dulu.")
                .clicked()
            {
                app.request(live_action);
            }
        });
    });
}

fn quick_fade_duration(duration: u32) -> u32 {
    duration.clamp(100, 1500)
}

fn draw_transition_menu(app: &mut NativeApp, ui: &mut Ui) {
    let mut settings = app.settings.clone();
    let transition = &mut settings.transition;
    let mut save = false;
    let label = if transition.kind == "fade" {
        "Transisi: Fade"
    } else {
        "Transisi: Cut"
    };
    ui.menu_button(label, |ui| {
        save |= ui
            .selectable_value(&mut transition.kind, "cut".into(), "Cut")
            .changed();
        if ui
            .selectable_value(&mut transition.kind, "fade".into(), "Fade")
            .changed()
        {
            transition.duration_ms = if transition.duration_ms == 0 {
                350
            } else {
                quick_fade_duration(transition.duration_ms)
            };
            save = true;
        }
        let mut duration = quick_fade_duration(transition.duration_ms);
        ui.horizontal(|ui| {
            ui.label("Cepat");
            let response = ui.add_enabled(
                transition.kind == "fade",
                egui::Slider::new(&mut duration, 100..=1500).suffix(" ms"),
            );
            if response.changed() {
                transition.duration_ms = duration;
                save = true;
            }
            ui.label("Lambat");
        });
    });
    if save {
        app.request(AppAction::SaveTransition(settings.transition));
    }
}

#[cfg(test)]
#[test]
fn quick_fade_speed_stays_in_the_operator_range() {
    assert_eq!(quick_fade_duration(0), 100);
    assert_eq!(quick_fade_duration(450), 450);
    assert_eq!(quick_fade_duration(5000), 1500);
}

fn primary_live_control(_has_live: bool, can_go_live: bool) -> (&'static str, AppAction, bool) {
    ("GO LIVE", AppAction::GoLive, can_go_live)
}

#[cfg(test)]
#[test]
fn go_live_always_uses_preview_even_when_a_show_is_active() {
    let (label, action, enabled) = primary_live_control(true, true);
    assert_eq!(label, "GO LIVE");
    assert!(matches!(action, AppAction::GoLive) && enabled);
    assert!(!primary_live_control(true, false).2);
    let (_, action, enabled) = primary_live_control(false, true);
    assert!(matches!(action, AppAction::GoLive) && enabled);
    assert!(!primary_live_control(false, false).2);
}

fn toolbar_button(
    ui: &mut Ui,
    icon: &str,
    tooltip: &str,
    enabled: bool,
    disabled_reason: &str,
) -> egui::Response {
    ui.add_enabled(
        enabled,
        Button::new(RichText::new(icon).size(if icon.chars().count() == 1 {
            15.0
        } else {
            12.5
        }))
        .min_size(Vec2::new(27.0, 26.0))
        .corner_radius(5.0),
    )
    .on_hover_text(tooltip)
    .disabled_hint(disabled_reason)
}

fn mode_button(ui: &mut Ui, label: &str, active: bool, enabled: bool) -> egui::Response {
    ui.add_enabled(
        enabled,
        Button::new(RichText::new(label).size(12.0)).selected(active),
    )
    .on_hover_text(match label {
        "Black" => "Blackout: layar audiens hitam, media Live dijeda (Ctrl+B)",
        "Clear" => "Sembunyikan teks, latar tetap tampil (Ctrl+Shift+C)",
        "Logo" => "Tampilkan logo, media Live dijeda (Ctrl+L)",
        _ => "",
    })
    .disabled_hint("Belum ada item Live, jadi mode output belum bisa diubah.")
}

fn open_settings(app: &mut NativeApp) {
    app.dialog = Dialog::Settings(Box::new(SettingsDraft {
        settings: app.settings.clone(),
        logo_path: app.settings.logo_path.clone().unwrap_or_default(),
    }));
}

fn draw_left(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    let locked = app.settings.layout_locked;
    let epoch = app.layout_epoch;
    let total = ui.available_height();
    let max_schedule = (total - 230.0).max(220.0);
    ui.vertical(|ui| {
        egui::Panel::top(egui::Id::unique(("schedule-section", epoch)))
            .resizable(!locked)
            .show_separator_line(true)
            .default_size(380.0)
            .min_size(210.0)
            .max_size(max_schedule)
            .frame(
                Frame::NONE
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0, p.border_soft))
                    .inner_margin(Margin::same(8)),
            )
            .show(ui, |ui| {
                theme::paint_gradient(ui, ui.max_rect().expand(7.0), &app.settings, 0.13);
                draw_schedule(app, ui);
            });
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0, p.border_soft))
                    .inner_margin(Margin::same(8)),
            )
            .show(ui, |ui| {
                theme::paint_gradient(ui, ui.max_rect().expand(7.0), &app.settings, 0.10);
                draw_resources(app, ui);
            });
    });
}

fn draw_schedule(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    ui.horizontal(|ui| {
        ui.label(RichText::new("JADWAL").small().strong().color(p.accent));
        if let Some(schedule) = &app.schedule {
            let draft = schedule.is_draft;
            let title_width = (ui.available_width() - if draft { 42.0 } else { 0.0 }).max(32.0);
            let info = ui
                .add_sized(
                    [title_width, 22.0],
                    egui::Label::new(RichText::new(&schedule.title).strong())
                        .truncate()
                        .sense(Sense::click()),
                )
                .on_hover_text(format!("{}\nInfo Jadwal", schedule.title));
            if draft {
                ui.label(RichText::new("Draf").small().color(p.warning));
            }
            if info.clicked() {
                app.open_schedule_info();
            }
        }
    });
    ui.add_space(4.0);
    let Some(schedule) = app.schedule.clone() else {
        return;
    };
    if let Some(primary) = app.selected_item_id.clone() {
        if !app.schedule_selection.contains(&primary) {
            app.schedule_selection = vec![primary.clone()];
            app.schedule_anchor = Some(primary);
        }
    }
    let live_id = app
        .control
        .as_ref()
        .and_then(|c| c.live.as_ref().map(|v| v.item_id.clone()));
    let preview_id = app
        .control
        .as_ref()
        .and_then(|c| c.preview.as_ref().map(|v| v.item_id.clone()));
    let mut clicked_select: Option<String> = None;
    let mut clicked_preview: Option<String> = None;
    let mut clicked_live: Option<String> = None;
    let mut context_action: Option<AppAction> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let width = ui.available_width();
            for (index, item) in schedule.items.iter().enumerate() {
                let multi_active = app.schedule_selection.len() > 1;
                let selected = if multi_active {
                    app.schedule_selection.contains(&item.id)
                } else {
                    app.selected_item_id.as_deref() == Some(item.id.as_str())
                };
                let is_live = live_id.as_deref() == Some(item.id.as_str());
                let is_preview = preview_id.as_deref() == Some(item.id.as_str());
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(width, 41.0), Sense::click());
                if app.schedule_scroll_to.as_deref() == Some(item.id.as_str()) {
                    response.scroll_to_me(Some(Align::Center));
                    app.schedule_scroll_to = None;
                }
                if selected {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(5), p.selection);
                } else if response.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(5), p.panel_alt);
                }
                if is_live {
                    ui.painter().rect_filled(
                        Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
                        2.0,
                        p.live,
                    );
                } else if is_preview {
                    ui.painter().rect_filled(
                        Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
                        2.0,
                        p.blue,
                    );
                }
                let badge = item_badge(item);
                let badge_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 12.0, rect.center().y - 10.0),
                    Vec2::new(24.0, 20.0),
                );
                ui.painter()
                    .rect_filled(badge_rect, CornerRadius::same(4), badge.1);
                ui.painter().text(
                    badge_rect.center(),
                    Align2::CENTER_CENTER,
                    badge.0,
                    FontId::new(9.5, FontFamily::Proportional),
                    Color32::BLACK,
                );
                ui.painter().text(
                    Pos2::new(rect.left() + 44.0, rect.center().y - 2.0),
                    Align2::LEFT_BOTTOM,
                    fit_text(
                        ui,
                        item.snapshot.title(),
                        FontId::new(13.0, FontFamily::Proportional),
                        rect.width() - 100.0,
                    ),
                    FontId::new(13.0, FontFamily::Proportional),
                    p.text,
                );
                let attention = matches!(item.resource_status.as_str(), "error" | "missing");
                let mut subtitle = item_type_label(&item.item_type).to_string();
                if attention {
                    subtitle.push_str(" • perlu perhatian");
                }
                if item.notes.as_deref().is_some_and(|n| !n.trim().is_empty()) {
                    subtitle.push_str(" • catatan");
                }
                ui.painter().text(
                    Pos2::new(rect.left() + 44.0, rect.center().y + 9.0),
                    Align2::LEFT_CENTER,
                    fit_text(
                        ui,
                        &subtitle,
                        FontId::new(10.5, FontFamily::Proportional),
                        rect.width() - 100.0,
                    ),
                    FontId::new(10.5, FontFamily::Proportional),
                    if attention { p.warning } else { p.muted },
                );
                ui.painter().text(
                    Pos2::new(rect.right() - 12.0, rect.center().y),
                    Align2::RIGHT_CENTER,
                    format!("{:02}", index + 1),
                    FontId::new(10.0, FontFamily::Monospace),
                    p.faint,
                );
                if is_live {
                    ui.painter().circle_filled(
                        Pos2::new(rect.right() - 44.0, rect.center().y),
                        4.0,
                        p.live,
                    );
                }
                if response.clicked() {
                    let modifiers = ui.input(|input| input.modifiers);
                    if modifiers.ctrl || modifiers.command {
                        if let Some(position) =
                            app.schedule_selection.iter().position(|id| id == &item.id)
                        {
                            app.schedule_selection.remove(position);
                            if app.selected_item_id.as_deref() == Some(item.id.as_str()) {
                                app.selected_item_id = app.schedule_selection.last().cloned();
                            }
                        } else {
                            app.schedule_selection.push(item.id.clone());
                            app.selected_item_id = Some(item.id.clone());
                        }
                        app.schedule_anchor = Some(item.id.clone());
                    } else if modifiers.shift {
                        let anchor = app
                            .schedule_anchor
                            .clone()
                            .unwrap_or_else(|| item.id.clone());
                        if let Some(anchor_index) =
                            schedule.items.iter().position(|other| other.id == anchor)
                        {
                            let (start, end) = if anchor_index <= index {
                                (anchor_index, index)
                            } else {
                                (index, anchor_index)
                            };
                            app.schedule_selection = schedule.items[start..=end]
                                .iter()
                                .map(|other| other.id.clone())
                                .collect();
                        } else {
                            app.schedule_selection = vec![item.id.clone()];
                        }
                        app.schedule_anchor = Some(anchor);
                        app.selected_item_id = Some(item.id.clone());
                    } else {
                        app.schedule_selection = vec![item.id.clone()];
                        app.schedule_anchor = Some(item.id.clone());
                        app.selected_item_id = Some(item.id.clone());
                        clicked_select = Some(item.id.clone());
                        clicked_preview = Some(item.id.clone());
                    }
                }
                if response.double_clicked() {
                    app.schedule_selection = vec![item.id.clone()];
                    app.schedule_anchor = Some(item.id.clone());
                    app.selected_item_id = Some(item.id.clone());
                    clicked_live = Some(item.id.clone());
                }
                response.context_menu(|ui| {
                    if app.schedule_selection.len() > 1 && app.schedule_selection.contains(&item.id)
                    {
                        let count = app.schedule_selection.len();
                        if ui.button(format!("Hapus {count} item terpilih…")).clicked() {
                            app.dialog = Dialog::ConfirmItemsDelete {
                                ids: app.schedule_selection.clone(),
                                count,
                            };
                            ui.close();
                        }
                        ui.separator();
                    }
                    if ui.button("Pratinjau").clicked() {
                        context_action = Some(AppAction::PreviewItem(item.id.clone()));
                        ui.close();
                    }
                    if ui.button("Go Live item ini").clicked() {
                        context_action = Some(AppAction::GoLiveItem(item.id.clone()));
                        ui.close();
                    }
                    if ui.button("Catatan, latar & audio…").clicked() {
                        app.selected_item_id = Some(item.id.clone());
                        app.open_item_settings();
                        ui.close();
                    }
                    if ui.button("Reset latar otomatis").clicked() {
                        context_action = Some(AppAction::ResetItemBackground(item.id.clone()));
                        ui.close();
                    }
                    if item.item_type == "song" && ui.button("Simpan ke pustaka lagu").clicked() {
                        context_action = Some(AppAction::SaveItemToLibrary(item.id.clone()));
                        ui.close();
                    }
                    if ui.button("Duplikat item").clicked() {
                        context_action = Some(AppAction::DuplicateItem(item.id.clone()));
                        ui.close();
                    }
                    ui.separator();
                    if ui
                        .add_enabled(index > 0, Button::new("Naikkan item (Alt+↑)"))
                        .disabled_hint("Item sudah paling atas.")
                        .clicked()
                    {
                        context_action = Some(AppAction::MoveItem {
                            id: item.id.clone(),
                            delta: -1,
                        });
                        ui.close();
                    }
                    if ui
                        .add_enabled(
                            index + 1 < schedule.items.len(),
                            Button::new("Turunkan item (Alt+↓)"),
                        )
                        .disabled_hint("Item sudah paling bawah.")
                        .clicked()
                    {
                        context_action = Some(AppAction::MoveItem {
                            id: item.id.clone(),
                            delta: 1,
                        });
                        ui.close();
                    }
                    if ui.button("Hapus item…").clicked() {
                        app.open_delete_item_confirm(item.id.clone());
                        ui.close();
                    }
                });
            }
        });
    if let Some(id) = clicked_select {
        app.selected_item_id = Some(id);
    }
    if let Some(id) = clicked_preview {
        app.request(AppAction::PreviewItem(id));
    }
    if let Some(id) = clicked_live {
        app.request(AppAction::GoLiveItem(id));
    }
    if let Some(action) = context_action {
        app.request(action);
    }
}

fn draw_resources(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    let mut requested: Option<ResourceTab> = None;
    ui.horizontal(|ui| {
        let tab_width = ((ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0).floor();
        for (tab, label) in [
            (ResourceTab::Songs, "Lagu"),
            (ResourceTab::Scriptures, "Alkitab"),
            (ResourceTab::Media, "Media"),
        ] {
            let selected = app.resource_tab == tab;
            let response = ui.add_sized(
                [tab_width, 23.0],
                Button::new(RichText::new(label).size(12.0).color(if selected {
                    p.on_accent
                } else {
                    p.muted
                }))
                .fill(if selected { p.accent } else { p.panel_alt })
                .stroke(Stroke::new(1.0, p.border_soft))
                .corner_radius(4.0),
            );
            if response.clicked() {
                requested = Some(tab);
            }
        }
    });
    if let Some(tab) = requested {
        app.resource_tab = tab;
    }
    ui.add_space(4.0);
    match app.resource_tab {
        ResourceTab::Songs => draw_songs(app, ui),
        ResourceTab::Scriptures => draw_scriptures(app, ui),
        ResourceTab::Media => draw_media_grid(app, ui),
    }
}

fn song_row_action(id: &str, clicked: bool) -> Option<AppAction> {
    clicked.then(|| AppAction::PreviewSong(id.to_owned()))
}

#[test]
fn clicking_a_song_row_previews_the_exact_song() {
    assert!(
        matches!(song_row_action("lagu-b", true), Some(AppAction::PreviewSong(id)) if id == "lagu-b")
    );
    assert!(song_row_action("lagu-b", false).is_none());
}

fn draw_songs(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    ui.horizontal(|ui| {
        if ui
            .add(Button::new(RichText::new("+ Baru").size(11.0)).frame(false))
            .clicked()
        {
            app.open_song_editor(None);
        }
        let has_song = app.selected_song_id.is_some();
        if ui
            .add_enabled(
                has_song,
                Button::new(RichText::new("Edit").size(11.0)).frame(false),
            )
            .disabled_hint("Pilih lagu dulu.")
            .clicked()
        {
            let id = app.selected_song_id.clone();
            app.open_song_editor(id);
        }
        let selected_favorite = app
            .selected_song()
            .map(|song| song.favorite)
            .unwrap_or(false);
        if ui
            .add_enabled(
                has_song,
                Button::new(
                    RichText::new(if selected_favorite { "★" } else { "☆" })
                        .size(12.0)
                        .color(if selected_favorite { p.accent } else { p.muted }),
                )
                .frame(false),
            )
            .on_hover_text("Tandai / lepas favorit")
            .disabled_hint("Pilih lagu dulu.")
            .clicked()
        {
            app.set_selected_song_favorite(!selected_favorite);
        }
        if ui
            .add_enabled(
                has_song,
                Button::new(RichText::new("Hapus").size(11.0)).frame(false),
            )
            .disabled_hint("Pilih lagu dulu.")
            .clicked()
        {
            if let Some(id) = app.selected_song_id.clone() {
                app.open_delete_song_confirm(id);
            }
        }
        if ui
            .add_enabled(
                has_song && app.schedule.is_some(),
                Button::new(RichText::new("+ Jadwal").size(11.0)).frame(false),
            )
            .on_hover_text("Tambah lagu terpilih ke jadwal")
            .disabled_hint("Pilih lagu dulu, dan pastikan ada jadwal aktif.")
            .clicked()
        {
            if let Some(id) = app.selected_song_id.clone() {
                app.request(AppAction::AddSong(id));
            }
        }
    });
    ui.add_space(3.0);

    egui::Panel::bottom(egui::Id::unique(("songs-search", app.layout_epoch)))
        .resizable(false)
        .exact_size(34.0)
        .frame(
            Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border_soft))
                .inner_margin(Margin::symmetric(0, 5)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut app.song_search)
                        .hint_text("Cari judul, penulis…")
                        .desired_width((ui.available_width() - 30.0).max(80.0)),
                );
                if response.changed() {
                    app.dirty_songs = true;
                }
                let fav = ui.add(
                    Button::new(RichText::new("★").color(if app.favorites_only {
                        p.accent
                    } else {
                        p.faint
                    }))
                    .frame(false),
                );
                if fav.clicked() {
                    app.favorites_only = !app.favorites_only;
                    app.dirty_songs = true;
                }
            });
        });

    let songs = app.songs.clone();
    let mut preview = None;
    let mut add: Option<String> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if songs.is_empty() {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    if !app.song_search.trim().is_empty() || app.favorites_only {
                        ui.label(RichText::new("Tidak ditemukan").color(p.muted));
                        return;
                    }
                    if ui.button("Impor dari EasyWorship 2009…").clicked() {
                        app.dialog = Dialog::EasyWorshipImport(EasyWorshipImportForm::new());
                    }
                });
            }
            for song in &songs {
                let is_selected = app.selected_song_id.as_deref() == Some(song.id.as_str());
                let (rect, response) = ui.allocate_exact_size(
                    Vec2::new(
                        ui.available_width(),
                        if song.author.as_deref().unwrap_or_default().trim().is_empty() {
                            30.0
                        } else {
                            43.0
                        },
                    ),
                    Sense::click(),
                );
                if is_selected {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(4), p.selection);
                } else if response.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(4), p.panel_alt);
                }
                ui.painter().text(
                    Pos2::new(rect.left() + 8.0, rect.top() + 15.0),
                    Align2::LEFT_CENTER,
                    fit_text(
                        ui,
                        &song.title,
                        FontId::new(12.5, FontFamily::Proportional),
                        rect.width() - 46.0,
                    ),
                    FontId::new(12.5, FontFamily::Proportional),
                    p.text,
                );
                let author = song.author.as_deref().unwrap_or_default();
                ui.painter().text(
                    Pos2::new(rect.left() + 8.0, rect.center().y + 12.0),
                    Align2::LEFT_CENTER,
                    fit_text(
                        ui,
                        author,
                        FontId::new(10.0, FontFamily::Proportional),
                        rect.width() - 46.0,
                    ),
                    FontId::new(10.0, FontFamily::Proportional),
                    p.muted,
                );
                let star_rect = Rect::from_min_size(
                    Pos2::new(rect.right() - 30.0, rect.center().y - 10.0),
                    Vec2::splat(20.0),
                );
                ui.painter().text(
                    star_rect.center(),
                    Align2::CENTER_CENTER,
                    "★",
                    FontId::new(13.0, FontFamily::Proportional),
                    if song.favorite { p.accent } else { p.faint },
                );
                if let Some(action) = song_row_action(&song.id, response.clicked()) {
                    preview = Some(action);
                }
                response.context_menu(|ui| {
                    if ui.button("Tambah ke jadwal").clicked() {
                        add = Some(song.id.clone());
                        ui.close();
                    }
                });
            }
        });
    if let Some(action) = preview {
        app.request(action);
    }
    if let Some(id) = add {
        app.request(AppAction::AddSong(id));
    }
}

fn draw_scriptures(app: &mut NativeApp, ui: &mut Ui) {
    if app.bible_versions.is_empty() {
        draw_scripture_body(app, ui);
        return;
    }
    egui::Panel::bottom("scripture-dock")
        .frame(Frame::NONE.inner_margin(Margin::symmetric(0, 2)))
        .show_separator_line(true)
        .show(ui, |ui| draw_scripture_dock(app, ui));
    draw_scripture_body(app, ui);
}

fn draw_scripture_body(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    if app.bible_versions.is_empty() {
        egui::ScrollArea::vertical()
            .id_salt("scripture-empty")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    if platform::bundled_bible_path("AYT").is_some()
                        && ui.button("Impor AYT (Indonesia)").clicked()
                    {
                        import_bundled_bible(app, "AYT");
                    }
                    if platform::bundled_bible_path("WEB").is_some()
                        && ui.button("Impor WEB (English)").clicked()
                    {
                        import_bundled_bible(app, "WEB");
                    }
                    if ui.button("Impor berkas JSON…").clicked() {
                        import_bible_file(app);
                    }
                });
            });
        return;
    }

    let versions = app.bible_versions.clone();
    if !versions
        .iter()
        .any(|version| Some(&version.id) == app.selected_bible_id.as_ref())
    {
        app.selected_bible_id = versions.first().map(|version| version.id.clone());
    }
    let primary_id = app.selected_bible_id.clone().unwrap_or_default();
    let primary_version = versions.iter().find(|version| version.id == primary_id);

    ui.horizontal(|ui| {
        // Keep the whole control strip on one line: at the default 290px panel
        // width the old wrapping layout pushed "Opsi" onto its own row and the
        // fixed header then overflowed the verse area.
        let width = (ui.available_width() - 128.0).clamp(80.0, 280.0);
        egui::ComboBox::from_id_salt("bible-version")
            .selected_text(
                primary_version
                    .map(|version| version.name.as_str())
                    .unwrap_or("Pilih versi"),
            )
            .width(width)
            .show_ui(ui, |ui| {
                for version in &versions {
                    if ui
                        .selectable_label(
                            Some(&version.id) == app.selected_bible_id.as_ref(),
                            &version.name,
                        )
                        .clicked()
                    {
                        let changed = app.selected_bible_id.as_deref() != Some(version.id.as_str());
                        app.selected_bible_id = Some(version.id.clone());
                        if app.scripture_compare_id.as_deref() == Some(version.id.as_str()) {
                            app.scripture_compare_id = versions
                                .iter()
                                .find(|other| other.id != version.id)
                                .map(|other| other.id.clone());
                        }
                        if changed {
                            app.reset_scripture_view();
                            app.run_scripture_search();
                        }
                    }
                }
            });
        if ui
            .add(Button::new(RichText::new("Impor…").size(11.0)).frame(false))
            .on_hover_text("Impor paket Alkitab JSON atau .ewb")
            .clicked()
        {
            import_bible_file(app);
        }
        let mut compare = app.scripture_compare;
        let mut compare_changed = false;
        ui.menu_button(RichText::new("Opsi ▾").size(11.0), |ui| {
            if versions.len() > 1 {
                if ui
                    .add(egui::Checkbox::new(&mut compare, "Bandingkan"))
                    .on_hover_text("Tampilkan dua versi Alkitab sekaligus")
                    .changed()
                {
                    compare_changed = true;
                }
                if compare {
                    let compare_id = app
                        .scripture_compare_id
                        .clone()
                        .filter(|id| id != &primary_id)
                        .or_else(|| {
                            versions
                                .iter()
                                .find(|version| version.id != primary_id)
                                .map(|version| version.id.clone())
                        });
                    app.scripture_compare_id = compare_id.clone();
                    if let Some(version) = compare_id
                        .as_deref()
                        .and_then(|id| versions.iter().find(|version| version.id == id))
                    {
                        egui::ComboBox::from_id_salt("bible-version-compare")
                            .selected_text(&version.name)
                            .width(150.0)
                            .show_ui(ui, |ui| {
                                for other in versions.iter().filter(|other| other.id != primary_id)
                                {
                                    if ui
                                        .selectable_label(
                                            Some(&other.id) == app.scripture_compare_id.as_ref(),
                                            &other.name,
                                        )
                                        .clicked()
                                    {
                                        app.scripture_compare_id = Some(other.id.clone());
                                        app.refresh_scripture_compare();
                                    }
                                }
                            });
                        bible_attribution_line(ui, version, &p);
                    }
                }
                ui.separator();
            }
            ui.checkbox(&mut app.scripture_show_reference, "Tampilkan referensi");
            ui.checkbox(&mut app.scripture_split, "Beberapa ayat/slide");
            if app.scripture_split {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Ayat per slide").size(10.0));
                    ui.add(
                        egui::DragValue::new(&mut app.scripture_verses_per_slide)
                            .range(1..=10)
                            .speed(0.1),
                    );
                });
            }
        });
        if compare_changed {
            app.scripture_compare = compare;
            app.scripture_scroll_top = true;
            if compare {
                let current = app.scripture_compare_id.clone();
                if current.as_deref().is_none_or(|id| id == primary_id) {
                    app.scripture_compare_id = versions
                        .iter()
                        .find(|version| version.id != primary_id)
                        .map(|version| version.id.clone());
                }
                app.refresh_scripture_compare();
            } else {
                app.scripture_compare_result = None;
                app.scripture_compare_note = None;
            }
        }
    });
    if let Some(version) = primary_version {
        bible_attribution_line(ui, version, &p);
    }

    ui.add_space(2.0);
    let Some(view) = app.scripture_chapter.clone() else {
        ui.add_space(8.0);
        ui.label(
            RichText::new(if app.scripture_reference.trim().is_empty() {
                "Ketik referensi (mis. Yohanes 3:16) atau kata kunci untuk mencari."
            } else {
                "Belum ada pasal yang ditampilkan."
            })
            .small()
            .color(p.faint),
        );
        return;
    };
    let mut nav = 0i64;
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                view.chapter > 1,
                Button::new(RichText::new("‹").size(13.0))
                    .frame(false)
                    .min_size(Vec2::new(22.0, 18.0)),
            )
            .on_hover_text("Pasal sebelumnya")
            .disabled_hint("Sudah di pasal pertama.")
            .clicked()
        {
            nav = -1;
        }
        ui.label(
            RichText::new(format!("{} {}", view.book_name, view.chapter))
                .size(12.0)
                .strong()
                .color(p.accent),
        );
        ui.label(
            RichText::new(format!("dari {}", view.chapter_count))
                .size(9.0)
                .color(p.faint),
        );
        if ui
            .add_enabled(
                view.chapter < view.chapter_count,
                Button::new(RichText::new("›").size(13.0))
                    .frame(false)
                    .min_size(Vec2::new(22.0, 18.0)),
            )
            .on_hover_text("Pasal berikutnya")
            .disabled_hint("Sudah di pasal terakhir.")
            .clicked()
        {
            nav = 1;
        }
    });
    if nav != 0 {
        app.navigate_scripture_chapter(nav);
        return;
    }
    // The inline comparison lives inside the scroll body, not in the pinned
    // header: a long verse in the second version made the header taller than the
    // panel and painted the comparison over the search dock.
    let compare_inline = if app.scripture_compare {
        Some((
            app.scripture_compare_result.clone(),
            app.scripture_compare_note.clone(),
        ))
    } else {
        None
    };
    ui.add_space(2.0);
    // Only the verse body scrolls. The version picker, attribution and chapter
    // navigation stay pinned above it so changing version or moving chapters
    // never requires scrolling back to the top of a long chapter. The scroll
    // area is given an explicit rect: when the pinned header is taller than the
    // remaining space, an unconstrained ScrollArea computes a bogus height and
    // paints verses over the search dock.
    let remaining = ui.available_height().max(0.0);
    if remaining < 36.0 {
        ui.label(
            RichText::new("Perbesar panel Alkitab untuk membaca ayat.")
                .size(9.5)
                .color(p.faint),
        );
        return;
    }
    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), remaining),
        Layout::top_down(Align::Min),
        |ui| {
            egui::ScrollArea::vertical()
                .id_salt("scripture-chapter")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if std::mem::take(&mut app.scripture_scroll_top) {
                        ui.scroll_to_cursor(Some(Align::TOP));
                    }
                    if let Some((compare, note)) = &compare_inline {
                        if let Some(compare) = compare {
                            draw_bible_compare_inline(ui, compare, &p);
                        } else if let Some(note) = note {
                            ui.label(RichText::new(note).small().color(p.warning));
                        }
                        ui.add_space(2.0);
                    }
                    draw_bible_chapter(app, ui, &view, &p);
                });
        },
    );
}

fn draw_scripture_dock(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    let mut search_changed = false;
    let mut submit = false;
    let mut jump = None;
    ui.horizontal(|ui| {
        let has_matches = !app.scripture_matches.is_empty();
        // Reserve room for "Cari" plus the match navigation. 120px pushed the
        // "next match" arrow outside the panel whenever matches existed.
        let reserved = if has_matches { 158.0 } else { 56.0 };
        let search_width = (ui.available_width() - reserved).max(70.0);
        let response = ui.add(
            egui::TextEdit::singleline(&mut app.scripture_reference)
                .hint_text("Yohanes 3:16 atau kata kunci")
                .desired_width(search_width),
        );
        search_changed = response.changed();
        submit = (response.has_focus() || response.lost_focus())
            && ui.input(|i| i.key_pressed(egui::Key::Enter))
            || ui
                .button("Cari")
                .on_hover_text("Cari referensi atau kata kunci secara langsung")
                .clicked();
        if has_matches {
            let total = app.scripture_matches.len();
            let index = app.scripture_match_index.min(total - 1);
            if ui
                .add_enabled(
                    index > 0,
                    Button::new(RichText::new("‹").size(13.0))
                        .frame(false)
                        .min_size(Vec2::new(22.0, 18.0)),
                )
                .on_hover_text("Hasil pencarian sebelumnya")
                .disabled_hint("Sudah di hasil pencarian pertama.")
                .clicked()
            {
                jump = Some(index - 1);
            }
            ui.label(
                RichText::new(format!("{}/{}", index + 1, total))
                    .size(9.0)
                    .color(p.muted),
            );
            if ui
                .add_enabled(
                    index + 1 < total,
                    Button::new(RichText::new("›").size(13.0))
                        .frame(false)
                        .min_size(Vec2::new(22.0, 18.0)),
                )
                .on_hover_text("Hasil pencarian berikutnya")
                .disabled_hint("Sudah di hasil pencarian terakhir.")
                .clicked()
            {
                jump = Some(index + 1);
            }
        }
    });
    if search_changed {
        app.request_scripture_search();
    }
    if submit {
        app.run_scripture_search();
    }
    if let Some(index) = jump {
        app.jump_scripture_match(index);
    }
    // Keep the selection/notice on its own full-width line. Squeezing it into
    // the action row truncated it to "Te…" at the default panel width.
    let status = if let Some(notice) = app.scripture_notice.clone() {
        Some((notice, p.warning))
    } else if let Some(result) = app.scripture_result.as_ref() {
        let selected = if app.scripture_manual_selection && app.scripture_selected.len() > 1 {
            format!(
                "Terpilih: {} ({} ayat)",
                result.reference,
                app.scripture_selected.len()
            )
        } else {
            format!("Terpilih: {}", result.reference)
        };
        Some((selected, p.muted))
    } else {
        app.scripture_chapter
            .as_ref()
            .map(|view| (format!("{} {}", view.book_name, view.chapter), p.muted))
    };
    let has_result = app.scripture_result.is_some();
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(
                has_result,
                Button::new(RichText::new("Pratinjau").size(11.0).color(if has_result {
                    p.on_accent
                } else {
                    p.faint
                }))
                .fill(if has_result { p.accent } else { p.panel_alt })
                .stroke(Stroke::NONE),
            )
            .on_hover_text("Muat ayat ke Preview tanpa menambahkannya ke jadwal")
            .disabled_hint("Pilih satu ayat dulu (klik ayat pada pasal atau hasil pencarian).")
            .clicked()
        {
            app.request(AppAction::PreviewScripture);
        }
        if ui
            .add_enabled(
                app.scripture_result.is_some() && app.schedule.is_some(),
                Button::new(RichText::new("+ Jadwal").size(11.0)).frame(false),
            )
            .on_hover_text("Tambahkan ayat ke jadwal")
            .disabled_hint("Pilih ayat dulu, dan pastikan ada jadwal aktif.")
            .clicked()
        {
            app.request(AppAction::AddScripture);
        }
        if ui
            .add_enabled(
                app.scripture_result.is_some(),
                Button::new(RichText::new("Salin").size(11.0)).frame(false),
            )
            .on_hover_text("Salin referensi dan teks ayat")
            .disabled_hint("Pilih ayat dulu untuk menyalin teksnya.")
            .clicked()
        {
            if let Some(result) = app.scripture_result.as_ref() {
                let mut text = format!("{}\n", result.reference);
                for verse in &result.verses {
                    text.push_str(&format!(
                        "{} {}:{} {}\n",
                        verse.book_name, verse.chapter, verse.verse, verse.text
                    ));
                }
                ui.ctx().copy_text(text);
                app.toast(
                    "Referensi dan teks ayat disalin.",
                    crate::app::ToastKind::Success,
                );
            }
        }
        if ui
            .add_enabled(
                app.scripture_result.is_some() && app.scripture_compare_result.is_some(),
                Button::new(RichText::new("Buka perbandingan").size(11.0)).frame(false),
            )
            .on_hover_text("Buka jendela perbandingan dua versi")
            .disabled_hint(
                "Butuh satu ayat terpilih dan dua versi Alkitab; pilih ayat lalu bandingkan.",
            )
            .clicked()
        {
            app.dialog = Dialog::BibleCompare;
        }
    });
    if let Some((label, color)) = status {
        ui.add_space(1.0);
        ui.horizontal(|ui| {
            // "Seluruh pasal" sits on the status line: the primary action row
            // already holds Pratinjau/+ Jadwal/Salin/Buka perbandingan and would
            // wrap to a second line in the default panel width.
            let show_all = app.scripture_chapter_has_unselected();
            let button_width = if show_all { 78.0 } else { 0.0 };
            let label_width = (ui.available_width() - button_width).max(40.0);
            ui.add_sized(
                [label_width, 14.0],
                egui::Label::new(RichText::new(&label).size(9.0).color(color)).truncate(),
            )
            .on_hover_text(&label);
            if show_all
                && ui
                    .add(Button::new(RichText::new("Seluruh pasal").size(9.0)).frame(false))
                    .on_hover_text("Pilih semua ayat di pasal ini")
                    .clicked()
            {
                app.select_scripture_chapter_all();
            }
        });
    }
}

fn bible_attribution_line(ui: &mut Ui, version: &BibleVersionSummary, p: &theme::Palette) {
    let short = if version.code.eq_ignore_ascii_case("AYT") {
        "© YLSA-AYT · CC BY-NC 4.0 · non-komersial".to_string()
    } else if version.code.eq_ignore_ascii_case("WEB") {
        "Public Domain · eBible.org".to_string()
    } else {
        format!("{} · {}", version.name, version.license)
    };
    let font = FontId::new(9.0, FontFamily::Proportional);
    let width = (ui.available_width() - 54.0).max(80.0);
    ui.horizontal_wrapped(|ui| {
        ui.add(
            egui::Label::new(
                RichText::new(fit_text(ui, &short, font, width))
                    .size(9.0)
                    .color(p.faint),
            )
            .truncate(),
        )
        .on_hover_text(format!(
            "{}\n{}\nSumber: {}",
            version.copyright, version.license, version.source
        ));
        if version.source.starts_with("http") {
            ui.hyperlink_to(RichText::new("Sumber").size(9.0), &version.source)
                .on_hover_text(&version.source);
        }
    });
}

fn bible_verse_click_action(clicked: bool) -> Option<AppAction> {
    clicked.then_some(AppAction::PreviewScripture)
}

#[test]
fn clicking_a_bible_verse_requests_preview() {
    assert!(matches!(
        bible_verse_click_action(true),
        Some(AppAction::PreviewScripture)
    ));
    assert!(bible_verse_click_action(false).is_none());
}

fn draw_bible_chapter(
    app: &mut NativeApp,
    ui: &mut Ui,
    view: &BibleChapterView,
    p: &theme::Palette,
) {
    let selected = app.scripture_selected.clone();
    let scroll_to = app.scripture_scroll_to.take();
    let modifiers = ui.input(|input| input.modifiers);
    let mut clicked: Option<(i64, bool, bool)> = None;
    let mut scrolled = false;
    for verse in &view.verses {
        let is_selected = selected.contains(&verse.verse);
        Frame::NONE
            .fill(if is_selected {
                p.selection
            } else {
                Color32::TRANSPARENT
            })
            .inner_margin(Margin::symmetric(4, 3))
            .corner_radius(3.0)
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(22.0, 15.0),
                        Layout::top_down(Align::RIGHT),
                        |ui| {
                            if ui.add(egui::Label::new(
                                RichText::new(verse.verse.to_string())
                                    .size(9.0)
                                    .color(if is_selected { p.accent } else { p.faint }),
                            ).sense(Sense::click())).clicked() {
                                clicked = Some((verse.verse, modifiers.shift, modifiers.command));
                            }
                        },
                    );
                    // Compute the wrap width from the space that is actually left
                    // after the verse-number gutter. Using the panel width here
                    // made the row overflow, which grew the whole left panel to
                    // its maximum and clipped the last word of long verses.
                    let width = (ui.available_width() - 4.0).max(80.0);
                    let job = bible_verse_job(
                        &verse.text,
                        view.query.as_deref(),
                        11.5,
                        p.text,
                        p.accent,
                        width,
                    );
                    let response = ui
                        .add(egui::Label::new(job).wrap().selectable(true).sense(Sense::click()))
                        .on_hover_text(
                            "Klik: pilih dan tampilkan di Preview · klik ayat bersebelahan: gabung · \
                             Shift+klik: rentang · Ctrl+klik: tambah/hapus · F5: tayangkan",
                        );
                    if response.clicked() {
                        clicked = Some((verse.verse, modifiers.shift, modifiers.command));
                    }
                    if scroll_to == Some(verse.verse) && !scrolled {
                        response.scroll_to_me(Some(Align::TOP));
                        scrolled = true;
                    }
                });
            });
        ui.add_space(1.0);
    }
    if let Some((verse, extend, toggle)) = clicked {
        app.scripture_click_verse(verse, extend, toggle);
        if let Some(action) = bible_verse_click_action(app.scripture_result.is_some()) {
            app.request(action);
        }
    }
    app.scripture_scroll_to = None;
}

fn draw_bible_compare_inline(ui: &mut Ui, result: &ScriptureResult, p: &theme::Palette) {
    Frame::NONE
        .fill(p.panel_alt)
        .inner_margin(Margin::symmetric(6, 4))
        .corner_radius(4.0)
        .show(ui, |ui| {
            ui.label(
                RichText::new(format!("{} · {}", result.version_name, result.reference))
                    .size(9.0)
                    .color(p.muted),
            );
            for verse in result.verses.iter().take(10) {
                ui.add(
                    egui::Label::new(RichText::new(&verse.text).size(10.5).color(p.text))
                        .wrap()
                        .selectable(true),
                );
            }
            if result.verses.len() > 10 {
                ui.label(
                    RichText::new(format!("… dan {} ayat lainnya", result.verses.len() - 10))
                        .size(9.0)
                        .color(p.faint),
                );
            }
        });
}

fn bible_verse_job(
    text: &str,
    query: Option<&str>,
    size: f32,
    base: Color32,
    highlight: Color32,
    width: f32,
) -> egui::text::LayoutJob {
    use egui::text::{LayoutJob, TextFormat};
    let font = FontId::proportional(size);
    let base_format = TextFormat {
        font_id: font.clone(),
        color: base,
        ..Default::default()
    };
    let mut job = LayoutJob::default();
    job.wrap.max_width = width;
    let Some(query) = query.map(str::trim).filter(|query| !query.is_empty()) else {
        job.append(text, 0.0, base_format);
        return job;
    };
    let lower_text = text.to_lowercase();
    let lower_query = query.to_lowercase();
    let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
    if lower_text.len() == text.len() {
        let mut start = 0;
        while start < lower_text.len() {
            let Some(found) = lower_text[start..].find(&lower_query) else {
                break;
            };
            let at = start + found;
            let end = at + lower_query.len();
            if text.is_char_boundary(at) && text.is_char_boundary(end) {
                ranges.push(at..end);
            }
            start = end.max(at + 1);
            if ranges.len() >= 200 {
                break;
            }
        }
    } else {
        for (at, matched) in text.match_indices(query) {
            ranges.push(at..at + matched.len());
            if ranges.len() >= 200 {
                break;
            }
        }
    }
    if ranges.is_empty() {
        job.append(text, 0.0, base_format);
        return job;
    }
    let highlight_format = TextFormat {
        font_id: font,
        color: Color32::BLACK,
        background: highlight,
        ..Default::default()
    };
    let mut cursor = 0;
    for range in ranges {
        if range.start > cursor {
            job.append(&text[cursor..range.start], 0.0, base_format.clone());
        }
        job.append(&text[range.clone()], 0.0, highlight_format.clone());
        cursor = range.end;
    }
    if cursor < text.len() {
        job.append(&text[cursor..], 0.0, base_format);
    }
    job
}

fn import_bundled_bible(app: &mut NativeApp, code: &str) {
    match platform::bundled_bible_path(code) {
        Some(path) => {
            app.dialog = Dialog::ImportBible {
                path: path.display().to_string(),
                confirmed: false,
                error: None,
            };
        }
        None => app.error(format!(
            "Paket {code} tidak ditemukan di folder bibles. Jalankan dari folder aplikasi yang lengkap."
        )),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SlideDisplay {
    Grid,
    Full,
    Summary,
}

impl SlideDisplay {
    fn label(self) -> &'static str {
        match self {
            Self::Grid => "Grid",
            Self::Full => "Full",
            Self::Summary => "Summary",
        }
    }

    fn rows(self, width: f32) -> (usize, usize) {
        match self {
            Self::Grid => (live_slide_columns(width), 1),
            Self::Full => (1, usize::MAX),
            Self::Summary => (1, 1),
        }
    }
}

fn slide_display_menu(ui: &mut Ui, display: &mut SlideDisplay) {
    ui.menu_button(format!("⚙ {}", display.label()), |ui| {
        for choice in [
            SlideDisplay::Grid,
            SlideDisplay::Full,
            SlideDisplay::Summary,
        ] {
            if ui
                .selectable_value(display, choice, choice.label())
                .clicked()
            {
                ui.close();
            }
        }
    })
    .response
    .on_hover_text("Tampilan slide");
}

fn section_color(tag: &str, p: &theme::Palette) -> Color32 {
    match tag {
        "verse" => p.blue,
        "chorus" => p.blue.lerp_to_gamma(p.live, 0.45),
        "pre_chorus" => p.warning.lerp_to_gamma(p.live, 0.34),
        "bridge" => p.ok,
        "ending" => p.live,
        "tag" | "interlude" => p.warning,
        _ => p.muted,
    }
}

fn draw_slide_options<'a>(
    ui: &mut Ui,
    slides: impl Iterator<Item = (&'a str, &'a str, &'a str)>,
    display: SlideDisplay,
    active: usize,
    accent: Color32,
    palette: &theme::Palette,
) -> Option<usize> {
    let mut selection = None;
    let active_key = ui.scope_id().with("selected-slide");
    let active_changed = ui.data_mut(|data| {
        let changed = data.get_temp::<usize>(active_key) != Some(active);
        data.insert_temp(active_key, active);
        changed
    });
    let width = ui.available_width();
    let (columns, max_rows) = display.rows(width);
    let gap = 3.0;
    let card_width = ((width - gap * (columns - 1) as f32) / columns as f32)
        .floor()
        .max(1.0);
    ui.spacing_mut().item_spacing = Vec2::splat(gap);
    let mut slides = slides.enumerate().peekable();
    while slides.peek().is_some() {
        ui.horizontal(|ui| {
            for (index, (kind, tag, text)) in slides.by_ref().take(columns) {
                let marker = section_color(kind, palette);
                let selected = index == active;
                let label = if tag.trim().is_empty() {
                    format!("{:02}", index + 1)
                } else {
                    format!("{:02}  {tag}", index + 1)
                };
                let inline = display == SlideDisplay::Summary;
                let body = match display {
                    SlideDisplay::Grid => text
                        .lines()
                        .map(str::trim)
                        .find(|line| !line.is_empty())
                        .unwrap_or("")
                        .to_owned(),
                    SlideDisplay::Summary => format!(
                        "{label}  {}",
                        text.split_whitespace().collect::<Vec<_>>().join(" ")
                    ),
                    SlideDisplay::Full => text.to_owned(),
                };
                let mut job = egui::text::LayoutJob::simple(
                    body,
                    FontId::proportional(if display == SlideDisplay::Grid {
                        11.5
                    } else {
                        12.5
                    }),
                    palette.text,
                    (card_width - 12.0).max(1.0),
                );
                job.wrap.max_rows = max_rows;
                job.wrap.break_anywhere = true;
                let galley = ui.painter().layout_job(job);
                let body_top = if inline { 3.0 } else { 18.0 };
                let height =
                    (galley.size().y + body_top + 4.0).max(if inline { 22.0 } else { 34.0 });
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(card_width, height), Sense::click());
                let response = response.on_hover_ui(|ui| {
                    ui.strong(&label);
                    ui.label(text);
                });
                if selected && active_changed && !ui.clip_rect().contains_rect(rect) {
                    response.scroll_to_me(Some(Align::Center));
                }
                if ui.is_rect_visible(rect) {
                    let painter = ui.painter_at(rect);
                    painter.rect_filled(
                        rect,
                        4.0,
                        if selected {
                            palette.selection
                        } else if response.hovered() {
                            palette.raised
                        } else {
                            palette.panel_alt
                        },
                    );
                    if selected {
                        painter.rect_stroke(
                            rect,
                            4.0,
                            Stroke::new(1.5, accent),
                            egui::StrokeKind::Inside,
                        );
                    }
                    if inline {
                        painter.rect_filled(
                            Rect::from_min_size(
                                rect.min + Vec2::new(1.0, 3.0),
                                Vec2::new(3.0, rect.height() - 6.0),
                            ),
                            2.0,
                            marker,
                        );
                    } else {
                        let font = FontId::proportional(11.0);
                        painter.text(
                            rect.min + Vec2::new(6.0, 3.0),
                            Align2::LEFT_TOP,
                            fit_text(ui, &label, font.clone(), card_width - 12.0),
                            font,
                            marker,
                        );
                    }
                    painter.galley(rect.min + Vec2::new(6.0, body_top), galley, palette.text);
                }
                if response.clicked() {
                    selection = Some(index);
                }
            }
        });
    }
    selection
}

#[test]
fn slide_views_use_distinct_column_and_text_limits() {
    assert_eq!(SlideDisplay::Grid.rows(530.0), (4, 1));
    assert_eq!(SlideDisplay::Full.rows(530.0), (1, usize::MAX));
    assert_eq!(SlideDisplay::Summary.rows(530.0), (1, 1));
}

fn draw_preview(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    let control = app.control.clone();
    let preview = control.as_ref().and_then(|c| c.preview.clone());
    let compact_header = ui.available_width() < 360.0;
    ui.horizontal(|ui| {
        ui.label(RichText::new("PREVIEW").size(12.0).strong().color(p.blue));
        slide_display_menu(ui, &mut app.preview_slide_display);
        if let Some(view) = &preview {
            ui.add_space(5.0);
            if compact_header {
                ui.label(
                    RichText::new(format!("{} / {}", view.slide_index + 1, view.slide_count))
                        .small()
                        .color(p.muted),
                );
            } else {
                let title_width = (ui.available_width() - 100.0).max(20.0);
                ui.add_sized(
                    [title_width, 18.0],
                    egui::Label::new(RichText::new(&view.title).strong().color(p.text)).truncate(),
                )
                .on_hover_text(&view.title);
                ui.label(
                    RichText::new(format!("{} / {}", view.slide_index + 1, view.slide_count))
                        .small()
                        .color(p.muted),
                );
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let can_next_preview = preview
                .as_ref()
                .is_some_and(|view| view.slide_index + 1 < view.slide_count.max(1));
            if ui
                .add_enabled(
                    can_next_preview,
                    Button::new(RichText::new("›").size(14.0)).frame(false),
                )
                .on_hover_text("Slide Preview berikutnya")
                .disabled_hint(if preview.is_some() {
                    "Sudah di slide terakhir."
                } else {
                    "Belum ada item di Preview."
                })
                .clicked()
            {
                if let Some(service) = app.service_ref() {
                    let _ = service
                        .preview_slide(preview.as_ref().map(|v| v.slide_index + 1).unwrap_or(0));
                    app.refresh_snapshot();
                }
            }
            if ui
                .add_enabled(
                    preview.as_ref().is_some_and(|view| view.slide_index > 0),
                    Button::new(RichText::new("‹").size(14.0)).frame(false),
                )
                .on_hover_text("Slide Preview sebelumnya")
                .disabled_hint("Belum ada item di Preview atau sudah di slide pertama.")
                .clicked()
            {
                if let (Some(service), Some(view)) = (app.service_ref(), preview.as_ref()) {
                    let _ = service.preview_slide(view.slide_index.saturating_sub(1));
                    app.refresh_snapshot();
                }
            }
        });
    });
    if compact_header {
        if let Some(view) = &preview {
            ui.add(egui::Label::new(RichText::new(&view.title).strong().color(p.text)).truncate())
                .on_hover_text(&view.title);
        }
    }
    ui.add_space(5.0);

    if preview.is_some() {
        draw_preview_background_palette(app, ui);
    }
    let Some(view) = preview else {
        return;
    };

    let available_height = ui.available_height();
    let slides = control
        .as_ref()
        .map(|control| control.preview_slides.clone())
        .unwrap_or_default();
    let has_slides = !slides.is_empty();
    let locked = app.settings.layout_locked;
    let epoch = app.layout_epoch;
    let max_list = (available_height - 150.0).max(140.0);
    let list_height = (available_height * 0.54).clamp(140.0, max_list);

    if has_slides {
        egui::Panel::top(egui::Id::unique(("preview-slides-section", epoch)))
            .resizable(!locked)
            .show_separator_line(true)
            .default_size(list_height)
            .min_size(120.0)
            .max_size(max_list)
            .frame(
                Frame::NONE
                    .fill(p.panel_alt)
                    .stroke(Stroke::new(1.0, p.border_soft))
                    .inner_margin(Margin::same(0)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt((
                        "preview-slide-options",
                        &view.item_id,
                        app.preview_slide_display.label(),
                    ))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if let Some(index) = draw_slide_options(
                            ui,
                            slides.iter().map(|slide| {
                                (
                                    slide.tag_type.as_str(),
                                    slide.tag_label.as_str(),
                                    if slide.content.is_empty() {
                                        slide.preview.as_str()
                                    } else {
                                        slide.content.as_str()
                                    },
                                )
                            }),
                            app.preview_slide_display,
                            view.slide_index,
                            p.blue,
                            &p,
                        ) {
                            if let Some(service) = app.service_ref() {
                                let _ = service.preview_slide(index);
                                app.refresh_snapshot();
                            }
                        }
                    });
            });
    }

    egui::CentralPanel::default()
        .frame(Frame::NONE.fill(p.panel).inner_margin(Margin::same(4)))
        .show(ui, |ui| {
            let available = ui.available_size();
            let outer_rect = ui.max_rect();
            let aspect = 16.0 / 9.0;
            let canvas_size = if available.x / aspect <= available.y {
                Vec2::new(available.x, available.x / aspect)
            } else {
                Vec2::new(available.y * aspect, available.y)
            };
            let rect = Rect::from_center_size(outer_rect.center(), canvas_size);
            let media_poster = view
                .media
                .as_ref()
                .filter(|media| media.kind == "video")
                .and_then(|media| preview_poster(app, ui.ctx(), &media.path));
            let background_poster = (view.background.kind == "video")
                .then_some(view.background.asset_path.as_deref())
                .flatten()
                .and_then(|path| preview_poster(app, ui.ctx(), path));
            let painter = ui.painter_at(rect);
            render::paint_output(
                &painter,
                rect,
                &OutputPaint {
                    view: Some(&view),
                    mode: OutputMode::Normal,
                    standby: false,
                    alert: None,
                    logo_path: app.settings.logo_path.as_deref(),
                    background_video: background_poster.as_ref(),
                    media_video: media_poster.as_ref().or(app.preview_poster.handle.as_ref()),
                    transition_alpha: 1.0,
                    now: ui.ctx().input(|i| i.time),
                    thumbnail: false,
                    safe_margin_pct: app.settings.safe_margin_pct,
                    min_font_px: app.settings.auto_fit_min_px,
                },
                &mut app.images,
                ui.ctx(),
                &app.theme,
            );
            if let Some(media) = view.media.as_ref().filter(|media| media.kind == "audio") {
                paint_audio_placeholder(
                    ui,
                    rect,
                    &view.title,
                    media.duration_ms,
                    &app.theme.operator,
                );
            }
        });
}

fn draw_preview_background_palette(app: &mut NativeApp, ui: &mut Ui) {
    let mut selection = None;
    ui.menu_button("Latar Preview", |ui| {
        if ui.button("Otomatis").clicked() {
            selection = Some(AppAction::SetPreviewBackground(None));
            ui.close();
        }
        egui::ScrollArea::vertical()
            .max_height(250.0)
            .show(ui, |ui| {
                egui::Grid::new("preview-background-palette")
                    .num_columns(3)
                    .show(ui, |ui| {
                        for (index, background) in app.backgrounds.clone().iter().enumerate() {
                            let thumbnail = background
                                .asset_id
                                .as_deref()
                                .and_then(|id| app.asset_thumbnail(ui.ctx(), id));
                            let response = ui
                                .vertical(|ui| {
                                    let button = if let Some(texture) = &thumbnail {
                                        Button::image(
                                            egui::Image::new(texture)
                                                .fit_to_exact_size(Vec2::new(88.0, 48.0)),
                                        )
                                    } else {
                                        Button::new(truncate(&background.name, 14))
                                            .min_size(Vec2::new(88.0, 48.0))
                                            .fill(
                                                background
                                                    .color
                                                    .as_deref()
                                                    .map(theme::parse_color)
                                                    .unwrap_or(app.theme.operator.panel_alt),
                                            )
                                    };
                                    ui.add_enabled(!background.missing, button)
                                })
                                .inner
                                .on_hover_text(&background.name);
                            if response.clicked() {
                                selection = Some(AppAction::SetPreviewBackground(Some(
                                    background.id.clone(),
                                )));
                                ui.close();
                            }
                            if index % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });
            });
    });
    if let Some(action) = selection {
        app.request(action);
    }
}

fn preview_poster(
    app: &mut NativeApp,
    ctx: &egui::Context,
    path: &str,
) -> Option<egui::TextureHandle> {
    let id = app
        .background_assets
        .iter()
        .chain(&app.media_assets)
        .find(|asset| {
            asset.path == path
                || asset.managed_path.as_deref() == Some(path)
                || asset.source_path.as_deref() == Some(path)
        })
        .map(|asset| asset.id.clone())?;
    app.asset_thumbnail(ctx, &id)
}

fn live_slide_columns(width: f32) -> usize {
    ((width / 100.0).floor() as usize).clamp(1, 4)
}

fn live_panel_sizes(height: f32) -> (f32, f32, f32) {
    let max = height * 0.69;
    ((height * 0.42).min(200.0), height * 0.55, max)
}

fn draw_live(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    let locked = app.settings.layout_locked;
    let epoch = app.layout_epoch;
    let (min_stage, default_stage, max_stage) = live_panel_sizes(ui.available_height());
    egui::Panel::top(egui::Id::unique(("live-slide-list-section", epoch)))
        .resizable(!locked)
        .show_separator_line(true)
        .default_size(default_stage)
        .min_size(min_stage)
        .max_size(max_stage)
        .frame(Frame::NONE.stroke(Stroke::new(1.0, p.border_soft)))
        .show(ui, |ui| draw_live_slides(app, ui));
    egui::CentralPanel::default()
        .frame(Frame::NONE)
        .show(ui, |ui| draw_live_browser(app, ui));
}

fn recovery_controls(
    ui: &mut Ui,
    r: &mut crate::app::AudienceRecovery,
    screens: &[worship_core::models::MonitorInfo],
) -> bool {
    if !screens.iter().any(|m| Some(&m.key) == r.choice.as_ref()) {
        r.choice = None;
        r.primary_ack = false;
    }
    if screens.is_empty() {
        ui.label("Belum ada layar terpisah yang aman.");
        return false;
    }
    for m in screens {
        if ui
            .selectable_label(r.choice.as_ref() == Some(&m.key), &m.name)
            .clicked()
        {
            r.choice = Some(m.key.clone());
            r.primary_ack = false;
        }
    }
    let primary = screens
        .iter()
        .any(|m| Some(&m.key) == r.choice.as_ref() && m.is_primary);
    if primary {
        ui.checkbox(&mut r.primary_ack, "Izinkan monitor utama");
    }
    ui.add_enabled(
        r.choice.is_some() && (!primary || r.primary_ack),
        Button::new("Konfirmasi dan tampilkan"),
    )
    .clicked()
}

fn layar_menu(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    let audience_monitor = app
        .monitor_for_key(app.audience_monitor.as_deref())
        .map(|monitor| {
            truncate(
                monitor
                    .name
                    .split('(')
                    .next()
                    .unwrap_or(&monitor.name)
                    .trim(),
                14,
            )
        })
        .unwrap_or_else(|| "—".into());
    let stage_monitor = app
        .monitor_for_key(app.stage_monitor.as_deref())
        .map(|monitor| {
            truncate(
                monitor
                    .name
                    .split('(')
                    .next()
                    .unwrap_or(&monitor.name)
                    .trim(),
                14,
            )
        })
        .unwrap_or_else(|| "—".into());
    let response = ui.menu_button(
        RichText::new(if app.recovery.pending {
            "Pulihkan Audiens"
        } else {
            "Layar ▾"
        })
        .size(11.0),
        |ui| {
            ui.set_min_width(250.0);
            ui.label(
                RichText::new(format!("AUDIENS · {audience_monitor}"))
                    .small()
                    .color(p.faint),
            );
            if app.recovery.pending {
                ui.label("Pilih tujuan Audiens");
                let bounds = platform::operator_bounds();
                let eligible: Vec<_> = app
                    .monitors
                    .iter()
                    .filter(|m| {
                        Some(m.key.as_str()) != app.reserved_stage()
                            && bounds
                                .as_ref()
                                .is_some_and(|rect| !platform::overlaps_operator(m, rect))
                    })
                    .cloned()
                    .collect();
                if recovery_controls(ui, &mut app.recovery, &eligible) {
                    app.confirm_audience();
                    ui.close();
                }
            } else {
                let mut audience_open = app.audience_open;
                if ui
                    .checkbox(&mut audience_open, "Tampilkan output (F7)")
                    .changed()
                {
                    app.request_audience(audience_open);
                }
            }
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(app.audience_fullscreen, "Layar penuh")
                    .clicked()
                {
                    app.audience_fullscreen = true;
                    app.audience_mode_transition = true;
                }
                if ui
                    .selectable_label(!app.audience_fullscreen, "Jendela")
                    .clicked()
                {
                    app.audience_fullscreen = false;
                    app.audience_mode_transition = true;
                }
            });
            ui.separator();
            ui.label(
                RichText::new(format!("PANGGUNG · {stage_monitor}"))
                    .small()
                    .color(p.faint),
            );
            let mut stage_open = app.stage_open;
            if ui
                .checkbox(&mut stage_open, "Tampilkan monitor (F8)")
                .changed()
            {
                app.set_stage_open(stage_open);
            }
            ui.horizontal(|ui| {
                if ui
                    .selectable_label(app.stage_fullscreen, "Layar penuh")
                    .clicked()
                {
                    app.stage_fullscreen = true;
                    app.stage_mode_transition = true;
                }
                if ui
                    .selectable_label(!app.stage_fullscreen, "Jendela")
                    .clicked()
                {
                    app.stage_fullscreen = false;
                    app.stage_mode_transition = true;
                }
            });
            ui.label(
                RichText::new("Esc menutup monitor panggung")
                    .size(10.0)
                    .color(p.faint),
            );
            ui.separator();
            if ui.button("Pengaturan layar…").clicked() {
                open_settings(app);
                ui.close();
            }
        },
    );
    response
        .response
        .on_hover_text("Tampilkan output dan atur mode layar");
}

fn draw_live_slides(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    let control = app.control.clone();
    let live = control.as_ref().and_then(|c| c.live.clone());
    let live_slides = control
        .as_ref()
        .map(|c| c.live_slides.as_slice())
        .unwrap_or_default();
    let mode = control
        .as_ref()
        .map(|c| c.mode)
        .unwrap_or(OutputMode::Normal);
    ui.horizontal(|ui| {
        if live.is_some() {
            if ui
                .button(RichText::new("● LIVE").strong().color(p.live))
                .on_hover_text("Stop Live (F6)")
                .clicked()
            {
                app.request(AppAction::StopLive);
            }
        } else {
            ui.label(RichText::new("SIAP").strong().size(12.0).color(p.muted));
        }
        if !live_slides.is_empty() {
            slide_display_menu(ui, &mut app.live_slide_display);
        }
        if control.as_ref().is_some_and(|c| c.vj_active) {
            ui.label(RichText::new("VJ").small().strong().color(p.accent))
                .on_hover_text("Latar VJ sedang tayang");
        }
        if mode != OutputMode::Normal {
            ui.label(
                RichText::new(match mode {
                    OutputMode::Black => "BLACK",
                    OutputMode::ClearText => "CLEAR",
                    OutputMode::Logo => "LOGO",
                    OutputMode::Normal => "",
                })
                .small()
                .strong()
                .color(p.warning),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            layar_menu(app, ui);
        });
    });
    if let Some(view) = &live {
        if view.item_type == "background" {
            ui.add(
                egui::Label::new(RichText::new("Latar Live Mandiri").strong().color(p.text))
                    .truncate(),
            );
            ui.add(
                egui::Label::new(RichText::new(&view.background.name).color(p.muted)).truncate(),
            )
            .on_hover_text(&view.background.name);
            return;
        }
        let media_kind = view
            .media
            .as_ref()
            .filter(|media| matches!(media.kind.as_str(), "video" | "audio"));
        let media_duration = media_kind.and_then(|media| media.duration_ms).or_else(|| {
            app.live_media
                .as_ref()
                .and_then(|player| player.duration_ms)
        });
        let media_position = app
            .live_media
            .as_ref()
            .map(|player| player.position_ms.max(0))
            .unwrap_or(0);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(fit_text(
                    ui,
                    &view.title,
                    egui::TextStyle::Body.resolve(ui.style()),
                    (ui.available_width() - 90.0).max(40.0),
                ))
                .strong()
                .color(p.text),
            )
            .on_hover_text(&view.title);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let position_label = if media_kind.is_some() {
                    format!(
                        "{} / {}",
                        format_time(media_position),
                        media_duration
                            .map(format_time)
                            .unwrap_or_else(|| "--:--".into())
                    )
                } else {
                    format!("{} / {}", view.slide_index + 1, view.slide_count)
                };
                ui.label(
                    RichText::new(position_label)
                        .small()
                        .monospace()
                        .color(p.muted),
                );
            });
        });
        let fraction = if media_kind.is_some() {
            media_duration
                .filter(|duration| *duration > 0)
                .map(|duration| media_position as f32 / duration as f32)
                .unwrap_or(0.0)
        } else if view.slide_count > 1 {
            view.slide_index as f32 / (view.slide_count - 1) as f32
        } else {
            1.0
        };
        let (track, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 3.0), Sense::hover());
        ui.painter().rect_filled(track, 2.0, p.border_soft);
        ui.painter().rect_filled(
            Rect::from_min_size(
                track.min,
                Vec2::new(track.width() * fraction.clamp(0.0, 1.0), track.height()),
            ),
            2.0,
            p.live,
        );
        ui.add_space(2.0);
    }
    if live.is_none() {
        return;
    }
    ui.add_space(2.0);
    if let Some(view) = &live {
        if let Some(media) = &view.media {
            if matches!(media.kind.as_str(), "video" | "audio") {
                media_transport(
                    app,
                    ui,
                    "MEDIA",
                    &media.kind.to_uppercase(),
                    &view.playback.status,
                    view.playback.volume,
                    view.playback.muted,
                    view.playback.error.as_deref(),
                    view.media.as_ref().and_then(|m| m.duration_ms),
                    false,
                );
            }
        }
        if let Some(audio) = &view.audio {
            media_transport(
                app,
                ui,
                "AUDIO LATAR",
                &audio.name,
                &view.audio_playback.status,
                view.audio_playback.volume,
                view.audio_playback.muted,
                view.audio_playback.error.as_deref(),
                audio.duration_ms,
                true,
            );
        }
    }
    ui.horizontal(|ui| {
        ui.spacing_mut().button_padding = Vec2::new(8.0, 1.0);
        ui.spacing_mut().item_spacing.x = 4.0;
        let has_live = live.is_some();
        let live_is_resource = live
            .as_ref()
            .is_some_and(|view| is_resource_preview_id(&view.item_id));
        let can_navigate_items = has_live && !live_is_resource;
        if ui
            .add_enabled(
                can_navigate_items,
                Button::new(RichText::new("«").size(15.0)).frame(false),
            )
            .on_hover_text("Item sebelumnya di Live (Page Up)")
            .disabled_hint(if has_live {
                "Resource Live tidak punya item sebelumnya."
            } else {
                NEED_LIVE
            })
            .clicked()
        {
            app.request(AppAction::PreviousItem);
        }
        if ui
            .add_enabled(
                has_live && live.as_ref().is_some_and(|view| view.slide_index > 0),
                Button::new(RichText::new("‹").size(15.0)).frame(false),
            )
            .on_hover_text("Slide sebelumnya (P atau panah atas)")
            .disabled_hint(if has_live {
                "Sudah di slide pertama."
            } else {
                NEED_LIVE
            })
            .clicked()
        {
            app.request(AppAction::PreviousSlide);
        }
        if ui
            .add_enabled(
                has_live
                    && live
                        .as_ref()
                        .is_some_and(|view| view.slide_index + 1 < view.slide_count.max(1)),
                Button::new(RichText::new("›").size(15.0)).frame(false),
            )
            .on_hover_text("Slide berikutnya (N atau panah bawah)")
            .disabled_hint(if has_live {
                "Sudah di slide terakhir."
            } else {
                NEED_LIVE
            })
            .clicked()
        {
            app.request(AppAction::NextSlide);
        }
        if ui
            .add_enabled(
                can_navigate_items,
                Button::new(RichText::new("»").size(15.0)).frame(false),
            )
            .on_hover_text("Item berikutnya di Live (Page Down)")
            .disabled_hint(if has_live {
                "Resource Live tidak punya item berikutnya."
            } else {
                NEED_LIVE
            })
            .clicked()
        {
            app.request(AppAction::NextItem);
        }
    });
    if let Some(view) = &live {
        if !live_slides.is_empty() {
            ui.add_space(2.0);
            egui::ScrollArea::vertical()
                .id_salt((
                    "live-slide-options",
                    &view.item_id,
                    app.live_slide_display.label(),
                ))
                .max_height(
                    (ui.available_height()
                        - if app
                            .live_notes
                            .as_ref()
                            .is_some_and(|notes| !notes.trim().is_empty())
                        {
                            25.0
                        } else {
                            4.0
                        })
                    .max(32.0),
                )
                .show(ui, |ui| {
                    if let Some(index) = draw_slide_options(
                        ui,
                        live_slides.iter().enumerate().map(|(index, slide)| {
                            let end = view
                                .sections
                                .partition_point(|section| section.slide_index <= index);
                            let kind = view.sections[..end]
                                .last()
                                .map_or("", |section| section.tag_type.as_str());
                            (kind, slide.tag_label.as_str(), slide.content.as_str())
                        }),
                        app.live_slide_display,
                        view.slide_index,
                        p.live,
                        &p,
                    ) {
                        app.request(AppAction::JumpSlide(index + 1));
                    }
                });
        }
    }
    ui.add_space(4.0);
    let notes = app.live_notes.clone();
    if let Some(notes) = notes.filter(|notes| !notes.trim().is_empty()) {
        ui.add_space(2.0);
        egui::CollapsingHeader::new(RichText::new("Catatan Live").size(10.5).color(p.accent))
            .id_salt("live-notes")
            .default_open(false)
            .show(ui, |ui| {
                ui.label(RichText::new(notes).size(11.0).color(p.text));
            });
    }
}

fn draw_live_browser(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    let mut requested: Option<LiveBrowserTab> = None;
    ui.horizontal(|ui| {
        for (tab, label) in [
            (LiveBrowserTab::Monitor, "Monitor"),
            (LiveBrowserTab::Backgrounds, "Latar"),
        ] {
            let selected = app.live_browser_tab == tab;
            let response = ui.add_sized(
                [56.0, 23.0],
                Button::new(RichText::new(label).size(11.5).color(if selected {
                    p.on_accent
                } else {
                    p.muted
                }))
                .fill(if selected { p.accent } else { p.panel_alt })
                .stroke(Stroke::new(1.0, p.border_soft))
                .corner_radius(4.0),
            );
            if response.clicked() {
                requested = Some(tab);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            match app.live_browser_tab {
                LiveBrowserTab::Monitor => {}
                LiveBrowserTab::Backgrounds => {
                    if ui.button("Impor latar…").clicked() {
                        app.request(AppAction::ImportBackgrounds);
                    }
                    if ui
                        .add(Button::new(RichText::new("+ Latar").size(10.5)))
                        .on_hover_text("Buat latar baru")
                        .clicked()
                    {
                        app.open_background_editor(None);
                    }
                }
            }
        });
    });
    if let Some(tab) = requested {
        app.live_browser_tab = tab;
    }
    ui.add_space(3.0);
    match app.live_browser_tab {
        LiveBrowserTab::Monitor => draw_live_monitor(app, ui),
        LiveBrowserTab::Backgrounds => draw_background_grid(app, ui),
    }
}

fn draw_live_monitor(app: &mut NativeApp, ui: &mut Ui) {
    let control = app.control.as_ref();
    let live = control.and_then(|snapshot| snapshot.live.as_ref());
    let size = ui.available_size().max(Vec2::ZERO);
    let (container, _) = ui.allocate_exact_size(size, Sense::hover());
    let width = size.x.min(size.y * 16.0 / 9.0);
    let rect = Rect::from_center_size(container.center(), Vec2::new(width, width * 9.0 / 16.0));
    let fade = app.live_fade_alpha();
    render::paint_output(
        &ui.painter_at(rect),
        rect,
        &OutputPaint {
            view: live,
            mode: control.map_or(OutputMode::Normal, |snapshot| snapshot.mode),
            standby: live.is_none(),
            alert: control.and_then(|snapshot| snapshot.alert.as_ref()),
            logo_path: app.settings.logo_path.as_deref(),
            background_video: app.live_background_video.handle.as_ref(),
            media_video: app.live_video.handle.as_ref(),
            transition_alpha: fade,
            now: ui.ctx().input(|input| input.time),
            thumbnail: false,
            safe_margin_pct: app.settings.safe_margin_pct,
            min_font_px: app.settings.auto_fit_min_px,
        },
        &mut app.images,
        ui.ctx(),
        &app.theme,
    );
    if let Some(view) = live {
        if let Some(media) = view.media.as_ref().filter(|media| media.kind == "audio") {
            paint_audio_placeholder(
                ui,
                rect,
                &view.title,
                media.duration_ms,
                &app.theme.operator,
            );
        }
    }
}

fn media_tile_action(id: &str, clicked: bool) -> Option<AppAction> {
    clicked.then(|| AppAction::PreviewMedia(id.to_owned()))
}

fn draw_media_grid(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    ui.horizontal_wrapped(|ui| {
        let search_width = (ui.available_width() - 106.0).max(44.0);
        let response = ui.add(
            egui::TextEdit::singleline(&mut app.media_search)
                .hint_text("Cari media…")
                .desired_width(search_width),
        );
        if response.changed() {
            app.dirty_media = true;
        }
        let kind_label = match app.media_kind.as_deref() {
            Some("image") => "Gambar",
            Some("video") => "Video",
            Some("audio") => "Audio",
            _ => "Semua",
        };
        egui::ComboBox::from_id_salt("dock-media-kind")
            .selected_text(kind_label)
            .width(72.0)
            .show_ui(ui, |ui| {
                for (kind, label) in [
                    (None, "Semua"),
                    (Some("image"), "Gambar"),
                    (Some("video"), "Video"),
                    (Some("audio"), "Audio"),
                ] {
                    let selected = app.media_kind.as_deref() == kind;
                    if ui.selectable_label(selected, label).clicked() {
                        app.media_kind = kind.map(|value| value.to_string());
                        app.dirty_media = true;
                    }
                }
            });
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Impor…")
            .on_hover_text("Impor media ke Pustaka")
            .clicked()
        {
            app.request(AppAction::ImportMedia);
        }
        let has_selected = app.selected_media_id.is_some();
        if ui
            .add_enabled(
                has_selected && app.schedule.is_some(),
                Button::new(RichText::new("+ Jadwal").size(11.0)),
            )
            .on_hover_text("Tambah media terpilih ke jadwal")
            .disabled_hint("Pilih media dulu, dan pastikan ada jadwal aktif.")
            .clicked()
        {
            if let Some(id) = app.selected_media_id.clone() {
                app.request(AppAction::AddMedia(id));
            }
        }
        if ui
            .add_enabled(has_selected, Button::new(RichText::new("×").size(13.0)))
            .on_hover_text("Hapus media terpilih")
            .disabled_hint("Pilih media dulu.")
            .clicked()
        {
            if let Some(id) = app.selected_media_id.clone() {
                request_media_delete(app, id);
            }
        }
    });
    ui.add_space(3.0);
    let media = app.media_assets.clone();
    let mut preview = None;
    let mut add = None;
    let mut delete = None;
    let available = (ui.available_width() - 6.0).max(80.0);
    let columns = ((available / 104.0).floor() as usize).clamp(1, 4);
    let gap = 5.0;
    let tile_width = (available - gap * (columns as f32 - 1.0)) / columns as f32;
    let image_height = tile_width * 9.0 / 16.0;
    let tile_height = image_height + 17.0;
    egui::ScrollArea::vertical()
        .id_salt("dock-media-grid")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                for asset in &media {
                    let is_selected = app.selected_media_id.as_deref() == Some(asset.id.as_str());
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(tile_width, tile_height), Sense::click());
                    if is_selected {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(4), p.selection);
                    } else if response.hovered() {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(4), p.panel_alt);
                    }
                    let image_rect = Rect::from_min_size(
                        rect.min + Vec2::new(1.0, 1.0),
                        Vec2::new(tile_width - 2.0, image_height - 1.0),
                    );
                    ui.painter()
                        .rect_filled(image_rect, CornerRadius::same(3), p.preview_bg);
                    let texture = if ui.is_rect_visible(rect) {
                        app.asset_thumbnail(ui.ctx(), &asset.id)
                    } else {
                        None
                    };
                    if let Some(texture) = texture {
                        let dest = crate::assets::fit_rect(
                            image_rect,
                            crate::assets::texture_size(&texture),
                            "cover",
                        );
                        ui.painter_at(image_rect).image(
                            texture.id(),
                            dest,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        let (icon, color) = match asset.kind.as_str() {
                            "video" => ("▶", p.live),
                            "audio" => ("♪", p.ok),
                            _ => ("▣", p.blue),
                        };
                        ui.painter().text(
                            image_rect.center(),
                            Align2::CENTER_CENTER,
                            icon,
                            FontId::new(21.0, FontFamily::Proportional),
                            color,
                        );
                    }
                    ui.painter().text(
                        Pos2::new(rect.center().x, rect.bottom() - 3.0),
                        Align2::CENTER_BOTTOM,
                        fit_text(
                            ui,
                            &asset.name,
                            FontId::new(9.5, FontFamily::Proportional),
                            tile_width - 10.0,
                        ),
                        FontId::new(9.5, FontFamily::Proportional),
                        p.text,
                    );
                    if asset.missing {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                image_rect.left_top() + Vec2::new(3.0, 3.0),
                                Vec2::new(34.0, 14.0),
                            ),
                            CornerRadius::same(2),
                            p.danger,
                        );
                        ui.painter().text(
                            image_rect.left_top() + Vec2::new(5.0, 10.0),
                            Align2::LEFT_CENTER,
                            "HILANG",
                            FontId::new(7.5, FontFamily::Proportional),
                            Color32::WHITE,
                        );
                    }
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(4),
                        Stroke::new(
                            if is_selected { 1.5 } else { 1.0 },
                            if is_selected { p.accent } else { p.border_soft },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    if let Some(action) = media_tile_action(&asset.id, response.clicked()) {
                        app.selected_media_id = Some(asset.id.clone());
                        preview = Some(action);
                    }
                    response.context_menu(|ui| {
                        if ui.button("Tambah ke jadwal").clicked() {
                            add = Some(asset.id.clone());
                            ui.close();
                        }
                        if ui.button("Hapus media…").clicked() {
                            delete = Some(asset.id.clone());
                            ui.close();
                        }
                    });
                }
            });
        });
    if let Some(action) = preview {
        app.request(action);
    }
    if let Some(id) = add {
        app.request(AppAction::AddMedia(id));
    }
    if let Some(id) = delete {
        request_media_delete(app, id);
    }
}

fn request_media_delete(app: &mut NativeApp, id: String) {
    let usage = app
        .service_ref()
        .and_then(|service| service.media_usage_count(&id).ok())
        .unwrap_or(0);
    if usage > 0 {
        app.error(format!(
            "Media ini masih dipakai oleh {usage} item jadwal. Hapus item terkait terlebih dahulu."
        ));
        return;
    }
    if let Some(asset) = app.media_assets.iter().find(|asset| asset.id == id) {
        app.dialog = Dialog::ConfirmMediaDelete {
            id: id.clone(),
            name: asset.name.clone(),
        };
    }
}

fn background_columns(width: f32, tile_size: f32) -> usize {
    ((width / tile_size).floor() as usize).clamp(1, 9)
}

fn draw_background_grid(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    if let Some(primary) = app.selected_background_id.clone() {
        if !app.background_selection.contains(&primary) {
            app.background_selection = vec![primary.clone()];
            app.background_anchor = Some(primary);
        }
    }
    let has_selected = app.selected_background_id.is_some();
    let can_show = app
        .backgrounds
        .iter()
        .any(|bg| Some(&bg.id) == app.selected_background_id.as_ref() && !bg.missing);
    let mut edit = None;
    let mut global = None;
    let mut vj = None;
    let size_key = ui.make_persistent_id("background-thumbnail-size");
    let mut tile_size = ui
        .data(|data| data.get_temp::<f32>(size_key))
        .unwrap_or(105.0);
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut app.vj_one_click, "VJ sekali klik")
            .on_hover_text(
            "Klik thumbnail untuk langsung menayangkan Latar, termasuk saat belum ada slide Live.",
        );
        ui.spacing_mut().slider_width = 78.0;
        if ui
            .add(
                egui::Slider::new(&mut tile_size, 70.0..=170.0)
                    .show_value(false)
                    .text("Ukuran"),
            )
            .on_hover_text("Ukuran thumbnail Latar")
            .changed()
        {
            ui.data_mut(|data| data.insert_temp(size_key, tile_size));
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding = Vec2::new(7.0, 3.0);
        ui.spacing_mut().item_spacing.x = 5.0;
        if ui
            .add_enabled(has_selected, Button::new(RichText::new("Edit").size(10.5)))
            .on_hover_text("Edit latar terpilih")
            .disabled_hint("Pilih latar dulu.")
            .clicked()
        {
            edit = app.selected_background_id.clone();
        }
        if ui
            .add_enabled(
                has_selected,
                Button::new(RichText::new("Global").size(10.5)),
            )
            .on_hover_text("Jadikan latar global")
            .disabled_hint("Pilih latar dulu.")
            .clicked()
        {
            global = app.selected_background_id.clone();
        }
        if ui
            .add_enabled(can_show, Button::new(RichText::new("VJ").size(10.5)))
            .on_hover_text("Tayangkan Latar terpilih sekarang")
            .disabled_hint("Pilih Latar yang tersedia.")
            .clicked()
        {
            vj = app.selected_background_id.clone();
        }
        if ui
            .add_enabled(
                app.control.as_ref().is_some_and(|c| c.vj_active),
                Button::new(RichText::new("Reset VJ").size(10.5)),
            )
            .on_hover_text("Pulihkan Latar item atau akhiri Latar Live Mandiri")
            .disabled_hint("Tidak ada VJ aktif.")
            .clicked()
        {
            app.request(AppAction::ClearVj);
        }
        if app.background_selection.len() > 1 {
            let count = app.background_selection.len();
            if ui
                .add(
                    Button::new(
                        RichText::new(format!("Hapus ({count})"))
                            .size(10.5)
                            .color(p.danger),
                    )
                    .frame(false),
                )
                .on_hover_text("Hapus semua latar terpilih")
                .clicked()
            {
                app.dialog = Dialog::ConfirmBackgroundsDelete {
                    ids: app.background_selection.clone(),
                    count,
                };
            }
        }
    });
    if let Some(id) = edit {
        app.open_background_editor(Some(id));
    }
    if let Some(id) = global {
        app.request(AppAction::SetGlobalBackground(id));
    }
    if let Some(id) = vj {
        app.request(AppAction::SetVjBackground(id));
    }
    ui.add_space(3.0);
    let backgrounds = app.backgrounds.clone();
    let mut selected = None;
    let mut edit_id = None;
    let mut delete_id = None;
    let mut vj_id = None;
    let mut global_id = None;
    let available = (ui.available_width() - 6.0).max(80.0);
    let columns = background_columns(available, tile_size);
    let gap = 5.0;
    let tile_width = (available - gap * (columns as f32 - 1.0)) / columns as f32;
    let image_height = tile_width * 9.0 / 16.0;
    let tile_height = image_height + 17.0;
    egui::ScrollArea::vertical()
        .id_salt("dock-background-grid")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(gap, gap);
                for (index, background) in backgrounds.iter().enumerate() {
                    let multi_active = app.background_selection.len() > 1;
                    let is_selected = if multi_active {
                        app.background_selection.contains(&background.id)
                    } else {
                        app.selected_background_id.as_deref() == Some(background.id.as_str())
                    };
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::new(tile_width, tile_height), Sense::click());
                    if is_selected {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(4), p.selection);
                    } else if response.hovered() {
                        ui.painter()
                            .rect_filled(rect, CornerRadius::same(4), p.panel_alt);
                    }
                    let image_rect = Rect::from_min_size(
                        rect.min + Vec2::new(1.0, 1.0),
                        Vec2::new(tile_width - 2.0, image_height - 1.0),
                    );
                    let thumbnail = if ui.is_rect_visible(rect) {
                        background
                            .asset_id
                            .as_deref()
                            .and_then(|id| app.asset_thumbnail(ui.ctx(), id))
                    } else {
                        None
                    };
                    let asset_path = background
                        .stored_asset_path
                        .as_deref()
                        .or(background.asset_path.as_deref());
                    let texture = if background.kind == "image" {
                        thumbnail.or_else(|| {
                            asset_path.and_then(|path| app.images.texture(ui.ctx(), path))
                        })
                    } else {
                        thumbnail
                    };
                    if let Some(texture) = texture {
                        let dest = crate::assets::fit_rect(
                            image_rect,
                            crate::assets::texture_size(&texture),
                            "cover",
                        );
                        ui.painter_at(image_rect).image(
                            texture.id(),
                            dest,
                            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else if let Some(gradient) = &background.gradient {
                        let from = theme::parse_color(&gradient.from);
                        let to = theme::parse_color(&gradient.to);
                        let split = image_rect.center().y;
                        ui.painter().rect_filled(
                            Rect::from_min_max(image_rect.min, Pos2::new(image_rect.max.x, split)),
                            0.0,
                            from,
                        );
                        ui.painter().rect_filled(
                            Rect::from_min_max(Pos2::new(image_rect.min.x, split), image_rect.max),
                            0.0,
                            to,
                        );
                    } else {
                        let color = background
                            .color
                            .as_deref()
                            .map(theme::parse_color)
                            .unwrap_or(p.preview_bg);
                        ui.painter().rect_filled(image_rect, 0.0, color);
                        if background.kind == "video" {
                            ui.painter().text(
                                image_rect.center(),
                                Align2::CENTER_CENTER,
                                "▶",
                                FontId::new(18.0, FontFamily::Proportional),
                                p.live,
                            );
                        }
                    }
                    ui.painter().text(
                        Pos2::new(rect.center().x, rect.bottom() - 3.0),
                        Align2::CENTER_BOTTOM,
                        fit_text(
                            ui,
                            &background.name,
                            FontId::new(9.5, FontFamily::Proportional),
                            tile_width - 10.0,
                        ),
                        FontId::new(9.5, FontFamily::Proportional),
                        p.text,
                    );
                    if background.is_global_default {
                        ui.painter().text(
                            image_rect.right_top() + Vec2::new(-4.0, 4.0),
                            Align2::RIGHT_TOP,
                            "GLOBAL",
                            FontId::new(7.5, FontFamily::Proportional),
                            p.accent,
                        );
                    }
                    ui.painter().rect_stroke(
                        rect,
                        CornerRadius::same(4),
                        Stroke::new(
                            if is_selected { 1.5 } else { 1.0 },
                            if is_selected { p.accent } else { p.border_soft },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    if response.clicked() {
                        let modifiers = ui.input(|input| input.modifiers);
                        if modifiers.ctrl || modifiers.command {
                            if let Some(position) = app
                                .background_selection
                                .iter()
                                .position(|id| id == &background.id)
                            {
                                app.background_selection.remove(position);
                                if app.selected_background_id.as_deref()
                                    == Some(background.id.as_str())
                                {
                                    app.selected_background_id =
                                        app.background_selection.last().cloned();
                                }
                            } else {
                                app.background_selection.push(background.id.clone());
                                app.selected_background_id = Some(background.id.clone());
                            }
                            app.background_anchor = Some(background.id.clone());
                        } else if modifiers.shift {
                            let anchor = app
                                .background_anchor
                                .clone()
                                .unwrap_or_else(|| background.id.clone());
                            if let Some(anchor_index) =
                                backgrounds.iter().position(|other| other.id == anchor)
                            {
                                let (start, end) = if anchor_index <= index {
                                    (anchor_index, index)
                                } else {
                                    (index, anchor_index)
                                };
                                app.background_selection = backgrounds[start..=end]
                                    .iter()
                                    .map(|other| other.id.clone())
                                    .collect();
                            } else {
                                app.background_selection = vec![background.id.clone()];
                            }
                            app.background_anchor = Some(anchor);
                            app.selected_background_id = Some(background.id.clone());
                        } else {
                            app.background_selection = vec![background.id.clone()];
                            app.background_anchor = Some(background.id.clone());
                            app.selected_background_id = Some(background.id.clone());
                            selected = Some(background.id.clone());
                            if app.vj_one_click && !background.missing {
                                vj_id = Some(background.id.clone());
                            }
                        }
                    }
                    response.context_menu(|ui| {
                        if app.background_selection.len() > 1
                            && app.background_selection.contains(&background.id)
                        {
                            let count = app.background_selection.len();
                            if ui
                                .button(format!("Hapus {count} latar terpilih…"))
                                .clicked()
                            {
                                app.dialog = Dialog::ConfirmBackgroundsDelete {
                                    ids: app.background_selection.clone(),
                                    count,
                                };
                                ui.close();
                            }
                            ui.separator();
                        }
                        if ui
                            .add_enabled(!background.missing, Button::new("Pakai sebagai VJ Live"))
                            .disabled_hint("Berkas Latar hilang.")
                            .clicked()
                        {
                            vj_id = Some(background.id.clone());
                            ui.close();
                        }
                        if ui.button("Jadikan global").clicked() {
                            global_id = Some(background.id.clone());
                            ui.close();
                        }
                        if ui.button("Edit latar…").clicked() {
                            edit_id = Some(background.id.clone());
                            ui.close();
                        }
                        if ui.button("Hapus latar…").clicked() {
                            delete_id = Some(background.id.clone());
                            ui.close();
                        }
                    });
                }
            });
        });
    if let Some(id) = selected {
        app.selected_background_id = Some(id);
    }
    if let Some(id) = edit_id {
        app.open_background_editor(Some(id));
    }
    if let Some(id) = delete_id {
        app.open_delete_background_confirm(id);
    }
    if let Some(id) = vj_id {
        app.request(AppAction::SetVjBackground(id));
    }
    if let Some(id) = global_id {
        app.request(AppAction::SetGlobalBackground(id));
    }
}

fn output_status(name: &str, open: bool) -> String {
    format!("{name} {}", if open { "aktif" } else { "nonaktif" })
}

fn draw_status(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.operator;
    ui.horizontal(|ui| {
        for (name, open, monitor) in [
            (
                "Audiens",
                app.audience_open,
                app.audience_monitor.as_deref(),
            ),
            ("Panggung", app.stage_open, app.stage_monitor.as_deref()),
        ] {
            let status = ui.label(
                RichText::new(output_status(name, open))
                    .size(11.0)
                    .color(if open { p.ok } else { p.muted }),
            );
            if let Some(screen) = app.monitor_for_key(monitor) {
                status.on_hover_text(&screen.name);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(chrono::Local::now().format("%H:%M:%S").to_string())
                    .size(11.0)
                    .monospace()
                    .color(p.muted),
            );
        });
    });
}

fn paint_audio_placeholder(
    ui: &Ui,
    rect: Rect,
    title: &str,
    duration_ms: Option<i64>,
    palette: &crate::theme::Palette,
) {
    let width = (rect.width() * 0.62).clamp(220.0, 460.0);
    let height = (rect.height() * 0.34).clamp(88.0, 168.0);
    let card = Rect::from_center_size(rect.center(), Vec2::new(width, height));
    let p = *palette;
    ui.painter()
        .rect_filled(card, CornerRadius::same(8), p.panel_alt);
    ui.painter().rect_stroke(
        card,
        CornerRadius::same(8),
        Stroke::new(1.0, p.border),
        egui::StrokeKind::Inside,
    );
    let icon_center = Pos2::new(card.left() + height * 0.42, card.center().y);
    ui.painter()
        .circle_filled(icon_center, height * 0.26, p.accent_soft);
    ui.painter().text(
        icon_center,
        Align2::CENTER_CENTER,
        "♪",
        FontId::new(height * 0.32, FontFamily::Proportional),
        p.accent,
    );
    let text_left = card.left() + height * 0.78;
    ui.painter().text(
        Pos2::new(text_left, card.center().y - height * 0.10),
        Align2::LEFT_CENTER,
        fit_text(
            ui,
            title,
            FontId::new((height * 0.14).clamp(13.0, 20.0), FontFamily::Proportional),
            card.right() - text_left - 10.0,
        ),
        FontId::new((height * 0.14).clamp(13.0, 20.0), FontFamily::Proportional),
        p.text,
    );
    ui.painter().text(
        Pos2::new(text_left, card.center().y + height * 0.18),
        Align2::LEFT_CENTER,
        format!(
            "AUDIO  •  {}",
            duration_ms
                .map(format_time)
                .unwrap_or_else(|| "--:--".into())
        ),
        FontId::new((height * 0.10).clamp(10.0, 14.0), FontFamily::Proportional),
        p.muted,
    );
}

#[allow(clippy::too_many_arguments)]
fn media_transport(
    app: &mut NativeApp,
    ui: &mut Ui,
    label: &str,
    meta: &str,
    status: &str,
    volume: f32,
    muted: bool,
    error: Option<&str>,
    duration_ms: Option<i64>,
    attached_audio: bool,
) {
    let p = app.theme.operator;
    let player = if attached_audio {
        app.live_audio.as_ref()
    } else {
        app.live_media.as_ref()
    };
    let position = player.map(|p| p.position_ms).unwrap_or(0);
    let duration = player.and_then(|p| p.duration_ms).or(duration_ms);
    Frame::NONE
        .fill(p.panel_alt)
        .stroke(Stroke::new(1.0, p.border_soft))
        .corner_radius(4.0)
        .inner_margin(Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let play_label = if error.is_some() {
                    "↻"
                } else if status == "playing" {
                    "⏸"
                } else {
                    "▶"
                };
                if ui
                    .add(Button::new(RichText::new(play_label).size(12.0)).frame(false))
                    .on_hover_text(if status == "playing" {
                        "Jeda"
                    } else if error.is_some() {
                        "Coba lagi"
                    } else {
                        "Putar"
                    })
                    .clicked()
                {
                    if attached_audio {
                        app.toggle_live_audio();
                    } else {
                        app.toggle_live_media();
                    }
                }
                if ui
                    .add(Button::new(RichText::new("■").size(11.0)).frame(false))
                    .on_hover_text("Stop dan kembali ke awal")
                    .clicked()
                {
                    if attached_audio {
                        app.stop_live_audio();
                    } else {
                        app.stop_live_media();
                    }
                }
                ui.label(RichText::new(label).size(9.5).strong().color(p.accent));
                ui.label(RichText::new(truncate(meta, 18)).size(9.5).color(p.muted));
                if let Some(error) = error {
                    ui.label(RichText::new("!").size(10.0).strong().color(p.danger))
                        .on_hover_text(error);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .selectable_label(
                            muted,
                            RichText::new("M").size(9.5).color(if muted {
                                p.warning
                            } else {
                                p.muted
                            }),
                        )
                        .on_hover_text("Mute")
                        .clicked()
                    {
                        if attached_audio {
                            app.set_live_audio_volume(volume, !muted);
                        } else {
                            app.set_live_media_volume(volume, !muted);
                        }
                    }
                    ui.spacing_mut().slider_width = 52.0;
                    let mut next_volume = volume;
                    if ui
                        .add(egui::Slider::new(&mut next_volume, 0.0..=1.0).show_value(false))
                        .changed()
                    {
                        if attached_audio {
                            app.set_live_audio_volume(next_volume, muted);
                        } else {
                            app.set_live_media_volume(next_volume, muted);
                        }
                    }
                    ui.label(
                        RichText::new(format!(
                            "{} / {}",
                            format_time(position),
                            duration.map(format_time).unwrap_or_else(|| "--:--".into())
                        ))
                        .size(9.5)
                        .monospace()
                        .color(p.muted),
                    );
                });
            });
        });
}

fn format_time(ms: i64) -> String {
    let total = (ms.max(0) / 1000) as u64;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn item_badge(item: &ScheduleItem) -> (&'static str, Color32) {
    match item.item_type.as_str() {
        "song" => ("L", Color32::from_rgb(0x7d, 0xa8, 0xff)),
        "scripture" => ("A", Color32::from_rgb(0xf0, 0xa5, 0x3c)),
        "media" => ("M", Color32::from_rgb(0x59, 0xc9, 0x9b)),
        "logo" => ("◎", Color32::from_rgb(0xc9, 0x9b, 0xff)),
        _ => ("■", Color32::from_rgb(0x9a, 0xa7, 0xb8)),
    }
}

fn item_type_label(item_type: &str) -> &'static str {
    match item_type {
        "song" => "Lagu",
        "scripture" => "Ayat",
        "media" => "Media",
        "logo" => "Logo",
        _ => "Blank",
    }
}

fn fit_text(ui: &Ui, value: &str, font: FontId, max_width: f32) -> String {
    let value = value.trim();
    if value.is_empty() {
        return String::new();
    }
    if max_width <= 12.0 {
        return "…".into();
    }
    let full = ui
        .painter()
        .layout_no_wrap(value.to_owned(), font.clone(), Color32::WHITE);
    if full.size().x <= max_width {
        return value.to_owned();
    }
    let chars: Vec<char> = value.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    while low < high {
        let mid = (low + high).div_ceil(2);
        let candidate = format!("{}…", chars[..mid].iter().collect::<String>());
        let width = ui
            .painter()
            .layout_no_wrap(candidate, font.clone(), Color32::WHITE)
            .size()
            .x;
        if width <= max_width {
            low = mid;
        } else {
            high = mid.saturating_sub(1);
        }
    }
    format!("{}…", chars[..low].iter().collect::<String>())
}

fn truncate(value: &str, limit: usize) -> String {
    let mut text: String = value.chars().take(limit).collect();
    if value.chars().count() > limit {
        text.push('…');
    }
    text.replace('\n', " ")
}

fn import_bible_file(app: &mut NativeApp) {
    if let Some(path) =
        platform::pick_file("Impor teks Alkitab JSON", "Teks Alkitab JSON", &["json"])
    {
        app.dialog = Dialog::ImportBible {
            path: path.display().to_string(),
            confirmed: false,
            error: None,
        };
    }
}

fn default_schedule_title() -> String {
    format!("Ibadah {}", chrono::Local::now().format("%d-%m-%Y"))
}

fn default_service_date() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_status_shows_visibility_without_monitor_details() {
        assert_eq!(output_status("Audiens", true), "Audiens aktif");
        assert_eq!(output_status("Panggung", false), "Panggung nonaktif");
    }

    #[test]
    fn live_slide_grid_shows_eleven_slides_in_three_rows_at_reference_width() {
        assert_eq!(11_usize.div_ceil(live_slide_columns(535.0)), 3);
        assert_eq!(live_slide_columns(300.0), 3);
        assert!(live_slide_columns(160.0) >= 1);
    }

    #[test]
    fn compact_thumbnail_grid_shows_more_choices_with_room_to_spare() {
        assert_eq!(background_columns(640.0, 105.0), 6);
        assert_eq!(background_columns(640.0, 70.0), 9);
        assert_eq!(background_columns(640.0, 170.0), 3);
        assert_eq!(background_columns(80.0, 170.0), 1);
    }

    #[test]
    fn background_grid_keeps_three_tiles_in_a_compact_live_panel() {
        assert_eq!(background_columns(320.0, 105.0), 3);
        assert_eq!(background_columns(460.0, 105.0), 4);
    }

    #[test]
    fn verse_chorus_and_bridge_have_distinct_markers_in_both_themes() {
        for palette in [theme::Palette::dark(), theme::Palette::light()] {
            let verse = section_color("verse", &palette);
            let chorus = section_color("chorus", &palette);
            let bridge = section_color("bridge", &palette);
            assert_ne!(verse, chorus);
            assert_ne!(verse, bridge);
            assert_ne!(chorus, bridge);
            assert_eq!(section_color("custom", &palette), palette.muted);
        }
    }

    #[test]
    fn live_list_and_bottom_panel_share_the_window_at_supported_scales() {
        for height in [320.0, 420.0, 620.0] {
            let (min, default, max) = live_panel_sizes(height);
            assert!(min <= default && default <= max);
            assert!(default >= height * 0.45);
            assert!(height - max >= height * 0.30);
        }
    }

    #[test]
    fn media_preview_activates_on_the_first_click() {
        assert!(matches!(
            media_tile_action("video-b", true),
            Some(AppAction::PreviewMedia(id)) if id == "video-b"
        ));
        assert!(media_tile_action("video-b", false).is_none());
    }

    #[test]
    fn live_dock_starts_on_monitor() {
        assert!(matches!(LiveBrowserTab::default(), LiveBrowserTab::Monitor));
    }
}

#[test]
fn recovery_menu_requires_a_click_on_a_destination_then_confirmation() {
    exercise_recovery_menu(false);
    exercise_recovery_menu(true);
}

#[cfg(test)]
fn exercise_recovery_menu(primary: bool) {
    use crate::app::AudienceRecovery;
    let ctx = egui::Context::default();
    let mut recovery = AudienceRecovery {
        pending: true,
        ..Default::default()
    };
    let display = worship_core::models::MonitorInfo {
        key: "A".into(),
        name: "Proyektor".into(),
        width: 1280,
        height: 720,
        x: 1280,
        y: 0,
        scale_factor: 1.0,
        is_primary: primary,
    };
    let mut frame = |events: Vec<egui::Event>| {
        let mut confirmed = false;
        let mut frame_output = ctx.run_ui(
            egui::RawInput {
                events,
                ..Default::default()
            },
            |ui| {
                confirmed = recovery_controls(ui, &mut recovery, std::slice::from_ref(&display));
            },
        );
        frame_output.textures_delta.clear();
        confirmed
    };
    let click = |y| {
        let pos = egui::pos2(40.0, y);
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ]
    };
    assert!(!frame(vec![]));
    assert!(!frame(click(30.0)));
    assert!(!frame(click(9.0)));
    assert!(!frame(vec![]));
    if primary {
        assert!(!frame(click(52.0)));
        assert!(!frame(click(30.0)));
        assert!(!frame(vec![]));
        assert!(frame(click(52.0)));
    } else {
        assert!(frame(click(30.0)));
    }
}
