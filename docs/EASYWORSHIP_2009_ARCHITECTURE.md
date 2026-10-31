# EasyWorship 2009 — Comprehensive Structure Analysis

Date: 2026-10-31  
Method: read-only REA 6.8.0 + Ghidra 12.1.4, PE resource extraction, Delphi DFM (TPF0) parsing, Win32/UI Automation observation, and on-disk metadata inspection. No proprietary code, lyrics, Bible text, media, or assets were copied into this project.

## 1. Scope and targets

| Target | Version | Bytes | SHA-256 |
|---|---|---:|---|
| Installed EasyWorship.exe | 2009.2.4.0 | 6,537,728 | `33a0927e36dcfeda3e0cb0eda8a1c53878a4d355d640179758d3faf22ad0d8d2` |
| Backup EasyWorship.exe | 2009.1.9.0 | 6,537,216 | `57e93da57a4992156cc2e1dc2db25c00ec3fd143d207005421f3ab5c35a3fff9` |

The application is a **Delphi/VCL native 32-bit PE32 x86 Windows application**. It is not .NET, Electron, Qt, or browser based. Ghidra reports 14,816 procedures, 12,243 defined strings and 10 image segments; `.rsrc` alone is 1,963,520 bytes because it contains all compiled forms, images and reports.

The installed executable differs from the backup by 512 bytes and has different version resources. This analysis treats the target as an interoperability reference only and does not inspect licensing, activation, DRM or update mechanisms.

## 2. Binary/layer map

| Layer | Evidence | Responsibility |
|---|---|---|
| Shell / UI | 92 `RT_RCDATA` records = 90 TPF0 form/frame resources + `DVCLAL`/`PACKAGEINFO`; `TFormEZWorshipMain`; 970 published-method entries | Menus, toolbars, docked workspace, resource selectors, live/preview panels, dialogs |
| Presentation state | Separate preview/live selectors and live output forms | Independent Preview and Live state; schedule item advancement |
| Rendering | `TFrame_LiveOutput` with `TRichDisplay`, `TTranDisplay`, `TOverlayText`, `TMessageAlertControl`, embedded IE | Text layout, transitions, overlay layers, alerts, online panes |
| Media | `TFrame_VideoController2`, `TFrame_VideoControllerSong2`, `TewVideoWindow`, DirectX options, DVD/feed selectors | Real video/audio/image/DVD/web-feed playback and thumbnail control |
| Persistence | BDE 5.0 (`TUTIL32.DLL`) over Paradox tables inside ZIP containers | Songs, schedule metadata, backgrounds, vendors, song keys |
| Portable schedule | Custom binary stream with “EasyWorship Schedule File Version    5” header, 8-byte version values, 0x718-byte item records and item count | Import/export of a complete presentation schedule |
| Configuration | `Default.ewo`, `ComputerSettings.ini`, `HotKeys.ini` | Output, transitions, typography, foldback, alerts, hotkeys |
| Reports | QuickReport form resources and report data modules | Schedule, song list, CCLI and song activity reports |
| Online/plugins | WinInet/URLMON, IE pane, Bible plugin folder, SongSelect path | Optional online services and Bible plugins; content deliberately not extracted |

### 2.1 Runtime dependencies

Imports show the practical architecture:

- `TUTIL32.DLL` 5.0.0.38 (Borland Database Engine 5.0): `IDAPITable`, `Cursor`, `SessionList`, `PARADOX`.
- ZIP/unZIP libraries for `.dat` library containers and resource packs.
- `comctl32`, `ole32`, `oleaut32`, OLE for native controls and PowerPoint interop.
- DirectX/DirectShow-era video stack, codec troubleshooting forms, DVD and web-feed selectors.
- `wininet.dll`, `URLMON.DLL`, embedded Microsoft Internet Explorer view for online content.
- `ezwHookpp.dll` for PowerPoint keyboard/mouse interop.
- HTML Help (`Hhctrl.ocx`) for CHM help.

## 3. UI structure

### 3.1 Form inventory

The executable contains **92 RCDATA records: 90 Delphi form/frame resources plus `DVCLAL` and `PACKAGEINFO`**. 68 forms were parsed fully from TPF0 into JSON (1,385 objects); 22 failed the strict TPF0 value decoder because of QuickReport/third-party property types. The tolerant extractor recovered class/event/caption metadata for the main form and multi-live form, which the strict parser could not fully decode. The UI form catalog is:

**Main workspace and outputs**

`TFormEZWorshipMain` (422,170-byte form resource), `TFormMultiLiveOutput`, `TFrame_LiveOutput`, `TForm_Splash`, `TForm_About`, `TForm_UnLock`.

**Scheduling and songs**

