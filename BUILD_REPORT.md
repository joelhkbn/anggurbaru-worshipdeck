# Anggur Baru Worship Deck v1.0.0

## Rilis Windows x64, 12 Desember 2026

- Nomor publik pertama 1.0.0 menggantikan label build internal 2.0.0. Lokasi data tetap sama.
- Cadangan otomatis setelah frame pertama, dengan koneksi SQLite terpisah. Worker berhenti di titik pemeriksaan saat Live. Penyalinan dan SHA-256 dibagi per 128 KiB. Stop Live melanjutkan pekerjaan. Penutupan, pemulihan atau perubahan berkas yang berpotensi bentrok membatalkan pekerjaan sementara.
- Panduan offline dalam menu Bantuan memuat 19 topik dan 4 bagian lembar cepat. Cari topik berdasarkan judul atau isi. Kedua dokumen ikut dalam installer dan ZIP.
- cargo fmt, check, build rilis dan pemeriksaan perbedaan Git lulus. Clippy bersih dengan **0 peringatan**. Tes reguler **152 lulus** (119 `worship_core` + 3 `rundown_export` + 30 `worship-deck-native`), mencakup penambahan uji validasi/CRUD `alerts`, antrean prioritas dan privasi `presentation`, ekspor `rundown` (Ayat/Logo/escaping HTML), `WorshipService` (`delete_schedule` proteksi Live, `save_item_to_library`, `relink_item_asset`, `change_data_dir`), serta `assets`/`render` native. Lima tes media Windows tambahan (`--ignored`) dan satu tes paket AYT/WEB lulus. Empat probe sumber eksternal dan pembuat ulang data contoh tidak dijalankan.
- Uji native rilis (`target/release/worship-deck-native.exe`) mencakup `--probe-media` (`target/probe-release.png`, 52.610 byte), startup bersih `APP-01` pada `ABW_DATA_DIR` terisolasi, reopen normal `APP-02`, pemulihan sesi `APP-03` setelah terminasi paksa (`Sesi sebelumnya tidak ditutup normal`), serta verifikasi tata letak default `LAY-01` via `tools/ui-qa/capture.ps1`.
- Uji native sebelumnya juga mencakup folder data terpisah dengan berkas sintetis 512 MiB (aktivitas backup pertama terdeteksi sekitar 3,7 detik setelah proses diluncurkan; arsip selesai 536.875.355 byte) dan pencarian backup di Panduan.
- Verifikasi rilis ini tidak mencakup instalasi pada komputer bersih atau ibadah dengan proyektor fisik. Artefak belum ditandatangani. Gunakan CHECKSUMS.txt untuk SHA-256 terbaru. Jalankan tools/package.ps1 setelah build rilis.

## Riwayat pengujian build internal

# BUILD REPORT — Anggur Baru Worship Deck 2.0

## Pembaruan 12 Desember 2026

Build operator mengoptimalkan modul native dan memakai buffer RGBA yang sama untuk dekode dan pembuatan texture CPU. Pengujian probe 8 detik dengan rekaman 1080p 59,94 FPS menghasilkan 316 dan 324 frame terbaca pada build Studio. Probe menghitung frame yang diambil dari decoder. Pengukuran FPS monitor memerlukan pengukuran presentasi layar terpisah.

Latar Live Mandiri, Kontinuitas Latar, opsi Clear, kategori Pengaturan, dan Mode performa tersedia di ruang kerja operator.

Pengaturan Tampilan menyimpan Tema operator, Palet operator, dan opsi Gradasi bergerak. Pengaturan lama memakai palet Anggur dengan gradasi aktif dan mempertahankan pilihan Gelap atau Terang.

Date: 2026-10-31  
Build host: Windows 11 Pro 10.0.26200 (x64)  
Project: Worship Deck checkout

This report covers the ground-up native rewrite. The previous Tauri/React/WebView2 implementation was archived and removed; no browser runtime is part of the delivered application.

## 1. What changed

