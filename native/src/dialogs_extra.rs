use crate::app::{
    AppAction, BackgroundForm, Dialog, EasyWorshipBibleImportForm, EasyWorshipImportForm,
    EasyWorshipScheduleImportForm, ItemSettingsForm, LiveBrowserTab, NativeApp, ScheduleInfoForm,
    ToastKind,
};
use crate::hints::DisabledHint;
use crate::platform;
use crate::theme::{self, parse_color};
use eframe::egui::{
    self, Align, Button, Color32, ComboBox, Frame, Margin, RichText, ScrollArea, Stroke, TextEdit,
    Ui,
};
use worship_core::easyworship::EasyWorshipScheduleStatus;

fn dialog_frame(p: &theme::Palette) -> Frame {
    Frame::window(&egui::Style::default())
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .inner_margin(Margin::same(16))
}

pub fn schedule_info_dialog(
    app: &mut NativeApp,
    ctx: &egui::Context,
    form: &mut ScheduleInfoForm,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("schedule-info-modal"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(460.0);
            ui.heading("Info Jadwal");
            ui.add_space(8.0);
            egui::Grid::new("schedule-info-grid")
                .num_columns(2)
                .spacing([10.0, 8.0])
                .show(ui, |ui| {
                    ui.label("Judul *");
                    ui.add(TextEdit::singleline(&mut form.title).desired_width(300.0));
                    ui.end_row();
                    ui.label("Tanggal");
                    ui.add(TextEdit::singleline(&mut form.service_date).desired_width(160.0));
                    ui.end_row();
                    ui.label("Operator");
                    ui.add(TextEdit::singleline(&mut form.operator).desired_width(240.0));
                    ui.end_row();
                    ui.label("Catatan jadwal");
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
                    .add_enabled(
                        !form.title.trim().is_empty(),
                        Button::new(RichText::new("Simpan").strong().color(p.on_accent))
                            .fill(p.accent),
                    )
                    .disabled_hint("Judul jadwal tidak boleh kosong.")
                    .clicked()
                {
                    app.request(AppAction::UpdateScheduleInfo(Box::new(ScheduleInfoForm {
                        id: form.id.clone(),
                        title: form.title.clone(),
                        service_date: form.service_date.clone(),
                        operator: form.operator.clone(),
                        notes: form.notes.clone(),
                    })));
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn confirm_delete_schedule(
    app: &mut NativeApp,
    ctx: &egui::Context,
    id: &str,
    title: &str,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-schedule-delete"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.heading("Hapus jadwal?");
            ui.label(format!(
                "Jadwal \"{title}\" beserta daftar itemnya akan dihapus. Pustaka lagu, ayat, dan media tetap tersimpan."
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(Button::new(RichText::new("Hapus").color(Color32::WHITE)).fill(p.danger))
                    .clicked()
                {
                    app.request(AppAction::DeleteSchedule(id.to_string()));
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn confirm_delete_item(
    app: &mut NativeApp,
    ctx: &egui::Context,
    id: &str,
    title: &str,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-item-delete"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(400.0);
            ui.heading("Hapus item?");
            ui.label(format!(
                "Item \"{title}\" akan dihapus dari jadwal ini. Resource pustaka tidak dihapus."
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(Button::new(RichText::new("Hapus").color(Color32::WHITE)).fill(p.danger))
                    .clicked()
                {
                    app.request(AppAction::DeleteItem(id.to_string()));
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn item_settings_dialog(
    app: &mut NativeApp,
    ctx: &egui::Context,
    form: &mut ItemSettingsForm,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    let backgrounds = app.backgrounds.clone();
    let audio_assets: Vec<_> = app
        .media_assets
        .iter()
        .filter(|asset| asset.kind == "audio")
        .cloned()
        .collect();
    let mut open = true;
    egui::Window::new("Catatan, Latar & Audio Item")
        .open(&mut open)
        .default_size([560.0, 520.0])
        .resizable(true)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("{} • {}", form.title, form.item_type))
                    .strong()
                    .color(p.text),
            );
            ui.add_space(8.0);
            ui.label(
                RichText::new("CATATAN PANGGUNG / OPERATOR")
                    .small()
                    .color(p.accent),
            );
            ui.add(
                TextEdit::multiline(&mut form.notes)
                    .desired_rows(4)
                    .desired_width(f32::INFINITY)
                    .hint_text("Hanya terlihat di monitor panggung…"),
            );
            ui.add_space(10.0);
            ui.label(RichText::new("LATAR ITEM").small().color(p.accent));
            ui.horizontal(|ui| {
                let selected = form
                    .background_id
                    .as_deref()
                    .and_then(|id| backgrounds.iter().find(|b| b.id == id))
                    .map(|b| b.name.clone())
                    .unwrap_or_else(|| "Otomatis (global)".into());
                ComboBox::from_id_salt("item-background")
                    .selected_text(selected)
                    .width(260.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(form.background_id.is_none(), "Otomatis (global)")
                            .clicked()
                        {
                            form.background_id = None;
                        }
                        for background in &backgrounds {
                            if ui
                                .selectable_label(
                                    form.background_id.as_deref() == Some(&background.id),
                                    &background.name,
                                )
                                .clicked()
                            {
                                form.background_id = Some(background.id.clone());
                            }
                        }
                    });
                if ui.button("Kelola latar…").clicked() {
                    app.live_browser_tab = LiveBrowserTab::Backgrounds;
                }
            });
            ui.add_space(10.0);
            ui.label(RichText::new("AUDIO LATAR ITEM").small().color(p.accent));
            ui.horizontal(|ui| {
                let selected = form
                    .audio_id
                    .as_deref()
                    .and_then(|id| audio_assets.iter().find(|a| a.id == id))
                    .map(|a| a.name.clone())
                    .unwrap_or_else(|| "Tidak ada".into());
                ComboBox::from_id_salt("item-audio")
                    .selected_text(selected)
                    .width(280.0)
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(form.audio_id.is_none(), "Tidak ada")
                            .clicked()
                        {
                            form.audio_id = None;
                        }
                        for asset in &audio_assets {
                            if ui
                                .selectable_label(
                                    form.audio_id.as_deref() == Some(&asset.id),
                                    &asset.name,
                                )
                                .clicked()
                            {
                                form.audio_id = Some(asset.id.clone());
                            }
                        }
                    });
                if audio_assets.is_empty() {
                    ui.label(
                        RichText::new("Impor audio dari tab Media.")
                            .small()
                            .color(p.faint),
                    );
                }
            });
            if form.audio_id.is_none() {
                ui.label(
                    RichText::new(
                        "Belum ada audio latar untuk item ini. Impor/pilih audio lewat tab Media di Pustaka, lalu atur volume dan loop di sini.",
                    )
                    .small()
                    .color(p.faint),
                );
            }
            ui.add_enabled_ui(form.audio_id.is_some(), |ui| {
                egui::Grid::new("item-audio-grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Volume");
                        ui.add(egui::Slider::new(&mut form.audio_volume, 0.0..=1.0));
                        ui.end_row();
                        ui.label("Mute");
                        ui.checkbox(&mut form.audio_muted, "Bisukan audio item");
                        ui.end_row();
                        ui.label("Loop");
                        ui.checkbox(&mut form.audio_loop, "Ulangi audio");
                        ui.end_row();
                    });
            });
            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add(
                        Button::new(RichText::new("Simpan").strong().color(p.on_accent))
                            .fill(p.accent),
                    )
                    .clicked()
                {
                    app.request(AppAction::SaveItemSettings(Box::new(ItemSettingsForm {
                        item_id: form.item_id.clone(),
                        title: form.title.clone(),
                        item_type: form.item_type.clone(),
                        notes: form.notes.clone(),
                        background_id: form.background_id.clone(),
                        audio_id: form.audio_id.clone(),
                        audio_volume: form.audio_volume,
                        audio_muted: form.audio_muted,
                        audio_loop: form.audio_loop,
                    })));
                    close = true;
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

pub fn background_editor_dialog(
    app: &mut NativeApp,
    ctx: &egui::Context,
    form: &mut BackgroundForm,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    let assets: Vec<_> = app
        .background_assets
        .iter()
        .chain(&app.media_assets)
        .filter(|asset| match form.kind.as_str() {
            "image" => asset.kind == "image",
            "video" => asset.kind == "video",
            _ => false,
        })
        .cloned()
        .collect();
    let mut open = true;
    egui::Window::new(if form.editing_id.is_some() {
        "Edit Latar"
    } else {
        "Latar Baru"
    })
    .open(&mut open)
    .default_size([540.0, 470.0])
    .resizable(true)
    .collapsible(false)
    .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
    .show(ctx, |ui| {
        egui::ScrollArea::vertical()
            .id_salt("background-form-scroll")
            .max_height((ui.available_height() - 56.0).max(180.0))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                egui::Grid::new("background-form")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Nama");
                        ui.add(TextEdit::singleline(&mut form.name).desired_width(300.0));
                        ui.end_row();
                        ui.label("Jenis");
                        ComboBox::from_id_salt("background-kind")
                            .selected_text(kind_label(&form.kind))
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut form.kind, "color".into(), "Warna");
                                ui.selectable_value(&mut form.kind, "gradient".into(), "Gradasi");
                                ui.selectable_value(&mut form.kind, "image".into(), "Gambar");
                                ui.selectable_value(&mut form.kind, "video".into(), "Video");
                            });
                        ui.end_row();
                        if form.kind == "color" {
                            ui.label("Warna");
                            color_row(ui, &mut form.color);
                            ui.end_row();
                        } else if form.kind == "gradient" {
                            ui.label("Warna awal");
                            color_row(ui, &mut form.gradient_from);
                            ui.end_row();
                            ui.label("Warna akhir");
                            color_row(ui, &mut form.gradient_to);
                            ui.end_row();
                            ui.label("Sudut");
                            ui.add(
                                egui::DragValue::new(&mut form.gradient_angle)
                                    .range(0..=360)
                                    .suffix("°"),
                            );
                            ui.end_row();
                        } else {
                            ui.label("Media");
                            ui.horizontal(|ui| {
                                let selected = form
                                    .asset_id
                                    .as_deref()
                                    .and_then(|id| assets.iter().find(|a| a.id == id))
                                    .map(|a| a.name.clone())
                                    .unwrap_or_else(|| "Pilih media…".into());
                                ComboBox::from_id_salt("background-asset")
                                    .selected_text(selected)
                                    .width(250.0)
                                    .show_ui(ui, |ui| {
                                        for asset in &assets {
                                            if ui
                                                .selectable_label(
                                                    form.asset_id.as_deref() == Some(&asset.id),
                                                    &asset.name,
                                                )
                                                .clicked()
                                            {
                                                form.asset_id = Some(asset.id.clone());
                                            }
                                        }
                                    });
                                if ui.button("Impor…").clicked() {
                                    app.request(AppAction::ImportMedia);
                                }
                            });
                            ui.end_row();
                            ui.label("Fit");
                            ComboBox::from_id_salt("background-fit")
                                .selected_text(&form.fit)
                                .show_ui(ui, |ui| {
                                    for fit in ["cover", "contain", "stretch"] {
                                        ui.selectable_value(
                                            &mut form.fit,
                                            fit.to_string(),
                                            match fit {
                                                "cover" => "Penuhi",
                                                "contain" => "Muat",
                                                _ => "Regangkan",
                                            },
                                        );
                                    }
                                });
                            ui.end_row();
                        }
                        ui.label("Global");
                        ui.checkbox(
                            &mut form.is_global_default,
                            "Jadikan latar default seluruh jadwal",
                        );
                        ui.end_row();
                    });
                if matches!(form.kind.as_str(), "image" | "video") && assets.is_empty() {
                    ui.label(
                        RichText::new("Belum ada media gambar/video. Impor media terlebih dahulu.")
                            .small()
                            .color(p.warning),
                    );
                }
            });
        ui.add_space(10.0);
        ui.separator();
        ui.horizontal(|ui| {
            let asset_ok =
                !matches!(form.kind.as_str(), "image" | "video") || form.asset_id.is_some();
            if ui
                .add_enabled(
                    !form.name.trim().is_empty() && asset_ok,
                    Button::new(RichText::new("Simpan").strong().color(p.on_accent)).fill(p.accent),
                )
                .disabled_hint(if form.name.trim().is_empty() {
                    "Nama latar tidak boleh kosong."
                } else {
                    "Latar gambar/video butuh aset. Pilih file latar dulu."
                })
                .clicked()
            {
                app.request(AppAction::SaveBackground(
                    form.editing_id.clone(),
                    Box::new(form.to_input()),
                ));
                close = true;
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

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "gradient" => "Gradasi",
        "image" => "Gambar",
        "video" => "Video",
        _ => "Warna",
    }
}

fn color_row(ui: &mut Ui, value: &mut String) {
    let mut color = parse_color(value);
    if ui.color_edit_button_srgba(&mut color).changed() {
        *value = format!("#{:02X}{:02X}{:02X}", color.r(), color.g(), color.b());
    }
    ui.add(TextEdit::singleline(value).desired_width(100.0));
}

pub fn confirm_delete_items(
    app: &mut NativeApp,
    ctx: &egui::Context,
    ids: &[String],
    count: usize,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-items-delete"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.heading(format!("Hapus {count} item?"));
            ui.label(
                "Item yang dipilih akan dihapus dari jadwal ini. Resource pustaka tidak dihapus.",
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        Button::new(RichText::new("Hapus semua").color(Color32::WHITE))
                            .fill(p.danger),
                    )
                    .clicked()
                {
                    app.request(AppAction::DeleteItems(ids.to_vec()));
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn confirm_delete_backgrounds(
    app: &mut NativeApp,
    ctx: &egui::Context,
    ids: &[String],
    count: usize,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-backgrounds-delete"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.heading(format!("Hapus {count} latar?"));
            ui.label(
                "Latar yang dipilih akan dihapus. Item yang memakainya kembali ke latar global.",
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        Button::new(RichText::new("Hapus semua").color(Color32::WHITE))
                            .fill(p.danger),
                    )
                    .clicked()
                {
                    app.request(AppAction::DeleteBackgrounds(ids.to_vec()));
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn confirm_delete_background(
    app: &mut NativeApp,
    ctx: &egui::Context,
    id: &str,
    title: &str,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-background-delete"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(400.0);
            ui.heading("Hapus latar?");
            ui.label(format!(
                "Latar \"{title}\" akan dihapus. Item yang memakainya kembali ke latar global."
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(Button::new(RichText::new("Hapus").color(Color32::WHITE)).fill(p.danger))
                    .clicked()
                {
                    app.request(AppAction::DeleteBackground(id.to_string()));
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn confirm_delete_media(
    app: &mut NativeApp,
    ctx: &egui::Context,
    id: &str,
    name: &str,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-media-delete"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.heading("Hapus media?");
            ui.label(format!(
                "\"{name}\" akan dihapus dari pustaka dan berkas terkelolanya. Media yang masih dipakai jadwal akan ditolak."
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(Button::new(RichText::new("Hapus").color(Color32::WHITE)).fill(p.danger))
                    .clicked()
                {
                    app.request(AppAction::DeleteMedia(id.to_string()));
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn alerts_window(app: &mut NativeApp, ctx: &egui::Context) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    let current = app.control.as_ref().and_then(|c| c.alert.clone());
    let stage_alert = app.control.as_ref().and_then(|c| c.stage_alert.clone());
    let presets = app.alerts.clone();
    let mut open = true;
    egui::Window::new("Pusat Alert")
        .open(&mut open)
        .default_size([560.0, 640.0])
        .min_width(480.0)
        .resizable(true)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height(540.0)
                .show(ui, |ui| {
                    if let Some(alert) = &current {
                        Frame::NONE
                            .fill(Color32::from_rgb(0x2d, 0x4f, 0x7c))
                            .corner_radius(5.0)
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("TAMPIL DI AUDIENS")
                                        .small()
                                        .color(Color32::WHITE),
                                );
                                ui.label(RichText::new(&alert.text).color(Color32::WHITE));
                            });
                        ui.horizontal(|ui| {
                            if ui.button("Sembunyikan").clicked() {
                                if let Some(service) = app.service_ref() {
                                    let _ = service.hide_alert();
                                }
                                app.refresh_snapshot();
                            }
                            if ui.button("Berikutnya").clicked() {
                                if let Some(service) = app.service_ref() {
                                    let _ = service.next_alert();
                                }
                                app.refresh_snapshot();
                            }
                        });
                    }
                    if let Some(alert) = &stage_alert {
                        Frame::NONE
                            .fill(Color32::from_rgb(0x5b, 0x3d, 0x86))
                            .corner_radius(5.0)
                            .inner_margin(Margin::same(8))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("PANGGUNG SAJA").small().color(Color32::WHITE),
                                );
                                ui.label(RichText::new(&alert.text).color(Color32::WHITE));
                            });
                        ui.horizontal(|ui| {
                            if ui.button("Sembunyikan panggung").clicked() {
                                if let Some(service) = app.service_ref() {
                                    let _ = service.hide_stage_alert();
                                }
                                app.refresh_snapshot();
                            }
                            if ui.button("Berikutnya panggung").clicked() {
                                if let Some(service) = app.service_ref() {
                                    let _ = service.next_stage_alert();
                                }
                                app.refresh_snapshot();
                            }
                        });
                    }
                    if ui.button("Bersihkan semua antrean alert").clicked() {
                        app.dialog = Dialog::ConfirmAlertsClear;
                    }
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label(RichText::new("BUAT ALERT").small().strong().color(p.accent));
                    ui.add(
                        TextEdit::multiline(&mut app.alert_text)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY)
                            .hint_text("Teks alert…"),
                    );
                    ui.horizontal(|ui| {
                        ComboBox::from_id_salt("alert-category")
                            .selected_text(match app.alert_category.as_str() {
                                "nursery" => "Anak",
                                "general" => "Umum",
                                "stage" => "Panggung",
                                _ => "Pesan",
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut app.alert_category,
                                    "message".into(),
                                    "Pesan",
                                );
                                ui.selectable_value(
                                    &mut app.alert_category,
                                    "nursery".into(),
                                    "Anak",
                                );
                                ui.selectable_value(
                                    &mut app.alert_category,
                                    "general".into(),
                                    "Umum",
                                );
                                ui.selectable_value(
                                    &mut app.alert_category,
                                    "stage".into(),
                                    "Panggung",
                                );
                            });
                        ComboBox::from_id_salt("alert-mode")
                            .selected_text(if app.alert_display_mode == "scroll" {
                                "Berjalan"
                            } else {
                                "Statis"
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut app.alert_display_mode,
                                    "static".into(),
                                    "Statis",
                                );
                                ui.selectable_value(
                                    &mut app.alert_display_mode,
                                    "scroll".into(),
                                    "Berjalan",
                                );
                            });
                        ui.add(
                            egui::DragValue::new(&mut app.alert_priority)
                                .range(0..=100)
                                .prefix("Prioritas "),
                        );
                        ui.checkbox(&mut app.alert_private_stage, "Hanya panggung");
                    });
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !app.alert_text.trim().is_empty(),
                                Button::new(RichText::new("Tampilkan").strong().color(p.on_accent))
                                    .fill(p.accent),
                            )
                            .disabled_hint("Tulis teks alert dulu.")
                            .clicked()
                        {
                            app.trigger_alert_now(false);
                        }
                        if ui
                            .add_enabled(
                                !app.alert_text.trim().is_empty(),
                                Button::new("Simpan & tampilkan"),
                            )
                            .disabled_hint("Tulis teks alert dulu.")
                            .clicked()
                        {
                            app.trigger_alert_now(true);
                        }
                    });
                    ui.add_space(8.0);
                    ui.separator();
                    ui.label(
                        RichText::new("PRESET ALERT")
                            .small()
                            .strong()
                            .color(p.accent),
                    );
                    if presets.is_empty() {
                        ui.label(RichText::new("Belum ada preset.").small().color(p.faint));
                    }
                    for preset in &presets {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&preset.text).size(11.5).color(p.text));
                            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                if ui.button("Hapus").clicked() {
                                    app.dialog = Dialog::ConfirmAlertDelete {
                                        id: preset.id.clone(),
                                        name: preset.text.clone(),
                                    };
                                }
                                if ui.button("Tampilkan").clicked() {
                                    if let Some(service) = app.service_ref() {
                                        let _ = service.trigger_alert(&preset.id);
                                    }
                                    app.refresh_snapshot();
                                }
                            });
                        });
                    }
                });
        });
    if !open {
        close = true;
    }
    close
}

