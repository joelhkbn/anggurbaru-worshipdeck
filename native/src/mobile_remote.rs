use crate::hotspot::{self, Hotspot};
use eframe::egui;
use qrcode::{Color, QrCode};
use serde::Serialize;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{sync_channel, Receiver, SyncSender},
    Arc, Mutex,
};
use std::thread;
use std::time::{Duration, Instant};
use tiny_http::{Header, Method, Request, Response, Server};
use worship_core::presentation::{ControlSnapshot, OutputMode, RenderSlide};

const PORT: u16 = 8765;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Direction {
    Previous,
    Forward,
}

#[derive(Clone, Default, Debug, PartialEq, Eq, Serialize)]
struct Snapshot {
    revision: u64,
    title: String,
    current: String,
    next: String,
    mode: &'static str,
    index: usize,
    count: usize,
    operator: bool,
    enabled: bool,
    previous: bool,
    forward: bool,
}

fn bounded(s: &str, max: usize) -> String {
    s.chars().take(max).collect()
}
fn text_of(slide: Option<&RenderSlide>) -> String {
    slide.map(|s| bounded(&s.content, 2000)).unwrap_or_default()
}

impl Snapshot {
    fn from_control(c: Option<&ControlSnapshot>, enabled: bool) -> Self {
        let Some(c) = c else { return Self::default() };
        let mut state = Self {
            revision: c.revision,
            enabled,
            mode: match c.mode {
                OutputMode::Normal => "normal",
                OutputMode::Black => "black",
                OutputMode::ClearText => "clear_text",
                OutputMode::Logo => "logo",
            },
            ..Default::default()
        };
        if let Some(live) = &c.live {
            state.title = bounded(&live.title, 256);
            state.count = live.slide_count;
            if state.count > 0 {
                state.index = live.slide_index.saturating_add(1);
                state.current = text_of(live.slide.as_ref());
                state.next = text_of(live.next_slide.as_ref());
                if enabled && c.mode == OutputMode::Normal {
                    state.previous = live.slide_index > 0;
                    state.forward = live.slide_index.saturating_add(1) < live.slide_count;
                }
            }
        }
        state
    }
    fn permits(&self, d: Direction) -> bool {
        match d {
            Direction::Previous => self.previous,
            Direction::Forward => self.forward,
        }
    }
}

#[derive(Debug)]
struct Command {
    revision: u64,
    direction: Direction,
    issued: Instant,
}

struct RemoteServer {
    addr: SocketAddr,
    tokens: [String; 2],
    snapshot: Arc<Mutex<Snapshot>>,
    alive: Arc<AtomicBool>,
    commands: Receiver<Command>,
    qrs: [egui::TextureHandle; 2],
}

impl RemoteServer {
    fn start(ctx: &egui::Context) -> io::Result<Self> {
        let spot = hotspot::detect()?;
        let (server, addr, tokens, snapshot, alive, commands) = start_listener(spot, PORT, true)?;
        let mut qrs = Vec::new();
        for (i, token) in tokens.iter().enumerate() {
            match make_qr(ctx, &url(addr, token), i) {
                Ok(code) => qrs.push(code),
                Err(err) => {
                    alive.store(false, Ordering::Relaxed);
                    return Err(err);
                }
            }
        }
        let mut qrs = qrs.into_iter();
        let qrs = [qrs.next().unwrap(), qrs.next().unwrap()];
        drop(server);
        Ok(Self {
            addr,
            tokens,
            snapshot,
            alive,
            commands,
            qrs,
        })
    }
}
impl Drop for RemoteServer {
    fn drop(&mut self) {
        self.alive.store(false, Ordering::Relaxed);
    }
}
fn url(addr: SocketAddr, token: &str) -> String {
    format!("http://{addr}/#{token}")
}
fn make_qr(ctx: &egui::Context, url: &str, i: usize) -> io::Result<egui::TextureHandle> {
    let code = QrCode::new(url.as_bytes()).map_err(io::Error::other)?;
    let width = code.width();
    let size = width + 8;
    let mut img = egui::ColorImage::filled([size, size], egui::Color32::WHITE);
    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == Color::Dark {
                img.pixels[(y + 4) * size + x + 4] = egui::Color32::BLACK;
            }
        }
    }
    Ok(ctx.load_texture(
        format!("phone-session-{i}"),
        img,
        egui::TextureOptions::NEAREST,
    ))
}