- Replaced Tauri + React + WebView2 with a **single native Rust executable**: eframe/egui 0.37 + wgpu.
- Extracted the domain/persistence logic into `worship_core`, a Tauri-free library.
- Added a native `WorshipService` that owns SQLite + `PresentationEngine`; the UI no longer speaks IPC/JSON to a webview.
- Reimplemented media playback natively with **Windows Media Foundation** decode and **cpal/WASAPI** audio output.
- Reimplemented audience and stage outputs as native egui viewports.
- Rebuilt the operator workspace following the EasyWorship classic three-column structure.
- Removed duplicate Go Live/mode buttons; kept toolbar + menu actions.
- Rewrote all project documentation and the engineering contract (`AGENTS.md`).
- **Iteration fix (31 October 2026):**
  - Corrected Media Foundation sample-time pacing (timestamps are 100-ns units, not microseconds) and bounded the decoded audio lead. Video now plays at real time instead of racing ahead; the 12-second 30 fps fixture decodes 229 frames in 8 seconds (≈28.6 fps) instead of 336 frames.
  - Added **Esc** to close the stage monitor both from the stage viewport and from the control window; the stage header shows the shortcut. `Layar ▾` in the Live header exposes audience/stage visibility and full/window modes.
  - Reworked the workspace to the EasyWorship flow: Preview column has the slide list above a full-width current-slide canvas; Live column has the Live canvas above a **Media/Latar thumbnail browser**. Media/Latar moved out of the left library to avoid duplicate panels.
  - Compact single-row media transport, collapsed Live notes, and a dense 4-column browser grid keep the Live column usable.
  - Rebuilt release/installer/portable and captured all five native screenshots from the final release.
- **EasyWorship read-only importer (31 October 2026):**
  - Added `core/src/easyworship.rs`: validates the Paradox table envelope, maps `.VAL` field names, decodes `Words` memo pointers into `Songs.MB` (type 2 and type 3 blocks), converts RTF lyrics to native slides, and maps metadata/basic typography.
  - Added the native **Lagu → Impor lagu EasyWorship 2009…** dialog. It reads a folder, `Songs.DB`, or `.dat`/`.zip`; requires a rights confirmation; can skip duplicate titles; never writes to the source and does not use BDE.
  - Added Space/Backspace slide navigation to match the EasyWorship keymap defaults (`N/Down/Space`, `P/Up/Backspace`).
  - Rebuilt release/installer/portable and captured the import dialog from the release build.
- **Workspace layout, splitter lock, icon toolbar, static Preview video (31 October 2026):**
  - Matched the reference flow more closely: taller left Schedule with resource tabs directly beneath, song search pinned at the bottom, Preview slide list above a resizable canvas, and a two-column large-tile Media/Latar browser under Live.
  - Made every workspace splitter resizable: left/right columns, schedule/resources, preview list/canvas, and live/browser. Added persistent `layout_locked` (`AppSettings`) with a status-bar toggle, **Alat → Kunci tata letak**, and **Atur ulang tata letak** using a layout epoch.
  - Replaced the text toolbar with icon-only buttons and tooltips for new/open/save, song, scripture, media, check, alert, background, and settings.
  - Preview video/background playback is disabled. Preview shows a thumbnail/poster when available, otherwise a neutral “Video tidak diputar di Preview / Tekan GO LIVE untuk memutar” card, plus a `VIDEO · PRATINJAU DIAM` badge. Live remains the only owner of video/background playback.
  - Rebuilt and verified the final release; updated the control and static-video screenshots.
- **Bundled Bibles and two-version comparison (31 October 2026):**
  - Added `bibles/AYT.json` (Alkitab Yang Terbuka, 66 books/31,102 verses) and `bibles/WEB.json` (World English Bible, 66 books/31,098 non-empty verses) plus `LICENSE-AYT.txt`, `LICENSE-WEB.txt`, and attribution notes.
  - Added bundled import entries in the Alkitab menu and empty Bible panel. The existing license-confirmation dialog shows the AYT non-commercial notice or WEB public-domain/trademark notice.
  - Added a compact attribution line for the selected version, a full Atribusi Alkitab dialog, and a **Bandingkan** mode with a second version selector. Results are stacked in the narrow library panel and side-by-side in a dedicated resizable comparison window.
  - AYT is distributed under its non-commercial attribution terms; WEB is public domain. The data files are separate from the executable and included in the installer/portable package.
- **Live transition, loop semantics, and Live layout (31 October 2026):**
  - Schedule single-click now loads an item into Preview; double-click goes live. This fixes the video→song case where selecting a song after a live video could leave the media transport/video active.
  - Foreground media videos are forced to play once (`loop_playback: false` in the presented snapshot), while background and VJ videos loop by default in the native player. Added core regression tests for both semantics.
  - Live item installation clears the VJ background override; live views fall back to the item background or the active global background. A regression test covers video→song switch clearing media, audio, and VJ.
  - Fixed Live column clipping at 125% UI scale: reserved height now includes header/navigation/section-chip rows, and the stage panel default grows to fit the 16:9 canvas plus controls. Section chips are no longer cut off by the Media/Latar tabs.
  - Ran a read-only EasyWorship 2009 UI observation pass (menus, Options, Background selector/designer, Scripture search, schedule and live item switching, output toggles, alerts, foldback, transitions, media library); findings are recorded in `docs/EASYWORSHIP_2009_FUNCTIONAL_ANALYSIS.md` §4.7.