`TForm_AddScheduleItem`, `TForm_ScheduleCheck`, `TForm_Editor`, `TForm_PopupRichEditor`, `TForm_Notes`, `TForm_SongInfo`, `TForm_AdvancedSongOptions`, `TForm_CompareSongs`, `TForm_SongsDifferent`, `TForm_LabelColorCoding`.

**Scripture**

`TForm_DownloadBibleText`, scripture locator/viewer frames and the embedded Bible tabset in the main form.

**Media, DVD, feeds and VJ**

`TForm_AddNewFeed`, `TForm_AdvancedFeedOptions`, `TForm_ImportDVDClips`, `TForm_SaveDVDClips`, `TForm_DVDClipSelect`, `TForm_VideoSelectClip`, `TForm_AddVideoOptions`, `TForm_VideoCodecTroubleshooting`, `TForm_DirectXProblem`, `TForm_InstallPPViewer`, `TFrame_*VideoController*`, `TFrame_*MiniPreview*`, `TFrame_BorderlessPreviewVideo`, `TFrame_PowerPointNavigator`, `TFrame_FeedIconSelector`, `TFrame_WebVideoController`.

**Backgrounds**

`TForm_BackgroundDesigner`, `TForm_BackgroundOptions`, `TForm_BackgroundSelector`, `TForm_BackgroundColorSelector`, `TForm_FillEffects`, `TFrame_ImageViewer`, `TFrame_Colors`, `TFrame_ColorsShort`.

**Live options and foldback**

`TForm_Options`, `TForm_FoldBackOptions`, `TForm_Transitions`, `TForm_MessageAlert`, `TForm_NurseryAlert`, `TForm_ProfilesMgr`.

**Infrastructure/dialogs and reports**

`TForm_DatabaseConverter`, `TForm_DemoData`, `TForm_SelectFolder`, `TForm_ReplaceFile`, `TForm_PleaseWait`, `TsdForm_PleaseWait`, `TForm_UpdatingBase`, `TForm_FontSelect`, `TForm_DatabaseLogin`, `TPasswordDialog`, custom browser/log-in dialogs, and QuickReport preview/editor/report forms (`TReport_Schedule`, `TReport_ScheduleSummary`, `TReport_SongList`, `TReport_SongActivity`, editor and QR preview forms).

The full list and control trees are in the REA evidence workspace (`EasyWorship-RE/evidence/dfm-forms.json`), generated by `EasyWorship-RE/scripts/dfm_extract.mjs`.

### 3.2 Main form composition

Live Win32/UIA observation and the DFM inventory show:

- Five `TSplitterContainer`s and ten `TSplitterPanel`s define the docked workspace.
- ~100 `TsdPanel`s, 24 `TsdSpeedButton`s, and nine `TsdToolBar`s.
- Four context-specific song selectors (`SongSelector_Live`, `SongSelector_Prev`, schedule, database), independent live/preview slide selectors, and independent schedule data sources.
- Scripture locator and viewer, background selector, five video selectors, audio selector, DVD selector, two feed selectors, two on-demand/summary selectors, mini-preview frames and video controllers.
- Schedule grid (`TDBGridPlus`) plus docked resource tabs (Songs, Scriptures, Media, Online etc.).

The resulting layout is the classic three-column operator workspace:

1. **Schedule + resource catalog** on the left.
2. **Preview** in the center: slide list with section labels, current and next canvases.
3. **Live** on the right: full-height live canvas with item/slide navigation and mode controls.
4. **Audience output** as one or more separate borderless `TFormMultiLiveOutput` windows.
5. **Foldback/stage** output with its own typography, clock, notes and alerts.

### 3.3 Menu and action surface

The main form exposes **315 observed event-property matches / 249 unique handler pairs** (tolerant extraction). Grouped by subsystem:

- **File/Schedule**: new/open/close/save schedule, import schedule, print, print CCLI, print song list, exit, file options, check changes, check errors, add song/DVD/PowerPoint item, edit notes, reset automatic background, show/hide schedule toolbar.
- **Songs**: new/edit/delete, edit song in database, edit scheduled song, favorites, SongSelect.
- **Live**: Go Live, next/previous item, show/hide live output, logo, blackout, clear text, transitions, options, foldback options, message/nursery/foldback alert.
- **Media/resources**: add/delete/edit audio, image, video, DVD and feed resources; set as logo; set as foldback; VJ image/video sources; aspect and web-scrollbar options; remove audio track; media list/icon view.
- **Windows**: multi-live output, summary preview, nursery alert timer, close timer, live timer, on-demand timer.
- **Infrastructure**: profiles manager, demo data, database converter, DirectX/video troubleshooting, about/help, options.

The main form's event handlers are the primary command inventory. Reimplementation must preserve behavior, not the event names or component structure.

## 4. Data architecture

### 4.1 Library containers

