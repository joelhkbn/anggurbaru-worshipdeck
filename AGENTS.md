# AGENTS.md — Anggur Baru Worship Deck 1.0.0

This file is the engineering contract for agents and contributors. It supersedes the old Tauri/React/WebView2 instructions. If code and this document disagree, fix the code or update this document deliberately; do not preserve obsolete browser architecture.

## 1. Product identity

Use [ubiquitous_language.md](ubiquitous_language.md) as the source of truth for domain terminology. Agree on new terms there before implementing them.

**Anggur Baru Worship Deck** is a single-user, offline, native Windows desktop application for worship presentation. It is a ground-up native rewrite inspired by the **observed workflow** of EasyWorship 2009, not a code port and not a browser app.

Non-negotiable product rules:

1. **Native only.** The UI must run in-process using Rust + egui/eframe + wgpu. Do not reintroduce WebView2, Tauri, HTML, React, Vite, JavaScript UI, or a browser-based renderer in the desktop app. The optional, separately served Mobile Hotspot companion is a phone browser client, never the desktop UI or projector renderer.
2. **No cloud by default.** No telemetry, analytics, cloud APIs, API keys, accounts, or cookies. The explicitly enabled Mobile Hotspot companion may serve the phone screen on the Windows Mobile Hotspot adapter only; no listener or network traffic by default. Media and lyrics are user-supplied; bundled Bible packages are imported locally under their own documented licenses.
3. **No unlicensed content.** Do not add EasyWorship code/assets, commercial lyrics, or media you cannot license. Third-party Bible data may be bundled only when its license is explicit and documented: AYT is non-commercial with attribution (see `bibles/LICENSE-AYT.txt`), WEB is public domain. Sample content must be original or public domain and documented.
4. **No license/DRM circumvention.** EasyWorship analysis is read-only interoperability. Never inspect or bypass activation, licensing, DRM, or update enforcement.
5. **Preview/Live/Schedule independence is sacred.** Preparing an item must never mutate what is on air. Go Live is an explicit command.
6. **Stage privacy.** Audience output never receives stage notes or stage-only alerts. Stage snapshots and audience snapshots are assembled separately.
7. **No dead controls.** Do not render a button that does nothing. Disable it with a reason or omit it.
8. **No functional redundancy.** Prefer one primary control per action. Menus may mirror toolbar actions; do not add third and fourth copies of Go Live/mode buttons.
9. **Original code only.** Implement behavior from observation and public interface structure; never paste decompiled EasyWorship code.

## 2. Runtime architecture

Cargo workspace (resolver 2):

```
Cargo.toml
core/                      worship_core (domain + persistence + service)
  src/db.rs                SQLite schema, WAL, migrations
  src/models.rs            serializable domain/snapshot models
  src/songs.rs             song CRUD, lyric parser, bundles
  src/scripture.rs         Bible JSON/.ewb import, reference lookup, slide splitting
  src/easyworship.rs       read-only EasyWorship song/schedule import (Songs.DB, .ews)
  src/media.rs             managed media import/hash/dimensions/thumbnails
  src/backgrounds.rs       background CRUD/resolution
  src/schedule.rs          schedules, items, snapshots, check/relink, global background
  src/presentation.rs      authoritative Preview/Live engine
  src/alerts.rs            alert presets and active alerts
  src/project.rs           portable .abw project import/export
  src/backup.rs            library backup/restore/export
  src/settings.rs          persisted settings, geometry, session marker
  src/service.rs           WorshipService: owns DB/engine and orchestration
  src/paths.rs             data location compatible with the legacy shell
native/                    worship-deck-native (single native executable)
  src/main.rs              CLI probe + eframe entrypoint + window icon
  src/app.rs               NativeApp state, actions, media synchronization, hotkeys
  src/workspace.rs         classic Schedule/Preview/Live layout and resource browser
  src/dialogs.rs           schedules, song editor, settings, check, about/shortcuts
  src/dialogs_extra.rs     item settings, backgrounds, alerts, Bible/media confirms
  src/render.rs            slide rendering, auto-fit text, backgrounds, alerts
  src/outputs.rs           audience/stage native viewports
  src/media.rs             Media Foundation decode + cpal audio engine
  src/assets.rs            image/texture cache and video frame textures
  src/platform.rs          monitor enumeration, native file dialogs, Explorer
  src/theme.rs             palettes, Windows font loading, egui styles
```

Additional directories:

