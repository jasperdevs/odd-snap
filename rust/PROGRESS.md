# Progress of the move to Rust

Done means: works, has tests, and was checked against the C# app. Compiled only does not count.

## Rules
- The C# app in `src` stays as it is until the switch. Settings, history and secrets keep their formats.
- `core` and the other shared packages call no system. Each system has a thin part.
- One heavy build at a time, tests on a hidden desktop, never the real settings, history or captures.
- What needs the user: pushing this branch, merging to main, releases, Store and winget, installing, signing, keys.

## Decisions
- What OddSnap draws itself (capture screen, bar, editor, preview) is one shared renderer in `core`.
- Settings pages, menus and dialogs are described once as data, and drawn with the real controls of each system.
  Tried with the settings on Windows: one description of the pages, drawn with the controls that are part of Windows
  (XAML). It opens in about 0.2 s and needs 19 to 44 MB while open, most of which stays after closing. WinUI 3 would add
  about 40 MB of files. Plain old controls were not tried: they have no switches or cards.

- A preview button that does not work yet is hidden, so none does nothing.
- The test program keeps everything in `%APPDATA%\OddSnap Rust test` and its shortcut is Ctrl+Alt+Shift+S, so it never
  touches the released OddSnap. At the switch that folder and the way to start change.
- On "auto", Windows in zh-CN, zh-TW or pt-AO gets English, as in the C# app. Probably a bug there; kept for now.

- Tests open no windows and make no sound unless the user agreed: a hidden desktop does not hide beeps. This also goes
  for `check` in `settings-window`. What needs a window stays "not seen" here.
- Google Lens gets a link through the same upload everywhere. In the C# app the button of the preview and the shortcut did it in two ways.
- Private info is hidden before a capture is copied or shown, on another thread. When the text cannot be read, nothing is uploaded and a message says so.
- A capture that can still become smaller for the size limit is copied as a picture only, because its file can get another name.
- Setup saves every change at once, like the settings, and not when a page is left.
- The lists with languages in the text window jump to what is typed. In the C# app they could be filtered.
- What OddSnap draws itself gets one set of windows for all systems (`windows/src/drawn`). `desktop` says what each system
  has to do for them: `surface.rs` is a window that takes pixels. It has a part for Windows, macOS and Linux, and a
  made-up one in memory, so windows are tested without opening any.
- On Linux what OddSnap draws goes through X11 or Xwayland, because Wayland lets no program place its windows. Settings
  are GTK 4 with libadwaita. On a Mac everything is AppKit.
- A file is only deleted for good when the user said so. Without a recycle bin nothing is deleted, and that is told.

