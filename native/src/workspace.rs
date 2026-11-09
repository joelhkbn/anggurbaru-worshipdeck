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
use worship_core::presentation::OutputMode;
use worship_core::presentation::{
    is_resource_preview_id, resource_media_preview_id, resource_scripture_preview_id,
    resource_song_preview_id,
};
use worship_core::scripture::BibleChapterView;

pub fn draw(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
    let epoch = app.layout_epoch;
    let locked = app.settings.layout_locked;
    egui::Panel::top("chrome")
        .frame(
            Frame::NONE
                .fill(p.bg)
                .inner_margin(Margin::symmetric(10, 4)),
        )
        .show(ui, |ui| draw_chrome(app, ui));
    egui::Panel::bottom("status")
        .exact_size(27.0)
        .frame(
            Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border_soft))
                .inner_margin(Margin::symmetric(10, 2)),
        )
        .show(ui, |ui| draw_status(app, ui));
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
    egui::Panel::right(egui::Id::unique(("workspace-live", epoch)))
        .resizable(!locked)
        .show_separator_line(true)
        .default_size(340.0)
        .min_size(300.0)
        .max_size(500.0)
        .frame(
            Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border_soft))
                .inner_margin(Margin::same(10)),
        )
        .show(ui, |ui| draw_live(app, ui));
    egui::CentralPanel::default()
        .frame(
            Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border_soft))
                .inner_margin(Margin::same(10)),
        )
        .show(ui, |ui| draw_preview(app, ui));
}

fn draw_chrome(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
    ui.horizontal(|ui| {
        ui.style_mut().visuals.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        ui.style_mut().visuals.widgets.inactive.bg_fill = Color32::TRANSPARENT;
        ui.style_mut().visuals.widgets.inactive.bg_stroke = Stroke::NONE;
        ui.label(
            RichText::new("◆ ANGGUR BARU")
                .strong()
                .color(p.accent)
                .size(13.0),
        );
        ui.add_space(6.0);
        ui.separator();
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
                app.live_browser_tab = LiveBrowserTab::Media;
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
                app.live_browser_tab = LiveBrowserTab::Media;
                ui.close();
            }
        });
        ui.menu_button("Live", |ui| {
            let has_live = app.control.as_ref().is_some_and(|c| c.live.is_some());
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
                .add_enabled(has_live, Button::new("Slide berikutnya"))
                .disabled_hint(NEED_LIVE)
                .clicked()
            {
                app.request(AppAction::NextSlide);
                ui.close();
            }
            if ui
                .add_enabled(has_live, Button::new("Slide sebelumnya"))
                .disabled_hint(NEED_LIVE)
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
                .add_enabled(has_live, Button::new("Clear text"))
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
                app.audience_open = !app.audience_open;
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
        ui.menu_button("Alat", |ui| {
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
            if ui.button("Pintasan papan tuts…").clicked() {
                app.dialog = Dialog::Shortcuts;
                ui.close();
            }
            if ui.button("Tentang").clicked() {
                app.dialog = Dialog::About;
                ui.close();
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(chrono::Local::now().format("%H:%M").to_string())
                    .monospace()
                    .color(p.muted),
            );
            ui.label(RichText::new("ANGGUR BARU 2.0").small().color(p.faint));
        });
    });
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        if toolbar_button(ui, "▦", "Jadwal baru", true, "").clicked() {
            app.dialog = Dialog::NewSchedule(NewScheduleForm {
                title: default_schedule_title(),
                service_date: default_service_date(),
                operator: String::new(),
                notes: String::new(),
            });
        }
        if toolbar_button(ui, "▤", "Buka jadwal", true, "").clicked() {
            app.dirty_schedules = true;
            app.dialog = Dialog::Schedules;
        }
        if toolbar_button(
            ui,
            "⤓",
            "Simpan jadwal (Ctrl+S)",
            app.schedule.is_some(),
            NEED_SCHEDULE,
        )
        .clicked()
        {
            app.request(AppAction::SaveSchedule);
        }
        ui.separator();
        if toolbar_button(
            ui,
            "♪",
            "Tambah lagu terpilih ke jadwal",
            app.schedule.is_some() && app.selected_song_id.is_some(),
            if app.schedule.is_some() {
                "Pilih lagu di katalog dulu."
            } else {
                NEED_SCHEDULE
            },
        )
        .clicked()
        {
            app.resource_tab = ResourceTab::Songs;
            if let Some(id) = app.selected_song_id.clone() {
                app.request(AppAction::AddSong(id));
            }
        }
        if toolbar_button(
            ui,
            "✝",
            "Buka Alkitab / tambah ayat",
            app.schedule.is_some(),
            NEED_SCHEDULE,
        )
        .clicked()
        {
            app.resource_tab = ResourceTab::Scriptures;
        }
        if toolbar_button(
            ui,
            "▶",
            "Buka browser Media",
            app.schedule.is_some(),
            NEED_SCHEDULE,
        )
        .clicked()
        {
            app.live_browser_tab = LiveBrowserTab::Media;
        }
        if toolbar_button(
            ui,
            "✓",
            "Periksa konsistensi jadwal",
            app.schedule.is_some(),
            NEED_SCHEDULE,
        )
        .clicked()
        {
            app.request(AppAction::CheckSchedule);
        }
        if toolbar_button(ui, "!", "Pusat alert", true, "").clicked() {
            app.open_alert_center();
        }
        if toolbar_button(ui, "▧", "Buka browser Latar", true, "").clicked() {
            app.live_browser_tab = LiveBrowserTab::Backgrounds;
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
            // A disabled button must not keep the accent fill, or it still looks
            // clickable while doing nothing.
            let (go_fill, go_text) = if can_go_live {
                (app.theme.palette.accent, Color32::BLACK)
            } else {
                (app.theme.palette.panel_alt, app.theme.palette.muted)
            };
            if ui
                .add_enabled(
                    can_go_live,
                    Button::new(RichText::new("GO LIVE").strong().color(go_text))
                        .fill(go_fill)
                        .corner_radius(4.0),
                )
                .on_hover_text("Tayangkan item Preview ke Live (F5)")
                .disabled_hint("Belum ada item siap di Preview. Pilih item jadwal atau ayat dulu.")
                .clicked()
            {
                app.request(AppAction::GoLive);
            }
        });
    });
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
        Button::new(RichText::new(icon).size(15.0))
            .min_size(Vec2::new(28.0, 24.0))
            .frame(false),
    )
    .on_hover_text(tooltip)
    .disabled_hint(disabled_reason)
}