- `fixtures/` — original test media (no external content).
- `sample-project/` — demo `.abw`, songs JSON, Bible JSON.
- `bibles/` — paket AYT/WEB yang diimpor secara eksplisit, dengan lisensi/atribusi terpisah (AYT non-komersial; WEB public domain).
- `docs/` — EasyWorship structure/functional analysis, screenshots.
- `archive/` — immutable snapshot of the removed Tauri web app.
- `EasyWorship-RE/` (outside this repo) — read-only REA evidence/tooling.

### 2.1 Ownership and state

- `WorshipService` owns the SQLite connection and `PresentationEngine`; native UI must not open SQLite directly or mutate the engine directly except through public service methods.
- `PresentationEngine` is the single source of truth for schedule/preview/live/output mode/alerts. UI snapshots are derived; never maintain a second copy of preview/live logic.
- Native media playback is UI-side, synchronized from engine playback state. Engine status changes still go through service methods (`set_live_media_playing`, `report_media_ended`, etc.).
- The UI may cache lists (songs/media/backgrounds/bibles) for responsiveness, but mutations must go through service calls and then reload.

### 2.2 Threading

- Media decode runs on per-player threads. Audio is rendered through cpal/WASAPI.
- The UI thread polls frame slots and events; never block on media decode or file dialogs.
- Database operations in the service are synchronous but short. Do not add long blocking work to the egui update loop; move it to a thread if it can exceed a frame or two.
- Whole-Bible keyword search is the exception: `WorshipService::spawn_scripture_search` scans on a worker thread with its own SQLite read connection and returns a receiver; the UI polls it in `on_tick`, drops stale results, and never blocks the frame. Keep result ordering canonical (books in canon order) and do not open SQLite directly from UI code.
- Media threads must never call egui or SQLite.

## 3. Data compatibility

- Default data directory: `%APPDATA%\id.anggurbaru.worshipdeck` (same identifier used by the previous shell).
- Override: `ABW_DATA_DIR`; bootstrap: `%APPDATA%\id.anggurbaru.worshipdeck\data-location.json`.
- Files: `library.db`, `media/`, `thumbnails/`, `backups/`, `projects/`, `logs/`.
- SQLite is WAL with foreign keys and migrations (`core/src/db.rs`). Never drop or rename tables without a migration and tests.
- Existing user data must remain readable. If schema changes, add a migration and test reopen/migration paths.
- Portable project is `.abw` (ZIP) with manifest/schedule/snapshots; library backup is `.abbackup`.
- EasyWorship song import (`core/src/easyworship.rs`) is read-only: it parses `Songs.DB`/`Songs.MB`/`Songs.VAL` or `.dat` ZIP directly, without BDE, and writes only new songs into the Worship Deck SQLite library after explicit user confirmation. It must not read or write licensing/activation data, media, backgrounds, or the source database.
- EasyWorship `.ews` schedule import is read-only and currently covers the v5 song record (fixed 0x718 record, zlib RTF blob referenced at record +0x320). Non-song item types (scripture, media, PowerPoint, DVD, audio) are skipped with warnings rather than guessed. It must never write to the `.ews` file.
- EasyWorship `.ewb` Bible import is read-only: 66-book table, zlib verse blocks, cp1252 text. The file carries no copyright/license metadata, so import requires user-supplied name/language/copyright/license/source and explicit license confirmation. Never extract or bundle copyrighted translation text; HCSB or other copyrighted files must not be used as fixtures or bundled.
- Bundled Bible packages live in `bibles/` and are imported explicitly through the app. Preserve their metadata, attribution and license text. AYT data is non-commercial only; WEB is public domain with an eBible.org trademark notice. Do not relicense, strip notices, or embed AYT/WEB text into the executable.
- Bible comparison must resolve the same reference in both versions; missing verses/versification differences must surface as per-version warnings, not silently substitute text.

## 4. Build, run, test

Requires Windows 10/11 x64, Rust stable MSVC, and the Windows SDK/media components already used by the OS.

```powershell
cargo fmt --all
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo build --release -p worship-deck-native
cargo run -p worship-deck-native
```

Real media decode smoke test:

```powershell
cargo run -p worship-deck-native -- --probe-media "fixtures\media\worship-test-video.mp4" "target\probe.png"
cargo test -p worship-deck-native -- --ignored   # requires MF + audio device
```

The app executable is `target/release/worship-deck-native.exe`. Packaging/installer lives in `installer/`.

