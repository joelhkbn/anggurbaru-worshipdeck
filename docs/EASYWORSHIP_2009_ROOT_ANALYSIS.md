# EasyWorship 2009 — Root-Level Analysis

Date: 31 October 2026  
Target: installed `EasyWorship.exe` 2009.2.4.0  
SHA-256: `33a0927e36dcfeda3e0cb0eda8a1c53878a4d355d640179758d3faf22ad0d8d2` (6,537,728 bytes)

Method: read-only REA 6.8.0 + Ghidra 12.1.4, PE/resource inspection, exhaustive resource and published-method inventory, partial TPF0/RTTI decoding, targeted method disassembly, and on-disk metadata parsing. No original code, form layout, icon, lyrics, Bible text, media, or license/DRM logic was copied or bypassed.

This document supersedes the structural depth of `EASYWORSHIP_2009_ARCHITECTURE.md`; the earlier document remains the concise architecture overview.

---

## 0. Scope and legal boundary

In scope:

- static structure of the shipped native application;
- Delphi/VCL forms, RTTI, published methods, units, resources;
- schedule format loader/writer behavior;
- BDE/Paradox metadata, table layout and field dictionaries;
- rendering/output/media/online subsystem identification;
- interoperability and converter feasibility for Anggur Baru Worship Deck.

Out of scope and not inspected:

- activation, licensing, product keys, serial-number and anti-tamper modules;
- any DRM bypass or patching;
- `.ewb` Bible contents, lyrics, demo media, and other copyrighted content;
- network calls, SongSelect/Bible download services;
- writing to the installed target or production data.

The installed EXE and the `.BAK` copy differ (version `2009.2.4.0` vs `2009.1.9.0`, +512 bytes). Provenance of the installed binary is not established; conclusions below concern the installed copy only. The binary is also **not Authenticode-signed** (`IMAGE_DIRECTORY_ENTRY_SECURITY` absent), so the `.BAK`/update history should be resolved before treating this copy as a trusted original.

---

## 1. Executive findings

1. EasyWorship 2009 is a **Delphi/VCL native PE32 x86 application**, not .NET, Electron, Qt, or browser-based. Ghidra reports 14,816 procedures, 12,243 defined strings and 106,806 named symbols.
2. The external schedule format is **binary**, not an INI/text schedule. The writer emits a 40-byte header block beginning with the 38-byte magic `EasyWorship Schedule File Version    5` and two trailing bytes from the literal block, two 8-byte version doubles, a 2-byte item-record size (`0x718` = 1816), a 4-byte item count, then a fixed-size record block. The reader at `0x7ae870` validates the magic/version and maps named fields into the schedule dataset.
3. The library still uses **Borland Database Engine 5.0 / Paradox**, accessed through `TUTIL32.DLL` wrappers. Eleven Paradox tables are shipped in the empty database; the user profile has 223 songs, 1,026 song-key rows, 20 backgrounds and 3 history rows. Tables include `.DB`, `.MB`, `.PX`, `.XG*`, `.YG*` and `.VAL` metadata files.
4. Every Paradox table’s `0x78` descriptor array sums exactly to its header record size. This is strong evidence that the captured header/field metadata is complete for the table envelope (Songs 1123, Schedule 2507, Backgrounds 601, SongKeys 350, etc.).
5. The UI is not one monolithic form. The main form resource is **422,170 bytes**, with **192 menu items, 43 actions, 4 song selectors, 5 video selectors, 2 schedule grids, 5 embedded browsers, 5 splitter containers and 10 splitter panels**. The live output is a reusable `TFrame_LiveOutput` inside one or more `TFormMultiLiveOutput` windows.
6. The application links or embeds a broad third-party stack: BDE/Paradox, **SQLMem** (embedded SQL memory engine), **DSPack/DirectShow** for video/DVD, **DirectDraw 7 / Direct3D 7/8 / DirectSound 8**, **EmbeddedWB/IE**, **WPTools** rich text, **QuickReport**, PNG/GIF libraries, PowerPoint OLE/hook support, and theme/skin libraries.
7. The output pipeline is layered: background → media → `TRichDisplay` text → `TTranDisplay` transitions → `TOverlayText` overlay → `TMessageAlertControl` alert → embedded IE/web layer. PowerPoint and video are separate sublayers.
8. The exact schedule record field-to-offset map is **not yet fully resolved**. The magic/header/count/record-size structure and the named-field vocabulary are observed; mapping every field to its binary slot requires a controlled sample file and/or further reader analysis. The report records this as an explicit unknown rather than guessing.
9. Previous documentation’s claim that the v5 schedule is a text/INI format is **incorrect** and is corrected here. The field names are embedded in the binary records and the loader populates a dataset by field name, not by parsing an INI file.

---

## 2. Binary anatomy

### 2.1 PE and compiler profile

| Fact | Observation |
|---|---|
| Format | PE32, `machine=0x014c` (i386), GUI subsystem |
| Image base | `0x400000` |
| Sections | 9 PE sections; Ghidra exposes 10 memory blocks including Headers |
| `.text` | `0x401000`–`0x805a00`, 4,213,248 bytes |
| `.rsrc` | `0x86a000`–`0xa49600`, 1,963,520 bytes |
| Timestamp | 2015-12-03 21:00:15 UTC |
| Linker | 2.25 (Delphi/Borland-era linker) |
| `DllCharacteristics` | `0x0000` (no DYNAMICBASE/NX_COMPAT/HIGH_ENTROPY_VA bits in the header) |
| Manifest | `asInvoker`, `dpiAware=true`, common-controls 6.0.0.0, x86 |
| Authenticode | absent |
| Version resource | FileVersion `2009.2.4.0`; ProductVersion `2009.2.4`; Softouch Development, Inc.; copyright string 1999–2015 |
| File entropy | 6.8642 overall; several high-entropy 24–241 KB runs in the 4.5–6.2 MB range (embedded images/compressed resources, not proof of packing) |

Ghidra’s loader selected `x86:LE:32:default:borlanddelphi`, confirming the Delphi runtime/compiler family.

### 2.2 Imports (42 descriptors)

Key groups:

