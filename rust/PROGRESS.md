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
- On "auto", the system language uses the same aliases as a language chosen in settings.

- Tests open no windows and make no sound unless the user agreed: a hidden desktop does not hide beeps. This also goes
  for `check` in `settings-window`. What needs a window stays "not seen" here.
- Google Lens gets a link through the same upload everywhere. In the C# app the button of the preview and the shortcut did it in two ways.
- Private info is hidden before a capture is copied or shown, on another thread. When the text cannot be read, nothing is uploaded and a message says so.
- A capture that can still become smaller for the size limit is copied as a picture only, because its file can get another name.
- Setup saves every change at once, like the settings, and not when a page is left.
- Systems that ask which screen to record do so before the capture screen covers the question.
- The lists with languages in the text window jump to what is typed. In the C# app they could be filtered.
- What OddSnap draws itself gets one set of windows for all systems (`windows/src/drawn`). `desktop` says what each system
  has to do for them: `surface.rs` is a window that takes pixels. It has a part for Windows, macOS and Linux, and a
  made-up one in memory, so windows are tested without opening any. The app on Windows uses them too.
- On Linux what OddSnap draws goes through X11 or Xwayland, because Wayland lets no program place its windows. Settings
  are GTK 4 with libadwaita. On a Mac everything is AppKit.
- Deleting a capture yourself puts it in the recycle bin, and on a drive without one it is gone for good, as in the C# app.
  What OddSnap deletes by itself, such as old captures, stays when there is no recycle bin.
- Linux: the program needs GTK 4 and libadwaita, which the C# app did not. The AppImage brings its own, and
  `launcher` only uses them where the system has none.
- A test build never writes into the entries of the real OddSnap (starting with the system, menu, uninstalling). Only a build with
  `ODDSNAP_RELEASED` has that name, folder and shortcut.
- Not taken over on purpose: a smaller copy of the picture in a preview (it only lives for seconds), a gray "(not
  translated yet)" (every language has texts), and language files that somebody puts into the folder of the program.

- `FEATURES.md` is filled in by a script from a line by line comparison with the C# code. Only what was seen in the running
  app gets an `x`: in pictures or logs of GitHub's machines, next to 0.11.4 where that runs.
- The settings on Windows keep the title bar of Windows, with "Settings" and without an icon.
- Short lists in the settings on Linux work like in other programs of GNOME: typing a letter does not jump.
- While typing on a picture, undo takes back the typed text first and then drawings. In C# it was drawings first.
- Keys that only count for a while (Escape, Enter while something is chosen or recorded) are not taken on Wayland outside
  KDE, because the desktop would ask the user for each.
- GitHub's machines use the same version of Rust as this PC (1.95.0), because a newer one has other
  style rules.

## Parts
"Seen on GitHub" means that the app ran on a machine there and pictures of it were looked at. On this PC no window is
opened and no sound played, since the user heard earlier tests. So **nobody has used the app with their own hands yet**.