Testing rules:

- Do not claim a test passed unless it was actually executed and the output observed.
- Core tests must cover domain logic and persistence; every bug fix needs a regression test where practical.
- Media/output changes require a real Media Foundation probe and, where possible, manual audience/stage verification.
- UI changes require launching the native app and using the feature in a browser-free environment; capture/verify screenshots.
- Before release: fmt, check, clippy, workspace tests, ignored media test, release build, launch, basic end-to-end flow, checksums.

## 5. Native UI conventions

- Layout puts Jadwal and the Pustaka (Lagu, Alkitab, Media) on the left, Preview slide list and canvas in the center, and Daftar slide Live above the Monitor/Latar tabs on the right. Monitor Live is the default tab. The menu and toolbar sit above the workspace, with the status bar below.
- Click a Media tile in the Pustaka to load it into Preview. Use + Jadwal to add the selection to the Jadwal. Latar stays in the Live panel. Output toggles live in the Live header `Layar` menu (plus F7/F8); Esc closes the stage monitor from either the stage window or the control window.
- Media is the catalog of standalone presentation items. Impor latar registers images and videos as background assets, using the same file and asset ID. Database migration 2 classifies existing visual assets as backgrounds and preserves existing Schedule references.
- Use `native/src/workspace.rs` for layout and `dialogs*.rs` for modal/window forms. Use service data; never fetch SQLite in UI code.
- Workspace splitters (left/right columns, schedule/resources, preview list/canvas, live/browser) are resizable. `AppSettings::layout_locked` freezes them; `Alat → Atur ulang tata letak` resets via the layout epoch. Keep these invariants when adding panels; do not hardcode sizes that ignore the lock.
- `AppSettings::ui_scale` is applied through `Context::set_zoom_factor`; default is 1.0 (100%). UI fonts and controls must remain legible at that scale, and must also tolerate 125–150% when the operator raises it; avoid layouts that require more than the default window width.
- Every mutation goes through `AppAction`/`WorshipService`; direct field edits are allowed only for UI-only state (text buffers, filters, window toggles).
- Bible search is real-time (debounced) and accepts a reference or keyword; the resource panel keeps the active chapter visible in a scrollable body while the search field and Pratinjau / + Jadwal / Salin actions stay in a fixed dock. Keyword hits are highlighted, the focus verse scrolls into view, and chapter/result navigation must not mutate the schedule. A resource preview is loaded without touching the schedule and is immediately Go-Live capable; clicking a verse updates Preview. F5 sends it Live. Verse text must stay selectable, and **Salin** copies reference + verse text. Keep the eframe `clipboard` feature enabled in `native/Cargo.toml`; without it `Context::copy_text` never reaches the Windows clipboard.
- Long titles must be truncated in headers/transport; do not let labels push controls offscreen.
- Windows must be centered (`anchor`) for forms, resizable where content scrolls.
- All user-facing strings are Indonesian; keep production/operator terms (Live, Preview, Schedule, Black, Clear, Logo, Go Live, Alert, VJ) consistent.
- Colors/typography come from `Theme`/`Palette`; do not hardcode random colors. Stage output intentionally uses a dark high-contrast palette.
- Use `Theme::operator` for controls and `Theme::palette` for output rendering. Keep the animated operator gradient out of audience and stage viewports.
- Latar Live Mandiri uses the existing VJ actions and a background-only Live view with zero slides. Keep Preview independent and omit slide counters and navigation for this view.
- Use native file dialogs (`rfd` through `platform.rs`) and native Explorer opening; no browser file inputs.

## 6. Rendering and output invariants

- Text rendering is implemented in `render.rs`; auto-fit must respect `settings.auto_fit_min_px`, safe margin, alignment and valign.
- Backgrounds: color, gradient, image, video. Item overrides come from resolved snapshots; do not re-resolve DB state in the renderer.
- Preview video shows only a thumbnail or a single decoded first frame; no preview playback controls, badge, or placeholder overlay. A short-lived muted decoder may be used solely to capture that first frame, then it must close. Only Live owns video/background playback. Do not reintroduce preview autoplay.
- Media playback: Media Foundation RGB32 frames are top-down; explicit rotation (`MF_MT_VIDEO_ROTATION`) is applied in `native/src/media.rs`. Do not blindly flip rows.
- Foreground media videos always play once (no loop); background and VJ videos loop by default. Enforce this in the presented snapshot and the player, not only in UI toggles.
- Audience and stage are native egui viewports. Fullscreen placement uses monitor rects in egui points (`system DPI × UI zoom`, not `GetDpiForMonitor` alone); undersizing shifts output text left. Borderless fullscreen windows must be raised with `SetWindowPos(HWND_TOPMOST, monitor rect, SWP_NOACTIVATE)` so the Windows taskbar does not cover them. Do not use winit `Fullscreen` here: it has triggered WGPU swapchain panics on tested systems. F7/F8 are output visibility shortcuts.
- Output modes must remain non-destructive: Black/Clear/Logo only alter rendering and (for Black/Logo) media pause state.
- Stage notes/stage alerts never enter audience snapshots or audience viewports.
- No placeholder UI or decorative fake media. If a feature cannot be genuinely implemented, omit it and document the limitation.