- **`TUTIL32.DLL`** — `TUInit`, `TUExit`, `TURebuildTable`, `TUFillCURProps`, `TUFillCRTblDesc`, `TUGetCRTblDescCount`. These are Borland Database Engine utility wrappers, not a modern database client.
- **ZIP** — `ZIP32.DLL` (`ZpInit`, `ZpSetOptions`, `ZpArchive`) and `unzip32.dll` (`Wiz_SingleEntryUnzip`) for `.dat` library containers and resource packs.
- **Windows UI/GDI** — `user32`, `gdi32`, `comctl32`, `comdlg32`, `winspool.drv`, `shell32`, `shfolder.dll`, `version.dll`.
- **OLE/COM** — `ole32`, `oleaut32` for OLE, PowerPoint, and EmbeddedWB/IE.
- **Networking/IE** — `wininet.dll` (`InternetOpenA`, `InternetConnectA`, `HttpOpenRequestA`, `HttpSendRequestA`, `InternetReadFile`) and `URLMON.DLL` (`CoInternetCreateZoneManager`, `CoInternetCreateSecurityManager`).
- **Path/registry** — `advapi32` (`RegOpenKeyExA`, `RegQueryValueExA`, `RegSetValueExA`), `mpr.dll` (`WNet*`), `kernel32` INI APIs.
- **Help/media** — `Hhctrl.ocx` `HtmlHelpA`, `winmm.dll` `timeGetTime`.
- **PowerPoint** — `ezwHookpp.dll` (`LoadPowerPointHook`, `UnLoadPowerPointHook`).

Notably absent from the static import table: `quartz.dll`, `ddraw.dll`, `d3d8.dll`, `dsound.dll`. These are loaded dynamically by the DirectShow/DirectX units; the DLL names and entry points occur as strings (`DDraw.dll`, `DirectDrawCreate`, `D3d8.dll`, `Direct3DCreate8`, `DSound.dll`, `DirectSoundCreate8`).

### 2.3 Resources

`inspect_pe_resources` returned 487 resource records in 499 directories:

| Type | Count | Bytes |
|---|---:|---:|
| `RT_BITMAP` (id 2) | 220 | 66,368 |
| `RT_STRING` (id 6) | 145 | 99,770 |
| `RT_RCDATA` (id 10) | 92 | 1,693,051 |
| `RT_ICON` (id 3) | 9 | 65,068 |
| `RT_GROUP_CURSOR` (id 12) | 7 | 140 |
| `RT_CURSOR` (id 1) | 7 | 2,156 |
| `RT_DIALOG` (id 5) | 3 | 246 |
| `RT_GROUP_ICON` (id 14) | 1 | 132 |
| `RT_VERSION` (id 16) | 1 | 940 |
| `RT_MANIFEST` (id 24) | 1 | 752 |
| `RT_MANIFEST` (named) | 1 | 1,197 |

The 92 RCDATA records are **90 TPF0 forms/frames plus `DVCLAL` and `PACKAGEINFO`**, not 92 forms. Earlier documents conflated these. The previous “92 forms” claim is corrected:

- 90 form/frame resources;
- 68 fully parsed by the original TPF0 extractor;
- 22 parser failures caused by third-party/complex property values (mostly QuickReport, video/feed controls, and giant form property sets);
- the main form and multi-live form were recovered by the tolerant metadata extractor (`dfm_deep.py`), which extracts class names, object-name prefixes, event pairs and UI captions without needing a full DFM value decode.

Largest RCDATA forms: `TFORMEZWORSHIPMAIN` 422,170; `TFORM_TRANSITIONS` 249,729; `TQRABOUTBOX` 63,023; `TQRCOMPED` 62,527; `TSPLASH` 60,046; `TFORM_ABOUT` 58,141; `TFORM_DVDCLIPSELECT` 55,311; `TFORM_OPTIONS` 51,092; `TFORM_DEMODATA` 48,416; `TFORM_FOLDBACKOPTIONS` 46,244.

### 2.4 Package units and linked subsystem map

`PACKAGEINFO` contains 500 printable strings from the compiled unit/symbol table. The unit graph is unusually informative:

- **Delphi/VCL**: `System`, `SysUtils`, `Classes`, `Forms`, `Controls`, `StdCtrls`, `ExtCtrls`, `ComCtrls`, `Dialogs`, `Menus`, `ActnList`, `ImgList`, `Graphics`, `IniFiles`, `Registry`, `Printers`, `CommDlg`, `MultiMon`, `Themes`, `TypInfo`, `Variants`, `ActiveX`, `OleCtrls`.
- **Database**: `DBTables`, `DBCommon`, `DBConsts`, `BDE`, `bdeconst`, `SMINTF`, `TUtil32`, `WideStrings`, `FMTBcd`, `SqlTimSt`.
- **SQLMem**: `SQLMemMain`, `SQLMemBaseEngine`, `SQLMemLocalEngine`, `SQLMemMemEngine`, `SQLMemPage`, `SQLMemBTree`, `SQLMemSQLProcessor`, `SQLMemLexer`, `SQLMemExpressions`, `SQLMemCompression`, `SQLMemBZip2D`, `SQLMemZlib`. This is an additional embedded SQL/memory-table engine, separate from BDE. Its exact role is not yet resolved.
- **Media**: `DirectShow`, `DirectSound`, `DirectDraw`, `Direct3D`, `D3DX8`, `DXFile`, `dxAlphaBlt`, `DSPack`, `DSUtil`, `ewDirectShow`, `DVDUtils`, `controlEWVideoWindow`, `ezwDirectX`, `ezwOverlayPlayer`.
- **Web/IE**: `EmbeddedWB`, `EwbCore`, `EwbTools`, `EwbAcc`, `MSHTML_EWB`, `SHDocVw_EWB`, `MSHTML_TLB`, `WinInet`, `UrlMon`, `WinSock`.
- **Rich text/reporting**: `WPRich`, `WPRtfPA`, `WPRtfIO`, `WPRtfTxt`, `WPObj`, `QuickRpt`, `QR*`, `QRPDFFilt`, `QRXMLSFilt`, `XGrids`.
- **Media/resource helpers**: `PngImageList`, `pngimage`, `GIFImg`, `Zlib2`, `DSUtil`, `ThumbnailSelector`, `FeedSelector`, `VideoSelector`.
- **PowerPoint**: `classEWPowerPointHelper`, `PowerPointSlideImporterWithOLE`, `PowerPointSlideImporterWithoutOLE`, `MSPpt2000`, `Office2000`, `PowerPointViewer`.
- **Skins/UI**: `sdThemes`, `sdGraphics`, `sdBitmap`, `sdBitmapGradient`, `sdBorderStyleEx`, `sdAnimationHelper`, `sdThread`, `ewThemes`, `ctrl*`.
- **Out-of-scope presence, not analyzed**: `classEWLicenseInfo`, `SerialNumber2009`, `SerialNumberMisc`, `KSerialNumber`, `classProductKeys`, `classSDRegistry`, `classHookComputerName`. These are listed only to delimit scope; no license/DRM code was inspected.

---

## 3. Delphi RTTI and method model

### 3.1 Recovered published-method table

The binary contains an inline Delphi published-method table in `.text` using entries of the form:

```
uint16 size;        // 7 + name length
uint32 code_address;
uint8  name_length;
char   name[name_length];
```