- **Bible preview-first workflow (31 October 2026):**
  - Added a **Pratinjau** action for Bible search results to preview a verse without mutating the schedule, and **+ Jadwal** as an explicit way to add it. This iteration was later superseded by the ad-hoc resource preview below: temporary previews are now Go-Live capable, so operators no longer have to add a verse to the schedule just to project it.
  - Made the whole Alkitab resource panel scrollable and moved Pratinjau / + Jadwal above the fold. The final layout uses a fixed bottom dock instead (see below).
  - Made Bible result text selectable and added a **Salin** action that copies the reference + verse text. Enabled eframe's `clipboard` feature: with `default-features = false` it had been omitted, so `Context::copy_text` never reached the Windows clipboard. Verified drag-selection + Ctrl+C and the Salin button by reading the OS clipboard back.
- **Bible realtime search, chapter view, and ad-hoc Preview/Live (31 October 2026):**
  - Replaced the one-shot lookup with debounced real-time search that accepts either a reference (`Yohanes 3:16`) or a keyword. Keywords search the whole version, load the first matching chapter, and highlight every query occurrence; results can be stepped with prev/next.
  - The Alkitab body now shows the whole active chapter, scrolls the focus verse into view, and keeps the search field, match navigation, Pratinjau / + Jadwal / Salin / Buka perbandingan, and the selected-reference status in a fixed bottom dock. Chapter navigation and up/down verse scrolling remain available; no-match searches preserve the active chapter and show a dock notice.
  - Temporary song/scripture/media previews are Go-Live capable and do not mutate the schedule. Double-clicking a resource loads Preview; double-clicking it again goes Live. Going Live from a resource preview now keeps the Preview visible instead of clearing it, and a resource Live no longer blocks previewing schedule items. The schedule is mutated only by an explicit **+ Jadwal**/add action.
  - Set the default UI scale to **100%** (still adjustable to 175%). The dock layout was exercised at 100% in this iteration; 125% remains a secondary verification target.
  - Reviewer-driven hardening: multi-part/cross-chapter references now use the full lookup result for Pratinjau/+Jadwal/Salin while selection/highlighting stays chapter-scoped; error/no-match keeps the chapter readable but clears stale results, selection, compare, and disables actions until a verse is chosen again; whole-Bible keyword search runs on a worker connection with canonical per-book `LIKE` scanning so the UI thread never blocks; chapter queries resolve `book_id`; the second double-click Go Live bypasses the 350 ms preview debounce; compare resolves the partner book by name, code, or canon order; importing or switching a Bible version resets the search view and re-runs the query, and **+ Jadwal** uses the result's version id rather than the dropdown, so translations cannot be mixed; the UI-scale menu includes 175%.
- **EasyWorship `.ews`/`.ewb` import and fullscreen output (31 October 2026):**
  - Recovered the EasyWorship 2009 v5 `.ews` layout with REA: 40-byte header, two 5.0 doubles, item count, 0x718 records, out-of-line zlib RTF blobs referenced at record +0x320. Added a read-only importer that creates a new schedule, imports song items, reuses existing songs by title, and reports non-song types as skipped with warnings.
  - Recovered the `.ewb` Bible layout: 22-byte magic, version 538, 60-byte metadata, 66 × 224-byte book records, zlib verse blocks with a 10-byte trailer, `ezFree<ABBR>` marker, `ezwBible` footer, and cp1252 text. Added a read-only importer requiring user-supplied name/language/copyright/license/source and explicit license confirmation. No translation content is bundled.
  - Added **Jadwal → Impor jadwal EasyWorship (.ews)…** and **Alkitab → Impor Alkitab EasyWorship (.ewb)…** dialogs with metadata/rights previews.
  - Fixed fullscreen output geometry: windows were sized with `GetDpiForMonitor`, ignoring the UI zoom factor, which made the window smaller than the monitor and shifted text left. Fullscreen now uses egui's effective pixels-per-point and is raised with `SetWindowPos(HWND_TOPMOST, monitor rect, SWP_NOACTIVATE)` so the Windows taskbar does not cover it. Windowed and fullscreen mode changes no longer close the output viewport.