| Part | State | Checked how |
|---|---|---|
| Capture screen and bar | area, freeform, windows, center, colors, text and codes, stickers, drawing, whole screen, active window, last region, copy only, delay, tips, lens, guides, menus, changing the area first | tests. Used on GitHub next to 0.11.4 on Windows: selecting, bar, lens, menus, tips, arrow, colors, text, whole screen, a second monitor. On Linux in X11, GNOME and KDE. Not tried: a turned or HDR monitor |
| Copy and save | PNG, JPEG, BMP, WebP, largest side and file size, PDF, print, share, Office, open with, dragging out | tests from C#. Not tried: printing, sharing, Office, dragging |
| Preview, messages, pins, recent captures, quick toolbar, bar at every edge | all in the app | tests, pictures. Used on GitHub next to 0.11.4: preview, pin and its menu, recent captures, quick toolbar |
| Editor and drawing | all tools, text, stickers, backdrops, drawings kept with a capture | tests, 22 pictures; 18,000 random steps against a full redraw. Every tool, undo, copies, menus, crop, zoom, a background, saving and opening again were used on GitHub next to 0.11.4. Not tried: pen, typing Chinese or Japanese |
| Recording and its editor | area or window, countdown, border, bar, pointer, clicks, keys, sound, camera, GIF; cuts, speed, crop, captions | tests with FFmpeg and made-up pictures. On GitHub with real screens: an area, sound of the PC and a made-up camera on Windows, a made-up microphone on Linux, no frame dropped; the recording editor next to 0.11.4. Not tried: a real camera and microphone, HDR, long recordings |
| Scrolling captures | automatic and by hand | tests with a made-up page. A long page was captured on GitHub next to 0.11.4 |
| History | files as in 0.11.4, search, the page in the settings, reading text for the search | tests both ways with the C# code. Seen on GitHub on all three, and it keeps its captures from 0.11.4 and back |
| Settings and small windows | Windows (XAML), Linux (GTK), Mac (AppKit) have the same pages. The app uses all three | tests of the pages. Seen on GitHub: all pages on Linux and the Mac in several languages; on Windows a program goes through the pages (`check` in `settings-window`) |
| Uploads | all 23 services, AI Redirect, Google Lens | tests with servers on this PC. No real service was tried |
| Stickers, installs, translation, captions | in the app | tests with made-up programs; a tiny speech model gave the same as Whisper.net. No real install, model or translation |
| Sounds | all packs and events, own files, the picture of a sound | tests; all 117 made sounds are the same as in C#. Played and heard through a made-up speaker on GitHub |
| Languages | all texts, packed to 2 MB | tests |
| Setup and updates (Windows) | what 0.11.4 needs is at the top of `setup/src/lib.rs`. Starting with Windows, the Start menu and uninstalling work in a build with `ODDSNAP_RELEASED` | with the real `Update.exe` and a made-up program: C# to Rust, Rust to Rust, Rust to C#, a damaged package. On GitHub: from the real 0.11.4 to this one and back; the app was also used on Windows for ARM64. Not tried: clicking through Setup.exe, the Store |
| Linux and Mac | `desktop` has all system functions | on GitHub: all tests, `system_check` and the app on Linux (x64, ARM64) and on a Mac (Intel, Apple silicon). Linux with X11, and with GNOME and KDE on Wayland. On both: shortcut, capture, recording (no frame dropped), the recording editor, and ending while it is open |
| The parts of 0.11.4 that were missing | since the last run: settings on Windows move and hold still like before, colours of recordings are changed on the graphics card, sound in the recording editor, FFmpeg and Python on Linux and Mac, glass and the main menu of a Mac, colours of GNOME and macOS, undo and the menu in text fields | 1,022 tests on Windows. Settings, colors and the recording editor were seen on GitHub |
| Setup and updates (Linux, Mac) | finding the copy, one at a time, entries, updating and removing an AppImage or .app | tests with made-up folders. On GitHub: from the real 0.11.4 to this one and back on both; the AppImage also starts on an Ubuntu without GTK |
| Everything else | see `FEATURES.md` | |

### Not tried
GitHub's machines cannot do these, so nobody knows yet whether they work:
- a real camera and a real microphone (made-up ones work)
- HDR and a real graphics card: those machines have none
- the shortcuts while a game fills the screen
- uploads to the real services: they need accounts (made-up servers work)
- Office, a printer of paper (printing to a file works), and apps to share with
- sleep and the lock screen
- sound in a recording on a Mac: those have no speakers (video and GIF work)
- the Store version

### Left on Linux
Trying it by hand. `scripts/wayland.sh` uses it on GNOME and KDE, without a screen or a graphics card.

### Left on the Mac
Trying it by hand, with the permissions that macOS asks for. Uploads and updates use the proxy of the system, but not one
that a script (PAC) chooses, and no SOCKS proxy.

