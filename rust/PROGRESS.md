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
  To be tried with one small page first.

- A preview button that does not work yet is hidden, so none does nothing.
- On "auto", Windows in zh-CN, zh-TW or pt-AO gets English, as in the C# app. Probably a bug there; kept for now.

## Parts
| Part | State | Checked how |
|---|---|---|
| Capture screen, bar, rectangle, freeform, picking a window, all monitors, turned and HDR monitors, pointer in the picture (Windows) | works on one ordinary monitor. Not tried on a real second, turned or HDR monitor. Center select, color picker, size label, lens and guides work too. Reading text and codes works. Left: stickers, drawing, scrolling, active window, delay, resizing first, parts of windows, round corners of windows | `--test`, whole program on a hidden desktop |
| Copy and save (PNG, JPEG, BMP) | works | tests from C#, `--test-clipboard`, hidden desktop |
| Languages | all texts and rules moved, not used by the screens yet. Adds 9 MB: pack them. Mac and Linux wording left | 8 tests |
| History files | database, search and moving old lists work; not used by the app yet | 50 tests. Being checked both ways with the C# code |
| Uploads | all 23 services, not used by the app yet. Secrets still have to be opened by the Windows part | 65 tests with servers on this PC. No real service was tried |
| Preview (Windows) | shows, stays, pins, stacks, fades or slides, close, save, copy, delete, folder, copy path. Left: dragging it out, messages with text, share, edit, float, AI, upload, Office, print, PDF, copy text, smaller | sizes and timing against the C# tests, `--test-preview`, hidden desktop. Not run: delete, save dialog, opening the folder |
| Builds on Mac and Linux | workflow written, never ran: the branch is not pushed | |
| Messages | cards with text, color, picture and a button, translated | Shown on a hidden desktop and looked at, also in Arabic |
| Reading text and codes | Windows reads the text; the window with the text and the languages to choose from are left | A test reads back what Windows wrote. 11 kinds of codes are found |
| Drawing tools, recording, settings pages as data | started | |
| Everything else | see `FEATURES.md` | |

## Packages used
All MIT or Apache, some with BSD-3, ISC or Unicode-3.0 parts below them.
- System calls: windows-sys, windows
- Codes: rxing (the same library as now, in Rust; brings chrono, num, regex, encoding_rs, codepage-437)
- Pictures and settings: png, jpeg-encoder (also IJG), serde_json
- History: rusqlite (with SQLite, public domain), sha1, sha2
- Uploads: ureq, native-tls, suppaftp, russh, russh-sftp, tokio, url, percent-encoding, base64, hmac, getrandom

Build with `--profile trial` to try something out. Speed is only measured with `--release`.
