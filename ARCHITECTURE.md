# OddSnap Architecture

This document records how the app is put together today and the design-system
rules every UI change must follow.

## 1. Current architecture

```
OddSnap.sln
├── src/OddSnap                WPF + WinForms production app; the Windows version, and the source of the others
├── src/OddSnap.Desktop        the Linux and macOS version: compiles src/OddSnap again, plus what each system needs
├── src/OddSnap.Toolkit        the parts of WPF, WinForms and System.Drawing the app uses, for Linux and macOS
├── src/OddSnap.Generator      connects the XAML files to their code in that version
├── src/OddSnap.Tests          xUnit suite for pure, non-UI logic
├── src/OddSnap.Desktop.Tests  the Linux and macOS version in memory, with pictures of every window
└── src/OddSnap.SystemCheck    tries everything on a real Linux or Mac; uses its screen, keyboard and clipboard
```

### src/OddSnap (production app)

- **Coordinator:** `App` is a partial class split across `App/` —
  `App.Startup.cs` (boot, wizard, tray, hotkeys, warmup), `App.Hotkeys.cs`
  (hotkey → capture launch), `App.Capture.cs` / `App.Capture.Handlers.cs`
  (capture orchestration + overlay event wiring), `App.Upload.cs`,
  `App.Lifecycle.cs` (settings window, history init, idle memory trim).
- **Services (`Services/`):** settings persistence (`SettingsService`,
  debounced atomic JSON writes + legacy migration + DPAPI protection of
  secrets), history (`HistoryService` + SQLite `HistoryStore`), search index,
  uploads (24 destinations), OCR/translation/sticker local runtimes,
  hotkeys, sounds, install/update. `PackagedApp` tells the Microsoft Store
  copy apart, where Windows does the updates, startup and uninstall
  (`scripts/msix/README.md`). Services are where business logic belongs —
  views must not grow capture/OCR/upload logic.
- **Capture engines (`Capture/`):** GDI + DXGI screen capture,
  `RegionOverlayForm` (annotation overlay, ~15 partials), recording
  (ffmpeg/NAudio/AnimatedGif), scrolling capture. These are mature and
  intentionally conservative: **do not rewrite them as part of UI work.**
  Overlays run on a dedicated STA thread (`CaptureOverlayThread`); results
  marshal back via `App.TryPostToAppDispatcher`.
- **UI (`UI/`):** WPF windows (Settings, Toast, OCR results,
  SetupWizard) + WinForms capture surfaces. No MVVM layer today; settings
  logic lives in `UI/Settings/*` partials.

### One app for Windows, Linux and macOS

Features, windows, texts and settings are written once, in `src/OddSnap`. On
Linux and macOS the same files compile against `OddSnap.Toolkit`, which draws
with Skia and opens its windows with Avalonia. So a change to a window or a
feature reaches all three; there is nothing to copy.

- **New code** goes in `src/OddSnap` as always. If it calls Windows itself
  (P/Invoke, registry, WinRT), put that part in `Name.Windows.cs`, which only
  Windows compiles, and its counterpart in `src/OddSnap.Desktop`. Files that
  are about Windows as a whole are listed as `WindowsOnly` in
  `OddSnap.Desktop.csproj`.
- **What a system does differently** is behind `IDesktop`
  (`OddSnap.Toolkit/Platform`), with one implementation in
  `OddSnap.Desktop/Platform/Linux` and one in `Platform/Mac`.
- **The look** of Windows is what the XAML says. Linux (GNOME) and macOS have
  theirs in `OddSnap.Toolkit/Looks/*.xaml` and `Wpf/SystemLook.cs`: the same
  windows with the controls, colors, shadows and glass of the system.
- **On a Mac the controls are Apple's own.** The template of a control has a
  `SystemFace` around what it draws. Where `IDesktop.HasControl` says that the
  system has one, `SystemControls` hands over its place and value instead of
  drawing it, and `MacControls` puts a real `NSSwitch`, `NSPopUpButton`,
  `NSButton` or `NSSlider` there. `MacMenu` does the same for the sidebar and
  toolbar of Settings. The app only knows its own controls. One with a color
  of its own, or at another UI scale, is still drawn.
- **Liquid Glass** is only for programs that say they were made for macOS 26.
  `pack.sh` writes that number into the program, because the one of .NET is
  older.