- Archived the legacy web app before deletion:
  `archive/worship-deck-legacy-tauri-web-2026-10-30.tar.gz`
  SHA-256 `cff787fc95a1ea6a637b28a1b71c874b9648b7fd6c264475e7be031fab8d2979`.

## 2. Toolchain

| Component | Version |
|---|---|
| Rust / Cargo | 1.99.1 (MSVC) |
| eframe / egui / wgpu | 0.37 / 0.37 / wgpu-backed eframe |
| Windows crate | 0.62.2 |
| cpal | 0.15.3 (WASAPI backend) |
| rusqlite | 0.41.1 (bundled SQLite, WAL) |
| Media Foundation | Windows system components |
| REA | 6.8.0, Ghidra 12.1.4, JDK 21.0.13 |

No Node.js, npm, WebView2, Tauri, React, Vite, Playwright, or browser test dependencies are required to build or run the native app.

## 3. Verification actually executed

### 3.1 Static checks

| Command | Observed result |
|---|---|
| `cargo fmt --all -- --check` | exit 0, no diff |
| `cargo check --workspace` | success |
| `cargo clippy --workspace --all-targets` | 0 warnings, 0 errors after cleanup |
| `cargo build --release -p worship-deck-native` | success, 17,091,584-byte executable (Windows subsystem; no console window) |

### 3.2 Automated tests

| Suite | Result |
|---|---|
| `cargo test --workspace` — `worship_core` | **96 passed, 0 failed, 6 ignored** |
| `cargo test --workspace` — native | **3 passed, 0 failed, 1 ignored** (aspect letterbox, 100-ns media time conversion, windowed/fullscreen output geometry) |
| `cargo test -p worship-deck-native -- --ignored` | **1 passed** — real Media Foundation decode of fixture video/audio |
| Core ignored tests | `generate_sample_project_files` (manual sample generator), `probe_real_library_from_env`, `probe_real_import_from_env` (read-only EasyWorship song probes), `probe_real_ews_from_env`, `probe_real_ewb_from_env`, `probes_bundled_ayt_and_web_packages` (bundled Bible packages) |

The core suite covers the schedule/preview/live engine, output modes, alerts, private stage data, project roundtrip, backup/recovery, media import, schedule check/relink, songs, scripture, backgrounds, settings and persistence. The importer suite adds synthetic folder and `.dat` fixtures, type-2/type-3 memo blocks, RTF escapes, label extraction, inconsistent-header rejection, and duplicate-skip/keep imports. The scripture suite covers chapter counts, keyword search in canonical book order, full multi-part lookup results (`Yoh 3:16-18, Rom 8:28`), invalid-verse warnings, and the service's worker-thread search receiver.

Read-only EasyWorship probes executed against the installed user library:

```text
records=223 songs=223 skipped=0 slides=1097 warnings=0
parsed=223 unique=149 imported=149 duplicates=74 invalid=0 warnings=0
```

The second probe opened a temporary SQLite library, imported the parsed songs, asserted the 149/74 counts and zero invalid records, then removed the temporary library. No EasyWorship file was modified.

Bundled Bible probe:

```text
probes_bundled_ayt_and_web_packages ... ok
AYT: 66 books / 31,102 verses
WEB: 66 books / 31,098 non-empty verses (5 empty WEB verses skipped)
```

The probe imported both JSON packages into a temporary SQLite database, resolved `Yohanes 3:16` through both versions (including English/Indonesian aliases), and asserted the public-domain/AYT license metadata. The native UI then imported both packages, enabled **Bandingkan**, resolved AYT + WEB simultaneously, and opened the comparison window.

EasyWorship `.ews`/`.ewb` probes (public-domain content only):

```text
test2.ews: title=test2 songs=2 skipped=0 warnings=0 slides=9
asv.ewb: abbr=ASV language= books=66 verses=31102 warnings=0
kjv.ewb: abbr=KJV language= books=66 verses=31102 warnings=0
rva.ewb: abbr=RVA language=Spanish books=66 verses=31102 warnings=0
```

The `.ews` sample was generated by the installed EasyWorship 2009 with two public-domain hymns; the Rust parser decoded both records and all nine RTF slides. The `.ewb` files were parsed read-only; no text from a copyrighted translation was imported or bundled. A synthetic `.ewb` fixture also exercised DB import, English alias lookup (`Genesis 1:1` → Kejadian), license confirmation, and malformed-header rejection.