A tolerant scan recovered **970 entries / 755 unique method names**. This is significant because Ghidra did not create functions for most data-driven method entries; only entries also referenced by normal code were auto-analyzed. Method bodies for the selected entries were decoded with a supplemental local x86 decoder because Rizin was not installed; the addresses, RTTI inventory and all binary facts came from REA/Ghidra evidence.

Selected entries and behavior established by targeted disassembly (addresses are virtual addresses under image base `0x400000`):

| Method | Address | Observed behavior |
|---|---:|---|
| `Action_GoLiveExecute` | `0x7a45c4` | sets `dl=1`, calls `0x7a7408`; same core as `GoLiveClick` |
| `GoLiveClick` | `0x7b3c88` | same call to `0x7a7408` |
| `SpeedButton_LiveClick` | `0x79d8d8` | toggles live output window visibility; switches action caption between `&Hide Live Output` and `&Show Live Output`; handles video playback state on hide/show |
| `Action_ShowLiveOutputExecute` | `0x79d8b4` | toggles show state and forwards to `SpeedButton_LiveClick` |
| `Action_BackoutLiveOutputExecute` | `0x7b3480` | toggles blackout state and forwards to black-screen handler |
| `SpeedButton_BlackScreenClick` | `0x7b34cc` | calls blackout transition helper `0x7b3568` |
| `Action_LogoOnLiveOutputExecute` | `0x7c1b58` | toggles logo output and forwards to logo button handler |
| `Action_ClearTextOnLiveOutputExecute` | `0x7b34a8` | toggles clear-text and forwards to clear button handler |
| `Action_AutoBGExecute` | `0x7c0e24` | resets `Default BackGround=1`, `Override Enabled=0`, `BK Type=0`, clears bitmap/thumbnail names and image handles, refreshes schedule/preview |
| `Action_OpenScheduleExecute` | `0x7a1548` | opens schedule table/dialog and calls loader `0x7ae870` |
| `Action_ImportScheduleExecute` | `0x7c1a7c` | same path with `cl=1` (import mode) |
| `Action_SaveScheduleExecute` | `0x7abba0` | writes v5 header + version doubles + record size + item block |
| `Action_CheckForErrorsExecute` | `0x7c2418` | calls `0x7c2398` with `dl=1` |
| `Action_CheckForChangesExecute` | `0x7c2424` | calls `0x7c2398` with `dl=0` |
| `Action_FoldbackOptionsExecute` | `0x7a10e8` | creates `TForm_FoldBackOptions` via class `[0x7d701c]` and shows it modally |
| `Action_MessageAlertExecute` | `0x7bd300` | creates the message-alert form via class `[0x76fa20]` |
| `Action_FoldBackAlertExecute` | `0x7bd35c` | same form class, sets mode byte `+0x3cc=1` for stage/private alert |
| `Action_NurseryAlertExecute` | `0x7b2458` | creates nursery form via `[0x75fed0]`, edits the last alert |
| `DBGrid_ScheduledSongsDblClick` | `0x7b6cc4` | resolves the clicked schedule row and calls Go Live routine `0x7a7408` |
| `SlideSelector_LiveChange` | `0x7c9ed4` | updates live slide only when live-preview flag `+0xe65` is set |
| `SongSelector_LiveChange` | `0x7c9678` | marks live song-selection dirty and refreshes live only when active |
| `Timer_LiveTimer` | `0x7983a4` | maintains live window/active state and toggles main-form flags |
| `Timer_AdvanceTimer` | `0x790ec4` | posts `WM_COMMAND` (`0x111`) with IDs `0x10189` / `0x20a` for schedule advance |
| `Timer_NurseryAlertTimer` | `0x7b270c` | checks nursery rows against elapsed seconds × 1000 and triggers the alert |
| `Action_VideoDJModeExecute` | `0x7ca644` | toggles VJ mode byte `+0xe64` and applies it |
| `MItem_FullViewClick` / `SummaryViewClick` | `0x7bd3c8` / `0x7bd410` | switch live output view to full vs summary |
| `MItem_SetAsLogoClick` | `0x7c0fd0` | assigns selected media/background as logo and sets resource flag |
| `MItem_SetAsFoldBackClick` | `0x7c1004` | assigns selected media/background as foldback and sets resource flag |

### 3.2 Main form composition

`TFORMEZWORSHIPMAIN` (422,170 bytes) is the largest DFM. The tolerant extractor found:

| Component class | Count | Role |
|---|---:|---|
| `TFormEZWorshipMain` | 1 | root form |
| `TSplitterContainer` / `TSplitterPanel` | 5 / 10 | docked three-column workspace |
| `TMenuItem` / `TAction` / `TActionList` | 192 / 43 / 1 | menu and action surface |
| `TDBGridPlus` | 2 | schedule and song grids |
| `TSongSelector` | 4 | Live, Preview, schedule, song-database contexts |
| `TSlideSelector` | 2 | separate live/preview slide selectors |
| `TVideoSelector` / `TDVDSelector` / `TFeedSelector` | 5 / 1 / 2 | media, DVD and feed browsers |
| `TFrame_VideoController2` / `TFrame_VideoControllerSong2` | 2 / 1 | background/foreground video transport |
| `TFrame_MiniPreview` | 3 | mini previews |
| `TEmbeddedWB` | 5 | online/SongSelect/store/help panes |
| `TPTShellCombo` | 5 | selector combos |
| `TTimer` | 4 | live, nursery-alert, on-demand, close/advance timers |
| `TTable` / `TQuery` / `TDataSource` / `TDatabase` / `TSession` / `TIndexTable` | 9 / 1 / 11 / 1 / 1 / 1 | BDE data layer |
| `TRichDisplay` / `TTranDisplay` / `TOverlayText` / `TFrame_LiveOutput` | 1 / 1 / 1 / 1 | embedded live output composition |
| `TWPRichText` | 4 | WPTools rich-text editing/rendering |
| `TPNGObject` / `TPngImageList` | 32 / 1 | PNG-based UI graphics |

The main form resource yields **315 event-property matches / 249 unique event-handler pairs / 178 UI captions**. The most frequent handlers include `ColorClick` (104), `FormCreate` (49), `FormDestroy` (26), `Button_OKClick` (17), spin/float key handling, `FormActivate` (14), `FormShow` (14), `DBGrid_*` handlers, `PanelClick`, `LinkClick`, and media/background handlers.

`TFormMultiLiveOutput` (16,372 bytes) is a borderless output form containing one `TFrame_LiveOutput` plus a `TEmbeddedWB`. `TFrame_LiveOutput` (6,379 bytes) carries one `TRichDisplay`, one `TTranDisplay`, one `TOverlayText`, one `TMessageAlertControl`, one embedded IE browser, one web-play timer and the browser toolbar (home/next/prev/refresh/stop). This confirms the layered rendering model and that web/IE is part of the live output frame.

