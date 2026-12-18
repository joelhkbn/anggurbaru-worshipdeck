use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use worship_core::error::{AppError, AppResult};
use worship_core::models::MonitorInfo;

use windows::core::{s, w, BOOL, HRESULT, PCWSTR};
use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetDC, GetDeviceCaps, GetMonitorInfoW, MonitorFromPoint, ReleaseDC, HDC,
    HMONITOR, LOGPIXELSX, MONITORINFOEXW, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetWindowThreadProcessId, SetWindowPos, HWND_TOPMOST, MONITORINFOF_PRIMARY,
    SWP_NOACTIVATE, SWP_SHOWWINDOW,
};

// GetDpiForMonitor was added in Windows 8.1. Resolve it only from System32
// so its absence on Windows 7 doesn't stop the process before startup.
fn monitor_dpi(handle: HMONITOR) -> u32 {
    type GetMonitorDpi = unsafe extern "system" fn(HMONITOR, i32, *mut u32, *mut u32) -> HRESULT;
    static GET_MONITOR_DPI: OnceLock<Option<GetMonitorDpi>> = OnceLock::new();
    let get_dpi = GET_MONITOR_DPI.get_or_init(|| unsafe {
        // Keep the DLL loaded for the life of the cached function pointer.
        let dll = LoadLibraryExW(w!("shcore.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        let address = GetProcAddress(dll, s!("GetDpiForMonitor"))?;
        Some(std::mem::transmute::<_, GetMonitorDpi>(address))
    });
    if let Some(get_dpi) = get_dpi {
        let (mut x, mut y) = (0, 0);
        // MDT_EFFECTIVE_DPI = 0.
        if unsafe { get_dpi(handle, 0, &mut x, &mut y) }.is_ok() && x > 0 {
            return x;
        }
    }
    // Windows 7 has a system-wide DPI rather than modern per-monitor DPI.
    unsafe {
        let dc = GetDC(None);
        if !dc.is_invalid() {
            let x = GetDeviceCaps(Some(dc), LOGPIXELSX);
            let _ = ReleaseDC(None, dc);
            if x > 0 {
                return x as u32;
            }
        }
    }
    96
}

unsafe extern "system" fn enumerate_monitor(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let monitors = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
    monitors.push(monitor);
    BOOL(1)
}

pub fn list_monitors() -> AppResult<Vec<MonitorInfo>> {
    let mut handles: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(enumerate_monitor),
            LPARAM(&mut handles as *mut _ as isize),
        );
    }
    if handles.is_empty() {
        return Err(AppError::msg(
            "Tidak ada monitor yang terdeteksi. Sambungkan layar lalu coba lagi.",
        ));
    }
    let mut monitors = Vec::new();
    for handle in handles {
        let mut info = MONITORINFOEXW::default();
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if !unsafe { GetMonitorInfoW(handle, &mut info.monitorInfo) }.as_bool() {
            continue;
        }
        let dpi_x = monitor_dpi(handle);
        let device = String::from_utf16_lossy(
            &info.szDevice[..info
                .szDevice
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(info.szDevice.len())],
        );
        let short = device.strip_prefix(r"\\.\").unwrap_or(&device);
        let width =
            (info.monitorInfo.rcMonitor.right - info.monitorInfo.rcMonitor.left).max(0) as u32;
        let height =
            (info.monitorInfo.rcMonitor.bottom - info.monitorInfo.rcMonitor.top).max(0) as u32;
        let x = info.monitorInfo.rcMonitor.left;
        let y = info.monitorInfo.rcMonitor.top;
        monitors.push(MonitorInfo {
            key: format!("{}|{}x{}|{},{}", device, width, height, x, y),
            name: format!("{} ({}×{})", short, width, height),
            width,
            height,
            x,
            y,
            scale_factor: (dpi_x as f64 / 96.0).max(0.5),
            is_primary: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        });
    }
    if monitors.is_empty() {
        return Err(AppError::msg(
            "Informasi monitor tidak dapat dibaca. Periksa konfigurasi layar Windows.",
        ));
    }
    Ok(monitors)
}

/// Work area of the primary monitor (physical pixels) plus its DPI scale.
///
/// Used to keep the control window inside the usable desktop: on some
/// machines the default cascade places a 1280x800 window partly behind the
/// taskbar, which hides the status bar.
pub fn primary_work_area() -> Option<(i32, i32, u32, u32, f64)> {
    let handle = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    if handle.0.is_null() {
        return None;
    }
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
    if !unsafe { GetMonitorInfoW(handle, &mut info.monitorInfo) }.as_bool() {
        return None;
    }
    let dpi_x = monitor_dpi(handle);
    let work = info.monitorInfo.rcWork;
    Some((
        work.left,
        work.top,
        (work.right - work.left).max(0) as u32,
        (work.bottom - work.top).max(0) as u32,
        (dpi_x as f64 / 96.0).max(0.5),
    ))
}

/// Raises a fullscreen output window above the Windows taskbar. The viewport
/// is already borderless and monitor-sized; this only fixes z-order without
/// changing styles or triggering a winit fullscreen transition.
pub fn raise_output_window(title: &str, monitor: &MonitorInfo) -> bool {
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let Ok(hwnd) = (unsafe { FindWindowW(None, PCWSTR(wide.as_ptr())) }) else {
        return false;
    };
    if hwnd.0.is_null() {
        return false;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != unsafe { GetCurrentProcessId() } {
        return false;
    }
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            monitor.x,
            monitor.y,
            monitor.width as i32,
            monitor.height as i32,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        )
    }
    .is_ok()
}