### 3.3 Real media probes

Executed against original fixtures:

```text
target/release/worship-deck-native.exe --probe-media fixtures/media/worship-test-video.mp4 target/release-probe-final-check.png
decoded frames=226 audio=1 duration_ms=Some(12000)
```

The probe image was produced and inspected: RGB32 frame is upright and colors are correct. The previous pacing bug produced 336 frames in the same 8-second probe window (decode racing ahead); 226–229 frames across release probes for a 30 fps clip is within polling/startup tolerance of real time. A separate in-app run showed the Live transport at `00:02 / 00:12` after roughly three seconds of playback, and the frame’s burned-in timecode matched. Audio MP3/WAV probes produced duration metadata and a live cpal stream; audio was exercised through the system output path, though not acoustically measured.

### 3.4 Manual native E2E

Performed in the running native app (debug and release builds), without any browser:

1. Release app launched; workspace showed Schedule/Preview/Live.
2. Created a song through the native editor (`[Verse]`/`[Chorus]` lyrics), saved it, added it to the schedule, previewed it, and went live.
3. Older test project and a full 9-item sample project imported through **Berkas → Impor proyek jadwal…**; schedule opened and rendered.
4. Imported `sample-project/sample-bible.json` after the license-confirmation dialog; version appeared in the Alkitab tab.
5. Opened audience output; it displayed real video/background and lyrics with no stage notes.
6. Opened stage output; it displayed current/next, clock, and private stage notes. Public audience content differed appropriately.
7. Triggered a public alert from the native alert center; audience showed the alert band.
8. Tested output modes on the audience window: Black (black), Clear (background retained, text hidden, alert retained), Logo (logo screen).
9. Added a video media item to a schedule, previewed it, went live; native media transport appeared with Pause/Stop/Mute/volume/time. Live/attached audio transport was present on the sample song.
10. Verified schedule checker (consistency result dialog), item settings, background editor creation, media import, and Bible import dialogs.
11. Verified F7/F8 hide outputs and native close behavior; normal exit leaves session marker clean (next release launch showed no crash warning).
12. Verified silent installer install to a temporary path, launch of the installed executable, and silent uninstaller removal of files, Desktop shortcut, and Start Menu shortcut.
13. **Final flow verification after the EasyWorship-style redesign:** Preview list sits above a full-width current-slide canvas; clicking a slide row changes the canvas; Live contains the Live canvas and the Media/Latar browser below it.
14. **Media browser:** four original fixture assets appear as thumbnails with kind placeholders and full names; switching Media/Latar shows the gradient and image background tiles; double-clicking a media tile added an item to the schedule (9 → 10 items).
15. **Outputs:** `Layar ▾` opened the output menu and opened the stage monitor; the stage was verified both borderless full (1365×768 on DISPLAY2) and decorated windowed (1282×752), including dynamic Full/Window switching while open. **Esc** closed the stage from the stage viewport and from the control window.
16. **Video pacing:** Live video transport reached `00:02 / 00:12` after ~3 seconds (previously the clip raced to completion); the release probe counted 226 frames in 8 seconds for the 30 fps fixture.
17. **EasyWorship import (release build):** opened the import dialog from the empty library, selected the synthetic `.dat` (2 records), reviewed the metadata-only preview, checked the rights confirmation, and imported. The library showed both songs and the toast `Impor EasyWorship selesai: 2 dari 2 lagu diimpor`. Opening the imported song showed `2 slide terdeteksi` with `[Verse 1]` and `[Chorus]` sections. Screenshot: `docs/screenshots/native-easyworship-import.png`.
18. **Layout splitters:** dragged the Preview list/canvas separator upward and the left column boundary right; both moved and the surrounding panels reflowed. The status bar showed `Kolom bebas`.
19. **Layout lock/reset:** enabled `Kunci tata letak` from **Alat**; the status changed to `Kolom terkunci` and a subsequent splitter drag did not move it. **Atur ulang tata letak** restored the defaults, unlocked the layout, and showed the reset toast.
20. **Icon toolbar:** the final release showed icon-only actions with tooltips for new/open/save, song, scripture, media, check, alert, background, and settings; no text labels remained in that toolbar group.
21. **Bundled Bible import:** from a clean library, imported AYT and WEB through the Alkitab menu/empty-state buttons. The version count reached 2; AYT showed its YLSA-AYT/CC BY-NC notice, WEB showed its public-domain/eBible.org notice.
22. **Two-version comparison:** enabled `Bandingkan`, selected WEB with AYT as primary, searched `Yohanes 3:16`, and opened the comparison window. Both versions appeared with references, full verse text, and their own attribution. The narrow panel uses stacked results; the window uses two columns.
23. **Static Preview video:** opened the original fixture video in Preview. The canvas showed the video thumbnail/first frame with no badge or placeholder overlay. Two captures 2.0 seconds apart produced identical cropped Preview canvases (same SHA-256). Going Live then advanced the Live transport past the preview frame, confirming Preview is static while Live plays.
24. **Foreground video no-loop (GUI):** re-aired the 12-second fixture video. At ~5 seconds the Live transport showed `00:04 / 00:12` and a pause icon; after the clip ended (>15 seconds) it showed `00:00 / 00:12` with the play icon, confirming the media video stopped and reset instead of looping.
25. **Background video loop (GUI):** imported the same 12-second fixture, created a `Video Loop` background from it, marked it global, and aired a song. The background frame kept advancing past 12 seconds behind the live song (different frame at ~5 s and ~15 s), confirming background video loop.
26. **Video→song transition (GUI):** single-clicked the video item and GO LIVE, then single-clicked a song and GO LIVE. Live showed only the song text with no media transport or video; the active global background remained behind it. The engine regression test also asserts media/audio none and VJ override cleared.
27. **Live layout (GUI):** after correcting the reserved-height calculation and stage default, the Verse/Chorus/Bridge section chips were fully visible at the default 1280×800 window with 125% UI scale, with the audio transport present and the Media/Latar browser below. Verified in debug and in a release smoke launch.
28. **EasyWorship 2009 live observation (read-only):** used computer-use on the installed app to inspect menus, Options, Background selector/designer, Scripture search and multi-verse reference, new schedule/song addition, Go Live and live item switching, output toggles, alerts, transitions, foldback, and media library. The untitled schedule was closed without saving; the test video shortcut and alert were removed/not saved. Findings in `docs/EASYWORSHIP_2009_FUNCTIONAL_ANALYSIS.md` §4.7.
29. The rebuilt release executable launched to the empty workspace and exited cleanly; `native-control.png` and `native-live.png` were recaptured from this release with the sample project (control: schedule/preview/browser; live: song on air with audio-latar transport and section chips). No browser runtime was involved.
30. **`.ews` import (native, debug E2E):** opened **Jadwal → Impor jadwal EasyWorship (.ews)…**, loaded `test2.ews`, reviewed the 2-song/9-slide preview, confirmed the rights checkbox, and imported. The new schedule `test2` opened with A Heart Like Thine and Amazing Grace; the library showed both songs with authors and the Live pane/preview rendered the imported lyrics.
31. **`.ewb` import (native, debug E2E):** opened **Alkitab → Impor Alkitab EasyWorship (.ewb)…**, loaded the installed ASV file, saw `66 kitab · 31102 ayat`, filled name/language/copyright/license/source (ASV public domain), confirmed the license checkbox, and imported. The Alkitab tab showed American Standard Version; searching `Yohanes 3:16` rendered the ASV text in the library panel.
32. **Windowed output:** the audience window displayed the same Chorus 1 text/label/background as the Preview canvas for the same live item, confirming shared rendering. Fullscreen centering was reported fixed by the user after the points-per-pixel sizing change; taskbar coverage now relies on `SetWindowPos(HWND_TOPMOST, monitor rect, SWP_NOACTIVATE)`. The test environment's borderless output viewport was not captured after the fullscreen toggle, so a final captured fullscreen-with-taskbar-hidden screenshot is not claimed; the window geometry and fullscreen sizing are covered by a unit test.
33. **Bible preview-first (native, debug E2E):** opened **Alkitab**, searched ASV `Yohanes 3:16`, and clicked **Pratinjau**. The Preview pane showed `Yohanes 3:16` with the ASV text, the GO LIVE button was disabled, and the toast instructed the operator to add it to the schedule. Clicking **+ Jadwal** added a 4th schedule item `Yohanes 3:16` (`Ayat`), previewed it, and enabled GO LIVE. The action row stayed visible at the default window size after the panel became scrollable.
34. **Selectable/copy Bible text (native, debug E2E):** dragged across a verse in the Alkitab result and observed the selection highlight; `Ctrl+C` put the selected fragment on the Windows clipboard (read back with `Get-Clipboard`). Clicked **Salin** and read back `Yohanes 3:16` plus the full ASV verse from the OS clipboard. This required enabling eframe's `clipboard` feature, which had been omitted by `default-features = false`.