fn mode_button(ui: &mut Ui, label: &str, active: bool, enabled: bool) -> egui::Response {
    let fill = if active {
        Color32::from_rgb(0x7a, 0x2d, 0x24)
    } else {
        Color32::TRANSPARENT
    };
    ui.add_enabled(
        enabled,
        Button::new(RichText::new(label).size(12.0))
            .fill(fill)
            .stroke(Stroke::new(1.0, Color32::TRANSPARENT)),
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
    let p = app.theme.palette;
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
            .show(ui, |ui| draw_schedule(app, ui));
        egui::CentralPanel::default()
            .frame(
                Frame::NONE
                    .fill(p.panel)
                    .stroke(Stroke::new(1.0, p.border_soft))
                    .inner_margin(Margin::same(8)),
            )
            .show(ui, |ui| draw_resources(app, ui));
    });
}

fn draw_schedule(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
    ui.horizontal(|ui| {
        ui.label(RichText::new("JADWAL").small().strong().color(p.accent));
        let schedule_info = app.schedule.as_ref().map(|schedule| {
            (
                truncate(&schedule.title, 18),
                schedule.title.clone(),
                schedule.is_draft,
            )
        });
        if let Some((short_title, full_title, draft)) = schedule_info {
            ui.add_space(4.0);
            ui.label(RichText::new(short_title).strong().color(p.text))
                .on_hover_text(full_title);
            let saved = ui
                .add(
                    egui::Label::new(
                        RichText::new(if draft {
                            "● Belum disimpan"
                        } else {
                            "✓ Tersimpan"
                        })
                        .size(9.5)
                        .color(if draft { p.warning } else { p.ok }),
                    )
                    .sense(Sense::click()),
                )
                .on_hover_text(if draft {
                    "Klik untuk menyimpan jadwal (Ctrl+S)"
                } else {
                    "Jadwal sudah ditandai tersimpan"
                });
            if draft && saved.clicked() {
                app.request(AppAction::SaveSchedule);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(
                    app.schedule.is_some(),
                    Button::new(RichText::new("+").size(15.0)).frame(false),
                )
                .on_hover_text("Tambah resource ke jadwal")
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.resource_tab = ResourceTab::Songs;
            }
            if ui
                .add_enabled(
                    app.schedule.is_some(),
                    Button::new(RichText::new("✓").size(12.0)).frame(false),
                )
                .on_hover_text("Periksa konsistensi jadwal")
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.request(AppAction::CheckSchedule);
            }
            if ui
                .add_enabled(
                    app.schedule.is_some(),
                    Button::new(RichText::new("i").size(12.0)).frame(false),
                )
                .on_hover_text("Info jadwal")
                .disabled_hint(NEED_SCHEDULE)
                .clicked()
            {
                app.open_schedule_info();
            }
            if ui
                .add_enabled(
                    app.selected_item_id.is_some(),
                    Button::new(RichText::new("▶").size(12.0)).frame(false),
                )
                .on_hover_text("Muat item terpilih ke Preview")
                .disabled_hint(NEED_ITEM)
                .clicked()
            {
                if let Some(id) = app.selected_item_id.clone() {
                    app.request(AppAction::PreviewItem(id));
                }
            }
        });
    });
    ui.add_space(4.0);
    let Some(schedule) = app.schedule.clone() else {
        ui.add_space(26.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Belum ada jadwal terbuka")
                    .size(15.0)
                    .color(p.muted),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new("Buat jadwal baru atau buka jadwal yang sudah ada.")
                    .small()
                    .color(p.faint),
            );
            ui.add_space(12.0);
            if ui.button("Buat jadwal baru").clicked() {
                app.dialog = Dialog::NewSchedule(NewScheduleForm {
                    title: default_schedule_title(),
                    service_date: default_service_date(),
                    operator: String::new(),
                    notes: String::new(),
                });
            }
            if ui.button("Buka jadwal").clicked() {
                app.dirty_schedules = true;
                app.dialog = Dialog::Schedules;
            }
        });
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
            if schedule.items.is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Jadwal ini kosong").color(p.muted));
                    ui.label(
                        RichText::new("Tambahkan lagu, ayat, atau media dari katalog di bawah.")
                            .small()
                            .color(p.faint),
                    );
                });
            }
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
                    ui.allocate_exact_size(Vec2::new(width, 50.0), Sense::click());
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
                        rect.width() - 62.0,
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
                    Pos2::new(rect.left() + 44.0, rect.center().y + 13.0),
                    Align2::LEFT_CENTER,
                    fit_text(
                        ui,
                        &subtitle,
                        FontId::new(10.5, FontFamily::Proportional),
                        rect.width() - 62.0,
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
    let p = app.theme.palette;
    let count = match app.resource_tab {
        ResourceTab::Songs => app.songs.len(),
        ResourceTab::Scriptures => app.bible_versions.len(),
    };
    let mut requested: Option<ResourceTab> = None;
    ui.horizontal(|ui| {
        let tab_width = ((ui.available_width() - 64.0) / 2.0).max(64.0);
        for (tab, label) in [
            (ResourceTab::Songs, "Lagu"),
            (ResourceTab::Scriptures, "Alkitab"),
        ] {
            let selected = app.resource_tab == tab;
            let response = ui.add_sized(
                [tab_width, 23.0],
                Button::new(RichText::new(label).size(12.0).color(if selected {
                    Color32::BLACK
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
            ui.label(RichText::new(format!("{count}")).size(10.0).color(p.faint));
        });
    });
    if let Some(tab) = requested {
        app.resource_tab = tab;
    }
    ui.add_space(4.0);
    match app.resource_tab {
        ResourceTab::Songs => draw_songs(app, ui),
        ResourceTab::Scriptures => draw_scriptures(app, ui),
    }
}

fn draw_songs(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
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
    let mut selected: Option<String> = None;
    let mut add: Option<String> = None;
    let mut preview_double: Option<String> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if songs.is_empty() {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Belum ada lagu").color(p.muted));
                    ui.label(
                        RichText::new("Impor lagu atau buat lagu baru dari menu Lagu.")
                            .small()
                            .color(p.faint),
                    );
                    ui.add_space(6.0);
                    if ui.button("Impor dari EasyWorship 2009…").clicked() {
                        app.dialog = Dialog::EasyWorshipImport(EasyWorshipImportForm::new());
                    }
                });
            }
            for song in &songs {
                let is_selected = app.selected_song_id.as_deref() == Some(song.id.as_str());
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 43.0), Sense::click());
                if is_selected {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(4), p.selection);
                } else if response.hovered() {
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(4), p.panel_alt);
                }
                ui.painter().text(
                    Pos2::new(rect.left() + 8.0, rect.center().y - 2.0),
                    Align2::LEFT_BOTTOM,
                    fit_text(
                        ui,
                        &song.title,
                        FontId::new(12.5, FontFamily::Proportional),
                        rect.width() - 46.0,
                    ),
                    FontId::new(12.5, FontFamily::Proportional),
                    p.text,
                );
                let author = song.author.as_deref().unwrap_or("Tanpa penulis");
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
                if response.clicked() {
                    selected = Some(song.id.clone());
                }
                if response.double_clicked() {
                    selected = Some(song.id.clone());
                    preview_double = Some(song.id.clone());
                }
                response.context_menu(|ui| {
                    if ui.button("Tambah ke jadwal").clicked() {
                        add = Some(song.id.clone());
                        ui.close();
                    }
                });
            }
        });
    if let Some(id) = selected {
        app.selected_song_id = Some(id);
    }
    if let Some(id) = add {
        app.request(AppAction::AddSong(id));
    }
    if let Some(id) = preview_double {
        let current = app
            .control
            .as_ref()
            .and_then(|control| control.preview.as_ref())
            .map(|view| view.item_id.clone());
        let go_live = current.as_deref() == Some(resource_song_preview_id(&id).as_str());
        let key = format!("song:{id}");
        if go_live || app.allow_resource_double_click(&key) {
            app.request(if go_live {
                AppAction::GoLive
            } else {
                AppAction::PreviewSong(id)
            });
        }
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
    let p = app.theme.palette;
    if app.bible_versions.is_empty() {
        egui::ScrollArea::vertical()
            .id_salt("scripture-empty")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Belum ada versi Alkitab").color(p.muted));
                    ui.label(
                        RichText::new("Impor paket AYT/WEB bawaan atau berkas JSON berlisensi.")
                            .small()
                            .color(p.faint),
                    );
                    ui.add_space(8.0);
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
        if view.query.is_some() {
            ui.label(
                RichText::new("• kata kunci disorot")
                    .size(9.0)
                    .color(p.muted),
            );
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
    let p = app.theme.palette;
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
                    Color32::BLACK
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

fn draw_bible_chapter(
    app: &mut NativeApp,
    ui: &mut Ui,
    view: &BibleChapterView,
    p: &theme::Palette,
) {
    let selected = app.scripture_selected.clone();
    let scroll_to = app.scripture_scroll_to.take();
    let current_preview_id = app
        .control
        .as_ref()
        .and_then(|control| control.preview.as_ref())
        .map(|preview| preview.item_id.clone());
    let modifiers = ui.input(|input| input.modifiers);
    let mut clicked: Option<(i64, bool, bool)> = None;
    let mut activate: Option<i64> = None;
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
                            ui.label(
                                RichText::new(verse.verse.to_string())
                                    .size(9.0)
                                    .color(if is_selected { p.accent } else { p.faint }),
                            );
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
                        .add(egui::Label::new(job).wrap().selectable(true))
                        .on_hover_text(
                            "Klik: pilih ayat · klik ayat bersebelahan: gabung \
                             (mis. 1-2) · Shift+klik: rentang · Ctrl+klik: tambah/hapus · \
                             klik dua kali: Pratinjau, sekali lagi: Live",
                        );
                    if response.double_clicked() {
                        activate = Some(verse.verse);
                    } else if response.clicked() {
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
    }
    if let Some(verse) = activate {
        app.activate_scripture_verse(verse);
        if let Some(result) = app.scripture_result.clone() {
            let key = resource_scripture_preview_id(&result.version_id, &result.reference);
            let go_live = current_preview_id.as_deref() == Some(key.as_str());
            if go_live || app.allow_resource_double_click(&key) {
                app.request(if go_live {
                    AppAction::GoLive
                } else {
                    AppAction::PreviewScripture
                });
            }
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

fn draw_preview(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
    let control = app.control.clone();
    let preview = control.as_ref().and_then(|c| c.preview.clone());
    let compact_header = ui.available_width() < 360.0;
    ui.horizontal(|ui| {
        ui.label(RichText::new("PREVIEW").small().strong().color(p.blue));
        if let Some(view) = &preview {
            ui.add_space(5.0);
            if compact_header {
                ui.label(
                    RichText::new(format!("{} / {}", view.slide_index + 1, view.slide_count))
                        .small()
                        .color(p.muted),
                );
            } else {
                let title_width = (ui.available_width() - 100.0).max(48.0);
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
            ui.add(egui::Label::new(RichText::new(&view.title).strong().color(p.text)).wrap())
                .on_hover_text(&view.title);
        }
    }
    ui.add_space(5.0);

    let Some(view) = preview else {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Pilih item jadwal untuk mulai Preview").color(p.muted));
                ui.label(
                    RichText::new(
                        "Klik item jadwal untuk memuat ke Preview; klik ganda untuk Go Live.",
                    )
                    .small()
                    .color(p.faint),
                );
            });
        });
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
                    .id_salt("preview-slides")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (index, summary) in slides.iter().enumerate() {
                            let selected = index == view.slide_index;
                            let text_width = (ui.available_width() - 20.0).max(20.0);
                            let label_text = if summary.tag_label.is_empty() {
                                format!("Slide {}", index + 1)
                            } else {
                                summary.tag_label.clone()
                            };
                            let line_text = summary.preview.replace('\n', " ");
                            let label_font = FontId::new(10.0, FontFamily::Proportional);
                            let line_font = FontId::new(11.5, FontFamily::Proportional);
                            let label_color = if selected { p.accent } else { p.blue };
                            let line_color = if selected { p.text } else { p.muted };
                            let mut label_job = egui::text::LayoutJob::simple(
                                label_text,
                                label_font,
                                label_color,
                                text_width,
                            );
                            label_job.wrap.max_rows = 1;
                            label_job.wrap.break_anywhere = true;
                            let label_galley = ui.painter().layout_job(label_job);
                            let mut line_job = egui::text::LayoutJob::simple(
                                line_text, line_font, line_color, text_width,
                            );
                            line_job.wrap.max_rows = 4;
                            let line_galley = ui.painter().layout_job(line_job);
                            let row_height =
                                (label_galley.size().y + line_galley.size().y + 12.0).max(44.0);
                            let (rect, response) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), row_height),
                                Sense::click(),
                            );
                            if selected {
                                ui.painter()
                                    .rect_filled(rect, CornerRadius::same(3), p.selection);
                                ui.painter().rect_filled(
                                    Rect::from_min_size(rect.min, Vec2::new(3.0, rect.height())),
                                    1.0,
                                    p.accent,
                                );
                            } else if response.hovered() {
                                ui.painter()
                                    .rect_filled(rect, CornerRadius::same(3), p.panel);
                            }
                            ui.painter().galley(
                                rect.left_top() + Vec2::new(10.0, 5.0),
                                label_galley.clone(),
                                label_color,
                            );
                            ui.painter().galley(
                                rect.left_top()
                                    + Vec2::new(10.0, 5.0 + label_galley.size().y + 2.0),
                                line_galley,
                                line_color,
                            );
                            if response.clicked() {
                                if let Some(service) = app.service_ref() {
                                    let _ = service.preview_slide(index);
                                    app.refresh_snapshot();
                                }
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
                    &app.theme.palette,
                );
            }
        });
}