pub fn reveal_in_explorer(path: &Path) -> AppResult<()> {
    std::process::Command::new("explorer")
        .arg(path)
        .spawn()
        .map_err(|e| AppError::msg(format!("Tidak dapat membuka folder di Explorer: {e}")))?;
    Ok(())
}

pub fn pick_background_files() -> Option<Vec<PathBuf>> {
    rfd::FileDialog::new()
        .set_title("Impor latar")
        .add_filter(
            "Gambar dan video",
            &["png", "jpg", "jpeg", "webp", "bmp", "mp4", "m4v", "mov"],
        )
        .pick_files()
}

pub fn pick_files(title: &str) -> Option<Vec<PathBuf>> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(
            "Media yang didukung",
            &[
                "png", "jpg", "jpeg", "webp", "bmp", "mp4", "m4v", "mov", "mp3", "wav", "m4a",
                "aac",
            ],
        )
        .add_filter("Gambar", &["png", "jpg", "jpeg", "webp", "bmp"])
        .add_filter("Video", &["mp4", "m4v", "mov"])
        .add_filter("Audio", &["mp3", "wav", "m4a", "aac"])
        .pick_files()
}

pub fn pick_file(title: &str, filter_name: &str, extensions: &[&str]) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .add_filter(filter_name, extensions)
        .pick_file()
}

pub fn pick_folder(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_folder()
}

pub fn save_file(
    title: &str,
    file_name: &str,
    filter_name: &str,
    extensions: &[&str],
) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(title)
        .set_file_name(file_name)
        .add_filter(filter_name, extensions)
        .save_file()
}

pub fn bundled_bible_path(code: &str) -> Option<PathBuf> {
    if !code.chars().all(|ch| ch.is_ascii_alphanumeric()) {
        return None;
    }
    let file_name = format!("{}.json", code.to_ascii_uppercase());
    let mut candidates = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("bibles").join(&file_name));
        }
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("bibles")
            .join(&file_name),
    );
    candidates.into_iter().find(|path| path.is_file())
}

/// Physical window bounds, independent of the operator's egui zoom.
pub fn operator_bounds() -> Option<RECT> {
    let title = windows::core::w!("Anggur Baru Worship Deck");
    let hwnd = unsafe { FindWindowW(None, title) }.ok()?;
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if pid != unsafe { GetCurrentProcessId() } {
        return None;
    }
    let mut rect = RECT::default();
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rect) }.ok()?;
    Some(rect)
}

pub fn overlaps_operator(m: &MonitorInfo, rect: &RECT) -> bool {
    rect.right > m.x
        && rect.left < m.x + m.width as i32
        && rect.bottom > m.y
        && rect.top < m.y + m.height as i32
}