pub fn confirm_clear_alerts(app: &mut NativeApp, ctx: &egui::Context) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-alerts-clear"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.heading("Bersihkan semua antrean alert?");
            ui.label(
                "Alert yang sedang tampil di layar audiens dan panggung akan disembunyikan. Aksi ini tidak dapat dibatalkan.",
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        Button::new(RichText::new("Bersihkan").color(Color32::WHITE))
                            .fill(p.danger),
                    )
                    .clicked()
                {
                    if let Some(service) = app.service_ref() {
                        if let Err(error) = service.clear_alerts() {
                            app.error(error);
                        } else {
                            app.reload_alerts();
                        }
                    }
                    app.refresh_snapshot();
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn confirm_delete_alert(
    app: &mut NativeApp,
    ctx: &egui::Context,
    id: &str,
    name: &str,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-alert-delete"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(400.0);
            ui.heading("Hapus preset alert?");
            ui.label(format!("Preset \"{name}\" akan dihapus."));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(Button::new(RichText::new("Hapus").color(Color32::WHITE)).fill(p.danger))
                    .clicked()
                {
                    if let Some(service) = app.service_ref() {
                        if let Err(error) = service.delete_alert(id) {
                            app.error(error);
                        } else {
                            app.reload_alerts();
                        }
                    }
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn confirm_restore_library(app: &mut NativeApp, ctx: &egui::Context, path: &str) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-library-restore"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(460.0);
            ui.heading("Pulihkan pustaka dari cadangan?");
            ui.label(
                "Seluruh pustaka aktif (lagu, alkitab, media, latar, jadwal) diganti dengan isi cadangan. Cadangan otomatis dibuat sebelum proses ini.",
            );
            ui.add_space(4.0);
            ui.label(RichText::new(path).small().monospace().color(p.muted));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        Button::new(RichText::new("Pulihkan").color(Color32::WHITE))
                            .fill(p.danger),
                    )
                    .clicked()
                {
                    app.request(AppAction::ImportLibrary(path.to_string()));
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn confirm_delete_bible_version(
    app: &mut NativeApp,
    ctx: &egui::Context,
    id: &str,
    name: &str,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("confirm-bible-version-delete"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(420.0);
            ui.heading("Hapus versi Alkitab?");
            ui.label(format!(
                "Versi \"{name}\" akan dihapus dari pustaka. Item jadwal yang sudah memakai ayat dari versi ini tetap utuh karena menyimpan salinan teks."
            ));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(Button::new(RichText::new("Hapus").color(Color32::WHITE)).fill(p.danger))
                    .clicked()
                {
                    if let Some(service) = app.service_ref() {
                        match service.delete_bible_version(id) {
                            Ok(()) => {
                                app.reload_bibles();
                                app.toast("Versi Alkitab dihapus.", ToastKind::Success);
                            }
                            Err(error) => app.error(error),
                        }
                    }
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn import_bible_dialog(
    app: &mut NativeApp,
    ctx: &egui::Context,
    path: &str,
    confirmed: &mut bool,
    error: &mut Option<String>,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("import-bible-modal"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(520.0);
            ui.heading("Impor Teks Alkitab");
            ui.label(RichText::new(path).small().monospace().color(p.muted));
            ui.add_space(8.0);
            ui.label(
                "Impor hanya teks Alkitab yang Anda berhak gunakan. Paket bawaan menyertakan atribusi dan ketentuan lisensinya di folder bibles.",
            );
            let file = std::path::Path::new(path)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default()
                .to_ascii_uppercase();
            if file == "AYT.JSON" {
                ui.label(
                    RichText::new(
                        "AYT © 2011–2024 YLSA-AYT · CC BY-NC 4.0 · atribusi wajib · hanya untuk penggunaan non-komersial.",
                    )
                    .small()
                    .color(p.warning),
                );
            } else if file == "WEB.JSON" {
                ui.label(
                    RichText::new(
                        "World English Bible: Public Domain. “World English Bible” adalah merek dagang eBible.org.",
                    )
                    .small()
                    .color(p.muted),
                );
            }
            ui.checkbox(
                confirmed,
                "Saya menyetujui ketentuan lisensi dan berhak menggunakan teks ini",
            );
            if let Some(message) = error.as_deref() {
                ui.label(RichText::new(message).color(p.danger));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(
                        *confirmed,
                        Button::new(RichText::new("Impor").strong().color(p.on_accent))
                            .fill(p.accent),
                    )
                    .disabled_hint("Konfirmasi lisensi/kepemilikan file dulu.")
                    .clicked()
                {
                    app.request(AppAction::ImportBible(path.to_string()));
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

fn load_easyworship_preview(app: &NativeApp, form: &mut EasyWorshipImportForm, path: String) {
    form.path = path;
    form.preview = None;
    form.confirmed = false;
    form.error = None;
    let Some(service) = app.service.as_ref() else {
        form.error = Some("Layanan data tidak tersedia.".into());
        return;
    };
    match service.preview_easyworship(&form.path) {
        Ok(preview) => form.preview = Some(preview),
        Err(error) => form.error = Some(error.to_string()),
    }
}

pub fn easyworship_import_dialog(
    app: &mut NativeApp,
    ctx: &egui::Context,
    form: &mut EasyWorshipImportForm,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("easyworship-import-modal"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(660.0);
            ui.heading("Impor Lagu EasyWorship 2009");
            ui.label(
                RichText::new(
                    "Membaca Songs.DB, Songs.MB, dan Songs.VAL secara read-only tanpa BDE. Sumber tidak diubah.",
                )
                .small()
                .color(p.muted),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut form.path)
                        .desired_width(390.0)
                        .hint_text("Folder Databases\\Data, Songs.DB, atau arsip .dat"),
                );
                if ui.button("Pilih .dat / .db…").clicked() {
                    if let Some(path) = platform::pick_file(
                        "Pilih database lagu EasyWorship",
                        "Database EasyWorship",
                        &["dat", "db", "zip"],
                    ) {
                        load_easyworship_preview(app, form, path.display().to_string());
                    }
                }
                if ui.button("Pilih folder…").clicked() {
                    if let Some(path) = platform::pick_folder(
                        "Pilih folder Databases\\Data EasyWorship",
                    ) {
                        load_easyworship_preview(app, form, path.display().to_string());
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!form.path.trim().is_empty(), Button::new("Muat pratinjau"))
                    .disabled_hint("Pilih file sumber dulu.")
                    .clicked()
                {
                    let path = form.path.trim().to_string();
                    load_easyworship_preview(app, form, path);
                }
                if form.preview.is_some() {
                    ui.label(
                        RichText::new("Pratinjau hanya menampilkan metadata; lirik tidak ditampilkan di sini.")
                            .small()
                            .color(p.faint),
                    );
                }
            });
            if let Some(error) = form.error.as_deref() {
                ui.add_space(6.0);
                ui.label(RichText::new(error).color(p.danger));
            }
            if let Some(preview) = form.preview.as_ref() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "{} record · {} lagu siap diimpor · {} record dilewati",
                        preview.source_records,
                        preview.songs.len(),
                        preview.skipped_records
                    ))
                    .strong(),
                );
                if !preview.warnings.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "{} peringatan saat membaca sumber:",
                            preview.warnings.len()
                        ))
                        .small()
                        .color(p.danger),
                    );
                    for warning in preview.warnings.iter().take(3) {
                        ui.label(
                            RichText::new(format!("• {warning}"))
                                .small()
                                .color(p.muted),
                        );
                    }
                }
                ui.add_space(4.0);
                Frame::NONE
                    .fill(p.panel_alt)
                    .inner_margin(Margin::same(8))
                    .show(ui, |ui| {
                        ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                            for song in preview.songs.iter().take(100) {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("•").color(p.faint));
                                    ui.label(RichText::new(&song.title).small());
                                    if let Some(author) = song.author.as_deref() {
                                        ui.label(
                                            RichText::new(author).small().color(p.muted),
                                        );
                                    }
                                });
                            }
                            if preview.songs.len() > 100 {
                                ui.label(
                                    RichText::new(format!(
                                        "…dan {} lagu lainnya",
                                        preview.songs.len() - 100
                                    ))
                                    .small()
                                    .color(p.faint),
                                );
                            }
                        });
                    });
            }
            ui.add_space(8.0);
            ui.checkbox(
                &mut form.skip_duplicates,
                "Lewati lagu yang judulnya sudah ada di pustaka",
            );
            ui.checkbox(
                &mut form.confirmed,
                "Saya berhak menggunakan lirik dan metadata dari pustaka ini",
            );
            ui.label(
                RichText::new(
                    "Hanya lagu yang diimpor. Jadwal, latar, media, dan setelan EasyWorship tidak dibaca atau diubah. Impor berjalan lokal tanpa jaringan.",
                )
                .small()
                .color(p.muted),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let ready = form.confirmed
                    && form
                        .preview
                        .as_ref()
                        .is_some_and(|preview| !preview.songs.is_empty());
                let label = form
                    .preview
                    .as_ref()
                    .map(|preview| format!("Impor {} lagu", preview.songs.len()))
                    .unwrap_or_else(|| "Impor".into());
                if ui
                    .add_enabled(
                        ready,
                        Button::new(RichText::new(label).strong().color(p.on_accent))
                            .fill(p.accent),
                    )
                    .disabled_hint(
                        "Muat pratinjau dan centang konfirmasi hak penggunaan dulu.",
                    )
                    .clicked()
                {
                    if let Some(preview) = form.preview.as_ref() {
                        app.request(AppAction::ImportEasyWorship {
                            songs: preview.songs.clone(),
                            skip_duplicates: form.skip_duplicates,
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

fn load_easyworship_schedule_preview(
    app: &NativeApp,
    form: &mut EasyWorshipScheduleImportForm,
    path: String,
) {
    form.path = path;
    form.preview = None;
    form.confirmed = false;
    form.error = None;
    let Some(service) = app.service.as_ref() else {
        form.error = Some("Layanan data tidak tersedia.".into());
        return;
    };
    match service.preview_easyworship_schedule(&form.path) {
        Ok(preview) => form.preview = Some(preview),
        Err(error) => form.error = Some(error.to_string()),
    }
}

pub fn easyworship_schedule_import_dialog(
    app: &mut NativeApp,
    ctx: &egui::Context,
    form: &mut EasyWorshipScheduleImportForm,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("easyworship-schedule-import-modal"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(680.0);
            ui.heading("Impor Jadwal EasyWorship 2009 (.ews)");
            ui.label(
                RichText::new(
                    "Membaca record jadwal dan lirik RTF secara read-only. Berkas .ews tidak diubah.",
                )
                .small()
                .color(p.muted),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        TextEdit::singleline(&mut form.path)
                            .desired_width(410.0)
                            .hint_text("Berkas jadwal .ews"),
                    )
                    .changed()
                {
                    // A new file needs its own preview and confirmation.
                    form.preview = None;
                    form.confirmed = false;
                    form.error = None;
                }
                if ui.button("Pilih .ews…").clicked() {
                    if let Some(path) = platform::pick_file(
                        "Pilih jadwal EasyWorship",
                        "Jadwal EasyWorship",
                        &["ews"],
                    ) {
                        load_easyworship_schedule_preview(app, form, path.display().to_string());
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!form.path.trim().is_empty(), Button::new("Muat pratinjau"))
                    .disabled_hint("Pilih file sumber dulu.")
                    .clicked()
                {
                    let path = form.path.trim().to_string();
                    load_easyworship_schedule_preview(app, form, path);
                }
            });
            if let Some(error) = form.error.as_deref() {
                ui.add_space(6.0);
                ui.label(RichText::new(error).color(p.danger));
            }
            if let Some(preview) = form.preview.as_ref() {
                ui.add_space(8.0);
                let slides: usize = preview.songs.iter().map(|song| song.slides.len()).sum();
                let unsupported = preview
                    .items
                    .iter()
                    .filter(|item| {
                        matches!(item.status, EasyWorshipScheduleStatus::Unsupported { .. })
                    })
                    .count();
                let unreadable = preview.skipped_items - unsupported;
                ui.label(
                    RichText::new(format!(
                        "{} lagu siap diimpor ({} slide) · {} belum didukung · {} lagu tidak terbaca",
                        preview.songs.len(),
                        slides,
                        unsupported,
                        unreadable
                    ))
                    .strong(),
                );
                if preview.items.is_empty() {
                    ui.label(RichText::new("Jadwal ini tidak berisi item.").color(p.muted));
                } else {
                    ui.label(RichText::new("Urutan jadwal sumber").small().color(p.muted));
                    Frame::NONE
                        .fill(p.panel_alt)
                        .inner_margin(Margin::same(8))
                        .show(ui, |ui| {
                            let row_height = ui.text_style_height(&egui::TextStyle::Body);
                            ScrollArea::vertical()
                                .id_salt("easyworship-items")
                                .max_height(174.0)
                                .show_rows(ui, row_height, preview.items.len(), |ui, rows| {
                                    for item in &preview.items[rows] {
                                        let (text, color) = match &item.status {
                                            EasyWorshipScheduleStatus::Song { slides } => {
                                                (format!("Siap · {slides} slide"), p.text)
                                            }
                                            EasyWorshipScheduleStatus::Unsupported { kind } => {
                                                (format!("Dilewati · {kind} belum didukung"), p.warning)
                                            }
                                            EasyWorshipScheduleStatus::Unreadable { reason } => {
                                                (format!("Dilewati · {reason}"), p.danger)
                                            }
                                        };
                                        let label =
                                            format!("{}. {} — {text}", item.position, item.title);
                                        ui.add_sized(
                                            [ui.available_width(), row_height],
                                            egui::Label::new(RichText::new(&label).color(color))
                                                .truncate(),
                                        )
                                        .on_hover_text(label);
                                    }
                                });
                        });
                }
            }
            ui.add_space(8.0);
            ui.checkbox(
                &mut form.reuse_existing,
                "Pakai lagu yang sudah ada bila judulnya sama",
            );
            ui.checkbox(
                &mut form.confirmed,
                "Saya berhak menggunakan lirik dan metadata dari jadwal ini",
            );
            ui.label(
                RichText::new(
                    "Hanya lagu yang diimpor. Lagu yang dapat dibaca tetap mengikuti urutan sumber.",
                )
                .small()
                .color(p.muted),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let ready = form.confirmed
                    && form
                        .preview
                        .as_ref()
                        .is_some_and(|preview| !preview.songs.is_empty());
                let label = form
                    .preview
                    .as_ref()
                    .map(|preview| format!("Impor {} lagu", preview.songs.len()))
                    .unwrap_or_else(|| "Impor".into());
                if ui
                    .add_enabled(
                        ready,
                        Button::new(RichText::new(label).strong().color(p.on_accent))
                            .fill(p.accent),
                    )
                    .disabled_hint(
                        "Muat pratinjau dan centang konfirmasi hak penggunaan dulu.",
                    )
                    .clicked()
                {
                    app.request(AppAction::ImportEasyWorshipSchedule {
                        path: form.path.trim().to_string(),
                        reuse_existing: form.reuse_existing,
                        confirmed: form.confirmed,
                    });
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

fn load_easyworship_bible_preview(
    app: &NativeApp,
    form: &mut EasyWorshipBibleImportForm,
    path: String,
) {
    form.path = path;
    form.preview = None;
    form.confirmed = false;
    form.error = None;
    let Some(service) = app.service.as_ref() else {
        form.error = Some("Layanan data tidak tersedia.".into());
        return;
    };
    match service.preview_easyworship_bible(&form.path) {
        Ok(preview) => {
            form.code = preview.abbreviation.clone();
            form.name = format!("EasyWorship {}", preview.abbreviation);
            form.language = if preview.language.trim().is_empty() {
                "Tidak diketahui".into()
            } else {
                preview.language.clone()
            };
            form.copyright.clear();
            form.license.clear();
            form.source.clear();
            form.preview = Some(preview);
        }
        Err(error) => form.error = Some(error.to_string()),
    }
}

pub fn easyworship_bible_import_dialog(
    app: &mut NativeApp,
    ctx: &egui::Context,
    form: &mut EasyWorshipBibleImportForm,
) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("easyworship-bible-import-modal"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(560.0);
            ui.heading("Impor Alkitab EasyWorship (.ewb)");
            ui.label(
                RichText::new(
                    "Membaca tabel kitab, pasal, dan teks zlib secara read-only. File .ewb tidak menyimpan metadata hak cipta atau lisensi.",
                )
                .small()
                .color(p.muted),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add(
                    TextEdit::singleline(&mut form.path)
                        .desired_width(340.0)
                        .hint_text("Berkas Alkitab .ewb"),
                );
                if ui.button("Pilih .ewb…").clicked() {
                    if let Some(path) = platform::pick_file(
                        "Pilih Alkitab EasyWorship",
                        "Alkitab EasyWorship",
                        &["ewb"],
                    ) {
                        load_easyworship_bible_preview(
                            app,
                            form,
                            path.display().to_string(),
                        );
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(!form.path.trim().is_empty(), Button::new("Muat pratinjau"))
                    .disabled_hint("Pilih file sumber dulu.")
                    .clicked()
                {
                    let path = form.path.trim().to_string();
                    load_easyworship_bible_preview(app, form, path);
                }
            });
            if let Some(error) = form.error.as_deref() {
                ui.add_space(6.0);
                ui.label(RichText::new(error).color(p.danger));
            }
            if let Some(preview) = form.preview.as_ref() {
                ui.add_space(8.0);
                ui.label(
                    RichText::new(format!(
                        "{} kitab · {} ayat · kode {} · bahasa {}",
                        preview.book_count,
                        preview.verse_count,
                        preview.abbreviation,
                        if preview.language.trim().is_empty() {
                            "tidak tercatat"
                        } else {
                            preview.language.as_str()
                        }
                    ))
                    .strong(),
                );
                for warning in preview.warnings.iter().take(3) {
                    ui.label(
                        RichText::new(format!("• {warning}"))
                            .small()
                            .color(p.warning),
                    );
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Lengkapi metadata di bawah. Impor ditolak bila hak cipta, lisensi, atau sumber kosong.",
                    )
                    .small()
                    .color(p.warning),
                );
                egui::Grid::new("ewb-metadata")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Kode");
                        ui.add(TextEdit::singleline(&mut form.code).desired_width(360.0));
                        ui.end_row();
                        ui.label("Nama");
                        ui.add(TextEdit::singleline(&mut form.name).desired_width(360.0));
                        ui.end_row();
                        ui.label("Bahasa");
                        ui.add(TextEdit::singleline(&mut form.language).desired_width(360.0));
                        ui.end_row();
                        ui.label("Hak cipta");
                        ui.add(TextEdit::singleline(&mut form.copyright).desired_width(360.0));
                        ui.end_row();
                        ui.label("Lisensi");
                        ui.add(TextEdit::singleline(&mut form.license).desired_width(360.0));
                        ui.end_row();
                        ui.label("Sumber");
                        ui.add(TextEdit::singleline(&mut form.source).desired_width(360.0));
                        ui.end_row();
                    });
            }
            ui.add_space(8.0);
            ui.checkbox(
                &mut form.confirmed,
                "Saya menyetujui ketentuan lisensi dan berhak menggunakan teks ini",
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let metadata_ready = [
                    &form.code,
                    &form.name,
                    &form.language,
                    &form.copyright,
                    &form.license,
                    &form.source,
                ]
                .iter()
                .all(|value| !value.trim().is_empty());
                let ready = form.confirmed && form.preview.is_some() && metadata_ready;
                if ui
                    .add_enabled(
                        ready,
                        Button::new(RichText::new("Impor").strong().color(p.on_accent))
                            .fill(p.accent),
                    )
                    .disabled_hint(
                        "Muat pratinjau, isi nama/bahasa/hak cipta/lisensi/sumber, lalu centang konfirmasi.",
                    )
                    .clicked()
                {
                    app.request(AppAction::ImportEasyWorshipBible {
                        path: form.path.trim().to_string(),
                        metadata: form.metadata(),
                        confirmed: form.confirmed,
                    });
                    close = true;
                }
                if ui.button("Batal").clicked() {
                    close = true;
                }
            });
        });
    close
}

pub fn bible_attribution_dialog(app: &mut NativeApp, ctx: &egui::Context) -> bool {
    let mut close = false;
    let p = app.theme.operator;
    egui::Modal::new(egui::Id::unique("bible-attribution-modal"))
        .frame(dialog_frame(&p))
        .show(ctx, |ui| {
            ui.set_min_width(620.0);
            ui.heading("Atribusi Alkitab");
            ui.label(
                RichText::new(
                    "Versi yang diimpor tetap tunduk pada lisensi masing-masing. Jangan menghapus atribusi dari tampilan atau paket data.",
                )
                .small()
                .color(p.muted),
            );
            ui.add_space(8.0);
            let mut delete_version: Option<(String, String)> = None;
            ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                if app.bible_versions.is_empty() {
                    ui.label(RichText::new("Belum ada versi Alkitab diimpor.").color(p.muted));
                }
                for version in app.bible_versions.clone() {
                    Frame::NONE
                        .fill(p.panel_alt)
                        .stroke(Stroke::new(1.0, p.border_soft))
                        .inner_margin(Margin::same(10))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} ({})", version.name, version.code))
                                    .strong()
                                    .color(p.text),
                            );
                            ui.label(RichText::new(&version.copyright).small().color(p.muted));
                            ui.label(
                                RichText::new(format!("Lisensi: {}", version.license))
                                    .small()
                                    .color(p.muted),
                            );
                            if version.source.starts_with("http") {
                                ui.hyperlink_to("Sumber", &version.source);
                            } else {
                                ui.label(
                                    RichText::new(format!("Sumber: {}", version.source))
                                        .small()
                                        .color(p.faint),
                                );
                            }
                            if version.code.eq_ignore_ascii_case("AYT") {
                                ui.label(
                                    RichText::new(
                                        "AYT hanya untuk penggunaan non-komersial. © YLSA-AYT, CC BY-NC 4.0.",
                                    )
                                    .small()
                                    .color(p.warning),
                                );
                            }
                            ui.horizontal(|ui| {
                                if ui
                                    .add_enabled(
                                        app.bible_versions.len() > 1,
                                        Button::new(RichText::new("Hapus versi…").size(10.5)),
                                    )
                                    .on_hover_text("Hapus versi ini dari pustaka Alkitab")
                                    .disabled_hint("Minimal satu versi Alkitab harus tersedia.")
                                    .clicked()
                                {
                                    delete_version =
                                        Some((version.id.clone(), version.name.clone()));
                                }
                            });
                        });
                    ui.add_space(6.0);
                }
            });
            if let Some((id, name)) = delete_version {
                app.dialog = Dialog::ConfirmBibleVersionDelete { id, name };
            }
            ui.add_space(8.0);
            if ui.button("Tutup").clicked() {
                close = true;
            }
        });
    close
}