- **Texts** that name something of Windows (Recycle Bin, Explorer, taskbar)
  get other words from `OddSnap.Desktop/Localization/{mac,linux}.json`.
- **A type or member the Toolkit does not have** is a compile error in
  `OddSnap.Desktop`, so CI finds it. Add it there with the behavior of WPF.
- `scripts/desktop/pack.sh` made the packages. Releases are made of the Rust
  version now, with `rust/scripts/pack.sh` and `desktop.yml`.

### Threading rules

- WPF UI on the main dispatcher; capture overlays/recording on dedicated STA
  threads; always come back through `TryPostToAppDispatcher`.
- Persistence flushes are debounced on timer threads; never block the UI
  thread on disk or network.

## 2. Design system (the rules)

Single source of truth for color/typography/motion:

| Concern | Source of truth | Notes |
|---|---|---|
| WPF palette | `Presentation/Theme.cs` | Semantic tokens only (`BgCard`, `TextSecondary`, …). Never hardcode hex in XAML or code-behind; use `DynamicResource` keys published by `Theme.ApplyTo`. |
| WinForms/GDI palette | `Helpers/UiChrome.cs` | Must mirror `Theme` values; when adding a token add it to both (or derive it). |
| Sizes | `Presentation/Sizes.cs` | Text, icons, controls, windows and spaces. `UI/WindowParts.cs` makes the parts of a window with them, and `Look` has what differs per system. `SizeTests` fails for any other number; `SizeBoard` draws all of them on one page. |
| Motion | `UI/Motion.cs` | All durations/easings; respects the reduced-motion setting via `Motion.Disabled`. |
| Window chrome | `UI/OddSnapWindowChrome.cs` | Rounded corners + DWM dark mode + pre-Win11 fallback. Every top-level window goes through it. |

Hard rules for new/modified UI:

1. **Live theming:** every window subscribes to `Theme.Changed` and re-applies
   brushes; unsubscribe on `Closed`. Light and dark must both be checked.
2. **DPI:** no pixel-snapped absolute layouts; run at 100/125/150/200 %.
   WinForms surfaces scale through `UiScale`.
3. **Localization:** every visible string goes through
   `LocalizationService.ApplyTo`/`Translate`; layouts must survive +40 %
   string growth and RTL.
4. **Keyboard & accessibility:** the focus visuals of the system,
   `AutomationProperties.Name` on icon-only buttons, full tab order.
5. **Restraint:** monochrome accent, subtle borders, no gradients, no
   decorative animation. Match Windows 11 Settings visual density.

## 3. Testing & safety rules

- `src/OddSnap.Tests` covers pure logic (settings normalization, filename
  templates, localization fallback, history utilities, hotkey formatting,
  upload validation). CI runs it on every push/PR (`build.yml`, `test` job).
- Tests must never: open windows, register global hotkeys, capture the
  screen, touch the network, or write outside the temp directory. The user's
  real settings/history under AppData are off-limits.
- Visual verification of app windows uses `--settings` plus
  `PrintWindow(PW_RENDERFULLCONTENT)` so occluded windows can be captured
  without disturbing the desktop. Never trigger real capture hotkeys during
  automated checks.

## 4. Website

`site/` (React 19 + Vite + Tailwind v4) builds into `docs/`, which is the
committed GitHub Pages artifact — after editing `site/src`, run
`npm run build` in `site/` and commit the regenerated `docs/`. CI type-checks
and builds the site on every push (`build.yml`, `site` job) but does not
deploy; deployment remains the committed `docs/` folder.

## 5. Signing Windows releases

The release workflow uses Velopack on GitHub-hosted Windows runners. Configure
the repository secrets `WINDOWS_SIGN_PFX_BASE64` (a base64-encoded PFX with one
code-signing private key) and `WINDOWS_SIGN_PFX_PASSWORD`. Set the Actions
variable `REQUIRE_WINDOWS_SIGNING` to `true` to block releases if either secret
is missing. Without that variable, omitting both secrets allows unsigned builds.
Providing only one secret always fails packaging.

For signed builds, each architecture must pass publisher verification before
upload. The installer and the copies of `OddSnap.exe` in the portable ZIP and
full update package must have valid signatures from the configured certificate.
The certificate is imported into the disposable runner's current-user store.
See [Velopack code signing](https://docs.velopack.io/packaging/signing).