### 3.3 Startup, single-instance and command line

`FUN_008044ec` is a second-instance/command-line bridge:

- `FindWindowA("TFormEZWorshipMain", NULL)` locates the running main form.
- If found, it restores the window if minimized, brings it to the foreground, reads command-line data via helper `FUN_007644bc`, writes it to `SOFTWARE\Softouch\EasyWorship\CommandLine` using a registry helper, then `PostMessageA(main, 0x5f6, 0, 0)`.
- If not found, it falls through to normal startup.

This is the mechanism behind “open schedule in an existing instance”. It is not a license check.

The main form’s `FormShow`/lifecycle uses dataset fields (`Title`, `Author`, `Copyright`, `Administrator`, `Words`, `Default BackGround`) to populate the editor/preview; a representative analyzed show routine is `0x7ffbb8` (song-editor/song-info path), not the main form show. Class-to-handler mapping for every `FormCreate`/`FormShow` remains an explicit unknown.

### 3.4 Timers and event dispatch

- `Timer_AdvanceTimer` posts `WM_COMMAND` messages (`0x111`) with `0x10189`/`0x20a` rather than calling the action directly. This is the auto-advance mechanism.
- `Timer_LiveTimer` maintains live output state, updates the main window and invokes live refresh routines.
- `Timer_NurseryAlertTimer` reads the nursery row, compares the current tick against delay (`seconds × 1000`), triggers the alert path, and updates caption/visibility.
- `Timer_CheckForHackTimer` exists in the published-method inventory. It is deliberately **not analyzed** (out-of-scope anti-tamper/licensing area).

---

## 4. The v5 schedule format (corrected)

### 4.1 Writer evidence

`Action_SaveScheduleExecute` (`0x7abba0`) is large but its file-writing sequence is clear:

1. If the schedule name is `Untitled`, branch to Save As (`0x7ad364`).
2. Create a file stream and show the progress dialog (`FUN_00557a8c`).
3. Write a **40-byte header block** from the literal at `0x7ace04`: 34-byte magic `EasyWorship Schedule File Version `, 4-byte label `   5`, then `00 1a`.
4. Write two **8-byte doubles** from globals `0x81c5b4`/`0x81c5bc` (both 5.0). The reader compares the first against 10-byte Extended constants 1.4/1.8/1.9/2.2; the installed reader accepts the 5.0 file.
5. Write a **4-byte item count** from the schedule dataset (`[+0x3c8]`).
6. Write a **2-byte item-record size** `0x718` (1816).
7. Write `count` fixed records (0x718 bytes each), then the zlib lyric blobs. Each record stores the absolute file offset of its blob at +0x320; the blob begins with a 4-byte compressed length and zlib-compressed RTF.
8. Close and clean up.

### 4.2 Reader evidence

`FUN_007ae870` (5,216-byte body, 1,245 instructions, 115 blocks, 47 direct callees, 100 referenced strings) is the v5 opener/import path:

- It first rejects re-entrant opens (`EasyWorship is already in the process of opening a Schedule.`) and active-window conflicts.
- It opens the file, reads a header buffer, compares the magic prefix, reads 4-byte/8-byte version markers, and validates version ranges against constants at `0x7afef4`, `0x7aff00`, `0x7aff0c`, `0x7aff10`, `0x7aff14`, `0x7aff20`.
- It reads the item count and the 2-byte record size (default `0x328` when absent; writer uses `0x718`).
- It iterates items, copies each record into a fixed buffer, and populates named dataset fields with `FieldByName`-style calls.
- It calls specialized helpers for item types and resources: `0x7ad308`, `0x7ad470`, `0x7ad5c0`, `0x7ad6c4`, `0x7adef8`, `0x7ae0a4`, `0x7ae4e4`.
- It dispatches post-processing by item type (`0x334`): type 0/1/2 (songs/scriptures/blank-like), 3 (PowerPoint), 4 (video/image?), 5 (blank), 6 (DVD), 7/9 (image/video/feed group), 8. Exact type-label mapping is not fully resolved.
- It resolves paths for `PowerPoint Path Save`, `BK Bitmap Name`, `AudioFileName`, `AudioPathSave`, and validates PowerPoint availability.

### 4.3 Field vocabulary

The loader’s referenced-string order (complete list in `evidence/25-schedule-v5-fields.txt`) exposes the field vocabulary:

```
Title, Author, Copyright, Administrator, Song Number,
Default BackGround, BK Type, BK Color, BK Gradient Color1/2,
BK Gradient Shading, BK Gradient Variant, BK Texture,
BK Bitmap Name, BK AspectRatio, Last Modified,
File Name, FileDate, FileSize,
PowerPoint Date, PowerPoint Size, Linked,
Override Enabled, Font Size Limit Default/Limit,
Font Name Default/Name, Text Color Default/Color,
Shadow Color Default/Color, Outline Color Default/Color,
Shadow Text, Outline Text, Bold Text, Italic Text,
Text Alignment, Vert Alignment,
Text Percent Rect Default, Text Percentage Left/Top/Right/Bottom,
Notes,
DVDClipTitle, DVDClipChapter, DVDClipStartPos, DVDClipEndPos,
DVDClipSegStartPos, DVDClipSegLength, DVDClipBufferOffset,
DVDClipFPSFlag, DVDClipAngle, DVDClipAudio, DVDClipSubPicture,
DVDClipMuted, DVDClipVolume,
Type, AudioFileName, AudioPathSave, PowerPoint Path Save,
Index, File Name
```

The `Schedule.DB` schema has **72 fields** (see §5.3), including `Words` and `RemoveWebScrollBars`, while the loader’s referenced strings do not include every DB field. Some values are copied through the dataset or handled by type-specific helpers.

### 4.4 Resolved v5 on-disk layout

Verified against schedules saved by the installed EasyWorship 2009 (tagged `   5`, one and two public-domain song items) and cross-checked with `FUN_007ae870` (loader) and the writer's literals:

| Offset | Size | Meaning |
|---|---:|---|
| 0x00 | 34 | `EasyWorship Schedule File Version ` |
| 0x22 | 4 | Version label `   5` |
| 0x26 | 2 | `00 1a` (end of the 40-byte header block) |
| 0x28 | 8 | Format version double (5.0) |
| 0x30 | 8 | Second version double (5.0) |
| 0x38 | 4 | Item count |
| 0x3C | 2 | Record size (`0x718`; reader also tolerates larger records by skipping extras) |
| 0x3E | count×record | Fixed item records |
| after records | — | Per-item lyric blobs, referenced by record +0x320 |