pub fn bible_compare_dialog(app: &mut NativeApp, ctx: &egui::Context) -> bool {
    let Some(primary) = app.scripture_result.clone() else {
        return true;
    };
    let Some(compare) = app.scripture_compare_result.clone() else {
        return true;
    };
    let mut close = false;
    let mut open = true;
    let p = app.theme.operator;
    egui::Window::new("Perbandingan Alkitab")
        .open(&mut open)
        .default_size([980.0, 620.0])
        .min_width(720.0)
        .resizable(true)
        .collapsible(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                close = true;
            }
            ui.label(
                RichText::new(&primary.reference)
                    .strong()
                    .size(16.0)
                    .color(p.accent),
            );
            ui.label(
                RichText::new(
                    "Dua terjemahan ditampilkan berdampingan; gulir untuk membaca semua ayat.",
                )
                .small()
                .color(p.muted),
            );
            ui.separator();
            ScrollArea::vertical()
                .auto_shrink([false, false])
                .max_height((ui.available_height() - 48.0).max(200.0))
                .show(ui, |ui| {
                    if ui.available_width() >= 700.0 {
                        ui.columns(2, |columns| {
                            draw_compare_column(&mut columns[0], app, &primary);
                            draw_compare_column(&mut columns[1], app, &compare);
                        });
                    } else {
                        draw_compare_column(ui, app, &primary);
                        ui.separator();
                        draw_compare_column(ui, app, &compare);
                    }
                });
            ui.separator();
            if ui.button("Tutup").clicked() {
                close = true;
            }
        });
    close || !open
}