Screen readers find nothing in what OddSnap draws itself on Linux and the Mac. That is the same in the C# app. On Windows
they find the buttons, fields and texts of every window.

### Small differences from the C# app, known and left
- The window with copied text has no arrow between the two languages and no button to make it as large as the screen.
- History shows a small camera on videos instead of the word "VIDEO".
- The settings window is named "Settings". A capture that is gone is told in other words.
- In Arabic and Hebrew, Latin letters in a search box start at the left, as in every box of Windows.
- On Linux "b.txt" is saved as "b.txt.png".

## How GitHub's machines try it
`.github/workflows/rust.yml`: clippy and tests; `desktop/examples/system_check.rs` tries every function of the system;
`scripts/try.ps1` uses the app and takes pictures; `scripts/pack.sh` makes the packages; `scripts/update.ps1` and `update.sh`
go from the real 0.11.4 to them and back. The scripts refuse to run without `CI`, because they open windows.
`scripts/use*/run.py` clicks, drags and types in the running app, and ticks in `FEATURES.md` what it saw.

Tests that do anything in any order, and compare what is shown with a full repaint each time: `cargo test any_order` in
`editor`, with `ODDSNAP_SEED` and `ODDSNAP_TRIES` for other or more of them. A failure prints the last things that were done.

## Size on Windows (x64), made with `pack.sh` on this PC
| | 0.11.4 | Rust |
|---|---|---|
| Installer | 19.1 MB | 14.6 MB |
| Portable | 16.5 MB | 12.0 MB |

The program itself is 19.2 MB. 0.11.4 also needs .NET.

## Speed and memory next to 0.11.4
`scripts/measure.ps1`, both one after the other on the same machine of GitHub (Windows, no graphics card, 28 December 2026).
| | 0.11.4 | Rust |
|---|---|---|
| Start until the shortcuts work, ms | 484.4 | 66.7 |
| Shortcut until the bar is there, ms | 52.4 | 16.3 |
| Settings for the first time, ms | 668.0 | 397.5 |
| Settings, ms | 232.8 | 299.2 |
| Memory of its own when idle, MB | 29.2 | 5.9 |
| In use when idle, MB | 31.2 | 3.0 |
| Memory of its own right after 12 captures, MB | 43.6 | 9.6 |
| And 30 s later, MB | 39.1 | 6.2 |
| With the settings open, MB | 93.5 | 164.8 |
| And 40 s after closing them, MB | 62.9 | 70.1 |
| Processor when idle, ms per second | 2.3 | 0.0 |
| Download, MB | 15.7 | 13.3 |
| Installed, MB | 37.5 | 23.9 |

Opened and closed eight times in a row with the word "settings", they take 572 ms here and 860 ms in 0.11.4, and 65 MB
stay instead of 151 MB. The settings are what is worse: the controls of Windows (XAML) take that memory while they are open, with all pages built
ahead like in 0.11.4. Opened and closed 16 times, what stays stops growing at about 63 MB after ten times.
`measure.ps1` looks at the window itself, because the logs of the two stop their clocks at different moments.

These numbers are from before the round for speed below. They have to be measured again on GitHub's machines.

## The round for speed (1 January 2027)
Before and after on one PC with a screen of 2560 by 1440, in ms unless it says otherwise. The pictures are the same.
| | Before | After |
|---|---|---|
| Save a PNG | 11.3 | 4.9 |
| Save the smallest PNG | 58.8 | 7.0 |
| Open a PNG | 19.3 | 4.2 |
| Save a JPEG | 23.6 | 6.5 |
| Thumbnail | 20 | 2.3 |
| Editor: one step of dragging an arrow | 14.5 | 1.3 |
| Editor: one step of dragging a blackout | 12.8 | 0.4 |
| First search after a capture, 10,000 captures | 146 | 28 |
| Shortcut until the capture screen, on a hidden desktop with a made-up picture, median | 20 to 32 | 7 to 10 |
| Start, hidden desktop, median | 86 | 71 |
| Memory of its own with the settings open, MB | 104 | 73 |
| Processor while recording, % of one core | 184 to 219 | 29 to 41 |

