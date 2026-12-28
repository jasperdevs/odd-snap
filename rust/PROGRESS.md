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

## Parts
| Part | State | Checked how |
|---|---|---|
| Capture screen, bar, rectangle, freeform (Windows) | one monitor, no HDR | `--test`, whole program on a hidden desktop |
| Copy and save (PNG, JPEG, BMP) | works | tests from C#, `--test-clipboard`, hidden desktop |
| Languages | started | |
| History files | started | |
| Uploads | started | |
| Preview | started | |
| Builds on Mac and Linux | workflow written, never ran: the branch is not pushed | |
| Everything else | see `FEATURES.md` | |

## Packages used
windows-sys (MIT/Apache), png (MIT/Apache), jpeg-encoder (MIT/Apache and IJG), serde_json (MIT/Apache)