Resolved record fields (v5, offsets from record start):

| Offset | Type | Field |
|---|---:|---|
| 0x000 | char[51] | Title |
| 0x033 | char[51] | File Name |
| 0x133 | char[51] | Author |
| 0x166 | char[51] | Copyright |
| 0x1CB | char[51] | Administrator |
| 0x1FE | u8 | Linked |
| 0x1FF | u8 | Default BackGround |
| 0x200 | u8 | BK Type |
| 0x204 | u32 | BK Color |
| 0x208 | u32 | BK Gradient Color1 |
| 0x20C | u32 | BK Gradient Color2 |
| 0x210 | u8 | BK Gradient Shading |
| 0x211 | u8 | BK Gradient Variant |
| 0x214 | u32 | BK Texture |
| 0x218 | char[256] | BK Bitmap Name |
| 0x320 | u32 | Absolute offset of 4-byte length + zlib RTF blob |
| 0x334 | u8 | Raw item type (loader stores Type = raw-1) |
| 0x338 | u32 | PowerPoint Date |
| 0x33C | u32 | PowerPoint Size |
| 0x34C | u8 | Override Enabled |
| 0x34D | u8 | Font Size Limit Default |
| 0x350 | i32 | Font Size Limit |
| 0x354 | u8 | Font Name Default |
| 0x355 | char[255] | Font Name |
| 0x454 | u8 | Text Color Default |
| 0x458 | u32 | Text Color |
| 0x45C | u8 | Shadow Color Default |
| 0x460 | u32 | Shadow Color |
| 0x464 | u8 | Outline Color Default |
| 0x468 | u32 | Outline Color |
| 0x46C | u8 | Shadow Text |
| 0x46D | u8 | Outline Text |
| 0x46E | u8 | Bold Text |
| 0x46F | u8 | Italic Text |
| 0x470 | u8 | Text Alignment |
| 0x471 | u8 | Vert Alignment |
| 0x472 | u8 | Text Percent Rect Default |
| 0x473 | i32 | Text Percentage Left |
| 0x477 | i32 | Text Percentage Top |
| 0x47B | i32 | Text Percentage Right |
| 0x47F | i32 | Text Percentage Bottom |
| 0x483 | char[255] | Notes |
| 0x582 | char[12] | Song Number |
| 0x590 | i16 | DVDClipTitle |
| 0x592 | i16 | DVDClipChapter |
| 0x598 | i64 | DVDClipStartPos (×10000) |
| 0x5A0 | i64 | DVDClipEndPos (×10000) |
| 0x5A8 | i64 | DVDClipSegStartPos (×10000) |
| 0x5B0 | i64 | DVDClipSegLength (×10000) |
| 0x5B8 | i16 | DVDClipAngle |
| 0x5BA | i16 | DVDClipAudio |
| 0x5BC | i16 | DVDClipSubPicture |
| 0x5BE | u8 | DVDClipMuted |
| 0x5C0 | i32 | DVDClipVolume |
| 0x5C8 | f64 | FileSize (×10000) |
| 0x5D0 | i32 | FileDate |
| 0x5E0 | i64 | DVDClipBufferOffset |
| 0x5E8 | i32 | DVDClipFPSFlag |
| 0x5EC | f32 | Item guard used by the reader |
| 0x5F0 | i16 | BK AspectRatio |
| 0x5F4 | i32 | Unknown (reader passes to one field) |
| 0x5F8 | char[156] | AudioFileName |

Raw type values observed/derived from the loader: 1 song, 2 scripture, 3 PowerPoint, 4/5/7/9 media/blank-like groups, 6 DVD clip, 8 audio. Only raw type 1 (song) is imported by the app; the others are reported and skipped. The RTF blob decompresses to the same paragraph-based lyric RTF used by the Songs importer, so it reuses `slides_from_rtf`.

**Conclusion:** schedule v5 is a custom binary stream with a 0x3E-byte preamble, fixed 0x718 records, and out-of-line zlib lyric blobs. The layout above is validated against application-saved schedules and by decoding all blob offsets and RTF slides, not inferred from field names alone.

### 4.5 `.ewb` Bible format and importer

The installed Bible plugins (`asv.ewb`, `kjv.ewb`, `rva.ewb`, `hcsb.ewb`) share this structure:

| Offset | Size | Meaning |
|---|---:|---|
| 0x00 | 22 | `EasyWorship Bible Text` |
| 0x16 | 2 | Version 538 (`0x021A`) |
| 0x18 | 4 | Metadata length (60) |
| 0x1C | 60 | Metadata: +0 `0xE0`, +4 language ASCIIZ, +0x38 u32 |
| table | 66×224 | Book records |
| table_end | 4+len | 4-byte length + zlib marker `ezFree<ABBR>` |
| text_start | — | 66 text blocks, each zlib + 10-byte trailer |
| EOF-8 | 8 | `ezwBible` |

Book record (224 bytes): +0x33 chapter count (u8), +0x34 verse counts per chapter (one byte each, up to 150), +0xD0 u32 text-block offset, +0xD8 u32 block length. Each block is a zlib stream (decompresses to `chapter:verse text` lines separated by CRLF) followed by a 10-byte trailer whose u32 at +4 is the decompressed length. Book names are not stored; records follow the 66-book Protestant canon. Text is Windows-1252. ASV, KJV, and RVA each yield 66 books / 31,102 verses with zero structural warnings; HCSB metadata was inspected only, and its text is copyrighted, so it must not be imported as bundled content.

Importer scope: the `.ewb` parser requires user-supplied name/language/copyright/license/source plus explicit license confirmation, because the file itself carries no license metadata. It imports the full 66-book canon, reports chapter/verse count mismatches as per-book warnings, and rejects truncated/invalid offsets or zlib failures.

---

## 5. BDE / Paradox deep metadata

### 5.1 Containers

EasyWorship ships `emptyDB.dat`, `demoDB.dat` and `GWS_demoDB.dat` as ZIP archives (deflate) containing Paradox files. The empty DB has 61 entries across 11 tables:

- `.DB` (data), `.MB` (memo/blob), `.PX` (primary index), `.VAL` (field validation/dictionary), `.XG*`/`.YG*` (secondary indexes).

The user profile at `C:\Users\Public\Documents\Softouch\EasyWorship\Default\Databases\Data` has 61 files; the profile’s current database is not inside a ZIP.

### 5.2 Header parsing validated by size

Paradox `.DB` header observations (REA/local metadata, no record payload read):