- Reading the real screen comes on top of the capture screen. The first capture after the start gains less.
- Recorded files can be up to about 24% larger.
- Going straight to a settings page that is not made yet takes longer (Tools 45, now 94 ms).

## To do for the release files, at the switch
- The Store package is made of this too now. Not tried: installing it on a PC of a person, and the certification kit.
- Needs the user: signing, releases, winget and Store.

## Found in the C# app, not fixed there
- Windows draws a yellow border around the monitor during a recording, although OddSnap asks for none: a program has to ask for access to that first.
- "Delete" in the recording editor deletes for good without a question when the file is on another computer.
- A highlight that is partly blacked out colors the black when the drawings are opened again.
- A GIF is lost when the disk gets full in its first seconds. In Rust what was recorded stays.
- A click on OddSnap while it is still starting is lost when that takes longer than 0.8 seconds. In Rust the second start waits.
- A pasted picture or text that is only partly blacked out is whole again when the file is opened later. In Rust the hidden
  part is gone for good.
- Saving a video with a silence never ends with some new FFmpegs (seen with a build of October 2026). Fixed in Rust.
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
- Round at 859fa5de: Windows 1162 of 1181 checks right, Linux 1102 of 1119, no Mac (GitHub had none free). Found with it: the yellow border was still there where "Screenshot borders" is off in Windows, so the screen is copied there now; OddSnap could hang while ending, so it ends by itself once all is written; a page of text could be read as a barcode, so a barcode has to be more than one line of pixels. An edit of part_more_left.py had failed without being noticed, and is in now.
- Round at 4606b1f9: Windows 1168 of 1194, Linux 1088 of 1098, Mac 145 of 195 (the first one with all its new checks). No yellow border any more, but that change took away the round corners of windows and made scrolling captures black: a window alone uses the service of Windows again, and the first picture of the older way, which can be empty, is not used. A second start no longer puts a waiting update in place while OddSnap runs, which closed editors with changes that were not saved. In a narrow window on Linux a page opens. On the Mac rows that belong to a switch come at once, and the settings open on the display with the pointer. Open: on GitHub's Macs a program that played before the recording is not heard.
- Round at 7df0a7e4: Windows 1187 of 1194, Linux 1111 of 1119, the desktops of Linux 64 of 64. The Mac had no machine. Round corners, scrolling captures and an update beside changes that are not saved are right again. Two recordings were wrong for the first time since the first picture is left out: it is only left out now when it is all black, and a check makes eight recordings one after another. Once, the free places for a button of the preview stayed after it was let go (not found why, a check does it 24 times now). On Linux a row in Arabic once stayed too wide after the window got narrow (not found why). A second sound card cannot be made on GitHub's Windows machines, so four checks of sound devices cannot work there.
- Round at 704ac251: Windows 1184 of 1189, its devices 71 of 77, Linux 1110 of 1119, the desktops of Linux 64 of 64, Mac 299 of 333. Six machines that only click and type anything found that OddSnap can end by a full stack; where is not known yet, so from now on Windows writes down what it was doing and the check says the names of it. The camera was missing in the last picture of some recordings, because it was let go while that picture was still being made. In the settings a button of the preview that was clicked with the mouse got the keyboard as if with Tab, which showed the words over it, and then the next click did nothing.
- Round at dccce18f: Windows 1196 of 1203, its devices 71 of 77, the desktops of Linux 64 of 64. The full stack was found: the same clicks break it again. When nothing on a page of the settings could have the keyboard, for example while a question closed, Windows gave it back to OddSnap and OddSnap to Windows without an end. It gives it back once now. The camera in the last picture and the buttons of the preview are right.
- Round at 6ad95c81: Windows 1192 of 1202 (one machine died), its devices 71 of 77, Linux 1119 of 1119, the desktops of Linux 64 of 64. The stack no longer gets full. One of the machines that click anything found that OddSnap can stand still: it answers Windows, but no shortcut works and no window closes. Most likely it waited for Explorer, which asks what to do when a dropped capture has the name of a file that is there. A drop no longer waits for the other app, with a check that does this, and a machine that finds OddSnap standing still now says what it was doing. Not proven yet. In a test, `--settings` can be followed by a picture to open.
- The Mac at 6ad95c81: 439 of 455, its devices had no machine. Seven of the 16 came after a check in Arabic: macOS reads the direction before OddSnap reads its language, so a settings file that is swapped by hand is mirrored once. The checks take that away now.
- Round at ea35395b: Windows 1197 of 1204, its devices 71 of 77, the desktops of Linux 64 of 64; Linux was not built (a check for Windows was read there) and the Mac had no machine. In a random run Explorer asked about a dropped capture, and OddSnap went on: what it was doing was written down, and it was waiting for the user as always. The seven that failed are checks: one read the window for a name before Windows put another in its place, and one dropped the capture on another window instead of the desktop.
- Round at 79f4385d: Windows 1201 of 1204, its devices 71 of 77, Linux 1118 of 1119, the desktops of Linux 64 of 64, no Mac. The note above was wrong: OddSnap does stand still while Explorer asks about a dropped capture, and the check now shows it every time. To say that the copy may be made later (IDataObjectAsyncCapability) changes nothing. OddSnap handles its messages itself now while another app takes longer than 0.2 seconds with what was dropped (IMessageFilter).
- Rounds at 797bdfb5 and 4ba2f163: a dropped capture that Explorer asks about no longer holds OddSnap up, seen in both. In one random run at 797bdfb5 the settings stopped opening after five minutes, for good ("Cannot create instance of type AutoSuggestBox"). The same clicks twice more and four other runs of 15 minutes did not bring it back, so its cause is not known. What comes in while Explorer asks is no longer disturbed by still more messages, the error has its number now, and there is a check that ends parts of Windows one by one. Windows 1203 of 1207, Linux 1116 of 1119.
- Round at 635135fc: Windows 1202 of 1207, its devices 71 of 77, Linux 1095 of 1096, the desktops of Linux 64 of 64, no Mac. The settings still open after most parts of Windows were ended one by one; the one for text input was not running then, so the check starts it first now. On Linux a tool that is moved with Alt+Up lost the keyboard for a moment, and quick presses with it: it gets it back at once now. The other failures, and letters that seemed lost in the round before, are checks that looked or typed too early. While something else in OddSnap reads the same screen (the older way of Windows allows one), a recording wrote the same line into the log every second; it says it once now.
- Round at d894428c: Windows 1203 of 1206 (two of the machines that click anything were lost), its devices 71 of 77, Linux 1120 of 1121, the desktops of Linux 64 of 64, no Mac. Quick Alt+Up presses all count on Linux now, seen working. The settings also open after the part of Windows for text input was ended, so that is not why they once stopped opening. The lost machines: the program that runs the checks has a window of its own, and a random Ctrl+C or click on its cross most likely ends it, so it is hidden first now. The rest were checks: FFmpeg was ended too late, a message was gone before it could be clicked. New: four machines click and type anything on Linux too.
- Round at 10d6f76f: Windows 1203 of 1208, its devices 71 of 77, Linux 1096 of 1101, the desktops of Linux 64 of 64, no Mac. No machine that clicks anything was lost since the window of the runner is hidden. The first four of those on Linux did 1000 to 2000 things each without an end or a standstill; they only failed because a dozen changed editors each asked before closing, so the check closes everything first now and then looks at memory. Known and small: on a very busy computer the second half of a double click on Install can still stop the install, because the 0.7 seconds count from when the click is handled (the C# app does the same). The rest were checks that typed too early.
- Round at 3caa3dd2: Windows 1205 of 1208, its devices 71 of 77 (at 5ecccec4), Linux 1120 of 1126, the desktops of Linux 64 of 64, the Mac 327 of 336 (at d894428c; two of its parts had no machine). The settings stopped opening for good a second time, 68 seconds into random clicking, and again only until OddSnap ends. Why is still not known. OddSnap starts again by itself now when that happens, but only when nothing of it is open or busy and not in its first 20 seconds; otherwise it says so as before. The log gets which controls Windows can still make. The rest were checks: "Center select" had been chosen by a random click and was kept, as it should be; on Linux memory was looked at before the 30 seconds after which it is given back at the latest. New on Linux: every window ten times, and what stays in memory after it.
- On the user's Mac (macOS 27.4, Apple silicon) at 10d6f76f, as far as it goes without its permissions: 25 of 25 starts with the settings, all screens open, six languages, a message slides away in all four corners, nothing used at rest, nothing leaks. On their PC the same build is installed; its copy did 28 of 28 checks on a hidden desktop.
- The Mac's permission to scroll and to read the parts of windows: no text of OddSnap, the README or the website names a page for it, and there was no link to one. macOS asks the first time; after a no, scrolling capture just did not scroll (the C# app does the same). From the second time on OddSnap opens the page now, as it does for the screen. The link is still Privacy_Accessibility: in the settings program of macOS 27.4 that key belongs to "System & App Protection Override", and the "Accessibility" page where ordinary programs cannot be is Privacy_AccessibilityApps. That was read in the program, not seen by opening it. There the user can also choose single programs. By what other projects report from 27.3, AXIsProcessTrusted then says yes as soon as one program is chosen, CGPreflightPostEventAccess still says no, and macOS no longer asks by itself. So since 27.3 the page opens the first time already, never when a program was chosen, and scrolling is tried in any case. Whether a chosen program then really scrolls, and whether macOS asks while the parts of a window are looked for, has to be tried. On the user's Mac with macOS 27.4 the link opens "System & App Protection Override", which is the right page, and with that permission a page that scrolls became one picture. Access for a single chosen program was not tried.
- On the user's Mac (macOS 27.4, a sharp screen of 2940 by 1912) with its permissions, at f472dabe and 5c873036: 381 of 441 different checks right at least once. Two mistakes of OddSnap: macOS 27 took a press in the outermost 3 points of the capture screen as the start of changing its size, so a drag from the edge did nothing or made it smaller; and Pause made the bar of a recording wider, so Stop came under the pointer (on all systems). Both are fixed and were seen right there, in the build for Intel. Of the rest, uploads need a certificate that only GitHub's machines get, keys in a recording need Input Monitoring, and most of the others count in pixels of a screen that is not sharp. About ten of History (cards that are not in the list, a menu that does not come, the question for deleting) open their window in a size of pixels, so there it was half as large and cards were cut off; they are right on the Macs of GitHub. Why the check of the place where the editor opens did not find the picture was not looked into there. macOS itself drops clicks for 0.2 s after a menu closes. HOME does not keep the preferences of a program apart on a Mac: they are the user's. Not run: sound, the Trash, Finder, the Dock, windows for choosing files.
- Round at f472dabe: Windows 1207 of 1209, Linux 1115 of 1128 (eight of the 13 were one wrong list in a check). "Settings that cannot be opened: OddSnap starts again" is right. After random clicking on Linux 300 to 700 MB stay in memory; it is spread over the memory of the C library, and why is not known yet.
- Round at 5c873036: Windows 1205 of 1209, Linux 1113 of 1128, the desktops of Linux all right, no Mac. A mistake of OddSnap on Linux: letters that a keyboard sends with a number older than Unicode (Russian, Greek, Hebrew, Arabic, Thai, Polish, Czech, Turkish) were dropped without a word in the editor and in all windows it draws itself. libxkbcommon says now which letters they are.
- Round at da8b33de: Windows 1205 of 1209, Linux 1130 of 1130 for the first time, the desktops of Linux all right, the Mac 164 of 165 as far as it had machines. On Linux X stops sending the old news of another keyboard to programs that use XKB, so OddSnap asks for the new ones; it knows all four layouts, and after 15 minutes of clicking anything it has 250 to 265 MB instead of up to 514. Two mistakes of OddSnap: when another program held the history for a moment, a damaged one was not made again and new captures stayed out of it (files are put in place with a little patience everywhere now, as the installer did), and on a Mac a menu near the bottom of the screen went below it, with its last rows behind an arrow. The rest were a setting that random clicks had chosen, and holding Down until the end.
- Round at 6df7a9c4: Windows 1205 of 1209, Linux 1128 of 1131, the desktops of Linux all right, the Mac 471 of 481 with every part. A damaged history is made again and a menu of the Mac stays on the screen, both seen. Clicking anything broke OddSnap twice on Windows: once inside Windows.UI.Xaml while a list of the settings was open and another program was clicked, and once in the "Save As" window of Windows itself, where a random Ctrl+D had deleted a file. The first has a check now that does it 150 times, and what Windows writes down is read with the names of Windows.
- Round at 49086ac0: Windows 1206 of 1210, Linux 1072 of 1073 (three machines never got their packages), the desktops of Linux all right, its devices as before, the Mac 477 of 481. A preview at the top of a Mac slides off the screen, seen. The crash in the settings came back with the same clicks both times, and the pictures show why: a list of the settings stayed open when another window was clicked, and a click into it then breaks Windows.UI.Xaml (ElementGestureTracker::ProcessPointerInformation). Lists and what a search finds close now when another window is clicked, not seen yet; a check does it with a list, a menu and the search. "Holding Down until the end" failed for weeks because the check timed the wheel, which stops before OddSnap has waited its 1.2 seconds. On Linux a question has the title bar of the desktop on purpose, like the other windows.
- Round at 3883d837: Windows 1207 of 1211, Linux 1108 of 1110 (one machine never got its packages), the desktops of Linux all right, the Mac 479 of 481 (only its two of sound). The six machines that click anything on Windows found no end of OddSnap, and lists close when another window is clicked: the crash in the settings is gone. Two mistakes of OddSnap found with it. When a recording ended, or the shortcuts were taken again, Escape was also taken from a scrolling capture beside it, which then stayed open; every part gives back only its own shortcuts now. And a capture that another program held at the moment it was opened lost what could be changed in it, without a word in the log: drawings, stickers, pictures and uploads wait for less than a second now, as files that are written already did, and what still fails is in the log. Neither was seen fixed yet. On Linux OddSnap was gone once after 13 minutes of clicking anything, and nothing said how; a crash there leaves a file now that the check reads. The other two on Windows were an Enter that came before a list had moved, and a field for uploads that did not get what was typed; that check says now who had the keyboard.
- Round at 4de5e977: Windows 1210 of 1212, Linux 1111 of 1114 (one machine never got its packages), the desktops of Linux all right, the Mac 477 of 481 (two of them sound). None of the machines that click anything, six on Windows and four on Linux, found an end of OddSnap. Drawings of a capture that another program holds for a moment are there. Escape in a scrolling capture after a recording ended is still not proven: the check waited for both bars to go and never pressed it. In a recording that went on until FFmpeg was ended the pictures were more than 0.4 seconds apart from the clock at most; it is measured now as in all other recordings, with its numbers. On Linux keys in a recording once seemed to stay 2.3 seconds, not known why; the check keeps the picture now. The rest were checks: a lock of Windows tried on Linux and the Mac, the port on Linux read before the keyboard left it, and the pointer of the Mac read as a color.