fn preview_poster(
    app: &mut NativeApp,
    ctx: &egui::Context,
    path: &str,
) -> Option<egui::TextureHandle> {
    let thumbnail = app
        .media_assets
        .iter()
        .find(|asset| {
            asset.path == path
                || asset.managed_path.as_deref() == Some(path)
                || asset.source_path.as_deref() == Some(path)
        })
        .and_then(|asset| asset.thumbnail_path.clone())?;
    app.images.texture(ctx, &thumbnail)
}

fn draw_live(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
    let height = ui.available_height();
    let locked = app.settings.layout_locked;
    let epoch = app.layout_epoch;
    let stage_need = ui.available_width() * 9.0 / 16.0 + 128.0;
    let max_stage = (height - 160.0).max(300.0);
    let default_stage = (height * 0.62).max(stage_need).clamp(280.0, max_stage);
    egui::Panel::top(egui::Id::unique(("live-stage-section", epoch)))
        .resizable(!locked)
        .show_separator_line(true)
        .default_size(default_stage)
        .min_size(260.0)
        .max_size(max_stage)
        .frame(Frame::NONE.stroke(Stroke::new(1.0, p.border_soft)))
        .show(ui, |ui| draw_live_stage(app, ui));
    egui::CentralPanel::default()
        .frame(Frame::NONE)
        .show(ui, |ui| draw_live_browser(app, ui));
}