| Field | Offset | Observation |
|---|---:|---|
| Record size | `0x00` u16 | e.g. Songs 1123, Schedule 2507, Backgrounds 601 |
| Header size | `0x02` u16 | 2048 or 4096 |
| File type | `0x04` u8 | 0 in captured tables |
| Max table size | `0x05` u8 | 2/4/16 depending on table |
| Record count | `0x06` u32 | e.g. Songs 223, SongKeys 1026 |
| Block chain | `0x0A..0x11` | next/num/first/last block |
| Modified flags | `0x12` u16 | observed |
| Field count | `0x21` u16 | e.g. Songs 45, Schedule 72, SongKeys 6 |
| Primary key fields | `0x23` u8 | Songs 2, Schedule 1, SongKeys 3 |
| Version ID | `0x39` u8 | `0x0c` in all captured tables |
| Field descriptors | `0x78` | 2 bytes per field: type, size |

For every captured table, **sum(descriptor sizes) equals the header record size**:

| Table | Record size | Field count | Key fields | Descriptor sum | Match |
|---|---:|---:|---:|---:|---|
| Songs | 1123 | 45 | 2 | 1123 | yes |
| Schedule | 2507 | 72 | 1 | 2507 | yes |
| Backgrounds | 601 | 35 | 1 | 601 | yes |
| SongKeys | 350 | 6 | 3 | 350 | yes |
| FeedThumbnails | 434 | 14 | 1 | 434 | yes |
| Downloads | 647 | 12 | 1 | 647 | yes |
| DVDClips | 149 | 21 | 1 | 149 | yes |
| DVDDisks | 70 | 3 | 1 | 70 | yes |
| SongHistory | 18 | 4 | 1 | 18 | yes |
| Vendors | 64 | 4 | 1 | 64 | yes |
| VideoThumbnails | 276 | 5 | 1 | 276 | yes |

The descriptor pairs for Songs begin `(alpha,50) (alpha,50) (int32,4) (int16,2) (alpha,100) (alpha,50) ...` and total exactly 1123 bytes. This is consistent with the field names from `Songs.VAL`, but **the name-to-slot association after the first fixed block is not fully verified**; a converter should use a Paradox library (for example pxlib) or validate field-by-field against an empty table.

### 5.3 Table inventory and record counts (metadata only)

From `emptyDB.dat` and the current user DB:

| Table | Fields | Key fields | Record size (empty/current) | Current records | Memo `.MB` bytes | Index files |
|---|---:|---:|---:|---:|---:|---|
| Songs | 45 | 2 | 1123 | 223 | 1,167,360 | `.PX`, `.XG0-2`, `.YG0-2` |
| SongKeys | 6 | 3 | 350 | 1,026 | 0 | `.PX`, `.XG0-2`, `.YG0-2` |
| Schedule | 72 | 1 | 2507 | 0 | 4096 | `.PX`, `.XG0`, `.YG0` |
| Backgrounds | 35 | 1 | 601 | 20 | 921,600 | `.PX` |
| SongHistory | 4 | 1 | 18 | 3 | 0 | `.PX`, `.XG0`, `.YG0` |
| Vendors | 4 | 1 | 64 | 2 | 0 | `.PX` |
| DVDClips | 21 | 1 | 149 | 0 | 4096 | `.PX`, `.XG0`, `.YG0` |
| DVDDisks | 3 | 1 | 70 | 0 | 0 | `.PX`, `.XG0`, `.YG0` |
| FeedThumbnails | 14 | 1 | 434 | 0 | 4096 | `.PX`, `.XG0`, `.YG0` |
| Downloads | 12 | 1 | 647 | 0 | 4096 | `.PX`, `.XG0-1`, `.YG0-1` |
| VideoThumbnails | 5 | 1 | 276 | 0 | 4096 | `.PX` |

No row payloads were decoded. The record counts and file sizes are metadata.

### 5.4 Version differences in the demo archive

`demoDB.dat` contains only Songs, SongKeys and Backgrounds, but its record sizes differ from the current/empty schema:

- Songs: **1117** bytes, 43 fields (current 1123/45)
- SongKeys: **346** bytes, 5 fields (current 350/6)
- Backgrounds: **595** bytes, 33 fields (current 601/35)

This is evidence of schema evolution across EasyWorship builds. A converter must not assume a single fixed offset table; it must read field descriptors per file.

### 5.5 BDE access model

- Imports show only `TUTIL32.DLL` `TU*` wrappers, not `IDAPITable`/`Cursor` directly in the EXE import table. The IDAPI/BDE interface is inside the BDE runtime.
- The binary references `SOFTWARE\Borland\Database Engine`, `PARADOX`, and `Software\Borland\Delphi\RTL`.
- `ZIP32.DLL`/`unzip32.dll` handle archive containers; BDE handles the extracted Paradox files.
- There is no SQLite, no embedded .NET, and no modern ORM.

**Interoperability implication:** a read-only converter should: (1) unzip the `.dat`; (2) read each `.DB` header and field descriptor array; (3) read `.VAL` field names; (4) use a Paradox library to iterate records by field name; (5) map only user-owned metadata/content; (6) never bundle BDE or copy copyrighted content.

---

## 6. Configuration and profiles

### 6.1 `.ewo` options

`Default.ewo` (6,605 bytes) is an INI-style options file. Sections/keys include:

- `[Options]`: `Default WordWrapping`, capitalization (`Capitalize All Words`, `Capitalize First`, `Capitalize Proper`), `Proper Words` list, scripture font limits, reference size/indent/only, display copyright, copyright margins/height, default background and typography defaults.
- Additional sections cover song/scripture typography, background, alerts, output, foldback, clock, PowerPoint and transition options.
- Values are plain text; no encryption was observed.

### 6.2 Machine settings

`ComputerSettings.ini` (996 bytes) contains `[ComputerSettings]` (`Retrace Checking`, `Video Quality`, preferred DVD codecs, DVD spindown, deinterlace, video transitions, Always Pause Video, DirectX Support) and `[Output]` (`Left`, `Top`, `Height`, `Width`, `Monitor Number`, margin percentages). This is the machine-level output/display configuration.

### 6.3 Hotkeys

`HotKeys.ini` matches the compiled defaults:

| Function | Values |
|---|---|
| Slide next / prev | `78,40,32` (N, Down, Space) / `80,38,8` (P, Up, Backspace) |
| Slide first / last | Home / End |
| Schedule next / prev | Right / Left |
| GoLive next / prev | PageDown / PageUp |
| Black / Clear / Logo | Ctrl+B / Ctrl+C / Ctrl+L |
| Section jumps | V / C / B / T / S / E / I / R |

### 6.4 Profiles

Profiles are `.ewp` files under `C:\ProgramData\Softouch\EasyWorship\Profiles`; the default profile points at a shared data root (`C:\Users\Public\Documents\Softouch\EasyWorship\Default`). User data roots contain `Databases`, `Options`, and `Resources` (Audio, Downloads, Images, Presentations, Videos). Profile paths are user-specific and are redacted in the evidence summary.