## Parts
| Part | State | Checked how |
|---|---|---|
| Capture screen, bar, rectangle, freeform, picking a window, all monitors, turned and HDR monitors, pointer in the picture (Windows) | works on one ordinary monitor. Not tried on a real second, turned or HDR monitor. Center select, color picker, size label, lens and guides work too. Reading text and codes, whole screen, active window, last region, copy only, delay, tips on the bar, and the menus of the tray and of "more" work. Shortcuts are taken from the settings. An area can be changed first, the wheel goes to parts of a window, windows get round corners in a PNG, and there is a flash. Left: stickers, drawing, largest size and file size, shortcuts with the Win key that Windows holds | `--test`, whole program on a hidden desktop. Parts with a made-up window of three levels. Round corners on one real window, only in memory (80 ms). Not seen: the flash, active window with a picture, a shortcut on a real keyboard |
| Copy and save (PNG, JPEG, BMP) | works | tests from C#, `--test-clipboard`, hidden desktop |
| Languages | all texts and rules moved and used by what is shown so far. Adds 9 MB: pack them. Mac and Linux wording left | 8 tests |
| History files | database, search and moving old lists work, and captures, colors, texts and codes are kept in it. Left: the window with history, reading text in pictures for the search, forgetting one that is deleted from its preview | 52 tests. Both ways with the C# code: all fields, 144 searches, 176 damaged files |
| Uploads | all 23 services. In the app on Windows: by itself after captures, stickers and recordings, the button of a preview, AI Redirect and Google Lens, messages, sounds, history, and stopping when the app closes. Secrets are opened with the key of Windows | 65 tests with servers on this PC; the app part has a test for what history gets. No real service was tried, and no message of it was seen |
| Preview (Windows) | shows, stays, pins, stacks, fades or slides, close, save, copy, delete, folder, copy path, upload, AI, copy text, PDF, and a picture with a title under it for recordings and AI Redirect. Left: dragging it out, share, edit, float, Office, print, smaller | sizes and timing against the C# tests, `--test-preview`, hidden desktop. Not run: delete, save dialog, opening the folder |
| Builds on Mac and Linux | workflow written, never ran: the branch is not pushed | |
| Messages | cards with text, color, picture and a button, translated | Shown on a hidden desktop and looked at, also in Arabic |
| Reading text and codes | Windows reads the text; the window with the text and the languages to choose from are left | A test reads back what Windows wrote. 11 kinds of codes are found |
| Settings file and pages as data | every setting, type, usual value and text; the last region is saved. Secrets are encrypted as before | 42 tests, checked against the C# settings. A secret from .NET opens in Rust and the other way round |
| Settings window (Windows) | all pages, search, shortcuts and lists. In the app: opens from the tray, saves, takes shortcuts again, languages, devices, export, import, reset. Buttons for installing, updating, sounds, backgrounds, the search index and removing are off until those parts are in. Open: Tab has one extra stop without a name before the search field. Differs: long lists jump instead of filter, tools move by a menu instead of dragging, no Win key shortcuts yet | 2 tests, every page in every language as text; most pages looked at on a hidden desktop. A tab character in the search field is fixed, but not tried since. Not seen: OCR, Stickers, History, Uploads, About, other scales, right to left on screen, contrast themes, Windows 10, a real keyboard or screen reader |
| Icon by the clock (Windows) | white or black, a red dot while recording, tips, what a click does. Left: History, middle click | 2 tests, only as a picture |
| Log | a file per day, without secrets | tests |
| Scrolling captures (Windows) | in the app: choosing, automatic and by hand, holding Down, status, end of the page, joining. Left: its sounds | 5 tests: a made-up page that moves is joined pixel for pixel, by hand, and failing pictures. **Its windows never ran**, for the same reason as recording. Not tried: a real page, holding Down |
| Recording (Windows) | in the app: area or window, format, changing the area, countdown, border, bar with pause and discard, pointer, clicks and keys, sound, camera, saving, history, clipboard, tray menu, GIF shortcut; one that runs is saved when the program ends. Left: HDR on the graphics card, sources on Mac and Linux | 71 tests, and one in the app that makes a GIF with keys on it through the same way as the app. The bar, border and countdown looked at as a picture in memory. **The windows themselves never ran**: tests may not open windows now. Not tried: microphone, camera, clicks, HDR, long ones, a real screen from start to end |
| Drawings | all tools, picking, turning, changing, undo, and the file they are kept in. Not used by the app yet. Left: typing with a caret, the bars and pickers | 39 tests, 18,000 random steps against a full redraw. Lines, shapes, pen and highlight compared with pixels of the C# app; the rest looked at. Not tried: files between both apps |
| Stickers | cutting out on this PC and with both services, Python way, models and downloads, brush, outline, shadow, kept stickers. In the app: making one, what is missing, saving, history. Left: the window to change one, downloads from the settings, jobs that go on in the background | 29 tests; compared with the C# code on 8 pictures: outline, shadow and brush are the same, a cutout differs by at most 2.6 of 255 to the eye. Not tried: a real model, graphics card, real services |
| Setup and updates (Windows) | what 0.11.4 needs is at the top of `setup/src/lib.rs`: its own updater can install a Rust version, and that can go back. Also start with Windows, one copy at a time, commands, removal, Store. In the app: one copy at a time, commands, the steps of the updater, looking for and installing an update from the settings. Entries for starting with Windows and the Start menu wait for the switch, and so does the button to uninstall. `IS_RELEASED` in `windows/src/program.rs` turns the test names off. Left: when "What's new" is due, and the release files listed below | 44 tests. With the real `Update.exe`, a made-up program and a server on this PC: C# to Rust, Rust to Rust, Rust to C#, a damaged package. Not tried: the real 0.11.4 and its packages, Setup.exe, entries that `Update.exe` writes, the Store, ARM64 |
| Picture tools | sizes, WebP, opening files, backdrops, hiding private info, joining a scrolled page, PDF, Office. In the app: WebP, hiding private info, backdrop, longest side and largest file size after a capture, PDF. Left in the app: Office | 49 tests, and one in the app that reads a picture with a word hidden; compared with the C# code on made-up pictures: WebP, hiding and joining give the same, backdrops differ by under 0.3 of 255 in all but three. Differs: photos are turned as their EXIF data says. Not tried: text read by Windows, Office |
| Editor and drawing on captures | in the app on Windows: the editor, drawing on the capture screen, stickers, pins, background, and drawings that are kept with a capture. Letters that are put together are taken from Windows | 110 tests, and 22 pictures with real letters, 16 of them looked at. 4K: 3 ms per mouse move, 280 ms to open. **The windows never ran.** Not tried: pen, typing Chinese or Japanese, next to the C# editor |
| Recording editor | in the app on Windows: cuts, speed, crop, sound, captions, saving, and opening by itself after a recording. Differs: one drag is one step to undo | tests with FFmpeg and a made-up recording. **The window never ran**, and no sound was played |
| Quick toolbar, bar at every edge | in the app on Windows | tests, pictures; the window never ran |
| Windows for all systems | pins, quick toolbar, recent captures, editor windows and dialogs, recording, scrolling, flash. Left: the capture screen and the preview, and moving Windows onto them | tests with made-up windows |
| Mac and Linux | what each has to do is written down (`desktop/src`). Being written: both systems, and the settings with GTK and AppKit | only type checks on this PC. **Nothing ran.** It needs GitHub's machines, so a push |
| Sounds | all packs and events, own files, volume, silence while the sound of the PC is recorded. In the app: captures, messages, text, codes, colors, recordings, uploads, and choosing and hearing them in the settings. Left: the picture of the sound in the settings. `src/OddSnap/Assets` has three recordings that have to move with it | 27 tests; all 117 made sounds are the same as in C#, own files in 6 formats nearly so. **Never played.** Mac and Linux left |
| Everything else | see `FEATURES.md` | |
| Installs, translation, captions | FFmpeg and Python with winget, the three translators, the speech model, background jobs, and the texts and buttons of the settings for them. In the app on Windows. FFmpeg on Mac and Linux left. The four Whisper files have to come with the app | 33 tests with made-up programs; a tiny speech model gave the same as Whisper.net. No real install, translation or speech was tried |
| Small windows | what is in them and what they do: the text window with translation, setup, what's new, how it works with its moving picture. Each system still has to draw them | 10 tests; five pictures of the demo looked at |

