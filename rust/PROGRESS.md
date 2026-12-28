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
| Capture screen, bar, rectangle, freeform, picking a window, all monitors, turned and HDR monitors, pointer in the picture (Windows) | works on one ordinary monitor. Not tried on a real second, turned or HDR monitor. Left: other tools, magnifier, size label, guides, delay, resizing first, parts of windows, round corners of windows | `--test`, whole program on a hidden desktop |
| Copy and save (PNG, JPEG, BMP) | works | tests from C#, `--test-clipboard`, hidden desktop |
| Languages | all texts and rules moved, not used by the screens yet. Adds 9 MB: pack them. Mac and Linux wording left | 8 tests |
| History files | started | |
| Uploads | started | |
| Preview (Windows) | shows, stays, pins, stacks, fades or slides, close, save, copy, delete, folder, copy path. Left: dragging it out, messages with text, share, edit, float, AI, upload, Office, print, PDF, copy text, smaller | sizes and timing against the C# tests, `--test-preview`, hidden desktop. Not run: delete, save dialog, opening the folder |
| Builds on Mac and Linux | workflow written, never ran: the branch is not pushed | |
| Everything else | see `FEATURES.md` | |

## Packages used
windows-sys (MIT/Apache), png (MIT/Apache), jpeg-encoder (MIT/Apache and IJG), serde_json (MIT/Apache).
For history, not finished: rusqlite (MIT, with SQLite, public domain), sha1 and sha2 (MIT/Apache)