## 7. EasyWorship analysis boundaries

- Analysis: `docs/EASYWORSHIP_2009_ROOT_ANALYSIS.md` (deep binary/RTTI/data report), `docs/EASYWORSHIP_2009_ARCHITECTURE.md`, `docs/EASYWORSHIP_2009_FUNCTIONAL_ANALYSIS.md`.
- Evidence/tooling: sibling directory `EasyWorship-RE/` (read-only target copies, REA evidence, DFM extractor).
- Allowed: observe UI/workflow, inspect structure/data formats for interoperability, record behavior, and import user-owned song libraries read-only through the documented importer.
- Forbidden: copy EasyWorship code/assets/content, bundle BDE, convert unauthorized copyrighted Bible plugins, bypass licensing/DRM, distribute EasyWorship demo content, or import schedules/media/backgrounds without a separate lawful converter and user confirmation. AYT/WEB bundled data is allowed only under `bibles/` terms.
- If extending analysis, use REA in read-only mode and record evidence; never write to the target executable or the EasyWorship data directory.

## 8. Change checklist

Before considering a change complete:

1. Does it preserve Preview/Live/Schedule independence?
2. Does it preserve stage privacy and output-mode semantics?
3. Does it add a dead button, duplicate action, or redundant UI surface?
4. Does it require a schema/service migration? If so, add migration and tests.
5. Are errors surfaced to the user without crashing the app?
6. Are destructive operations confirmed (songs, items, schedules, backgrounds, media, restores)?
7. Did you run fmt/check/tests/clippy and the relevant manual native flow?
8. Update README/BUILD_REPORT/AGENTS when behavior or commands change.

## 9. Known limitations

- No PowerPoint/DVD/web-feed/online Bible/SongSelect/cloud; they are deliberately out of scope.
- EasyWorship library import covers only the Songs table and RTF lyrics. `.ews` import covers song items only; scripture/media/PowerPoint/DVD/audio items, backgrounds, profiles, and Report/CCLI exports are not imported. `.ewb` import assumes the standard 66-book Protestant order and requires user-supplied license metadata.
- Video decoding depends on Windows Media Foundation codecs installed on the machine; unsupported codecs surface errors.
- Only one audience + one stage viewport; multi-audience would be additive.
- Fade/cut transitions only; EasyWorship's full transition families are not bundled.
- No browser test framework; verification is Rust tests + Media Foundation probes + manual native E2E + screenshots.
- Legacy Tauri app is archived, not maintained. Do not patch it or reintroduce WebView2.

## Release v1.0.0

- The public version is 1.0.0. The pre-release 2.0.0 label was internal. Preserve the existing APP_IDENTIFIER, data paths and schema.
- Automatic backup runs only through WorshipService::poll_automatic_backup after the first UI frame. The worker opens its own SQLite connection. Live pauses at checkpoints and Stop Live resumes. Cancel before managed-file mutations or shutdown. Keep synchronous manual backup off the startup and periodic UI paths.
- Help uses docs/PANDUAN.md and docs/CEPAT.md at compile time. Use unique level-two topic headings and plain text paragraphs. Rebuild before running tools/package.ps1.

- On dev/v1.3 keep Audience recovery in native UI. Never substitute a missing monitor. Preserve Live navigation, Preview and Stop Live. Revalidate destination on explicit confirmation.

## Packaging dev/v1.3

Run tools/test-beta-package.ps1 before tools/package.ps1 for v1.3.0-beta.1. Keep the Beta installation folder, shortcuts and uninstall keys separate from stable. Both use the same library. Keep v1.0.0 marked latest stable. Verify the uploaded SHA-256 digests.