Screenshots captured from the final release:

- `docs/screenshots/native-control.png` — final workspace: Schedule + Lagu/Alkitab, slide list over large Preview canvas, Live canvas + Media browser.
- `docs/screenshots/native-live.png` — Live on air with compact audio transport, section chips, collapsed notes, and the Media browser.
- `docs/screenshots/native-audience.png` — audience output.
- `docs/screenshots/native-stage.png` — stage with current/next, private notes, clock, and Esc hint.
- `docs/screenshots/native-settings.png` — native settings window.
- `docs/screenshots/native-easyworship-import.png` — EasyWorship importer with metadata-only preview, duplicate policy, and rights confirmation.
- `docs/screenshots/native-preview-video-static.png` — static Preview video thumbnail/first frame.
- `docs/screenshots/native-control.png` — updated final layout with icon toolbar and sample project.
- `docs/screenshots/native-bible-compare.png` — AYT/WEB comparison window with attribution and both verse texts.

### 3.5 Installer test

| Step | Result |
|---|---|
| NSIS build | success; 12,402,488 bytes (final Opsi-menu/100%-scale build) |
| Silent install `/S` (default per-user path) | exit 0; exe + README + bibles + samples + uninstaller installed |
| Installed exe SHA-256 | identical to release exe (`192bb3fd…`) |
| Installed exe launch | launched the installed exe; displayed the native workspace with the existing user library |
| Silent uninstall | verified on the prior build; the uninstaller script is unchanged and was not re-run for this build |
| User library data | preserved (not under install dir) |