type Listener = (
    Arc<Server>,
    SocketAddr,
    [String; 2],
    Arc<Mutex<Snapshot>>,
    Arc<AtomicBool>,
    Receiver<Command>,
);

fn start_listener(spot: Hotspot, port: u16, verify_adapter: bool) -> io::Result<Listener> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| io::Error::other("Gagal membuat sesi Remote."))?;
    let tokens = [hex(&bytes[..16]), hex(&bytes[16..])];
    let server = Arc::new(Server::http((spot.ip, port)).map_err(io::Error::other)?);
    let addr = server
        .server_addr()
        .to_ip()
        .ok_or_else(|| io::Error::other("Alamat hotspot tidak tersedia."))?;
    let origin = format!("http://{addr}");
    let state = Arc::new(Mutex::new(Snapshot::default()));
    let alive = Arc::new(AtomicBool::new(true));
    let (send, commands) = sync_channel(1);
    let worker = (
        Arc::clone(&server),
        tokens.clone(),
        Arc::clone(&state),
        Arc::clone(&alive),
    );
    thread::Builder::new()
        .name("abw-hotspot-remote".into())
        .spawn(move || {
            let (server, tokens, state, alive) = worker;
            let mut last_check = Instant::now();
            while alive.load(Ordering::Relaxed) {
                if verify_adapter && last_check.elapsed() >= Duration::from_secs(2) {
                    last_check = Instant::now();
                    if hotspot::detect().ok() != Some(spot) {
                        break;
                    }
                }
                match server.recv_timeout(Duration::from_millis(150)) {
                    Ok(Some(request)) if alive.load(Ordering::Relaxed) => {
                        handle(request, spot, addr, &origin, &tokens, &state, &send)
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            alive.store(false, Ordering::Relaxed);
        })?;
    Ok((server, addr, tokens, state, alive, commands))
}

fn hex(bytes: &[u8]) -> String {
    let digits = b"0123456789abcdef";
    bytes
        .iter()
        .flat_map(|b| {
            [
                digits[(b >> 4) as usize] as char,
                digits[(b & 15) as usize] as char,
            ]
        })
        .collect()
}

fn header<'a>(req: &'a Request, key: &'static str) -> Option<&'a str> {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(key))
        .map(|h| h.value.as_str())
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn reply(req: Request, code: u16, kind: &str, text: impl Into<String>) {
    let mut response = Response::from_string(text.into()).with_status_code(code);
    for (name, value) in [
        ("Content-Type", kind),
        ("Cache-Control", "no-store"),
        ("Referrer-Policy", "no-referrer"),
        ("X-Content-Type-Options", "nosniff"),
        ("X-Frame-Options", "DENY"),
        ("Content-Security-Policy", "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"),
    ] {
        if let Ok(h) = Header::from_bytes(name.as_bytes(), value.as_bytes()) { response.add_header(h); }
    }
    let _ = req.respond(response);
}

fn handle(
    req: Request,
    spot: Hotspot,
    addr: SocketAddr,
    origin: &str,
    tokens: &[String; 2],
    state: &Mutex<Snapshot>,
    queue: &SyncSender<Command>,
) {
    let plain = "text/plain; charset=utf-8";
    if !req
        .remote_addr()
        .is_some_and(|peer| matches!(peer.ip(), IpAddr::V4(ip) if spot.contains(ip)))
        || header(&req, "Host") != Some(addr.to_string().as_str())
    {
        return reply(req, 403, plain, "Akses hanya melalui hotspot.");
    }
    if req.method() == &Method::Get {
        let asset = match req.url() {
            "/" => Some((
                "text/html; charset=utf-8",
                include_str!("phone_remote.html"),
            )),
            "/remote.css" => Some(("text/css; charset=utf-8", include_str!("phone_remote.css"))),
            "/remote.js" => Some((
                "text/javascript; charset=utf-8",
                include_str!("phone_remote.js"),
            )),
            _ => None,
        };
        if let Some((mime, content)) = asset {
            return reply(req, 200, mime, content);
        }
    }
    let token = header(&req, "Authorization").and_then(|value| value.strip_prefix("Bearer "));
    let Some(role) = token.and_then(|t| tokens.iter().position(|key| same(t, key))) else {
        return reply(req, 401, plain, "Pindai QR untuk memulai sesi.");
    };
    let Ok(snapshot) = state.lock().map(|s| s.clone()) else {
        return reply(req, 503, plain, "Remote tidak tersedia.");
    };
    if req.method() == &Method::Get && req.url() == "/api/state" {
        let mut s = snapshot;
        s.operator = role == 1;
        if !s.operator {
            s.enabled = false;
            s.previous = false;
            s.forward = false;
        }
        let Ok(json) = serde_json::to_string(&s) else {
            return reply(req, 503, plain, "Status tidak tersedia.");
        };
        return reply(req, 200, "application/json; charset=utf-8", json);
    }
    let direction = match (req.method(), req.url()) {
        (&Method::Post, "/api/previous") => Direction::Previous,
        (&Method::Post, "/api/forward") => Direction::Forward,
        _ => return reply(req, 404, plain, "Tidak ditemukan."),
    };
    if role != 1
        || !snapshot.enabled
        || header(&req, "Origin") != Some(origin)
        || req.body_length().unwrap_or(1) != 0
    {
        return reply(req, 403, plain, "Kontrol tidak diizinkan.");
    }
    if header(&req, "X-Worship-Revision").and_then(|r| r.parse::<u64>().ok())
        != Some(snapshot.revision)
        || !snapshot.permits(direction)
    {
        return reply(
            req,
            409,
            plain,
            "Slide sudah berubah atau tidak ada slide berikutnya.",
        );
    }
    if queue
        .try_send(Command {
            revision: snapshot.revision,
            direction,
            issued: Instant::now(),
        })
        .is_err()
    {
        return reply(req, 409, plain, "Masih ada perintah sebelumnya.");
    }
    reply(req, 202, plain, "Diterima.");
}

#[derive(Default)]
pub struct MobileRemote {
    pub open: bool,
    pub enabled: bool,
    server: Option<RemoteServer>,
    message: String,
}

impl MobileRemote {
    pub fn running(&self) -> bool {
        self.server.is_some()
    }
    pub fn tick(&mut self, c: Option<&ControlSnapshot>, can_control: bool) -> Option<Direction> {
        let server = self.server.as_ref()?;
        if !server.alive.load(Ordering::Relaxed) {
            self.server = None;
            self.enabled = false;
            self.message = "Hotspot terputus. Nyalakan lagi dan mulai sesi baru.".into();
            return None;
        }
        let snapshot = Snapshot::from_control(c, can_control && self.enabled);
        if let Ok(mut shared) = server.snapshot.try_lock() {
            *shared = snapshot.clone();
        }
        server.commands.try_recv().ok().and_then(|command| {
            (command.issued.elapsed() <= Duration::from_millis(900)
                && snapshot.revision == command.revision
                && snapshot.permits(command.direction))
            .then_some(command.direction)
        })
    }

    pub fn draw(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let mut open = self.open;
        egui::Window::new("Remote HP · Mobile Hotspot").open(&mut open)
            .anchor(egui::Align2::CENTER_CENTER, [0., 0.]).resizable(false).show(ctx, |ui| {
            ui.heading("HP jadi remote, laptop tetap menayangkan");
            ui.label("Nyalakan Mobile Hotspot di Pengaturan Windows. Hubungkan HP ke hotspot itu.");
            if self.server.is_none() {
                if ui.button("Mulai server hotspot").clicked() {
                    match RemoteServer::start(ctx) {
                        Ok(server) => { self.server = Some(server); self.enabled = false; self.message.clear(); }
                        Err(err) => self.message = format!("Server belum aktif: {err}"),
                    }
                }
            } else if ui.button("Matikan server & cabut akses").clicked() {
                self.server = None;
                self.enabled = false;
                self.message.clear();
            }
            if !self.message.is_empty() { ui.label(&self.message); }
            if let Some(s) = &self.server {
                ui.separator();
                ui.checkbox(&mut self.enabled, "Izinkan HP operator mengganti slide yang sudah Live");
                ui.label("Jangan bagikan QR operator ke penonton. Gunakan hotspot dengan kata sandi.");
                ui.horizontal(|ui| {
                    for (i, title) in ["Monitor (lihat saja)", "Remote (operator)"].iter().enumerate() {
                        ui.vertical(|ui| {
                            ui.label(*title);
                            ui.image((s.qrs[i].id(), egui::vec2(204., 204.)));
                            if ui.button("Salin tautan sesi").clicked() { ctx.copy_text(url(s.addr, &s.tokens[i])); }
                        });
                    }
                });
                ui.label(format!("Alamat server: http://{}", s.addr));
                ui.label("Menutup panel ini tidak mematikan server. Matikan server setelah ibadah.");
            }
        });
        self.open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;

    fn http(
        addr: SocketAddr,
        method: &str,
        path: &str,
        token: Option<&str>,
        extra: &str,
    ) -> String {
        let mut stream = TcpStream::connect(addr).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let auth = token
            .map(|t| format!("Authorization: Bearer {t}\r\n"))
            .unwrap_or_default();
        write!(stream, "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n{auth}{extra}Content-Length: 0\r\n\r\n").unwrap();
        let mut result = String::new();
        stream.read_to_string(&mut result).unwrap();
        result
    }
    #[test]
    fn hotspot_protocol_requires_pairing_and_scopes_control() {
        let (_srv, addr, tokens, shared, alive, commands) =
            start_listener(Hotspot::loopback(), 0, false).unwrap();
        let _guard = Stop(alive);
        *shared.lock().unwrap() = Snapshot {
            revision: 9,
            enabled: true,
            forward: true,
            title: "Latihan".into(),
            ..Default::default()
        };
        assert!(http(addr, "GET", "/", None, "").contains("Worship Deck"));
        assert!(http(addr, "GET", "/api/state", None, "").starts_with("HTTP/1.1 401"));
        let viewer = http(addr, "GET", "/api/state", Some(&tokens[0]), "");
        assert!(viewer.contains("\"operator\":false") && viewer.contains("\"forward\":false"));
        let valid = format!("Origin: http://{addr}\r\nX-Worship-Revision: 9\r\n");
        assert!(http(addr, "POST", "/api/forward", Some(&tokens[0]), &valid)
            .starts_with("HTTP/1.1 403"));
        assert!(
            http(addr, "POST", "/api/forward", Some(&tokens[1]), "").starts_with("HTTP/1.1 403")
        );
        assert!(http(
            addr,
            "POST",
            "/api/forward",
            Some(&tokens[1]),
            &valid.replace("X-Worship-Revision: 9", "X-Worship-Revision: 8")
        )
        .starts_with("HTTP/1.1 409"));
        assert!(http(addr, "POST", "/api/forward", Some(&tokens[1]), &valid)
            .starts_with("HTTP/1.1 202"));
        assert_eq!(
            commands
                .recv_timeout(Duration::from_secs(1))
                .unwrap()
                .direction,
            Direction::Forward
        );
        shared.lock().unwrap().enabled = false;
        assert!(http(addr, "POST", "/api/forward", Some(&tokens[1]), &valid)
            .starts_with("HTTP/1.1 403"));
    }
    use worship_core::presentation::{PresentationEngine, PresentedItem};
    fn test_song(title: &str, lines: &[&str]) -> PresentedItem {
        PresentedItem {
            item_type: "song".into(),
            title: title.into(),
            slides: lines
                .iter()
                .map(|line| RenderSlide {
                    content: (*line).into(),
                    tag_type: "verse".into(),
                    tag_label: "Verse".into(),
                    reference: None,
                    style: Default::default(),
                })
                .collect(),
            show_labels: true,
            show_reference: false,
            media: None,
            background: None,
            audio: None,
            audio_volume: 1.0,
            audio_muted: false,
            audio_loop: false,
        }
    }
    #[test]
    fn operator_queue_rechecks_local_priority_revision_and_access_before_navigation() {
        let (_srv, addr, tokens, snapshot, alive, commands) =
            start_listener(Hotspot::loopback(), 0, false).unwrap();
        let ctx = egui::Context::default();
        let qrs = std::array::from_fn(|i| make_qr(&ctx, &url(addr, &tokens[i]), i).unwrap());
        let operator = tokens[1].clone();
        let mut remote = MobileRemote {
            enabled: true,
            server: Some(RemoteServer {
                addr,
                tokens,
                snapshot,
                alive: alive.clone(),
                commands,
                qrs,
            }),
            ..Default::default()
        };
        let mut engine = PresentationEngine::new();
        engine.go_live_item("one".into(), test_song("Live", &["Satu", "Dua", "Tiga"]), 0);
        let send = |revision: u64| {
            let headers = format!("Origin: http://{addr}\r\nX-Worship-Revision: {revision}\r\n");
            assert!(
                http(addr, "POST", "/api/forward", Some(&operator), &headers)
                    .starts_with("HTTP/1.1 202")
            );
        };
        let first = engine.control_snapshot();
        assert_eq!(remote.tick(Some(&first), true), None);
        send(first.revision);
        assert_eq!(remote.tick(Some(&first), false), None);
        assert_eq!(remote.tick(Some(&first), true), None);
        send(first.revision);
        remote.enabled = false;
        assert_eq!(remote.tick(Some(&first), true), None);
        remote.enabled = true;
        assert_eq!(remote.tick(Some(&first), true), None);
        send(first.revision);
        engine.next_slide();
        let second = engine.control_snapshot();
        assert_eq!(remote.tick(Some(&second), true), None);
        send(second.revision);
        assert_eq!(remote.tick(Some(&second), true), Some(Direction::Forward));
        send(second.revision);
        alive.store(false, Ordering::Relaxed);
        assert_eq!(remote.tick(Some(&second), true), None);
        assert!(!remote.enabled && !remote.running());
    }
    #[test]
    fn derives_remote_from_real_live_engine_without_exposing_preview() {
        let mut engine = PresentationEngine::new();
        engine.go_live_item("one".into(), test_song("Live", &["Satu", "Dua"]), 0);
        let initial = Snapshot::from_control(Some(&engine.control_snapshot()), true);
        assert_eq!((&*initial.current, &*initial.next), ("Satu", "Dua"));
        assert!(initial.forward && !initial.previous);
        engine.next_slide();
        let moved = Snapshot::from_control(Some(&engine.control_snapshot()), true);
        assert_ne!(moved.revision, initial.revision);
        assert_eq!((&*moved.current, &*moved.next), ("Dua", ""));
        assert!(!moved.forward && moved.previous);
        let mut black = engine.control_snapshot();
        black.mode = OutputMode::Black;
        let guarded = Snapshot::from_control(Some(&black), true);
        assert!(!guarded.forward && !guarded.previous);
        let locked = Snapshot::from_control(Some(&engine.control_snapshot()), false);
        assert!(!locked.previous);
    }

    struct Stop(Arc<AtomicBool>);
    impl Drop for Stop {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Relaxed);
        }
    }
}