fn draw_compare_column(
    ui: &mut Ui,
    app: &NativeApp,
    result: &worship_core::models::ScriptureResult,
) {
    let p = app.theme.operator;
    let version = app
        .bible_versions
        .iter()
        .find(|version| version.id == result.version_id);
    ui.label(
        RichText::new(format!("{} ({})", result.version_name, result.version_code))
            .strong()
            .size(15.0)
            .color(p.text),
    );
    if let Some(version) = version {
        ui.label(RichText::new(&version.copyright).small().color(p.muted));
        ui.label(
            RichText::new(format!("Lisensi: {}", version.license))
                .small()
                .color(p.muted),
        );
        if version.source.starts_with("http") {
            ui.hyperlink_to(RichText::new("Sumber").small(), &version.source);
        }
    }
    ui.separator();
    for verse in &result.verses {
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "{} {}:{}",
                    verse.book_name, verse.chapter, verse.verse
                ))
                .small()
                .strong()
                .color(p.accent),
            )
            .selectable(true),
        );
        ui.add(
            egui::Label::new(RichText::new(&verse.text).size(14.0).color(p.text))
                .wrap()
                .selectable(true),
        );
        ui.add_space(8.0);
    }
    for warning in &result.warnings {
        ui.label(RichText::new(warning).small().color(p.warning));
    }
}