## To do for the release files, at the switch
- `release.yml`: put the Rust `OddSnap.exe` with icon and version in `publish`, drop the .NET runtime from `--framework`, and
  take the version from somewhere else than `OddSnap.csproj`.
- `scripts/windows/try.ps1` waits for "perf.startup" in the log. The winget script asks for .NET. `Build-Msix.ps1` runs
  `dotnet publish`.
- Before a release: go from a real 0.11.4 to Rust and back on a spare PC.
- Needs the user: signing, releases, winget and Store.

## Found in the C# app, not fixed there
- History: a repair that is interrupted loses everything, and one that skips a row deletes the damaged original.
- Two copies that are open at once write over each other's lists of texts, colors and codes.

## Packages used
- Linux: gtk4, gdk4-x11, libadwaita, x11rb, zbus, libloading (ISC). macOS: the objc2 packages, block2, dispatch2 (MIT, or Zlib or Apache)
All MIT or Apache, some with BSD-3, ISC or Unicode-3.0 parts below them.
- System calls: windows-sys, windows, and for the settings window windows-core, -collections, -future, -numerics
- Codes: rxing (the same library as now, in Rust; brings chrono, num, regex, encoding_rs, codepage-437)
- Pictures and settings: png, jpeg-encoder (also IJG), serde_json, regex-lite (for the log)
- Drawings: zip, png, serde_json
- History: rusqlite (with SQLite, public domain), sha1, sha2
- Picture tools: fancy-regex, flate2, image, libwebp-sys (the libwebp in it is BSD-3; needs a C compiler), serde_json
- Installs, translation, captions: libloading (ISC), percent-encoding, windows, serde_json
- Setup: semver, serde_json, sha1, sha2, zip, flate2, windows, windows-core, windows-future
- Sounds: windows
- Stickers: flate2, libloading (ISC), md-5, sha2, png, zip, zune-jpeg (or Zlib), serde_json. Also downloads onnxruntime when the user asks, as now
- Uploads: ureq, native-tls, suppaftp, russh, russh-sftp, tokio, url, percent-encoding, base64, hmac, getrandom

Build with `--profile trial` to try something out. Speed is only measured with `--release`.