EasyWorship keeps its library in ZIP containers (`.dat`) containing **Borland Paradox** tables:

- `Songs.DB`, `Songs.MB`, `Songs.PX`, `Songs.VAL`, `Songs.XG*`, `Songs.YG*`
- `Schedule.*`, `SongKeys.*`, `BackGrounds.*`, `Vendors.*`, `VideoThumbnails.*`

`Songs.VAL` exposes field names including title, author, copyright, administrator, words, song number, type, favorite, last modified, background type/colour/gradient/texture/bitmap, aspect ratio, thumbnail, font/colour/shadow/outline/alignment/margins, vendor ID. `Schedule.VAL` adds schedule type, file name/date/size, PowerPoint metadata, notes, DVD clip/chapter/start/end/bookmark/angle/audio/subpicture/mute/volume, audio path/name and web-scrollbar options.

This is a relational model over BDE, with layout/typography fields stored alongside content. It is not a document database and has no SQLite tables.

**Implemented interoperability:** `core/src/easyworship.rs` reads the Songs table directly without BDE. It maps descriptor sizes, `.VAL` field names, `Words` memo pointers into `.MB` (type 2/3 blocks), and RTF lyrics into native slides. The native dialog requires a rights confirmation and supports duplicate skipping. Scope is Songs only; the schedule v5 stream, media, backgrounds, and settings are not imported.

### 4.2 Schedule files

The external schedule format is **binary**, not text/INI:

- Writer `Action_SaveScheduleExecute` (`0x7abba0`) writes a 40-byte header block beginning with the 38-byte literal `EasyWorship Schedule File Version    5` (plus NUL and two literal bytes), two 8-byte version/compatibility values, a 2-byte item-record size `0x718` (1816), a 4-byte item count, then the item block sized `count × 0x718`.
- Reader/importer `FUN_007ae870` (5,216-byte body, 1,245 instructions, 115 blocks, 47 callees, 100 referenced strings) validates the magic/version ranges, reads the count and record size, and maps named fields into the schedule dataset. Referenced field names include title, author, copyright, administrator, song number, `Default BackGround`, `BK Type`, PowerPoint/DVD/audio fields and typography fields.
- The exact field offsets inside the 1816-byte **schedule item** record are not fully mapped; a converter needs a controlled sample schedule and further validation. (The `Songs.Words` memo layout is mapped separately and implemented in the song importer.)
- Item snapshots carry enough typed data to restore a schedule independently of later library edits.

### 4.3 Configuration

- `Default.ewo` sections cover live options, song/scripture typography, verse labels, background, message/nursery alerts, output monitor, DirectX/video quality, PowerPoint and foldback (font, first line, slide preview, thumbnails, clock, margins, first-line size).
- `ComputerSettings.ini` holds output/foldback margins, monitor number, video quality, transitions and DirectX/DVD settings.
- `HotKeys.ini` mirrors the keymap compiled into the executable.
- Profiles live under a profile root and can point at another data directory.

## 5. Presentation/output pipeline

The output frame is a layered native composition, not one text control:

1. **Background layer** — background colour/gradient/texture/bitmap/video, either automatic/global or item override.
2. **Media layer** — video, image, DVD, feed, PowerPoint or VJ background.
3. **Text layer** — `TRichDisplay` handles rich text layout and typography; `TOverlayText` handles additional overlay text.
4. **Transition layer** — `TTranDisplay` applies slide transitions and related effects.
5. **Alert layer** — `TMessageAlertControl` overlays message/nursery/foldback alerts.
6. **Online layer** — embedded IE document view used for feeds/web content.

`TFormMultiLiveOutput` is a borderless, monitor-sized output window containing a reusable `TFrame_LiveOutput`. More than one output frame/window can be created. Preview and Live are backed by separate selectors and state, which is why a song can sit in Preview while Live/output remain on the previous content.

Transition forms enumerate dozens of families (blinds, box, checkerboard, cover, lines, oval, push, shrink, split, stretch, wipe and 3-D/DirectX variants) and separate transition slots for songs, logo, black screen, clear text, video and advanced 3D options. This analysis does not extract the transition assets.

### 5.1 Output modes

- Go Live: moves the prepared Preview item to Live.
- Logo: shows the configured logo screen.
- Blackout: hides all output.
- Clear text: keeps the background/media but removes the text.
- Hide Live Output: hides the output window while Live continues.
- VJ: replaces the Live background without changing the current slide text.
- Item background override + reset to automatic background.

### 5.2 Alerts and foldback

Alert surfaces are separate:

- audience message alert (category, priority, running/static display);
- nursery alert (number, delay, font, screen position);
- foldback alert shown only on stage;
- foldback-specific typography, first-line preview, slide thumbnails, clock, PowerPoint mirroring and a separate monitor selection.