## 4. Deliverables and checksums

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| `target/release/worship-deck-native.exe` | 17,091,584 | `192bb3fdc459f9370d439e5b2bfa68e6ce824d0bdf84769da3d7560dfc0723e6` |
| `installer/Anggur Baru Worship Deck_2.0.0_x64-setup.exe` | 12,402,488 | `6a9b5e187879d3dfba049b58e3505ac76b3b6f61fcf7d742dcf10f0d4d75c167` |
| `installer/Anggur Baru Worship Deck_2.0.0_x64-portable.zip` | 12,398,438 | `3fd1729daed6ed1da5c9e67c98027e72e9589ab5fa80420305f675d505c917f8` |
| `bibles/AYT.json` | 5,298,496 | `c9553c4b1ebcc9a348db69f9caf50e7ed4b93805efbe9fe9789c8876de414a4c` |
| `bibles/WEB.json` | 4,749,415 | `71bf5f554e2ca57a4495655e8c3ebd976cfcf4252276fcf0998f63aecfd7d643` |
| `sample-project/Anggur_Baru_Sample.abw` | 1,794,642 | `4770833d0c88e0783f0b25a0b950c2f275a0c320782cdf15e154b7af04bacf78` |
| `archive/worship-deck-legacy-tauri-web-2026-10-30.tar.gz` | 13,611,546 | `cff787fc95a1ea6a637b28a1b71c874b9648b7fd6c264475e7be031fab8d2979` |

The installer installs to `%LOCALAPPDATA%\Programs\Anggur Baru Worship Deck`, creates Start Menu/Desktop shortcuts, and preserves user data under `%APPDATA%\id.anggurbaru.worshipdeck`. The portable zip contains the same executable, README, sample project, and `bibles/` packages/licenses.

## 5. EasyWorship 2009 analysis delivered

- New comprehensive structure document: `docs/EASYWORSHIP_2009_ARCHITECTURE.md`.
- Rewritten functional/parity/legal mapping: `docs/EASYWORSHIP_2009_FUNCTIONAL_ANALYSIS.md`.
- New evidence extracted this iteration: **92 RCDATA records = 90 Delphi form/frame resources + `DVCLAL`/`PACKAGEINFO`**, 68 fully parsed DFM trees (1,385 objects), 22 parser-limited forms recovered by tolerant extraction, **970 published-method entries / 755 unique names**, main form 422,170 bytes with 192 menu items/43 actions/4 song selectors/5 video selectors, schedule v5 **binary** writer/reader evidence, output layer composition (`TRichDisplay`, `TTranDisplay`, `TOverlayText`, `TMessageAlertControl`), foldback/options/transition/alerts catalogs, and BDE/Paradox schema metadata with descriptor/record-size validation.
- Root-level report: `docs/EASYWORSHIP_2009_ROOT_ANALYSIS.md` (binary/RTTI/forms, schedule binary format, Paradox metadata, **resolved `Words` memo layout**, media/online stack, security observations, unknowns).
- **Applied interoperability:** the Songs importer in `core/src/easyworship.rs` reads the installed library read-only, decodes 223 records/1,097 slides with zero warnings, and imports 149 unique titles while skipping 74 duplicates. The same module now imports v5 `.ews` song items; `scripture.rs` imports `.ewb` Bibles with user-supplied license metadata. `.ews` scripture/media/PowerPoint/DVD/audio items, media, backgrounds, and profiles remain out of scope and are reported as skipped.
- Tools/evidence live in the sibling directory `EasyWorship-RE/`; analysis remains read-only. No code/assets/content was copied; no license/DRM logic was examined.