---

## 7. Presentation, output and media

### 7.1 State separation

The main form has distinct selectors for Live, Preview, schedule and song database (`TSongSelector` ×4), distinct slide selectors (`TSlideSelector` ×2), and independent preview/live frame state. Observed behavior:

- Double-clicking a schedule row resolves the row and calls the Go Live routine `0x7a7408`.
- `SpeedButton_LiveClick` controls the live output window visibility independently of the underlying live content; hiding output does not stop the live state.
- `SlideSelector_LiveChange` updates the live slide only when the live-preview flag is active.
- `SongSelector_LiveChange` marks the live song selector dirty and refreshes only when active.
- `MItem_FullViewClick`/`SummaryViewClick` switch the live output between full and summary views.
- `Action_VideoDJModeExecute` toggles a separate VJ mode byte.

### 7.2 Rendering layers

The live frame contains:

1. background color/gradient/texture/bitmap/video;
2. media layer (video/image/DVD/feed/PowerPoint);
3. `TRichDisplay` (WPTools-based rich text);
4. `TTranDisplay` transitions;
5. `TOverlayText`;
6. `TMessageAlertControl`;
7. embedded IE (`TEmbeddedWB`).

The rendering classes are custom EasyWorship components backed by linked third-party units. Transition options are represented by large transition form resources; transition families are not enumerated here because the transition assets/definitions are proprietary.

### 7.3 Output modes and alerts

- Go Live moves prepared content to live.
- Show/hide live output toggles the output window without destroying live state.
- Black, Clear text, and Logo are separate output modes; their handlers call transition helpers and update action captions.
- VJ changes background only.
- Full/Summary live views are separate presentation modes.
- Message alert and FoldBack alert share a form class; FoldBack mode is a flag (`+0x3cc=1`). Nursery alert has its own form class and timer.
- Foldback options are a dedicated form class; the output frame contains an independent typography/overlay path.

### 7.4 Media stack

Observed media units and APIs:

- **DirectShow/DSPack**: `TDSFilterGraph2`, `IFilterGraph`, `IFilterGraph2`, `FilterGraph`, `Video Mixing Renderer`, `DVD Navigator`, `Default DirectSound Device`.
- **DirectDraw 7**: `IDirectDraw7`, `IDirectDrawSurface7`, `IDirectDrawClipper`, `DirectDrawCreateEx`; dynamic `DDraw.dll`.
- **Direct3D 7/8**: `IDirect3D7`, `IDirect3DDevice7`, `Direct3DCreate8`, `D3DX8`; dynamic `D3d8.dll`.
- **DirectSound 8**: `DirectSoundCreate8`, `DirectSoundFullDuplexCreate8`, capture enumeration; dynamic `DSound.dll`.
- **Codec troubleshooting**: forms and strings for preferred DVD codecs, last-used codecs, DirectX enablement, and a warning that video transitions require DirectX/Direct3D and at least 16 MB video memory.
- **Supported file filters** include MPEG/MPG/M1V/M2V/MOD/MP2/MPA/MPE/IFO/VOB/ASF/WM/WMA/WMV/WMD/AVI/MP3/AAC/WAV/MIDI/RMI/SND/AU/AIF/AIFC/AIFF and BMP/RLE/DIB/GIF/JPG/PNG/ICO/EMF/WMF. Support depends on installed DirectShow codecs.
- **PowerPoint**: `classEWPowerPointHelper`, OLE and non-OLE importers, `ezwHookpp.dll`, Office 2000/MSPpt2000/VBIDE units and PowerPoint Viewer installation form.
- **Web/online**: EmbeddedWB component stack (`EmbeddedWB`, `EwbCore`, `EwbTools`, `EwbAcc`) + MSHTML/SHDocVw + WinInet/URLMON. Strings reference Bible download at `easyworship.com/bibles/` and SongSelect. Vendor attribution of EmbeddedWB was not verified from the binary. No network calls were made in this analysis.

---

## 8. Security and robustness observations (defensive)

These are observations, not exploit instructions.

- The binary has **no Authenticode signature** and reports **no header mitigation flags** (`DllCharacteristics=0`); the 32-bit process hosts legacy COM/IE/DirectShow components.
- It exposes an embedded IE/ActiveX surface (`TEmbeddedWB`, `MSHTML`, `SHDocVw`) used for online content; network access is possible through WinInet/URLMON when features are used.
- It parses external schedule files, Paradox tables, media files, and PowerPoint/COM content. Each parser is a potential robustness boundary; malformed inputs should be treated as untrusted by any converter.
- The build includes anti-tamper/licensing units and a `Timer_CheckForHackTimer`; these were **not analyzed**, by scope.
- The installed EXE’s version resource says 2009.2.4 but the PE timestamp is 2015 and copyright extends to 2015; provenance should be verified before using it as a canonical baseline. The `.BAK` 2009.1.9 copy is a cleaner comparison candidate.

---

## 9. Mapping to Anggur Baru Worship Deck 2.0

| EasyWorship 2009 mechanism | Worship Deck implementation | Status |
|---|---|---|
| Three-column workspace, preview list + large preview, Live + resource browser | `native/src/workspace.rs`; Preview list above current canvas, Live above Media/Latar browser | matched in current iteration |
| Separate preview/live selectors and state | `PresentationEngine` preview/live snapshots | matched |
| Go Live / double-click schedule item | Go Live action + F5 + double-click | matched |
| Show/hide output, Black, Clear, Logo, VJ | Layar menu, output modes, VJ background | matched for core modes |
| Schedule v5 binary stream | `.abw` project + SQLite snapshots; no v5 converter | **not implemented**; requires binary v5 parser |
| BDE/Paradox library | SQLite library + read-only Songs/.ews/.ewb importers; field dictionary, memo `.MB`, RTF-to-slide, schedule v5 records | **songs and `.ews` song items matched**; `.ews` non-song items/media/backgrounds not imported |
| DirectShow/DVD/ASF/WMV/PPT/IE/SongSelect | Media Foundation H.264/AAC/MP3/WAV/images only; no DVD/PPT/feed/IE | deliberately excluded |
| Foldback first-line/font/PowerPoint mirror | Stage current/next, clock, notes, private alerts | partial; first-line/PPT mirror absent |
| Profiles | single profile | intentionally deferred |
| Print/CCLI/song activity reports | not implemented | out of scope |
| Auto-advance timer | auto-preview; no auto-advance | intentionally excluded (operator safety) |
| Multi-audience output | one audience + one stage | additive gap |

