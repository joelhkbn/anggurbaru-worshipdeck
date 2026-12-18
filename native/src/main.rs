#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod dialogs;
mod dialogs_extra;
mod hints;
mod hotspot;
mod media;
mod mobile_remote;
mod outputs;
mod platform;
mod render;
mod theme;
mod workspace;

use app::NativeApp;
use eframe::egui;

fn window_icon() -> std::sync::Arc<egui::IconData> {
    match image::load_from_memory(include_bytes!("../assets/icon.png")) {
        Ok(image) => {
            let rgba = image.to_rgba8();
            let (width, height) = rgba.dimensions();
            std::sync::Arc::new(egui::IconData {
                rgba: rgba.into_raw(),
                width,
                height,
            })
        }
        Err(_) => std::sync::Arc::new(egui::IconData::default()),
    }
}

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    if let Some(index) = args.iter().position(|arg| arg == "--probe-media") {
        let Some(path) = args.get(index + 1) else {
            eprintln!("usage: worship-deck-native --probe-media <file> [frame-out.png]");
            std::process::exit(2);
        };
        match media::probe(path, 8.0) {
            Ok((frames, audio, duration)) => {
                println!(
                    "decoded frames={frames} audio={audio} duration_ms={:?}",
                    duration
                );
                let mut player = media::MediaPlayer::start(path, true, true, 0.0, false);
                let started = std::time::Instant::now();
                while started.elapsed().as_secs_f32() < 3.0 {
                    for _event in player.poll() {}
                    if let Some(frame) = player.take_frame() {
                        if let Some(out) = args.get(index + 2) {
                            if let Err(error) = media::save_frame_png(&frame, out) {
                                eprintln!("frame save failed: {error}");
                                std::process::exit(1);
                            }
                        }
                        player.close();
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                std::process::exit(0);
            }
            Err(error) => {
                eprintln!("probe failed: {error}");
                std::process::exit(1);
            }
        }
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Anggur Baru Worship Deck")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([940.0, 580.0])
        .with_icon(window_icon());
    // Keep the control window inside the primary work area so the status bar is
    // never hidden behind the taskbar, even when Windows cascades a new window.
    if let Some((work_x, work_y, work_w, work_h, scale)) = platform::primary_work_area() {
        let scale = scale as f32;
        let work_w = work_w as f32 / scale;
        let work_h = work_h as f32 / scale;
        let inner_w = 1280.0_f32.min((work_w - 32.0).max(940.0));
        let inner_h = 800.0_f32.min((work_h - 72.0).max(580.0));
        // 40pt covers the title bar and resize border of the outer window.
        let free_x = (work_w - inner_w - 16.0).max(0.0);
        let free_y = (work_h - inner_h - 40.0).max(0.0);
        viewport = viewport.with_inner_size([inner_w, inner_h]).with_position([
            work_x as f32 / scale + 8.0 + free_x * 0.5,
            work_y as f32 / scale + 4.0 + free_y * 0.35,
        ]);
    }
    let options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Wgpu,
        #[cfg(target_vendor = "win7")]
        wgpu_options: win7_wgpu_options(),
        ..Default::default()
    };
    eframe::run_native(
        "Anggur Baru Worship Deck",
        options,
        Box::new(|cc| Ok(Box::new(NativeApp::new(cc)))),
    )
}

#[cfg(target_vendor = "win7")]
fn win7_wgpu_options() -> eframe::WgpuConfiguration {
    use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    // Ignore any inherited WGPU_BACKEND override: this binary ships GL only.
    setup.instance_descriptor.backends = wgpu::Backends::GL;
    eframe::WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}