fn layar_menu(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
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
    let response = ui.menu_button(RichText::new("Layar ▾").size(11.0), |ui| {
        ui.set_min_width(250.0);
        ui.label(
            RichText::new(format!("AUDIENS · {audience_monitor}"))
                .small()
                .color(p.faint),
        );
        let mut audience_open = app.audience_open;
        if ui
            .checkbox(&mut audience_open, "Tampilkan output (F7)")
            .changed()
        {
            app.audience_open = audience_open;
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
    });
    response
        .response
        .on_hover_text("Tampilkan output dan atur mode layar");
}

fn draw_live_stage(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
    let control = app.control.clone();
    let live = control.as_ref().and_then(|c| c.live.clone());
    let mode = control
        .as_ref()
        .map(|c| c.mode)
        .unwrap_or(OutputMode::Normal);
    let alert = control.as_ref().and_then(|c| c.alert.clone());
    ui.horizontal(|ui| {
        ui.label(RichText::new("LIVE").small().strong().color(p.live));
        Frame::NONE
            .fill(if live.is_some() { p.live } else { p.raised })
            .corner_radius(3.0)
            .inner_margin(Margin::symmetric(7, 2))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(if live.is_some() { "● LIVE" } else { "SIAP" })
                        .size(10.0)
                        .strong()
                        .color(if live.is_some() {
                            Color32::WHITE
                        } else {
                            p.muted
                        }),
                );
            });
        if control.as_ref().is_some_and(|c| c.vj_active) {
            ui.label(RichText::new("VJ").small().strong().color(p.accent))
                .on_hover_text("Latar VJ aktif menimpa latar item");
        }
        if mode != OutputMode::Normal {
            ui.label(
                RichText::new(match mode {
                    OutputMode::Black => "BLACK",
                    OutputMode::ClearText => "CLEAR TEXT",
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
    } else {
        ui.label(RichText::new("Belum ada item Live").color(p.muted));
        ui.label(
            RichText::new("Pilih item di jadwal, lalu tekan F5 atau GO LIVE.")
                .small()
                .color(p.faint),
        );
    }
    ui.add_space(4.0);
    let width = ui.available_width();
    let transport_count = live
        .as_ref()
        .map(|view| {
            usize::from(
                view.media
                    .as_ref()
                    .is_some_and(|media| matches!(media.kind.as_str(), "video" | "audio")),
            ) + usize::from(view.audio.is_some())
        })
        .unwrap_or(0);
    let has_sections = live.as_ref().is_some_and(|view| !view.sections.is_empty());
    let has_notes = app
        .live_notes
        .as_deref()
        .is_some_and(|notes| !notes.trim().is_empty());
    let reserved = 94.0
        + transport_count as f32 * 32.0
        + if has_sections { 30.0 } else { 0.0 }
        + if has_notes { 24.0 } else { 0.0 };
    let height = (width * 9.0 / 16.0).min((ui.available_height() - reserved).max(120.0));
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let painter = ui.painter_at(rect);
    let fade = app.live_fade_alpha();
    render::paint_output(
        &painter,
        rect,
        &OutputPaint {
            view: live.as_ref(),
            mode,
            standby: live.is_none(),
            alert: alert.as_ref(),
            logo_path: app.settings.logo_path.as_deref(),
            background_video: app.live_background_video.handle.as_ref(),
            media_video: app.live_video.handle.as_ref(),
            transition_alpha: fade,
            now: ui.ctx().input(|i| i.time),
            thumbnail: false,
            safe_margin_pct: app.settings.safe_margin_pct,
            min_font_px: app.settings.auto_fit_min_px,
        },
        &mut app.images,
        ui.ctx(),
        &app.theme,
    );
    if let Some(view) = &live {
        if let Some(media) = view.media.as_ref().filter(|media| media.kind == "audio") {
            paint_audio_placeholder(ui, rect, &view.title, media.duration_ms, &app.theme.palette);
        }
    }
    ui.add_space(6.0);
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
    ui.add_space(5.0);
    ui.horizontal(|ui| {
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
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(
                    has_live,
                    Button::new(RichText::new("■").size(13.0)).frame(false),
                )
                .on_hover_text("Hentikan Live dan kosongkan output audiens (F6)")
                .disabled_hint(NEED_LIVE)
                .clicked()
            {
                app.request(AppAction::StopLive);
            }
        });
    });
    if let Some(view) = &live {
        if view.slide_count > 1 {
            ui.add_space(2.0);
            egui::ScrollArea::horizontal()
                .id_salt("live-slides")
                .max_height(26.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for index in 0..view.slide_count {
                            let active = index == view.slide_index;
                            if ui
                                .add(
                                    Button::new(RichText::new(format!("{}", index + 1)).size(10.0))
                                        .fill(if active { p.live } else { p.panel_alt })
                                        .stroke(Stroke::new(1.0, p.border_soft))
                                        .corner_radius(4.0)
                                        .min_size(Vec2::new(22.0, 18.0)),
                                )
                                .on_hover_text(format!("Lompat ke slide {}", index + 1))
                                .clicked()
                            {
                                app.request(AppAction::JumpSlide(index + 1));
                            }
                        }
                    });
                });
        }
        if !view.sections.is_empty() {
            ui.add_space(2.0);
            egui::ScrollArea::horizontal()
                .id_salt("sections")
                .max_height(28.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let active_section = view
                            .sections
                            .iter()
                            .enumerate()
                            .filter(|(_, section)| section.slide_index <= view.slide_index)
                            .map(|(index, _)| index)
                            .next_back();
                        for (index, section) in view.sections.iter().enumerate() {
                            let active = active_section == Some(index);
                            if ui
                                .add(
                                    Button::new(RichText::new(&section.tag_label).size(10.5))
                                        .fill(if active { p.accent } else { p.panel_alt })
                                        .stroke(Stroke::new(1.0, p.border_soft))
                                        .corner_radius(10.0),
                                )
                                .clicked()
                            {
                                app.request(AppAction::JumpSection(section.tag_type.clone()));
                            }
                        }
                    });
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
    let p = app.theme.palette;
    let mut requested: Option<LiveBrowserTab> = None;
    ui.horizontal(|ui| {
        for (tab, label) in [
            (LiveBrowserTab::Media, "Media"),
            (LiveBrowserTab::Backgrounds, "Latar"),
        ] {
            let selected = app.live_browser_tab == tab;
            let response = ui.add_sized(
                [72.0, 23.0],
                Button::new(RichText::new(label).size(11.5).color(if selected {
                    Color32::BLACK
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
                LiveBrowserTab::Media => {
                    if ui
                        .add(Button::new(RichText::new("Impor").size(10.5)))
                        .on_hover_text("Impor gambar, video, atau audio")
                        .clicked()
                    {
                        app.request(AppAction::ImportMedia);
                    }
                }
                LiveBrowserTab::Backgrounds => {
                    if ui
                        .add(Button::new(RichText::new("+ Latar").size(10.5)))
                        .on_hover_text("Buat latar baru")
                        .clicked()
                    {
                        app.open_background_editor(None);
                    }
                }
            }
            let count = match app.live_browser_tab {
                LiveBrowserTab::Media => app.media_assets.len(),
                LiveBrowserTab::Backgrounds => app.backgrounds.len(),
            };
            ui.label(RichText::new(format!("{count}")).size(10.0).color(p.faint));
        });
    });
    if let Some(tab) = requested {
        app.live_browser_tab = tab;
    }
    ui.add_space(3.0);
    match app.live_browser_tab {
        LiveBrowserTab::Media => draw_media_grid(app, ui),
        LiveBrowserTab::Backgrounds => draw_background_grid(app, ui),
    }
}

fn draw_media_grid(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
    ui.horizontal(|ui| {
        let search_width = (ui.available_width() - 158.0).max(60.0);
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
        let has_selected = app.selected_media_id.is_some();
        if ui
            .add_enabled(
                has_selected && app.schedule.is_some(),
                Button::new(RichText::new("+").size(13.0)),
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
    let mut selected = None;
    let mut add = None;
    let mut delete = None;
    let mut preview_double = None;
    let available = (ui.available_width() - 6.0).max(80.0);
    let columns = ((available / 190.0).floor() as usize).clamp(2, 4);
    let gap = 5.0;
    let tile_width = ((available - gap * (columns as f32 - 1.0)) / columns as f32).max(90.0);
    let image_height = tile_width * 9.0 / 16.0;
    let tile_height = image_height + 17.0;
    egui::ScrollArea::vertical()
        .id_salt("dock-media-grid")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if media.is_empty() {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Belum ada media").color(p.muted));
                    ui.label(
                        RichText::new("Impor gambar, video, atau audio asli.")
                            .small()
                            .color(p.faint),
                    );
                });
                return;
            }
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
                    let texture = asset
                        .thumbnail_path
                        .as_deref()
                        .and_then(|path| app.images.texture(ui.ctx(), path));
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
                    if response.clicked() {
                        selected = Some(asset.id.clone());
                    }
                    if response.double_clicked() {
                        selected = Some(asset.id.clone());
                        preview_double = Some(asset.id.clone());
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
    if let Some(id) = selected {
        app.selected_media_id = Some(id);
    }
    if let Some(id) = add {
        app.request(AppAction::AddMedia(id));
    }
    if let Some(id) = preview_double {
        let current = app
            .control
            .as_ref()
            .and_then(|control| control.preview.as_ref())
            .map(|view| view.item_id.clone());
        let go_live = current.as_deref() == Some(resource_media_preview_id(&id).as_str());
        let key = format!("media:{id}");
        if go_live || app.allow_resource_double_click(&key) {
            app.request(if go_live {
                AppAction::GoLive
            } else {
                AppAction::PreviewMedia(id)
            });
        }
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

fn draw_background_grid(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
    if let Some(primary) = app.selected_background_id.clone() {
        if !app.background_selection.contains(&primary) {
            app.background_selection = vec![primary.clone()];
            app.background_anchor = Some(primary);
        }
    }
    let has_selected = app.selected_background_id.is_some();
    let live = app
        .control
        .as_ref()
        .and_then(|control| control.live.as_ref())
        .is_some();
    let mut edit = None;
    let mut global = None;
    let mut vj = None;
    ui.horizontal(|ui| {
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
            .add_enabled(
                has_selected && live,
                Button::new(RichText::new("VJ").size(10.5)),
            )
            .on_hover_text("Pakai latar terpilih sebagai VJ Live")
            .disabled_hint(if live {
                "Pilih latar dulu."
            } else {
                "VJ butuh item Live; pilih latar lalu Go Live dulu."
            })
            .clicked()
        {
            vj = app.selected_background_id.clone();
        }
        if ui
            .add_enabled(
                live && app.control.as_ref().is_some_and(|c| c.vj_active),
                Button::new(RichText::new("Reset VJ").size(10.5)),
            )
            .on_hover_text("Kembalikan background Live ke latar item")
            .disabled_hint(if live {
                "Tidak ada VJ aktif."
            } else {
                NEED_LIVE
            })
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
    let mut create_background = false;
    let available = (ui.available_width() - 6.0).max(80.0);
    let columns = ((available / 190.0).floor() as usize).clamp(2, 4);
    let gap = 5.0;
    let tile_width = ((available - gap * (columns as f32 - 1.0)) / columns as f32).max(90.0);
    let image_height = tile_width * 9.0 / 16.0;
    let tile_height = image_height + 17.0;
    egui::ScrollArea::vertical()
        .id_salt("dock-background-grid")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if backgrounds.is_empty() {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    ui.label(RichText::new("Belum ada latar tersimpan.").color(p.muted));
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(
                            "Buat latar warna/gradasi di sini, atau impor gambar dan video lewat katalog Media.",
                        )
                        .small()
                        .color(p.faint),
                    );
                    ui.add_space(6.0);
                    if ui.button("+ Latar baru").clicked() {
                        create_background = true;
                    }
                });
                return;
            }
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
                    let thumbnail = background
                        .asset_id
                        .as_deref()
                        .and_then(|id| app.media_assets.iter().find(|asset| asset.id == id))
                        .and_then(|asset| asset.thumbnail_path.clone());
                    let asset_path = background
                        .stored_asset_path
                        .as_deref()
                        .or(background.asset_path.as_deref());
                    let texture = if background.kind == "image" {
                        thumbnail
                            .as_deref()
                            .and_then(|path| app.images.texture(ui.ctx(), path))
                            .or_else(|| {
                                asset_path.and_then(|path| app.images.texture(ui.ctx(), path))
                            })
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
                        if ui.button("Pakai sebagai VJ Live").clicked() {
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
    if create_background {
        app.open_background_editor(None);
    }
}

fn draw_status(app: &mut NativeApp, ui: &mut Ui) {
    let p = app.theme.palette;
    ui.horizontal(|ui| {
        if let Some(schedule) = &app.schedule {
            ui.label(RichText::new(&schedule.title).size(11.0).color(p.text));
            let count = schedule.items.len();
            ui.label(
                RichText::new(format!("{count} item"))
                    .size(10.5)
                    .color(p.muted),
            );
        } else {
            ui.label(RichText::new("Tidak ada jadwal").size(11.0).color(p.muted));
        }
        ui.separator();
        if let Some(item) = app.selected_item() {
            ui.label(
                RichText::new(fit_text(
                    ui,
                    item.snapshot.title(),
                    FontId::new(11.0, FontFamily::Proportional),
                    320.0,
                ))
                .size(11.0)
                .color(p.text),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(chrono::Local::now().format("%H:%M:%S").to_string())
                    .size(10.5)
                    .monospace()
                    .color(p.muted),
            );
            ui.separator();
            let audience = app
                .monitor_for_key(app.audience_monitor.as_deref())
                .map(|m| m.name.as_str())
                .unwrap_or("—");
            ui.label(
                RichText::new(format!("AUD: {audience}"))
                    .size(10.0)
                    .color(p.faint),
            );
            ui.separator();
            let live = app.control.as_ref().and_then(|c| c.live.as_ref()).is_some();
            ui.label(
                RichText::new(if live { "LIVE" } else { "PREVIEW" })
                    .size(10.0)
                    .strong()
                    .color(if live { p.live } else { p.blue }),
            );
            ui.separator();
            let locked = app.settings.layout_locked;
            if ui
                .selectable_label(
                    locked,
                    RichText::new(if locked {
                        "Kolom terkunci"
                    } else {
                        "Kolom bebas"
                    })
                    .size(10.0),
                )
                .on_hover_text("Klik untuk mengunci / melepas garis pemisah kolom")
                .clicked()
            {
                app.set_layout_locked(!locked);
            }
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
    let p = app.theme.palette;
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