The app now has a read-only `.ews` song-item importer and a read-only `.ewb` Bible importer, both with explicit validation and license/rights confirmation. The Songs importer is deliberately narrower and does not use BDE. Schedule backgrounds, media, scripture, PowerPoint, DVD, and audio items are still not imported from `.ews`.

### 9.1 Implemented read-only Songs importer

The analysis was applied to the native app as a dedicated importer rather than a general Paradox/BDE layer:

- **Source selection:** folder `Databases\Data`, `Songs.DB` plus siblings, or `.dat`/`.zip` archive. Only `Songs.DB`, `Songs.MB` and `Songs.VAL` are read.
- **Table envelope:** validates `recordSize`, `headerSize`, block code, record count, field count and that the `0x78` descriptor sizes sum exactly to the record size before decoding. Data block position is `headerSize + (block-1)*blockSize + 6 + record*recordSize`.
- **Field dictionary:** `.VAL` printable field names are mapped to descriptor order; `Title` and `Words` are required.
- **Memo (`Words`) layout resolved:** `Words` is a FmtMemoBLOb (type 12) with a 250-byte field. The first 240 bytes are an inline prefix; the final 10 bytes are the blob ID: 4-byte `.MB` offset with index in the low byte, 4-byte size, 2-byte modification number. When the size exceeds 240 bytes, the data is read from `Songs.MB` type-2 blocks (9-byte header) or type-3 suballocated blocks (12-byte header plus 5-byte pointer table entries).
- **Lyrics conversion:** RTF control words/groups are decoded to paragraph lines; blank paragraphs split sections; labels (`Verse`, `Chorus`, `Bridge`, `Pre-Chorus`, `Tag`, `Intro`, `Ending`) are removed from content and become native slide tags. Long sections are chunked.
- **Metadata/style:** title, author, copyright, administrator note, song number, favorite, font, text color, bold/italic, shadow/outline. Unsupported fonts and unknown properties are ignored rather than guessed.
- **Safety:** source files are read-only; no BDE, no writes, no license/activation data, no schedule/media/background import. The UI requires a rights confirmation and offers duplicate skipping.
- **Validation:** on the user's installed library, 223 source records parsed to 223 songs / 1,097 slides with 0 warnings; a temporary import inserted 149 unique titles, skipped 74 duplicate titles, and reported 0 invalid records. Synthetic fixtures cover folder, `.dat` ZIP, type-2 memo, type-3 memo, RTF escaping and label extraction.

---

## 10. Unknowns and next evidence

1. **v5 record field offsets — resolved (§4.4).** Validated with application-created, public-domain song schedules. Item-type mapping is partially resolved: song is implemented; scripture/media/PowerPoint/DVD/audio are skipped pending controlled samples.
2. **`Words` and memo placement — resolved.** `Words` is a FmtMemoBLOb (type 12, 250-byte field); bytes 0–239 are inline and the final 10 bytes point into `Songs.MB`; type 2 and type 3 blocks are implemented and validated against the installed library.
3. **Full 90-form parse.** 22 forms remain structurally unparsed due to unsupported TPF0 property value types; class/event/caption metadata was recovered tolerantly but full property trees are not complete.
4. **Class-to-method ownership.** The published-method table provides names/addresses, but mapping every method to its owning VMT/class requires parsing Delphi VMT/RTTI class tables; not done exhaustively.
5. **SQLMem role.** The unit set is present; whether it backs on-demand/search, temporary schedule data, or another feature is unresolved.
6. **Media runtime behavior.** DirectShow/DVD/PPT paths were identified statically; they were not exercised in this analysis.
7. **Installed-binary provenance.** The 2015 timestamp/size/version mismatch with the `.BAK` copy needs resolution before treating the installed EXE as canonical.
8. **EntryPoint/WinMain and Delphi RTL initialization.** The single-instance bridge and form/resource startup are identified, but the PE entrypoint/WinMain call chain and Delphi RTL boot sequence were not traced; main-form `FormCreate` is not yet mapped to its VMT slot.
9. **License/anti-tamper modules.** Present but deliberately out of scope.

---

## 11. Evidence index (read-only)

All paths are under `..\EasyWorship-RE\` relative to this repository.

| Evidence | Content |
|---|---|
| `evidence/03-overview.json` | 14,816 procedures, 12,243 strings, segments |
| `evidence/22-pe-resources.json` | full 487-resource tree, 499 directories |
| `evidence/23-pe-imports.json` | 42 import descriptors and APIs |
| `evidence/24-packageinfo-strings.txt` | 500 package/unit/symbol strings |
| `evidence/25-schedule-v5-fields.txt` | ordered v5 referenced strings/addresses |
| `evidence/26-config-keys.txt` | `.ewo`/INI/profile key inventory |
| `evidence/27-pe-metadata.txt` | PE header/version/manifest facts |
| `evidence/27b-resources.txt` | resource type counts and RCDATA catalog |
| `evidence/dfm-forms.json` | TPF0 parse results (68 full, 22 errors) |
| `evidence/dfm-deep.json` | tolerant main/multi-live form classes, events, captions |
| `evidence/dfm-deep-summary.txt` | human-readable form/event summary |
| `evidence/published-methods.json` | 970 RTTI method entries / 755 names/addresses |
| `evidence/method-disassembly.txt` | supplemental disassembly of selected method entries |
| `evidence/paradox-inventory.json` | table headers, field names, descriptor arrays, sums |
| `evidence/paradox-inventory.txt` | table inventory summary |
| `evidence/29-root-summary.json` | aggregate counts for this report |
| `evidence/rea-root-bundle.json` | 57 REA evidence records, 22.5 MB |
| `evidence/ui-*.png`, `ui-inventory.txt` | earlier Win32/UIA UI observations |

External evidence/tooling remains read-only under `..\EasyWorship-RE\` (REA 6.8.0, Ghidra 12.1.4, scripts, target copies).

---

## 12. Legal and ethical boundary

- No EasyWorship code, DFM layout, icons, images, transitions, lyrics, Bible translations, media, or product data were copied into Worship Deck or this report.
- No activation, serial-number, licensing, anti-tamper, or DRM logic was inspected or bypassed.
- No network endpoint was contacted.
- The analysis is limited to lawful interoperability: understanding public behavior, file envelopes, and workflow for an independent implementation.
- Any future converter must operate only on the user’s own lawful data, must not bundle BDE or other proprietary runtimes, and must not redistribute copyrighted content.

---

## 13. Sources for format cross-checks

- pxlib documentation: <https://pxlib.sourceforge.net/documentation.php?manpage=pxlib>
- Paradox file structure reference: <https://www.cnblogs.com/88223100/p/The-PARADOX-File-Structure.html>
- REA/Ghidra evidence listed above.

The format cross-checks were used only to validate the observed header offsets; no third-party source code was copied into the application.