The primary privacy invariant is **audience output never receives foldback notes or foldback-only alerts**.

## 6. Interaction model

The application is event-driven with four notable timers in the main form: `Timer_LiveTimer`, `Timer_NurseryAlertTimer`, `Timer_OnDemandTimer`, and `Timer_CloseTimer`. BDE sessions and OLE/DirectX objects are process-wide resources. The 32-bit process must therefore keep media decoders, database sessions and UI state in one desktop application.

Typical operator flow:

1. Open a profile and a schedule; resources and schedule grid share data sources but Preview/Live selectors are independent.
2. Select a resource or scheduled item into Preview.
3. Inspect/adjust slides, typography, background and notes.
4. Go Live; output goes to the audience monitor.
5. Navigate live slides/items; use Black, Clear, Logo, Alerts and VJ as needed.
6. Foldback mirrors current/next content with private notes/alerts.
7. Save/export the schedule, optionally print reports; database consistency checks detect stale references.

## 7. Map to the native Worship Deck 2.0

| EasyWorship subsystem | Native Worship Deck implementation |
|---|---|
| `TFormEZWorshipMain` + splitters/selectors | `native/src/workspace.rs`, egui native workspace: schedule + resource catalog left, Preview center, Live right |
| `TFrame_LiveOutput` / `TFormMultiLiveOutput` | `native/src/render.rs` + `native/src/outputs.rs`; immediate native viewports for audience and stage |
| Schedule v5 and item snapshots | `worship_core::schedule` + SQLite item snapshots; `.abw` portable project |
| BDE/Paradox library | SQLite schema in `worship_core::db`; backward-compatible SQLite data location from the previous desktop shell |
| Song/scripture/media/background selectors | Native resource browser with Songs, Scriptures, Media, Backgrounds tabs |
| `TForm_ScheduleCheck` | `schedule::check` + native schedule-check modal with locate/relink |
| `TForm_Options` / `TForm_FoldBackOptions` | Native settings window (theme, typography, output, monitors, stage clock/notes, backup) |
| `TForm_MessageAlert` / `TForm_NurseryAlert` | Native alert center and overlay layers; stage-private alerts |
| `TSongSelector` + section labels | Song catalog, section chips, V/C/B/T/I/E/R live jumps |
| `TTranDisplay` transitions | Cut and fade (configurable duration) in the native renderer |
| `TForm_BackgroundDesigner` | Native color/gradient/image/video background editor |
| Real media | Windows Media Foundation decode (H.264/AAC MP4, MP3, WAV) + cpal/WASAPI output; images via `image` crate |
| DirectX/DVD/feed/PowerPoint/IE online | Deliberately not implemented (no bundled codecs/assets/network services) |

### 7.1 Deliberate exclusions

- No EasyWorship code, DFM resources, images, icons, transitions, lyrics, Bible plugins, media or proprietary data are copied.
- No BDE DLLs, Paradox parser for copyrighted data, license/unlock code or DRM logic.
- No PowerPoint hook, DVD navigation, web feed browser, SongSelect/online Bible, cloud sync or telemetry.
- Content is user-supplied. The bundled sample project and fixtures are original/public-domain test data created for this project.

## 8. Evidence index

- `docs/EASYWORSHIP_2009_ROOT_ANALYSIS.md` — root-level binary/RTTI/form/data analysis, corrections, unknowns and converter plan.
- `EasyWorship-RE/FINDINGS.md` — functional and interoperability findings.
- `EasyWorship-RE/evidence/03-overview.json` — binary inventory.
- `EasyWorship-RE/evidence/04-trace-schedule-version.json` — v5 header and loader xrefs.
- `EasyWorship-RE/evidence/05-trace-golive-hotkeys.json` and `12-view-hotkey-strings.json` — hotkeys.
- `EasyWorship-RE/evidence/08-analyze-schedule-serializer.json`, `10-view-schedule-strings.json`, `11-view-schedule-callees.json` — schedule loader.
- `EasyWorship-RE/evidence/ui-main.png`, `ui-live-output.png`, `ui-menu-live.png`, `ui-menu-schedule3.png`, `ui-inventory.txt` — observed Windows UI.
- `EasyWorship-RE/evidence/dfm-inventory.txt` / `dfm-forms.json` — generated form/control inventory (this iteration).
- PE resource inspection showed 92 RCDATA records (90 TPF0 form/frame resources plus `DVCLAL`/`PACKAGEINFO`); the main form resource is 422,170 bytes, the multi-live form 16,372 bytes and the live output frame 6,379 bytes. See `EASYWORSHIP_2009_ROOT_ANALYSIS.md` for the root-level report.

This document records structure and behavior for lawful interoperability. Analysis stops at licensing, activation, DRM, and proprietary content boundaries.