## 6. Deliberate limitations / not claimed

- The stage was verified borderless full (1365×768 on DISPLAY2) and decorated windowed (1282×752), including Full/Window switching. Audience fullscreen placement is the same native monitor-rectangle code path; the audience window was visually verified separately, but not every monitor topology is claimed.
- Fade transitions are implemented (duration setting + alpha on text/media); the automated E2E screenshots exercised cut mode. Fade was not separately screenshot-verified.
- Preview video is intentionally a static poster/placeholder. There is no preview-play button; operators must Go Live to play video. This is a deliberate behavior, not a missing control.
- Audio was decoded and routed through cpal/WASAPI; actual acoustic output was not measured by an external capture device.
- PowerPoint, DVD, web feeds, SongSelect, online Bible download, cloud sync, profiles, and multi-audience windows are intentionally excluded (see `docs/EASYWORSHIP_2009_FUNCTIONAL_ANALYSIS.md`).
- EasyWorship library import covers only the Songs table/RTF lyrics. `.ews` import covers only song items; `.ews` scripture/media/PowerPoint/DVD/audio items, media, backgrounds, profiles, and Report/CCLI exports are not imported. `.ewb` import requires user-supplied license metadata and assumes the 66-book Protestant order; no Bible text is bundled from `.ewb`. Source files are never modified.
- Fullscreen output geometry is covered by a unit test; the taskbar z-order path uses `SetWindowPos(HWND_TOPMOST, …)`. The test environment's borderless output viewport is not exposed by the screen-capture harness, so a captured fullscreen-with-taskbar-hidden screenshot is not claimed; the user's multi-monitor setup was used for the visual centering report.
- A Bible result can be previewed and projected without a schedule: temporary resource previews are Go-Live capable, remain in Preview after Go Live, and are never inserted into the schedule implicitly. Use **+ Jadwal** when the verse should become a schedule item with next/previous navigation. A LIVE resource item is not part of schedule navigation by design.
- AYT data is non-commercial by license; do not use or redistribute this build commercially. WEB’s five empty verse entries are skipped by the importer; differences such as Romans versification surface as per-version warnings.
- Video codec coverage depends on Windows Media Foundation codecs; tested H.264/AAC MP4, MP3, WAV, JPEG/PNG/WebP/BMP.
- The archived legacy Tauri app is not maintained. Do not reintroduce browser UI.

## 7. Reproduce

```powershell
cargo fmt --all -- --check
cargo check --workspace
cargo test --workspace
cargo test -p worship-deck-native -- --ignored
cargo clippy --workspace --all-targets
cargo build --release -p worship-deck-native
.\target\release\worship-deck-native.exe
```

Read-only EasyWorship probes (optional, against a user-owned library):

```powershell
$env:ABW_EASYWORSHIP_SOURCE = "C:\Users\Public\Documents\Softouch\EasyWorship\Default\Databases\Data"
cargo test -p worship_core probe_real_library_from_env --lib -- --ignored --nocapture
cargo test -p worship_core probe_real_import_from_env --lib -- --ignored --nocapture
cargo test -p worship_core probes_bundled_ayt_and_web_packages --lib -- --ignored --nocapture
$env:ABW_EWS_SOURCE = "C:\path\to\schedule.ews"
cargo test -p worship_core probe_real_ews_from_env --lib -- --ignored --nocapture
$env:ABW_EWB_SOURCE = "C:\path\to\bible.ewb"
cargo test -p worship_core probe_real_ewb_from_env --lib -- --ignored --nocapture
```

Installer:

```powershell
cd installer
& "$env:LOCALAPPDATA\tauri\NSIS\makensis.exe" worship-deck.nsi
```
