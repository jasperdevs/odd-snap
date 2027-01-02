# What the Rust version must do

Every feature of the C# app that someone can notice. Tick a line when the Rust version does it and it was tried.

- Files are in `src/OddSnap/` unless they start with `OddSnap.Desktop/`, `OddSnap.Toolkit/`, `OddSnap.SystemCheck/` (all in `src/`), `scripts/` or `.github/`.
- W, M, L: the line is about Windows, Mac or Linux.
- Made by reading the code of version 0.11.4. The app was not run for it. Line numbers move when the C# code changes.
- Some lines are in two parts, because part 7 lists again what Mac and Linux share.
- In part 7, a tick under "Missing on Mac or Linux" means: checked, and either still missing on purpose or added.

3629 lines:

- 1. Start, tray, shortcuts, setup, updates, logs: 225
- 2. Capture and the bar: 449
- 3. Drawing tools, editor, stickers, pins: 596
- 4. Preview, saving, history, uploads: 592
- 5. Settings, sounds, languages, look: 673
- 6. Recording, text, translation, codes, private info: 547
- 7. Mac and Linux: 547

How to read the boxes:
- `[x]` works, seen in the running app. "seen: W" at the end means only on that system so far
- `[~]` is in the Rust code and was compared with the C# code, and has tests where that is possible. **Nobody has seen it in the running app yet**
- `[>]` can only be done at the switch, such as release files
- `[-]` not taken over on purpose, or C# does not have it either
- `[ ]` not done

## Decide first: these look like mistakes in the C# app

Not counted above. Copy them only on purpose.

- On Mac and Linux, Delete in the preview and in History removes files for good instead of moving them to the trash. The check for a bin only knows Windows drives (Services/RecordingDeletion.cs:51).
- For the same reason, "Also delete the saved files" does nothing on Mac and Linux (Services/RecordingDeletion.cs:30).
- `InstallService.Install` and `--post-install` are not used by anything in this repo. The installer is made by Velopack (Services/InstallService.cs:95).

## 1. Start, tray, shortcuts, setup, updates, logs

### Start
- [x] Runs in the background with an icon by the clock; no main window opens (App/App.Startup.cs:135; W/M/L) seen: L
- [~] Order at start: settings, language, sounds, look, setup, tray icon, news, shortcuts (App/App.Startup.cs:73; W/M/L)
- [x] First start, or setup not finished: the setup window opens before anything else works (App/App.Startup.cs:127; W/M/L) seen: W/L
- [x] Setting: "OddSnap ready" message from the system at start, with the shortcuts to use; off by default (App/App.Hotkeys.cs:82; W/M/L) seen: W/L
- [x] The ready message changes when the capture or color shortcut is not set (App/App.Hotkeys.cs:118; W/M/L) seen: W/L
- [x] The ready message is not shown when "What's new" is due, or when a shortcut failed (App/App.Hotkeys.cs:99; W/M/L) seen: W/L
- [~] With "Fast capture" on, capture screen, screen reading and icons are made ready at once (App/App.Startup.cs:142; W/M/L)
- [~] With it off, only the capture screen is made ready, 3 seconds after start (App/App.Startup.cs:182; W/M/L)
- [~] With it on, 24 history pictures are loaded ahead, if history is on (App/App.Startup.cs:240; W/M/L)
- [x] With history off, no history folder is made at start (App/App.Startup.cs:232; W/M/L) seen: W/L
- [x] Leftover frames of a GIF recording that was cut off are deleted (App/App.Startup.cs:154; W/M/L) seen: W/L
- [~] 20 seconds after start, pictures are read again when a new version reads text better (App/App.Startup.cs:257; W/M/L)
- [x] Failure to save settings shows "Settings save failed" (App/App.Startup.cs:82; W/M/L) seen: W/L
- [x] After 10 idle seconds it gives memory back, at most every 20 seconds (App/App.Startup.cs:121; W/M/L) seen: W
- [x] It does not give memory back during a capture, recording, upload or while a window of its own is in use (App/App.Lifecycle.cs:502; W/M/L) seen: W
- [x] Fast capture keeps everything in memory, unless OddSnap uses over 384 MB (App/App.Lifecycle.cs:535; W/M/L) seen: W
- [-] Windows 10 version 2004 (build 19041) or newer is needed (OddSnap.csproj:4; W) **Not taken over:** C# only names the version for the compiler and checks nothing when it runs; the same here

### Start with the system
- [>] Starts with Windows through the user's own startup list, no admin rights (Services/UninstallService.Windows.cs:220; W)
- [>] The path there is corrected at every start (App/App.Startup.cs:97; W)
- [>] Turning it off leaves the entry of another copy that still exists (Services/UninstallService.Windows.cs:242; W)
- [>] A copy run from a build folder never touches that entry (Services/UninstallService.Windows.cs:231; W)
- [>] Store copy uses Windows' own startup switch, off until asked for (Services/PackagedApp.cs:62; W)
- [>] Store copy: after the first start, what Windows Settings says counts (App/App.Startup.cs:95; W)
- [>] Store copy turned off in Windows Settings: OddSnap says to turn it on there (Services/PackagedApp.cs:75; W)

### Only one copy at a time
- [x] Only one OddSnap runs; a second start waits 250 ms, passes on what was asked and ends (App/App.Startup.cs:43; W/M/L) seen: W/M/L
- [x] Started again with nothing asked, the running one opens Settings (App/App.Startup.cs:58; W/M/L) seen: W/M/L
- [>] A start by Windows at sign-in opens nothing when a copy is already running; only the Store copy knows this (App/App.Startup.cs:55; W)
- [x] The second start waits up to 30 s until the first one listens, so nothing that was asked during a slow start is lost (App/App.Startup.cs:60, there it gives up after 800 ms; W/M/L) seen: W/L
- [x] Each user of the computer has a channel of their own (Services/SingleInstanceActivationService.cs:39; W/M/L) seen: L
- [x] Store, installed and portable copies share one lock, so only one of them runs (App/App.Startup.cs:39; W/M/L) seen: L

### Command line
- [x] Words work plain, as --word or as /word, in any case; the first known one counts (Services/SingleInstanceActivationService.cs:175; W/M/L) seen: W/M/L
- [x] A command does the same as its shortcut, also when OddSnap was not running yet (App/App.Startup.cs:161; W/M/L) seen: W/M/L
- [x] settings, open-settings: opens Settings (Services/SingleInstanceActivationService.cs:149; W/M/L) seen: M/L
- [x] capture, area: opens the capture screen (Services/SingleInstanceActivationService.cs:150; W/M/L) seen: L
- [x] fullscreen, screen: takes the whole screen (Services/SingleInstanceActivationService.cs:151; W/M/L) seen: L
- [x] window: takes the active window (Services/SingleInstanceActivationService.cs:152; W/M/L) seen: W/M/L
- [x] last: takes the last area again (Services/SingleInstanceActivationService.cs:153; W/M/L) seen: W/M/L
- [x] copy: captures to the clipboard only (Services/SingleInstanceActivationService.cs:154; W/M/L) seen: W/M/L
- [x] text, ocr: reads text (Services/SingleInstanceActivationService.cs:155; W/M/L) seen: W/L
- [x] color, colour: picks a color (Services/SingleInstanceActivationService.cs:156; W/M/L) seen: W/M/L
- [x] scan, qr: scans a code (Services/SingleInstanceActivationService.cs:157; W/M/L) seen: W/L
- [x] sticker: makes a sticker (Services/SingleInstanceActivationService.cs:158; W/M/L) seen: W/L
- [x] scroll: scrolling capture (Services/SingleInstanceActivationService.cs:159; W/M/L) seen: W/L
- [x] record: starts or stops recording in the chosen format (Services/SingleInstanceActivationService.cs:160; W/M/L) seen: W/M/L
- [x] gif: starts a GIF recording, or stops the recording that runs (Services/SingleInstanceActivationService.cs:161; W/M/L) seen: W/M/L
- [x] pin: pins the last capture on top (Services/SingleInstanceActivationService.cs:162; W/M/L) seen: W/M/L
- [x] pin with a picture file: pins that file (App/App.Lifecycle.cs:238; W/M/L) seen: W/M/L
- [x] toolbar: shows or hides the quick toolbar (Services/SingleInstanceActivationService.cs:163; W/M/L) seen: W/M/L
- [x] history: opens History (Services/SingleInstanceActivationService.cs:164; W/M/L) seen: M/L
- [x] recent: shows or hides recent captures (Services/SingleInstanceActivationService.cs:165; W/M/L) seen: W/M/L
- [x] open, edit: opens a picture in the editor; asks for one when no file is given (Services/SingleInstanceActivationService.cs:166; W/M/L) seen: W/M/L
- [x] paste: edits the copied picture (Services/SingleInstanceActivationService.cs:167; W/M/L) seen: W/M/L
- [x] pin-copied: pins the copied picture (Services/SingleInstanceActivationService.cs:168; W/M/L) seen: W/M/L
- [x] A picture file alone opens in the editor, as from "Open with" (App/App.Startup.cs:35; W/M/L) seen: W/M/L
- [x] Picture files are png, jpg, jpeg, bmp, webp and gif; only the first is used (Services/CaptureOutputService.cs:71; W/M/L) seen: W/M/L
- [x] A relative file path is read from the folder the command was typed in (Services/SingleInstanceActivationService.cs:190; W/M/L) seen: W/M/L
- [x] --uninstall or /uninstall: removes OddSnap without a question; not in the Store copy (App/App.Startup.cs:19; W/M/L) seen: L
- [x] --post-install: shows setup again (App/App.Startup.cs:91; W/M/L) seen: W/L
- [x] Unknown words are ignored: OddSnap just starts (Services/SingleInstanceActivationService.cs:183; W/M/L) seen: W/M/L

### Tray icon
- [x] Icon is the logo in white on a dark taskbar and black on a light one (UI/TrayIcon.Windows.cs:129; W) seen: W
- [x] It changes at once when Windows switches between light and dark (UI/TrayIcon.Windows.cs:39; W) seen: W
- [-] If the logo can't be drawn, a simple Y shape is used (UI/TrayIcon.Windows.cs:278; W)
- [x] While recording, a red dot with a white edge is on the icon (UI/TrayIcon.Windows.cs:258; W) seen: W
- [x] Left click does what is chosen in settings; area capture by default (UI/TrayIcon.cs:99; W/M/L) seen: W/M/L
- [x] Left click while recording always stops the recording (UI/TrayIcon.Windows.cs:98; W) seen: W
- [x] Middle click opens History (UI/TrayIcon.Windows.cs:109; W) seen: W
- [x] Right click opens the menu at the pointer (UI/TrayIcon.Windows.cs:112; W) seen: W
- [x] The tip says what a click does, in the chosen language (UI/TrayIcon.cs:134; W/M/L) seen: W/L
- [x] The tip while recording says a click stops it (UI/TrayIcon.Windows.cs:79; W) seen: W
- [~] Its messages use Windows' notifications without the Windows sound (UI/TrayIcon.Windows.cs:46; W)

### Tray menu
- [x] First the capture tools, in the order chosen in settings (UI/TrayIcon.cs:48; W/M/L) seen: W/M/L
- [x] Each shows its icon and its shortcut (UI/TrayIcon.cs:58; W) seen: W
- [x] While recording, Record becomes "Stop recording" (UI/TrayIcon.cs:53; W/M/L) seen: W/M/L
- [x] While recording there is also Pause or Resume (UI/TrayIcon.cs:55; W/M/L) seen: W/M/L
- [x] "Open image..." (UI/TrayIcon.cs:61; W/M/L) seen: W/M/L
- [x] "Edit copied image", only when a picture is copied (UI/TrayIcon.cs:64; W/M/L) seen: W/M/L
- [x] "Pin copied image", only when a picture is copied (UI/TrayIcon.cs:65; W/M/L) seen: W/M/L
- [x] Settings (UI/TrayIcon.cs:68; W/M/L) seen: W/M/L
- [x] Recent captures (UI/TrayIcon.cs:69; W/M/L) seen: W/M/L
- [x] History (UI/TrayIcon.cs:70; W/M/L) seen: W/M/L
- [x] Quit (UI/TrayIcon.cs:72; W/M/L) seen: W/M/L
- [x] The menu is made again each time, so language, shortcuts and recording are right (UI/TrayIcon.cs:39; W/M/L) seen: W/L
- [x] The menu has the scaling of the monitor it opens on (Helpers/TrayMenu.cs:31; W) seen: W
- [x] A click elsewhere closes the menu (Helpers/TrayMenu.cs:34; W) seen: W

### Opening Settings
- [x] Opening Settings again brings the open window forward, also when minimized (App/App.Lifecycle.cs:170; W/M/L) seen: W/M/L
- [~] When Settings can't open, a message says why (App/App.Lifecycle.cs:121; W/M/L)
- [x] Opening Settings also cleans up history in the background; otherwise at most every 10 minutes (App/App.Lifecycle.cs:377; W/M/L) seen: W

### Quit and sign out
- [x] Quit asks "Discard changes?" when an editor has unsaved changes (App/App.Shutdown.cs:22; W/M/L) seen: W/M/L
- [x] Quit while recording stops and saves the recording first (App/App.Shutdown.cs:30; W/M/L) seen: W/M/L
- [x] Quit a second time does not wait for the recording (App/App.Shutdown.cs:14; W/M/L) seen: L
- [x] Signing out or shutting down also waits for the recording, as long as Windows allows (App/App.Shutdown.cs:45; W) seen: W
- [x] Quitting stops downloads and installs of extra parts (App/App.Shutdown.cs:71; W/M/L) seen: W/L
- [x] A capture that is counting down is cancelled (App/App.Shutdown.cs:67; W/M/L) seen: W/L

### Shortcuts that work everywhere
- [x] 19 shortcuts: capture, text, color, scan, sticker, center, freeform, ruler, record, record GIF, fullscreen, active window, scroll, AI, last area, pin last, recent, toolbar, copy only (App/App.Hotkeys.cs:45; W/M/L) seen: W
- [x] Holding the keys down does it once (Services/HotkeyService.cs:98; W) seen: W
- [x] They start working at once after a change, without a restart (App/App.Lifecycle.cs:253; W/M/L) seen: W/L
- [x] Shortcuts Windows uses itself, like Win+Shift+S, can be taken over (Services/HotkeyService.cs:111; W) seen: W
- [x] Doing that does not open the Start menu (Services/HotkeyService.cs:106; W) seen: W
- [~] The keyboard is only watched while a Windows-key shortcut needs it or one is being chosen (Services/WindowsShortcutHook.cs:9; W)
- [x] Shortcuts that another app has are named in one "Hotkey conflict" message (App/App.Hotkeys.cs:72; W/M/L) seen: W/L
- [x] That message has a button that opens the shortcuts in Settings (App/App.Hotkeys.cs:76; W/M/L) seen: W/L
- [x] A saved single letter without Ctrl, Alt, Shift or Win is silently not used (Services/HotkeyService.cs:94; W/M/L) seen: W/M/L
- [x] Tab and Shift+Tab can never be a shortcut (Helpers/HotkeyFormatter.cs:137; W/M/L) seen: W/L
- [x] A capture shortcut during a capture changes the tool of the open capture screen (App/App.Hotkeys.cs:149; W/M/L) seen: W/M/L
- [x] The record shortcut stops a running recording (App/App.Hotkeys.cs:203; W/M/L) seen: W/L
- [x] The GIF shortcut stops a running recording of any kind (App/App.Hotkeys.cs:26; W/M/L) seen: W/L
- [x] Copy only: no file, no history and no upload (App/App.Hotkeys.cs:157; W/M/L) seen: W/M/L
- [x] AI shortcut: a normal capture that is then sent to the chosen AI site (App/App.Hotkeys.cs:221; W/M/L) seen: W/L
- [~] An error in one shortcut is logged and does not stop OddSnap (Services/HotkeyService.cs:319; W)
- [~] Names of keys: Ctrl, Alt, Shift, Win with plus signs, and "Not set" for none (Helpers/HotkeyFormatter.cs:62; W)

### Setup window
- [x] Four pages with dots: shortcuts, how it works, capture options, done (UI/SetupWizard.xaml.cs:42; W/M/L) seen: M/L
- [x] It stays on top, in the middle, and can't be resized (UI/SetupWizard.xaml:7; W/M/L) seen: W/L
- [x] It can be dragged by any empty place (UI/SetupWizard.xaml.cs:488; W/M/L) seen: W/L
- [x] Page 1 sets six shortcuts: screenshot, center, text, color, sticker, record (UI/SetupWizard.xaml.cs:21; W/M/L) seen: L
- [x] A shortcut in use asks "Replace it?" and is then taken from the other tool (UI/SetupWizard.xaml.cs:145; W/M/L) seen: W/L
- [x] A key without Ctrl, Alt, Shift or Win gives "Hotkey needs a modifier" (UI/SetupWizard.xaml.cs:128; W/M/L) seen: W/L
- [x] F1 to F24 alone asks first (UI/SetupWizard.xaml.cs:137; W/M/L) seen: W/L
- [x] Escape leaves the box as it was (UI/SetupWizard.xaml.cs:114; W/M/L) seen: W/L
- [x] Print Screen and Pause are read when let go (UI/SetupWizard.xaml.cs:204; W/M/L) seen: W
- [x] When saving fails, both shortcuts are put back and a message says so (UI/SetupWizard.xaml.cs:172; W/M/L) seen: W/L
- [x] Page 2 shows a moving demo with the shortcut that was just chosen (UI/SetupWizard.xaml.cs:297; W/M/L) seen: W/L
- [x] Page 3: Show crosshair guides (UI/SetupWizard.xaml:114; W/M/L) seen: M/L
- [x] Page 3: Show pixel magnifier near cursor (UI/SetupWizard.xaml:121; W/M/L) seen: M/L
- [x] Page 3: Mute sounds (UI/SetupWizard.xaml:128; W/M/L) seen: M/L
- [x] Page 3: Save screenshots to file (UI/SetupWizard.xaml:135; W/M/L) seen: M/L
- [x] Page 3: Image format PNG, JPG, BMP or WebP (UI/SetupWizard.xaml:145; W/M/L) seen: W/L
- [x] Page 3: Max image size original, 2160p, 1440p, 1080p, 720p or 480p (UI/SetupWizard.xaml:154; W/M/L) seen: W/L
- [x] Page 3: Save directory with Browse; saved at once, put back if that fails (UI/SetupWizard.xaml.cs:249; W/M/L) seen: W/L
- [x] Page 4: "You're all set!" with a button to open Settings (UI/SetupWizard.xaml:178; W/M/L) seen: M/L
- [x] Next, Back and Skip setup; the last page has "Get started" and no Skip (UI/SetupWizard.xaml.cs:316; W/M/L) seen: M/L
- [x] Each page is saved as it is changed; what cannot be saved goes back, with a message (0.11.4: when leaving the page) (UI/SetupWizard.xaml.cs:290; W/M/L) seen: W/L
- [x] Skipping or closing also saves the page and counts as finished (UI/SetupWizard.xaml.cs:437; W/M/L) seen: W/L
- [x] Shortcuts do not work until setup is closed (App/App.Startup.cs:130; W/M/L) seen: W/L

### How it works (demo)
- [x] Four steps: press the shortcut, draw, drag over what you want, paste (UI/Controls/CaptureTutorial.cs:20; W/M/L)
- [x] It plays by itself and marks the step below; a click on a step jumps there (UI/Controls/CaptureTutorial.cs:147; W/M/L) seen: W/L
- [x] With animations off each step is a still picture (UI/Controls/CaptureTutorial.cs:163; W/M/L) seen: W/L
- [x] It can be opened from Settings in a window of its own (UI/TutorialWindow.cs:11; W/M/L) seen: W/L

### What's new after an update
- [x] Shown once per version, in the bottom right corner, without taking the keyboard (UI/WhatsNewWindow.cs:31; W/M/L) seen: W/L
- [x] Not shown to someone who just did setup (UI/WhatsNewWindow.cs:108; W/M/L) seen: W/L
- [x] Waits for the next start when a full screen game is open (UI/WhatsNewWindow.cs:109; W/M/L) seen: L
- [x] The text comes from the release on GitHub, only the part under "What's new" (Services/ReleaseNotes.cs:35; W/M/L) seen: W/L
- [x] Without internet or notes nothing shows; without internet the next start tries again (App/App.Hotkeys.cs:113; W/M/L) seen: W/L
- [x] Gives up after 15 seconds (Services/ReleaseNotes.cs:23; W/M/L) seen: W/L
- [x] The notes are in English, left to right, in every language (UI/WhatsNewWindow.cs:91; W/M/L) seen: W/L
- [x] Link "Report bugs or request features" (UI/WhatsNewWindow.cs:69; W/M/L) seen: M/L
- [x] Buttons: Don't show again, Website, Close; Escape closes (UI/WhatsNewWindow.cs:74; W/M/L) seen: W/L
- [x] Turned off, that version counts as seen, so old news never comes back (UI/WhatsNewWindow.cs:111; W/M/L) seen: W/L
- [x] Long lists scroll above 260 high (UI/WhatsNewWindow.cs:67; W/M/L) seen: W/L

### Looking for updates
- [x] Looked for 3 seconds after start, when the setting is on (App/App.Startup.cs:156; W/M/L) seen: W/L
- [x] A new version shows "Update available" once per start; nothing is downloaded by itself (App/App.Lifecycle.cs:297; W/M/L) seen: W/L
- [x] It reads a small file of the newest GitHub release, not GitHub's API, which has an hourly limit (Services/UpdateService.cs:27; W/M/L) seen: W/L
- [x] A check gives up after 8 seconds (Services/UpdateService.cs:161; W/M/L) seen: W/L
- [x] The answer is kept 15 minutes; "Check now" always asks again (Services/UpdateService.cs:74; W/M/L) seen: W/L
- [~] There is an update list for each system and processor: win x64, x86, arm64; Mac and Linux x64, arm64 (Services/UpdateService.cs:54; W/M/L)
- [x] Own messages for: too many questions, no release, GitHub down, too slow, no internet (Services/UpdateService.cs:133; W/M/L) seen: W/L
- [x] A check by hand without news says "OddSnap is up to date" (UI/Settings/SettingsWindow.Updates.cs:114; W/M/L) seen: W/L

### Installing an update
- [x] Update downloads inside OddSnap, with a percentage and a bar (UI/Settings/SettingsWindow.Updates.cs:285; W/M/L) seen: W/L
- [x] Only what changed is downloaded when coming from the version before (.github/workflows/release.yml:96; W) seen: W
- [x] The download can be cancelled, and stops after 60 seconds without progress (UI/Settings/SettingsWindow.Updates.cs:274; W/M/L) seen: W/L
- [x] It asks about unsaved edits and saves a recording before closing (UI/Settings/SettingsWindow.Updates.cs:296; W/M/L) seen: W/L
- [x] OddSnap closes, updates and opens again by itself (UI/Settings/SettingsWindow.Updates.cs:304; W/M/L) seen: W/L
- [x] If it fails or stalls, the installer for this computer opens in the browser (UI/Settings/SettingsWindow.Updates.cs:320; W/M/L) seen: W/L
- [x] The portable copy updates itself too and keeps its data (Services/AppStoragePaths.cs:87; W) seen: W
- [~] The Rust version must read the same update files, or the installed C# app can't move to it (Services/UpdateService.cs:88; W/M/L)
- [~] Store copy: the Store updates it, OddSnap never does (UI/Settings/SettingsWindow.Updates.cs:83; W)
- [~] Store copy: no "Update available" message at start (App/App.Startup.cs:156; W)

### Installer
- [>] One file, installs for the user only into the local app data folder JasperDevs.OddSnap (scripts/windows/try.ps1:13; W)
- [>] --silent installs without questions (scripts/windows/try.ps1:66; W)
- [>] It installs .NET 10 and the Visual C++ parts when they are missing; a Rust version won't need .NET (.github/workflows/release.yml:137; W)
- [>] Made for x64, x86 and arm64 (.github/workflows/release.yml:54; W)
- [>] File names never change between versions, so links keep working (.github/workflows/release.yml:184; W)
- [>] Signed when the certificate is there; the time stamp keeps it valid later (.github/workflows/release.yml:154; W)
- [>] One entry in Windows' list of apps, never two (Services/UninstallService.Windows.cs:119; W)
- [>] Start menu shortcut when the setting is on, corrected at every start (App/App.Startup.cs:77; W)
- [>] Turning it off leaves the shortcut of another copy (Services/UninstallService.Windows.cs:73; W)
- [>] Each build is installed, started 5 times, used and updated on a real Windows before release (scripts/windows/try.ps1:70; W)

### Portable copy
- [x] A zip that keeps settings, history and pictures in its own folder (Services/AppStoragePaths.cs:102; W) seen: W
- [x] Data is in the outer folder, so updates don't delete it (Services/AppStoragePaths.cs:89; W) seen: W
- [x] Data that older versions kept in the update folder is moved out once (Services/AppStoragePaths.cs:115; W) seen: W
- [x] It keeps using the usual data folder if older OddSnap or Yoink settings are there (Services/AppStoragePaths.cs:84; W) seen: W
- [x] It is not in Windows' list of apps (Services/UninstallService.Windows.cs:111; W) seen: W
- [x] Start with Windows and Start menu are off by default (Models/AppSettings.cs:240; W) seen: W
- [x] History is in OddSnap\History, captures in Screenshots next to it (Services/AppStoragePaths.cs:34; W) seen: W
- [x] Any copy that is not installed counts as portable (Services/AppStoragePaths.cs:101; W/M/L) seen: W

### Where files are
- [x] Settings, logs and extra parts: OddSnap in the user's app data (Services/AppStoragePaths.cs:17; W/M/L) seen: L
- [x] Captures: OddSnap in Pictures; history: OddSnap History in Pictures (Services/AppStoragePaths.cs:34; W/M/L) seen: W/L
- [~] Store copy: settings in the folder of the package, gone when it is removed (Services/PackagedApp.cs:40; W)

### Microsoft Store copy
- [~] Known by its folder, not only by what Windows says about the program that started it (Services/PackagedApp.cs:27; W)
- [~] Has no updater and no code that deletes its folder (OddSnap.csproj:31; W)
- [>] Has every part inside it: the Store does not want code that is downloaded later (scripts/msix/Build-Msix.ps1:62; W)
- [>] "OddSnap.exe fullscreen" works from any folder (scripts/msix/AppxManifest.xml:42; W)
- [>] Listed under "Open with" for png, jpg, jpeg, bmp, webp and gif (scripts/msix/AppxManifest.xml:48; W)
- [>] Asks Windows for microphone and camera (scripts/msix/AppxManifest.xml:69; W)
- [>] Records a window without the yellow border of Windows (scripts/msix/AppxManifest.xml:67; W)
- [>] The Store shows all languages (scripts/msix/Build-Msix.ps1:81; W)
- [>] Its version is one higher in front: 0.10.22 is 1.10.22.0 (scripts/msix/Build-Msix.ps1:36; W)
- [>] Uninstall opens Windows' list of apps (App/App.Lifecycle.cs:259; W)

### Uninstall
- [x] Asks first; the button says Uninstall (App/App.Lifecycle.cs:267; W/M/L) seen: L
- [x] Removes the startup entry (App/App.Lifecycle.cs:277; W/M/L) seen: W/L
- [x] Removes the entry in the list of apps (App/App.Lifecycle.cs:278; W) seen: W
- [x] Removes the Start or app menu entry (App/App.Lifecycle.cs:279; W/L) seen: W/L
- [x] Removes settings, logs, sticker models and translation parts (Services/UninstallService.cs:58; W/M/L) seen: W/L
- [x] Stops translation programs that still run from its folders (Services/UninstallService.cs:76; W/M/L) seen: W/L
- [x] Captures and history in Pictures stay (Services/UninstallService.cs:40; W/M/L) seen: W/L
- [x] History that an old version kept with the settings is first copied to Pictures (Services/UninstallService.cs:48; W/M/L) seen: W/L
- [x] The installed copy is then removed by its installer (Services/UninstallService.Windows.cs:260; W) seen: W
- [>] Any other copy: its folder is only deleted if it is Programs\OddSnap in local app data (Services/UninstallService.Windows.cs:354; W)
- [x] Uninstall from Windows' list keeps settings and only removes startup and menu entries (App.xaml.cs:23; W) seen: W

### Logs
- [x] One text file a day, in the logs folder next to the settings (Services/AppDiagnostics.cs:30; W/M/L) seen: L
- [x] On by default; off writes nothing and makes no folder (Services/AppDiagnostics.cs:28; W/M/L) seen: W/M/L
- [x] Keeps 30 files (Services/AppDiagnostics.cs:24; W/M/L) seen: W/L
- [x] Over 5 MB, only the last 5000 lines are kept (Services/AppDiagnostics.cs:84; W/M/L) seen: W/L
- [x] Keys, tokens and passwords are replaced by [redacted] (Services/AppDiagnostics.cs:41; W/M/L) seen: W/L
- [x] The start time and slow steps are written in ms; the release test waits for "perf.startup" (Services/PerformanceTrace.cs:26; W/M/L) seen: L
- [~] Unexpected errors are written down (App/App.Startup.cs:209; W/M/L)

### Questions OddSnap asks
- [x] In OddSnap's own look, the main button has the keyboard (UI/ThemedConfirmDialog.cs:170; W/M/L) seen: W
- [x] Escape means no (UI/ThemedConfirmDialog.cs:44; W/M/L) seen: W/L
- [x] The button is red when something gets lost (UI/ThemedConfirmDialog.cs:71; W/M/L) seen: W/L
- [x] Without a window behind it, it stays on top in the middle of the screen (UI/ThemedConfirmDialog.cs:104; W/M/L) seen: W

### Release files
- [>] winget package JasperDevs.OddSnap for x64, x86 and arm64 (scripts/winget/New-WingetManifests.ps1:92; W)
- [>] winget can install silently, for the user only (scripts/winget/New-WingetManifests.ps1:98; W)
- [~] The release page starts with download buttons, then "What's new", which the app reads (scripts/github-release/New-ReleaseBody.ps1:29; W/M/L)
- [-] Files on the release page have names people understand (scripts/github-release/Set-ReleaseLabels.ps1:13; W/M/L)
- [>] A release needs all tests to pass (.github/workflows/release.yml:49; W/M/L)
- [-] The Store gets the same version after the release (.github/workflows/release.yml:390; W)

## 2. Capture and the bar

### Starting a capture
- [x] Only one capture runs at a time (App/App.Capture.cs:17; W/M/L) seen: W/L
- [-] Asks for permission to see the screen first; no capture if it is refused (OddSnap.Desktop/App/App.Desktop.cs:29; M/L)
- [-] Mac: the first time the system asks; later it opens the Screen Recording page of System Settings (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:71; M)
- [-] GNOME on Wayland: a window explains "GNOME asks once whether OddSnap may take pictures of the screen." before GNOME asks (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:122; L)
- [-] If Linux refuses the picture, an error says to allow it in the system settings (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:161; L)
- [x] Remembers the name of the program in front, for file names (App/App.Capture.cs:44; W/M/L) seen: W
- [x] Main shortcut is Alt+Shift+S by default (Models/AppSettings.cs:189; W/M/L)
- [x] Text shortcut is Alt+Shift+T by default (Models/AppSettings.cs:192; W/M/L)
- [x] Color shortcut is Alt+Shift+C by default (Models/AppSettings.cs:204; W/M/L)
- [x] Record shortcut is Alt+Shift+R by default (Models/AppSettings.cs:226; W/M/L) seen: L
- [x] Fullscreen, active window, center, scan, sticker and scrolling have no shortcut by default (Models/AppSettings.cs:208; W/M/L) seen: W
- [x] Main shortcut opens the default capture mode, Rectangle unless changed (App/App.Hotkeys.cs:147; W/M/L) seen: L
- [x] The shortcut of another tool, pressed while the capture screen is open, switches to that tool (App/App.Hotkeys.cs:170; W/M/L) seen: W/M/L
- [x] "Copy without saving" shortcut only copies: no file, history or upload (App/App.Hotkeys.cs:158; W/M/L) seen: W
- [x] AI shortcut takes the usual screenshot and sends it on to the AI (App/App.Hotkeys.cs:221; W/M/L) seen: W/L
- [x] A shortcut that another app uses gives a "Hotkey conflict" message with a button to the shortcut settings (App/App.Hotkeys.cs:72; W/M/L) seen: W
- [-] The settings window hides before a capture (App/App.Hotkeys.cs:153; W/M/L) **Not taken over:** in C# this hides nothing either while the windows of OddSnap may be in captures, which is how it starts; both ways of that setting are used in the tests
- [x] Escape pressed before the shortcut does not cancel the new capture (App/App.Capture.cs:579; W/M/L) seen: W/L
- [x] Escape pressed while the capture screen is opening cancels it, and nothing shows (Capture/RegionOverlayForm.Lifecycle.cs:48; W/M/L) seen: L
- [-] Mac and Linux only notice that early Escape while it is still held down (OddSnap.Desktop/Capture/CaptureWindows.cs:180; M/L)
- [~] If the capture screen can't start, an error says so and the next capture can start (App/App.Capture.cs:863; W/M/L)
- [x] The last used mode (Rectangle, Center or Freeform) is remembered (App/App.Capture.cs:843; W/M/L) seen: W/L

### Delay
- [x] Delay is off by default; only 3, 5 or 10 seconds are allowed, anything else means none (Services/SettingsService.cs:631; W/M/L) seen: W/L
- [x] Counts down once a second with "Capturing in N..." (App/App.Hotkeys.cs:265; W/M/L) seen: W/M/L
- [x] The countdown message closes just before the picture (App/App.Hotkeys.cs:288; W/M/L) seen: W/L
- [x] Delay works for the capture screen (App/App.Capture.cs:554; W/M/L) seen: W/M/L
- [x] Delay works for the fullscreen shortcut (App/App.Hotkeys.cs:235; W/M/L) seen: W/M/L
- [x] Delay works for the active window shortcut (App/App.Hotkeys.cs:242; W/M/L) seen: W/L
- [x] Delay works for the last region shortcut (App/App.Hotkeys.cs:249; W/M/L) seen: W/L
- [x] Scrolling capture ignores the delay (App/App.Hotkeys.cs:214; W/M/L) seen: W/L
- [x] Active window chosen on the bar waits the delay again (App/App.Capture.cs:917; W/M/L) seen: W/L
- [x] Fullscreen chosen on the bar does not wait again (App/App.Capture.cs:914; W/M/L) seen: W/L
- [~] A failed delayed capture gives an error message (App/App.Hotkeys.cs:322; W/M/L)

### Frozen screen
- [x] The screen is frozen before the capture screen shows, so open menus stay in the picture (App/App.Capture.cs:585; W/M/L) seen: W/L
- [x] Covers all monitors by default (Models/AppSettings.cs:262; W/M/L) seen: L
- [x] With that setting off, only the monitor with the pointer is covered (App/App.Capture.cs:587; W/M/L) seen: W/M/L
- [-] Mac always covers only the monitor with the pointer (OddSnap.Desktop/Capture/ScreenCapture.cs:13; M)
- [~] If the pointer's monitor can't be found, the main one is used (Capture/ScreenCapture.cs:109; W)
- [x] The capture screen is never black or white first: it appears together with its picture (Capture/RegionOverlayForm.Lifecycle.cs:30; W/M/L) seen: L
- [x] It is above everything and covers the taskbar (Capture/RegionOverlayForm.cs:483; W/M/L) seen: M/L
- [x] It is not in the taskbar (Capture/RegionOverlayForm.cs:482; W/M/L) seen: W/L
- [x] It is not in Alt+Tab (Capture/RegionOverlayForm.Lifecycle.cs:737; W/M/L) seen: W/L
- [-] Mac: it also shows above the menu bar and full-screen apps (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:173; M)
- [x] Linux: it covers the panels, on several monitors too (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:622; L) seen: L
- [x] It stays above a game that puts itself on top, checked every 100 ms (Capture/RegionOverlayForm.Lifecycle.cs:79; W) seen: W
- [x] It takes the keyboard back when another window grabs it (Capture/RegionOverlayForm.Lifecycle.cs:230; W/M/L) seen: W
- [x] Pointer is a cross (Capture/RegionOverlayForm.cs:491; W/M/L) seen: W
- [~] An unexpected error in the capture screen shows "Something went wrong" (Capture/CaptureOverlayThread.cs:181; W)

### Monitors and mixed scaling
- [x] Everything counts in real pixels, whatever scaling each monitor has (Native/PerMonitorDpiScope.cs:16; W) seen: W
- [~] Real pixels also when Windows compatibility settings turn scaling awareness off (Native/PerMonitorDpiScope.cs:8; W)
- [x] The capture screen keeps its size when it lies on monitors with different scaling (Capture/ScreenPixelForm.cs:31; W/M/L) seen: W/M
- [x] The bar is as large as the monitor it is on wants (Capture/RegionOverlayForm.cs:527; W/M/L) seen: M/L
- [x] Size of the capture bar can be set from 80% to 140%, 100% by default (Models/AppSettings.cs:142; W/M/L) seen: W/L
- [-] Mac: pictures use the sharpest scale of all monitors (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:25; M)
- [-] Mac: an area over several monitors is put together from each one (OddSnap.Desktop/Platform/Mac/MacScreen.cs:36; M)
- [-] Linux on Wayland: the desktop's picture is resized if its size differs from the desktop's size (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:170; L)
- [x] Turned (rotated) monitors come out upright (Capture/HdrToneMapper.cs:30; W) seen: W
- [x] Monitors plugged in, removed or changed between captures still work (Capture/DxgiScreenCapture.cs:166; W) seen: W
- [x] Dragging to the last pixel of a monitor includes that last row and column (Capture/ScreenEdges.cs:13; W/M/L) seen: W/M/L
- [x] Shift squares and Center select do not get that extra pixel (Capture/RegionOverlayForm.Input.Tools.cs:461; W/M/L) seen: W

### Reading the screen
- [~] Quick plain copy of the screen for the capture screen, so it opens at once (Capture/ScreenCapture.cs:40; W)
- [~] Fullscreen and region pictures ask the graphics card first (Capture/ScreenCapture.cs:68; W)
- [~] Falls back to the plain copy if the graphics card fails (Capture/ScreenCapture.cs:83; W)
- [~] Falls back if the graphics card has no new picture (Capture/ScreenCapture.cs:79; W)
- [~] Falls back if the picture is black: 90% of about 12×12 samples nearly black (Capture/ScreenCapture.cs:262; W)
- [~] A fullscreen game that is missing or black is read from the graphics card instead (Capture/ScreenCapture.cs:223; W)
- [~] If that also comes out black, the first picture is kept (Capture/ScreenCapture.cs:235; W)
- [x] Pictures never have see-through dots (Capture/GdiScreenReader.cs:86; W) seen: W
- [-] Mac pictures never have see-through dots (OddSnap.Desktop/Platform/Mac/MacScreen.cs:186; M)
- [-] Mac before version 14 uses the older way to read the screen (OddSnap.Desktop/Platform/Mac/MacScreen.cs:73; M)
- [-] Mac waits at most 5 seconds for the system's picture (OddSnap.Desktop/Platform/Mac/MacScreen.cs:14; M)
- [-] KDE on Wayland gives pictures directly, without asking (OddSnap.Desktop/Platform/Linux/KdePictures.cs:37; L)
- [-] KDE falls back to the desktop's own request (portal) when it refuses (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:158; L)
- [-] Wayland's temporary picture file is deleted after use (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:177; L)
- [-] Linux X with 10 bits per color works (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:235; L)
- [-] Linux X screens without 32 bits per pixel give an error (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:229; L)
- [x] Parts of an area beyond the desktop are cut off (Capture/ScreenCapture.cs:248; W) seen: W

### HDR
- [~] HDR monitors come out in normal colors, not washed out (Capture/ScreenCapture.cs:191; W)
- [~] White stays white on HDR (Capture/HdrToneMapper.cs:34; W)
- [~] Things brighter than white keep their hue (Capture/HdrToneMapper.cs:36; W)
- [~] Follows the Windows "SDR content brightness" slider (Capture/DesktopMonitors.cs:18; W)
- [~] If that brightness can't be read, 2.5 times normal white is assumed (Capture/DesktopMonitors.cs:15; W)
- [~] Notices HDR being turned on or off while the app runs (Capture/DesktopMonitors.cs:51; W)
- [~] With mixed monitors only the HDR ones are converted (Capture/DxgiScreenCapture.Hdr.cs:17; W)
- [~] If converting fails, the plain colors are kept (Capture/DxgiScreenCapture.Hdr.cs:31; W)
- [~] Tries two ways to read an HDR monitor, one after the other (Capture/DxgiScreenCapture.Hdr.cs:54; W)
- [~] A setting turns the HDR conversion off; off by default (Models/AppSettings.cs:260; W)
- [-] That setting is hidden on Mac and Linux (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:168; M/L)

### Pointer in the picture
- [x] Pointer is left out by default (Models/AppSettings.cs:258; W/M/L) seen: W/M/L
- [x] With the setting on, it is part of the frozen screen (App/App.Capture.cs:584; W/M/L) seen: W/M/L
- [x] With the setting on, it is drawn in fullscreen pictures (App/App.Capture.cs:445; W/M/L) seen: W/M/L
- [x] With the setting on, it is drawn in active window pictures (App/App.Capture.cs:498; W/M/L) seen: W
- [x] With the setting on, it is drawn in last region pictures (App/App.Capture.cs:534; W/M/L) seen: W
- [x] With the setting on, it is drawn in scrolling pictures (Capture/ScrollingCaptureForm.Capture.cs:43; W/M/L) seen: L
- [x] A hidden pointer is not drawn (Native/ScreenPointer.cs:42; W) seen: W
- [x] It is only drawn when it is on the area (Native/ScreenPointer.cs:46; W) seen: W
- [x] An enlarged Windows pointer is drawn at its real size, 32 to 256 (Native/ScreenPointer.cs:102; W) seen: W
- [~] The enlarged pointer is sharp, not stretched (Native/ScreenPointer.cs:75; W)
- [x] An app's own pointer is drawn as it is (Native/ScreenPointer.cs:91; W) seen: W
- [~] It stays on top of converted HDR parts (Capture/ScreenCapture.cs:195; W)
- [-] Mac: drawn sharp at its real size (OddSnap.Desktop/Platform/Mac/MacScreen.cs:199; M)
- [-] Linux X: drawn from the system's own pointer picture (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:79; L)
- [-] Wayland on KDE: the setting decides whether the pointer is in the picture (OddSnap.Desktop/Platform/Linux/KdePictures.cs:104; L)
- [-] Wayland on other desktops: OddSnap can't add the pointer (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:75; L)

### OddSnap's own windows
- [x] The capture screen is left out of other captures (Capture/RegionOverlayForm.Lifecycle.cs:72; W/M/L) seen: W
- [x] The bar is left out of captures (Capture/ToolbarForm.cs:51; W/M/L) seen: W
- [x] Settings and other windows are in screenshots by default (Models/AppSettings.cs:259; W/M/L) seen: L
- [x] With that setting off, they are left out (UI/OddSnapUiCaptureVisibility.cs:62; W/M/L) seen: W/L
- [-] Where Windows can't leave a window out, it is hidden about 16 ms and comes back on top (Capture/CaptureWindowExclusion.cs:186; W) **Not taken over:** desktop/src/windows/surface.rs:486 comment: "Windows leaves them out by itself."
- [-] Where Linux can't leave a window out, it is invisible for 50 ms (OddSnap.Desktop/Capture/CaptureWindows.cs:98; L)
- [-] Only windows that touch the area are hidden (OddSnap.Desktop/Capture/CaptureWindows.cs:93; W/M/L) **Not taken over:** desktop/src/windows/surface.rs:486 comment: "Windows leaves them out by itself."

### Selecting an area
- [x] Dragging selects a rectangle in any direction (Capture/RegionOverlayForm.Input.Tools.cs:465; W/M/L) seen: W/M/L
- [x] It counts as dragging once it is wider or taller than 3 px (Capture/RegionOverlayForm.Input.Tools.cs:472; W/M/L) seen: W/M/L
- [x] Smaller than 3×3 px after dragging does nothing and stays open (Capture/RegionOverlayForm.Input.Tools.cs:700; W/M/L) seen: W/M/L
- [x] The area is captured when the button goes up (Capture/RegionOverlayForm.Input.Tools.cs:698; W/M/L) seen: W/L
- [x] Holding Shift makes a square, in Rectangle only (Capture/RegionOverlayForm.Input.Tools.cs:463; W/M/L) seen: W/M/L
- [x] Everything outside the area gets dark (110 of 255) (Capture/SelectionFrameRenderer.cs:11; W/M/L) seen: W/L
- [x] Nothing is dark before something is outlined or selected (Capture/RegionOverlayForm.Paint.cs:87; W/M/L) seen: W/L
- [x] Nothing gets dark in the color picker (Capture/RegionOverlayForm.Paint.cs:82; W/M/L) seen: W
- [x] A plain click takes the outlined window (Capture/RegionOverlayForm.Input.Tools.cs:680; W/M/L) seen: W/M/L
- [x] A plain click with nothing outlined takes the whole capture screen (Capture/RegionOverlayForm.Input.Tools.cs:683; W/M/L) seen: W/M/L
- [x] Pressing on a window and letting go outside it takes the whole screen (Capture/WindowDetector.cs:54; W) seen: W
- [x] The window stays lit while the button is down (Capture/RegionOverlayForm.Paint.cs:87; W/M/L) seen: W/L
- [x] Right click cancels, when the button goes up (Capture/RegionOverlayForm.Input.cs:41; W/M/L) seen: W/M/L
- [x] The program below never gets that right click (Capture/RegionOverlayForm.Input.cs:41; W/M/L) seen: W/M/L
- [x] Escape cancels, also with a menu open (Capture/RegionOverlayForm.Input.Keyboard.cs:12; W/M/L) seen: W/M/L
- [x] Escape works even when another program has the keyboard (Capture/RegionOverlayForm.Lifecycle.cs:78; W/M/L) seen: W/M
- [x] The program below never gets that Escape (Capture/CaptureEscapeKeyHook.cs:71; W) seen: W
- [x] Drawings made before selecting are part of the picture (Capture/RegionOverlayForm.Tools.cs:55; W/M/L) seen: W/M/L
- [x] A captured area is remembered as the last region (App/App.Capture.cs:644; W/M/L) seen: W/M/L
- [x] If that can't be saved, the capture still goes on (App/App.Capture.cs:649; W/M/L) seen: W

### Center select
- [x] The area grows both ways from the point where the drag starts (Capture/RegionOverlayForm.Input.Helpers.cs:52; W/M/L) seen: W/M/L
- [x] Shape can be fixed: Free (default), 1:1, 16:9, 4:3, 3:2 or 9:16 (Capture/RegionOverlayForm.Input.Helpers.cs:80; W/M/L) seen: W/M/L
- [x] Shift makes it square (Capture/RegionOverlayForm.Input.Helpers.cs:57; W/M/L) seen: W/L
- [x] It stays inside the screen and keeps its shape (Capture/RegionOverlayForm.Input.Helpers.cs:71; W/M/L) seen: W/L
- [x] A plain click does nothing and stays open (Capture/RegionOverlayForm.Input.Tools.cs:673; W/M/L) seen: W/M/L
- [x] No window is outlined (Capture/RegionOverlayForm.Input.Tools.cs:247; W/M/L) seen: W/L

### Freeform
- [x] Draws a free outline; a point is added every 3 px (Capture/RegionOverlayForm.Input.Tools.cs:62; W/M/L) seen: W/M/L
- [x] The outline closes by itself when the button goes up (Capture/RegionOverlayForm.Tools.cs:11; W/M/L) seen: W/M/L
- [x] What is outside the outline is see-through in the picture (Capture/RegionOverlayForm.Tools.cs:25; W/M/L) seen: W/M/L
- [x] It gets dark around it from 4 points and 14×14 px (Capture/RegionOverlayForm.Paint.cs:243; W/M/L) seen: W/L
- [x] Less than 3 px wide or tall does nothing (Capture/RegionOverlayForm.Tools.cs:17; W/M/L) seen: W/L
- [x] A plain click takes the whole capture screen (Capture/RegionOverlayForm.Input.Tools.cs:705; W/M/L) seen: W/L
- [x] A freeform capture is not remembered as the last region (App/App.Capture.cs:656; W/M/L) seen: W/L
- [x] "Adjust before capture" does not apply to it (Capture/RegionOverlayForm.Input.Tools.cs:707; W/M/L) seen: W/L

### Finding windows
- [x] On by default; the setting turns it off (Models/AppSettings.cs:245; W/M/L) seen: W/M/L
- [x] The window under the pointer is lit from the start, before the mouse moves (Capture/RegionOverlayForm.Lifecycle.cs:34; W/M/L) seen: M/L
- [x] The top window under the pointer is outlined (Capture/WindowDetector.cs:145; W) seen: W
- [x] The top window under the pointer is outlined on Mac and Linux (OddSnap.Desktop/Capture/WindowDetector.cs:58; M/L) seen: L
- [x] Desktop, taskbar, tooltips and menus are not outlined (Capture/WindowDetector.cs:28; W) seen: W
- [x] Disabled windows are not outlined (Capture/WindowDetector.cs:309; W) seen: W
- [x] Windows that let clicks through are not outlined (Capture/WindowDetector.cs:312; W) seen: W
- [x] Small tool windows without a taskbar button are not outlined (Capture/WindowDetector.cs:318; W) seen: W
- [x] Windows without a title or taskbar button are not outlined (Capture/WindowDetector.cs:324; W) seen: W
- [x] The invisible Windows border is left out of the outline (Capture/WindowDetector.cs:355; W) seen: W
- [~] If that border is 12 px or more, the full window is used (Capture/WindowDetector.cs:372; W)
- [-] Mac: the menu bar and the Dock are not outlined (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:109; M)
- [x] Linux: minimized windows and those on other desktops are not outlined (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:438; L) seen: L
- [x] Linux: the title bar counts as part of the window, its shadow does not (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:443; L) seen: L
- [-] Wayland: only windows that run through X can be outlined (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:430; L)
- [x] Windows of 2 px or less are skipped (OddSnap.Desktop/Capture/WindowDetector.cs:24; M/L) seen: L
- [x] OddSnap's bar and magnifier are never outlined (Capture/RegionOverlayForm.Lifecycle.cs:129; W/M/L) seen: W/L
- [x] The outline stays as it is while the pointer is over the bar (Capture/RegionOverlayForm.Input.Tools.cs:255; W/M/L) seen: W/L
- [~] The outline goes away when the pointer leaves the capture screen (Capture/RegionOverlayForm.Input.Tools.cs:732; W/M/L)

### Parts of a window
- [x] Wheel away from you steps into the part under the pointer (Capture/RegionOverlayForm.Parts.cs:40; W/M/L) seen: W/L
- [x] Wheel toward you steps back out (Capture/RegionOverlayForm.Parts.cs:40; W/M/L) seen: W/L
- [x] Works in Rectangle, Text, Scan and Sticker only (Capture/RegionOverlayForm.Parts.cs:36; W/M/L) seen: W/L
- [x] It goes no further in than there are parts (Capture/RegionOverlayForm.Parts.cs:43; W/M/L) seen: W/L
- [x] It stays stepped in when the pointer moves to another part (Capture/RegionOverlayForm.Parts.cs:24; W/M/L) seen: W/L
- [~] Parts are read in the background, so nothing freezes (Capture/RegionOverlayForm.Parts.cs:57; W/M/L)
- [x] Parts smaller than 16 px are left out (Capture/WindowParts.cs:13; W/M/L) seen: W/L
- [x] Parts within 4 px of the bigger one are left out (Capture/WindowParts.cs:16; W/M/L) seen: W/L
- [x] Parts are cut to the window (Capture/WindowParts.cs:28; W/M/L) seen: W/L
- [~] Windows waits at most 600 ms for the parts (Capture/WindowParts.Windows.cs:11; W)
- [~] Programs run as administrator give no parts (Capture/WindowParts.Windows.cs:30; W)
- [-] Mac needs the Accessibility permission, else there are no parts (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:240; M)
- [-] Linux waits at most 0.4 s for the parts (OddSnap.Desktop/Platform/Linux/Portal.cs:513; L)
- [-] Wayland has no parts (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:694; L)

### Rounded corners of windows
- [x] A clicked window gets see-through corners in its picture (App/App.Capture.cs:635; W/M/L) seen: W
- [x] An active window capture gets them too (App/App.Capture.cs:500; W/M/L) seen: W
- [x] Only for PNG and WebP, not JPEG and BMP (App/App.Capture.cs:517; W/M/L) seen: W
- [x] Only when the whole window is on the screen (active window) (App/App.Capture.cs:500; W/M/L) seen: W
- [x] Maximized windows keep square corners (Capture/WindowShape.cs:82; W/M/L) seen: W
- [x] Windows under 56 px keep square corners (Capture/WindowShape.cs:29; W/M/L) seen: W
- [x] Corners up to 28 px are handled (Capture/WindowShape.cs:17; W/M/L) seen: W
- [x] Edges show the window's own color, not what was behind it (Capture/WindowShape.cs:96; W/M/L) seen: W
- [~] Waits at most 400 ms for the shape (Capture/WindowShape.cs:14; W/M/L)
- [x] If the shape can't be read or its size differs, corners stay square (Capture/WindowShape.cs:32; W/M/L) seen: W/L
- [-] Wayland gives no window shape, so corners stay square (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:183; L)

### Size readout
- [x] Shows "width × height" next to the pointer while selecting (Capture/SelectionSizeReadout.cs:48; W/M/L) seen: W/L
- [x] A second line shows the place as "X n  Y n" (Capture/RegionOverlayForm.State.cs:99; W/M/L) seen: W/L
- [x] Shown from more than 2×2 px (Capture/SelectionSizeReadout.cs:25; W/M/L) seen: W/M/L
- [x] It sits 12 px from the pointer, outside the area (Capture/CursorLabelPlacement.cs:9; W/M/L) seen: W
- [x] It changes side with the direction of the drag (Capture/CursorLabelPlacement.cs:22; W/M/L) seen: W/M/L
- [x] At the screen edge it slides along and never covers the pointer (Capture/CursorLabelPlacement.cs:31; W/M/L) seen: W/M/L

### Magnifier
- [x] On by default (Models/AppSettings.cs:261; W/M/L)
- [x] Shows 11×11 pixels (Capture/CaptureMagnifierHelper.cs:15; W/M/L) seen: W/M/L
- [x] The lens is 112 px wide, times the scaling (Capture/PickerMagnifierForm.cs:12; W/M/L) seen: W/L
- [x] A small cross in the accent color marks the middle (Capture/PickerMagnifierForm.cs:63; W/M/L) seen: L
- [x] Beyond the edge of the screen it shows black (Capture/CaptureMagnifierHelper.cs:124; W/M/L) seen: W/M/L
- [x] Shown only in tools that need exact places (Models/ToolDef.cs:114; W/M/L) seen: W/M/L
- [x] Hidden over the bar and its menus (Capture/RegionOverlayForm.State.cs:254; W/M/L) seen: W/M/L
- [x] It goes behind the size readout, so they never overlap (Capture/RegionOverlayForm.ColorPicker.cs:209; W/M/L) seen: W/L
- [x] With Shift on a line, it shows where the line ends, not the pointer (Capture/RegionOverlayForm.ColorPicker.cs:241; W/M/L) seen: W/M/L
- [x] It closes when the area is chosen (Capture/RegionOverlayForm.Input.Tools.cs:656; W/M/L) seen: W/L

### Crosshair
- [x] Off by default (Models/AppSettings.cs:256; W/M/L)
- [x] 1 px lines in the accent color across the whole capture screen (Capture/RegionOverlayForm.Paint.cs:272; W/M/L) seen: W/L
- [x] A 5 px gap stays free around the pointer (Capture/RegionOverlayForm.Paint.cs:278; W/M/L) seen: W/M/L
- [x] Not in the color picker (Capture/RegionOverlayForm.Lifecycle.cs:599; W/M/L) seen: W/M/L
- [x] Not over the bar (Capture/RegionOverlayForm.Lifecycle.cs:601; W/M/L) seen: W/L
- [x] Stays while dragging an area (Capture/RegionOverlayForm.Input.Tools.cs:383; W/M/L) seen: W/M/L

### Adjust before capture
- [x] Off by default for screenshots (Models/AppSettings.cs:356; W/M/L)
- [x] Off: the area is captured at once (Capture/RegionOverlayForm.Adjust.cs:20; W/M/L) seen: W/L
- [x] On: the chosen area stays and can be changed first (Capture/RegionOverlayForm.Adjust.cs:30; W/M/L) seen: W/M/L
- [x] Works for Rectangle and Center, a clicked window or the whole screen too (Capture/RegionOverlayForm.Input.Tools.cs:689; W/M/L) seen: W/L
- [x] Text, Scan and Sticker skip it (Capture/RegionOverlayForm.Input.Tools.cs:695; W/M/L) seen: W/L
- [x] Edges and corners resize it (Capture/AreaResizer.cs:37; W/M/L) seen: W/M/L
- [x] Dragging inside moves it (Capture/AreaResizer.cs:78; W/M/L) seen: W/M/L
- [x] Handles are at the corners, and in the middle of sides that are long enough (Capture/AreaResizer.cs:119; W/M/L) seen: W
- [x] Handles can be grabbed within 11 px of the edge (Capture/AreaResizer.cs:39; W/M/L) seen: W/L
- [x] The pointer shows what a drag will do (Capture/AreaResizer.cs:109; W/M/L) seen: W/L
- [x] It can't get smaller than 16 px, unless it already was (Capture/AreaResizer.cs:13; W/M/L) seen: W/L
- [x] It stays inside the capture screen (Capture/AreaResizer.cs:80; W/M/L) seen: W/L
- [x] Arrow keys move it by 1 px (Capture/RegionOverlayForm.Adjust.cs:108; W/M/L) seen: W/M/L
- [x] Shift+arrows resize it by 1 px at the bottom right (Capture/AreaResizer.cs:71; W/M/L) seen: W/M/L
- [x] Enter captures (Capture/RegionOverlayForm.Adjust.cs:104; W/M/L) seen: W/M/L
- [x] Double click inside captures (Capture/RegionOverlayForm.Input.Tools.cs:14; W/M/L) seen: W/M/L
- [x] Escape cancels (Capture/RegionOverlayForm.Input.Keyboard.cs:29; W/M/L) seen: W/M/L
- [x] Pressing outside starts a new area (Capture/RegionOverlayForm.Adjust.cs:70; W/M/L) seen: W/M/L
- [x] Other keys do nothing (Capture/RegionOverlayForm.Adjust.cs:115; W/M/L) seen: W/L
- [x] A small bar shows the size, Capture and Cancel (Capture/RegionOverlayForm.Adjust.cs:33; W/M/L) seen: W/M/L
- [x] The size on the bar updates while dragging (Capture/RegionOverlayForm.Adjust.cs:126; W/M/L) seen: W/L
- [x] The bar moves beside the area when the drag ends (Capture/RegionOverlayForm.Adjust.cs:95; W/M/L) seen: W/L

### Keys during capture
- [x] Drawing tools have keys 1-9, 0, -, =, [, ] and \ by default (Models/AppSettings.cs:391; W/M/L) seen: W/L
- [x] Order of those keys: select, arrow, curved arrow, text, highlight, blur, step, draw, line, ruler, magnifier, rectangle, circle, emoji, eraser (Models/AppSettings.cs:404; W/M/L) seen: W/L
- [x] Drawing tools also have letters, such as A for arrow and T for text (Models/ToolDef.cs:15; W/M/L) seen: W/M/L
- [x] Letters work only for drawing tools, not for capture tools (Capture/RegionOverlayForm.Input.Keyboard.cs:94; W/M/L) seen: W/L
- [x] A key the user set wins over a letter (Capture/RegionOverlayForm.Input.Keyboard.cs:104; W/M/L) seen: W/L
- [x] Keys can have Ctrl, Alt or Shift (Capture/RegionOverlayForm.Input.Keyboard.cs:98; W/M/L) seen: W/L
- [x] A tool that is turned off has no key (Models/AppSettings.cs:433; W/M/L) seen: W/L
- [x] Tool keys work with the More menu open and close it (Capture/RegionOverlayForm.Input.Keyboard.cs:17; W/M/L) seen: W/M/L
- [x] Tool keys do nothing while typing text (Capture/RegionOverlayForm.Input.Keyboard.cs:72; W/M/L) seen: W/M/L
- [x] Ctrl+Z undoes a drawing (Capture/RegionOverlayForm.Input.Keyboard.cs:49; W/M/L) seen: W/M/L
- [x] Ctrl+Y or Ctrl+Shift+Z redoes it (Capture/RegionOverlayForm.Input.Keyboard.cs:55; W/M/L) seen: W/M/L
- [x] Enter in a drawing tool goes back to Rectangle (Capture/RegionOverlayForm.Input.Keyboard.cs:84; W/M/L) seen: W/M/L
- [x] Changing tool ends the current drag (Capture/RegionOverlayForm.Input.Helpers.cs:193; W/M/L) seen: W/L
- [x] Text being typed is kept when a bar action is used (Capture/RegionOverlayForm.Input.Helpers.cs:104; W/M/L) seen: W/M/L

### Capture bar: place
- [x] At the top by default; also bottom, left or right (Models/AppSettings.cs:246; W/M/L) seen: W/M/L
- [x] On the monitor with the pointer (Helpers/ToolbarLayout.cs:35; W/M/L) seen: M/L
- [~] Without a pointer there, the last monitor is used, else the largest (Helpers/ToolbarLayout.cs:45; W/M/L)
- [x] It follows the pointer to another monitor (Capture/RegionOverlayForm.Lifecycle.cs:284; W/M/L) seen: L
- [x] Top: centered, 16 px from the edge (Helpers/UiChrome.cs:20; W/M/L) seen: W/L
- [x] Bottom: centered, 18 px from the edge (Helpers/ToolbarLayout.cs:99; W/M/L) seen: W/L
- [x] Left: middle, 8 px from the edge (Helpers/ToolbarLayout.cs:103; W/M/L) seen: W/L
- [x] Right: middle, 8 px from the edge (Helpers/ToolbarLayout.cs:107; W/M/L) seen: W/L
- [x] It keeps clear of the taskbar (Capture/RegionOverlayForm.Lifecycle.cs:279; W/M/L) seen: W/L
- [x] It hides as soon as an area is dragged (Capture/RegionOverlayForm.Lifecycle.cs:590; W/M/L) seen: W/L
- [x] It comes back when nothing was captured (Capture/RegionOverlayForm.Lifecycle.cs:116; W/M/L) seen: W/L
- [x] An 8 px margin around it counts as the bar, so no window lights up there (Capture/RegionOverlayForm.State.cs:188; W/M/L) seen: W/L
- [x] One flat color, with an outline only in contrast themes (Helpers/WindowsDockRenderer.cs:24; W/M/L) seen: W
- [-] Mac: made of system glass (OddSnap.Desktop/Helpers/WindowsDockRenderer.Desktop.cs:7; M)
- [x] Light or dark like Windows, with the exact Windows accent (App/App.Look.Windows.cs:13; W) seen: W
- [x] Contrast themes replace its colors (App/App.Look.Windows.cs:68; W) seen: W
- [-] Light or dark and accent follow the system (OddSnap.Desktop/App/App.Desktop.cs:42; M/L)

### Capture bar: buttons
- [x] Default order: Select, the ways to capture, then Text, Color, Scan, Sticker, then drawing tools (Models/ToolDef.cs:101; W/M/L) seen: W
- [x] On the bar by default: Select, Rectangle, Freeform, Scrolling, Record, Text, Color, Scan, Sticker, Arrow, Rectangle shape, Text tool, Blackout (Models/ToolDef.cs:107; W/M/L) seen: W
- [x] The user can change the order (Capture/RegionOverlayForm.cs:651; W/M/L) seen: W/L
- [x] The user chooses which are on the bar; the rest go into More tools (Capture/RegionOverlayForm.cs:622; W/M/L) seen: W/L
- [x] Select is always first (Capture/RegionOverlayForm.cs:677; W/M/L) seen: W/L
- [x] Select is always on the bar (Capture/RegionOverlayForm.cs:621; W/M/L) seen: W/L
- [x] All tools are on by default (Models/ToolDef.cs:121; W/M/L) seen: W/L
- [x] Tools turned off are nowhere on the bar or in More (Capture/RegionOverlayForm.cs:663; W/M/L) seen: W/M/L
- [x] Fullscreen, Active window, Scrolling and Record can't be turned off, only moved (Capture/RegionOverlayForm.cs:663; W/M/L) seen: W/L
- [x] A tool list without any capture tool gets the first one added (Services/SettingsService.cs:755; W/M/L) seen: W/L
- [x] Tools a new version adds go to the end of a changed order (Capture/RegionOverlayForm.cs:667; W/M/L) seen: W/L
- [x] New tools Cut out, Blackout and Spotlight are turned on once in an old tool list (Services/SettingsService.cs:218; W/M/L) seen: W/L
- [x] If the bar is longer than the monitor minus 16 px, its last tools move to More (Capture/RegionOverlayForm.cs:625; W/M/L) seen: W
- [x] More tools only shows when there is something in it (Capture/RegionOverlayForm.cs:534; W/M/L) seen: W/L
- [x] Ends with Color and Close (Capture/RegionOverlayForm.cs:568; W/M/L) seen: W
- [x] Gaps split groups; drawing tools are one group (Capture/RegionOverlayForm.cs:694; W/M/L) seen: W
- [x] The chosen tool is highlighted (Capture/RegionOverlayForm.Paint.Toolbar.cs:41; W/M/L) seen: W
- [x] More is highlighted when the chosen tool is inside it (Capture/RegionOverlayForm.Paint.Toolbar.cs:30; W/M/L) seen: W/L
- [x] The Color button shows the current color as a 16 px dot (Capture/RegionOverlayForm.Paint.Toolbar.cs:77; W/M/L) seen: W
- [x] The dot gets a ring when it looks like the bar (Capture/RegionOverlayForm.Paint.Toolbar.cs:83; W/M/L) seen: W
- [x] Tool number badges: setting is stored but hidden and draws nothing (Capture/RegionOverlayForm.State.cs:15; W/M/L) seen: W
- [x] Screen readers can read and press every button (Capture/ChromeAccessibility.cs:12; W/M/L) seen: W/M
- [x] Pressing Fullscreen captures the frozen screen (App/App.Capture.cs:815; W/M/L) seen: W/M/L
- [x] Fullscreen includes what was drawn (App/App.Capture.cs:817; W/M/L) seen: W/L
- [x] Pressing Record stops a running recording, else starts one (App/App.Capture.cs:923; W/M/L) seen: L

### Tooltips and More menu
- [x] A tooltip shows the name and its keys (Capture/RegionOverlayForm.Tooltip.cs:47; W/M/L) seen: W
- [x] Tooltips are below the bar, or above a bottom bar (Capture/RegionOverlayForm.Tooltip.cs:36; W/M/L) seen: W/M/L
- [x] No tooltips while the More menu is open (Capture/RegionOverlayForm.Tooltip.cs:11; W/M/L) seen: W/M/L
- [x] The menu shows icon, name and shortcut (Capture/RegionOverlayForm.MoreToolsMenu.cs:83; W/M/L) seen: W
- [x] The chosen tool is marked in the menu (Capture/RegionOverlayForm.MoreToolsMenu.cs:90; W/M/L) seen: W/L
- [x] The menu opens away from the bar, for each side it can be on (Capture/RegionOverlayForm.MoreToolsMenu.cs:110; W/M/L) seen: W/M/L
- [x] The menu stays 8 px from the screen edges (Capture/RegionOverlayForm.MoreToolsMenu.cs:136; W/M/L) seen: L
- [x] A click outside only closes the menu (Capture/RegionOverlayForm.Input.cs:54; W/M/L) seen: W/M/L
- [x] Escape in the menu cancels the whole capture (Capture/RegionOverlayForm.MoreToolsMenu.cs:27; W/M/L) seen: W/M/L
- [x] Clicking More again closes the menu and does not reopen it (220 ms) (Capture/RegionOverlayForm.MoreToolsMenu.cs:53; W/M/L) seen: W/M/L
- [x] Color and other popups open away from the bar, 8 px from the edges (Capture/RegionOverlayForm.State.cs:226; W/M/L) seen: L

### Quick capture toolbar
- [x] A shortcut shows a small window with the capture actions; no shortcut by default (App/App.Hotkeys.cs:67; W/M/L) seen: W/M/L
- [x] The same shortcut closes it (App/App.CaptureToolbar.cs:14; W/M/L) seen: W/M/L
- [x] It does not open during a capture (App/App.CaptureToolbar.cs:19; W/M/L) seen: W/M/L
- [x] Actions follow the user's order (Helpers/ToolbarLayout.cs:8; W/M/L) seen: W/M/L
- [x] It opens at the top middle of the monitor with the mouse, 12 px down (UI/CaptureToolbarWindow.cs:56; W/M/L) seen: W/M/L
- [x] Buttons are in even columns, at most 760 px wide in all (UI/CaptureToolbarWindow.cs:36; W/M/L) seen: W/L
- [x] The last row is as full as it can be (UI/CaptureToolbarWindow.cs:141; W/M/L) seen: W/L
- [x] The first button has the keyboard (UI/CaptureToolbarWindow.cs:58; W/M/L) seen: W/M/L
- [x] Arrows and Tab go round the buttons (UI/CaptureToolbarWindow.cs:37; W/M/L) seen: W/M/L
- [x] Escape closes it (UI/CaptureToolbarWindow.cs:62; W/M/L) seen: W/M/L
- [x] A click elsewhere closes it (UI/CaptureToolbarWindow.cs:61; W/M/L) seen: W/M/L
- [x] Tooltips show the shortcut (UI/CaptureToolbarWindow.cs:97; W/M/L) seen: L
- [x] Its Fullscreen uses the screen as it was before it opened, when there is no delay (App/App.CaptureToolbar.cs:31; W/M/L) seen: W/M/L

### Fullscreen
- [x] Takes all monitors in one picture (App/App.Capture.cs:445; W/M/L) seen: W/M/L
- [x] A frozen single monitor is put into a new picture of the whole desktop (App/App.Capture.cs:447; W/M/L) seen: M/L
- [~] Failure shows "Capture error" with advice (App/App.Capture.cs:459; W/M/L)

### Active window
- [x] Takes the window in front (App/App.Capture.cs:476; W/M/L) seen: W/M/L
- [x] Only the part on the screen is taken (App/App.Capture.cs:489; W/M/L) seen: W/L
- [x] A window outside the screen gives an "out of bounds" error (App/App.Capture.cs:491; W/M/L) seen: W
- [~] No window in front gives an error (Capture/WindowDetector.cs:80; W)
- [~] OddSnap's own capture controls give an error (Capture/WindowDetector.cs:86; W)
- [x] A minimized window gives an error (Capture/WindowDetector.cs:92; W) seen: W
- [x] A hidden window or one on another desktop gives an error (Capture/WindowDetector.cs:98; W) seen: W
- [x] A window that is not a normal one gives an error (Capture/WindowDetector.cs:113; W) seen: W
- [x] Games without a title work (Capture/WindowDetector.cs:108; W) seen: W
- [x] Mac and Linux have three of these errors: none found, own controls, not a normal window (OddSnap.Desktop/Capture/WindowDetector.cs:38; M/L) seen: L

### Last region
- [x] Takes the same area again, live (App/App.Capture.cs:534; W/M/L) seen: W/M/L
- [x] Without one: "No previous region" with a button "Start Region Capture" (App/App.Capture.cs:526; W/M/L) seen: W/M/L
- [x] It is cut to the monitors that are there now (Helpers/LastCaptureRegion.cs:21; W/M/L) seen: W/L
- [x] Fully off-screen counts as none (Helpers/LastCaptureRegion.cs:30; W/M/L) seen: W/M/L
- [x] It is kept after a restart (Models/AppSettings.cs:280; W/M/L) seen: W/M/L

### Scrolling capture: choosing
- [x] Shows "Drag to select scrolling area" at the top of the monitor with the pointer (Capture/ScrollingCaptureForm.cs:61; W/M/L) seen: L
- [x] Must be larger than 20×20 px, else choose again (Capture/ScrollingCaptureForm.cs:241; W/M/L) seen: W/L
- [x] A plain click takes no window (Capture/ScrollingCaptureForm.cs:237; W/M/L) seen: W/L
- [x] Right click does nothing (Capture/ScrollingCaptureForm.cs:206; W/M/L) seen: W/L
- [x] Size and dark surroundings show like in a normal capture (Capture/ScrollingCaptureForm.cs:413; W/M/L) seen: W/L
- [x] The magnifier setting works here too (App/App.Capture.cs:365; W/M/L) seen: W/L
- [~] Failing to start shows "Scroll capture error" (App/App.Capture.cs:420; W/M/L)

### Scrolling capture: running
- [x] Starts as soon as the area is chosen, with a sound (Capture/ScrollingCaptureForm.cs:295; W/M/L) seen: L
- [x] A white frame shows around the area (Capture/ScrollingCaptureForm.cs:292; W/M/L) seen: W/L
- [x] The monitor around the area gets dark, others stay as they are (Capture/RecordingSurroundings.cs:41; W/M/L) seen: W/L
- [x] Clicks go through the dark parts (Capture/RecordingSurroundings.cs:69; W/M/L) seen: W/L
- [x] Automatic by default; Manual can be set (Models/AppSettings.cs:247; W/M/L) seen: L
- [~] Automatic takes a picture every 100 ms (Capture/ScrollingCaptureForm.cs:48; W/M/L)
- [~] A picture is skipped while the last one is still being added (Capture/ScrollingCaptureForm.Capture.cs:33; W/M/L)
- [x] Manual takes one with "Capture frame" or Space (Capture/ScrollingCaptureForm.cs:187; W/M/L) seen: W/L
- [x] Holding Down scrolls the page at a steady pace (Capture/ScrollingCaptureForm.Capture.cs:119; W/M/L) seen: L
- [x] The pace is 14 of 120 wheel units about 60 times a second (Capture/ScrollingCaptureForm.Capture.cs:12; W/M/L) seen: L
- [x] The pointer moves to the middle of the area if it is elsewhere (Capture/ScrollingCaptureForm.Capture.cs:124; W/M/L) seen: L
- [-] Mac asks for permission the first time it scrolls (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:385; M)
- [-] Wayland can't scroll for the user; the text then says "Scroll slowly" (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:720; L)
- [x] While Down is held, 1.2 seconds without movement means the end, and it finishes (Capture/ScrollingCaptureForm.Capture.cs:83; W/M/L) seen: L
- [x] The bar says what to do first, then "N frames" (Capture/ScrollingCaptureForm.cs:194; W/M/L) seen: L
- [x] Scrolling too far shows "Lost track. Scroll back up a little" (Capture/ScrollingCaptureForm.Capture.cs:94; W/M/L) seen: L
- [x] Scrolling back to where it fits goes on normally (Capture/ScrollingCaptureForm.Capture.cs:90; W/M/L) seen: W/L
- [x] Enter or Finish ends it (Capture/ScrollingCaptureForm.cs:167; W/M/L) seen: W/M/L
- [x] Escape or Cancel throws it away (Capture/ScrollingCaptureForm.cs:370; W/M/L) seen: W/L
- [x] A sound plays when it ends (Capture/ScrollingCaptureForm.cs:325; W/M/L) seen: L
- [x] Linux: Enter, Down and Space work while the page has the keyboard (OddSnap.Desktop/Capture/CaptureWindows.cs:186; L) seen: L
- [x] Windows and Mac: the bar has the keyboard for those keys (Capture/CaptureEscapeKeyHook.cs:42; W/M) seen: W
- [~] Three failed first pictures end it with an error (Capture/ScrollingCaptureForm.Capture.cs:47; W/M/L)
- [~] Later failed pictures are skipped (Capture/ScrollingCaptureForm.Capture.cs:47; W/M/L)
- [~] No picture at all gives "No frames captured." (Capture/ScrollingCaptureForm.Capture.cs:166; W/M/L)
- [x] The result is saved or opened in the editor like other captures (App/App.Capture.cs:373; W/M/L) seen: W/M/L

### Scrolling capture: joining
- [x] Only downward scrolling is joined (Capture/ScrollStitcher.cs:181; W/M/L) seen: W/L
- [x] A fixed header appears once (Capture/ScrollStitcher.cs:165; W/M/L) seen: W/L
- [x] A fixed footer appears once, at the end (Capture/ScrollStitcher.cs:118; W/M/L) seen: W/L
- [x] Header and footer can be up to a third of the area each (Capture/ScrollStitcher.cs:166; W/M/L) seen: W/L
- [x] Two pictures need to overlap by a fifth (Capture/ScrollStitcher.cs:174; W/M/L) seen: W/L
- [x] Up to 20% changed rows still count as the same place (Capture/ScrollStitcher.cs:37; W/M/L) seen: L
- [x] Playing videos and blinking carets don't break it, if half the width stays steady (Capture/ScrollStitcher.cs:294; W/M/L) seen: W/L
- [x] Scroll bars at the side are ignored (Capture/ScrollStitcher.cs:325; W/M/L) seen: W/L
- [x] A picture is only added when its place is clear, never guessed (Capture/ScrollStitcher.cs:220; W/M/L) seen: W/L
- [x] Longest result is 50,000 px (Capture/ScrollStitcher.cs:15; W/M/L) seen: L
- [~] Most pixels are 100 million, or 24 million in the 32-bit app (Capture/ScrollStitcher.cs:21; W/M/L)
- [x] At the limit it says "Reached the longest picture OddSnap can make" and finishes after 1.5 s (Capture/ScrollingCaptureForm.Capture.cs:99; W/M/L) seen: L

### Small bar (adjust and scrolling)
- [x] Goes above the area, else below, right, left, then screen edges and corners (Capture/CaptureControlBar.cs:236; W/M/L) seen: W/L
- [x] A full-screen area gets the spot that covers least (Capture/CaptureControlBar.cs:268; W/M/L) seen: W/L
- [x] 16 px from the area and 12 px from the screen edge (Capture/CaptureControlBar.cs:189; W/M/L) seen: W/L
- [x] It can be dragged, also to another monitor (Capture/CaptureControlBar.cs:340; W/M/L) seen: W/L
- [x] Once dragged it stays there (Capture/CaptureControlBar.cs:167; W/M/L) seen: W/L
- [~] Button texts go away when the bar is too wide (Capture/CaptureControlBar.cs:183; W/M/L)
- [x] Its width does not jump with every number (Capture/CaptureControlBar.cs:213; W/M/L) seen: L
- [x] Tab and arrows choose a button, with a ring around it (Capture/CaptureControlBar.cs:420; W/M/L) seen: W/L
- [x] Enter or Space presses the chosen button (Capture/CaptureControlBar.cs:437; W/M/L) seen: W/L
- [x] A button only acts when the mouse goes up on it (Capture/CaptureControlBar.cs:406; W/M/L) seen: W/L
- [x] Tooltips show the key (Capture/CaptureControlBar.cs:375; W/M/L) seen: L
- [x] Screen readers can read it (Capture/CaptureControlBar.cs:95; W/M/L) seen: W/L

### Flash
- [x] A white flash shows over what was captured (App/App.Capture.cs:631; W/M/L) seen: W/L
- [x] It is 18% white and fades in 110 ms (Capture/CaptureFlash.cs:8; W/M/L) seen: W/L
- [x] It has the shape of a freeform capture (App/App.Capture.cs:661; W/M/L) seen: W/L
- [x] On a clicked window it has round corners (Capture/CaptureFlash.Windows.cs:62; W) seen: W
- [-] On a clicked window it has round corners on Mac (OddSnap.Desktop/Platform/Mac/MacFlash.cs:74; M)
- [x] None for a whole monitor, or within 2 px of it (Capture/CaptureFlash.cs:21; W/M/L) seen: W/L
- [x] None with reduced motion (Capture/CaptureFlash.cs:11; W/M/L) seen: W/L
- [x] None while recording (Capture/CaptureFlash.cs:11; W/M/L) seen: W
- [x] None for fullscreen, active window, last region, Text, Scan and Sticker (App/App.Capture.cs:666; W/M/L) seen: W/L
- [~] Weaker on screens where Windows makes white look stronger (Capture/CaptureFlash.cs:28; W)
- [x] It is never in a picture (Capture/CaptureFlash.Windows.cs:139; W)
- [x] Linux ends it before the next picture is taken (OddSnap.Desktop/Capture/CaptureWindows.cs:135; L) seen: L
- [x] Linux without see-through windows shows none (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:508; L) seen: L
- [x] Clicks go through it (Capture/CaptureFlash.Windows.cs:254; W) seen: W
- [~] If it fails, the capture goes on (Capture/CaptureFlash.Windows.cs:67; W)

### Color picker
- [x] The magnifier shows the color as #hex and as red, green, blue (Capture/PickerMagnifierForm.cs:179; W/M/L) seen: W/L
- [x] The magnifier always shows here, whatever its setting (Capture/RegionOverlayForm.Input.Tools.cs:229; W/M/L) seen: W/M/L
- [x] A click takes the pixel under the pointer (Capture/RegionOverlayForm.ColorPicker.cs:250; W/M/L) seen: W/M/L
- [x] The hex code is copied without # (App/App.Capture.cs:797; W/M/L) seen: W/M/L
- [x] A message shows the color, with a sound (App/App.Capture.cs:802; W/M/L) seen: W/M/L
- [x] It goes into the history if history is on (App/App.Capture.cs:805; W/M/L) seen: W/M/L

### Text, scan and sticker
- [x] Text: reads the text in the area, with a sound (App/App.Capture.Handlers.cs:598; W/M/L) seen: L
- [x] Text: copies it at once or opens the result window, by setting (App/App.Capture.Handlers.cs:613; W/M/L) seen: L
- [x] Text: says so when no text is found (App/App.Capture.Handlers.cs:633; W/M/L) seen: W/L
- [x] Scan: shows "Reading code..." with a sound (App/App.Capture.cs:685; W/M/L) seen: L
- [x] Scan: copies what a QR code or barcode says (App/App.Capture.cs:691; W/M/L) seen: W/L
- [x] Scan: the title says QR Code or Barcode, and copied or found (App/App.Capture.cs:695; W/M/L) seen: W
- [x] Scan: shows a picture of the code and the first 100 letters (App/App.Capture.cs:694; W/M/L) seen: W/L
- [x] Scan: goes into the history if history is on (App/App.Capture.cs:692; W/M/L) seen: W/L
- [x] Scan: "No QR/barcode found" when there is none (App/App.Capture.cs:710; W/M/L) seen: W/L
- [~] Scan: "Scan failed" on an error (App/App.Capture.cs:715; W/M/L)
- [x] Sticker: says what to set up if the model, key or provider is missing (App/App.Capture.cs:743; W/M/L) seen: W/L
- [x] Sticker: shows "Processing, please wait..." (App/App.Capture.cs:762; W/M/L) seen: W/L
- [x] Sticker: "Sticker failed" with a way to its settings on an error (App/App.Capture.cs:773; W/M/L) seen: W/L
- [x] Sticker: always saved as PNG, name ends in _sticker (App/App.Capture.Handlers.cs:167; W/M/L) seen: W/L
- [x] A failed copy gives "Copy failed"; the result still shows (App/App.Capture.cs:970; W/M/L) seen: W

### After the capture
- [x] Shows a preview and copies by default (Models/AppSettings.cs:230; W/M/L) seen: W/M
- [x] Can also only copy or only preview (App/App.Capture.Handlers.cs:525; W/M/L) seen: W/M/L
- [x] A preview still shows if the picture was neither saved nor copied (App/App.Capture.Handlers.cs:529; W/M/L) seen: W
- [x] Previews stay until closed if that setting is on (App/App.Capture.Handlers.cs:133; W/M/L) seen: W
- [x] Saves a file by default (Models/AppSettings.cs:232; W/M/L)
- [x] Makes the folder if it is missing (App/App.Capture.Handlers.cs:394; W/M/L) seen: W/M/L
- [x] Asks for a name first if that setting is on (App/App.Capture.Handlers.cs:262; W/M/L) seen: W/M/L
- [x] Closing that save window ends the capture (App/App.Capture.Handlers.cs:277; W/M/L) seen: W/M/L
- [x] A failed save shows "Save failed" and a preview that stays (App/App.Capture.Handlers.cs:125; W/M/L) seen: W/M/L
- [x] A failed copy shows "Copy failed" and goes on (App/App.Capture.Handlers.cs:579; W/M/L) seen: W
- [x] Opens the folder if "reveal after capture" is on; off by default (App/App.Capture.Handlers.cs:96; W/M/L) seen: W/L
- [x] Shows recent captures if that setting is on; off by default (App/App.Capture.Handlers.cs:142; W/M/L) seen: W
- [x] Opens the editor first if that setting is on; off by default (App/App.Capture.cs:885; W/M/L) seen: W/M/L
- [x] The next capture can start while the editor is open (App/App.Capture.cs:894; W/M/L) seen: W
- [x] Copy-only and AI captures skip the editor (App/App.Capture.cs:885; W/M/L) seen: W/L
- [x] Private info is hidden before the file, history, copy or upload (App/App.Capture.Handlers.cs:331; W/M/L) seen: W/L
- [x] If that check fails, it says so and does not upload (App/App.Capture.Handlers.cs:99; W/M/L) seen: W
- [x] Makes the picture smaller if a longest side is set (App/App.Capture.Handlers.cs:371; W/M/L) seen: W/M/L
- [x] Makes the file smaller, maybe of another type, if a largest size in MB is set (App/App.Capture.Handlers.cs:406; W/M/L) seen: W
- [x] See-through parts are filled for JPEG and BMP (App/App.Capture.Handlers.cs:397; W/M/L) seen: W/L
- [x] A backdrop is added if that setting is on, not for AI (App/App.Capture.Handlers.cs:49; W/M/L) seen: W/L
- [~] If the backdrop fails, the plain picture is kept (App/App.Capture.Handlers.cs:354; W/M/L)
- [x] An upload shows its own result instead of the preview (App/App.Capture.Handlers.cs:117; W/M/L) seen: W/M/L
- [x] The history keeps its own copy when no file is saved (App/App.Capture.Handlers.cs:443; W/M/L) seen: W
- [~] The result message is made ready behind the capture screen, so it shows at once (App/App.Toast.Windows.cs:10; W)

## 3. Drawing tools, editor, stickers, pins

### Picking a tool
- [x] V picks Select while drawing (Models/ToolDef.cs:17; W/M/L) seen: W
- [x] C crops, only in the editor (Models/ToolDef.cs:18; W/M/L) seen: W/L
- [x] A picks Arrow (Models/ToolDef.cs:19; W/M/L) seen: W/L
- [x] J picks Curved arrow (Models/ToolDef.cs:20; W/M/L) seen: W/L
- [x] L picks Line (Models/ToolDef.cs:21; W/M/L) seen: W/L
- [x] R picks Rectangle (Models/ToolDef.cs:22; W/M/L) seen: W/L
- [x] O picks Circle (Models/ToolDef.cs:23; W/M/L) seen: W/L
- [x] D picks Draw (Models/ToolDef.cs:24; W/M/L) seen: W/L
- [x] T picks Text (Models/ToolDef.cs:25; W/M/L) seen: W/L
- [x] N picks Step number (Models/ToolDef.cs:26; W/M/L) seen: W/L
- [x] M picks Emoji (Models/ToolDef.cs:27; W/M/L) seen: W/L
- [x] H picks Highlight (Models/ToolDef.cs:28; W/M/L) seen: W/L
- [x] X picks Black out (Models/ToolDef.cs:29; W/M/L) seen: W/L
- [x] B picks Blur (Models/ToolDef.cs:30; W/M/L) seen: W/L
- [x] S picks Spotlight (Models/ToolDef.cs:31; W/M/L) seen: W/L
- [x] G picks Magnifier (Models/ToolDef.cs:32; W/M/L) seen: W/L
- [x] E picks Eraser (Models/ToolDef.cs:33; W/M/L) seen: W/L
- [x] K picks Cut out (Models/ToolDef.cs:34; W/M/L) seen: W/M/L
- [x] U picks Ruler (Models/ToolDef.cs:35; W/M/L) seen: W/L
- [x] Tool letters only work without Ctrl, Alt or Shift (Capture/RegionOverlayForm.Input.Keyboard.cs:105; W/M/L) seen: W/M/L
- [x] Shortcuts the user set for a tool work before the letters (Capture/RegionOverlayForm.Input.Keyboard.cs:104; W/M/L) seen: W/M/L
- [x] Tool letters do nothing while typing text (Capture/RegionOverlayForm.Input.Keyboard.cs:72; W/M/L) seen: W/L
- [x] Tools the user turned off have no letter and no button (Capture/RegionOverlayForm.Input.Keyboard.cs:94; W/M/L) seen: W/L
- [x] Order of drawing tools: select, arrow, curved arrow, line, rectangle, circle, draw, text, step, emoji, highlight, black out, blur, spotlight, magnifier, eraser, cut out, ruler (Models/ToolDef.cs:60; W/M/L) seen: W
- [x] In the editor, lines split the tools into groups: select; lines, shapes and draw; text, step, emoji, highlight; hiding and showing; eraser, cut out, ruler (Models/ToolDef.cs:40; W/M/L) seen: W
- [x] Drawing tools on the capture bar at first: select, arrow, rectangle, text, black out; the rest under More tools (Models/ToolDef.cs:108; W/M/L) seen: W
- [x] Select always comes first on the bar, wherever the user put it (Capture/RegionOverlayForm.cs:677; W/M/L) seen: W/M
- [x] Tools that do not fit the width move into More tools, last one first (Capture/RegionOverlayForm.cs:626; W/M/L) seen: W
- [x] Tool tips show the name with its letter and shortcut (Capture/RegionOverlayForm.Tooltip.cs:52; W/M/L) seen: W
- [x] Tool letters also work while the More tools menu is open, and close it (Capture/RegionOverlayForm.Input.Keyboard.cs:17; W/M/L) seen: W
- [x] More tools menu marks the tool in use and shows shortcuts (Capture/RegionOverlayForm.MoreToolsMenu.cs:90; W/M/L) seen: W
- [x] A click outside the More tools menu only closes it; clicks for 220 ms after do nothing (Capture/RegionOverlayForm.MoreToolsMenu.cs:54; W/M/L) seen: W
- [x] A click on another tool closes the More tools menu and picks that tool at once (Capture/RegionOverlayForm.MoreToolsMenu.cs:53; W/M/L) seen: W
- [x] Esc in the More tools menu cancels like Esc elsewhere (Capture/RegionOverlayForm.MoreToolsMenu.cs:30; W/M/L) seen: W
- [x] Choosing another tool finishes the text being typed (Capture/RegionOverlayForm.Input.Helpers.cs:195; W/M/L) seen: W/M/L
- [x] Switching to Select keeps the picked drawing; other tools let it go (Capture/RegionOverlayForm.Input.Helpers.cs:205; W/M/L) seen: W/M/L
- [x] Enter leaves drawing and goes back to rectangle select, only while capturing (Capture/RegionOverlayForm.Input.Keyboard.cs:84; W/M/L) seen: W/M/L
- [x] Right click while capturing cancels, when the button goes up (Capture/RegionOverlayForm.Input.cs:41; W/M/L) seen: W/M/L
- [x] Right click in the editor away from the picture menu backs out like Esc (Capture/RegionOverlayForm.Input.cs:43; W/M/L) seen: W/M/L
- [x] Screen readers can read and press the tool and text buttons (Capture/RegionOverlayForm.Tooltip.cs:77; W/M/L) seen: M
- [x] A lens near the pointer shows larger pixels for ruler, line, arrow, rectangle, circle, highlight, blur, black out, spotlight, eraser, cut out (Models/ToolDef.cs:114; W/M/L) seen: W/M/L
- [x] The lens for drawing tools only shows when the lens setting is on (Capture/RegionOverlayForm.State.cs:254; W/M/L) seen: W/M/L

### Colour
- [x] Red is the first colour for drawings and for text (Capture/RegionOverlayForm.cs:358; W/M/L) seen: W/L
- [x] Text has its own colour, separate from other drawings (Capture/RegionOverlayForm.Selection.cs:25; W/M/L) seen: W/M/L
- [x] The colour button shows the colour in use (Capture/RegionOverlayForm.Paint.Toolbar.cs:44; W/M/L) seen: W
- [x] The colour dot gets a ring only when it is nearly the bar's own colour (Capture/RegionOverlayForm.Paint.Toolbar.cs:83; W/M/L) seen: W
- [x] The colour popup has a square for strength and brightness (Capture/RegionOverlayForm.ColorSpectrum.cs:60; W/M/L) seen: W
- [x] The colour popup has a slider for the hue (Capture/RegionOverlayForm.ColorSpectrum.cs:84; W/M/L) seen: W
- [x] The colour popup shows the code as #RRGGBB, which can't be typed in (Capture/RegionOverlayForm.ColorSpectrum.cs:111; W/M/L) seen: W
- [x] Dragging in the square or slider changes the colour live (Capture/RegionOverlayForm.ColorSpectrum.cs:272; W/M/L) seen: W/M/L
- [x] Six colours at most can be saved (Capture/RegionOverlayForm.Preferences.cs:9; W/M/L) seen: W/M/L
- [x] Red is saved from the start (Models/AnnotationPreferences.cs:25; W/M/L) seen: W
- [x] "+" saves the current colour first in the row, without doubles, and drops the oldest (Capture/RegionOverlayForm.Preferences.cs:76; W/M/L) seen: W/M/L
- [x] Clicking a saved colour uses it (Capture/RegionOverlayForm.ColorSpectrum.cs:216; W/M/L) seen: W/M/L
- [x] Right click on a saved colour removes it (Capture/RegionOverlayForm.ColorSpectrum.cs:233; W/M/L) seen: W/M/L
- [x] The saved colour in use has a ring (Capture/RegionOverlayForm.ColorSpectrum.cs:124; W/M/L) seen: W
- [x] Changing the colour also changes the picked drawing (Capture/RegionOverlayForm.ColorSpectrum.cs:298; W/M/L) seen: W/M/L
- [x] Dragging through colours on a picked drawing is one undo step (Capture/RegionOverlayForm.ColorSpectrum.cs:298; W/M/L) seen: W/M/L
- [x] Picking a drawing shows its colour, which is then used for new ones (Capture/RegionOverlayForm.Selection.cs:53; W/M/L) seen: W/M/L
- [x] Picking a highlight does not take over its colour (Capture/RegionOverlayForm.Selection.cs:73; W/M/L) seen: W/M/L
- [x] Clicking beside the colour popup closes it and still draws (Capture/RegionOverlayForm.Input.cs:70; W/M/L) seen: W/M/L
- [x] Clicking the text colour button while its popup is open only closes it (Capture/RegionOverlayForm.Input.cs:74; W/M/L) seen: W/M/L

### Line width, fill, hand-drawn, shadow
- [x] Four line widths: 0.25, 0.5, 1 and 2 times (Capture/RegionOverlayForm.DrawingStyle.cs:13; W/M/L) seen: W/M/L
- [x] Normal width (1 times) is the default (Capture/RegionOverlayForm.DrawingStyle.cs:15; W/M/L) seen: W/L
- [x] Width buttons are named Very thin, Thin, Normal and Thick lines (Capture/RegionOverlayForm.DrawingStyle.cs:123; W/M/L) seen: W
- [x] Fill button makes rectangles and circles solid (Capture/RegionOverlayForm.DrawingStyle.cs:119; W/M/L) seen: W/M/L
- [x] Hand-drawn button for arrow, curved arrow, line, rectangle and circle (Capture/RegionOverlayForm.DrawingStyle.cs:22; W/M/L) seen: W/M/L
- [x] Button "Outline and shadow on drawings" turns both on or off (Capture/RegionOverlayForm.DrawingStyle.cs:120; W/M/L) seen: W/M/L
- [x] The shadow button changes all drawings at once (Capture/RegionOverlayForm.DrawingStyle.cs:154; W/M/L) seen: W/M/L
- [x] The shadow choice is remembered; on by default (Models/AppSettings.cs:202; W/M/L) seen: W/M/L
- [x] Width, fill and hand-drawn also change the picked drawing (Capture/RegionOverlayForm.DrawingStyle.cs:152; W/M/L) seen: W/M/L
- [x] Width also changes the size of a picked step number (Capture/RegionOverlayForm.DrawingStyle.cs:177; W/M/L) seen: W/M/L
- [x] Picking a drawing shows its width, fill and hand-drawn state (Capture/RegionOverlayForm.Selection.cs:55; W/M/L) seen: W/M/L
- [x] These buttons are hidden while choosing a text colour (Capture/RegionOverlayForm.DrawingStyle.cs:63; W/M/L) seen: W/M/L
- [x] Colour, width, fill, hand-drawn and all text choices are remembered for the next capture (Capture/RegionOverlayForm.Preferences.cs:56; W/M/L) seen: W/M/L
- [x] Choices made in an editor window are saved when it closes (App/App.Editor.cs:154; W/M/L) seen: W/M/L
- [x] Broken saved choices are put back in range or ignored (Capture/RegionOverlayForm.Preferences.cs:36; W/M/L) seen: W/M/L
- [x] What is being drawn looks the same as when it is done (Capture/RegionOverlayForm.DrawingStyle.cs:32; W/M/L) seen: W/M/L

### Arrow, line, curved arrow
- [x] Arrow: drag from tail to tip (Capture/RegionOverlayForm.Input.cs:296; W/M/L) seen: W/L
- [x] Arrows of 5 pixels or shorter are not kept (Capture/RegionOverlayForm.Input.Tools.cs:618; W/M/L) seen: W/M/L
- [x] Shift makes arrows go in steps of 45 degrees (Capture/RegionOverlayForm.Input.Tools.cs:615; W/M/L) seen: W/M/L
- [x] Arrow line is 6 pixels thick at normal width (Capture/SketchRenderer.cs:13; W/M/L) seen: W/M/L
- [x] Arrow head is 12 to 28 pixels and grows with the length, at most 40% of it (Capture/SketchRenderer.cs:236; W/M/L) seen: W/M/L
- [x] Line: drag from end to end (Capture/RegionOverlayForm.Input.cs:286; W/M/L) seen: W/L
- [x] Lines of 5 pixels or shorter are not kept (Capture/RegionOverlayForm.Input.Tools.cs:599; W/M/L) seen: W/M/L
- [x] Shift makes lines go in steps of 45 degrees (Capture/RegionOverlayForm.Input.Tools.cs:596; W/M/L) seen: W/M/L
- [x] Line is 3.2 pixels thick at normal width (Capture/SketchRenderer.cs:114; W/M/L) seen: W/M/L
- [x] Curved arrow follows the path of the mouse, smoothed (Capture/SketchRenderer.cs:145; W/M/L) seen: W
- [x] Curved arrows with a path of 5 pixels or shorter are not kept (Capture/RegionOverlayForm.Input.Tools.cs:624; W/M/L) seen: W/M/L
- [x] The curved arrow's head points along the last 20 pixels of the path (Capture/SketchRenderer.cs:168; W/M/L) seen: W/M/L

### Rectangle, circle, draw
- [x] Rectangle and circle: drag a box (Capture/RegionOverlayForm.Input.cs:259; W/M/L) seen: W/L
- [x] Shapes of 2 pixels or less wide or high are not kept (Capture/RegionOverlayForm.Input.Tools.cs:555; W/M/L) seen: W/M/L
- [x] Shift makes a square or a round circle (Capture/RegionOverlayForm.Input.Helpers.cs:306; W/M/L) seen: W/M/L
- [x] Outline of shapes is 3 pixels at normal width (Capture/SketchRenderer.Shapes.cs:100; W/M/L) seen: W/M/L
- [x] Rectangle corners are slightly round (3 pixels) (Capture/SketchRenderer.Shapes.cs:70; W/M/L) seen: W/M/L
- [x] Fill makes the shape solid in its colour (Capture/SketchRenderer.Shapes.cs:98; W/M/L) seen: W/M/L
- [x] Shapes get a soft shadow and a dark edge (Capture/SketchRenderer.Shapes.cs:73; W/M/L) seen: W
- [x] Hand-drawn lines are drawn twice and wobble (Capture/SketchRenderer.HandDrawn.cs:9; W/M/L) seen: W/M/L
- [x] A hand-drawn shape keeps the same wobble when moved, saved or reopened (Models/Annotation.cs:35; W/M/L) seen: W/M/L
- [~] Hand-drawn lines wobble less when they are long (Capture/SketchRenderer.HandDrawn.cs:157; W/M/L)
- [x] A filled hand-drawn shape gets slanted lines instead of solid colour (Capture/SketchRenderer.HandDrawn.cs:169; W/M/L) seen: W/M/L
- [x] Draw: free line of 6 pixels at normal width (Capture/RegionOverlayForm.Tools.cs:205; W/M/L) seen: W/M/L
- [x] Free lines are smoothed; on by default, can be turned off in settings (Models/AppSettings.cs:200; W/M/L) seen: W/M/L
- [x] A pen always gets its exact points, without smoothing (Capture/RegionOverlayForm.Input.cs:282; W/M/L) seen: W
- [x] A single tap makes a dot with a pen or without smoothing (Capture/SketchRenderer.Shapes.cs:11; W/M/L) seen: W/M/L
- [x] Shift makes a free line straight, sideways or up and down (Capture/RegionOverlayForm.Input.Helpers.cs:293; W/M/L) seen: W/M/L

### Highlight, blur, black out
- [x] Highlight: drag a yellow see-through box (Capture/RegionOverlayForm.cs:146; W/M/L) seen: W/L
- [x] Highlight is about one third solid (92 of 255) with round corners of 5 pixels (Capture/SketchRenderer.Shapes.cs:56; W/M/L) seen: W/M/L
- [x] Highlights of 2 pixels or less are not kept (Capture/RegionOverlayForm.Input.Tools.cs:548; W/M/L) seen: W/M/L
- [x] Highlights of the same colour do not get darker where they overlap (Capture/RegionOverlayForm.Tools.cs:138; W/M/L) seen: W/M/L
- [x] A picked highlight can get another colour (Capture/RegionOverlayForm.Selection.cs:86; W/M/L) seen: W/M/L
- [x] Blur: drag a box that turns into large blocks (Capture/RegionOverlayForm.Paint.cs:436; W/M/L) seen: W/L
- [x] Blur blocks are 6 to 18 pixels, a twelfth of the shorter side (Capture/RegionOverlayForm.Paint.cs:441; W/M/L) seen: W/L
- [x] Blur, black out and spotlight need more than 3 pixels each way (Capture/RegionOverlayForm.Input.Tools.cs:634; W/M/L) seen: W/M/L
- [x] Overlapping blurs are not blurred twice (Capture/RegionOverlayForm.Tools.cs:305; W/M/L) seen: W/M/L
- [x] Blur is just as strong in a large picture that is shown smaller (Capture/RegionOverlayForm.Paint.cs:435; W/M/L) seen: W
- [x] Black out: drag a solid black box with hard edges (Capture/RegionOverlayForm.Blackout.cs:45; W/M/L) seen: W/L
- [x] Black out covers every pixel it touches, even partly (Capture/RegionOverlayForm.Blackout.cs:45; W/M/L) seen: W/M/L
- [x] Blur and magnifier never show what is blacked out (Capture/RegionOverlayForm.Blackout.cs:19; W/M/L) seen: W/M/L
- [x] Saving puts black out into the picture for good: it can't be moved or removed later (Capture/RegionOverlayForm.Document.cs:99; W/M/L) seen: W/M/L
- [x] Drawings fully behind a black out are left out of the saved drawing (Capture/RegionOverlayForm.Document.cs:103; W/M/L) seen: W/M/L
- [x] Blacked-out boxes only ever round to a larger size (Models/DrawingTransform.cs:24; W/M/L) seen: W

### Spotlight, eraser, cut out, ruler
- [x] Spotlight: drag a box that stays bright while the rest gets dark (150 of 255) (Capture/RegionOverlayForm.DrawingStyle.cs:14; W/M/L) seen: W
- [x] Spotlight corners are round (6 pixels) (Capture/RegionOverlayForm.DrawingStyle.cs:204; W/M/L) seen: W/M/L
- [x] Several spotlights share one dark layer (Capture/RegionOverlayForm.DrawingStyle.cs:187; W/M/L) seen: W/M/L
- [x] Spotlight darkness lies under the other drawings (Capture/RegionOverlayForm.Tools.cs:119; W/M/L) seen: W/M/L
- [x] Spotlight does not darken an added background (Capture/RegionOverlayForm.DrawingStyle.cs:195; W/M/L) seen: W/M/L
- [x] A further spotlight shows as a dashed box while dragging (Capture/RegionOverlayForm.DrawingStyle.cs:231; W/M/L) seen: W/M/L
- [x] Eraser: fills a box with the picture's colour where the drag began (Capture/RegionOverlayForm.Input.cs:315; W/M/L) seen: W/M/L
- [x] Eraser boxes of 1 pixel or less are not kept (Capture/RegionOverlayForm.Input.Tools.cs:646; W/M/L) seen: W/M/L
- [x] Eraser shows see-through with a dashed edge while dragging (Capture/RegionOverlayForm.Paint.Annotations.cs:23; W/M/L) seen: W/M/L
- [x] Cut out: drag up or down to remove a band across the picture (Capture/RegionOverlayForm.CutOut.cs:24; W/M/L) seen: W/M/L
- [x] Cut out: drag sideways to remove a band from top to bottom (Capture/RegionOverlayForm.CutOut.cs:24; W/M/L) seen: W/M/L
- [x] Cut out needs at least 2 pixels and never removes everything (Capture/RegionOverlayForm.CutOut.cs:42; W/M/L) seen: W/M/L
- [x] Cut out shows the band red with dashed edges while dragging (Capture/RegionOverlayForm.CutOut.cs:53; W/M/L) seen: W/M/L
- [x] Both sides close up after a cut (Capture/RegionOverlayForm.CutOut.cs:131; W/M/L) seen: W/M/L
- [x] While capturing, the part freed by a cut turns black (Capture/RegionOverlayForm.CutOut.cs:132; W/M/L) seen: W/M/L
- [x] In the editor a cut makes the picture smaller (Capture/RegionOverlayForm.Editor.cs:336; W/M/L) seen: W/M/L
- [x] Drawings move along with a cut (Capture/RegionOverlayForm.CutOut.cs:136; W/M/L) seen: W/M/L
- [x] Drawings wholly inside the cut band disappear (Capture/RegionOverlayForm.CutOut.cs:146; W/M/L) seen: W/M/L
- [x] A magnifier that looked at a cut part keeps showing what it showed (Capture/RegionOverlayForm.CutOut.cs:150; W/M/L) seen: W/M/L
- [x] Ruler: drag to measure; needs more than 3 pixels (Capture/RegionOverlayForm.Input.Tools.cs:608; W/M/L) seen: W
- [x] Shift makes the ruler level or upright (Capture/RegionOverlayForm.Input.Helpers.cs:282; W/M/L) seen: W/M/L
- [x] Ruler shows the length in pixels (Capture/RegionOverlayForm.Paint.cs:331; W/M/L) seen: W
- [x] A slanted ruler also shows width × height and the angle to 0.1 degree (Capture/RegionOverlayForm.Paint.cs:337; W/M/L) seen: W
- [x] Ruler has a mark every 10 pixels, longer at 50 and 100 (Capture/RegionOverlayForm.Paint.cs:385; W/M/L) seen: W
- [x] Ruler only marks every 50 pixels when marks would be too close (Capture/RegionOverlayForm.Paint.cs:387; W/M/L) seen: W
- [x] Ruler is white with a dark edge, so it shows on anything (Capture/RegionOverlayForm.Paint.cs:396; W/M/L) seen: W
- [x] Ruler measures the real picture, also when it is shown smaller (Capture/RegionOverlayForm.Paint.cs:325; W/M/L) seen: W
- [x] Ruler label sits beside the middle of the line, on the other side when there is no room (Capture/CursorLabelPlacement.cs:43; W/M/L) seen: W/M/L

### Magnifier and step number
- [x] Magnifier: a round glass shows a 41 × 41 pixel area 3 times larger (Capture/RegionOverlayForm.Input.Helpers.cs:319; W/M/L) seen: W
- [x] Magnifier has a crosshair in the middle (Capture/RegionOverlayForm.Paint.Annotations.cs:475; W/M/L) seen: W
- [x] The glass follows the mouse and is placed on release (Capture/RegionOverlayForm.Input.Tools.cs:566; W/M/L) seen: W/M/L
- [x] The glass sits 20 pixels beside the pointer and changes side at edges (Capture/RegionOverlayForm.Paint.Annotations.cs:427; W/M/L) seen: W/M/L
- [x] Step number: click places 1, 2, 3 and so on (Capture/RegionOverlayForm.Input.cs:271; W/M/L) seen: W/L
- [x] Step number is a pill with a bold number (Capture/RegionOverlayForm.Paint.Annotations.cs:396; W/M/L) seen: W
- [x] Number is dark on light colours and white on dark ones (Capture/RegionOverlayForm.Paint.Annotations.cs:415; W/M/L) seen: W/M/L
- [x] Step size follows the line width: 0.75 thin, 1 normal, 1.6 thick (Capture/RegionOverlayForm.Paint.Annotations.cs:375; W/M/L) seen: W/M/L
- [x] Undo also puts back the next number (Capture/RegionOverlayForm.History.cs:73; W/M/L) seen: W/M/L
- [x] Deleting a step number lowers the later ones, so there is no gap (Capture/RegionOverlayForm.Selection.cs:497; W/M/L) seen: W/M/L
- [x] Copies of the same number stop that renumbering (Capture/RegionOverlayForm.Selection.cs:497; W/M/L) seen: W/M/L
- [x] Right click a step number: Higher number and Lower number, not below 1 (Capture/RegionOverlayForm.Selection.cs:592; W/M/L) seen: W/M/L
- [x] After changing a number, the next one is the highest plus 1 (Capture/RegionOverlayForm.Selection.cs:541; W/M/L) seen: W/M/L
- [x] The next number is saved with the drawing (Capture/RegionOverlayForm.Document.cs:42; W/M/L) seen: W/M/L

### Emoji
- [x] Choosing Emoji opens a list with a search box (Capture/RegionOverlayForm.Input.Helpers.cs:232; W/M/L) seen: W
- [x] Choosing Emoji again closes the list (Capture/RegionOverlayForm.Input.Helpers.cs:234; W/M/L) seen: W/M/L
- [x] List shows 8 across and 4 rows (Capture/RegionOverlayForm.cs:260; W/M/L) seen: W
- [x] Search finds other words too, like "love" for hearts (Capture/RegionOverlayForm.cs:269; W/M/L) seen: W/M/L
- [x] Emoji search box shows "Search emoji..." when empty (Capture/RegionOverlayForm.Paint.Pickers.cs:103; W/M/L) seen: W/L
- [x] Wheel scrolls the list by one row (Capture/RegionOverlayForm.Input.Tools.cs:755; W/M/L) seen: W/M/L
- [~] Emoji that are not drawn yet show a grey dot (Capture/RegionOverlayForm.Paint.Pickers.cs:143; W/M/L)
- [x] Click stamps the emoji in the middle of the pointer, again and again (Capture/RegionOverlayForm.Input.cs:116; W/M/L) seen: W/M/L
- [x] The emoji follows the pointer at 60% before the click (Capture/RegionOverlayForm.Paint.Annotations.cs:131; W/M/L) seen: W/M
- [x] Emoji starts at 32 pixels (Capture/RegionOverlayForm.cs:256; W/M/L) seen: W/M/L
- [x] Wheel changes emoji size by 4, from 16 to 128 (Capture/RegionOverlayForm.Input.Tools.cs:764; W/M/L) seen: W/M/L
- [x] Tab opens the list again (Capture/RegionOverlayForm.Input.Keyboard.cs:67; W/M/L) seen: W/M/L
- [x] Colour emoji of Windows are used (Capture/EmojiRenderer.cs:72; W) seen: W
- [-] Colour emoji of the system are used, scaled to fit (OddSnap.Desktop/Capture/EmojiRenderer.cs:28; M/L)

### Text
- [x] Click to start typing (Capture/RegionOverlayForm.Input.cs:240; W/M/L) seen: W/L
- [x] Empty text shows "Type here..." (Capture/RegionOverlayForm.Input.TextEdit.cs:80; W/M/L) seen: W/M/L
- [x] Empty text is not kept (Capture/RegionOverlayForm.Input.TextEdit.cs:21; W/M/L) seen: W/M/L
- [x] Enter finishes the text; there is one line only (Capture/RegionOverlayForm.Lifecycle.cs:320; W/M/L) seen: W/M/L
- [x] Clicking outside finishes the text (Capture/RegionOverlayForm.Input.cs:171; W/M/L) seen: W/M/L
- [x] Ctrl+A selects all the text (Capture/RegionOverlayForm.Lifecycle.cs:313; W/M/L) seen: W/M/L
- [x] Click puts the caret there; Shift and click extends the selection (Capture/RegionOverlayForm.Input.cs:147; W/M/L) seen: W/M/L
- [x] Dragging inside the text selects letters (Capture/RegionOverlayForm.Input.cs:156; W/M/L) seen: W/M/L
- [x] Double click selects a word (Capture/RegionOverlayForm.Input.Tools.cs:22; W/M/L) seen: W/M/L
- [x] Click existing text with the Text tool to edit or drag it (Capture/RegionOverlayForm.Input.cs:177; W/M/L) seen: W/M/L
- [x] Double click text with any drawing tool to edit it (Capture/RegionOverlayForm.Selection.cs:270; W/M/L) seen: W/M/L
- [x] Drag the frame around the text (10 pixels) to move it (Capture/RegionOverlayForm.Input.TextEdit.cs:220; W/M/L) seen: W/M/L
- [x] Moved text snaps to the middle of the window within 8 pixels, with guide lines (Capture/RegionOverlayForm.Input.Helpers.cs:370; W/M/L) seen: W
- [x] Drag a corner to change text size, 10 to 120 (Capture/RegionOverlayForm.Input.Tools.cs:133; W/M/L) seen: W/M/L
- [x] Text starts at size 24 (Capture/RegionOverlayForm.cs:189; W/M/L) seen: W/L
- [x] Text starts bold (Capture/RegionOverlayForm.cs:190; W/M/L) seen: W/L
- [x] Text starts with an outline (Capture/RegionOverlayForm.cs:192; W/M/L) seen: W/L
- [x] Text starts with a shadow (Capture/RegionOverlayForm.cs:193; W/M/L) seen: W/L
- [x] Text starts without a background (Capture/RegionOverlayForm.cs:194; W/M/L) seen: W/L
- [x] A small bar above the text has Bold, Italic, Outline, Shadow, Background, more, Colour, size and Font (Capture/RegionOverlayForm.TextToolbar.cs:55; W/M/L) seen: W/L
- [x] The text bar goes below the text when there is no room above (Capture/RegionOverlayForm.TextToolbar.cs:333; W/M/L) seen: W/M/L
- [x] Text bar buttons have tool tips (Capture/RegionOverlayForm.TextToolbar.cs:213; W/M/L) seen: W/M/L
- [x] − and + step through sizes 10 12 14 16 18 20 24 28 32 36 40 48 56 64 72 80 96 120 (Capture/RegionOverlayForm.TextToolbar.cs:29; W/M/L) seen: W/L
- [x] Outline can be 1 to 8 pixels, 2 to start (Capture/RegionOverlayForm.TextStylePopup.cs:175; W/M/L) seen: W/M/L
- [x] Changing the outline width turns the outline on (Capture/RegionOverlayForm.TextStylePopup.cs:186; W/M/L) seen: W/M/L
- [x] Background can be Colour, Dark or Light (Capture/RegionOverlayForm.TextStylePopup.cs:22; W/M/L) seen: W/M/L
- [x] Choosing a background style turns the background on (Capture/RegionOverlayForm.TextStylePopup.cs:148; W/M/L) seen: W/M/L
- [x] Colour background: a box in the text colour with white letters (Capture/RegionOverlayForm.Paint.Annotations.cs:319; W/M/L) seen: W/M/L
- [x] A background box takes the place of the outline (Capture/RegionOverlayForm.Paint.Annotations.cs:333; W/M/L) seen: W/M/L
- [x] With Outline on, a coloured background box gets an edge (Capture/RegionOverlayForm.Paint.Annotations.cs:329; W/M/L) seen: W/M/L
- [x] Background Dark is black, slightly see-through (Capture/RegionOverlayForm.Paint.Annotations.cs:321; W/M/L) seen: W/M/L
- [x] Background Light is white, slightly see-through (Capture/RegionOverlayForm.Paint.Annotations.cs:322; W/M/L) seen: W/M/L
- [x] Background boxes have round corners of 8 pixels (Capture/RegionOverlayForm.Paint.Annotations.cs:313; W/M/L) seen: W/M/L
- [x] Outline is black, or white around dark text (Capture/RegionOverlayForm.Paint.Annotations.cs:349; W/M/L) seen: W/M/L
- [x] Text shadow is soft (Capture/RegionOverlayForm.Paint.Annotations.cs:337; W/M/L) seen: W/M/L
- [x] Font names longer than 14 letters are cut on the button (Capture/RegionOverlayForm.TextToolbar.cs:42; W/M/L) seen: W
- [x] Font list shows 8 rows, each name in its own font (Capture/RegionOverlayForm.Paint.Pickers.cs:229; W/M/L) seen: W
- [x] Font search finds fonts that hold every typed word (Capture/RegionOverlayForm.State.cs:141; W/M/L) seen: W/M/L
- [x] Font search box shows "Search fonts..." when empty (Capture/RegionOverlayForm.Paint.Pickers.cs:185; W/M/L) seen: W/L
- [x] A star marks favourite fonts, which come first (Capture/RegionOverlayForm.State.cs:135; W/M/L) seen: W/L
- [x] The star shows on hover, filled for favourites (Capture/RegionOverlayForm.Paint.Pickers.cs:243; W/M/L) seen: W
- [x] The font in use has a coloured mark (Capture/RegionOverlayForm.Paint.Pickers.cs:221; W/M/L) seen: W
- [x] Font list scrolls by one row per wheel step (Capture/RegionOverlayForm.Input.Tools.cs:745; W/M/L) seen: W/L
- [x] Font list scrollbar can be clicked (Capture/RegionOverlayForm.Input.TextEdit.cs:298; W/M/L) seen: W/L
- [x] Clicking the star adds or removes a favourite (Capture/RegionOverlayForm.Input.TextEdit.cs:314; W/M/L) seen: W/M/L
- [x] A saved font that is missing is replaced by the standard one (Capture/RegionOverlayForm.Paint.Annotations.cs:517; W/M/L) seen: W/L
- [x] Editing a text is one undo step and keeps its order and turn (Capture/RegionOverlayForm.Input.TextEdit.cs:42; W/M/L) seen: W/M/L
- [x] Ctrl+Z while typing takes back the typed text first, then the drawings (0.11.4: finishes the text, then undoes it) (Capture/RegionOverlayForm.History.cs:58; W/M/L) seen: W

### Picking and changing drawings
- [x] Select picks the top drawing within 8 pixels (Capture/RegionOverlayForm.HitTest.cs:10; W/M/L) seen: W/M/L
- [x] Other tools pick a drawing only when right on its line or edge (5 pixels) (Capture/RegionOverlayForm.HitTest.cs:13; W/M/L) seen: W/M/L
- [x] Ctrl makes any tool pick like Select (Capture/RegionOverlayForm.Selection.cs:255; W/M/L) seen: W/M/L
- [x] Alt always draws, never picks (Capture/RegionOverlayForm.HitTest.cs:103; W/M/L) seen: W/M/L
- [x] Draw and Cut out never pick by themselves (Capture/RegionOverlayForm.HitTest.cs:103; W/M/L) seen: W/M/L
- [x] Step, emoji, magnifier and text tools pick only those kinds (Capture/RegionOverlayForm.HitTest.cs:107; W/M/L) seen: W/M/L
- [x] Inside empty shapes the smallest one is picked (Capture/RegionOverlayForm.HitTest.cs:80; W/M/L) seen: W/M/L
- [x] A new arrow, line, shape, text or box stays picked, ready to change (Capture/RegionOverlayForm.Selection.cs:91; W/M/L) seen: W/M/L
- [x] A new free line, step, emoji, magnifier or eraser box does not stay picked (Capture/RegionOverlayForm.Selection.cs:91; W/M/L) seen: W/M/L
- [x] Clicking empty space lets go of the picked drawing (Capture/RegionOverlayForm.Selection.cs:261; W/M/L) seen: W/M/L
- [x] Drag a picked drawing to move it; less than 3 pixels is only a click (Capture/RegionOverlayForm.Selection.cs:319; W/M/L) seen: W/M/L
- [x] Moved drawings snap to the middle (Capture/RegionOverlayForm.Selection.cs:322; W/M/L) seen: W/M/L
- [x] Lines, arrows and rulers have a handle at each end (Capture/RegionOverlayForm.Selection.cs:112; W/M/L) seen: W/M/L
- [x] Dragging the end of a curved arrow turns and stretches the whole curve (Capture/RegionOverlayForm.Selection.cs:379; W/M/L) seen: W/M/L
- [x] Shift while dragging an end goes in steps of 45 degrees (Capture/RegionOverlayForm.Selection.cs:366; W/M/L) seen: W/M/L
- [x] The lens shows while dragging the end of a line (Capture/RegionOverlayForm.Selection.cs:334; W/M/L) seen: W
- [x] Other drawings have four corner handles and a frame (Capture/RegionOverlayForm.Selection.cs:118; W/M/L) seen: W/M/L
- [x] The opposite corner stays still while resizing (Capture/RegionOverlayForm.Selection.cs:412; W/M/L) seen: W/M/L
- [x] Shift keeps the proportions while resizing (Capture/RegionOverlayForm.Selection.cs:411; W/M/L) seen: W/M/L
- [x] Added pictures, emoji, text, steps and magnifiers always keep their proportions (Capture/RegionOverlayForm.Selection.cs:411; W/M/L) seen: W/M/L
- [x] Nothing gets smaller than 6 pixels by a corner (Models/DrawingTurn.cs:63; W/M/L) seen: W/M/L
- [x] Text resized by a corner can be 6 to 400 (Capture/RegionOverlayForm.Selection.cs:444; W/M/L) seen: W/M/L
- [x] Emoji can shrink to 8 (Capture/RegionOverlayForm.Selection.cs:443; W/M/L) seen: W/M/L
- [x] Step numbers can be 0.4 to 12 times their size (Capture/RegionOverlayForm.Selection.cs:445; W/M/L) seen: W/M/L
- [x] Magnifiers can be 0.35 to 8 times their size (Capture/RegionOverlayForm.Selection.cs:446; W/M/L) seen: W/M/L
- [x] A handle 24 pixels above turns text, emoji, pictures, shapes, highlights and free lines (Capture/RegionOverlayForm.Selection.cs:104; W/M/L) seen: W/M/L
- [x] Blur, black out, spotlight, eraser, magnifier and steps can't be turned (Capture/RegionOverlayForm.Selection.cs:104; W/M/L) seen: W/M/L
- [x] Turning snaps within 3 degrees of straight (Models/DrawingTurn.cs:42; W/M/L) seen: W/M/L
- [x] Shift turns in steps of 15 degrees (Capture/RegionOverlayForm.Selection.cs:420; W/M/L) seen: W/M/L
- [x] A turned free line starts upright again the next time it is picked (Capture/RegionOverlayForm.Selection.cs:421; W/M/L) seen: W/M/L
- [x] The pointer shows a turn sign over the turn handle (Capture/RegionOverlayForm.Selection.cs:177; W/M/L) seen: W
- [x] Corner arrows point the right way on turned drawings (Capture/RegionOverlayForm.Selection.cs:201; W/M/L) seen: W
- [x] The pointer is a hand over something that can be picked (Capture/RegionOverlayForm.Selection.cs:234; W/M/L) seen: W
- [x] Arrow keys move the picked drawing 1 pixel, with Shift 10 (Capture/RegionOverlayForm.Selection.cs:550; W/M/L) seen: W/L
- [x] Delete or Backspace removes the picked drawing (Capture/RegionOverlayForm.Selection.cs:558; W/M/L) seen: W/M/L
- [x] Ctrl+D makes a copy 16 pixels right and down, and picks it (Capture/RegionOverlayForm.Selection.cs:518; W/M/L) seen: W/L
- [x] A hand-drawn copy gets its own wobble (Capture/RegionOverlayForm.Selection.cs:518; W/M/L) seen: W/M/L
- [x] Right click a drawing (editor only) opens its menu and picks it (Capture/RegionOverlayForm.Selection.cs:570; W/M/L) seen: W/L
- [x] Menu: Edit text, for text (Capture/RegionOverlayForm.Selection.cs:589; W/M/L) seen: W/M/L
- [x] Menu: See-through, for added pictures (Capture/RegionOverlayForm.Selection.cs:598; W/M/L) seen: W/M/L
- [x] Menu: Bring to front, when there is more than one drawing (Capture/RegionOverlayForm.Selection.cs:601; W/M/L) seen: W/M/L
- [x] Menu: Send to back, when there is more than one drawing (Capture/RegionOverlayForm.Selection.cs:602; W/M/L) seen: W/M/L
- [x] Menu: Duplicate (Ctrl+D) (Capture/RegionOverlayForm.Selection.cs:605; W/M/L) seen: W/L
- [x] Menu: Delete (Del) (Capture/RegionOverlayForm.Selection.cs:606; W/M/L) seen: W/L

### Undo and redo
- [x] Ctrl+Z undoes, also while placing emoji (Capture/RegionOverlayForm.Input.Keyboard.cs:49; W/M/L) seen: W
- [x] Ctrl+Y or Ctrl+Shift+Z redoes (Capture/RegionOverlayForm.Input.Keyboard.cs:55; W/M/L) seen: W
- [x] 200 steps are kept (Capture/RegionOverlayForm.History.cs:13; W/M/L) seen: W/L
- [x] Colour changes or arrow key moves within 1 second of each other are one undo step (Capture/RegionOverlayForm.History.cs:14; W/M/L) seen: W/M/L
- [x] A new change clears redo (Capture/RegionOverlayForm.History.cs:38; W/M/L) seen: W/M/L
- [x] Undo also takes back crop, turn, flip, resize, added pictures beside and backgrounds (Capture/RegionOverlayForm.History.cs:16; W/M/L) seen: W/M/L
- [x] Undo lets go of the picked drawing (Capture/RegionOverlayForm.History.cs:77; W/M/L) seen: W/M/L
- [x] The view fits again when undo changes the picture size (Capture/RegionOverlayForm.History.cs:79; W/M/L) seen: W/L

### Opening the editor
- [x] Double click or Edit opens a saved picture in the editor (App/App.OpenEditor.cs:36; W/M/L) seen: W
- [x] Recordings open in the recording editor, only with FFmpeg (App/App.OpenEditor.cs:31; W/M/L) seen: W
- [x] Stickers open in the sticker editor (App/App.OpenEditor.cs:28; W/M/L) seen: W
- [x] A setting opens the editor right after each capture; off by default (Models/AppSettings.cs:315; W/M/L) seen: W/M/L
- [x] Opening the same picture again brings its window to the front, also when minimised (App/App.OpenEditor.cs:60; W/M/L) seen: W/M/L
- [x] Several editors can be open at once (App/App.OpenEditor.cs:16; W/M/L) seen: W/M/L
- [x] Editing does not stop new captures (App/App.Editor.cs:48; W/M/L) seen: W/L
- [x] A picture that can't be opened shows "Edit failed" with the reason (App/App.Editor.cs:37; W/M/L) seen: W/M/L
- [x] Any picture file can be opened, asked for with a file window (App/App.OpenPicture.cs:18; W/M/L) seen: W/M/L
- [x] A picture file that is not in the history is never written over: saving makes a new capture (App/App.OpenPicture.cs:24; W/M/L) seen: W
- [x] A picture copied in another app can be opened in the editor (App/App.OpenPicture.cs:36; W/M/L) seen: W/M/L
- [x] With nothing copied it says "No image copied" (App/App.OpenPicture.cs:55; W/M/L) seen: W/M/L

### Editor window
- [x] Opens on the screen with the mouse, in the middle (App/App.Editor.cs:67; W/M/L) seen: W/M/L
- [x] Opens at most 92% wide and 94% high of the free screen (Capture/RegionOverlayForm.Editor.cs:81; W/M/L) seen: W/M/L
- [x] Starts with Arrow (Capture/RegionOverlayForm.Editor.cs:96; W/M/L) seen: W/L
- [x] Starts with Select when the picture has drawings from before (Capture/RegionOverlayForm.Document.cs:84; W/M/L) seen: W/M/L
- [x] Large pictures are shown smaller but saved at full size (Capture/RegionOverlayForm.Editor.cs:291; W/M/L) seen: W/M/L
- [x] Window is called "Edit picture" and has its own taskbar button (Capture/RegionOverlayForm.Editor.cs:128; W/M/L) seen: W/L
- [x] Window can be resized, minimised and maximised (Capture/RegionOverlayForm.Editor.cs:128; W/M/L) seen: W/M/L
- [x] Window can't be made so small that buttons are lost; the picture keeps 240 pixels (Capture/RegionOverlayForm.EditorWindow.cs:61; W/M/L) seen: W/M/L
- [~] Windows 10 gets an own title bar with minimise, maximise and close (Capture/EditorTitleBar.cs:15; W)
- [x] Title bar follows the dark theme (Capture/RegionOverlayForm.EditorWindow.cs:22; W/M/L) seen: W
- [x] Picture fits again when the window changes size, unless zoomed in (Capture/RegionOverlayForm.EditorView.cs:114; W/M/L) seen: W/M/L
- [x] Checkerboard around the picture (Capture/RegionOverlayForm.EditorView.cs:332; W/M/L) seen: W
- [x] In a high contrast theme the picture has an outline (Capture/RegionOverlayForm.EditorView.cs:341; W/M/L) seen: W
- [x] The first tool after Select is Crop (Capture/RegionOverlayForm.cs:647; W/M/L) seen: W/L
- [x] Tool order set by the user is not used in the editor (Capture/RegionOverlayForm.cs:682; W/M/L) seen: W/M/L
- [x] Esc backs out of what is open or picked, but never closes the editor (Capture/RegionOverlayForm.Editor.cs:275; W/M/L) seen: W/M/L
- [x] Closing with changes asks "Discard changes?" (App/App.Editor.cs:79; W/M/L) seen: W
- [x] Changes also count drawings, crop, turn and background (Capture/RegionOverlayForm.Editor.cs:259; W/M/L) seen: W/M/L

### Editor buttons along the bottom
- [x] Undo (Ctrl+Z) (Capture/EditorBar.cs:27; W/M/L) seen: W
- [x] Redo (Ctrl+Y) (Capture/EditorBar.cs:28; W/M/L) seen: W
- [x] Rotate or flip, opens a menu (Capture/EditorBar.cs:29; W/M/L) seen: W
- [x] Resize (Capture/EditorBar.cs:30; W/M/L) seen: W
- [x] Add a picture, opens a menu (Capture/EditorBar.cs:31; W/M/L) seen: W
- [x] Background (Ctrl+B) (Capture/EditorBar.cs:32; W/M/L) seen: W
- [x] Pin on top (Capture/EditorBar.cs:33; W/M/L) seen: W/M/L
- [x] Zoom out (Ctrl+-) (Capture/EditorBar.cs:34; W/M/L) seen: W/M/L
- [x] Zoom percent; click fits the picture to the window (Ctrl+0) (Capture/EditorBar.cs:35; W/M/L) seen: W
- [x] Zoom in (Ctrl++) (Capture/EditorBar.cs:36; W/M/L) seen: W
- [x] Copy (Ctrl+C) (Capture/EditorBar.cs:37; W/M/L) seen: W/M/L
- [x] Print (Ctrl+P) (Capture/EditorBar.cs:38; W/M/L) seen: W/L
- [x] Save as PDF (Capture/EditorBar.cs:39; W/M/L) seen: W/M/L
- [x] Save as new (Ctrl+Shift+S), only for a saved capture (Capture/EditorBar.cs:40; W/M/L) seen: W
- [x] Save (Ctrl+S) (Capture/EditorBar.cs:41; W/M/L) seen: W/M/L
- [x] Buttons are grey when they can't do anything (Capture/EditorBar.cs:58; W/M/L) seen: W/L
- [x] Buttons have tool tips with their shortcut (Capture/EditorBar.cs:169; W/M/L) seen: L
- [x] Buttons show a ring for keyboard focus (Capture/EditorBar.cs:224; W/M/L) seen: W/M/L

### Saving from the editor
- [x] Save writes over the capture it came from (App/App.Editor.cs:130; W/M/L) seen: W/M/L
- [x] Save as new keeps the old file and makes a new one (App/App.Editor.cs:130; W/M/L) seen: W/M/L
- [x] A picture from another app or a copy is always saved as a new capture (App/App.OpenPicture.cs:25; W/M/L) seen: W
- [x] The window waits while saving (Capture/RegionOverlayForm.Editor.cs:206; W/M/L) seen: W
- [x] When saving fails the window stays usable with all changes (Capture/RegionOverlayForm.Editor.cs:227; W/M/L) seen: W/M/L
- [x] After saving, the editor closes (Capture/RegionOverlayForm.Editor.cs:223; W/M/L) seen: W
- [x] After saving as new with something blacked out it asks "Delete the original too?" with Delete and Keep (App/App.Editor.cs:360; W/M/L) seen: W/M/L
- [x] That question only comes when the original is in the history (App/App.Editor.cs:358; W/M/L) seen: W
- [x] If the original can't be deleted it says "Delete failed" (App/App.Editor.cs:373; W/M/L) seen: W
- [x] Copy puts the finished picture on the clipboard and says "Copied" (App/App.Editor.cs:287; W/M/L) seen: W/M/L
- [x] A failed copy says "Copy failed" (App/App.Editor.cs:292; W/M/L) seen: W
- [x] The first file is kept, so an edit can be taken back later (App/App.Editor.cs:131; W/M/L) seen: W/M/L
- [x] The first file is not kept once something was blacked out (App/App.Editor.cs:131; W/M/L) seen: W/M/L
- [x] "Go back to original" puts the first file back and removes the drawings (App/App.Editor.cs:184; W/M/L) seen: W/M/L
- [x] A finished restore says "Original restored" (App/App.Editor.cs:200; W/M/L) seen: W/M/L
- [x] A failed restore says "Restore failed" (App/App.Editor.cs:205; W/M/L) seen: W
- [x] A new capture that has no background yet gets the automatic one on saving (App/App.Editor.cs:133; W/M/L) seen: W/M/L

### Zoom and moving around
- [x] Each zoom step is 1.25 times (Capture/RegionOverlayForm.EditorView.cs:17; W/M/L) seen: W/M/L
- [x] Zooms in up to 16 times (Capture/RegionOverlayForm.EditorView.cs:17; W/M/L) seen: W/M/L
- [x] Can't zoom out further than the whole picture (Capture/RegionOverlayForm.EditorView.cs:56; W/M/L) seen: W/M/L
- [x] Wheel zooms at the pointer (Capture/RegionOverlayForm.Input.Tools.cs:769; W/M/L) seen: W/M/L
- [x] Zoom snaps to fit when within 2% (Capture/RegionOverlayForm.EditorView.cs:57; W/M/L) seen: W
- [x] Percent is of the picture's real pixels (Capture/RegionOverlayForm.EditorView.cs:51; W/M/L) seen: W
- [x] Small pictures are never shown larger than real by fitting (Capture/RegionOverlayForm.EditorView.cs:83; W/M/L) seen: W/M/L
- [x] From 200% single pixels show with hard edges (Capture/RegionOverlayForm.EditorView.cs:309; W/M/L) seen: W/M/L
- [x] Middle button drag moves the picture when zoomed in (Capture/RegionOverlayForm.EditorView.cs:174; W/M/L) seen: W/M/L
- [x] Space and drag moves the picture when zoomed in (Capture/RegionOverlayForm.EditorView.cs:174; W/M/L) seen: W/M/L
- [x] Part of the picture always stays in view (Capture/RegionOverlayForm.EditorView.cs:102; W/M/L) seen: W/M/L
- [x] Ctrl and + − 0 zoom, also on the number pad (Capture/RegionOverlayForm.EditorView.cs:213; W/M/L) seen: W/M/L
- [x] Drawing works at any zoom, at the right place (Capture/RegionOverlayForm.EditorView.cs:41; W/M/L) seen: W/M/L

### Crop, turn, resize
- [x] Crop: drag a box with the Crop tool, more than 3 pixels (Capture/RegionOverlayForm.Editor.cs:322; W/M/L) seen: W
- [x] Crop keeps drawings that touch the box (Capture/RegionOverlayForm.Editor.cs:322; W/M/L) seen: W
- [x] Position and size of the crop are shown in the picture's own pixels (Capture/RegionOverlayForm.State.cs:102; W/M/L) seen: W
- [x] Rotate right (Ctrl+R) (Capture/RegionOverlayForm.EditorImage.cs:301; W/M/L) seen: W/M/L
- [x] Rotate left (Ctrl+Shift+R) (Capture/RegionOverlayForm.EditorImage.cs:302; W/M/L) seen: W/L
- [x] Flip sideways (Capture/RegionOverlayForm.EditorImage.cs:303; W/M/L) seen: W/L
- [x] Flip upside down (Capture/RegionOverlayForm.EditorImage.cs:304; W/M/L) seen: W/L
- [x] Text stays readable when the picture is turned or flipped, and stays inside (Capture/RegionOverlayForm.EditorImage.cs:41; W/M/L) seen: W/M/L
- [x] Added pictures turn along with the picture (Capture/RegionOverlayForm.EditorImage.cs:40; W/M/L) seen: W/M/L
- [x] Resize asks for width or height; the other follows in proportion (UI/ResizeWindow.cs:61; W/M/L) seen: W/M/L
- [x] Resize has buttons for 25, 50, 75, 100 and 200% (UI/ResizeWindow.cs:53; W/M/L) seen: W/L
- [x] The editor waits while Resize, Background or another question is open (Capture/RegionOverlayForm.EditorImage.cs:152; W/M/L) seen: W/M/L
- [x] Resize allows 1 to 16000 pixels a side (UI/ResizeWindow.cs:105; W/M/L) seen: W/M/L
- [x] Resize button is grey for sizes that are not allowed (UI/ResizeWindow.cs:101; W/M/L) seen: W/M/L
- [x] Resize starts with the width selected; Enter resizes (UI/ResizeWindow.cs:64; W/M/L) seen: W/L
- [x] Drawings grow or shrink along with the picture (Capture/RegionOverlayForm.EditorImage.cs:81; W/M/L) seen: W/M/L

### Adding a picture
- [x] Paste on top (Ctrl+V) (Capture/RegionOverlayForm.EditorImage.cs:262; W/M/L) seen: W/M/L
- [x] File on top, asks for a file (Capture/RegionOverlayForm.EditorImage.cs:263; W/M/L) seen: W/M/L
- [x] Paste beside (Capture/RegionOverlayForm.EditorImage.cs:264; W/M/L) seen: W/M/L
- [x] File beside, asks for a file (Capture/RegionOverlayForm.EditorImage.cs:265; W/M/L) seen: W/M/L
- [x] See-through makes the picked added picture 50% solid, and back (Capture/RegionOverlayForm.EditorImage.cs:272; W/M/L) seen: W/M/L
- [x] See-through is grey when no added picture is picked (Capture/RegionOverlayForm.EditorImage.cs:316; W/M/L) seen: W
- [x] Takes png, jpg, jpeg, bmp, webp and gif (Capture/RegionOverlayForm.EditorImage.cs:251; W/M/L) seen: W/M/L
- [x] On top: real size, but at most 60% of the picture, in the middle (Capture/RegionOverlayForm.EditorImage.cs:204; W/M/L) seen: W/M/L
- [x] A picture put on top is picked and Select is chosen (Capture/RegionOverlayForm.EditorImage.cs:209; W/M/L) seen: W/M/L
- [x] Beside: made as high as the picture, on the right (Capture/RegionOverlayForm.EditorImage.cs:222; W/M/L) seen: W/M/L
- [x] Beside: a white gap of a 60th of the width, at least 8 pixels (Capture/RegionOverlayForm.EditorImage.cs:222; W/M/L) seen: W/M/L
- [x] Beside: the result is cut at 16000 pixels wide (Capture/RegionOverlayForm.EditorImage.cs:223; W/M/L) seen: W/L
- [x] Drop a file on the window to add it on top; only the first of several (Capture/RegionOverlayForm.EditorImage.cs:355; W/M/L) seen: W
- [x] A file that can't be read is skipped without a message (Capture/RegionOverlayForm.EditorImage.cs:244; W/M/L) seen: W/M/L
- [x] Right click the picture: Copy, Paste on top, Print (Capture/RegionOverlayForm.EditorImage.cs:291; W/M/L) seen: W
- [x] Right click also has "Go back to original" when that is kept (Capture/RegionOverlayForm.EditorImage.cs:295; W/M/L) seen: W/M/L

### Background window
- [x] Background window shows a live preview, on a checkerboard (UI/BackdropWindow.cs:110; W/M/L) seen: W/L
- [~] Preview follows changes after 25 ms (UI/BackdropWindow.cs:32; W/M/L)
- [x] Background: Match the screenshot, colours taken from the picture (UI/BackdropWindow.cs:169; W/M/L) seen: W/M/L
- [x] Match uses a quiet blue grey for a picture without colour (Services/BackdropPainter.cs:127; W/M/L) seen: W/M/L
- [x] Match is deep behind dark pictures and light behind light ones (Services/BackdropPainter.cs:125; W/M/L) seen: W/M/L
- [x] Background: Blurred screenshot, so blurred that no text can be read (UI/BackdropWindow.cs:170; W/M/L) seen: W/M/L
- [x] Background: OddSnap blue, the default (UI/BackdropWindow.cs:171; W/M/L) seen: W/L
- [x] Background: OddSnap sunset (UI/BackdropWindow.cs:172; W/M/L) seen: W/M/L
- [x] Background: OddSnap night (UI/BackdropWindow.cs:173; W/M/L) seen: W/M/L
- [x] OddSnap backgrounds look like a selected area with a white line and four dots (Services/BackdropRenderer.cs:319; W/M/L) seen: W
- [x] That white line is left out when the shorter side is under 200 pixels (Services/BackdropRenderer.cs:317; W/M/L) seen: W
- [x] Background: six wave pictures (Services/BackdropWaves.cs:18; W/M/L) seen: W/L
- [x] Background: 14 soft colour blends, sunset to graphite (Services/BackdropRenderer.cs:16; W/M/L) seen: W/M/L
- [x] Background: five plain colours, white, cream, gray, blue, black (Services/BackdropRenderer.cs:32; W/M/L) seen: W/L
- [x] Background: Desktop wallpaper, when it can be read (UI/BackdropWindow.cs:182; W/M/L) seen: W
- [-] On a Mac the wallpaper is only asked for when it is chosen (UI/BackdropWindow.cs:183; M)
- [x] Background: No background, see-through (UI/BackdropWindow.cs:185; W/M/L) seen: W/M/L
- [x] Background: Your own colours, one to five codes with commas (UI/BackdropWindow.cs:186; W/M/L) seen: W/M/L
- [x] Own colours start as #FF8A5C, #7A5CFF (UI/BackdropWindow.cs:68; W/M/L) seen: W/M/L
- [x] Parts that are not a colour code are skipped (Services/BackdropRenderer.cs:221; W/M/L) seen: W/M/L
- [x] Background: Choose a picture (png, jpg, jpeg, bmp, webp), fills the space (UI/BackdropWindow.cs:269; W/M/L) seen: W/M/L
- [x] Cancelling that file window keeps the old background (UI/BackdropWindow.cs:210; W/M/L) seen: W/M/L
- [x] A picture that is gone is replaced by the first blend (Services/BackdropRenderer.cs:203; W/M/L) seen: W/M/L
- [x] Blends have a little noise, so no stripes show (Services/BackdropPainter.cs:105; W/M/L) seen: W
- [x] Frame: None, the default (UI/BackdropWindow.cs:227; W/M/L) seen: W/L
- [x] Frame: Glass edge (Services/BackdropFrames.cs:172; W/M/L) seen: W
- [x] Frame: White edge (Services/BackdropFrames.cs:183; W/M/L) seen: W/M/L
- [x] Frame: Stack, two more cards peek out above (Services/BackdropFrames.cs:190; W/M/L) seen: W/M/L
- [x] Frame: Windows window, a title bar with three buttons (Services/BackdropFrames.cs:82; W/M/L) seen: W/M/L
- [x] A narrow picture only gets the close button (Services/BackdropFrames.cs:90; W/M/L) seen: W/M/L
- [x] Frame: Window with dots, red, yellow and green (Services/BackdropFrames.cs:97; W/M/L) seen: W/M/L
- [x] Frame: Browser, with a tab, buttons and an address field (Services/BackdropFrames.cs:108; W/M/L) seen: W
- [x] Frame: Instant photo, with a wide edge below (Services/BackdropFrames.cs:29; W/M/L) seen: W/M/L
- [x] Window frames are dark on a dark picture and light on a light one (Services/BackdropFrames.cs:58; W/M/L) seen: W/M/L
- [x] Frame choices are shown as small pictures (UI/BackdropWindow.cs:230; W/M/L) seen: W
- [x] Shape: same as the screenshot (default), square, 16:9, 4:3, 4:5, 9:16 (UI/BackdropWindow.cs:80; W/M/L) seen: W/M/L
- [x] The background grows to the shape; the screenshot never shrinks (Services/BackdropRenderer.cs:55; W/M/L) seen: W/M/L
- [x] Placement: Center (default), Top, Bottom, Left, Right (UI/BackdropWindow.cs:84; W/M/L) seen: W/M/L
- [x] Against an edge, the picture runs off that edge without round corners there (Services/BackdropRenderer.cs:100; W/M/L) seen: W/M/L
- [x] Even margins: the same empty space on all sides; off by default (Services/BackdropBalance.cs:16; W/M/L) seen: W/M/L
- [x] Even margins only works when the edge has one colour (Services/BackdropBalance.cs:68; W/M/L) seen: W/M/L
- [x] Even margins leaves 2.5 to 6% of the longer side (Services/BackdropBalance.cs:22; W/M/L) seen: W/M/L
- [x] Space around it: 0 to 20%, default 7 (UI/BackdropWindow.cs:89; W/M/L) seen: W/M/L
- [x] Round corners: 0 to 40, default 10 (UI/BackdropWindow.cs:90; W/M/L) seen: W/M/L
- [x] Shadow: 0 to 100, default 50 (UI/BackdropWindow.cs:91; W/M/L) seen: W/M/L
- [x] A dark screenshot gets a faint light edge (Services/BackdropRenderer.cs:121; W/M/L) seen: W
- [x] "Use for every screenshot" turns the automatic background on or off (UI/BackdropWindow.cs:101; W/M/L) seen: W/M/L
- [x] A look put on one screenshot does not replace the automatic look (Models/AppSettings.cs:347; W/M/L) seen: W/M/L
- [x] The last look is remembered for next time (Models/AppSettings.cs:349; W/M/L) seen: W/M/L
- [x] "Remove background" shows when the picture has one (UI/BackdropWindow.cs:96; W/M/L) seen: W/M/L
- [x] A new background replaces the old one (Capture/RegionOverlayForm.EditorImage.cs:129; W/M/L) seen: W/M/L
- [x] Drawings stay in place and can still be changed after adding a background (Capture/RegionOverlayForm.EditorImage.cs:132; W/M/L) seen: W/M/L
- [x] Removing a background keeps the drawings (Capture/RegionOverlayForm.EditorImage.cs:124; W/M/L) seen: W/M/L
- [x] Black outs become part of the picture before the background is added (Capture/RegionOverlayForm.EditorImage.cs:129; W/M/L) seen: W/M/L
- [~] When the automatic background fails, the plain screenshot is saved (App/App.Capture.Handlers.cs:366; W/M/L)

### Saved drawings
- [x] Drawings stay changeable after saving; on by default, can be turned off (Models/AppSettings.cs:317; W/M/L) seen: W/M/L
- [x] Turning it off deletes all kept drawings (UI/Settings/SettingsWindow.Recording.cs:71; W/M/L) seen: W
- [x] Drawings, background, next step number and first file come back on reopening (Services/DrawingDocument.cs:70; W/M/L) seen: W/M/L
- [x] Pictures that were put on top can still be moved after reopening (Services/DrawingDocument.cs:45; W/M/L) seen: W/M/L
- [x] Drawings are kept apart on this computer, never inside the picture (Services/DrawingStore.cs:17; W/M/L) seen: W/L
- [x] Renaming or moving a picture does not lose its drawings (Services/DrawingStore.cs:27; W/M/L) seen: W/L
- [x] Drawings are not found when another app changed the file (Services/DrawingStore.cs:27; W/M/L) seen: W/M/L
- [x] Broken kept drawings are skipped; the finished picture still opens (Services/DrawingStore.cs:77; W/M/L) seen: W/M/L
- [x] Deleting a capture deletes its drawings (Services/HistoryService.cs:709; W/M/L) seen: W/M/L
- [x] Drawings of missing pictures are deleted after 30 days (Services/DrawingStore.cs:13; W/M/L) seen: W
- [x] Kept drawings take at most 1 GB; the oldest go first (Services/DrawingStore.cs:12; W/M/L) seen: W
- [x] Private text hidden by OddSnap is also hidden in the kept drawings (App/App.Capture.Handlers.cs:339; W/M/L) seen: W/L
- [x] Drawings are not kept when the check for private text failed (App/App.Capture.Handlers.cs:349; W/M/L) seen: W/L
- [x] Drawings made while capturing can be changed in the editor later (App/App.Capture.Handlers.cs:473; W/M/L) seen: W/M/L
- [x] A magnifier that looks outside the kept part becomes a fixed picture (Capture/RegionOverlayForm.Document.cs:114; W/M/L) seen: W/M/L

### PDF
- [x] Save as PDF asks where, with the capture's name and folder (App/App.Editor.cs:213; W/M/L) seen: W/M/L
- [x] From the preview the PDF goes next to the picture without asking (App/App.Editor.cs:252; W/M/L) seen: W/L
- [x] A PDF from the preview never replaces a file; it gets a free name (App/App.Editor.cs:252; W/M/L) seen: W/L
- [x] The PDF page is as large as the picture on a 100% screen (Services/PdfWriter.cs:23; W/M/L) seen: W/L
- [x] Pictures over 200 inches long become several pages (Services/PdfWriter.cs:20; W/M/L) seen: W/L
- [x] No quality is lost in the PDF (Services/PdfWriter.cs:100; W/M/L) seen: W/L
- [x] Text in the picture can be searched and copied in the PDF (Services/PdfWriter.cs:43; W/M/L) seen: W/L
- [~] The text is read in the language set for text reading (App/App.Startup.cs:119; W/M/L)
- [~] When the text can't be read, the PDF is made without it (Services/PdfWriter.cs:51; W/M/L)
- [x] See-through parts are white in the PDF (Services/PdfWriter.cs:159; W/M/L) seen: W/L
- [x] A finished PDF says "Saved" (App/App.Editor.cs:229; W/M/L) seen: W/L
- [x] Failure says "Save failed" with the reason (App/App.Editor.cs:234; W/M/L) seen: W

### Printing
- [x] Print opens the Windows print window in front of the editor (Services/PrintService.cs:24; W) seen: W
- [x] Print prints at real size (96 to the inch), smaller when needed, never larger (Services/PrintService.cs:74; W) seen: W
- [x] Wide pictures print sideways (Services/PrintService.cs:55; W) seen: W
- [x] Paper has margins of 0.4 inch (Services/PrintService.cs:13; W) seen: W
- [x] Very long pictures go on several sheets (Services/PrintService.cs:77; W) seen: W
- [-] Print makes a PDF and opens it in the system's viewer (OddSnap.Desktop/Services/SystemParts.cs:175; M/L)
- [-] Those PDFs are deleted after a day, at the next print (OddSnap.Desktop/Services/SystemParts.cs:168; M/L)
- [x] Failure says "Printing failed" with the reason (App/App.Editor.cs:277; W/M/L) seen: W

### Make smaller
- [x] "Make smaller" saves a copy that fits a limit (UI/ShrinkWindow.cs:15; W/M/L) seen: W/L
- [x] It shows how large the file is now (UI/ShrinkWindow.cs:43; W/M/L) seen: M/L
- [x] Buttons for 1, 5, 10, 25, 50, 100, 500 MB, only those under the size now (UI/ShrinkWindow.cs:47; W/M/L) seen: M/L
- [x] Own limit in MB, at least 0.01 and under the size now (UI/ShrinkWindow.cs:79; W/M/L) seen: W/L
- [x] Starts with the largest button up to 10 MB, or half the size (UI/ShrinkWindow.cs:64; W/M/L) seen: W/L
- [x] A picture stays PNG when that fits (Services/ImageFitter.cs:18; W/M/L) seen: W/L
- [x] Otherwise it becomes JPEG at quality 92, 85, 78, then 70 (Services/ImageFitter.cs:10; W/M/L) seen: W/L
- [x] Then it gets 20% smaller each time until it fits (Services/ImageFitter.cs:22; W/M/L) seen: W/L
- [~] It stops trying under 32 pixels, even when it does not fit (Services/ImageFitter.cs:28; W/M/L)
- [x] See-through parts turn white in the JPEG (Services/ImageFitter.cs:35; W/M/L) seen: W/L
- [x] The copy is called name-small and never replaces a file (UI/ShrinkWindow.cs:118; W/M/L) seen: W/L
- [x] Recordings lose quality first, then size, and show a percentage (UI/ShrinkWindow.cs:87; W/M/L) seen: L
- [x] Recordings need FFmpeg; it offers to install it (App/App.RecordingEditor.cs:148; W/M/L) seen: W/L
- [x] A smaller recording is added to the history and says "Recording saved" (App/App.RecordingEditor.cs:157; W/M/L) seen: W/L
- [x] Closing the window stops the work (UI/ShrinkWindow.cs:67; W/M/L) seen: W/L
- [x] An error shows in the window and it can be tried again (UI/ShrinkWindow.cs:112; W/M/L) seen: L
- [x] The smaller picture goes in the history and shows a preview (App/App.RecordingEditor.cs:137; W/M/L) seen: W/L

### Open with and Office
- [x] "Open with..." opens the app set for that file type (Services/OfficeExportService.cs:77; W) seen: W
- [x] Without a set app, Windows asks which one (Services/OfficeExportService.cs:203; W) seen: W
- [~] File types: png, jpg, jpeg, bmp, gif, mp4, webm, mkv (Services/OfficeExportService.cs:21; W)
- [x] A set app that is gone is ignored (Services/OfficeExportService.cs:86; W) seen: W
- [x] Insert into Word, PowerPoint or Excel, only the ones installed (Services/OfficeExportService.cs:40; W) seen: W
- [~] Office uses the open document, or starts a new one (Services/OfficeExportService.cs:262; W)
- [~] PowerPoint fits the picture on the slide with half an inch around (Services/OfficeExportService.cs:276; W)
- [~] Temporary files are deleted after 10 minutes, with 3 tries (Services/OfficeExportService.cs:17; W)

### Pinned captures
- [x] A capture can float above all other windows (UI/PinnedCaptureWindow.cs:42; W/M/L) seen: W
- [x] A pin has no taskbar button (UI/PinnedCaptureWindow.cs:43; W/M/L) seen: W/L
- [x] Opens in the middle of the screen with the mouse (UI/PinnedCaptureWindow.cs:110; W/M/L) seen: W/M/L
- [x] Opens at real size, or at most 90% of the screen (UI/PinnedCaptureWindow.cs:109; W/M/L) seen: W/L
- [x] Drag a pin to move it (UI/PinnedCaptureWindow.cs:151; W/M/L) seen: W/M/L
- [x] Drag an edge or corner (10 pixels) to resize; proportions stay (UI/PinnedCaptureWindow.cs:139; W/M/L) seen: W/M/L
- [x] Wheel resizes by 10% at the pointer (UI/PinnedCaptureWindow.cs:204; W/M/L) seen: W/M/L
- [x] Ctrl and wheel changes how solid it is by 10%, from 20 to 100% (UI/PinnedCaptureWindow.cs:202; W/M/L) seen: W/M/L
- [x] Smallest is 48 pixels on the short side (UI/PinnedCaptureWindow.cs:125; W/M/L) seen: W/M/L
- [x] Largest is 5 times, and never larger than the screens (UI/PinnedCaptureWindow.cs:128; W/M/L) seen: W/M/L
- [x] Close button shows when the mouse is over it, not on very small pins (UI/PinnedCaptureWindow.cs:91; W/M/L) seen: W/M/L
- [x] Esc closes it (UI/PinnedCaptureWindow.cs:213; W/M/L) seen: W/M/L
- [x] Ctrl+C copies it (UI/PinnedCaptureWindow.cs:214; W/M/L) seen: W/M/L
- [x] 0 sets the real size (UI/PinnedCaptureWindow.cs:215; W/M/L) seen: W/M/L
- [x] + and − resize it (UI/PinnedCaptureWindow.cs:216; W/M/L) seen: W/M/L
- [x] Arrow keys move it 1, with Shift 10 (UI/PinnedCaptureWindow.cs:210; W/M/L) seen: W/M/L
- [x] Right click: Copy (UI/PinnedCaptureWindow.cs:244; W/M/L) seen: W/L
- [x] Right click: Edit, opens the editor and closes the pin (UI/PinnedCaptureWindow.cs:245; W/M/L) seen: W/M/L
- [x] Editing a pin whose file is gone edits the shown picture (UI/PinnedCaptureWindow.cs:250; W/M/L) seen: W/M/L
- [x] Right click: Print (UI/PinnedCaptureWindow.cs:253; W/M/L) seen: W/L
- [x] Right click: Actual size (UI/PinnedCaptureWindow.cs:254; W/M/L) seen: W/L
- [x] Right click: Opacity 100, 75, 50 or 25% (UI/PinnedCaptureWindow.cs:256; W/M/L) seen: W
- [x] Right click: Close (UI/PinnedCaptureWindow.cs:265; W/M/L) seen: W/L
- [x] Right click: Close all pinned captures (UI/PinnedCaptureWindow.cs:266; W/M/L) seen: W/L
- [-] A pin has a shadow (UI/PinnedCaptureWindow.cs:79; M/L)
- [x] A pin keeps sharp real pixels when moved to a screen with another scale (UI/PinnedCaptureWindow.cs:83; W/M/L) seen: W
- [x] A shortcut pins the last capture (App/App.Pin.cs:32; W/M/L) seen: W/M/L
- [x] With no capture yet it says "Nothing to pin yet" and offers to take one (App/App.Pin.cs:37; W/M/L) seen: W/M/L
- [x] Any picture file can be pinned (App/App.OpenPicture.cs:28; W/M/L) seen: W/L
- [x] Editing such a pin never writes over its file, unless it is in the history (App/App.OpenPicture.cs:33; W/M/L) seen: W/M/L
- [x] A copied picture can be pinned (App/App.OpenPicture.cs:42; W/M/L) seen: W/L
- [x] A picture that can't be opened says "Pin failed" (App/App.Pin.cs:20; W/M/L) seen: W/M/L

### Making stickers
- [x] Sticker capture cuts the subject out of its background (Services/StickerService.cs:76; W/M/L) seen: W
- [x] Ways: on this computer (default), Remove.bg, Photoroom or none (Services/StickerService.cs:33; W/M/L) seen: W
- [x] Missing setup shows a message with a button to the sticker settings (App/App.Capture.cs:758; W/M/L) seen: W/M/L
- [x] "Processing, please wait..." shows meanwhile (App/App.Capture.cs:762; W/M/L) seen: W/L
- [x] A failure says "Sticker failed" (App/App.Capture.cs:773; W/M/L) seen: W/L
- [x] Remove.bg needs an own API key (Services/StickerService.cs:89; W/M/L) seen: W/L
- [x] Photoroom needs an own API key (Services/StickerService.cs:117; W/M/L) seen: W/L
- [x] Online services get 120 seconds (Services/StickerService.cs:64; W/M/L) seen: W
- [x] Online answers over 64 MB are refused (Services/StickerService.cs:60; W/M/L) seen: W/L
- [x] Five models: BRIA RMBG, U2Netp, U2Net, BiRefNet Lite, ISNet (Services/LocalStickerEngineService.cs:12; W/M/L) seen: W
- [x] U2Netp (fastest) is the default model (Services/StickerService.cs:37; W/M/L)
- [x] Models run inside OddSnap, with nothing to install, on 64-bit Intel, AMD and ARM (Services/StickerModel.cs:39; W/M/L) seen: W
- [x] A model is downloaded once, with a percentage (Services/StickerModel.cs:66; W/M/L) seen: W
- [x] An incomplete model download is thrown away with a message (BRIA is not checked) (Services/StickerModel.cs:76; W/M/L) seen: W
- [x] Models from the rembg program are found and used too (Services/RembgRuntimeService.cs:17; W/M/L) seen: W
- [x] Models can be removed again (Services/RembgRuntimeService.cs:38; W/M/L) seen: W/L
- [x] Graphics card option installs its own Python and rembg (Services/RembgRuntimeService.cs:106; W/M/L) seen: W
- [x] Graphics card uses BiRefNet Lite by default (Services/StickerService.cs:38; W/M/L) seen: W
- [x] When the graphics card fails, the processor does it (Services/StickerService.cs:167; W/M/L) seen: W
- [x] Cut-away parts keep nothing of the old background (Services/StickerModel.cs:216; W/M/L) seen: W
- [x] Outline option: white, 3 pixels; off by default (Services/LocalStickerEngineService.cs:92; W/M/L) seen: W
- [x] Shadow option: soft, down and right; off by default (Services/LocalStickerEngineService.cs:84; W/M/L) seen: W
- [x] Online stickers do not get the outline or shadow when made (App/App.Capture.cs:767; W/M/L) seen: W/L
- [x] The sticker grows by 18 pixels a side for the shadow and 4 for the outline (Services/LocalStickerEngineService.cs:79; W/M/L) seen: W/L
- [x] Stickers are saved as PNG, with _sticker in the name (App/App.Capture.Handlers.cs:167; W/M/L) seen: W/L
- [x] Stickers are copied, previewed and uploaded like screenshots (App/App.Capture.Handlers.cs:201; W/M/L) seen: W/L

### Sticker editor
- [x] Shows the sticker on a checkerboard, with the cut-away part faint (UI/StickerCanvas.cs:144; W/M/L) seen: W/L
- [x] Bring back (B): paint parts of the picture back (UI/StickerEditorWindow.cs:57; W/M/L) seen: W/L
- [x] Erase (E): paint parts away (UI/StickerEditorWindow.cs:58; W/M/L) seen: W/L
- [x] Starts with Bring back (UI/StickerEditorWindow.cs:120; W/M/L) seen: W/L
- [x] The right button does the other one (UI/StickerCanvas.cs:182; W/M/L) seen: W/L
- [x] Brush circle is green to bring back and red to erase (UI/StickerCanvas.cs:164; W/M/L) seen: W/L
- [x] Brush has a soft edge (Services/StickerDocument.cs:64; W/M/L) seen: W/L
- [x] Brush size 6 to 240, 44 to start (UI/StickerEditorWindow.cs:19; W/M/L) seen: W/L
- [x] Ctrl and wheel changes the brush by 15% (UI/StickerCanvas.cs:261; W/M/L) seen: W/L
- [x] [ and ] change the brush by 20% (UI/StickerEditorWindow.cs:173; W/M/L) seen: W/L
- [x] Zooming in makes the brush finer (UI/StickerCanvas.cs:253; W/M/L) seen: W/L
- [x] Wheel zooms by 1.2 at the pointer, up to 12 times (UI/StickerCanvas.cs:263; W/M/L) seen: W/L
- [x] Middle button drag moves around (UI/StickerCanvas.cs:175; W/M/L) seen: W/L
- [x] Space and drag moves around (UI/StickerCanvas.cs:175; W/M/L) seen: W/L
- [x] Ctrl+0 or the button fits it to the window (UI/StickerEditorWindow.cs:71; W/M/L) seen: W/L
- [x] Ctrl+Z undoes a stroke, up to 60 (UI/StickerCanvas.cs:24; W/M/L) seen: W/L
- [x] Ctrl+Y or Ctrl+Shift+Z redoes (UI/StickerEditorWindow.cs:165; W/M/L) seen: W/L
- [x] Outline switch, can be changed later (UI/StickerEditorWindow.cs:90; W/M/L) seen: W/L
- [x] Shadow switch, can be changed later (UI/StickerEditorWindow.cs:91; W/M/L) seen: W/L
- [x] Outline and shadow show again after the brush is lifted (UI/StickerCanvas.cs:149; W/M/L) seen: W
- [x] Stickers without their picture can only be erased, with a note (UI/StickerEditorWindow.cs:95; W/M/L) seen: W/L
- [x] Save (Ctrl+S) replaces the sticker (UI/StickerEditorWindow.cs:84; W/M/L) seen: W/L
- [x] Save as new (Ctrl+Shift+S) keeps the old one (UI/StickerEditorWindow.cs:85; W/M/L) seen: W/L
- [x] Save is grey until something changed (UI/StickerEditorWindow.cs:156; W/M/L) seen: W/L
- [x] A sticker file that is not PNG is always saved as new (App/App.OpenEditor.cs:122; W/M/L) seen: W/L
- [x] After saving it is copied and previewed (App/App.OpenEditor.cs:135; W/M/L) seen: W/L
- [x] A failed save says "Save failed" (App/App.OpenEditor.cs:141; W/M/L) seen: W/L
- [x] Closing with changes asks to discard (UI/StickerEditorWindow.cs:119; W/M/L) seen: W/L
- [x] Opening the same sticker again brings its window to the front (App/App.OpenEditor.cs:84; W/M/L) seen: W/L
- [x] The picture a sticker was cut from is kept on this computer only (Services/DrawingStore.cs:43; W/M/L) seen: W
- [x] A cutout with another shape than the picture can't be brought back, only erased (Services/StickerDocument.cs:43; W/M/L) seen: W

### Picking a colour from the screen
- [x] A round lens of 112 pixels follows the pointer (Capture/PickerMagnifierForm.cs:12; W/M/L) seen: L
- [x] The lens shows the colour as a code and as red, green, blue (Capture/PickerMagnifierForm.cs:179; W/M/L) seen: W/L
- [x] A click gives the colour under the pointer as RRGGBB (Capture/RegionOverlayForm.Input.cs:199; W/M/L) seen: W/L
- [x] Outside the screen counts as black (Capture/ScreenshotPixelSampler.cs:9; W/M/L) seen: M/L

## 4. Preview, saving, history, uploads

### Preview: where and how long
- [x] A preview shows after a capture, on the screen where the mouse is (UI/ToastWindow.xaml.cs:2098; W/M/L) seen: W/M
- [x] It sits 8 px from the screen edge (UI/ToastWindow.Static.cs:272; W/M/L) seen: W
- [x] Corner choice: bottom right (default) (UI/PopupWindowHelper.cs:27; W/M/L)
- [x] Corner choice: bottom left (UI/PopupWindowHelper.cs:21; W/M/L) seen: W/M/L
- [x] Corner choice: top left (UI/PopupWindowHelper.cs:23; W/M/L) seen: W/M/L
- [x] Corner choice: top right (UI/PopupWindowHelper.cs:25; W/M/L) seen: W/M/L
- [x] It stays 4 seconds by default (Models/AppSettings.cs:144; W/M/L) seen: W/L
- [x] Time can be set from 1 to 10 seconds; other values are pulled into that range (UI/ToastWindow.Static.cs:20; W/M/L) seen: W/L
- [x] A message with an action button stays at least 10 seconds (UI/ToastWindow.xaml.cs:58; W/M/L) seen: W/M/L
- [x] Pointing at it pauses the clock (UI/ToastWindow.xaml.cs:172; W/M/L) seen: W/M/L
- [x] When the mouse leaves, it goes on with the time that was left (UI/ToastWindow.xaml.cs:192; W/M/L) seen: W/M/L
- [x] Pointing at it while it is closing brings it back (UI/ToastWindow.xaml.cs:2339; W/M/L) seen: W/L
- [x] A preview brought back that way closes when the mouse leaves (UI/ToastWindow.xaml.cs:186; W/M/L) seen: W/L
- [~] The time starts only after the preview is really drawn (UI/ToastWindow.xaml.cs:2160; W/M/L)
- [x] It never takes the keyboard from the app in use (UI/PopupWindowHelper.Windows.cs:9; W) seen: W
- [x] It is always on top and not in the taskbar (UI/ToastWindow.xaml:7; W/M/L) seen: W/L
- [x] It fades in: 140 ms, or 100 ms when only its text is swapped (UI/ToastWindow.xaml.cs:2269; W/M/L) seen: W
- [x] Fade-out can be turned on; it is off by default (Models/AppSettings.cs:295; W/M/L) seen: W
- [x] Fade-out length is 1 to 10 seconds, 1 by default (UI/ToastWindow.Static.cs:33; W/M/L) seen: W/L
- [x] Without fade-out it slides away in 150 ms (UI/ToastWindow.xaml.cs:2377; W/M/L) seen: W/M/L
- [x] It slides off to its own side, or up for the top corners (UI/ToastWindow.xaml.cs:2592; W/M/L) seen: W/M/L
- [x] If another screen is in the way it moves only 40 px and fades (UI/ToastWindow.xaml.cs:2430; W/M/L) seen: W
- [x] It moves to the right spot again when the scaling of the screen changes (UI/ToastWindow.xaml.cs:201; W/M/L) seen: W/L
- [~] A preview can be made ready while the area is still being chosen, so it shows faster (App/App.Toast.Windows.cs:10; W)
- [~] None is made ready when the editor will open or the preview is off (App/App.Toast.Windows.cs:13; W)
- [~] The ready one is dropped when look, scale or language changes (UI/ToastWindow.Spare.cs:64; W/M/L)
- [~] If the window can't be made, the message is skipped and the app goes on (UI/ToastWindow.Static.cs:82; W/M/L)
- [~] A message with no text, picture or color is not shown (UI/ToastWindow.Static.cs:46; W/M/L)

### Preview: several at once
- [x] A new preview replaces the current one unless that is kept open (UI/ToastWindow.Static.cs:196; W/M/L) seen: W/M/L
- [x] Previews that are kept open stay, and new ones go beyond them (UI/ToastWindow.Static.cs:204; W/M/L) seen: W/M/L
- [x] There is 8 px between them (UI/ToastWindow.Static.cs:17; W/M/L) seen: W/M/L
- [x] Each screen and corner has its own stack (UI/ToastWindow.Static.cs:262; W/M/L) seen: W
- [x] When there is no room left, the oldest kept-open ones close first (UI/ToastWindow.Static.cs:212; W/M/L) seen: W/M/L
- [x] When one closes, the others move up to fill the gap (UI/ToastWindow.Static.cs:245; W/M/L) seen: W/M/L
- [x] A text message changes the text of the one that is open instead of opening a new one, if both have the same kind (UI/ToastWindow.xaml.cs:255; W/M/L) seen: W

### Preview: size and text
- [x] The picture is at most 332 x 220 (UI/ToastWindow.xaml.cs:78; W/M/L) seen: W/L
- [x] It is at least 140 x 56 (UI/ToastWindow.xaml.cs:80; W/M/L) seen: W/L
- [x] Small pictures are enlarged at most 2 times (UI/ToastWindow.xaml.cs:84; W/M/L) seen: W/L
- [x] The shape of the picture is kept (UI/ToastWindow.xaml.cs:90; W/M/L) seen: W/L
- [x] It is at least 152 wide and 100 high so buttons fit; smaller pictures get a frame (UI/ToastWindow.xaml.cs:82; W/M/L) seen: W/L
- [x] It gets wider when many buttons share a row, so they never overlap (Helpers/ToastButtonLayout.cs:75; W/M/L) seen: W/M/L
- [-] Large pictures are shown from a reduced copy of at most 996 x 660, to save memory (UI/ToastWindow.Static.cs:275; W/M/L) **Not taken over:** the preview shares the one picture with its buttons, so there is no second copy
- [x] A preview with title text has a picture 200 to 340 wide and 80 to 200 high (UI/ToastWindow.xaml.cs:433; W/M/L) seen: W
- [x] A message can have a small picture beside the text: 44 x 44, or 72 to 112 x 40 for wide ones (UI/ToastWindow.xaml.cs:481; W/M/L) seen: W
- [x] A picked color shows as a 28 x 28 swatch in the message (UI/ToastWindow.xaml:188; W/M/L) seen: W
- [x] Errors and warnings have their own icon (UI/ToastWindow.xaml.cs:244; W/M/L) seen: W
- [~] Titles are cut at 140 characters (UI/ToastSpec.cs:11; W/M/L)
- [~] Texts are cut at 900 characters, with "Details shortened." (UI/ToastSpec.cs:12; W/M/L)
- [x] A title shows 2 lines and a text 5 lines, then dots; the whole text is in the tooltip (UI/ToastWindow.xaml:197; W/M/L) seen: W
- [x] A message can have one action button; it closes the message and then runs (UI/ToastWindow.xaml.cs:721; W/M/L) seen: W/M/L

### Preview: sounds
- [x] A message plays the capture sound (UI/ToastWindow.Static.cs:58; W/M/L) seen: L
- [x] An error plays the error sound (UI/ToastWindow.Static.cs:56; W/M/L) seen: L
- [x] Upload and AI messages are silent (App/App.Upload.cs:133; W/M/L) seen: L

### Preview: buttons
- [x] Buttons are 32 x 32 and show while the mouse is on the preview, with a 150 ms fade (UI/ToastWindow.xaml.cs:1705; W/M/L) seen: W
- [x] On a kept-open preview the Keep open button stays visible at 70% when the mouse is away (UI/ToastWindow.xaml.cs:180; W/M/L) seen: W/M/L
- [x] There are 10 spots: 5 at the top and 5 at the bottom (Helpers/ToastButtonLayout.cs:59; W/M/L) seen: W/M/L
- [x] The outer spots are 8 px in, the inner ones 48 px in (Helpers/ToastButtonLayout.cs:57; W/M/L) seen: W/M/L
- [x] Close: on by default, top right (Models/AppSettings.cs:154; W/M/L) seen: W/L
- [x] Keep open: on by default, top left (Models/AppSettings.cs:156; W/M/L) seen: W/L
- [x] Save: on by default, bottom right (Models/AppSettings.cs:158; W/M/L) seen: W/L
- [x] Copy: off by default, bottom inner left (Models/AppSettings.cs:160; W/M/L) seen: W/M/L
- [x] Open with / Office: off by default, top inner left (Models/AppSettings.cs:162; W/M/L) seen: W/M/L
- [x] AI: on by default, bottom left (Models/AppSettings.cs:164; W/M/L) seen: W/L
- [x] Delete: off by default, top inner right (Models/AppSettings.cs:166; W/M/L) seen: W/M/L
- [x] Share: on by default, bottom inner right (Models/AppSettings.cs:168; W/M) seen: W
- [x] Edit: off by default, bottom center (Models/AppSettings.cs:170; W/M/L) seen: W/M/L
- [x] Pin on top: on by default, top center (Models/AppSettings.cs:172; W/M/L) seen: W/L
- [x] Seven extra buttons are off until added: Upload, Show in folder, Copy text, Print, Make smaller, Copy file path, Save as PDF (Helpers/ToastButtonLayout.cs:31; W/M/L) seen: W/L
- [x] The Share button is hidden on Linux (OddSnap.Desktop/Services/ShareService.cs:6; L) seen: L
- [x] The AI button only shows for a saved capture (UI/ToastWindow.xaml.cs:1520; W/M/L) seen: W/L
- [x] Pin on top is not there for recordings (UI/ToastWindow.xaml.cs:631; W/M/L) seen: W
- [x] Delete only shows while the file is on disk (UI/ToastWindow.xaml.cs:633; W/M/L) seen: W/M/L
- [x] Upload, Show in folder, Make smaller and Copy file path need a saved file (UI/ToastWindow.ExtraButtons.cs:46; W/M/L) seen: W/L
- [x] Copy text, Print and Save as PDF are not there for recordings (UI/ToastWindow.ExtraButtons.cs:47; W/M/L) seen: W
- [x] Every button works with Enter and Space (UI/ToastWindow.xaml.cs:854; W/M/L) seen: W
- [x] Every button has a tooltip and a name for screen readers (UI/ToastWindow.xaml.cs:673; W/M/L) seen: W/M
- [x] Text messages have their own X, if the Close button is on (UI/ToastWindow.xaml.cs:615; W/M/L) seen: W/M/L
- [x] A changed button layout applies at once to open previews (UI/ToastWindow.Static.cs:21; W/M/L) seen: W/L

### Preview: what the buttons do
- [x] Close closes it, also when kept open (UI/ToastWindow.xaml.cs:863; W/M/L) seen: W/M/L
- [x] Keep open stops the clock; pressing it again starts the full time (UI/ToastWindow.xaml.cs:1679; W/M/L) seen: W/M/L
- [x] Previews can be kept open automatically; off by default (Models/AppSettings.cs:297; W/M/L) seen: W/M/L
- [x] Save asks where to save, and the preview stays open meanwhile (UI/ToastWindow.xaml.cs:885; W/M/L) seen: W/M/L
- [x] The save window suggests the file name, or screenshot.png when there is none (UI/ToastWindow.xaml.cs:900; W/M/L) seen: W
- [x] It offers PNG, JPEG, WebP, BMP and PDF, starting on the type the capture has (UI/ToastWindow.xaml.cs:966; W/M/L) seen: W
- [x] JPEG saved here has quality 92 (UI/ToastWindow.xaml.cs:925; W/M/L) seen: W
- [x] An unknown file ending is saved as PNG (UI/ToastWindow.xaml.cs:920; W/M/L) seen: W/L
- [x] A recording is copied as it is, and only its own type is offered (UI/ToastWindow.xaml.cs:964; W/M/L) seen: W
- [x] Saving a recording onto itself does nothing (UI/ToastWindow.xaml.cs:915; W/M/L) seen: W
- [x] After saving, a "Saved" message shows the file name (UI/ToastWindow.xaml.cs:931; W/M/L) seen: W/L
- [x] A failed save shows why and says to choose another folder (UI/ToastWindow.xaml.cs:939; W/M/L) seen: W/L
- [x] Copy copies the picture (UI/ToastWindow.xaml.cs:812; W/M/L) seen: W/M/L
- [x] After copying, the button shows a tick, or a warning when it failed, for 1.4 seconds (UI/ToastWindow.xaml.cs:831; W/M/L) seen: W
- [x] The preview can close after copying; off by default (Models/AppSettings.cs:302; W/M/L) seen: W/M/L
- [x] Edit opens the editor and closes the preview (UI/ToastWindow.xaml.cs:1032; W/M/L) seen: W/M/L
- [x] On a recording the Edit button is for cutting it (UI/ToastWindow.xaml.cs:685; W/M/L) seen: W
- [x] Pin on top keeps the capture as a window above others and closes the preview (UI/ToastWindow.xaml.cs:1004; W/M/L) seen: W/M/L
- [x] Share opens the Windows share window (UI/ToastWindow.xaml.cs:1060; W) seen: W
- [-] Share opens the Mac share menu (OddSnap.Desktop/Services/ShareService.cs:8; M)
- [x] Sharing an unsaved capture first makes a temporary PNG (UI/ToastWindow.xaml.cs:1349; W/M/L) seen: W
- [x] The Open with menu starts with "Open with..." (UI/ToastWindow.xaml.cs:1214; W/M/L) seen: W/L
- [x] It uses the app chosen in Settings for that file type (UI/ToastWindow.xaml.cs:1274; W/M/L) seen: W/L
- [x] Without a chosen app Windows asks which one to use (UI/ToastWindow.xaml.cs:1251; W) seen: W
- [-] Without a chosen app the file goes to the system's own app for it (Services/OfficeExportService.cs:216; M/L)
- [x] A chosen app that is gone from disk is ignored (Services/OfficeExportService.cs:86; W/M/L) seen: W/L
- [x] "Insert into Word", "PowerPoint" and "Excel" are there only if installed (UI/ToastWindow.xaml.cs:1153; W) seen: W
- [~] The picture goes into the open document, or a new one if none is open (Services/OfficeExportService.cs:262; W)
- [~] In PowerPoint it is fitted on the slide with a 36 point margin (Services/OfficeExportService.cs:276; W)
- [x] The menu closes with Escape (UI/ToastWindow.xaml.cs:1145; W/M/L) seen: W/L
- [x] The menu closes with a click outside (UI/ToastWindow.xaml.cs:1193; W/M/L) seen: W/L
- [x] The preview stays open while the menu is open (UI/ToastWindow.xaml.cs:1120; W/M/L) seen: W/L
- [~] A temporary file made for another app is deleted after 10 minutes, with 3 tries (Services/OfficeExportService.cs:17; W/M/L)
- [x] Delete moves the file to the Recycle Bin (UI/ToastWindow.xaml.cs:1660; W) seen: W
- [x] On a drive without a Recycle Bin, Delete removes the file for good (Services/RecordingDeletion.cs:47; W) seen: W
- [-] On Mac and Linux, Delete removes the file for good: the check for a bin only knows Windows drives (Services/RecordingDeletion.cs:52; M/L)
- [x] After Delete the preview closes, and a message says it was deleted (UI/ToastWindow.xaml.cs:1634; W/M/L) seen: W/M/L
- [x] Upload uploads the file and closes the preview (UI/ToastWindow.ExtraButtons.cs:58; W/M/L) seen: L
- [x] Show in folder opens the folder with the file selected (UI/ToastWindow.ExtraButtons.cs:63; W/M/L) seen: L
- [x] Copy text reads the text in the full-size picture (UI/ToastWindow.ExtraButtons.cs:66; W/M/L) seen: W/L
- [x] Print prints the full-size picture (UI/ToastWindow.ExtraButtons.cs:69; W/M/L) seen: W/L
- [x] Save as PDF puts a PDF next to the picture without asking (App/App.Editor.cs:252; W/M/L) seen: W/M/L
- [x] An existing PDF is not overwritten; the new one gets a number (App/App.Editor.cs:252; W/M/L) seen: W/L
- [x] Save as PDF for an unsaved picture uses the normal folder and file name (App/App.Editor.cs:247; W/M/L) seen: W/L
- [x] Make smaller asks for a size and closes the preview (UI/ToastWindow.ExtraButtons.cs:75; W/M/L) seen: W/L
- [x] Copy file path copies it and shows "Path copied" (UI/ToastWindow.ExtraButtons.cs:82; W/M/L) seen: W/M/L
- [x] Extra buttons use the full-size file, not the reduced preview (UI/ToastWindow.ExtraButtons.cs:99; W/M/L) seen: W/L

### Preview: click and drag
- [x] A click opens the folder with the file selected (UI/ToastWindow.xaml.cs:1870; W/M/L) seen: L
- [x] A click opens the linked page instead, if the message has one (UI/ToastWindow.xaml.cs:1839; W/M/L) seen: W
- [x] If the page can't be opened, the folder opens instead (UI/ToastWindow.xaml.cs:1854; W/M/L) seen: W
- [x] A click when the file is gone shows a "missing" message (UI/ToastWindow.xaml.cs:1876; W/M/L) seen: W/M/L
- [x] A click without any file closes the preview (UI/ToastWindow.xaml.cs:1880; W/M/L) seen: W/M/L
- [x] Dragging more than 5 px takes the file out into another app, as a copy (UI/ToastWindow.xaml.cs:1747; W/M/L) seen: W/L
- [x] While dragging, the preview shrinks to 96% and gets lighter (UI/ToastWindow.xaml.cs:1883; W/M/L) seen: W
- [x] After the drop the preview closes (UI/ToastWindow.xaml.cs:1792; W/M/L) seen: W/L
- [x] A kept-open preview stays, so it can be dropped in several apps (UI/ToastWindow.xaml.cs:1789; W/M/L) seen: W/L
- [x] A cancelled drag puts it back (UI/ToastWindow.xaml.cs:1784; W/M/L) seen: W/L
- [x] An unsaved picture is dragged as a temporary PNG (UI/ToastWindow.xaml.cs:2000; W/M/L) seen: W/L
- [x] Pictures over 4 megapixels prepare that file in the background and may ask to try again in a moment (UI/ToastWindow.xaml.cs:21; W/M/L) seen: W
- [x] The temporary file is deleted when the preview closes (UI/ToastWindow.xaml.cs:2568; W/M/L) seen: W/L
- [x] A failed drag shows an error message (UI/ToastWindow.xaml.cs:1797; W/M/L) seen: W

### Preview: choosing the buttons (Settings)
- [x] A picture of the preview shows every button in its spot (UI/Settings/SettingsWindow.Toast.cs:43; W/M/L) seen: W/L
- [x] Buttons can be dragged to another spot; it starts after 2 px (UI/Settings/SettingsWindow.Toast.cs:586; W/M/L) seen: W/L
- [x] A click picks a button up, and a click on a spot puts it there (UI/Settings/SettingsWindow.Toast.cs:199; W/M/L) seen: W/L
- [x] Enter or Space does the same with the keyboard (UI/Settings/SettingsWindow.Toast.cs:622; W/M/L) seen: W/L
- [x] Free spots only show while a button is being moved (UI/Settings/SettingsWindow.Toast.cs:144; W/M/L) seen: W/L
- [x] Dropping a button on another one makes them trade places (Helpers/ToastButtonLayout.cs:153; W/M/L) seen: W/L
- [x] A button from the shelf that lands on a taken spot moves the other to a free spot (Helpers/ToastButtonLayout.cs:155; W/M/L) seen: W/L
- [x] If there is no free spot, the other button is hidden (Helpers/ToastButtonLayout.cs:158; W/M/L) seen: W/L
- [x] Dropping a button on the shelf takes it off the preview (UI/Settings/SettingsWindow.Toast.cs:484; W/M/L) seen: W/L
- [x] The shelf lists every button that is off (UI/Settings/SettingsWindow.Toast.cs:396; W/M/L) seen: W/L
- [x] A reset button brings back the standard layout (UI/Settings/SettingsWindow.Toast.cs:344; W/M/L) seen: W/L
- [~] A button turned on again whose spot is taken goes to a free one (Helpers/ToastButtonLayout.cs:121; W/M/L)
- [x] Broken or doubled extra buttons in the settings file are dropped (Helpers/ToastButtonLayout.cs:197; W/M/L) seen: W/L

### After a capture
- [x] Default: show the preview and copy (Models/AppSettings.cs:230; W/M/L) seen: W/L
- [x] Copy only (App/App.Capture.Handlers.cs:526; W/M/L) seen: W/M/L
- [x] Preview only (App/App.Capture.Handlers.cs:532; W/M/L) seen: W
- [x] Neither (Models/AppSettings.cs:8; W/M/L) seen: W/M/L
- [x] If nothing was saved and nothing was copied, the preview shows anyway (App/App.Capture.Handlers.cs:529; W/M/L) seen: W/M/L
- [x] Opening the folder after each capture can be turned on; off by default (Models/AppSettings.cs:201; W/M/L) seen: L
- [x] Opening the editor right after a capture can be turned on; off by default (Models/AppSettings.cs:315; W/M/L) seen: W
- [x] When the capture will be uploaded, the upload result shows instead of the preview (App/App.Capture.Handlers.cs:117; W/M/L) seen: W/L
- [x] If saving failed, the preview stays open with an error, so nothing is lost (App/App.Capture.Handlers.cs:128; W/M/L) seen: W/M/L
- [x] A capture that is only copied is not saved and not put in history (App/App.Capture.Handlers.cs:49; W/M/L) seen: W/L
- [x] If private words could not be checked, the capture is not uploaded and a message says so (App/App.Capture.Handlers.cs:99; W/M/L) seen: L
- [x] A sticker with the preview off shows "Sticker copied" or "Sticker ready" (App/App.Capture.Handlers.cs:224; W/M/L) seen: W/L
- [x] A finished recording is copied as a file (App/App.Capture.cs:232; W/M/L) seen: W
- [x] A finished recording shows its first picture with "GIF recorded" or "Video recorded" (App/App.Capture.cs:249; W/M/L) seen: W/M
- [~] Without a first picture the message shows type, name and size (App/App.Capture.cs:264; W/M/L)
- [x] If a recording can't be copied, the message says it was saved but not copied (App/App.Capture.cs:263; W/M/L) seen: W
- [x] A failed copy shows an error, and saving goes on (App/App.Capture.Handlers.cs:579; W/M/L) seen: W

### Saving
- [x] Captures are saved to a file by default; this can be turned off (Models/AppSettings.cs:232; W/M/L) seen: W/M/L
- [x] The folder is OddSnap in Pictures (Services/AppStoragePaths.cs:41; W/M/L) seen: W
- [x] A portable copy saves in its own Screenshots folder (Services/AppStoragePaths.cs:40; W/M/L) seen: W
- [x] Videos go in a Videos folder inside it, GIFs do not (App/App.Capture.cs:91; W/M/L) seen: W/M
- [x] A folder per month like 2026-12 is used by default (Models/AppSettings.cs:238; W/M/L)
- [x] The month folder name is year-month (Helpers/CaptureSavePath.cs:33; W/M/L) seen: W/M/L
- [x] A name that is taken gets " (2)", " (3)" and so on up to 9999 (Helpers/CaptureSavePath.cs:39; W/M/L) seen: W/M/L
- [x] After that a random name is used (Helpers/CaptureSavePath.cs:54; W/M/L) seen: W
- [x] A missing folder is made (Services/CaptureOutputService.cs:80; W/M/L) seen: W/L
- [x] Asking for the file name each time can be turned on; off by default (Models/AppSettings.cs:233; W/M/L) seen: W
- [x] Cancelling that window cancels the capture (App/App.Capture.Handlers.cs:277; W/M/L) seen: W
- [x] The type picked in that window wins over the setting (App/App.Capture.Handlers.cs:315; W/M/L) seen: W/L
- [x] It asks before overwriting (App/App.Upload.cs:409; W/M/L) seen: W/L
- [x] The file is written beside the old one and then swapped, so a crash never leaves half a file (Services/CaptureOutputService.cs:153; W/M/L) seen: W
- [~] If swapping fails, it writes directly, but only when there was no old file (Services/CaptureOutputService.cs:163; W/M/L)
- [x] A full disk or missing folder shows "Save failed" with the reason (App/App.Capture.Handlers.cs:593; W/M/L) seen: W
- [x] A failed path or folder shows an error that says to choose another folder (App/App.Capture.Handlers.cs:290; W/M/L) seen: W
- [x] With saving off but history on, history keeps its own copy (App/App.Capture.Handlers.cs:443; W/M/L) seen: W/M/L

### File types and size
- [x] PNG (default) (Models/AppSettings.cs:235; W/M/L) seen: L
- [x] JPG, BMP and WebP can be chosen (Services/CaptureOutputService.cs:38; W/M/L) seen: W/M/L
- [x] WebP is saved without loss (Services/WebpCodec.cs:24; W/M/L) seen: W/M/L
- [~] WebP chosen before its part is downloaded: saves PNG meanwhile and starts the download (Services/CaptureOutputService.cs:50; W)
- [x] WebP always works without a download (OddSnap.Desktop/Services/SystemParts.cs:156; M/L) seen: L
- [x] JPG quality is 85 by default (Models/AppSettings.cs:265; W/M/L) seen: W/M/L
- [x] JPG quality choices: 100, 90, 85, 75, 60 (UI/SettingsWindow.xaml:1335; W/M/L) seen: W/L
- [x] Quality is kept between 1 and 100 (Services/SettingsService.cs:626; W/M/L) seen: W/M/L
- [x] See-through parts become white in JPG and BMP (Services/CaptureOutputService.cs:144; W/M/L) seen: W/L
- [x] Max picture size: Original, 2160, 1440, 1080, 720 or 480 on the long side (UI/SettingsWindow.xaml:1378; W/M/L) seen: W/L
- [x] A size from the settings file is kept between 128 and 16384 (Services/SettingsService.cs:624; W/M/L) seen: W/L
- [x] Pictures are only made smaller, never larger (Services/CaptureOutputService.cs:14; W/M/L) seen: W/M/L
- [x] Max file size: any (default), 1, 5, 10, 25, 50, 100 or 500 MB (UI/SettingsWindow.xaml:1422; W/M/L) seen: W/L
- [x] A file above the limit becomes a JPEG, with fewer pixels if needed (App/App.Capture.Handlers.cs:409; W/M/L) seen: W/L
- [x] The file size limit does not apply to stickers or to replacing a file (App/App.Capture.Handlers.cs:318; W/M/L) seen: W
- [x] PNG files say 96 dots per inch (Services/PngCodec.cs:22; W/M/L) seen: W/M/L
- [x] PNG only stores see-through when the picture has it (Services/PngCodec.cs:30; W/M/L) seen: W/L
- [~] MB in the app means one million bytes; small files show at least 1 KB (Helpers/FileSizes.cs:11; W/M/L)
- [x] Stickers are always PNG, with "_sticker" at the end of the name (App/App.Capture.Handlers.cs:167; W/M/L) seen: W/L

### File name templates
- [x] Default is {year}-{month}-{day}-{hour}-{min}-{sec}-{rand} (Models/AppSettings.cs:141; W/M/L)
- [x] An empty template uses the default (Helpers/FileNameTemplate.cs:22; W/M/L) seen: W/M/L
- [x] The old default template is changed to the new one (Services/SettingsService.cs:534; W/M/L) seen: W/M/L
- [x] {datetime}: like 20261227_142530 (Helpers/FileNameTemplate.cs:28; W/M/L) seen: W/M/L
- [x] {date}: like 20261227 (Helpers/FileNameTemplate.cs:29; W/M/L) seen: W/M/L
- [x] {time}: like 142530 (Helpers/FileNameTemplate.cs:30; W/M/L) seen: W/M/L
- [x] {year} (Helpers/FileNameTemplate.cs:31; W/M/L) seen: W
- [x] {month}: 2 digits (Helpers/FileNameTemplate.cs:32; W/M/L) seen: W/M/L
- [x] {day}: 2 digits (Helpers/FileNameTemplate.cs:33; W/M/L) seen: W/M/L
- [x] {hour}: 24-hour, 2 digits (Helpers/FileNameTemplate.cs:34; W/M/L) seen: W/M/L
- [x] {min}: 2 digits (Helpers/FileNameTemplate.cs:35; W/M/L) seen: W/M/L
- [x] {sec}: 2 digits (Helpers/FileNameTemplate.cs:36; W/M/L) seen: W/M/L
- [x] {ms}: 3 digits (Helpers/FileNameTemplate.cs:37; W/M/L) seen: W/M/L
- [x] {process}: the app in front, or "unknown" (Helpers/FileNameTemplate.cs:38; W/M/L) seen: W
- [x] {w}: width (Helpers/FileNameTemplate.cs:39; W/M/L) seen: W/M/L
- [x] {h}: height (Helpers/FileNameTemplate.cs:40; W/M/L) seen: W/M/L
- [x] {aspect}: shape like 16x9 (Helpers/FileNameTemplate.cs:41; W/M/L) seen: W/M/L
- [x] {rand}: 4 random characters (Helpers/FileNameTemplate.cs:42; W/M/L) seen: W
- [x] Width, height and shape are empty when the size is not known, as for recordings (Helpers/FileNameTemplate.cs:39; W/M/L) seen: W
- [x] Characters that are not allowed in file names become _ (Helpers/FileNameTemplate.cs:44; W/M/L) seen: W/M/L
- [x] Double __ becomes one (Helpers/FileNameTemplate.cs:47; W/M/L) seen: W/M/L
- [x] _, -, dots and spaces at the ends are cut off (Helpers/FileNameTemplate.cs:50; W/M/L) seen: W/M/L
- [x] If only "oddsnap" or nothing is left, the name is oddsnap with date, time and random letters (Helpers/FileNameTemplate.cs:52; W/M/L) seen: W/M/L
- [-] Three ready-made templates can be picked (Helpers/FileNameTemplate.cs:58; W/M/L)
- [x] Forms without braces or with ( ) or [ ] are understood too, like (rand) (Helpers/FileNameTemplate.cs:65; W/M/L) seen: W/M/L
- [x] An example name is shown with fixed values (Helpers/FileNameTemplate.cs:17; W/M/L) seen: W

### Clipboard
- [x] A picture is copied as a normal picture with see-through parts on white (Services/ClipboardService.cs:83; W) seen: W
- [x] It is also copied as PNG, up to 12 megapixels (Services/ClipboardService.cs:12; W) seen: W
- [x] The saved file is copied along with the picture (Services/ClipboardService.cs:75; W) seen: W
- [x] Picture and saved file are copied together (OddSnap.Desktop/Services/ClipboardService.cs:22; M/L) seen: L
- [~] A busy clipboard is tried 3 times, with waits of 50 and 100 ms (Services/ClipboardService.cs:177; W)
- [x] Then a message says the Windows clipboard is busy (Services/ClipboardService.cs:201; W) seen: W
- [-] A failed copy says "The clipboard is busy or unavailable. Try again in a moment." (OddSnap.Desktop/Services/ClipboardService.cs:51; M/L)
- [x] Copying files that are gone or an empty list gives a clear error (Services/ClipboardService.cs:163; W) seen: W
- [-] Copying files that are gone or an empty list gives a clear error (OddSnap.Desktop/Services/ClipboardService.cs:32; M/L)
- [x] Reading a picture tries PNG first, then a copied picture file, then the plain picture (Services/ClipboardService.cs:220; W) seen: W
- [x] Reading a picture tries a copied picture file first, then the picture (OddSnap.Desktop/Services/ClipboardService.cs:80; M/L) seen: L
- [x] A copied file only counts as a picture if it can really be read as one (OddSnap.Desktop/Services/ClipboardService.cs:64; M/L) seen: L

### Share, print, folder and bin
- [x] The share window opens in the middle of the screen with file and picture (Services/ShareService.cs:26; W) seen: W
- [~] Sharing a file that is gone shows a message (Services/ShareService.cs:65; W)
- [x] Printing shows the print window of Windows (Services/PrintService.cs:24; W) seen: W
- [x] A wide preview or pin prints sideways (Services/PrintService.cs:55; W) seen: W
- [x] Pictures are fitted on the page and never enlarged (Services/PrintService.cs:74; W) seen: W
- [x] A very long preview or pin goes on several sheets (Services/PrintService.cs:77; W) seen: W
- [x] Printing makes a PDF and opens it in the PDF viewer, which prints (OddSnap.Desktop/Services/SystemParts.cs:175; M/L) seen: L
- [-] Those PDFs are deleted after a day, at the next print (OddSnap.Desktop/Services/SystemParts.cs:168; M/L)
- [x] A failed print shows "Printing failed" (App/App.Editor.cs:277; W/M/L) seen: L
- [x] Show in folder selects the file in Explorer (Helpers/FileLocation.Windows.cs:8; W) seen: W
- [-] Show in folder selects the file in Finder (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:407; M)
- [x] Show in folder selects the file if the file manager can; otherwise only the folder opens (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:748; L) seen: L
- [x] The Recycle Bin is used without a Windows window (Native/RecycleBin.cs:42; W) seen: W
- [x] Windows asks first if it would delete for good (Native/RecycleBin.cs:11; W) seen: W
- [~] A file that stayed gives "was not deleted" (Native/RecycleBin.cs:55; W)
- [-] Files can go to the Mac Trash (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:413; M)
- [x] Files can go to the Trash in the home folder; same names get a number (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:763; L) seen: L
- [x] A recording deleted in its editor goes to the bin or Trash (Services/RecordingDeletion.cs:23; W/M/L) seen: W/L
- [x] It waits up to 5 seconds for another app to let go of the recording (Services/RecordingDeletion.cs:9; W/M/L) seen: W
- [x] After that it says another app is still using it (Services/RecordingDeletion.cs:21; W/M/L) seen: W

### Make smaller
- [x] It asks how large the file may be and saves a smaller copy (App/App.RecordingEditor.cs:124; W/M/L) seen: W/L
- [x] The new picture is put in history and shown as a preview (App/App.RecordingEditor.cs:137; W/M/L) seen: W/L
- [x] A smaller recording is put in history and a message shows its size (App/App.RecordingEditor.cs:157; W/M/L) seen: W
- [x] Recordings need FFmpeg; a message offers to install it (App/App.RecordingEditor.cs:148; W/M/L) seen: L

### Drag files out
- [x] Files can be dragged out of history cards and the recent list after 5 px (Helpers/FileDrag.cs:16; W/M/L) seen: W
- [x] It is always a copy, so the file stays (Helpers/FileDrag.cs:58; W/M/L) seen: W/L
- [x] Dragging a file that is gone shows a message (Helpers/FileDrag.cs:44; W/M/L) seen: W

### Recent captures window
- [x] Its shortcut opens it, and closes it again (App/App.RecentCaptures.cs:17; W/M/L) seen: W/M/L
- [x] It does not open while a capture is running (App/App.RecentCaptures.cs:21; W/M/L) seen: W/M/L
- [x] It shows the newest 24 captures (Helpers/RecentCaptureSelection.cs:7; W/M/L) seen: W/M/L
- [x] It opens at the top right, 12 px in, on the screen with the mouse (UI/RecentCapturesWindow.cs:127; W/M/L) seen: W/M
- [x] It is 400 x 640, at least 340 x 320, at most 520 wide (UI/RecentCapturesWindow.cs:45; W/M/L) seen: W/L
- [x] It stays on top and is not in the taskbar (UI/RecentCapturesWindow.cs:50; W/M/L) seen: W/L
- [x] Escape closes it (UI/RecentCapturesWindow.cs:151; W/M/L) seen: W/L
- [x] Minimizing hides it (UI/RecentCapturesWindow.cs:126; W/M/L) seen: W/L
- [x] A button starts a new capture (UI/RecentCapturesWindow.cs:163; W/M/L) seen: W/L
- [x] A menu next to it has Screenshot and Record (UI/RecentCapturesWindow.cs:178; W/M/L) seen: W/L
- [x] A button opens the capture folder, and makes it if missing (App/App.RecentCaptures.cs:94; W/M/L) seen: W/L
- [x] A button opens Settings (UI/RecentCapturesWindow.cs:189; W/M/L) seen: W/L
- [x] A link opens the full history (UI/RecentCapturesWindow.cs:112; W/M/L) seen: W/L
- [x] It shows how many captures there are (UI/RecentCapturesWindow.cs:272; W/M/L) seen: W
- [x] With no captures it says so (UI/RecentCapturesWindow.cs:31; W/M/L) seen: W
- [x] Each row has a 64 x 44 picture, the file name and the date (UI/RecentCapturesWindow.cs:276; W/M/L) seen: W
- [x] The first row is selected when it opens (UI/RecentCapturesWindow.cs:330; W/M/L) seen: W
- [x] Each row has a copy button (UI/RecentCapturesWindow.cs:302; W/M/L) seen: W
- [x] Menu (right-click or ...): Edit, Pin on top, Copy, Copy file path, Show in folder, Open in default app, Open in AI, Delete (UI/RecentCapturesWindow.cs:305; W/M/L) seen: W/L
- [x] Pin on top and Open in AI are not there for recordings (UI/RecentCapturesWindow.cs:305; W/M/L) seen: W/L
- [x] Double-click or Enter edits the capture (UI/RecentCapturesWindow.cs:75; W/M/L) seen: W/L
- [x] What can't be edited opens in the default app (App/App.RecentCaptures.cs:50; W/M/L) seen: W
- [x] The Delete key deletes, after asking (UI/RecentCapturesWindow.cs:86; W/M/L) seen: W/L
- [x] Ctrl+C copies (UI/RecentCapturesWindow.cs:87; W/M/L) seen: W/M/L
- [x] Recordings are copied as a file (App/App.RecentCaptures.cs:127; W/M/L) seen: W/L
- [x] After copying it says "Copied" (UI/RecentCapturesWindow.cs:393; W/M/L) seen: W
- [x] Rows can be dragged into other apps (UI/RecentCapturesWindow.cs:94; W/M/L) seen: W/L
- [x] The list updates by itself when history changes (App/App.RecentCaptures.cs:62; W/M/L) seen: W/L
- [x] A capture whose file is gone shows an error (App/App.RecentCaptures.cs:116; W/M/L) seen: W/M/L
- [x] If the list can't be loaded it says so (UI/RecentCapturesWindow.cs:359; W/M/L) seen: W
- [x] It can show after every capture without taking the keyboard; off by default (App/App.RecentCaptures.cs:138; W/M/L) seen: W/L
- [x] That only works while history is on (App/App.RecentCaptures.cs:140; W/M/L) seen: W/L

### History: what is kept
- [x] History is on by default (Models/AppSettings.cs:249; W/M/L) seen: L
- [x] Screenshots, GIFs, videos and stickers are kept (Services/HistoryService.cs:9; W/M/L) seen: W
- [x] Read text, colors and codes are kept too, the newest 200 of each (Services/HistoryService.cs:495; W/M/L) seen: W/L
- [x] The same code scanned again moves to the top instead of being doubled (Services/HistoryService.cs:604; W/M/L) seen: W/L
- [x] A saved capture is only listed, not copied a second time (App/App.Capture.Handlers.cs:432; W/M/L) seen: W/M/L
- [x] History's own copies are named oddsnap_date_time_ms in a folder per month (Services/HistoryService.cs:454; W/M/L) seen: W/M/L
- [x] Own stickers go in a stickers folder per month (Services/HistoryService.cs:379; W/M/L) seen: L
- [x] Own JPEG copies have quality 85 (Services/HistoryService.cs:335; W/M/L) seen: W/M/L
- [x] Saving an edited capture again moves it to the front and drops its old upload link (Services/HistoryService.cs:427; W/M/L) seen: W/L
- [x] Newest is first (Services/History/HistoryStore.cs:102; W/M/L) seen: W/L
- [x] Files deleted outside OddSnap disappear from history (Services/HistoryService.IO.cs:8; W/M/L) seen: W/L
- [x] They stay listed when their drive is just not connected (Services/History/HistoryEntryUtilities.cs:124; W/M/L) seen: W/L
- [x] File types it does not know are dropped: only png, jpg, jpeg, bmp, gif, webp, mp4, webm and mkv stay (Services/History/HistoryEntryUtilities.cs:159; W/M/L) seen: W/L
- [x] A portable copy only looks in its own folder (Services/HistoryService.cs:68; W/M/L) seen: W
- [~] Changes are written a quarter second later (Services/HistoryService.IO.cs:222; W/M/L)
- [x] If the history file is busy it tries again (Services/HistoryService.IO.cs:155; W/M/L) seen: W/L
- [x] On exit it waits up to 10 seconds for clean-up to finish (Services/HistoryService.IO.cs:256; W/M/L) seen: W/L
- [x] Deleted entries are wiped from the history file, not just hidden (Services/History/HistoryStore.cs:367; W/M/L) seen: W/M/L
- [x] The found text of a deleted capture is deleted too (Services/History/HistoryStore.cs:330; W/M/L) seen: W/L
- [x] What was drawn on a deleted capture is deleted too (Services/HistoryService.cs:709; W/M/L) seen: W/L
- [x] An upload that ends after its capture was deleted does not bring it back (Services/HistoryService.cs:723; W/M/L) seen: W/M/L

### History: clearing by age
- [x] Auto-clear: Never (default), 1 day, 7 days, 30 days, 3 months (Models/AppSettings.cs:70; W/M/L) seen: W/L
- [x] "3 months" is 90 days (Services/HistoryService.IO.cs:46; W/M/L) seen: W/M/L
- [x] It also clears texts, colors and codes (Services/HistoryService.IO.cs:69; W/M/L) seen: W/M/L
- [x] It runs in the background after start and when the history page is refreshed (App/App.Lifecycle.cs:408; W/M/L) seen: W
- [x] Changing the setting clears at once (UI/Settings/SettingsWindow.Recording.cs:104; W/M/L) seen: W/L
- [x] Only history's own files are deleted; files saved elsewhere stay (Services/HistoryService.IO.cs:289; W/M/L) seen: W/L
- [x] "Also delete the saved files" moves those to the Recycle Bin; off by default (Models/AppSettings.cs:274; W) seen: W
- [x] On a drive without a Recycle Bin those files stay (Services/RecordingDeletion.cs:31; W) seen: W
- [x] On Mac and Linux "Also delete the saved files" moves them to the trash; the C# app left them where they are (Services/RecordingDeletion.cs:31; M/L) seen: L

### History: repair and older versions
- [x] A damaged history file is rebuilt from what can still be read (Services/History/HistoryRepair.cs:40; W/M/L) seen: W/M/L
- [x] Rows are read forward, backward and one by one, up to 100,000 (Services/History/HistoryRepair.cs:82; W/M/L) seen: W/M/L
- [x] The damaged file is kept as history.damaged.db only if something could not be read (Services/History/HistoryRepair.cs:75; W/M/L) seen: W/M/L
- [x] Damage found while running is repaired at the next start (Services/History/HistoryRepair.cs:27; W/M/L) seen: W/L
- [x] The captures themselves are never touched by a repair (Services/History/HistoryRepair.cs:6; W/M/L) seen: W/M/L
- [x] Text in pictures is read again after a repair (Services/History/HistoryRepair.cs:9; W/M/L) seen: W/L
- [x] History of older versions is moved in from the OddSnap and Yoink app folders and "Yoink History" in Pictures (Services/HistoryService.cs:59; W/M/L) seen: W/L
- [x] Old lists of captures, texts, colors and codes are all read (Services/History/LegacyHistoryMigrator.cs:252; W/M/L) seen: W/L
- [x] Loose old pictures without a list are added too (Services/History/LegacyHistoryMigrator.cs:190; W/M/L) seen: W/L
- [x] Files with the same name get " (1)" (Services/HistoryMigrationPathResolver.cs:16; W/M/L) seen: W/L
- [x] Doubles are merged (Services/History/LegacyHistoryMigrator.cs:428; W/M/L) seen: W/L
- [x] Old list files get .migrated at the end (Services/History/LegacyHistoryMigrator.cs:81; W/M/L) seen: W/L
- [x] If moving fails, everything is put back and tried again at the next start (Services/History/LegacyHistoryMigrator.cs:54; W/M/L) seen: W/L
- [x] Old thumbnail folders are deleted (Services/HistoryService.cs:312; W/M/L) seen: W/L

### History page: tabs and list
- [x] Two tabs: Captures and Settings (UI/SettingsWindow.xaml:3536; W/M/L)
- [x] Kinds: Images, Text, Videos/GIFs, Colors, Stickers, Codes (UI/SettingsWindow.xaml:3581; W/M/L) seen: M/L
- [x] Cards are grouped by day: Today, Yesterday, or the date (UI/Settings/History/SettingsWindow.History.cs:1524; W/M/L) seen: W/M/L
- [x] Cards are 148 to 220 wide, and fill the row (UI/Settings/History/SettingsWindow.History.cs:56; W/M/L) seen: W/L
- [x] More cards load while scrolling, 18 at a time (UI/Settings/History/SettingsWindow.History.cs:49; W/M/L) seen: W
- [x] Long lists of 120 or more only draw the cards in view (UI/Settings/History/SettingsWindow.History.cs:54; W/M/L) seen: W/L
- [x] The list stays in place after deleting something (UI/Settings/History/SettingsWindow.History.Cards.cs:52; W/M/L) seen: W/L
- [x] The bottom line shows how many captures there are and their total size (UI/Settings/History/SettingsWindow.History.cs:505; W/M/L) seen: L
- [x] With a filter or search it shows "x of y" (UI/Settings/History/SettingsWindow.History.cs:503; W/M/L) seen: W/L
- [x] Times read "Just now", "5m ago", "3h ago", "2d ago", then the date after 7 days (UI/Settings/Media/SettingsWindow.MediaHelpers.cs:327; W/M/L) seen: W/M/L
- [x] Sizes show in B, KB, MB or GB (UI/Settings/Media/SettingsWindow.MediaHelpers.cs:319; W/M/L) seen: W/L
- [x] A card shows the picture, name and time (UI/Settings/History/SettingsWindow.History.cs:709; W/M/L) seen: L
- [x] A card shows the upload link or the upload error (UI/Settings/Media/SettingsWindow.MediaCard.cs:539; W/M/L) seen: W/L
- [x] A card shows the logo of the upload host, or up to 4 letters of its name (UI/Settings/Media/SettingsWindow.MediaHelpers.cs:309; W/M/L) seen: L
- [x] GIF cards have a GIF label (UI/Settings/Media/SettingsWindow.MediaHistory.cs:256; W/M/L) seen: W/L
- [x] Video cards have a play sign (UI/Settings/Media/SettingsWindow.MediaHistory.cs:305; W/M/L) seen: M/L
- [x] Video and GIF cards show the file size (UI/Settings/Media/SettingsWindow.MediaHistory.cs:414; W/M/L) seen: M/L
- [x] Stickers are shown whole; other pictures fill the card (UI/Settings/Media/SettingsWindow.MediaCard.cs:65; W/M/L) seen: W/L
- [x] Empty lists say so and what will appear there (UI/Settings/Media/SettingsWindow.MediaHistory.cs:62; W/M/L) seen: W/L
- [x] If captures can't be loaded, there is a Retry button (UI/Settings/History/SettingsWindow.History.cs:388; W/M/L) seen: W/L
- [x] The page notices files changed on disk every 2.5 seconds, or 20 seconds above 1000 captures (UI/SettingsWindow.xaml.cs:644; W/M/L) seen: W/L

### History page: small pictures
- [x] Small pictures are 336 wide and kept on disk for next time (UI/Settings/Media/SettingsWindow.MediaHelpers.cs:23; W/M/L) seen: W/L
- [x] A changed file gets a new small picture (UI/Settings/Media/SettingsWindow.MediaHelpers.cs:146; W/M/L) seen: W/L
- [~] The newest 96 are read ahead: some at once, then 12 at a time (UI/Settings/Infrastructure/SettingsMediaCache.cs:126; W/M/L)
- [x] A video's small picture comes from 0.4, then 1, then 2 seconds in (UI/Settings/Media/SettingsWindow.MediaHistory.cs:24; W/M/L) seen: W/L
- [x] If those are nearly black (92% dark), it looks for a better one in the video (UI/Settings/Media/SettingsWindow.MediaHistory.cs:515; W/M/L) seen: W/L
- [x] This needs FFmpeg; without it a plain VIDEO picture shows (UI/Settings/Media/SettingsWindow.MediaHistory.cs:497; W/M/L) seen: W
- [x] It gives up on a video after 12 seconds per try (UI/Settings/Media/SettingsWindow.MediaHistory.cs:22; W/M/L) seen: L
- [x] A video that failed is not tried again until its file changes (UI/Settings/Media/SettingsWindow.MediaHistory.cs:556; W/M/L) seen: W/L
- [x] Small pictures of videos that are gone are deleted (UI/Settings/Media/SettingsWindow.MediaHistory.cs:139; W/M/L) seen: W/L

### History page: opening, menus and keys
- [x] A click opens a capture for editing (UI/Settings/Media/SettingsWindow.MediaCard.cs:416; W/M/L) seen: W/M/L
- [x] What can't be edited opens in the default app (UI/Settings/Media/SettingsWindow.MediaCard.cs:417; W/M/L) seen: W
- [x] Enter and Space do the same (UI/Settings/Media/SettingsWindow.MediaCard.cs:396; W/M/L) seen: W/M/L
- [x] Ctrl+C copies the item (UI/Settings/Media/SettingsWindow.MediaCard.cs:379; W/M/L) seen: W/M/L
- [x] Delete deletes it after asking, or the selected ones in select mode (UI/Settings/Media/SettingsWindow.MediaCard.cs:386; W/M/L) seen: W/M/L
- [x] A "..." button shows on pointing or focus (UI/Settings/Media/SettingsWindow.MediaCard.cs:316; W/M/L) seen: W
- [x] Right-click opens the same menu at the mouse (UI/Settings/Media/SettingsWindow.MediaCard.cs:370; W/M/L) seen: W/L
- [x] Menu: copy image, video or GIF (UI/Settings/Media/SettingsWindow.MediaCard.cs:509; W/M/L) seen: W/M/L
- [x] Menu: with an upload it is "Copy link", and it copies the link (UI/Settings/Media/SettingsWindow.MediaCard.cs:506; W/M/L) seen: W/M/L
- [x] Menu: after a failed new upload it is "Copy previous link" (UI/Settings/Media/SettingsWindow.MediaCard.cs:504; W/M/L) seen: W/M/L
- [x] Screenshots are copied as a picture (UI/Settings/History/SettingsWindow.History.cs:686; W/M/L) seen: W/M/L
- [x] Videos and GIFs are copied as a file (UI/Settings/Media/SettingsWindow.MediaHistory.cs:282; W/M/L) seen: W/M/L
- [x] Menu: Open URL (UI/Settings/Media/SettingsWindow.MediaCard.cs:532; W/M/L) seen: W/L
- [x] Only http and https links are opened (UI/Settings/Media/SettingsWindow.MediaCard.cs:761; W/M/L) seen: W/L
- [x] Menu: Upload now, Re-upload or Retry upload (UI/Settings/Media/SettingsWindow.MediaCard.cs:463; W/M/L) seen: W/M/L
- [x] While uploading it says "Uploading..." and can't be pressed (UI/Settings/Media/SettingsWindow.MediaCard.cs:466; W/M/L) seen: W/M/L
- [x] Menu: Open in AI, for screenshots (UI/Settings/Media/SettingsWindow.MediaCard.cs:150; W/M/L) seen: W/L
- [x] Menu: Edit, for screenshots, stickers, videos and GIFs (UI/Settings/Media/SettingsWindow.MediaCard.cs:151; W/M/L) seen: W/L
- [x] Menu: Pin on top, for screenshots (UI/Settings/Media/SettingsWindow.MediaCard.cs:156; W/M/L) seen: W/L
- [x] Menu: Print, for screenshots (UI/Settings/Media/SettingsWindow.MediaCard.cs:161; W/M/L) seen: W
- [x] Menu: Make smaller, for screenshots, videos and GIFs (UI/Settings/Media/SettingsWindow.MediaCard.cs:185; W/M/L) seen: W/L
- [x] Menu: Open in default app (UI/Settings/Media/SettingsWindow.MediaCard.cs:193; W/M/L) seen: W/L
- [x] Menu: Show in folder (UI/Settings/Media/SettingsWindow.MediaCard.cs:198; W/M/L) seen: W/L
- [x] Menu: Delete, which asks "Delete capture?" (UI/Settings/Media/SettingsWindow.MediaCard.cs:586; W/M/L) seen: W/M/L
- [x] Every action on a missing file says the file is gone (UI/Settings/Media/SettingsWindow.MediaCard.cs:699; W/M/L) seen: W/L
- [x] Cards can be dragged into other apps (UI/Settings/Media/SettingsWindow.MediaCard.cs:405; W/M/L) seen: W/L

### History page: select and delete
- [x] Select turns on ticking of cards; it becomes Done (UI/Settings/History/SettingsWindow.History.cs:999; W/M/L) seen: W/M/L
- [x] Leaving select mode forgets the selection (UI/Settings/History/SettingsWindow.History.cs:998; W/M/L) seen: W/M/L
- [x] What a search or filter hides is no longer selected (UI/Settings/History/SettingsWindow.History.cs:1124; W/M/L) seen: W/M/L
- [x] "Delete selected (3)" takes the place of "Clear all" (UI/Settings/History/SettingsWindow.History.cs:1021; W/M/L) seen: W/M/L
- [x] Delete selected asks once (UI/Settings/History/SettingsWindow.History.cs:1304; W/M/L) seen: W/M/L
- [x] Selected files go to the Recycle Bin (Services/HistoryService.cs:543; W) seen: W
- [-] Selected files are deleted for good, because no bin is found (Services/RecordingDeletion.cs:47; M/L)
- [x] Texts, colors and codes can't be brought back (UI/Settings/History/SettingsWindow.History.cs:1311; W/M/L) seen: W/M/L
- [x] Clear all asks three times (UI/Settings/History/SettingsWindow.History.cs:1181; W/M/L) seen: W/M/L
- [x] It says what happens to files saved in other folders (UI/Settings/History/SettingsWindow.History.cs:1289; W/M/L) seen: W/L
- [x] Clear all only clears the kind that is open (UI/Settings/History/SettingsWindow.History.cs:1186; W/M/L) seen: W/L
- [~] Files are deleted in the background, so the list is updated at once (Services/HistoryService.cs:536; W/M/L)
- [x] A failed delete shows a message (UI/Settings/History/SettingsWindow.History.cs:1204; W/M/L) seen: W/L
- [x] There is no undo or restore in the app itself; files come back only from the bin (Services/HistoryService.cs:518; W/M/L) seen: W

### History page: text
- [x] A click on a text copies all of it (UI/Settings/SettingsWindow.TextColorHistory.cs:375; W/M/L) seen: W/M/L
- [x] Long texts (over 220 characters or 3 line breaks) are cut, with Show more and Show less (UI/Settings/SettingsWindow.TextColorHistory.cs:247; W/M/L) seen: W/M/L
- [x] A cut text shows up to 1200 characters (UI/Settings/SettingsWindow.TextColorHistory.cs:18; W/M/L) seen: L
- [x] The tooltip shows up to 1800 characters (UI/Settings/SettingsWindow.TextColorHistory.cs:19; W/M/L) seen: W
- [x] Copy all copies the whole text (UI/Settings/SettingsWindow.TextColorHistory.cs:326; W/M/L) seen: W/M/L
- [x] Search finds the exact words as typed, in any case (UI/Settings/SettingsWindow.TextColorHistory.cs:69; W/M/L) seen: W/M/L

### History page: colors
- [x] Each color has a round swatch, its hex code and RGB numbers (UI/Settings/SettingsWindow.TextColorHistory.cs:457; W/M/L) seen: M/L
- [x] A click copies the hex code (UI/Settings/SettingsWindow.TextColorHistory.cs:532; W/M/L) seen: W/M/L
- [x] A broken color shows as "Invalid color" (UI/Settings/SettingsWindow.TextColorHistory.cs:494; W/M/L) seen: W/M/L
- [x] Search finds hex and RGB numbers (UI/Settings/SettingsWindow.TextColorHistory.cs:659; W/M/L) seen: W/M/L
- [x] Search finds names like red, teal, brown, gold or gray (UI/Settings/SettingsWindow.TextColorHistory.cs:783; W/M/L) seen: W/M/L
- [x] Search finds words like dark, light, warm, cool, muted and vibrant (UI/Settings/SettingsWindow.TextColorHistory.cs:842; W/M/L) seen: W/M/L

### History page: codes
- [x] Each code is drawn again as a small picture (UI/Settings/SettingsWindow.CodeHistory.cs:309; W/M/L) seen: M/L
- [x] Codes over 2048 characters have no picture (UI/Settings/SettingsWindow.CodeHistory.cs:316; W/M/L) seen: W/M/L
- [x] It shows the kind of code, like QR Code or EAN-13 (UI/Settings/SettingsWindow.CodeHistory.cs:412; W/M/L) seen: M/L
- [x] A click copies the text (UI/Settings/SettingsWindow.CodeHistory.cs:290; W/M/L) seen: W/M/L
- [x] Links have an Open button (UI/Settings/SettingsWindow.CodeHistory.cs:220; W/M/L) seen: M/L
- [x] Text that starts with www. counts as a link (UI/Settings/SettingsWindow.CodeHistory.cs:457; W/M/L) seen: W/M/L
- [x] Search finds text, kind of code, web address, and words like "link", "qr" or "1d" (UI/Settings/SettingsWindow.CodeHistory.cs:370; W/M/L) seen: W/M/L

### History page: search
- [x] The search box is there for images, text, colors and codes (UI/Settings/History/SettingsWindow.History.Search.cs:402; W/M/L) seen: M/L
- [x] The box for images can be hidden in settings (UI/SettingsWindow.xaml:3897; W/M/L) seen: W/M/L
- [~] Image search waits 90 ms after typing (UI/SettingsWindow.xaml.cs:59; W/M/L)
- [~] Text, color and code search waits 180 ms (UI/Settings/SettingsWindow.TextColorHistory.cs:49; W/M/L)
- [x] Escape clears the box (UI/Settings/History/SettingsWindow.History.Actions.cs:317; W/M/L) seen: W/M/L
- [x] A Filters menu has File name, OCR text and Exact match (UI/SettingsWindow.xaml:3687; W/M/L) seen: W/M/L
- [x] Both sources are on by default (Models/AppSettings.cs:275; W/M/L) seen: W/M/L
- [x] Exact match is off by default (Models/AppSettings.cs:277; W/M/L) seen: W/M/L
- [x] With both sources off it says the search sources are off (UI/Settings/History/SettingsWindow.History.Search.cs:102; W/M/L) seen: W/M/L
- [x] If a filter change can't be saved, the old choice comes back (UI/Settings/History/SettingsWindow.History.Actions.cs:201; W/M/L) seen: W/L

### Searching pictures
- [x] Pictures are found by file name and by the text in them (Services/ImageSearchIndexService.cs:432; W/M/L) seen: W/M/L
- [x] There is no search by meaning any more: only words (Models/AppSettings.cs:130; W/M/L) seen: W/M/L
- [x] All words must be there, in any order (Services/ImageSearchIndexService.Search.cs:106; W/M/L) seen: W/M/L
- [x] The last word may be unfinished (Services/ImageSearchIndexService.Search.cs:115; W/M/L) seen: W/M/L
- [x] Capital letters and special characters don't matter (Services/ImageSearchIndexService.cs:138; W/M/L) seen: W/M/L
- [x] Exact match looks for the words just as typed (Services/ImageSearchIndexService.Search.cs:103; W/M/L) seen: W/M/L
- [x] Letters that look alike are treated as the same (rn and m, vv and w, 0 and o, 1 and l, 5 and s) (Services/ImageSearchIndexService.Search.cs:126; W/M/L) seen: W/M/L
- [x] One wrong letter is allowed from 4 letters, two from 8 (Services/ImageSearchIndexService.Search.cs:151; W/M/L) seen: W/M/L
- [x] Words with numbers must be right (Services/ImageSearchIndexService.Search.cs:151; W/M/L) seen: W/M/L
- [x] Wrong letters only count when fewer than 3 pictures have the real word (Services/ImageSearchIndexService.Search.cs:109; W/M/L) seen: W/M/L
- [x] Matches in the name come first (Services/ImageSearchIndexService.Search.cs:68; W/M/L) seen: W/M/L
- [x] Words next to each other rank higher; then the newest (Services/ImageSearchIndexService.cs:478; W/M/L) seen: W/M/L
- [x] At most 5000 results show (Services/ImageSearchIndexService.Search.cs:54; W/M/L) seen: W/L

### Reading text in pictures for search
- [x] New screenshots are read in the background; on by default (Models/AppSettings.cs:279; W/M/L) seen: W/L
- [x] Only screenshots are read, not stickers, GIFs or videos (Services/ImageSearchIndexService.cs:386; W/M/L) seen: W/M/L
- [x] Two pictures are read at a time, newest first (Services/ImageSearchIndexService.cs:221; W/M/L) seen: W
- [x] A failed picture is tried again after 2, 10 and 30 minutes (Services/ImageSearchIndexService.Indexing.cs:348; W/M/L) seen: W/L
- [x] After 4 tries it says "OCR failed" (Services/ImageSearchIndexService.Indexing.cs:270; W/M/L) seen: W/L
- [x] A picture is read again when its file, the language or the reader changes (Services/ImageSearchIndexService.Indexing.cs:245; W/M/L) seen: W/M/L
- [x] Progress shows as "Indexing screenshots 12/80" (Services/ImageSearchIndexService.Indexing.cs:103; W/M/L) seen: W/L
- [x] A thin moving bar shows while reading (UI/Settings/History/SettingsWindow.History.Actions.cs:24; W/M/L) seen: W
- [x] A button reads what is left: "Index 5 remaining" (UI/Settings/History/SettingsWindow.History.Actions.cs:56; W/M/L) seen: W/L
- [x] From 120 captures the button is "Refresh index" (UI/Settings/History/SettingsWindow.History.Actions.cs:44; W/M/L) seen: W/L
- [x] Cards say OCR ready, No text, OCR error or OCR failed (Services/ImageSearchIndexService.Search.cs:299; W/M/L) seen: W/L
- [x] Search details can be shown for each picture; off by default (Models/AppSettings.cs:278; W/M/L) seen: W/L
- [x] "Reset cache" throws away what was read and starts again (UI/SettingsWindow.xaml:3947; W/M/L) seen: W/L
- [x] Search data of older versions is taken over without reading again (Services/ImageSearchIndexService.Indexing.cs:432; W/M/L) seen: W/L
- [x] Old search files are deleted (Services/ImageSearchIndexService.Indexing.cs:669; W/M/L) seen: W/L

### History page: uploads
- [x] Filter: All uploads, Uploaded, Not uploaded, Failed (UI/SettingsWindow.xaml:3611; W/M/L) seen: W/L
- [x] Filter by host: only hosts that were used are listed (UI/Settings/History/SettingsWindow.History.Uploads.cs:66; W/M/L) seen: W/L
- [x] The host filter goes back to all when that host is gone from the list (UI/Settings/History/SettingsWindow.History.Uploads.cs:100; W/M/L) seen: W/L
- [x] The filters are there for images, videos/GIFs and stickers (UI/Settings/History/SettingsWindow.History.Uploads.cs:151; W/M/L) seen: W/L
- [x] Uploading from history uses the host chosen now (UI/Settings/History/SettingsWindow.History.Uploads.cs:250; W/M/L) seen: W/M/L
- [x] It copies the link and says "Uploaded, Link copied" (UI/Settings/History/SettingsWindow.History.Uploads.cs:287; W/M/L) seen: W/M/L
- [x] It replaces the old link and removes the old error (UI/Settings/History/SettingsWindow.History.Uploads.cs:277; W/M/L) seen: W/M/L
- [x] A second upload of the same file says it is already running (UI/Settings/History/SettingsWindow.History.Uploads.cs:242; W/M/L) seen: W/M
- [x] A missing file is marked as a failed upload (UI/Settings/History/SettingsWindow.History.Uploads.cs:233; W/M/L) seen: W/L
- [x] With no host set up it says "Upload not configured" (UI/Settings/History/SettingsWindow.History.Uploads.cs:258; W/M/L) seen: W/M/L
- [x] AI as destination is not allowed here (UI/Settings/History/SettingsWindow.History.Uploads.cs:252; W/M/L) seen: W/M/L
- [x] A failure is kept on the card and in the Failed filter (UI/Settings/History/SettingsWindow.History.Uploads.cs:298; W/M/L) seen: W/M/L

### Automatic uploads
- [x] No host is chosen at first, so nothing is uploaded (Models/AppSettings.cs:288; W/M/L) seen: W/M/L
- [x] Screenshots upload by themselves once a host is chosen (Models/AppSettings.cs:285; W/M/L) seen: W/M/L
- [x] GIFs do not upload by themselves by default (Models/AppSettings.cs:286; W/M/L) seen: W/L
- [x] Videos do not upload by themselves by default (Models/AppSettings.cs:287; W/M/L) seen: W/L
- [x] Stickers follow the screenshots setting (App/App.Capture.Handlers.cs:227; W/M/L) seen: W/L
- [x] A capture without a file is never uploaded (Services/UploadService.cs:352; W/M/L) seen: W/L
- [x] With AI as host only AI captures are sent (Services/UploadService.cs:355; W/M/L) seen: L
- [x] A sound plays when an upload starts (App/App.Upload.cs:98; W/M/L) seen: L
- [x] A sound plays when it is done (App/App.Upload.cs:103; W/M/L) seen: L
- [x] The link is copied and the message says "Uploaded" with the host (App/App.Upload.cs:133; W/M/L) seen: W/M/L
- [x] If the link can't be copied, it says so and the link stays in history (App/App.Upload.cs:137; W/M/L) seen: W
- [x] A host that is not set up gives "Upload setup needed" with a button to the settings (App/App.Upload.cs:93; W/M/L) seen: W/M/L
- [x] Too many uploads gives "Upload rate-limited" and advice (App/App.Upload.cs:144; W/M/L) seen: W/M/L
- [x] Other failures give "Upload failed" and advice (App/App.Upload.cs:149; W/M/L) seen: W/M/L
- [x] Long or web-page errors are cut to a short text (App/App.Upload.cs:31; W/M/L) seen: W/M/L
- [x] The error is kept in history, and the file stays (App/App.Upload.cs:168; W/M/L) seen: W/M/L
- [x] In history the host name is put before the file name after the first upload (App/App.Upload.cs:113; W/M/L) seen: W/M/L

### Upload settings
- [x] "Test upload" sends a tiny picture and shows the result (UI/Settings/SettingsWindow.UploadsAndMisc.cs:1181; W/M/L) seen: W/M/L
- [x] A test stops after 20 seconds (UI/SettingsWindow.xaml.cs:20; W/M/L) seen: W/M/L
- [x] The test is hidden when no host is chosen (UI/Settings/SettingsWindow.UploadsAndMisc.cs:156; W/M/L) seen: W/L
- [x] Only the fields of the chosen host show (UI/Settings/SettingsWindow.UploadsAndMisc.cs:123; W/M/L) seen: W/L
- [x] Passwords and keys are hidden and only replaced, not shown (UI/SettingsWindow.xaml:4323; W/M/L) seen: W/L
- [x] A change that can't be saved goes back to the old value, with a message (UI/Settings/SettingsWindow.UploadsAndMisc.cs:1175; W/M/L) seen: W
- [~] transfer.sh is gone and says to choose another host (Services/UploadService.cs:434; W/M/L)

### Upload hosts: files, limits and links
- [x] Temp Hosts ("Recommended: free, no setup"): 100 MB, tries several hosts (Services/UploadService.cs:421; W/M/L) seen: W/L
- [x] It tries Litterbox, tmpfiles, Uguu, Gofile, then Catbox (Services/UploadService.cs:88; W/M/L) seen: W/L
- [x] Each host gets 25 seconds, all together 90, plus time for large files (Services/UploadService.cs:519; W/M/L) seen: W/L
- [x] If all fail, every reason is listed (Services/UploadService.cs:569; W/M/L) seen: W/L
- [~] A host that failed is asked last for 10 minutes (Services/UploadService.DeadHosts.cs:15; W/M/L)
- [x] That only counts when another host worked, so being offline blames nobody (Services/UploadService.DeadHosts.cs:30; W/M/L) seen: W/L
- [x] Litterbox: no setup, 1 GB, gone after 72 hours (Services/UploadService.PublicHosts.cs:103; W/M/L) seen: W/L
- [x] tmpfiles.org: no setup, 100 MB, temporary, direct link (Services/UploadService.PublicHosts.cs:250; W/M/L) seen: W/L
- [x] Uguu: no setup, 128 MB, temporary (Services/UploadService.PublicHosts.cs:173; W/M/L) seen: W/L
- [x] Gofile: no setup, no limit, link to a download page (Services/UploadService.PublicHosts.cs:189; W/M/L) seen: W/L
- [x] Catbox: no setup, 200 MB, stays (Services/UploadService.PublicHosts.cs:76; W/M/L) seen: W/L
- [x] file.io: no setup, 100 MB, gone after the first download (Services/UploadService.PublicHosts.cs:142; W/M/L) seen: W/L
- [x] Imgur: needs a client ID; 20 MB, GIFs 200 MB (Services/UploadService.cs:403; W/M/L) seen: W/L
- [x] Imgur: an access token is optional, to upload to an account (Services/UploadService.PublicHosts.cs:23; W/M/L) seen: W/L
- [x] ImgBB: needs an API key; 32 MB (Services/UploadService.PublicHosts.cs:48; W/M/L) seen: W/L
- [x] imgpile: needs a token; 100 MB; link to the original (Services/UploadService.PublicHosts.cs:225; W/M/L) seen: W/L
- [x] Gyazo: needs a token; 25 MB; link to its page (Services/UploadService.PublicHosts.cs:120; W/M/L) seen: W/L
- [x] Dropbox: needs a token; 150 MB; folder "OddSnap" by default (Services/UploadService.CloudTargets.cs:23; W/M/L) seen: W/L
- [x] Dropbox: a taken name gets a new one, and the link is for the new file (Services/UploadService.CloudTargets.cs:27; W/M/L) seen: W/L
- [x] Dropbox: the link shows the picture directly; an existing link is used again (Services/UploadService.CloudTargets.cs:56; W/M/L) seen: W/L
- [x] Google Drive: needs a token; 5 GB; folder ID optional (Services/UploadService.CloudTargets.cs:112; W/M/L) seen: W/L
- [x] Google Drive: files over 5 MB are sent in another way made for large files (Services/UploadService.CloudTargets.cs:91; W/M/L) seen: W/L
- [x] Google Drive: the file is made visible to anyone with the link (Services/UploadService.CloudTargets.cs:100; W/M/L) seen: W/L
- [x] OneDrive: needs a token; 250 MB; folder "OddSnap" by default (Services/UploadService.CloudTargets.cs:184; W/M/L) seen: W/L
- [x] OneDrive: gives a view link for anyone (Services/UploadService.CloudTargets.cs:202; W/M/L) seen: W/L
- [x] Azure Blob: needs a secret (SAS) address that starts with https; 5 GB (Services/UploadService.CloudTargets.cs:240; W/M/L) seen: W/M/L
- [x] Azure Blob: the copied link leaves the secret part out (Services/UploadService.CloudTargets.cs:255; W/M/L) seen: W/M/L
- [x] GitHub: needs a token and a repo; 100 MB; branch "main" by default (Services/UploadService.CloudTargets.cs:270; W/M/L) seen: W/L
- [x] GitHub: folder "uploads" by default (Services/UploadService.cs:757; W/M/L) seen: W/L
- [x] GitHub: a file with the same name is replaced; gives the raw link (Services/UploadService.CloudTargets.cs:290; W/M/L) seen: W/L
- [x] Immich: needs address and API key; 5 GB; sends the dates of the file (Services/UploadService.CloudTargets.cs:374; W/M/L) seen: W/M/L
- [x] Immich: the link opens the photo in Immich (Services/UploadService.CloudTargets.cs:390; W/M/L) seen: W/M/L
- [x] FTP: needs address and user; 5 GB; port 21 by default (Services/UploadService.CloudTargets.cs:436; W/M/L) seen: W/M/L
- [x] FTP: uses an encrypted connection (Services/UploadService.CloudTargets.cs:432; W/M/L) seen: W/M/L
- [x] FTP: makes missing folders and replaces a file with the same name (Services/UploadService.CloudTargets.cs:440; W/M/L) seen: W/M/L
- [x] FTP, SFTP and WebDAV: an optional public address is used for the link (Services/UploadService.CloudTargets.cs:447; W/M/L) seen: L
- [x] SFTP: needs host, user and fingerprint; 5 GB; port 22 and folder / by default (Services/UploadService.CloudTargets.cs:461; W/M/L) seen: W
- [x] SFTP: refuses a server whose fingerprint does not match (SHA-256, 64 hex characters) (Services/UploadService.CloudTargets.cs:465; W/M/L) seen: L
- [x] SFTP: replaces a file with the same name (Services/UploadService.CloudTargets.cs:477; W/M/L) seen: L
- [x] SFTP: without a public address the link is an sftp:// one (Services/UploadService.CloudTargets.cs:486; W/M/L) seen: L
- [x] WebDAV: needs address and user; 5 GB (Services/UploadService.CloudTargets.cs:504; W/M/L) seen: W/M/L
- [x] S3, R2, B2, MinIO: needs address, bucket and two keys; 5 GB; region "auto" by default (Services/UploadService.CloudTargets.cs:526; W/M/L) seen: W/M/L
- [x] S3: files are named oddsnap/date_time_random, after an optional prefix (Services/UploadService.CloudTargets.cs:602; W/M/L) seen: W/M/L
- [x] S3: a public address can be set for the link (Services/UploadService.CloudTargets.cs:588; W/M/L) seen: W/M/L
- [x] Custom: any address, with your own field name ("file" by default) (Services/UploadService.CloudTargets.cs:651; W/M/L) seen: W/M/L
- [x] Custom: extra headers, one per line (Services/UploadService.CloudTargets.cs:728; W/M/L) seen: W/M/L
- [x] Custom: headers that would break the request are refused with a message (Services/UploadService.CloudTargets.cs:709; W/M/L) seen: W/M/L
- [x] Custom: the link is found by a path like data.url ("url" by default) (Services/UploadService.cs:796; W/M/L) seen: W/M/L
- [x] Custom: otherwise the answer itself or the first link in it is used (Services/UploadService.CloudTargets.cs:702; W/M/L) seen: W/M/L
- [x] Custom, WebDAV, S3 and Immich only work with https (Services/UploadService.cs:470; W/M/L) seen: W/M/L

### Uploads: errors and time
- [x] A file over the limit is refused before sending, with both sizes (Services/UploadService.cs:607; W/M/L) seen: W/M/L
- [x] A missing file is refused with advice (Services/UploadService.cs:587; W/M/L) seen: W
- [x] An empty file is refused with advice (Services/UploadService.cs:595; W/M/L) seen: W/L
- [x] A host with a missing setting names what is missing (Services/UploadService.cs:429; W/M/L) seen: W/L
- [~] An upload may take 2 minutes, plus 1 second for every 64 KB (Services/UploadService.cs:80; W/M/L)
- [~] It stops after 120 seconds without progress, or 25 when there are other hosts to try (Services/UploadService.DeadHosts.cs:52; W/M/L)
- [~] It waits 300 seconds for the answer, or less when there are other hosts to try (Services/UploadService.DeadHosts.cs:59; W/M/L)
- [x] Files over 5 MB to Dropbox, Azure, WebDAV and Amazon S3 ask first, so an old key is refused before sending (Services/UploadService.cs:159; W/M/L) seen: W/L
- [x] A server that can't handle that question gets the file the normal way (Services/UploadService.cs:190; W/M/L) seen: W/M/L
- [x] Host errors are shown in the host's own words, up to 180 characters (Services/UploadService.cs:141; W/M/L) seen: W/M/L
- [x] Web-page errors become plain sentences like "rejected the credentials" (Services/UploadService.cs:129; W/M/L) seen: W/M/L
- [x] No connection says the host could not be reached (Services/UploadService.cs:705; W/M/L) seen: W/M/L
- [x] A locked file or missing permission says so (Services/UploadService.cs:708; W/M/L) seen: W/L
- [x] Answers larger than 1 MB are not read on (Services/HttpContentReader.cs:18; W/M/L) seen: W/L

### AI and Google Lens
- [x] "Open in" lists ChatGPT, Claude, Gemini and Google Lens (UI/OpenInAiMenu.cs:10; W/M/L) seen: W/L
- [x] Google Lens is the default (Services/UploadService.cs:800; W/M/L) seen: W
- [x] For ChatGPT, Claude and Gemini the picture is copied and the site opens, to paste it with Ctrl+V (App/App.Upload.cs:303; W/M/L) seen: W/L
- [x] A kept-open preview says "AI Redirect Ready" (App/App.Upload.cs:303; W/M/L) seen: W/L
- [x] If copying fails, it says to drag the preview in instead (App/App.Upload.cs:308; W/M/L) seen: W
- [x] Google Lens uploads the picture first and then opens Lens with it (App/App.Upload.cs:273; W/M/L) seen: W/L
- [x] Lens uses Temp Hosts by default, or another chosen host (Services/UploadService.cs:802; W/M/L) seen: W/L
- [x] It can follow the host chosen for uploads (UI/Settings/SettingsWindow.UploadsAndMisc.cs:292; W/M/L) seen: L
- [x] If that host fails it tries Litterbox, TmpFiles, Uguu, Gofile, ImgBB, Imgur and Catbox (App/App.Upload.cs:18; W/M/L) seen: L
- [x] Each gets 18 seconds, all together 60 (App/App.Upload.cs:28; W/M/L) seen: L
- [x] Hosts that are not set up are skipped (App/App.Upload.cs:460; W/M/L) seen: L
- [x] From the preview, Lens gives up after 25 seconds (UI/ToastWindow.xaml.cs:22; W/M/L) seen: W/L
- [x] The Lens link is saved in history (App/App.Upload.cs:273; W/M/L) seen: W/L
- [x] A missing capture says it was moved or deleted (App/App.Upload.cs:218; W/M/L) (Rust: says that the file is no longer on disk, with its name) seen: W/L
- [x] If no browser opens, it says so (App/App.Upload.cs:346; W/M/L) seen: W/L
- [x] A test button tries the AI choice and opens it (UI/Settings/SettingsWindow.UploadsAndMisc.cs:485; W/M/L) seen: W/L
- [x] A shortcut for AI captures can be set; none by default (Models/AppSettings.cs:289; W/M/L) seen: W/L
- [x] If the shortcut is in use elsewhere, it asks before taking it over (UI/Settings/SettingsWindow.UploadsAndMisc.cs:710; W/M/L) seen: L

## 5. Settings, sounds, languages, look

### Settings window
- [x] Settings is one window named "OddSnap Settings", 800 x 640 (UI/SettingsWindow.xaml:8; W/M/L) (Rust: named "Settings" on Windows and the Mac) seen: W/L
- [x] Smallest window size is 500 x 440 (UI/SettingsWindow.xaml:10; W/M/L) seen: W/L
- [x] Opening height is 75% of the free screen height, never under 480 or over 634 (UI/Settings/SettingsWindow.Sidebar.cs:19; W/M/L) seen: W
- [x] Window stays 12 inside the edges of the free screen area (UI/SettingsWindow.xaml.cs:230; W/M/L) seen: W
- [x] Window opens in the middle of the screen, also on a screen with other scaling (UI/WindowPlacement.cs:74; W) seen: W
- [x] Opens on the General page (UI/SettingsWindow.xaml:434; W/M/L) seen: M/L
- [-] Title bar is 32 high and says "Settings" (UI/SettingsWindow.xaml:332; W) **Not taken over:** the title bar of Windows stays, with "Settings" and without an icon; its height is that of Windows
- [x] Title text fades to 55% when the window is not active (UI/SettingsWindow.xaml:337; W/M/L) seen: W
- [-] Linux title bar is 46 high, Mac 52 with glass and else 32 (OddSnap.Desktop/UI/OddSnapWindowChrome.cs:16; M/L)
- [-] Window buttons are the system's own (OddSnap.Desktop/UI/OddSnapWindowChrome.cs:68; M/L)
- [x] Hovering the maximize button shows the Windows snap layouts (UI/SnapLayouts.cs:27; W) seen: W
- [x] Window stays hidden until its picture is drawn, so there is no white flash (UI/WindowReveal.cs:24; W) seen: W
- [~] Window appears anyway after 2 seconds if drawing never reports back (UI/WindowReveal.cs:28; W)
- [~] Other pages are built one by one while the app is idle, Capture first (UI/Settings/SettingsWindow.PageFill.cs:59; W/M/L)
- [~] A page that fails to build ahead does not crash the app (UI/Settings/SettingsWindow.PageFill.cs:72; W/M/L)
- [x] Page content is never wider than 1000 (UI/Settings/SettingsWindow.Sidebar.cs:12; W/M/L) seen: W
- [x] Page title is shown at the top in size 28 (UI/SettingsWindow.xaml:466; W/M/L) seen: W
- [-] On Mac with the system menu, our own page title and window title are hidden (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:124; M)
- [x] A new page slides in 28 pixels in 200 ms, from below or above depending on the page order (UI/PageTransition.cs:14; W/M/L) seen: W
- [x] Tabs inside History slide in from the side (UI/Settings/SettingsWindow.Appearance.cs:636; W/M/L) seen: W
- [x] Opening History from the tray jumps to that page and restores a minimized window (UI/SettingsWindow.xaml.cs:354; W/M/L) seen: W/L
- [x] Opening upload settings from elsewhere jumps to Uploads or Stickers and scrolls to the top (UI/Settings/SettingsWindow.Uploads.cs:81; W/M/L) seen: L
- [x] Opening tool shortcuts from elsewhere jumps to Tools and scrolls to the top (UI/Settings/SettingsWindow.Toolbar.cs:231; W/M/L) seen: W
- [x] Colors are checked again when the window becomes active (UI/SettingsWindow.xaml.cs:165; W/M/L) seen: W

### Sidebar
- [x] Sidebar is 220 wide (UI/SettingsWindow.xaml:355; W/M/L) seen: W
- [x] Sidebar shows the logo, "OddSnap" and the version (UI/SettingsWindow.xaml:368; W/M/L) seen: L
- [x] Page 1 is General (UI/SettingsWindow.xaml:434; W/M/L) seen: M/L
- [x] Page 2 is Previews (UI/SettingsWindow.xaml:436; W/M/L) seen: M/L
- [x] Page 3 is Tools (UI/SettingsWindow.xaml:438; W/M/L) seen: M/L
- [x] Page 4 is Capture (UI/SettingsWindow.xaml:440; W/M/L) seen: M/L
- [x] Page 5 is Recording (UI/SettingsWindow.xaml:442; W/M/L) seen: M/L
- [x] Page 6 is OCR (UI/SettingsWindow.xaml:444; W/M/L) seen: M/L
- [x] Page 7 is Stickers (UI/SettingsWindow.xaml:446; W/M/L) seen: M/L
- [x] Page 8, after a line, is History (UI/SettingsWindow.xaml:449; W/M/L) seen: M/L
- [x] Page 9 is Uploads (UI/SettingsWindow.xaml:451; W/M/L) seen: M/L
- [x] Page 10, after a line, is About (UI/SettingsWindow.xaml:454; W/M/L) seen: M/L
- [x] A colored bar slides and stretches to the chosen page in 220 ms (UI/Controls/SlidingIndicator.cs:18; W/M/L) seen: W
- [x] Below 760 wide (times the UI scale) the sidebar goes away (UI/Settings/SettingsWindow.Sidebar.cs:23; W/M/L) seen: W
- [x] A narrow window gets a menu button and a search button in the title bar (UI/Settings/SettingsWindow.Sidebar.cs:68; W/M/L) seen: W/L
- [x] The menu opens over the page with a 200 ms slide (UI/Settings/SettingsWindow.Sidebar.cs:81; W/M/L) seen: W
- [x] Clicking outside closes the menu (UI/Settings/SettingsWindow.Sidebar.cs:98; W/M/L) seen: W
- [x] Esc closes the menu (UI/Settings/SettingsWindow.Sidebar.cs:114; W/M/L) seen: W
- [x] Choosing a page closes the menu (UI/Settings/SettingsWindow.Sidebar.cs:103; W/M/L) seen: W/L
- [x] Opening the menu puts the keyboard on the current page (UI/Settings/SettingsWindow.Sidebar.cs:88; W/M/L) seen: W/L
- [x] The search button opens the menu and puts the cursor in the search box (UI/Settings/SettingsWindow.Sidebar.cs:91; W/M/L) seen: W/L
- [-] Where the Mac draws the menu itself, ours is hidden and never collapses (UI/Settings/SettingsWindow.Sidebar.cs:78; M)
- [-] Mac menu has back and forward buttons for visited pages (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:47; M)
- [-] Mac menu has its own search box that drives our results (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:86; M)
- [-] Mac menu shows the app name, version and logo (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:42; M)
- [-] Mac uses a gear picture for General (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:133; M)
- [-] Sidebar is a round glass panel on macOS 26 (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:153; M)
- [-] Sidebar is a tinted full-height side of the window on Linux (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:154; L)
- [-] Sidebar stays on the side where the system keeps its window buttons (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:142; M/L)

### Settings search
- [x] Search box says "Find a setting" (UI/SettingsWindow.xaml:382; W/M/L) seen: W/M/L
- [x] Search starts at 2 letters (UI/Settings/SettingsWindow.Search.cs:182; W/M/L) seen: W/L
- [x] At most 8 results (UI/Settings/SettingsWindow.Search.cs:197; W/M/L) seen: W/L
- [x] Nothing found shows "No matching settings" (UI/Settings/SettingsWindow.Search.cs:208; W/M/L) seen: W/M/L
- [x] Each result shows the setting name and "Page > Section" (UI/Settings/SettingsWindow.Search.cs:234; W/M/L) seen: W/L
- [x] Finds settings by English words and by the words of the current language (UI/Settings/SettingsWindow.Search.cs:27; W/M/L) seen: W/L
- [x] Tools on the Tools page can be found too (UI/Settings/SettingsWindow.Search.cs:119; W/M/L) seen: W/L
- [x] Settings that are hidden right now are left out (UI/Settings/SettingsWindow.Search.cs:191; W/M/L) seen: W/L
- [x] Every typed word must match, in any order (UI/Settings/SettingsSearchMatcher.cs:52; W/M/L) seen: W/L
- [x] Whole name first, then name start, then word start, then any part, then description (UI/Settings/SettingsSearchMatcher.cs:44; W/M/L) seen: W/L
- [x] Finds other words for the same thing, like hotkey for shortcut or webcam for camera (21 groups) (UI/Settings/SettingsSearchMatcher.cs:8; W/M/L) seen: W/M
- [x] Other words only work from 3 letters (UI/Settings/SettingsSearchMatcher.cs:78; W/M/L) seen: W/L
- [x] Esc empties the search box (UI/Settings/SettingsWindow.Search.cs:254; W/M/L) seen: W/M/L
- [x] Arrow down goes into the results (UI/Settings/SettingsWindow.Search.cs:259; W/M/L) seen: W/L
- [x] Enter opens the first result (UI/Settings/SettingsWindow.Search.cs:264; W/M/L) seen: W/M/L
- [x] Click or Enter opens the chosen result (UI/Settings/SettingsWindow.Search.cs:273; W/M/L) seen: W/L
- [x] Esc in the results goes back to the box (UI/Settings/SettingsWindow.Search.cs:288; W/M/L) seen: W/L
- [x] Clicking outside closes the results (UI/Settings/SettingsWindow.Search.cs:59; W/M/L) seen: W/L
- [x] Opening a result opens a closed section or the History settings tab when needed (UI/Settings/SettingsWindow.Search.cs:319; W/M/L) seen: W/L
- [x] The found setting scrolls into view (UI/Settings/SettingsWindow.Search.cs:309; W/M/L) seen: W/L
- [x] The found setting gets an accent border for 1.2 seconds (UI/Settings/SettingsWindow.Search.cs:357; W/M/L) seen: W/L
- [x] The keyboard goes to the first control of the found setting (UI/Settings/SettingsWindow.Search.cs:314; W/M/L) seen: W/L
- [x] The box is emptied after opening a result (UI/Settings/SettingsWindow.Search.cs:301; W/M/L) seen: W/L

### Saving a change
- [x] Every change is saved at once, no OK button (UI/Settings/SettingsWindow.Recording.cs:511; W/M/L) seen: W/M/L
- [x] A change that fails to save is put back (UI/SettingsWindow.xaml.cs:958; W/M/L) seen: W/L
- [x] A failed save shows "... was not saved. Previous setting restored." on the page (UI/Settings/SettingsWindow.Recording.cs:561; W/M/L) seen: W/M/L
- [x] A failed save also shows an error message with the reason (UI/Settings/SettingsWindow.Recording.cs:562; W/M/L) seen: W/L

### General page: Startup
- [>] Launch on startup: on or off, default on (UI/SettingsWindow.xaml:2265, Models/AppSettings.cs:240; W/M/L)
- [x] Launch on startup default is off in a portable copy (Models/AppSettings.cs:240; W/M/L) seen: W
- [>] A failed startup change is put back with an error (UI/SettingsWindow.xaml.cs:1174; W/M/L)
- [~] In the Store version the startup switch shows what Windows says (UI/Settings/SettingsWindow.Appearance.cs:53; W)
- [>] Create Start Menu shortcut: on or off, default on (UI/SettingsWindow.xaml:2286, Models/AppSettings.cs:241; W/L)
- [x] Start Menu shortcut default is off in a portable copy (Models/AppSettings.cs:241; W/L) seen: W
- [~] Start Menu shortcut is hidden in the Store version (UI/Settings/SettingsWindow.Appearance.cs:50; W)
- [-] Start Menu shortcut is hidden on Mac (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:132; M)
- [-] On Linux it is named "Show in the app menu" (OddSnap.Desktop/Services/UninstallService.cs:30; L)
- [x] Tray icon left click: Area capture, History, Full screen capture, Record, Scroll capture, Settings, Open menu, Do nothing; default Area capture (UI/SettingsWindow.xaml:2307, Models/AppSettings.cs:242; W/M/L) seen: W/M/L
- [-] On Mac it is named "Menu bar icon left click" (OddSnap.Desktop/Localization/mac.json:10; M)

### General page: Appearance
- [x] Interface language: Auto or one of 40 languages, default Auto (UI/SettingsWindow.xaml:2344, Models/AppSettings.cs:255; W/M/L) seen: W/L
- [x] UI scale: 80, 90, 100, 110, 120, 130, 140%, default 100% (UI/SettingsWindow.xaml:2365, Models/AppSettings.cs:254; W/M/L) seen: W/M/L
- [x] UI scale changes all open windows right away (UI/Settings/SettingsWindow.Preferences.cs:416; W/M/L) seen: W/L
- [x] Disable animations: on or off, default off (UI/SettingsWindow.xaml:2415, Models/AppSettings.cs:253; W/M/L) seen: M/L
- [x] There is no light/dark choice, the system decides (UI/SettingsWindow.xaml:2332; W/M/L) seen: L

### General page: Sound
- [x] Sound pack: Default, Custom, Soft, Retro, Shutter, Chime, Pop, Click, Arcade; default Default (UI/SettingsWindow.xaml:2436, Models/AppSettings.cs:305; W/M/L) seen: W/M/L
- [x] Choosing a sound pack plays its capture sound (UI/Settings/SettingsWindow.Recording.cs:220; W/M/L) seen: L
- [x] A play button plays the capture sound again (UI/Settings/SettingsWindow.Sounds.cs:133; W/M/L) seen: L
- [x] A small picture of 24 bars shows the sound and lights up while it plays (UI/Controls/SoundWave.cs:13; W/M/L) seen: W/L
- [x] Choosing Custom without a file asks for one (UI/Settings/SettingsWindow.Recording.cs:200; W/M/L) seen: W/L
- [x] Cancelling that question keeps the old pack (UI/Settings/SettingsWindow.Recording.cs:204; W/M/L) seen: W/L
- [x] With Custom the file name is shown instead of the description (UI/Settings/SettingsWindow.Sounds.cs:58; W/M/L) seen: W/L
- [x] "Change file" button shows only with Custom (UI/Settings/SettingsWindow.Sounds.cs:61; W/M/L) seen: W/L
- [x] Own sound can be wav, mp3, m4a, wma, flac or aac (UI/Settings/SettingsWindow.Sounds.cs:13; W/M/L) seen: W/L
- [x] A file that can't play is refused with "Sound not supported" (UI/Settings/SettingsWindow.Sounds.cs:155; W/M/L) seen: W/L
- [x] Sound volume: slider 0 to 100, steps of 5, default 100 (UI/SettingsWindow.xaml:2505, Models/AppSettings.cs:252; W/M/L) seen: W/M/L
- [x] Volume is saved and heard after the slider rests for 0.25 seconds (UI/Settings/SettingsWindow.Sounds.cs:99; W/M/L) seen: W/L
- [x] A volume change is also saved when the window closes at once (UI/Settings/SettingsWindow.Sounds.cs:101; W/M/L) seen: W/L
- [x] Mute capture sounds: on or off, default off; it mutes every sound (UI/SettingsWindow.xaml:2528, Models/AppSettings.cs:250; W/M/L) seen: M/L

### General page: Back up and reset
- [x] Export settings saves a file, suggested name oddsnap-settings.json (UI/Settings/SettingsWindow.Preferences.cs:25; W/M/L) seen: W/M/L
- [x] A successful export shows "Settings exported" with the file path (UI/Settings/SettingsWindow.Preferences.cs:36; W/M/L) seen: W/M/L
- [x] Export leaves out all keys, tokens and passwords (Services/SensitiveSettingsProtection.cs:20; W/M/L) seen: W/M/L
- [x] Export leaves out the private words list (Services/SensitiveSettingsProtection.cs:63; W/M/L) seen: W/M/L
- [x] A failed export keeps the old export file whole (Services/SettingsService.cs:485; W/M/L) seen: W/L
- [x] Import settings opens a JSON file (UI/Settings/SettingsWindow.Preferences.cs:49; W/M/L) seen: W/M/L
- [x] Import refuses files over 2 MB (UI/Settings/SettingsWindow.Preferences.cs:11; W/M/L) seen: W/M/L
- [x] Import refuses a file that is not a settings file (UI/Settings/SettingsWindow.Preferences.cs:78; W/M/L) seen: W/M/L
- [x] Import needs at least one known setting name in the file (Services/SettingsService.cs:505; W/M/L) seen: W/L
- [x] Import keeps your current keys and passwords when the file has none (Services/SensitiveSettingsProtection.cs:30; W/M/L) seen: W/M/L
- [x] Import uses keys from the file when it has them (Services/SensitiveSettingsProtection.cs:45; W/M/L) seen: W/L
- [x] Import works right away, no restart (UI/Settings/SettingsWindow.Preferences.cs:89; W/M/L) seen: W/M/L
- [x] A failed import puts the old settings back (UI/Settings/SettingsWindow.Preferences.cs:98; W/M/L) seen: W/L
- [x] Export and Import buttons are off while one is running (UI/Settings/SettingsWindow.Preferences.cs:129; W/M/L) seen: W
- [x] Reset puts every setting back to default (UI/Settings/SettingsWindow.Preferences.cs:185; W/M/L) seen: W/L
- [x] Reset asks three times (UI/Settings/SettingsWindow.Preferences.cs:154; W/M/L) seen: W/M/L
- [x] A failed reset puts the old settings back (UI/Settings/SettingsWindow.Preferences.cs:196; W/M/L) seen: W/L

### Previews page: Placement
- [x] Preview position: Right, Left, Top Left, Top Right; default Right (UI/SettingsWindow.xaml:2620, Models/AppSettings.cs:269; W/M/L) seen: W/M/L
- [x] Preview duration: 1.5, 2, 2.5, 3, 4, 5 seconds; default 4 (UI/SettingsWindow.xaml:2658, Models/AppSettings.cs:294; W/M/L) seen: W/M/L
- [x] A duration that is not in the list shows as 2.5 seconds (UI/Settings/SettingsWindow.Appearance.cs:219; W/M/L) seen: W/L

### Previews page: Behavior
- [x] Auto-pin screenshot previews: on or off, default off (UI/SettingsWindow.xaml:2718, Models/AppSettings.cs:297; W/M/L) seen: M/L
- [x] Fade out instead of sliding away: on or off, default off (UI/SettingsWindow.xaml:2738, Models/AppSettings.cs:295; W/M/L) seen: M/L
- [x] Fade-out duration: 1, 2, 3, 5 seconds; default 1 (UI/SettingsWindow.xaml:2759, Models/AppSettings.cs:296; W/M/L) seen: W/M/L
- [x] Fade-out duration is hidden while fading is off (UI/Settings/SettingsWindow.Appearance.cs:223; W/M/L) seen: M/L
- [x] A fade time that is not in the list shows as 3 seconds (UI/Settings/SettingsWindow.Appearance.cs:222; W/M/L) seen: W/L
- [x] Show startup notification: on or off, default off (UI/SettingsWindow.xaml:2797, Models/AppSettings.cs:300; W/M/L) seen: M/L
- [x] Show what's new after an update: on or off, default on (UI/SettingsWindow.xaml:2817, Models/AppSettings.cs:301; W/M/L) seen: M/L
- [x] Close preview after copying: on or off, default off (UI/SettingsWindow.xaml:2837, Models/AppSettings.cs:302; W/M/L) seen: M/L

### Previews page: Preview buttons
- [x] A picture of a preview shows where each button sits (UI/SettingsWindow.xaml:2883; W/M/L) seen: W/L
- [x] There are 10 places: 5 at the top and 5 at the bottom (UI/SettingsWindow.xaml:2887; W/M/L) seen: W/L
- [x] Close: on, top right by default (Models/AppSettings.cs:153; W/M/L) seen: W/L
- [x] Keep open: on, top left by default (Models/AppSettings.cs:155; W/M/L) seen: W/L
- [x] Save: on, bottom right by default (Models/AppSettings.cs:157; W/M/L) seen: W/L
- [x] Copy: off by default, place bottom inner left (Models/AppSettings.cs:160; W/M/L) seen: W/L
- [x] Office export: off by default, place top inner left (Models/AppSettings.cs:162; W/M/L) seen: W/L
- [x] AI redirect: on, bottom left by default (Models/AppSettings.cs:163; W/M/L) seen: W/L
- [x] Delete: off by default, place top inner right (Models/AppSettings.cs:166; W/M/L) seen: W/L
- [x] Share: on, bottom inner right by default (Models/AppSettings.cs:167; W/M/L) seen: W/L
- [x] Edit: off by default, place bottom center (Models/AppSettings.cs:170; W/M/L) seen: W/L
- [x] Pin on top: on, top center by default (Models/AppSettings.cs:171; W/M/L) seen: W/L
- [x] Seven more buttons, all off by default: Upload, Show in folder, Copy text, Print, Make smaller, Save as PDF, Copy file path (UI/Settings/SettingsWindow.Toast.cs:637; W/M/L) seen: W/L
- [x] Unused buttons wait in a "More buttons" shelf (UI/SettingsWindow.xaml:3202; W/M/L) seen: W/L
- [x] Drag a button to another place (UI/Settings/SettingsWindow.Toast.cs:550; W/M/L) seen: W/L
- [x] A drag starts after moving 2 pixels (UI/Settings/SettingsWindow.Toast.cs:586; W/M/L) seen: W
- [x] Clicking a button and then a place also moves it (UI/Settings/SettingsWindow.Toast.cs:247; W/M/L) seen: W/L
- [x] Dropping on another button swaps the two (UI/Settings/SettingsWindow.Toast.cs:602; W/M/L) seen: W/L
- [x] Dropping on the shelf takes the button off (UI/Settings/SettingsWindow.Toast.cs:320; W/M/L) seen: W/L
- [x] Enter or Space picks up and places a button by keyboard (UI/Settings/SettingsWindow.Toast.cs:623; W/M/L) seen: W/L
- [x] The page says which button is selected (UI/SettingsWindow.xaml:2865; W/M/L) seen: L
- [x] Open previews change while you edit (UI/Settings/SettingsWindow.Toast.cs:614; W/M/L) seen: W/L
- [x] Reset layout puts all buttons back without asking (UI/Settings/SettingsWindow.Toast.cs:342; W/M/L) seen: W/L

### Tools page
- [x] Section 1, "Toolbar", lists the tools on the toolbar (UI/SettingsWindow.xaml:483; W/M/L) seen: L
- [x] Section 2, "More menu", lists the tools behind the More button (UI/SettingsWindow.xaml:488; W/M/L) seen: W/L
- [x] Section 3, "Other shortcuts", lists actions without a button (UI/SettingsWindow.xaml:493; W/M/L) seen: W/L
- [x] Other shortcuts are: Copy without saving, Record GIF, Last captured region, Pin last capture on top, Recent captures, Show/hide toolbar (Models/ToolDef.cs:90; W/M/L) seen: W/L
- [x] Tools on the page: 25 tools plus Fullscreen capture, Active window, Scroll capture, Record (Models/ToolDef.cs:53; W/M/L) seen: W/L
- [x] On the toolbar by default: Select, Rectangle, Freeform, Scroll capture, Record, OCR, Color picker, QR/Barcode, Sticker, Arrow, Rectangle shape, Text, Black out (Models/ToolDef.cs:108; W/M/L) seen: W
- [x] Default order is Select, ways to capture, reading tools, then drawing tools (Models/ToolDef.cs:40; W/M/L) seen: W/L
- [x] Select is always on the toolbar and always first (UI/Settings/SettingsWindow.Toolbar.cs:243; W/M/L) seen: W/L
- [x] Each row has a picture, a name, a shortcut, a switch and a menu (UI/Settings/SettingsWindow.Toolbar.cs:67; W/M/L) seen: L
- [x] Tools without a switch: the capture actions and other shortcuts (UI/Settings/SettingsWindow.Toolbar.cs:131; W/M/L) seen: W/L
- [x] The drag handle only shows on the row under the mouse (UI/Settings/SettingsWindow.Toolbar.cs:107; W/M/L) seen: W
- [x] A switched-off tool has a grayer name (UI/Settings/SettingsWindow.Toolbar.cs:153; W/M/L) seen: W/L
- [x] Turning off the last capture tool is refused: "Keep at least one capture tool enabled." (UI/ToolListBuilder.cs:90; W/M/L) seen: W/M/L
- [x] Drag rows to reorder, also between toolbar and More menu (UI/Settings/ToolRowDrag.cs:131; W/M/L) seen: W/L
- [x] The lifted row follows the mouse and the others slide aside in 180 ms (UI/Settings/ToolRowDrag.cs:25; W/M/L) seen: W
- [x] Dragging within 56 pixels of the edge scrolls the page, up to 900 pixels a second (UI/Settings/ToolRowDrag.cs:24; W/M/L) seen: W
- [x] Esc during a drag puts everything back (UI/Settings/ToolRowDrag.cs:229; W/M/L) seen: W/L
- [x] Losing the mouse during a drag puts everything back (UI/Settings/ToolRowDrag.cs:225; W/M/L) seen: W
- [x] Alt+Up and Alt+Down move a row (UI/Settings/SettingsWindow.Toolbar.cs:186; W/M/L) seen: W/L
- [x] Row menu: Move up and Move down, off at the ends (UI/Settings/SettingsWindow.Toolbar.cs:210; W/M/L) seen: W/M/L
- [x] Row menu: Move to More menu, or Pin to toolbar (UI/Settings/SettingsWindow.Toolbar.cs:213; W/M/L) seen: W/M/L
- [x] Row menu: Add or Change shortcut (UI/Settings/SettingsWindow.Toolbar.cs:220; W/M/L) seen: W/L
- [x] Row menu: Clear shortcut (UI/Settings/SettingsWindow.Toolbar.cs:222; W/M/L) seen: W/L
- [x] Right-click on a row opens the same menu (UI/Settings/SettingsWindow.Toolbar.cs:182; W/M/L) seen: W/M/L
- [x] Focus stays on the row that was moved (UI/Settings/SettingsWindow.Toolbar.cs:49; W/M/L) seen: W/L
- [x] Reset toolbar layout brings back default order and places without asking (UI/Settings/SettingsWindow.Toolbar.cs:353; W/M/L) seen: W/M/L
- [x] Reset toolbar layout does not touch shortcuts or switches (UI/Settings/SettingsWindow.Toolbar.cs:360; W/M/L) seen: W/M/L
- [x] A failed layout save puts the old layout back (UI/Settings/SettingsWindow.Toolbar.cs:334; W/M/L) seen: W/L
- [x] Number badge switch exists but is never shown, default on (UI/SettingsWindow.xaml:520, Models/AppSettings.cs:272; W/M/L) seen: W/L

### Shortcut boxes
- [x] An empty shortcut shows "Add shortcut" (UI/ToolListBuilder.cs:136; W/M/L)
- [x] A clicked box shows "Press keys..." (UI/ToolListBuilder.cs:145; W/M/L) seen: W/M/L
- [x] Esc leaves the box without a change (UI/ToolListBuilder.cs:183; W/M/L) seen: W/M
- [x] Tab moves on and is never recorded (Helpers/HotkeyFormatter.cs:137; W/M/L) seen: W/L
- [x] System-wide shortcuts need Ctrl, Alt, Shift or Win (UI/ToolListBuilder.cs:196; W/M/L) seen: W/L
- [x] Print Screen, Scroll Lock, Pause and F1 to F24 work alone (Helpers/HotkeyFormatter.cs:130; W/M/L) seen: W/L
- [x] F1 to F24 alone asks "Use a function key by itself?" (UI/ModifierlessHotkeyConfirmation.cs:15; W/M/L) seen: W
- [x] Drawing tool shortcuts may be a single key, they only work while capturing (UI/ToolListBuilder.cs:300; W/M/L) seen: W/L
- [x] A shortcut already in use asks whether to replace it (UI/ToolListBuilder.cs:218; W/M/L) seen: W/L
- [x] Replacing clears the shortcut of the other tool (UI/ToolListBuilder.cs:231; W/M/L) seen: W/L
- [x] A failed save puts both shortcuts back (UI/ToolListBuilder.cs:245; W/M/L) seen: W/L
- [x] Shortcuts Windows keeps for itself, like Win+Shift+S, can be recorded (UI/WindowsShortcutRecording.cs:14; W) seen: W
- [-] Shortcuts the system keeps for itself can't be recorded (OddSnap.Desktop/UI/OddSnapWindowChrome.cs:115; M/L)
- [x] Shortcuts always read left to right with English digits (UI/ToolListBuilder.cs:43; W/M/L) seen: W
- [x] Rectangle select default: Alt+Shift+S (Models/AppSettings.cs:189; W/M/L)
- [x] OCR default: Alt+Shift+T (Models/AppSettings.cs:192; W/M/L)
- [x] Color picker default: Alt+Shift+C (Models/AppSettings.cs:204; W/M/L)
- [x] Record default: Alt+Shift+R (Models/AppSettings.cs:226; W/M/L)
- [x] Other capture shortcuts are empty by default (Models/AppSettings.cs:208; W/M/L) seen: W/L
- [x] Keys while capturing: 1 Select, 2 Arrow, 3 Curved arrow, 4 Text, 5 Highlight, 6 Blur, 7 Step number, 8 Draw, 9 Line (Models/AppSettings.cs:404; W/M/L) seen: W/L
- [x] Keys while capturing: 0 Ruler, - Magnifier, = Rectangle, [ Circle, ] Emoji, \ Eraser (Models/AppSettings.cs:392; W/M/L) seen: W/L
- [x] Cut out, Black out and Spotlight have no default key (Models/AppSettings.cs:404; W/M/L) seen: W/L
- [x] A switched-off drawing tool loses its default key (Models/AppSettings.cs:433; W/M/L) seen: W/M/L

### Capture page: Capture tool
- [x] Default capture tool: Rectangle, Center, Freeform; default Rectangle (UI/SettingsWindow.xaml:546, Models/AppSettings.cs:270; W/M/L) seen: W/M/L
- [x] Window detection: Off, Windows only; default Windows only (UI/SettingsWindow.xaml:580, Models/AppSettings.cs:245; W/M/L) seen: W/M/L
- [x] Center aspect ratio: Free, Square, 16:9, 4:3, 3:2, 9:16; default Free (UI/SettingsWindow.xaml:610, Models/AppSettings.cs:271; W/M/L) seen: W/M/L
- [x] Scrolling capture mode: Automatic, Manual; default Automatic (UI/SettingsWindow.xaml:656, Models/AppSettings.cs:247; W/M/L) seen: W/M/L
- [x] Capture delay: None, 3, 5, 10 seconds; default None (UI/SettingsWindow.xaml:686, Models/AppSettings.cs:248; W/M/L) seen: W/M/L
- [x] Resize the area before capturing: on or off, default off (UI/SettingsWindow.xaml:724, Models/AppSettings.cs:356; W/M/L) seen: M/L
- [x] Fast capture: on or off, default off, works after a restart (UI/SettingsWindow.xaml:743, Models/AppSettings.cs:322; W/M/L) seen: W

### Capture page: Background
- [x] Add a background to screenshots: on or off, default off (UI/SettingsWindow.xaml:764, Models/AppSettings.cs:338; W/M/L) seen: M/L
- [x] Look: "Choose look" button, hidden while backgrounds are off (UI/SettingsWindow.xaml:783; W/M/L) seen: W/M/L
- [x] Choose look tries the look on your newest screenshot (UI/Settings/SettingsWindow.Backdrop.cs:53; W/M/L) seen: W
- [-] Without a screenshot it uses a picture of the settings window (UI/Settings/SettingsWindow.Backdrop.cs:61; W/M/L) **Not taken over:** without a screenshot it shows the picture that comes with OddSnap
- [x] Cancelling Choose look changes nothing (UI/Settings/SettingsWindow.Backdrop.cs:41; W/M/L) seen: W
- [x] Default look: blue background, no frame, automatic shape, centered (Models/BackdropStyle.cs:56; W/M/L) seen: W/L
- [x] Default look sizes: space 7%, corners 10, shadow 50 (Models/BackdropStyle.cs:74; W/M/L) seen: W/L
- [x] A look used for one screenshot does not replace the automatic look (Models/AppSettings.cs:343; W/M/L) seen: M/L

### Capture page: Private info
- [x] Hide private info: on or off, default off (UI/SettingsWindow.xaml:803, Models/AppSettings.cs:324; W/M/L) seen: W/M/L
- [x] Find private info by itself: on or off, default off, hidden while Hide private info is off (UI/SettingsWindow.xaml:823, Models/AppSettings.cs:326; W/M/L) seen: W/M/L
- [x] Words to hide: comma list, * stands for any characters, default empty (UI/SettingsWindow.xaml:833, Models/AppSettings.cs:328; W/M/L) seen: W/M/L
- [x] Words to hide is hidden while Hide private info is off (UI/SettingsWindow.xaml:831; W/M/L) seen: W/M/L
- [x] Turning it on with no words puts the cursor in the words box (UI/Settings/SettingsWindow.PrivateInfo.cs:33; W/M/L) seen: W/M/L

### Capture page: Overlay
- [x] Toolbar position: Top, Bottom, Left, Right; default Top (UI/SettingsWindow.xaml:854, Models/AppSettings.cs:246; W/M/L) seen: W/M/L
- [x] Show pixel magnifier while selecting: on or off, default on (UI/SettingsWindow.xaml:892, Models/AppSettings.cs:261; W/M/L) seen: M/L
- [x] Show crosshair guides: on or off, default off (UI/SettingsWindow.xaml:912, Models/AppSettings.cs:256; W/M/L) seen: M/L
- [x] Select across all monitors: on or off, default on (UI/SettingsWindow.xaml:932, Models/AppSettings.cs:262; W/L) seen: W/L
- [-] Select across all monitors is hidden on Mac (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:169; M)
- [x] Outline and shadow on drawings: on or off, default on (UI/SettingsWindow.xaml:952, Models/AppSettings.cs:202; W/M/L) seen: W/M/L
- [x] Smooth freehand strokes: on or off, default on (UI/SettingsWindow.xaml:972, Models/AppSettings.cs:200; W/M/L) seen: W/M/L

### Capture page: Output
- [x] Show cursor in captures and recordings: on or off, default off (UI/SettingsWindow.xaml:993, Models/AppSettings.cs:258; W/M/L) seen: W/M/L
- [x] Show OddSnap in screenshots: on or off, default on (UI/SettingsWindow.xaml:1013, Models/AppSettings.cs:259; W/M/L) seen: W/M/L
- [x] Older HDR capture method: on or off, default off (UI/SettingsWindow.xaml:1034, Models/AppSettings.cs:260; W) seen: W
- [-] Older HDR capture method is hidden on Mac and Linux (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:168; M/L)

### Capture page: After capture
- [x] Copy to clipboard: on or off, default on (UI/SettingsWindow.xaml:1055, Models/AppSettings.cs:230; W/M/L) seen: W/M/L
- [x] Show image preview: on or off, default on (UI/SettingsWindow.xaml:1075, Models/AppSettings.cs:230; W/M/L) seen: W/M/L
- [x] These two switches are saved as one of four choices (UI/SettingsWindow.xaml.cs:824; W/M/L) seen: W/M/L
- [x] Show saved file in Explorer: on or off, default off (UI/SettingsWindow.xaml:1095, Models/AppSettings.cs:201; W/M/L) seen: W/M/L
- [x] Open editor after capture: on or off, default off (UI/SettingsWindow.xaml:1115, Models/AppSettings.cs:315; W/M/L) seen: W/M/L
- [x] Keep drawings changeable: on or off, default on (UI/SettingsWindow.xaml:1134, Models/AppSettings.cs:317; W/M/L) seen: W/M/L
- [x] Turning off Keep drawings changeable deletes the drawings kept so far (UI/Settings/SettingsWindow.Recording.cs:70; W/M/L) seen: W/L
- [x] Show recent captures after capture: on or off, default off (UI/SettingsWindow.xaml:1153, Models/AppSettings.cs:231; W/M/L) seen: W/M/L
- [x] Show recent captures can't be changed while capture history is off (UI/Settings/SettingsWindow.Appearance.cs:145; W/M/L) seen: W/L

### Capture page: Saving
- [x] Save screenshots to file: on or off, default on (UI/SettingsWindow.xaml:1173, Models/AppSettings.cs:232; W/M/L) seen: M/L
- [x] Save folder: shown path with a Browse button, default Pictures/OddSnap (UI/SettingsWindow.xaml:1193, Services/AppStoragePaths.cs:41; W/M/L) seen: L
- [x] Portable save folder default is "Screenshots" next to the app (Services/AppStoragePaths.cs:40; W/M/L) seen: W
- [x] Save folder is shown also when saving is off (UI/SettingsWindow.xaml:1205; W/M/L) seen: W/L
- [x] Create monthly subfolders: on or off, default on (UI/SettingsWindow.xaml:1217, Models/AppSettings.cs:238; W/M/L) seen: W/M/L
- [x] File name pattern: text, default {year}-{month}-{day}-{hour}-{min}-{sec}-{rand} (UI/SettingsWindow.xaml:1236, Models/AppSettings.cs:141; W/M/L) seen: W/L
- [x] 15 tag buttons: year, month, day, hour, min, sec, ms, process, date, time, datetime, w, h, aspect, rand (UI/SettingsWindow.xaml.cs:21; W/M/L) seen: W/L
- [x] A live example of the file name is shown below (UI/SettingsWindow.xaml.cs:1035; W/M/L) seen: W/L
- [x] A clicked tag gets a "-" before it when needed (UI/SettingsWindow.xaml.cs:1106; W/M/L) seen: W/L
- [x] Backspace or Delete removes a whole tag (UI/SettingsWindow.xaml.cs:1083; W/M/L) seen: W/L
- [x] An empty pattern goes back to the default (Services/SettingsService.cs:619; W/M/L) seen: W/L
- [x] Ask for file name every time: on or off, default off (UI/SettingsWindow.xaml:1268, Models/AppSettings.cs:233; W/M/L) seen: W/M/L
- [x] Default format: PNG, JPG, BMP, WebP; default PNG (UI/SettingsWindow.xaml:1288, Models/AppSettings.cs:235; W/M/L) seen: W/M/L
- [x] JPG quality: 100, 90, 85, 75, 60; default 85 (UI/SettingsWindow.xaml:1327, Models/AppSettings.cs:265; W/M/L) seen: W/M/L
- [x] JPG quality is hidden unless the format is JPG (UI/SettingsWindow.xaml:1315; W/M/L) seen: W/M/L
- [x] JPG quality from a hand-edited file shows as the nearest lower choice (UI/Settings/SettingsWindow.Appearance.cs:125; W/M/L) seen: W/L
- [x] Max image size: Original, 2160p, 1440p, 1080p, 720p, 480p; default Original (UI/SettingsWindow.xaml:1370, Models/AppSettings.cs:236; W/M/L) seen: W/M/L
- [x] Max file size: any, 1, 5, 10, 25, 50, 100, 500 MB; default any (UI/SettingsWindow.xaml:1416, Models/AppSettings.cs:366; W/M/L) seen: W/M/L

### Recording page: Recording
- [x] Format: GIF, MP4, WebM, MKV; default MP4 (UI/SettingsWindow.xaml:1459, Models/AppSettings.cs:308; W/M/L) seen: W/M/L
- [x] "FFmpeg is not installed" card shows only while it is missing (UI/Settings/SettingsWindow.Recording.cs:341; W/M/L) seen: W/L
- [x] The card's Install button turns into Cancel while it installs (UI/Settings/SettingsWindow.Recording.cs:345; W/M/L) seen: W
- [x] Resolution: Original, 1080p, 720p, 480p max; default Original (UI/SettingsWindow.xaml:1515, Models/AppSettings.cs:309; W/M/L) seen: W/M/L
- [x] FPS: 15, 24, 30, 60; default 60 for video (UI/SettingsWindow.xaml:1553, Models/AppSettings.cs:310; W/M/L) seen: W/M/L
- [x] GIF remembers its own FPS, default 15 (Models/AppSettings.cs:228; W/M/L) seen: W/M/L
- [x] Choosing 60 FPS for GIF becomes 30 the next time settings are read (Services/SettingsService.cs:629; W/M/L) seen: W/L
- [x] An FPS that is not in the list shows as 30 (UI/Settings/SettingsWindow.Recording.cs:310; W/M/L) seen: W/L

### Recording page: Audio
- [x] Audio section is hidden for GIF (UI/Settings/SettingsWindow.Recording.cs:257; W/M/L) seen: W/M/L
- [x] Record microphone: on or off, default off (UI/SettingsWindow.xaml:1601, Models/AppSettings.cs:311; W/M/L) seen: M/L
- [x] Microphone list, default is the system's microphone (UI/Settings/SettingsWindow.Recording.cs:388; W/M/L) seen: M/L
- [x] Without a microphone the list is replaced by "No microphone found" (UI/Settings/SettingsWindow.Recording.cs:398; W/M/L) seen: W
- [x] Record desktop audio: on or off, default on (UI/SettingsWindow.xaml:1629, Models/AppSettings.cs:312; W/M/L) seen: M/L
- [~] Desktop audio device list, default is the system's output (UI/Settings/SettingsWindow.Recording.cs:401; W/M/L)
- [x] Without an output the list is replaced by "No audio output found" (UI/Settings/SettingsWindow.Recording.cs:411; W/M/L) seen: W
- [~] A device that is gone falls back to the first in the list (UI/Settings/SettingsWindow.Recording.cs:396; W/M/L)
- [~] Devices are looked up in the background when the page opens (UI/Settings/SettingsWindow.Recording.cs:317; W/M/L)
- [x] Device names are never translated (UI/Settings/SettingsWindow.Recording.cs:441; W/M/L) seen: W

### Recording page: Before recording
- [x] Resize the area first: on or off, default on (UI/SettingsWindow.xaml:1661, Models/AppSettings.cs:353; W/M/L) seen: M/L
- [x] Countdown: None, 3, 5, 10 seconds; default 3 (UI/SettingsWindow.xaml:1680, Models/AppSettings.cs:354; W/M/L) seen: W/M/L

### Recording page: Clicks and keys
- [x] Show clicks: on or off, default off (UI/SettingsWindow.xaml:1710, Models/AppSettings.cs:370; W/M/L) seen: W/M/L
- [x] Show keys: on or off, default off (UI/SettingsWindow.xaml:1731, Models/AppSettings.cs:371; W/M/L) seen: W/M/L
- [x] Which keys: Shortcuts only, All keys; default Shortcuts only (UI/SettingsWindow.xaml:1738, Models/AppSettings.cs:372; W/M/L) seen: W/M/L
- [x] Which keys is hidden while Show keys is off (UI/Settings/SettingsWindow.RecordingExtras.cs:20; W/M/L) seen: W/M/L

### Recording page: Edit
- [x] Trim automatically: on or off, default off (UI/SettingsWindow.xaml:1764, Models/AppSettings.cs:358; W/M/L) seen: W/M/L
- [x] Amount to cut at the start: Nothing, 0.5, 1, 2, 3, 5, 10 seconds; default 1 (UI/SettingsWindow.xaml:1789, Models/AppSettings.cs:359; W/M/L) seen: W/M/L
- [x] Amount to cut at the end: same choices, default 1 (UI/SettingsWindow.xaml:1801, Models/AppSettings.cs:360; W/M/L) seen: W/M/L
- [x] Amount to cut is hidden while trimming is off (UI/Settings/SettingsWindow.RecordingExtras.cs:23; W/M/L) seen: W/M/L
- [x] Edit after recording: on or off, default on (UI/SettingsWindow.xaml:1827, Models/AppSettings.cs:362; W/M/L) seen: W/M/L

### Recording page: Captions
- [x] Add captions automatically: on or off, default off (UI/SettingsWindow.xaml:1854, Models/AppSettings.cs:368; W/M/L) seen: W
- [x] Speech model: Fast 60 MB, Accurate 190 MB; default Fast (UI/SettingsWindow.xaml:1873, Models/AppSettings.cs:369; W/M/L) seen: W/L
- [x] Turning captions on downloads the model and shows the percent (UI/Settings/SettingsWindow.RecordingExtras.cs:224; W/M/L) seen: W
- [x] Speech model can't be changed while it downloads (UI/Settings/SettingsWindow.RecordingExtras.cs:231; W/M/L) seen: W
- [x] A failed model download shows how to try again (UI/Settings/SettingsWindow.RecordingExtras.cs:256; W/M/L) seen: W

### Recording page: File size and camera
- [x] Max recording size: any, 1, 5, 10, 25, 50, 100, 500 MB; default any (UI/SettingsWindow.xaml:1901, Models/AppSettings.cs:364; W/M/L) seen: W/M/L
- [x] Show camera in recordings: on or off, default off (UI/SettingsWindow.xaml:1935, Models/AppSettings.cs:373; W/M/L) seen: W/L
- [x] Camera list falls back to the first camera (UI/Settings/SettingsWindow.Webcam.cs:47; W/M/L) seen: L
- [x] Without a camera the page says "No camera found." (UI/Settings/SettingsWindow.Webcam.cs:52; W/M/L) seen: W/M
- [x] Camera corner: Bottom right, Bottom left, Top right, Top left; default Bottom right (UI/SettingsWindow.xaml:1967, Models/AppSettings.cs:375; W/M/L) seen: W/M/L
- [x] Camera size: Small, Medium, Large; default Medium (UI/SettingsWindow.xaml:1975, Models/AppSettings.cs:376; W/M/L) seen: W/M/L
- [x] Camera placement is hidden while the camera is off (UI/Settings/SettingsWindow.Webcam.cs:18; W/M/L) seen: W/M/L

### OCR page
- [x] OCR language: Auto or a language the system can read, default Auto (UI/SettingsWindow.xaml:2011, Models/AppSettings.cs:194; W/M/L) seen: W/L
- [x] A line says how many languages are available (UI/Settings/SettingsWindow.Ocr.cs:168; W/M/L) seen: W/L
- [x] Typing in a language list filters it (UI/Settings/SettingsWindow.Ocr.cs:749; W/M/L) seen: W/M/L
- [x] Copy text right away: on or off, default off (UI/SettingsWindow.xaml:2037, Models/AppSettings.cs:197; W/M/L) seen: M/L
- [x] Default source language: default Auto detect (UI/SettingsWindow.xaml:2071, Models/AppSettings.cs:195; W/M/L) seen: M/L
- [x] Default target language: default is the interface language (UI/Settings/SettingsWindow.Ocr.cs:226, Models/AppSettings.cs:196; W/M/L) seen: M/L
- [x] Translation engine: Local model, Argos Translate, Google Translate; default Local model (UI/SettingsWindow.xaml:2121, Models/AppSettings.cs:199; W/M/L) seen: W/M/L
- [x] Local model row: Install or Uninstall, with progress (UI/SettingsWindow.xaml:2170; W/M/L) seen: W/L
- [x] Argos Translate row: Install or Uninstall, with progress (UI/SettingsWindow.xaml:2199; W/M/L) seen: W/L
- [x] A running install can be cancelled (UI/Settings/SettingsWindow.Ocr.cs:315; W/M/L) seen: L
- [x] Uninstalling an engine asks first (UI/Settings/SettingsWindow.Ocr.cs:360; W/M/L) seen: W/L
- [x] An engine is chosen by itself after it installs (UI/Settings/SettingsWindow.Ocr.cs:458; W/M/L) seen: W/L
- [x] Rows say "Checking install state..." until it is known (UI/Settings/SettingsWindow.Ocr.cs:79; W/M/L) seen: L
- [x] Google Translate API key: hidden box, default empty (UI/SettingsWindow.xaml:2230, Models/AppSettings.cs:198; W/M/L) seen: W/M/L

### Stickers page
- [x] Sticker provider: None, Remove.bg, Photoroom, Local model; default Local model (UI/SettingsWindow.xaml:4000, Services/StickerService.cs:33; W/M/L) seen: W/M/L
- [x] remove.bg API key shows only for Remove.bg (UI/Settings/SettingsWindow.Uploads.cs:97; W/M/L) seen: W/M/L
- [x] Photoroom API key shows only for Photoroom (UI/Settings/SettingsWindow.Uploads.cs:98; W/M/L) seen: W/M/L
- [x] Local model settings show only for Local model (UI/Settings/SettingsWindow.Uploads.cs:99; W/M/L) seen: W/M/L
- [x] Run on: CPU or GPU (CUDA), default CPU (UI/SettingsWindow.xaml:4068, Services/StickerService.cs:39; W/L) seen: W/L
- [-] Run on is hidden on Mac (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:177; M)
- [x] CPU model: BRIA RMBG, BiRefNet Lite, ISNet General Use, U2Netp; default U2Netp (UI/SettingsWindow.xaml:4093, Services/StickerService.cs:37; W/M/L) seen: W/M/L
- [x] GPU model: same list, default BiRefNet Lite (UI/SettingsWindow.xaml:4119, Services/StickerService.cs:38; W/M/L) seen: W/L
- [x] Only the model list for the chosen processor is shown (UI/Settings/SettingsWindow.Uploads.cs:256; W/M/L) seen: W/L
- [~] One button does Download model, then Set up model, then Remove model (UI/Settings/SettingsWindow.Uploads.cs:150; W/M/L)
- [x] Copy details button shows only after a failure (UI/Settings/SettingsWindow.Uploads.cs:166; W/M/L) seen: W/L
- [x] Advanced: Open engine project (UI/SettingsWindow.xaml:4170; W/M/L) seen: W/L
- [x] Advanced: Remove all models, shown only when there are any, asks first (UI/Settings/SettingsWindow.Uploads.cs:165; W/M/L) seen: W/L
- [~] Advanced: Uninstall rembg, shown only when installed, asks first (UI/Settings/SettingsWindow.Uploads.cs:159; W/M/L)
- [x] Add drop shadow: on or off, default off (UI/SettingsWindow.xaml:4202, Services/StickerService.cs:40; W/M/L) seen: M/L
- [x] Add white outline: on or off, default off (UI/SettingsWindow.xaml:4222, Services/StickerService.cs:41; W/M/L) seen: M/L

### History page: Settings tab
- [x] History page has two tabs: Captures and Settings (UI/SettingsWindow.xaml:3536; W/M/L) seen: L
- [x] Save capture history: on or off, default on (UI/SettingsWindow.xaml:3810, Models/AppSettings.cs:249; W/M/L) seen: M/L
- [x] Auto-clear history: Never, 1 day, 7 days, 30 days, 3 months; default Never (UI/SettingsWindow.xaml:3830, Models/AppSettings.cs:273; W/M/L) seen: W/M/L
- [x] Choosing an auto-clear time clears old items at once (UI/Settings/SettingsWindow.Recording.cs:104; W/M/L) seen: W/L
- [x] Also delete the saved files: on or off, default off, goes to the Recycle Bin, or the trash on Mac and Linux (UI/SettingsWindow.xaml:3872, Models/AppSettings.cs:274; W/M/L) seen: W/M/L
- [x] Show image search bar: on or off, default on (UI/SettingsWindow.xaml:3897, Models/AppSettings.cs:276; W/M/L) seen: M/L
- [x] Find screenshots by their text: on or off, default on (UI/SettingsWindow.xaml:3917, Models/AppSettings.cs:279; W/M/L) seen: M/L
- [x] Search index: Reset cache button, asks first (UI/SettingsWindow.xaml:3937; W/M/L) seen: W/L
- [x] A failed index reset leaves the old index in place (UI/Settings/SettingsWindow.Preferences.cs:897; W/M/L) seen: W
- [x] Show search diagnostics: on or off, default off (UI/SettingsWindow.xaml:3965, Models/AppSettings.cs:278; W/M/L) seen: W/M/L
- [x] Filters menu: File name, default on (UI/SettingsWindow.xaml:3687, Models/AppSettings.cs:275; W/M/L) seen: W/M/L
- [x] Filters menu: OCR text, default on (UI/SettingsWindow.xaml:3692, Models/AppSettings.cs:275; W/M/L) seen: W/M/L
- [x] Filters menu: Exact match, default off (UI/SettingsWindow.xaml:3698, Models/AppSettings.cs:277; W/M/L) seen: W/M/L

### Uploads page: Destination
- [x] Upload service: default None (UI/SettingsWindow.xaml:4260, Models/AppSettings.cs:288; W/M/L) seen: L
- [x] Services in order: None, Recommended: free, no setup, Litterbox, tmpfiles.org, Uguu, Gofile, Catbox, file.io, Imgur, ImgBB, imgpile, Gyazo (UI/SettingsWindow.xaml:4267; W/M/L) seen: W/L
- [x] Then: Dropbox, Google Drive, OneDrive, Azure Blob, GitHub, Immich, FTP, SFTP, WebDAV, S3 / R2 / B2, Custom HTTP (UI/SettingsWindow.xaml:4279; W/M/L) seen: W/L
- [x] Each service has its own logo in the list (UI/Settings/SettingsWindow.UploadsAndMisc.cs:1799; W/M/L) seen: W
- [x] One-color logos follow light and dark mode (UI/Settings/SettingsWindow.UploadsAndMisc.cs:1525; W/M/L) seen: W
- [x] Only the chosen service's fields are shown (UI/Settings/SettingsWindow.UploadsAndMisc.cs:123; W/M/L) seen: W/L
- [x] Imgur: Client ID and access token (UI/SettingsWindow.xaml:4296; W/M/L) seen: W/L
- [x] ImgBB: API key (UI/SettingsWindow.xaml:4330; W/M/L) seen: W/L
- [x] imgpile: API token (UI/SettingsWindow.xaml:4354; W/M/L) seen: W/L
- [x] Catbox: no setup (UI/SettingsWindow.xaml:4375; W/M/L) seen: W/L
- [x] Litterbox: no setup, says files expire after 72 hours (UI/SettingsWindow.xaml:4388; W/M/L) seen: W/L
- [x] Gyazo: access token (UI/SettingsWindow.xaml:4404; W/M/L) seen: W/L
- [x] file.io: no setup, says files go after 1 download (UI/SettingsWindow.xaml:4428; W/M/L) seen: W/L
- [x] Uguu: no setup, says files expire after 48 hours (UI/SettingsWindow.xaml:4444; W/M/L) seen: W/L
- [x] tmpfiles.org: no setup (UI/SettingsWindow.xaml:4459; W/M/L) seen: W/L
- [x] Gofile: no setup (UI/SettingsWindow.xaml:4474; W/M/L) seen: W/L
- [x] S3 / R2 / B2: endpoint, bucket, region (default auto), access key, secret key, optional public address (UI/SettingsWindow.xaml:4490, Services/UploadService.cs:786; W/M/L) seen: W/M/L
- [x] Dropbox: access token and folder, default folder OddSnap (UI/SettingsWindow.xaml:4559, Services/UploadService.cs:740; W/M/L) seen: W/L
- [x] Google Drive: access token and optional folder ID (UI/SettingsWindow.xaml:4574; W/M/L) seen: W/L
- [x] OneDrive: access token and folder, default folder OddSnap (UI/SettingsWindow.xaml:4589, Services/UploadService.cs:748; W/M/L) seen: W/L
- [x] Azure Blob: container SAS address (UI/SettingsWindow.xaml:4604; W/M/L) seen: W/L
- [x] GitHub: token, repo, branch (default main) (UI/SettingsWindow.xaml:4614, Services/UploadService.cs:756; W/M/L) seen: W/L
- [x] Immich: server address and API key (UI/SettingsWindow.xaml:4634; W/M/L) seen: W/L
- [x] FTP: address, user name, password, optional public address (UI/SettingsWindow.xaml:4649; W/M/L) seen: W/L
- [x] SFTP: host, port (default 22), user name, password, folder (default /), optional public address, server fingerprint (UI/SettingsWindow.xaml:4662, Services/UploadService.cs:771; W/M/L) seen: W/L
- [x] WebDAV: address, user name, password, optional public address (UI/SettingsWindow.xaml:4681; W/M/L) seen: W/L
- [x] Custom HTTP: upload address (UI/SettingsWindow.xaml:4703; W/M/L) seen: W/L
- [x] Custom HTTP: name of the file field, default file (UI/SettingsWindow.xaml:4712, Services/UploadService.cs:795; W/M/L) seen: W/L
- [x] Custom HTTP: where the link is in the answer, default url (UI/SettingsWindow.xaml:4721, Services/UploadService.cs:796; W/M/L) seen: W/L
- [x] Custom HTTP: extra headers, one per line (UI/SettingsWindow.xaml:4730; W/M/L) seen: W/M/L
- [-] Fields are saved at every letter you type (UI/Settings/SettingsWindow.UploadsAndMisc.cs:1135; W/M/L) **Not taken over:** settings-window/src/window.rs:41 comment: "Text is saved a moment after someone wrote it." (450 ms, and at once when the window closes)
- [x] A port that is not a number is ignored (UI/Settings/SettingsWindow.UploadsAndMisc.cs:990; W/M/L) seen: W/M/L
- [x] Secret boxes show dots with "Hidden for safety. Paste a new value to replace it." (UI/SettingsWindow.xaml:4323; W/M/L) seen: W

### Uploads page: Auto-upload and test
- [x] Auto-upload screenshots: on or off, default on (UI/SettingsWindow.xaml:4755, Models/AppSettings.cs:285; W/M/L) seen: M/L
- [x] Auto-upload GIFs: on or off, default off (UI/SettingsWindow.xaml:4775, Models/AppSettings.cs:286; W/M/L) seen: M/L
- [x] Auto-upload videos: on or off, default off (UI/SettingsWindow.xaml:4795, Models/AppSettings.cs:287; W/M/L) seen: M/L
- [x] Nothing is uploaded by itself while the service is None, also with auto-upload on (App/App.Capture.Handlers.cs:228, App/App.Capture.cs:237; W/M/L) seen: W/M/L
- [x] Test upload sends a tiny picture to the chosen service (UI/Settings/SettingsWindow.UploadsAndMisc.cs:1181; W/M/L) seen: W/M/L
- [x] Test upload is hidden while the service is None (UI/Settings/SettingsWindow.UploadsAndMisc.cs:156; W/M/L) seen: L
- [x] Test upload gives up after 20 seconds (UI/SettingsWindow.xaml.cs:20; W/M/L) seen: W/M/L
- [x] A good test shows "Upload works" with the link (UI/Settings/SettingsWindow.UploadsAndMisc.cs:1258; W/M/L) seen: W/M/L
- [x] A bad test shows the service name and the reason (UI/Settings/SettingsWindow.UploadsAndMisc.cs:1267; W/M/L) seen: W/M/L
- [x] When a service limits requests, the message says to wait or try another (UI/Settings/SettingsWindow.UploadsAndMisc.cs:1377; W/M/L) seen: W/M/L
- [x] Closing the window stops a running test (UI/Settings/SettingsWindow.UploadsAndMisc.cs:1361; W/M/L) seen: W/M/L

### Uploads page: AI tools
- [x] AI tools are in a closed section (UI/SettingsWindow.xaml:4852; W/M/L) seen: M/L
- [x] AI tool: None, ChatGPT, Claude, Gemini, Google Lens; default Google Lens (UI/SettingsWindow.xaml:4868, Services/UploadService.cs:800; W/M/L) seen: W/M/L
- [x] AI Redirect hotkey: default empty, with a clear button (UI/SettingsWindow.xaml:4898, Models/AppSettings.cs:289; W/M/L) seen: W/L
- [x] AI Redirect hotkey follows the same rules as other shortcuts (UI/Settings/SettingsWindow.UploadsAndMisc.cs:680; W/M/L) seen: W/L
- [x] A key already used by a capture tool asks before replacing (UI/Settings/SettingsWindow.UploadsAndMisc.cs:706; W/M/L) seen: W/L
- [x] Test AI redirect opens the AI tool in the browser (UI/Settings/SettingsWindow.UploadsAndMisc.cs:540; W/M/L) seen: W/L
- [x] Test with Google Lens uploads a tiny picture first, then opens Lens (UI/Settings/SettingsWindow.UploadsAndMisc.cs:514; W/M/L) seen: L
- [x] Test AI redirect is hidden while the tool is None (UI/Settings/SettingsWindow.UploadsAndMisc.cs:300; W/M/L) seen: W/M/L
- [x] Synced with Images uploads: on or off, default off, only for Google Lens (UI/SettingsWindow.xaml:4970, Services/UploadService.cs:801; W/M/L) seen: W/M/L
- [x] Lens upload service: same list without None, default Recommended free (UI/SettingsWindow.xaml:4992, Services/UploadService.cs:802; W/M/L) seen: W/L
- [x] Lens upload service can't be changed while synced (UI/Settings/SettingsWindow.UploadsAndMisc.cs:291; W/M/L) seen: W/M/L

### About page
- [x] OddSnap row shows the version and whether it is up to date (UI/Settings/SettingsWindow.Updates.cs:102; W/M/L) seen: W/L
- [x] Updates are checked when Settings opens (UI/SettingsWindow.xaml.cs:153; W/M/L) seen: W/L
- [x] Check now button (UI/SettingsWindow.xaml:3295; W/M/L) seen: W/M/L
- [x] The button becomes Update when OddSnap can install it, else Open release (UI/Settings/SettingsWindow.Updates.cs:105; W/M/L) seen: L
- [x] A running update shows progress and can be cancelled (UI/Settings/SettingsWindow.Updates.cs:42; W/M/L) seen: W/L
- [~] Update check gives up after 20 seconds (UI/Settings/SettingsWindow.Updates.cs:15; W/M/L)
- [x] Update download gives up after 60 seconds without progress (UI/Settings/SettingsWindow.Updates.cs:16; W/M/L) seen: W/L
- [x] A failed check shows the real reason (UI/Settings/SettingsWindow.Updates.cs:124; W/M/L) seen: W/L
- [~] The Store version opens the Microsoft Store for updates (UI/Settings/SettingsWindow.Updates.cs:27; W)
- [x] FFmpeg row: version, and Install, Update or Check now (UI/Settings/SettingsWindow.Dependencies.cs:38; W/M/L) seen: W/L
- [x] Python row: version, and Install, Update or Check now (UI/Settings/SettingsWindow.Dependencies.cs:39; W/M/L) seen: W/L
- [x] These rows show progress with Cancel while installing (UI/Settings/SettingsWindow.Dependencies.cs:142; W/M/L) seen: L
- [x] A missing part shows "Not installed" with a link to its website (UI/Settings/SettingsWindow.Dependencies.cs:122; W/M/L) seen: W/L
- [x] A copy you put there yourself opens its website to update (UI/Settings/SettingsWindow.Dependencies.cs:265; W/M/L) seen: W
- [x] Looking up versions gives up after 60 seconds (UI/Settings/SettingsWindow.Dependencies.cs:19; W/M/L) seen: W/L
- [x] On Mac and Linux no newer FFmpeg or Python is ever looked up (OddSnap.Desktop/Services/SystemParts.cs:98; M/L) seen: L
- [x] Automatically check for updates: on or off, default on (UI/SettingsWindow.xaml:3317, Models/AppSettings.cs:243; W/M/L) seen: W/M/L
- [~] Automatic updates switch is hidden in the Store version (UI/Settings/SettingsWindow.Appearance.cs:182; W)
- [x] How it works opens a moving demo with 4 steps (UI/SettingsWindow.xaml:3346; W/M/L) seen: W/L
- [x] Clicking a step in the demo jumps to it (UI/Controls/CaptureTutorial.cs:116; W/M/L) seen: W/L
- [x] The demo shows your real capture shortcut (UI/Controls/CaptureTutorial.cs:52; W/M/L) seen: L
- [x] The demo loops every 12.8 seconds (UI/Controls/CaptureDemo.cs:23; W/M/L) seen: W/L
- [x] With animations off each demo step is a still picture (UI/Controls/CaptureTutorial.cs:149; W/M/L) seen: W/L
- [x] Issues link opens the browser (UI/SettingsWindow.xaml:3362; W/M/L) seen: W/L
- [x] Diagnostic logs: on or off, default on, works at once (UI/SettingsWindow.xaml:3378, Models/AppSettings.cs:330; W/M/L) seen: W/M/L
- [x] Source code link (UI/SettingsWindow.xaml:3401; W/M/L) seen: L
- [x] Releases link, hidden in the Store version (UI/SettingsWindow.xaml:3417; W/M/L) seen: W/L
- [x] License link says GPL-3.0 (UI/SettingsWindow.xaml:3433; W/M/L) seen: W/L
- [x] Ko-fi link (UI/SettingsWindow.xaml:3456; W/M/L) seen: W/L
- [x] PayPal link (UI/SettingsWindow.xaml:3477; W/M/L) seen: W/L
- [x] A link that can't open shows an error (UI/Settings/SettingsWindow.Recording.cs:652; W/M/L) seen: W
- [x] Uninstall OddSnap button, captures in Pictures stay (UI/SettingsWindow.xaml:3494; W/M/L) seen: L
- [x] Logo, version and "Free and open source screenshot tool" at the bottom (UI/SettingsWindow.xaml:3515; W/M/L) seen: W/L

### Settings file: place
- [x] File is settings.json in the OddSnap folder of the user's app data (Services/AppStoragePaths.cs:27; W/M/L) seen: W/L
- [~] Store version keeps it in the package's own folder (Services/AppStoragePaths.cs:69; W)
- [x] Portable copy keeps it in an "OddSnap" folder next to the app (Services/AppStoragePaths.cs:60; W/M/L) seen: W/L
- [x] That folder is "OddSnap Data" when the program itself has that name (Services/AppStoragePaths.cs:61; M/L) seen: L
- [x] A portable copy with older data in app data keeps using that (Services/AppStoragePaths.cs:84; W/M/L) seen: W
- [x] Portable data left in an update folder is moved out (Services/AppStoragePaths.cs:115; W) seen: W
- [x] Without a file, older settings from app data are copied: OddSnap first, then Yoink (Services/SettingsService.cs:408; W/M/L) seen: W/L
- [x] A portable copy never takes the settings of an installed one (Services/SettingsService.cs:405; W/M/L) seen: W/L

### Settings file: format, backup and repair
- [x] File is readable JSON with line breaks (Services/SettingsJson.cs:10; W/M/L) seen: W
- [x] Choices are stored as numbers, so their order must stay the same (Models/AppSettings.cs:3; W/M/L) seen: W
- [x] Settings missing in the file get their default (Services/SettingsService.cs:520; W/M/L) seen: W/L
- [x] Changes are written 0.35 seconds after the last one (Services/SettingsService.cs:39; W/M/L) seen: W
- [x] Closing the app writes at once (Services/SettingsService.cs:278; W/M/L) seen: W
- [~] Settings are read ahead at start to open faster (Services/SettingsService.cs:99; W/M/L)
- [x] A file in use by another program is tried 30 times, 0.1 seconds apart (Services/SettingsService.cs:163; W/M/L) seen: W
- [x] Every good read makes a copy named settings.json.bak (Services/SettingsService.cs:132; W/M/L) seen: W/L
- [x] A broken file is replaced by that copy (Services/SettingsService.cs:149; W/M/L) seen: W/M/L
- [x] Without a good copy, defaults are used (Services/SettingsService.cs:151; W/M/L) seen: W/M/L
- [x] The broken file is kept as settings.json.unused-date-time (Services/SettingsService.cs:210; W/M/L) seen: W/M/L
- [x] The file is written whole to .tmp first, then swapped in (Services/SettingsService.cs:192; W/M/L) seen: W
- [x] If swapping fails, it is written directly (Services/SettingsService.cs:328; W/M/L) seen: W/L
- [x] A failed write tells the app, which can warn you (Services/SettingsService.cs:390; W/M/L) seen: W/L

### Settings file: secrets
- [x] Keys and passwords are scrambled in the file with the Windows account (Services/SensitiveSettingsProtection.cs:105; W) seen: W
- [x] On Mac and Linux they are scrambled with a key in secrets.key (OddSnap.Desktop/Services/Secrets.cs:16; M/L) seen: M/L
- [x] Only the user can read secrets.key (OddSnap.Desktop/Services/Secrets.cs:23; M/L) seen: M/L
- [x] Scrambled values start with dpapi:v1: (Services/SensitiveSettingsProtection.cs:10; W/M/L) seen: W/M/L
- [-] If scrambling fails, the value is saved as plain text (Services/SensitiveSettingsProtection.cs:111; W/M/L) **Not taken over:** pages/src/values.rs:252 comment: "It is never written as plain text."
- [x] A value that can't be read back stays as it is (Services/SensitiveSettingsProtection.cs:128; W/M/L) seen: W/L
- [x] Old plain-text keys are read and scrambled at the next save (Services/SensitiveSettingsProtection.cs:119; W/M/L) seen: W/M/L
- [x] Scrambled: Google Translate key (Services/SensitiveSettingsProtection.cs:62; W/M/L) seen: W/M/L
- [x] Scrambled: Words to hide (Services/SensitiveSettingsProtection.cs:63; W/M/L) seen: W/M/L
- [x] Scrambled: Imgur client ID and token, ImgBB, imgpile and Gyazo keys (Services/SensitiveSettingsProtection.cs:70; W/M/L) seen: W/L
- [x] Scrambled: Dropbox, Google Drive, OneDrive, Azure, GitHub and Immich keys (Services/SensitiveSettingsProtection.cs:75; W/M/L) seen: W/L
- [x] Scrambled: FTP, SFTP and WebDAV passwords (Services/SensitiveSettingsProtection.cs:81; W/M/L) seen: W/L
- [x] Scrambled: S3 access key and secret key (Services/SensitiveSettingsProtection.cs:84; W/M/L) seen: W/L
- [x] Scrambled: custom HTTP headers (Services/SensitiveSettingsProtection.cs:86; W/M/L) seen: W/L
- [x] Scrambled: remove.bg and Photoroom keys (Services/SensitiveSettingsProtection.cs:91; W/M/L) seen: W/L

### Settings file: fixing odd values
- [x] Unknown choices go back to the default (Services/SettingsService.cs:586; W/M/L) seen: W/L
- [x] UI scale is kept between 80 and 140% (Services/SettingsService.cs:538; W/M/L) seen: W/L
- [x] Preview time is kept between 0.75 and 30 seconds (Services/SettingsService.cs:633; W/M/L) seen: W/L
- [x] Fade time is kept between 0.25 and 10 seconds (Services/SettingsService.cs:634; W/M/L) seen: W/L
- [x] JPG quality is kept between 1 and 100 (Services/SettingsService.cs:626; W/M/L) seen: W/L
- [x] Sound volume is kept between 0 and 100 (Services/SettingsService.cs:625; W/M/L) seen: W/L
- [x] Max image size is 0 or between 128 and 16384 (Services/SettingsService.cs:622; W/M/L) seen: W/L
- [x] Max file sizes are kept between 0 and 10000 MB (Services/SettingsService.cs:627; W/M/L) seen: W/L
- [x] GIF FPS is kept between 5 and 30, zero or less becomes 15 (Services/SettingsService.cs:629; W/M/L) seen: W/L
- [x] Video FPS is kept between 5 and 60, zero or less becomes 60 (Services/SettingsService.cs:630; W/M/L) seen: W/L
- [x] Capture delay other than 3, 5 or 10 becomes none (Services/SettingsService.cs:631; W/M/L) seen: W/L
- [x] Countdown other than 0, 5 or 10 becomes 3 (Services/SettingsService.cs:632; W/M/L) seen: W/L
- [x] Save folder may use names like %USERPROFILE% (Services/SettingsService.cs:643; W/M/L) seen: W/L
- [x] A save folder that is not valid becomes the default (Services/SettingsService.cs:651; W/M/L) seen: W/L
- [x] Unknown language becomes Auto (Services/SettingsService.cs:539; W/M/L) seen: W/L
- [x] Unsafe shortcuts without Ctrl, Alt, Shift or Win are cleared (Services/SettingsService.cs:664; W/M/L) seen: W/L
- [x] Two preview buttons on one place: the later one moves to a free place (Services/SettingsService.cs:831; W/M/L) seen: W/L
- [x] Unknown tool names are dropped (Services/SettingsService.cs:789; W/M/L) seen: W/L
- [x] A tool list without any capture tool gets Rectangle select (Services/SettingsService.cs:755; W/M/L) seen: W/L
- [x] An empty tool list means all tools (Services/SettingsService.cs:752; W/M/L) seen: W/L
- [x] New tools are added at the end of your own toolbar order (Services/SettingsService.cs:771; W/M/L) seen: W/L
- [x] An empty toolbar pin list is kept, only Select stays (Services/SettingsService.cs:780; W/M/L) seen: W/L

### Settings file: upgrades from older versions
- [x] Cut out, Black out and Spotlight are switched on once for people with their own tool list (Services/SettingsService.cs:218; W/M/L) seen: W/L
- [x] The old default file name pattern becomes the new one (Services/SettingsService.cs:534; W/M/L) seen: W/L
- [x] Old "compress history" with PNG becomes JPG (Services/SettingsService.cs:531; W/M/L) seen: W/L
- [x] Old single sticker model is used for the CPU model, BiRefNet Lite becomes U2Netp (Services/SettingsService.cs:558; W/M/L) seen: W/L
- [x] Old sticker provider 0 becomes Local model (Services/SettingsService.cs:566; W/M/L) seen: W/L
- [x] The closed service transfer.sh becomes Recommended free (Services/SettingsService.cs:573; W/M/L) seen: W/L
- [x] The same for the Lens upload service (Services/SettingsService.cs:575; W/M/L) seen: W/L
- [x] "Claude Opus" becomes Claude (Services/SettingsService.cs:577; W/M/L) seen: W/L
- [x] The old startup notification choice is ignored, because it was on for everyone (Models/AppSettings.cs:299; W/M/L) seen: W/L

### Settings that no page shows
- [x] Drawing look: color, text color, line weight, filled shapes, hand-drawn style (Models/AnnotationPreferences.cs:9; W/M/L) seen: W
- [x] Text look: font, size, bold, italic, outline, shadow, background (Models/AnnotationPreferences.cs:15; W/M/L) seen: W
- [x] Saved colors, default red only (Models/AnnotationPreferences.cs:25; W/M/L) seen: W/L
- [x] Favorite fonts, default none (Models/AnnotationPreferences.cs:26; W/M/L) seen: W/L
- [x] Last used capture tool, default Rectangle (Models/AppSettings.cs:244; W/M/L) seen: W/L
- [x] Last captured area, default empty (Models/AppSettings.cs:280; W/M/L) seen: W/L
- [~] Setup finished or not, default not (Models/AppSettings.cs:266; W/M/L)
- [x] Version whose news was last shown (Models/AppSettings.cs:268; W/M/L) seen: W/L
- [x] Old switch for window detection, default on (Models/AppSettings.cs:263; W/M/L) seen: W/L
- [x] Compress history, default off (Models/AppSettings.cs:264; W/M/L) seen: W/L
- [x] Program to open each file type with, default empty (Models/AppSettings.cs:304; W/M/L) seen: W/L
- [x] Which new tools were already introduced (Models/AppSettings.cs:334; W/M/L) seen: W/L
- [x] Folder inside the GitHub repo, default uploads (Services/UploadService.cs:757; W/M/L) seen: W/L
- [x] Folder inside the S3 bucket, default empty (Services/UploadService.cs:790; W/M/L) seen: W/M/L
- [x] Old single sticker model (Services/StickerService.cs:36; W/M/L) seen: W
- [x] Old ruler shortcut pair, not used any more (Models/AppSettings.cs:218; W/M/L) seen: W

### Sounds
- [x] Capture sound plays when a screenshot is taken (UI/ToastWindow.Static.cs:58; W/M/L) seen: L
- [x] Color sound plays when a color is picked (App/App.Capture.cs:796; W/M/L) seen: L
- [x] Text sound plays when text is read (App/App.Capture.Handlers.cs:608; W/M/L) seen: L
- [x] Text sound also plays when text is copied from the text window (UI/OcrResultWindow.xaml.cs:197; W/M/L) seen: L
- [x] Scan sound plays when a code is found (App/App.Capture.cs:677; W/M/L) seen: L
- [x] Record start sound plays when a recording starts (Capture/RecordingForm.Recording.cs:99; W/M/L) seen: L
- [x] Record stop sound plays when a recording stops (Capture/RecordingForm.Recording.cs:164; W/M/L) seen: L
- [x] Scrolling capture uses the same start and stop sounds (Capture/ScrollingCaptureForm.cs:296; W/M/L) seen: L
- [x] Upload start and upload done have their own sounds (App/App.Upload.cs:98; W/M/L) seen: L
- [x] Error sound plays with error messages (UI/ToastWindow.Static.cs:56; W/M/L) seen: L
- [x] Sounds are made by the app itself, not from files, except Shutter (Services/SoundPackSynth.cs:16; W/M/L) seen: L
- [x] Default is a soft tap (Services/SoundPackSynth.cs:143; W/M/L) seen: L
- [x] Soft is a wooden marimba (Services/SoundPackSynth.cs:163; W/M/L) seen: L
- [x] Retro is an 80s electric piano (Services/SoundPackSynth.cs:172; W/M/L) seen: L
- [x] Shutter is a recorded camera (Services/SoundPackSynth.cs:55; W/M/L) seen: L
- [x] Chime is a glass bar (Services/SoundPackSynth.cs:185; W/M/L) seen: L
- [x] Pop is a water drop (Services/SoundPackSynth.cs:195; W/M/L) seen: L
- [x] Click is a keyboard key (Services/SoundPackSynth.cs:208; W/M/L) seen: L
- [x] Arcade is an old game console (Services/SoundPackSynth.cs:233; W/M/L) seen: L
- [x] Custom plays your file for captures, and Default for everything else (Services/SoundService.cs:70; W/M/L) seen: L
- [x] The capture sound has 5 slightly different versions that take turns (Services/SoundService.cs:23; W/M/L) seen: L
- [x] Record start sound is 0.22 seconds, so the recording does not hear it (Services/SoundPackSynth.cs:21; W/M/L) seen: L
- [x] All packs are about equally loud (Services/SoundPackSynth.cs:370; W/M/L) seen: L
- [x] Own sounds are cut at 5 seconds (Services/SoundService.cs:44; W/M/L) seen: L
- [x] Until the own file is loaded, or if it is broken, the pack's sound plays (Services/SoundService.cs:56; W/M/L) seen: L
- [x] Own sounds need FFmpeg, except plain 16-bit WAV (OddSnap.Desktop/Services/Sound.cs:190; M/L) seen: L
- [x] Volume is set the way ears hear it: half is a quarter of the strength (Services/SoundService.cs:129; W/M/L) seen: L
- [x] Sounds play one after another, at most 8 wait (Services/SoundQueue.cs:9; W/M/L) seen: L
- [x] A waiting sound may cut in after 0.18 seconds (Services/SoundService.cs:41; W/M/L) seen: L
- [x] Your own sound is never cut short by the next one (Services/SoundService.cs:74; W/M/L) seen: L
- [x] Muted sounds are still heard when you test them in settings (Services/SoundService.cs:96; W/M/L) seen: L
- [x] Closing the app waits at most 0.75 seconds for sound (Services/SoundService.cs:176; W/M/L) seen: L
- [x] A sound that fails to play is skipped quietly (Services/SoundQueue.cs:41; W/M/L) seen: L

### Languages: list
- [x] English (en) (Services/LocalizationService.cs:46; W/M/L) seen: L
- [x] Arabic (ar), right to left (Services/LocalizationService.cs:47; W/M/L) seen: M/L
- [x] Bulgarian (bg) (Services/LocalizationService.cs:48; W/M/L) seen: W/L
- [x] Catalan (ca) (Services/LocalizationService.cs:49; W/M/L) seen: W/L
- [x] Czech (cs) (Services/LocalizationService.cs:50; W/M/L) seen: W/L
- [x] Danish (da) (Services/LocalizationService.cs:51; W/M/L) seen: W/L
- [x] German (de) (Services/LocalizationService.cs:52; W/M/L) seen: W/L
- [x] Greek (el) (Services/LocalizationService.cs:53; W/M/L) seen: W/L
- [x] Spanish (es) (Services/LocalizationService.cs:54; W/M/L) seen: W/L
- [x] Estonian (et) (Services/LocalizationService.cs:55; W/M/L) seen: W/L
- [x] Finnish (fi) (Services/LocalizationService.cs:56; W/M/L) seen: W/L
- [x] French (fr) (Services/LocalizationService.cs:57; W/M/L) seen: W/L
- [x] Hebrew (he), right to left (Services/LocalizationService.cs:58; W/M/L) seen: W/M/L
- [x] Hindi (hi) (Services/LocalizationService.cs:59; W/M/L) seen: W/L
- [x] Croatian (hr) (Services/LocalizationService.cs:60; W/M/L) seen: W/L
- [x] Hungarian (hu) (Services/LocalizationService.cs:61; W/M/L) seen: W/L
- [x] Indonesian (id) (Services/LocalizationService.cs:62; W/M/L) seen: W/L
- [x] Italian (it) (Services/LocalizationService.cs:63; W/M/L) seen: W/L
- [x] Japanese (ja) (Services/LocalizationService.cs:64; W/M/L) seen: W/L
- [x] Korean (ko) (Services/LocalizationService.cs:65; W/M/L) seen: W/L
- [x] Lithuanian (lt) (Services/LocalizationService.cs:66; W/M/L) seen: W/L
- [x] Latvian (lv) (Services/LocalizationService.cs:67; W/M/L) seen: W/L
- [x] Malay (ms) (Services/LocalizationService.cs:68; W/M/L) seen: W/L
- [x] Norwegian Bokmal (nb) (Services/LocalizationService.cs:69; W/M/L) seen: W/L
- [x] Dutch (nl) (Services/LocalizationService.cs:70; W/M/L) seen: W/L
- [x] Polish (pl) (Services/LocalizationService.cs:71; W/M/L) seen: W/L
- [x] Portuguese, Brazil (pt-BR) (Services/LocalizationService.cs:72; W/M/L) seen: W/L
- [x] Portuguese, Portugal (pt-PT) (Services/LocalizationService.cs:73; W/M/L) seen: W/L
- [x] Romanian (ro) (Services/LocalizationService.cs:74; W/M/L) seen: W/L
- [x] Russian (ru) (Services/LocalizationService.cs:75; W/M/L) seen: W/L
- [x] Slovak (sk) (Services/LocalizationService.cs:76; W/M/L) seen: W/L
- [x] Slovenian (sl) (Services/LocalizationService.cs:77; W/M/L) seen: W/L
- [x] Serbian, Latin letters (sr-Latn) (Services/LocalizationService.cs:78; W/M/L) seen: W/L
- [x] Swedish (sv) (Services/LocalizationService.cs:79; W/M/L) seen: W/L
- [x] Thai (th) (Services/LocalizationService.cs:80; W/M/L) seen: W/L
- [x] Turkish (tr) (Services/LocalizationService.cs:81; W/M/L) seen: W/L
- [x] Ukrainian (uk) (Services/LocalizationService.cs:82; W/M/L) seen: W/L
- [x] Vietnamese (vi) (Services/LocalizationService.cs:83; W/M/L) seen: W/L
- [x] Chinese, simplified (zh-Hans) (Services/LocalizationService.cs:84; W/M/L) seen: W/L
- [x] Chinese, traditional (zh-Hant) (Services/LocalizationService.cs:85; W/M/L) seen: W/L

### Languages: how they work
- [x] English is first in the list, the rest by English name (Services/LocalizationService.cs:1375; W/M/L) seen: W/L
- [x] Each language is shown in English and in its own words (UI/Settings/SettingsWindow.Appearance.cs:303; W/M/L) seen: W/L
- [-] A language without texts is gray with "(not translated yet)" (UI/Settings/SettingsWindow.Appearance.cs:313; W/M/L)
- [-] A text file added to the Localization folder shows up as a new language (Services/LocalizationService.cs:1367; W/M/L) **Not taken over:** the texts are inside the program
- [x] Auto uses the system language: exact match first, then the main language (Services/LocalizationService.cs:439; W/M/L) seen: L
- [x] Auto with a language OddSnap does not have becomes English (Services/LocalizationService.cs:449; W/M/L) seen: L
- [x] pt becomes Brazilian Portuguese (Services/LocalizationService.cs:424; W/M/L) seen: W/L
- [x] no becomes Norwegian Bokmal (Services/LocalizationService.cs:427; W/M/L) seen: W/L
- [x] zh-TW, zh-HK, zh-MO and zh-Hant become traditional Chinese, other zh simplified (Services/LocalizationService.cs:414; W/M/L) seen: W/L
- [x] en_US style codes with a "_" work too (Services/LocalizationService.cs:399; W/M/L) seen: W/L
- [x] Regional codes fall back to the main language, like de-AT to de (Services/LocalizationService.cs:406; W/M/L) seen: W/L
- [x] Choosing English on an English system is saved as Auto (UI/Settings/SettingsWindow.Appearance.cs:87; W/M/L) seen: W/L
- [x] A new language shows at once in all open windows (UI/Settings/SettingsWindow.Appearance.cs:384; W/M/L) seen: W/M/L
- [x] Going back to Auto brings back the system language (Services/LocalizationService.cs:350; W/M/L) seen: W/L
- [x] Dates and numbers follow the chosen language (Services/LocalizationService.cs:359; W/M/L) seen: W
- [~] A missing translation shows the English text (Services/LocalizationService.cs:579; W/M/L)
- [x] Digits are the English ones in every language (Services/LocalizationService.Windows.cs:16; W) seen: W
- [x] Chinese, Japanese and Korean get their own fonts (Services/LocalizationService.cs:505; W/M/L) seen: W
- [-] Texts say macOS, Mac, Finder, Trash and menu bar on Mac (OddSnap.Desktop/Services/LocalizationService.Desktop.cs:25; M)
- [-] Ctrl becomes the Command sign in texts on Mac (OddSnap.Desktop/Services/LocalizationService.Desktop.cs:39; M)
- [x] Texts say "the system" or Linux instead of Windows on Linux (OddSnap.Desktop/Services/LocalizationService.Desktop.cs:33; L) seen: L

### Languages: right to left
- [x] Arabic and Hebrew turn the whole window around (Services/LocalizationService.cs:768; W/M/L) seen: W/M/L
- [x] Pictures, shortcuts, addresses, codes and sound bars are not turned (Services/LocalizationService.cs:1203; W/M/L) seen: W
- [x] One-line text boxes and password boxes stay left to right (Services/LocalizationService.cs:988; W/M/L) seen: W
- [x] Search boxes do turn around (Services/LocalizationService.cs:988; W/M/L) seen: W
- [x] Arrows that lead onward are turned (Services/LocalizationService.cs:1212; W/M/L) seen: W
- [x] Text boxes with free text follow their first letter (Services/LocalizationService.cs:286; W/M/L) seen: W
- [x] The system menus and title bar are told the direction too (OddSnap.Desktop/Services/LocalizationService.Desktop.cs:23; M/L) seen: L

### Light, dark and accent color
- [x] Follows the app mode of Windows (Presentation/Theme.Windows.cs:53; W)
- [x] If the Windows mode can't be read, dark is used (Presentation/Theme.Windows.cs:59; W) seen: W
- [x] Follows light and dark of the system (OddSnap.Desktop/Presentation/Theme.cs:10; M/L) seen: M/L
- [x] Changes while the app runs, without a restart (UI/TrayIcon.Windows.cs:42; W) seen: W
- [x] Changes while the app runs, without a restart (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:65; M/L) seen: L
- [x] Window title bars turn dark or light too (Presentation/Theme.Windows.cs:37; W)
- [x] Uses the accent color of the system (Presentation/Theme.Windows.cs:40; W) seen: W
- [x] Uses the accent color of the system (OddSnap.Desktop/Presentation/Theme.cs:26; M/L) seen: L
- [x] Without an accent, Mac blue or GNOME blue is used (OddSnap.Desktop/Presentation/Theme.cs:26; M/L) seen: L
- [x] A very dark or very pale accent is shifted so text on it stays readable (Presentation/Theme.cs:98; W) seen: W
- [x] Settings background is gray 31 in dark and 243 in light (Presentation/Look.Windows.cs:36; W)
- [-] Settings background matches the system's own windows (OddSnap.Desktop/Presentation/Look.Desktop.cs:32; M/L)

### Contrast themes
- [x] A Windows contrast theme replaces every color with its own (Presentation/ContrastPalette.Windows.cs:63; W) seen: W
- [x] Colors people changed in the theme are used too (Presentation/ContrastPalette.cs:7; W) seen: W
- [x] Surfaces get a 1 pixel outline in contrast themes, else none (Presentation/Look.cs:16; W) seen: W
- [x] Red and green are dropped, the icon and text say it instead (Presentation/ContrastPalette.Windows.cs:40; W) seen: W
- [x] Turning a contrast theme on or off works at once (Presentation/Theme.Windows.cs:44; W) seen: W
- [-] Contrast themes are not read on Mac and Linux (OddSnap.Desktop/Presentation/Theme.cs:8; M/L)

### Sizes and shapes
- [x] Normal text is 14 (Presentation/Sizes.cs:14; W/M/L) seen: W
- [x] Small text is 12 (Presentation/Sizes.cs:11; W/M/L) seen: W
- [x] Dialog titles are 20 (Presentation/Sizes.cs:17; W/M/L) seen: W
- [x] Page titles are 28 (Presentation/Sizes.cs:20; W/M/L) seen: W
- [x] Buttons, fields and menu rows are 32 high (Presentation/Sizes.cs:29; W/M/L) seen: W
- [x] Answer buttons are at least 96 wide (Presentation/Sizes.cs:32; W/M/L) seen: W
- [x] Small question windows are 448 wide (Presentation/Sizes.cs:35; W/M/L) seen: W
- [x] Space at the window edge is 24, in small floating panels 16 (Presentation/Sizes.cs:38; W/M/L) seen: W
- [~] All spacing is a multiple of 4 (Presentation/Sizes.cs:41; W/M/L)
- [-] All text is a little smaller on Mac and Linux (OddSnap.Toolkit/Wpf/SystemLook.cs:27; M/L)
- [x] Corners are 8 on floating panels and 4 on buttons (Presentation/Look.Windows.cs:9; W) seen: W
- [-] Panel corners are 12 on Linux, 16 on Mac with glass, 10 on older Macs (OddSnap.Desktop/Presentation/Look.Desktop.cs:11; M/L)
- [-] Panel corners are square on simple Linux desktops that can't blend windows (OddSnap.Desktop/Presentation/Look.Desktop.cs:11; L)
- [ ] Menus, tips and lists have no shadow (Presentation/FlatPopup.cs:14; W) **In part:** tips of Windows in the settings keep their shadow; there is no safe way to take it off
- [x] The confirming button is first in questions (Presentation/Look.Windows.cs:18; W)
- [x] The confirming button is last in questions (OddSnap.Desktop/Presentation/Look.Desktop.cs:16; M/L) seen: L
- [x] UI scale also changes the size and smallest size of windows (UI/UiScale.cs:61; W/M/L) seen: W/L
- [x] Windows never get smaller than 320 x 240 by scaling (UI/UiScale.cs:61; W/M/L) seen: W
- [x] A scaled window is kept 12 inside the screen (UI/UiScale.cs:84; W/M/L) seen: W
- [x] Dialogs that would not fit the screen are scaled less (UI/UiScale.cs:74; W/M/L) seen: W

### Animations
- [ ] All movement is off when Disable animations is on (UI/Motion.cs:16; W/M/L) **In part:** what Windows itself moves when a menu item is pressed, a submenu opens or a tip fades goes on
- [x] All movement is off when Windows has animation effects off (UI/Motion.cs:16; W) seen: W
- [-] All movement is off when the Mac has Reduce motion on (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:485; M)
- [-] All movement is off when GNOME has animations off (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:826; L)
- [x] Disable animations works at once (UI/Settings/SettingsWindow.Recording.cs:190; W/M/L) seen: W
- [~] Animations run at the speed of the screen, 60 to 240 frames a second (UI/PageTransition.cs:48; W/M/L)

## 6. Recording, text, translation, codes, private info

### Starting and stopping
- [x] Record shortcut starts choosing an area in the format from settings (App/App.Hotkeys.cs:198; W/M/L) seen: W/L
- [x] Same shortcut stops a running recording and saves it (App/App.Hotkeys.cs:205; W/M/L) seen: W/L
- [x] A separate GIF shortcut always records GIF, whatever the setting (App/App.Hotkeys.cs:26; W/M/L) seen: W/M/L
- [x] Default record shortcut key is R with the usual capture keys (Models/AppSettings.cs:227; W/M/L) seen: L
- [x] Record button in the capture bar starts, or stops a running recording (App/App.Capture.cs:922; W/M/L) seen: W/L
- [x] Record in the quick toolbar and tray menu does the same (App/App.CaptureToolbar.cs:73; W/M/L) seen: W/L
- [x] Left click on the tray icon stops a running recording (UI/TrayIcon.Windows.cs:98; W) seen: W
- [x] Tray menu has "Stop recording" while recording (UI/TrayIcon.cs:53; W/M/L) seen: W/L
- [x] Tray menu has "Pause" or "Resume" while recording (UI/TrayIcon.cs:55; W/M/L) seen: W/L
- [x] Tray icon gets a red dot while recording (UI/TrayIcon.Windows.cs:78; W) seen: W
- [x] Tray icon is drawn as recording while recording (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:50; M/L) seen: L
- [x] Tray tooltip: "OddSnap recording - click to stop, right-click for menu" (UI/TrayIcon.Windows.cs:79; W) seen: W
- [-] Same tray tooltip on Mac and Linux (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:49; M/L)
- [-] System question about which screen to record comes before the area screen covers it (App/App.Capture.cs:28; M/L)
- [x] Only one capture or recording choice at a time (App/App.Capture.cs:21; W/M/L) seen: W/L
- [x] Without FFmpeg, MP4, WebM and MKV do not start: "Video recording needs FFmpeg" with an Install button (App/App.Capture.cs:114; W/M/L) seen: W/L
- [x] If FFmpeg is still installing: "Installing FFmpeg / Try again when it is ready." (App/App.Capture.cs:112; W/M/L) seen: L
- [x] Without FFmpeg, GIF recording still works (App/App.Capture.cs:106; W/M/L) seen: W/L
- [x] Without FFmpeg, the format buttons cannot switch format (App/App.Capture.cs:147; W/M/L) seen: W/L
- [x] If it cannot start: "OddSnap could not start recording. Try again, or check Settings -> Recording." (App/App.Capture.cs:335; W/M/L) seen: W/L

### Choosing the area
- [x] Full screen picture opens to choose the area (Capture/RecordingForm.cs:143; W/M/L) seen: W/L
- [x] Hint: "Click a window or drag to select recording area" (Capture/RecordingForm.cs:461; W/M/L) seen: L
- [x] With window finding off the hint is "Drag to select recording area" (Capture/RecordingForm.cs:461; W/M/L) seen: W/L
- [x] Bar shows format buttons in the order GIF, MP4, WebM, MKV (Capture/RecordingFormatBar.cs:14; W/M/L) seen: L
- [x] Bar sits top middle of the monitor with the mouse (Capture/RecordingFormatBar.cs:38; W/M/L) seen: W/M/L
- [x] Click a format button to switch format (Capture/RecordingForm.cs:277; W/M/L) seen: W/M/L
- [x] Tab goes to the next format, wrapping around (Capture/RecordingForm.cs:214; W/M/L) seen: W/M/L
- [x] Shift+Tab goes to the previous format (Capture/RecordingForm.cs:214; W/M/L) seen: W/L
- [x] Switching format counts for this recording only; the setting stays (Capture/RecordingForm.cs:224; W/M/L) seen: W/M/L
- [x] Switching format also switches frame rate, file, sounds and camera to that format (Capture/RecordingForm.cs:230; W/M/L) seen: W/L
- [x] Format bar hides while dragging (Capture/RecordingForm.cs:300; W/M/L) seen: W/L
- [x] Mouse becomes a hand over the format buttons (Capture/RecordingForm.cs:242; W/M/L) seen: W/L
- [x] Drag to choose an area (Capture/RecordingForm.cs:331; W/M/L) seen: W/L
- [x] A move under 3 pixels counts as a click, not a drag (Capture/RecordingForm.cs:331; W/M/L) seen: W/L
- [x] Click chooses the window under the mouse (Capture/RecordingForm.cs:368; W/M/L) seen: W/L
- [x] Areas of 10×10 pixels or smaller are ignored (Capture/RecordingForm.cs:378; W/M/L) seen: W/L
- [x] Dragging to the last pixel takes the whole screen (Capture/RecordingForm.cs:563; W/M/L) seen: W/L
- [x] Window under the mouse is outlined and the rest dimmed (Capture/RecordingForm.cs:418; W/M/L) seen: W/L
- [x] Size of the area is shown at the mouse while dragging (Capture/RecordingForm.cs:433; W/M/L) seen: L
- [x] Format and frame rate are shown with the size, like "MP4 60 FPS" (Capture/RecordingForm.cs:586; W/M/L) seen: L
- [x] Magnifier follows the mouse when that setting is on (Capture/RecordingForm.cs:341; W/M/L) seen: W/L
- [x] Esc cancels while choosing, adjusting or counting down (Capture/RecordingForm.cs:263; W/M/L) seen: W/M/L
- [x] Esc does nothing once recording runs (Capture/RecordingForm.cs:266; W/M/L) seen: W/M/L
- [x] Area screen is put back above other windows every 100 ms (Capture/RecordingForm.cs:192; W/M/L) seen: W/L
- [x] Areas over several monitors are put together from each (Capture/ScreenRegionStream.cs:117; W) seen: W

### Adjusting the area first
- [x] Area can be moved and resized before it starts (Capture/RecordingForm.Area.cs:27; W/M/L) seen: W/L
- [x] This step can be turned off; on by default (Models/AppSettings.cs:353; W/M/L) seen: W/L
- [x] Handles on 4 corners and 4 sides (Capture/AreaResizer.cs:119; W/M/L) seen: W/L
- [x] Side handles are hidden on small areas (Capture/AreaResizer.cs:125; W/M/L) seen: W/L
- [x] Smallest side is 16 pixels, or smaller if chosen that small (Capture/AreaResizer.cs:13; W/M/L) seen: W/L
- [x] Area cannot leave the screen (Capture/AreaResizer.cs:80; W/M/L) seen: W/L
- [x] Arrow keys move the area 1 pixel (Capture/RecordingForm.Area.cs:104; W/M/L) seen: W/M/L
- [x] Shift+arrow keys resize it 1 pixel at the bottom right (Capture/RecordingForm.Area.cs:107; W/M/L) seen: W/M/L
- [x] Dragging outside the area starts a new one (Capture/RecordingForm.cs:282; W/M/L) seen: W/L
- [x] Enter starts recording (Capture/RecordingForm.Area.cs:98; W/M/L) seen: W/M/L
- [x] Record button starts recording (Capture/RecordingForm.Area.cs:42; W/M/L) seen: W/L
- [x] Double-click inside the area starts recording (Capture/RecordingForm.cs:350; W/M/L) seen: W/L
- [x] Cancel button closes without recording (Capture/RecordingForm.Area.cs:51; W/M/L) seen: W/M/L
- [x] Bar shows width × height live (Capture/RecordingForm.Area.cs:53; W/M/L) seen: L
- [x] Bar moves next to the area after each change (Capture/RecordingForm.Area.cs:84; W/M/L) seen: W/L

### Countdown
- [x] Countdown choices: none, 3, 5 or 10 seconds (UI/SettingsWindow.xaml:1686; W/M/L) seen: W/L
- [x] Countdown is 3 seconds by default (Models/AppSettings.cs:354; W/M/L) seen: W/L
- [x] With none, recording starts at once (Capture/RecordingForm.Area.cs:131; W/M/L) seen: M/L
- [x] Big number in the middle of the area, in a 48 to 128 pixel circle (Capture/RecordingCountdownForm.cs:21; W/M/L) seen: W/L
- [x] Number circle is always dark (Capture/RecordingCountdownForm.cs:69; W/M/L) seen: L
- [x] Clicks go through the number (Capture/RecordingCountdownForm.cs:32; W/M/L) seen: W/L
- [x] Number is never in the recording (Capture/RecordingCountdownForm.cs:42; W/M/L) seen: W/M/L
- [x] Bar says "Get ready" with a "Start now" button (Capture/RecordingForm.Area.cs:140; W/M/L) seen: W/L
- [x] Enter starts now (Capture/RecordingForm.Area.cs:89; W/M/L) seen: W/M/L
- [x] Real screen shows during the countdown, to get things ready (Capture/RecordingForm.Area.cs:161; W/M/L) seen: W/L

### While recording
- [x] Red border of 2 pixels around the area (Capture/RecordingBorder.cs:18; W/M/L) seen: W/L
- [x] Border lies outside the area, so it is not in the recording (Capture/RecordingBorder.cs:90; W/M/L) seen: W/L
- [x] Rest of the monitor is darkened (Capture/RecordingSurroundings.cs:40; W/M/L) seen: W/L
- [x] Other monitors are not darkened (Capture/RecordingSurroundings.cs:40; W/M/L) seen: M/L
- [x] Clicks go through the darkness (Capture/RecordingSurroundings.cs:69; W/M/L) seen: W/M/L
- [x] Other captures do not show the darkness (Capture/RecordingSurroundings.cs:79; W/M/L) seen: W/M/L
- [x] Bar with a red dot and Stop, Pause and Discard buttons (Capture/RecordingForm.Recording.cs:75; W/M/L) seen: W/M/L
- [x] Bar is left out of the video (Capture/RecordingForm.cs:306; W/M/L) seen: W
- [x] Bar can be dragged and stays there (Capture/RecordingForm.Recording.cs:283; W/M/L) seen: W/L
- [x] Bar shows elapsed time as mm:ss (Capture/RecordingForm.cs:553; W/M/L) seen: W/L
- [x] Elapsed time updates every 0.2 seconds (Capture/RecordingForm.Recording.cs:117; W/M/L) seen: W
- [~] Minutes go past 60 instead of showing hours (Capture/RecordingForm.cs:553; W/M/L)
- [x] Mouse and keyboard go back to the app below when recording starts (Capture/RecordingForm.Recording.cs:83; W/M/L) seen: W/M/L
- [x] Pause button stops the clock and becomes Resume (Capture/RecordingForm.Recording.cs:299; W/M/L) seen: W/M/L
- [x] Paused time is cut out, with no gap in picture or sound (Capture/RecordingPause.cs:5; W/M/L) seen: W/M/L
- [x] While paused the bar says "Paused mm:ss" (Capture/RecordingForm.cs:554; W/M/L) seen: W/L
- [x] While paused the dot is grey (Capture/RecordingForm.Recording.cs:307; W/M/L) seen: W/L
- [x] Stop closes bar and border at once and saves in the background (Capture/RecordingForm.Recording.cs:146; W/M/L) seen: W/L
- [x] A new recording can start while the last one is saving (Capture/RecordingForm.Recording.cs:20; W/M/L) seen: W/L
- [x] Discard deletes the file, without asking (Capture/RecordingForm.Recording.cs:233; W/M/L) seen: W/M/L
- [x] Discard also deletes temporary sound files (Capture/VideoRecorder.cs:944; W/M/L) seen: W/M/L
- [x] Start sound plays (Capture/RecordingForm.Recording.cs:99; W/M/L) seen: L
- [x] Stop sound plays (Capture/RecordingForm.Recording.cs:164; W/M/L) seen: L
- [x] Recording does not contain its own start sound (Capture/RecordingForm.cs:24; W/M/L) seen: W/M/L
- [x] OddSnap makes no sounds while desktop sound is recorded (Capture/RecordingForm.Recording.cs:94; W/M/L) seen: W/M/L
- [x] Computer stays awake during a video (Capture/VideoRecorder.cs:448; W/M/L) seen: W/L
- [x] Computer stays awake during a GIF (Capture/GifRecorder.cs:94; W/M/L) seen: W/L
- [~] Longest video is 6 hours (Capture/VideoRecorder.cs:94; W/M/L)
- [~] Longest GIF is 1 hour (Capture/RecordingForm.cs:120; W/M/L)
- [~] At the limit it stops and saves by itself (Capture/RecordingForm.Recording.cs:120; W/M/L)
- [x] Closing OddSnap finishes and saves a running recording first (App/App.Shutdown.cs:37; W/M/L) seen: W/L
- [x] Asking to close a second time does not wait for the recording (App/App.Shutdown.cs:13; W/M/L) seen: W
- [x] Signing out or shutting down waits for the recording, as long as the system allows (App/App.Shutdown.cs:45; W/M/L) seen: W

### Formats and frame rates
- [x] Four formats: GIF, MP4, WebM, MKV (Models/AppSettings.cs:47; W/M/L) seen: L
- [x] MP4 is the default (Models/AppSettings.cs:308; W/M/L) seen: L
- [x] Video frame rate is 60 by default (Models/AppSettings.cs:310; W/M/L) seen: L
- [x] GIF frame rate is 15 by default (Models/AppSettings.cs:228; W/M/L) seen: W/L
- [x] Frame rate choices are 15, 24, 30 and 60 (UI/Settings/SettingsWindow.Recording.cs:304; W/M/L) seen: W/L
- [x] Video and GIF each remember their own frame rate (UI/Settings/SettingsWindow.Recording.cs:294; W/M/L) seen: W/L
- [x] Video frame rate is kept between 5 and 60 (Capture/VideoRecorder.cs:131; W/M/L) seen: W/L
- [x] GIF frame rate is kept between 5 and 30, also if 60 is chosen (Capture/GifRecorder.cs:56; W/M/L) seen: W/L
- [x] Largest height: original, 1080, 720 or 480; original by default (App/App.Capture.cs:136; W/M/L) seen: W/L
- [x] Height limit only makes it smaller, never larger (Capture/VideoRecorder.cs:191; W/M/L) seen: W/L
- [x] Odd sizes lose one line of pixels, instead of a black line (Capture/VideoRecorder.cs:1163; W/M/L) seen: W/L
- [x] Mouse pointer is in the recording only when that setting is on; off by default (Models/AppSettings.cs:258; W/M/L) seen: W/L
- [x] MP4 and MKV use H.264, quality 15 (Capture/VideoRecorder.cs:22; W/M/L) seen: W/L
- [x] WebM uses VP9, quality 22 (Capture/VideoRecorder.cs:23; W/M/L) seen: W/M/L
- [x] Video is always made by the processor; there is no graphics card encoder or choice (Capture/VideoRecorder.cs:29; W/M/L) seen: W/L
- [x] H.264 has a top data rate that grows with size and frame rate, at least 8 Mbit/s (Capture/VideoRecorder.cs:1134; W/M/L) seen: W/L
- [x] A full picture every 2 seconds, so jumping in the video is quick (Capture/VideoRecorder.cs:1190; W/M/L) seen: W/L
- [x] Colours are marked as HD colours, so white, black and red look right in players (Capture/VideoRecorder.cs:26; W/M/L) seen: W/L
- [x] A slow computer skips pictures but the time stays right (Capture/VideoRecorder.cs:492; W/M/L) seen: W
- [~] Pictures that do not change are not sent again, except 4 times a second (Capture/VideoRecorder.cs:605; W/M/L)
- [x] Last picture lasts until the moment of Stop (Capture/VideoRecorder.cs:583; W/M/L) seen: W/M/L

### Screen reading
- [~] HDR screens are recorded with normal colours, not washed out (Capture/ScreenRegionStream.cs:14; W)
- [~] Fast screen reading needs Windows 10 1903 or newer (Capture/MonitorFrameStream.cs:50; W)
- [~] Turning HDR on or off during a recording is picked up within 1 second (Capture/ScreenRegionStream.cs:20; W)
- [~] Recording goes on after the graphics driver restarts (Capture/ScreenRegionStream.cs:82; W)
- [~] At the lock screen or an admin question it falls back to plain copying (Capture/ScreenRegionStream.cs:257; W)
- [x] No yellow border from Windows on Windows 11 (Capture/MonitorFrameStream.cs:52; W) seen: W
- [~] On Windows 10 the yellow border only appears with HDR screens (Capture/ScreenRegionStream.cs:126; W)
- [~] Graphics card changes the colours for speed, when the area is on one monitor and has even sides (Capture/Nv12FrameCapturer.cs:13; W)
- [~] If the graphics card fails, the processor does it and recording goes on (Capture/Nv12FrameCapturer.cs:16; W)
- [~] Graphics card is not used for this when the video is made smaller or shows the camera (Capture/VideoRecorder.cs:204; W)

### GIF
- [x] Colours are chosen for this recording, up to 256 (Capture/GifRecorder.cs:371; W/M/L) seen: W/L
- [x] Plays at the speed it was really captured (Capture/GifRecorder.cs:156; W/M/L) seen: W/L
- [x] GIF made with FFmpeg repeats forever (Capture/GifRecorder.cs:377; W/M/L) seen: W/L
- [x] GIF made with the built-in maker repeats forever (OddSnap.Desktop/Capture/Recording.cs:203; M/L) seen: L
- [x] Has no sound (App/App.Capture.cs:98; W/M/L) seen: W/L
- [x] Has no camera picture (App/App.Capture.cs:100; W/M/L) seen: W
- [x] Pictures wait in a lossless file on disk, so long GIFs do not fill the memory (Capture/GifRecorder.cs:195; W/M/L) seen: W/L
- [x] Built-in GIF maker is used without FFmpeg (Capture/GifRecorder.cs:331; W/M/L) seen: W/L
- [x] Built-in GIF maker on Windows (Capture/GifRecorder.Windows.cs:14; W) seen: W
- [x] Built-in GIF maker on Mac and Linux (OddSnap.Desktop/Capture/Recording.cs:174; M/L) seen: L
- [~] A picture that fails is skipped (Capture/GifRecorder.cs:129; W/M/L)
- [x] Full disk: it stops and keeps what was written (Capture/GifRecorder.cs:187; W/M/L) seen: W
- [x] Temporary folders left by a crash are removed after 1 day (Capture/GifRecorder.cs:259; W/M/L) seen: W/L

### Sound
- [x] Desktop sound is recorded by default (Models/AppSettings.cs:312; W/M/L) seen: L
- [x] Microphone is off by default (Models/AppSettings.cs:311; W/M/L) seen: L
- [x] Either can be recorded alone (Capture/VideoRecorder.cs:887; W/M/L) seen: M/L
- [x] Both together are mixed at full loudness, with peaks held back (Capture/VideoRecorder.cs:889; W/M/L) seen: M/L
- [x] Desktop sound is 48 kHz stereo (Capture/VideoRecorder.cs:95; W/M/L) seen: W/M/L
- [x] Microphone is 48 kHz mono (Capture/VideoRecorder.cs:96; W/M/L) seen: W/M/L
- [x] MP4 and MKV sound is AAC (Capture/VideoRecorder.cs:790; W/M/L) seen: W/M/L
- [x] WebM sound is Opus (Capture/VideoRecorder.cs:790; W/M/L) seen: W/M/L
- [x] Microphone and output device can be chosen; the system default is used first (UI/Settings/SettingsWindow.Recording.cs:388; W/M/L) seen: M/L
- [~] A chosen device that is gone is replaced by the default (Services/AudioService.cs:73; W)
- [x] Microphones and outputs are listed on Mac and Linux too (OddSnap.Desktop/Services/Sound.cs:33; M/L) seen: M/L
- [x] Default device follows the system (OddSnap.Desktop/Services/Sound.cs:49; M/L) seen: M/L
- [x] No devices: "No microphone found" instead of an empty list (UI/Settings/SettingsWindow.Recording.cs:398; W/M/L) seen: W/L
- [x] No outputs: "No audio output found" (UI/Settings/SettingsWindow.Recording.cs:411; W/M/L) seen: W/L
- [x] Silence is filled in, so later sound does not move forward (Capture/RecordedSound.cs:12; W/M/L) seen: W
- [x] Sound stays in step within 150 ms (Capture/RecordedSound.cs:12; W/M/L) seen: W/L
- [x] If desktop sound fails, the recording goes on and a message says so (Capture/VideoRecorder.cs:101; W/M/L) seen: W/L
- [x] If the microphone fails, the recording goes on and a message says so (Capture/VideoRecorder.cs:102; W/M/L) seen: W/M/L
- [x] Sound is added to the video after Stop (Capture/VideoRecorder.cs:669; W/M/L) seen: W/M/L
- [~] If joining sound and picture fails, the sound files stay next to the video (Capture/VideoRecorder.cs:822; W/M/L)

### Camera
- [x] Camera picture in the video; off by default (Models/AppSettings.cs:373; W/M/L) seen: W/L
- [x] Four corners; bottom right by default (Models/AppSettings.cs:375; W/M/L) seen: M/L
- [x] Small, medium or large: 20, 28 or 36 % of the video height (Models/WebcamOptions.cs:22; W/M/L) seen: M/L
- [x] Medium by default (Models/AppSettings.cs:376; W/M/L) seen: W/L
- [x] Mirrored, like a mirror (Models/WebcamOptions.cs:19; W/M/L) seen: M/L
- [x] Keeps a margin of 3 % of the shorter side, at least 8 pixels (Capture/WebcamCompositor.cs:15; W/M/L) seen: M/L
- [x] Never wider than half the video (Capture/WebcamCompositor.cs:20; W/M/L) seen: L
- [x] Rounded corners (Capture/WebcamCompositor.cs:43; W/M/L) seen: W/M/L
- [x] Recording does not wait for the camera; it appears when ready (Capture/VideoRecorder.cs:173; W/M/L) seen: L
- [x] Camera fails: "The camera could not start. The recording goes on without it." (Capture/VideoRecorder.cs:100; W/M/L) seen: W/M/L
- [x] No camera chosen: the first one is used (Capture/WebcamSource.cs:48; W) seen: W
- [x] No camera chosen, or it is gone: the first one is used (OddSnap.Desktop/Capture/Recording.cs:96; M/L) seen: L
- [~] Other apps can use the camera at the same time (Capture/WebcamSource.cs:59; W)
- [x] Camera is read through FFmpeg, 1280×720 at 30 frames (OddSnap.Desktop/Capture/Recording.cs:112; M/L) seen: L
- [x] Settings say "No camera found." when there is none (UI/Settings/SettingsWindow.Webcam.cs:52; W/M/L) seen: W/M/L
- [x] Position and size are only shown when the camera is on (UI/Settings/SettingsWindow.Webcam.cs:18; W/M/L) seen: W/M/L

### Shown clicks and keys
- [x] Clicks can be shown; off by default (Models/AppSettings.cs:370; W/M/L) seen: W/L
- [x] Keys can be shown; off by default (Models/AppSettings.cs:371; W/M/L) seen: W/L
- [x] Both work in video and GIF (Capture/RecordingForm.Recording.cs:59; W/M/L) seen: W/L
- [x] Left clicks are yellow (Capture/RecordingInputOverlay.cs:18; W/M/L) seen: W/L
- [x] Other clicks are blue (Capture/RecordingInputOverlay.cs:19; W/M/L) seen: W/L
- [x] A ring grows and fades in 0.45 seconds (Capture/RecordingInputOverlay.cs:15; W/M/L) seen: W/L
- [x] A disc stays while the button is held and follows the mouse (Capture/RecordingInputOverlay.cs:143; W/M/L) seen: W/L
- [x] Clicks and keys get larger with larger recordings, 0.8 to 2.2 times (Capture/RecordingInputOverlay.cs:71; W/M/L) seen: W/L
- [x] Clicks on OddSnap itself are not shown (Capture/RecordingInputOverlay.Windows.cs:61; W) seen: W
- [x] Same on Mac and Linux (OddSnap.Desktop/Capture/Recording.cs:48; M/L) seen: L
- [x] Keys stay 1.5 seconds (Capture/RecordingInputOverlay.cs:16; W/M/L) seen: W/L
- [x] Keys fade in the last 0.25 seconds (Capture/RecordingInputOverlay.cs:17; W/M/L) seen: L
- [x] Keys are at the bottom middle on a dark box (Capture/RecordingInputOverlay.cs:167; W/M/L) seen: W/L
- [x] Key text shrinks in narrow recordings (Capture/RecordingInputOverlay.cs:165; W/M/L) seen: W/L
- [x] "Shortcuts only" shows shortcuts and named keys such as Enter, Esc, arrows, F-keys (Capture/RecordingInputOverlay.cs:199; W/M/L) seen: W/L
- [x] "Shortcuts only" never shows typed text, and is the default (Models/AppSettings.cs:372; W/M/L) seen: W/L
- [x] "All keys" shows typed text too, the last 28 characters (Capture/RecordingInputOverlay.cs:183; W/M/L) seen: W/L
- [x] Repeated keys are shown as "×N" (Capture/RecordingInputOverlay.cs:188; W/M/L) seen: W/L
- [x] Ctrl, Shift, Alt alone are never shown (Capture/RecordingInputOverlay.cs:195; W/M/L) seen: W/L
- [-] If the system forbids watching keys, recording goes on without them and no message (OddSnap.Desktop/Capture/Recording.cs:58; M/L)

### Saving
- [x] Videos go to a "Videos" folder inside the save folder (App/App.Capture.cs:91; W/M/L) seen: W/M/L
- [x] GIFs go to the save folder itself (App/App.Capture.cs:91; W/M/L) seen: W/M/L
- [x] Month folders are used when that setting is on (App/App.Capture.cs:92; W/M/L) seen: W/L
- [x] File name follows the name pattern from settings (App/App.Capture.cs:93; W/M/L) seen: W/L
- [x] An existing file is never replaced; a new name is chosen (App/App.Capture.cs:97; W/M/L) seen: W/L
- [x] Missing save folder is made (Capture/RecordingForm.Recording.cs:97; W/M/L) seen: W/M/L
- [x] Message "Recording / Encoding, please wait..." when saving takes a moment (App/App.Capture.cs:178; W/M/L) seen: W/L
- [x] Automatic cut of start and end; off by default (Models/AppSettings.cs:358; W/M/L) seen: W/L
- [x] Cut choices: nothing, 0.5, 1, 2, 3, 5 or 10 seconds; 1 by default (UI/SettingsWindow.xaml:1793; W/M/L) seen: W/L
- [x] Automatic cut is skipped if less than 0.5 seconds would be left (Services/RecordingTrimmer.cs:12; W/M/L) seen: W/L
- [x] If the automatic cut fails, the whole recording is kept (Capture/RecordingForm.Recording.cs:216; W/M/L) seen: W
- [x] Preview uses the first picture, or the one at 0.4 seconds (Capture/RecordingForm.Recording.cs:14; W/M/L) seen: W
- [x] Recording is added to History when History is on (App/App.Capture.cs:225; W/M/L) seen: W/M/L
- [x] The file is copied to the clipboard (App/App.Capture.cs:232; W/M/L) seen: W/M/L
- [x] Preview says "Video recorded" or "GIF recorded" (App/App.Capture.cs:249; W/M/L) seen: W/L
- [x] Failed copy: "Saved; clipboard copy failed" (App/App.Capture.cs:250; W/M/L) seen: W
- [~] Without a preview picture, the message has name, size and copy result (App/App.Capture.cs:264; W/M/L)
- [x] GIFs upload by themselves when that is on (App/App.Capture.cs:237; W/M/L) seen: W/L
- [x] Videos upload by themselves when that is on (App/App.Capture.cs:238; W/M/L) seen: W/L

### Crash and failure safety
- [x] MP4 is written in pieces, so a crash loses only seconds (Capture/VideoRecorder.cs:684; W/M/L) seen: W/L
- [x] A finished MP4 is a normal file that starts quickly online (Capture/VideoRecorder.cs:687; W/M/L) seen: W/L
- [x] Full disk or a dead FFmpeg stops the recording and keeps the playable part (Capture/VideoRecorder.cs:588; W/M/L) seen: W/L
- [x] Then: "The recording stopped early, for example because the disk is full. What was recorded until then is saved." (App/App.Capture.cs:200; W/M/L) seen: W/L
- [~] Wrong video length, more than 0.35 seconds off, is repaired (Capture/VideoRecorder.cs:1034; W/M/L)
- [x] Saving waits as long as FFmpeg still works, and gives up after 30 idle seconds (Capture/VideoRecorder.cs:1207; W/M/L) seen: W
- [x] Failed recording: "OddSnap could not finish the recording. Try again, or check Settings -> Recording." (App/App.Capture.cs:289; W/M/L) seen: W/L
- [x] Empty file of a failed recording is deleted (Capture/RecordingForm.Recording.cs:184; W/M/L) seen: W/L

### After recording
- [x] Editor opens after a recording; on by default (Models/AppSettings.cs:362; W/M/L) seen: W/L
- [x] Editor comes before copying, uploading and History (App/App.Capture.cs:203; W/M/L) seen: W/M/L
- [x] Rest of OddSnap keeps working while it is open (App/App.RecordingEditor.cs:19; W/M/L) seen: W/L
- [x] Deleting in the editor ends it: nothing is copied or uploaded (App/App.Capture.cs:208; W/M/L) seen: W/L
- [x] Unchanged recordings then get automatic captions and the size limit (App/App.Capture.cs:218; W/M/L) seen: W/L
- [x] Automatic captions; off by default (Models/AppSettings.cs:368; W/M/L) seen: W
- [x] Automatic captions are skipped when the speech model is not there (App/App.RecordingEditor.cs:36; W/M/L) seen: W/L
- [x] Automatic captions are skipped when there is no sound (App/App.RecordingEditor.cs:45; W/M/L) seen: W
- [x] Size limit setting: any size, 1, 5, 10, 25, 50, 100 or 500 MB; any size by default (UI/SettingsWindow.xaml:1907; W/M/L) seen: W/L
- [x] Recordings over the limit are made smaller (App/App.RecordingEditor.cs:50; W/M/L) seen: W/L
- [x] Message "Finishing your recording" with "Writing captions..." or "Making it smaller..." (App/App.RecordingEditor.cs:48; W/M/L) seen: W/L
- [x] Too long to fit: "The recording is larger than you wanted", and it is kept (App/App.RecordingEditor.cs:55; W/M/L) seen: W/L
- [x] Other failure: "The recording was saved without changes" (App/App.RecordingEditor.cs:60; W/M/L) seen: W/L

### Recording editor window
- [x] Opens for saved recordings too (App/App.RecordingEditor.cs:65; W/M/L) seen: W/L
- [x] Opening the same recording twice shows the open window (App/App.RecordingEditor.cs:91; W/M/L) seen: W/L
- [x] No FFmpeg: "Editing recordings needs FFmpeg" with an Install button (App/App.RecordingEditor.cs:148; W/M/L) seen: W/L
- [x] Unreadable file: "OddSnap could not open this recording." (App/App.RecordingEditor.cs:76; W/M/L) seen: W/L
- [x] Window is 1000×700 (UI/RecordingEditorWindow.cs:90; W/M/L) seen: W/L
- [x] Window is at least 480 high, and wide enough for its buttons (UI/RecordingEditorWindow.cs:94; W/M/L) seen: W/L
- [x] Picture has no black bars around it (UI/RecordingEditorWindow.cs:150; W/M/L) seen: W/L
- [x] Status shows new length, old length and size (UI/RecordingEditorWindow.cs:412; W/M/L) seen: W/L
- [~] Preview is at most 1920 pixels wide (Services/RecordingPlayer.cs:22; W/M/L)
- [~] A sharp picture replaces the preview 0.15 seconds after stopping (UI/RecordingEditorWindow.cs:49; W/M/L)
- [x] If the preview pictures fail, editing still works (UI/RecordingEditorWindow.cs:205; W/M/L) seen: L

### Playing
- [x] Play and stop with the button or Space (UI/RecordingEditorWindow.cs:106; W/M/L) seen: W/L
- [x] Playing skips removed parts and uses the chosen speeds (UI/RecordingEditorWindow.cs:472; W/M/L) seen: W/L
- [x] Sound plays only at normal speed (UI/RecordingEditorWindow.cs:483; W/M/L) seen: L
- [x] Playing from the end starts again at the start (UI/RecordingEditorWindow.cs:423; W/M/L) seen: W/L
- [~] A slow computer plays slower instead of skipping pictures (UI/RecordingEditorWindow.cs:462; W/M/L)
- [~] Sound is kept within 0.25 seconds of the picture (Services/RecordingSound.cs:12; W/M/L)
- [x] Without speakers it plays silently (Services/RecordingSound.cs:80; W/M/L) seen: L
- [~] It plays silently until the sound is ready (Services/RecordingSound.cs:20; W/M/L)
- [x] Left and Right step one timeline picture, 1/12 second or more in long recordings (UI/RecordingEditorWindow.cs:511; W/M/L) seen: W/L
- [x] Shift+Left and Shift+Right step 1 second (UI/RecordingEditorWindow.cs:511; W/M/L) seen: W
- [x] Home goes to the kept start (UI/RecordingEditorWindow.cs:520; W/M/L) seen: W/L
- [x] End goes to the kept end (UI/RecordingEditorWindow.cs:521; W/M/L) seen: W

### Timeline and cutting
- [x] Strip of 12 pictures along the timeline (UI/TimelineBar.cs:22; W/M/L) seen: W/L
- [x] Drag the start handle to cut the start (UI/TimelineBar.cs:218; W/M/L) seen: W/L
- [x] Drag the end handle to cut the end (UI/TimelineBar.cs:218; W/M/L) seen: W/L
- [x] I sets the start here (UI/RecordingEditorWindow.cs:522; W/M/L) seen: W/L
- [x] O sets the end here (UI/RecordingEditorWindow.cs:523; W/M/L) seen: W/L
- [x] Drag anywhere else on the timeline to move the position (UI/TimelineBar.cs:231; W/M/L) seen: W/L
- [x] Click a part to select it (UI/TimelineBar.cs:248; W/M/L) seen: W/L
- [x] Selected part has a white frame (UI/TimelineBar.cs:174; W/M/L) seen: W/L
- [x] Only touching a handle changes nothing (UI/TimelineBar.cs:249; W/M/L) seen: W/L
- [x] Times are shown as m:ss.t, or with hours past 1 hour (UI/TimelineBar.cs:66; W/M/L) seen: W/L
- [x] Split with the button or S (UI/RecordingEditorWindow.cs:107; W/M/L) seen: W/L
- [x] Splits can be dragged (UI/TimelineBar.cs:218; W/M/L) seen: W/L
- [x] Splits stay between their neighbours (Services/RecordingTimeline.cs:85; W/M/L) seen: W/L
- [x] Remove a part with the button, Del or Backspace (UI/RecordingEditorWindow.cs:518; W/M/L) seen: W/L
- [x] Removing a removed part puts it back (UI/RecordingEditorWindow.cs:108; W/M/L) seen: W/L
- [x] Removed parts are dark with stripes (UI/TimelineBar.cs:158; W/M/L) seen: W/L
- [x] Something must always be left (Services/RecordingTimeline.cs:80; W/M/L) seen: W/L
- [x] Shortest part is 0.1 seconds (Services/RecordingTimeline.cs:15; W/M/L) seen: W/L
- [x] Speeds per part: 0.5, 1, 1.25, 1.5, 2, 4 and 8 times (Services/RecordingTimeline.cs:18; W/M/L) seen: W/L
- [x] Changed speed is shown on the part (UI/TimelineBar.cs:165; W/M/L) seen: W/L
- [x] Choosing a speed on a removed part puts it back (UI/RecordingEditorWindow.cs:359; W/M/L) seen: W/L
- [x] Voices keep their pitch at other speeds (Services/RecordingExporter.cs:172; W/M/L) seen: W/L
- [x] Undo with Ctrl+Z (UI/RecordingEditorWindow.cs:111; W/M/L) seen: W/L
- [x] Redo with Ctrl+Y (UI/RecordingEditorWindow.cs:112; W/M/L) seen: W/L
- [x] Redo also with Ctrl+Shift+Z (UI/RecordingEditorWindow.cs:514; W/M/L) seen: W/L
- [x] One drag is one undo step (UI/RecordingEditorWindow.cs:311; W/M/L) seen: W/L

### Saving from the editor
- [x] Save replaces the original; Ctrl+S (UI/RecordingEditorWindow.cs:132; W/M/L) seen: W/L
- [x] "Save as new" makes "name-edited"; Ctrl+Shift+S (UI/RecordingEditorWindow.cs:133; W/M/L) seen: W/L
- [x] Save is only on when something changed or the file is over the limit (UI/RecordingEditorWindow.cs:409; W/M/L) seen: W/L
- [x] Size menu: "Any size" or "Up to N MB" (UI/RecordingEditorWindow.cs:361; W/M/L) seen: W/L
- [x] Size menu starts at the limit from settings (UI/RecordingEditorWindow.cs:84; W/M/L) seen: W/L
- [x] Saving shows percent (UI/RecordingEditorWindow.cs:563; W/M/L) seen: W/L
- [x] Original is only replaced when the new file is complete (Services/RecordingTrimmer.cs:28; W/M/L) seen: W/L
- [x] Closing while saving stops it and keeps the original (UI/RecordingEditorWindow.cs:164; W/M/L) seen: W/L
- [x] Failure: "Saving failed. The recording is unchanged." (UI/RecordingEditorWindow.cs:592; W/M/L) seen: W/L
- [x] Cutting only the ends is quick, without making everything again (UI/RecordingEditorWindow.cs:570; W/M/L) seen: W
- [x] Cutting only the end copies the video with no quality loss (Services/RecordingTrimmer.cs:53; W/M/L) seen: W
- [x] "Keep as is" closes a new recording unchanged (UI/RecordingEditorWindow.cs:141; W/M/L) seen: W/L
- [x] Saved: "Recording saved" with name and size, and added to History (App/App.RecordingEditor.cs:157; W/M/L) seen: W
- [x] Delete moves the recording to the Recycle Bin (UI/RecordingEditorWindow.cs:135; W/M/L) seen: W/L
- [x] Deleting also removes it from History (App/App.RecordingEditor.cs:101; W/M/L) seen: W/L
- [x] Deleting waits 5 seconds for a file in use, then says "Another app is still using this recording." (Services/RecordingDeletion.cs:9; W/M/L) seen: W
- [x] On drives without a Recycle Bin, Windows asks before it deletes for good (Native/RecycleBin.cs:11; W) seen: W

### Fitting into a size
- [~] Tries up to 5 times to fit (Services/RecordingExporter.cs:20; W/M/L)
- [x] Video gets a lower quality first, then fewer pictures a second and fewer pixels (Services/RecordingExporter.cs:134; W/M/L) seen: W/L
- [x] Video is not made smaller than 240 pixels on the shorter side (Services/RecordingExporter.cs:136; W/M/L) seen: W/L
- [x] Sound goes down to 128, 64 or 32 kbit/s (Services/RecordingExporter.cs:127; W/M/L) seen: W/L
- [x] GIF gets fewer pictures first, down to 10 a second (Services/RecordingExporter.cs:144; W/M/L) seen: W/L
- [x] GIF then gets smaller, not under 60 pixels (Services/RecordingExporter.cs:152; W/M/L) seen: W/L
- [x] Not possible: "This recording is too long to fit. Cut it, or allow a larger file." (Services/RecordingExporter.cs:105; W/M/L) seen: W/L
- [x] "Make smaller" saves a smaller copy of a saved recording or picture (App/App.RecordingEditor.cs:118; W/M/L) seen: W/L
- [x] "Make smaller" shows the size now and offers sizes below it (UI/ShrinkWindow.cs:47; W/M/L) seen: W/L
- [x] "Make smaller" takes an own number of MB (UI/ShrinkWindow.cs:55; W/M/L) seen: W/L
- [x] "Make smaller" starts at the largest fitting size up to 10 MB (UI/ShrinkWindow.cs:64; W/M/L) seen: W/L
- [x] The smaller copy is named "name-small" (UI/ShrinkWindow.cs:118; W/M/L) seen: W/L
- [x] Closing "Make smaller" stops it (UI/ShrinkWindow.cs:67; W/M/L) seen: W/L

### Captions
- [x] Speech is turned into text on this computer; nothing is uploaded (Services/CaptionService.cs:18; W/M/L) seen: W
- [x] Captions button is off without sound: "This recording has no sound" (UI/RecordingEditorWindow.cs:116; W/M/L) seen: L
- [x] Fast model, 60 MB (Services/CaptionService.cs:37; W/M/L) seen: W/L
- [x] Accurate model, 190 MB (Services/CaptionService.cs:36; W/M/L) seen: W/L
- [x] Fast model is the default (Models/AppSettings.cs:369; W/M/L) seen: W/L
- [x] Models come from Hugging Face, ggerganov/whisper.cpp (Services/CaptionService.cs:29; W/M/L) seen: W
- [x] Button "Download, N MB" before the first use (UI/CaptionPanel.cs:71; W/M/L) seen: W/L
- [x] Turning on automatic captions downloads the model and shows percent (UI/Settings/SettingsWindow.RecordingExtras.cs:240; W/M/L) seen: W
- [x] Failed there: "The speech model could not be downloaded. Turn this off and on to try again." (UI/Settings/SettingsWindow.RecordingExtras.cs:251; W/M/L) seen: W
- [x] Closing the editor stops the download (UI/CaptionPanel.cs:90; W/M/L) seen: W
- [x] A download is checked; a bad one says "The download was damaged. Try again." (Services/CaptionService.cs:73; W/M/L) seen: W
- [x] Half a download is deleted (Services/CaptionService.cs:76; W/M/L) seen: W
- [~] Language is found by itself, about 100 languages (Services/CaptionService.cs:94; W/M/L)
- [x] Uses half the processor, 1 to 8 parts (Services/CaptionService.cs:95; W/M/L) seen: W
- [x] Lines have about 42 letters (Services/CaptionService.cs:26; W/M/L) seen: W
- [x] Each sentence starts a new caption (Services/CaptionService.cs:157; W/M/L) seen: W
- [x] A pause over 0.6 seconds starts a new caption (Services/CaptionService.cs:157; W/M/L) seen: W
- [x] Each caption shows at least 1 second (Services/CaptionService.cs:125; W/M/L) seen: W
- [~] Notes like [Music] are left out (Services/CaptionService.cs:116; W/M/L)
- [x] Too quiet, or under 0.5 seconds, gives no captions (Services/CaptionService.cs:88; W/M/L) seen: W
- [x] Nothing found: "No one is speaking in this recording." (UI/CaptionPanel.cs:119; W/M/L) seen: W
- [x] Failure: "Captions could not be made." with Try again (UI/CaptionPanel.cs:104; W/M/L) seen: W
- [x] Each caption can be changed, up to 300 letters (UI/CaptionList.cs:67; W/M/L) seen: W
- [x] Enter goes to the next caption (UI/CaptionList.cs:97; W/M/L) seen: W
- [x] Clicking into a caption jumps to its moment (UI/CaptionPanel.cs:48; W/M/L) seen: W
- [x] Empty captions are left out (Services/CaptionTrack.cs:18; W/M/L) seen: W
- [x] Very long caption lists still scroll quickly (UI/CaptionList.cs:12; W/M/L) seen: W
- [x] Captions follow cuts and speeds (Services/CaptionTrack.cs:20; W/M/L) seen: W
- [x] Captions are shown over the picture while editing (UI/RecordingEditorWindow.cs:309; W/M/L) seen: W
- [x] Captions are only saved into the video while their panel is open (UI/RecordingEditorWindow.cs:187; W/M/L) seen: W
- [x] Saved captions are part of the picture: white on a dark rounded box near the bottom (Services/CaptionTrack.cs:33; W/M/L) seen: W
- [x] Caption size follows the video, 12 to 96 pixels (Services/CaptionTrack.cs:129; W/M/L) seen: W
- [x] "Save as .srt file" saves them apart, with the times after cutting (UI/CaptionPanel.cs:52; W/M/L) seen: W

### Reading text (OCR)
- [x] Windows uses its own text reader (Services/OcrService.Windows.cs:61; W) seen: W
- [-] Mac uses the reader of macOS (Vision) (OddSnap.Desktop/Services/TextReaders.cs:11; M)
- [x] Linux uses Tesseract (OddSnap.Desktop/Services/TextReaders.cs:35; L) seen: L
- [x] Without Tesseract: "Text recognition needs Tesseract." with the package to install (OddSnap.Desktop/Services/TextReaders.cs:15; L) seen: L
- [~] Without a language: "Windows has no text recognition language installed." (Services/OcrService.Windows.cs:15; W)
- [x] Language list shows the languages the system has, and "Auto (system language)" first (UI/Settings/SettingsWindow.Ocr.cs:126; W/M/L) seen: W/L
- [x] Settings say how many languages there are (UI/Settings/SettingsWindow.Ocr.cs:170; W/M/L) seen: W/L
- [x] Language lists can be filtered by typing (UI/Settings/SettingsWindow.Ocr.cs:749; W/M/L) seen: W/L
- [~] Auto takes the app language, then the user's languages, then the first (Services/OcrService.Windows.cs:75; W)
- [x] Auto takes the app language, then English, then the first (OddSnap.Desktop/Services/TextReaders.cs:34; M/L) seen: L
- [x] Names of 39 Tesseract languages are known (OddSnap.Desktop/Services/TextReaders.cs:41; L) seen: L
- [x] Very large pictures are shrunk first, to 6000 pixels or 12 megapixels (Services/OcrService.cs:32; W/M/L) seen: W
- [x] Small Chinese, Japanese and Korean pictures, up to 1600 pixels, are doubled (Services/OcrService.cs:34; W/M/L) seen: L
- [x] One picture is read at a time (Services/OcrService.cs:35; W/M/L) seen: L
- [x] Blank lines between paragraphs are kept (Services/OcrService.cs:236; W/M/L) seen: W/M/L
- [x] Indents are kept, 2 to 8 spaces (Services/OcrService.cs:238; W/M/L) seen: W/M/L
- [x] Right-to-left text gets the right word order (Services/OcrService.cs:250; W/M/L) seen: L
- [x] Extra spaces between Chinese and Japanese characters are removed (Services/OcrService.cs:280; W/M/L) seen: L
- [x] Korean word spaces are kept (Services/OcrService.cs:280; W/M/L) seen: L
- [x] Long captures are read in strips for searching History (Services/OcrService.cs:124; W/M/L) seen: L
- [x] A sound plays when text is found (App/App.Capture.Handlers.cs:608; W/M/L) seen: L
- [x] Text is saved in History when History is on (App/App.Capture.Handlers.cs:611; W/M/L) seen: W/M/L
- [x] Text opens in a window by default (App/App.Capture.Handlers.cs:627; W/M/L) seen: W/M/L
- [x] With automatic copy on, text is copied and no window opens; off by default (App/App.Capture.Handlers.cs:613; W/M/L) seen: W/L
- [x] Then: "OCR copied" with the start of the text (App/App.Capture.Handlers.cs:617; W/M/L) seen: W/M/L
- [x] If that copy fails, the text window opens (App/App.Capture.Handlers.cs:621; W/M/L) seen: W
- [x] Nothing found: "No text found" (App/App.Capture.Handlers.cs:633; W/M/L) seen: W/M/L
- [x] Failure: "OddSnap could not read text from this capture. Try a clearer region, or check Settings -> OCR." (App/App.Capture.Handlers.cs:640; W/M/L) seen: L

### Text window
- [x] Titled "Text capture", 520×440, at least 420×400 (UI/OcrResultWindow.xaml:9; W/M/L) seen: W/L
- [x] Opens in the middle of the screen, above other windows (UI/OcrResultWindow.xaml:12; W/M/L) seen: W/L
- [x] Text can be edited (UI/OcrResultWindow.xaml:54; W/M/L) seen: W/M/L
- [x] Shows the number of characters (UI/OcrResultWindow.xaml.cs:155; W/M/L) seen: W/M/L
- [x] "Copy text" copies it, with a sound and a message (UI/OcrResultWindow.xaml.cs:196; W/M/L) seen: W/M/L
- [x] Empty text: "Nothing to copy" (UI/OcrResultWindow.xaml.cs:190; W/M/L) seen: W/M/L
- [x] Failed copy keeps the window open (UI/OcrResultWindow.xaml.cs:204; W/M/L) seen: W
- [x] Esc closes it (UI/OcrResultWindow.xaml.cs:233; W/M/L) seen: W/M/L
- [x] Clicking elsewhere closes it, until text was edited or translated (UI/OcrResultWindow.xaml.cs:242; W/M/L) seen: W/L
- [x] Language lists can be filtered by typing (UI/OcrResultWindow.xaml.cs:429; W/M/L) seen: W/L
- [x] No match: "No languages match that filter." (UI/OcrResultWindow.xaml.cs:510; W/M/L) seen: W/L
- [x] Languages and engine chosen here are remembered (UI/OcrResultWindow.xaml.cs:354; W/M/L) seen: W/L
- [x] A choice that cannot be saved is put back, with a message (UI/OcrResultWindow.xaml.cs:381; W/M/L) seen: W/L
- [x] Translate button becomes Cancel while working (UI/OcrResultWindow.xaml.cs:608; W/M/L) seen: W/L
- [x] While translating, the seconds are shown (UI/OcrResultWindow.xaml.cs:642; W/M/L) seen: W/L
- [x] Cancelled: "Translation canceled." (UI/OcrResultWindow.xaml.cs:676; W/M/L) seen: W/L
- [x] Editing the text or changing a language stops and clears the translation (UI/OcrResultWindow.xaml.cs:173; W/M/L) seen: W/L
- [x] Translation is read only and has its own "Copy result" button (UI/OcrResultWindow.xaml:103; W/M/L) seen: W/L
- [x] Copied translation: "Copied translation" (UI/OcrResultWindow.xaml.cs:221; W/M/L) seen: W/L
- [x] Errors are shown as "Error: ..." in the window (UI/OcrResultWindow.xaml.cs:636; W/M/L) seen: W/L
- [x] No text: "No text to translate." (UI/OcrResultWindow.xaml.cs:702; W/M/L) seen: W/L

### Translation engines
- [x] Local model, Argos, or Google (UI/OcrResultWindow.xaml:84; W/M/L) seen: W/L
- [x] Local model is the default (Models/AppSettings.cs:199; W/M/L) seen: W/M/L
- [x] List of languages plus Auto-detect (Services/TranslationService.cs:33; W/M/L) seen: W/L
- [x] From: Auto-detect by default (Models/AppSettings.cs:195; W/M/L) seen: W/M/L
- [x] To: the app language by default (Models/AppSettings.cs:196; W/M/L) seen: W/M/L
- [~] To falls back to English (Services/TranslationService.cs:90; W/M/L)
- [x] Google needs the user's own key (Services/TranslationService.cs:246; W/M/L) seen: W/L
- [x] Without it: "Google Translate API key not set. Add it in Settings -> OCR." (Services/TranslationService.cs:308; W/M/L) seen: W/L
- [x] Google gives up after 30 seconds (Services/TranslationService.cs:396; W/M/L) seen: W/L
- [x] Google's own error text is shown (Services/TranslationService.cs:364; W/M/L) seen: W/L
- [~] Argos and the local model work without internet once installed (Services/TranslationService.cs:430; W/M/L)
- [x] Argos cannot find the language: "Pick a source language or use Google Translate." (Services/TranslationService.cs:322; W/M/L) seen: W/L
- [x] Argos downloads a language pair the first time it is used (Services/TranslationService.cs:441; W/M/L) seen: W/L
- [x] No such pair: "No Argos language pack is available for this language pair." (Services/TranslationService.cs:447; W/M/L) seen: W/L
- [x] Not installed: a message says to install it in Settings -> OCR (Services/TranslationService.cs:314; W/M/L) seen: W/L
- [x] Local model finds the language by itself (Services/OpenSourceTranslationRuntimeService.cs:339; W/M/L) seen: W/L
- [x] Unknown language: "Language '...' is not supported by the open-source local model." (Services/OpenSourceTranslationRuntimeService.cs:343; W/M/L) seen: W/L
- [x] Local engine stays loaded for 1 minute, so the next translation is quick (Services/TranslationWorker.cs:15; W/M/L) seen: W/L
- [x] A crashed local engine is started again once (Services/TranslationWorker.cs:40; W/M/L) seen: W/L
- [x] Cancel stops the local engine at once (Services/TranslationWorker.cs:66; W/M/L) seen: W/L
- [x] Closing or crashing OddSnap ends the local engine (Services/TranslationWorker.cs:257; W/M/L) seen: W/L
- [x] Line breaks are kept in local translations (Services/TranslationWorker.cs:269; W/M/L) seen: W/L

### Installing translation engines
- [x] Install button for Argos in Settings (UI/Settings/SettingsWindow.Ocr.cs:411; W/M/L) seen: W/L
- [x] Install button for the local model in Settings (UI/Settings/SettingsWindow.Ocr.cs:350; W/M/L) seen: W/L
- [x] Argos 1.11.0 comes from the Python package site (Services/TranslationService.cs:17; W/M/L) seen: W/L
- [x] Local model is M2M100 418M from Hugging Face (Services/OpenSourceTranslationRuntimeService.cs:300; W/M/L) seen: W/L
- [x] Local model runs on the processor (Services/OpenSourceTranslationRuntimeService.cs:334; W/M/L) seen: W/L
- [x] After installing, that engine becomes the chosen one (UI/Settings/SettingsWindow.Ocr.cs:397; W/M/L) seen: W/L
- [x] Each has its own folder; the user's Python is not changed (Services/PrivatePythonEnvironment.cs:5; W/M/L) seen: W/L
- [x] Python versions are tried in the order 3.13, 3.12, 3.11, 3.14 (Services/PrivatePythonEnvironment.cs:12; W/M/L) seen: L
- [x] Missing Python is installed on the way (Services/PythonInstaller.cs:6; W/M/L) seen: L
- [x] Install button becomes Cancel while installing (UI/Settings/SettingsWindow.Ocr.cs:319; W/M/L) seen: L
- [x] Cancelling removes the half install (Services/PrivatePythonEnvironment.cs:46; W/M/L) seen: L
- [x] A stopped download never looks finished (Services/OpenSourceTranslationRuntimeService.cs:294; W/M/L) seen: L
- [x] Broken model files are repaired once by themselves (Services/OpenSourceTranslationRuntimeService.cs:199; W/M/L) seen: W/L
- [x] Uninstall asks first (UI/Settings/SettingsWindow.Ocr.cs:360; W/M/L) seen: W/L
- [x] Uninstall cannot be cancelled (UI/Settings/SettingsWindow.Ocr.cs:384; W/M/L) seen: W/L
- [x] Uninstall deletes the local model's folder (Services/OpenSourceTranslationRuntimeService.cs:63; W/M/L) seen: W/L
- [x] Uninstall deletes the Argos folder (Services/TranslationService.cs:153; W/M/L) seen: W/L
- [x] Argos from an older OddSnap, in the user's Python, is removed too (Services/TranslationService.cs:165; W/M/L) seen: W/L
- [x] Failed: "That didn't work. Please try again." (UI/Settings/SettingsWindow.Ocr.cs:612; W/M/L) seen: W/L

### Background installs
- [x] Installs go on when Settings is closed (Services/BackgroundRuntimeJobService.cs:101; W/M/L) seen: L
- [x] Only one install of the same thing at a time (Services/BackgroundRuntimeJobService.cs:81; W/M/L) seen: L
- [x] Cancel does nothing in the first 0.7 seconds, against double clicks (Services/BackgroundRuntimeJobService.cs:142; W/M/L) seen: L
- [x] A cancelled install is not shown as an error (Services/BackgroundRuntimeJobService.cs:231; W/M/L) seen: L
- [x] A finished or failed install shows a message, wherever you are (App/App.Startup.cs:193; W/M/L) seen: L
- [x] Long error texts are cut to 260 letters (Services/BackgroundRuntimeJobService.cs:268; W/M/L) seen: W
- [x] State is remembered after a restart (Services/BackgroundRuntimeJobService.cs:59; W/M/L) seen: W/L
- [x] OddSnap closed during an install: "Interrupted. Retry from Settings." (Services/BackgroundRuntimeJobService.cs:374; W/M/L) seen: W/L
- [x] Closing OddSnap stops running installs (App/App.Shutdown.cs:71; W/M/L) seen: W/L

### FFmpeg
- [x] Installed from winget (Gyan.FFmpeg.Essentials), without administrator (Services/FfmpegInstaller.cs:13; W) seen: W
- [x] Downloaded from the Python package site (imageio-ffmpeg 0.8.2) (OddSnap.Desktop/Services/FfmpegDownload.cs:10; M/L) seen: L
- [x] That download is checked; a bad one says "The download was damaged. Try again." (OddSnap.Desktop/Services/FfmpegDownload.cs:57; M/L) seen: L
- [x] Half a download is deleted (OddSnap.Desktop/Services/FfmpegDownload.cs:69; M/L) seen: L
- [-] Only for ARM and x64 processors (OddSnap.Desktop/Services/FfmpegDownload.cs:27; M/L)
- [x] An FFmpeg already on the computer is found in PATH, winget, Scoop, Chocolatey and Program Files (Capture/VideoRecorder.Windows.cs:41; W) seen: W
- [x] Own download is used first; the one of the system only if it can make H.264 (OddSnap.Desktop/Capture/Recording.cs:17; M/L) seen: L
- [~] Install gives up after 15 minutes (Services/FfmpegInstaller.cs:15; W/M/L)
- [x] Messages "Installing FFmpeg / This can take a minute" and "FFmpeg is ready" (Services/FfmpegInstaller.cs:71; W/M/L) seen: W/L
- [x] Install shows progress and can be cancelled (UI/Settings/SettingsWindow.Dependencies.cs:238; W/M/L) seen: L
- [x] Cancel does nothing in the first 0.7 seconds (Services/FfmpegInstaller.cs:34; W/M/L) seen: L
- [x] Failed: button "Open download page" (Services/FfmpegInstaller.cs:117; W/M/L) seen: L
- [x] Not updated while in use: "FFmpeg is in use" (Services/FfmpegInstaller.cs:125; W/M/L) seen: W
- [x] Recording page shows an install card only while FFmpeg is missing (UI/Settings/SettingsWindow.Recording.cs:341; W/M/L) seen: W/L

### Python
- [x] Python 3.13 is installed from winget, without administrator (Services/PythonInstaller.cs:6; W) seen: W
- [-] Python is installed with Homebrew on a Mac (OddSnap.Desktop/Services/SystemParts.cs:53; M)
- [x] Python is installed with apt, dnf, pacman or zypper; the system asks for the password (OddSnap.Desktop/Services/SystemParts.cs:54; L) seen: L
- [x] No package manager: "No package manager was found." (OddSnap.Desktop/Services/SystemParts.cs:90; M/L) seen: L
- [~] Install gives up after 15 minutes (Services/PythonInstaller.cs:9; W/M/L)
- [x] An update cannot be cancelled while files are being replaced (Services/PythonInstaller.cs:17; W/M/L) seen: W
- [x] Failed: "Windows could not install Python. Get Python 3.13 from python.org" (Services/PythonInstaller.cs:104; W/M/L) seen: L

### Extra programs in About
- [x] Rows for FFmpeg and Python with version and a link (UI/Settings/SettingsWindow.Dependencies.cs:38; W/M/L) seen: W/L
- [x] Missing ones say "Not installed" with an Install button (UI/Settings/SettingsWindow.Dependencies.cs:119; W/M/L) seen: L
- [x] Each row says "Up to date", "Update available" or "Update check failed" (UI/Settings/SettingsWindow.Dependencies.cs:112; W/M/L) seen: W/L
- [x] "Check now" looks for updates again (UI/Settings/SettingsWindow.Dependencies.cs:262; W/M/L) seen: W/L
- [x] "Update" installs the new version (UI/Settings/SettingsWindow.Dependencies.cs:265; W/M/L) seen: W
- [x] A copy the user put there by hand opens its web page instead (UI/Settings/SettingsWindow.Dependencies.cs:265; W/M/L) seen: W
- [x] The check gives up after 60 seconds (UI/Settings/SettingsWindow.Dependencies.cs:19; W/M/L) seen: W/L
- [~] Python from the Microsoft Store is updated through the Store (Services/DependencyService.cs:71; W)
- [x] Updates are never offered; the system does that (OddSnap.Desktop/Services/SystemParts.cs:98; M/L) seen: L

### QR and barcodes
- [x] Reads QR (Services/BarcodeService.cs:16; W/M/L) seen: W/M/L
- [x] Reads Aztec (Services/BarcodeService.cs:17; W/M/L) seen: W/M/L
- [x] Reads Data Matrix (Services/BarcodeService.cs:18; W/M/L) seen: W/M/L
- [x] Reads PDF417 (Services/BarcodeService.cs:19; W/M/L) seen: W/M/L
- [x] Reads Code 128 (Services/BarcodeService.cs:20; W/M/L) seen: W/M/L
- [x] Reads Code 39 (Services/BarcodeService.cs:21; W/M/L) seen: W/M/L
- [x] Reads Code 93 (Services/BarcodeService.cs:22; W/M/L) seen: W/M/L
- [x] Reads Codabar (Services/BarcodeService.cs:23; W/M/L) seen: W/M/L
- [x] Reads ITF (Services/BarcodeService.cs:24; W/M/L) seen: W/M/L
- [x] Reads EAN-13 (Services/BarcodeService.cs:25; W/M/L) seen: W/M/L
- [x] Reads EAN-8 (Services/BarcodeService.cs:26; W/M/L) seen: W/M/L
- [x] Reads UPC-A (Services/BarcodeService.cs:27; W/M/L) seen: W/M/L
- [x] Reads UPC-E (Services/BarcodeService.cs:28; W/M/L) seen: W/M/L
- [x] Reads turned codes (Services/BarcodeService.cs:39; W/M/L) seen: W/M/L
- [x] Reads light codes on dark (Services/BarcodeService.cs:43; W/M/L) seen: W/M/L
- [~] Tries again with only the middle strip (Services/BarcodeService.cs:57; W/M/L)
- [x] Tries again turned a quarter (Services/BarcodeService.cs:68; W/M/L) seen: W
- [x] Tries again in pure black and white (Services/BarcodeService.cs:86; W/M/L) seen: W
- [x] Tries again at double size (Services/BarcodeService.cs:96; W/M/L) seen: W
- [~] Double size is only tried up to 2.5 megapixels (Services/BarcodeService.cs:93; W/M/L)
- [x] Scan sound plays (App/App.Capture.cs:677; W/M/L) seen: L
- [x] Message "Reading code..." while it works (App/App.Capture.cs:685; W/M/L) seen: W/M/L
- [x] Result is copied at once (App/App.Capture.cs:691; W/M/L) seen: W/M/L
- [x] Result is saved in History with its kind (App/App.Capture.cs:693; W/M/L) seen: W/M/L
- [x] Message "QR Code copied" or "Barcode copied" with the first 100 letters (App/App.Capture.cs:694; W/M/L) seen: W/M/L
- [x] Message shows a clean new picture of the code (App/App.Capture.cs:700; W/M/L) seen: W/M/L
- [x] If copying fails it says "QR Code found" or "Barcode found" (App/App.Capture.cs:696; W/M/L) seen: W
- [x] Nothing: "No QR/barcode found" (App/App.Capture.cs:710; W/M/L) seen: W/M/L
- [~] Failure: "OddSnap could not scan this region. Try a clearer QR/barcode region." (App/App.Capture.cs:717; W/M/L)

### Colour picker
- [x] Magnifier shows 11×11 pixels around the mouse (Capture/RegionOverlayForm.cs:106; W/M/L) seen: W/M/L
- [x] Magnifier shows the colour as #RRGGBB (Capture/PickerMagnifierForm.cs:182; W/M/L) seen: W/L
- [x] Magnifier also shows red, green, blue numbers (Capture/PickerMagnifierForm.cs:187; W/M/L) seen: W/L
- [x] Click takes the colour exactly under the mouse (Capture/RegionOverlayForm.Input.cs:199; W/M/L) seen: W/M/L
- [x] Colour is copied as RRGGBB, without # (App/App.Capture.cs:798; W/M/L) seen: W/M/L
- [x] A sound plays when a colour is taken (App/App.Capture.cs:796; W/M/L) seen: L
- [x] Message "Color copied" with the code and the colour (App/App.Capture.cs:802; W/M/L) seen: W/L
- [x] Colour is saved in History when History is on (App/App.Capture.cs:806; W/M/L) seen: W/M/L

### Hiding private info
- [x] Paints over private text in screenshots; off by default (Models/AppSettings.cs:324; W/M/L) seen: W/M/L
- [x] Finding it by itself is a separate choice; off by default (Models/AppSettings.cs:326; W/M/L) seen: W/M/L
- [x] Works before the picture is saved, copied, uploaded or added to History (App/App.Capture.Handlers.cs:331; W/M/L) seen: W/L
- [x] Changeable drawings kept for later are covered too (App/App.Capture.Handlers.cs:341; W/M/L) seen: W/L
- [x] Not used for stickers (App/App.Capture.Handlers.cs:320; W/M/L) seen: W/L
- [x] If it fails: "Private info was not hidden", and the picture is not uploaded (App/App.Capture.Handlers.cs:101; W/M/L) seen: L
- [x] Finds email addresses (Services/PrivateInfoFinder.cs:107; W/M/L) seen: W/M/L
- [x] Finds known secret keys, such as sk-, ghp_, AKIA (Services/PrivateInfoFinder.cs:110; W/M/L) seen: W/M/L
- [x] Finds what follows words like password, PIN, token, in English, German, Spanish and French (Services/PrivateInfoFinder.cs:113; W/M/L) seen: W/M/L
- [x] Finds long random codes of 24 letters or more (Services/PrivateInfoFinder.cs:116; W/M/L) seen: W/M/L
- [x] Finds bank account numbers (IBAN) (Services/PrivateInfoFinder.cs:119; W/M/L) seen: W/M/L
- [x] Finds card numbers that pass the check digit (Services/PrivateInfoFinder.cs:68; W/M/L) seen: W/M/L
- [x] Finds US social security numbers (Services/PrivateInfoFinder.cs:56; W/M/L) seen: W/M/L
- [x] Finds phone numbers (Services/PrivateInfoFinder.cs:61; W/M/L) seen: W/M/L
- [x] Leaves dates alone (Services/PrivateInfoFinder.cs:58; W/M/L) seen: W/M/L
- [x] Finds public IP addresses; home network ones stay (Services/PrivateInfoFinder.cs:97; W/M/L) seen: W/M/L
- [x] Names and street addresses are not found; they must be typed as own words (Services/PrivateInfoFinder.cs:7; W/M/L) seen: W/M/L
- [x] Own words are split by comma, semicolon or new line (Services/PrivateInfoHider.cs:28; W/M/L) seen: W/M/L
- [x] * in an own word stands for any letters (Services/PrivateInfoHider.cs:240; W/M/L) seen: W/M/L
- [x] Own words allow 1 wrong letter from 6 letters, 2 from 9 (Services/PrivateInfoHider.cs:86; W/M/L) seen: W/M/L
- [x] Own words of 1 or 2 letters only match alone (Services/PrivateInfoHider.cs:257; W/M/L) seen: W/M/L
- [x] Look-alikes such as 0 and o count as the same (Services/PrivateInfoHider.cs:269; W/M/L) seen: W/M/L
- [x] A match covers the whole word (Services/PrivateInfoHider.cs:78; W/M/L) seen: W/M/L
- [x] Cover is solid black; the text is really gone (Services/PrivateInfoHider.cs:70; W/M/L) seen: W/M/L
- [x] Cover is a little larger than the text, 20 % of its height (Services/PrivateInfoHider.cs:148; W/M/L) seen: W/M/L
- [x] Text is read twice, enlarged 2 and 2.5 times, to miss less (Services/PrivateInfoHider.cs:18; W/M/L) seen: L

## 7. Mac and Linux

### Packages
- [>] Four packages each release: Linux x64, Linux Arm, Mac Apple silicon, Mac Intel (.github/workflows/desktop.yml:26; M/L)
- [>] Linux packages are built on Ubuntu 22.04, so older systems than that may not run them (.github/workflows/desktop.yml:26; L)
- [>] Linux package is one AppImage file, App-OddSnap-Linux-x64 or arm64 (scripts/desktop/pack.sh:31; L)
- [>] Linux package is listed under Utility and Graphics with the OddSnap icon (scripts/desktop/pack.sh:30; L)
- [>] Mac package is a dmg, App-OddSnap-Mac-arm64 or x64 (scripts/desktop/pack.sh:49; M)
- [>] The dmg shows the app beside a link to Applications to drag it to (scripts/desktop/pack.sh:53; M)
- [>] Mac has no installer program, only the dmg (scripts/desktop/pack.sh:43; M)
- [>] Download names stay the same in every release, so links keep working (scripts/desktop/pack.sh:80; M/L)
- [>] Each release also has an update file per system and processor (scripts/desktop/pack.sh:81; M/L)
- [>] Release notes in the package come from the changelog (scripts/desktop/pack.sh:26; M/L)
- [~] Everything the app needs is inside; no .NET to install (OddSnap.Desktop/OddSnap.Desktop.csproj:24; M/L)
- [>] Same version number as the Windows app (OddSnap.Desktop/OddSnap.Desktop.csproj:19; M/L)
- [~] Intel Macs use an older part for the AI models (1.23.2) (OddSnap.Desktop/OddSnap.Desktop.csproj:96; M)

### Mac app file, signing and permissions
- [>] Needs macOS 13.0 or newer (scripts/desktop/Info.plist:23; M)
- [>] Marked as made for macOS 26, so windows get the Liquid Glass look there (scripts/desktop/pack.sh:39; M)
- [>] Signed with a Developer ID when the certificate is there (scripts/desktop/pack.sh:60; M)
- [>] Checked by Apple (notarized), with the proof put in the file (scripts/desktop/pack.sh:68; M)
- [>] Without the certificate, the Mac blocks the app until it is allowed in System Settings (scripts/desktop/pack.sh:42; M)
- [>] Lives only in the menu bar, not in the Dock (scripts/desktop/Info.plist:28; M)
- [>] Category Utilities (scripts/desktop/Info.plist:25; M)
- [>] Sharp on high density screens (scripts/desktop/Info.plist:30; M)
- [>] Own app icon (scripts/desktop/Info.plist:13; M)
- [>] App id com.jasperdevs.oddsnap (scripts/desktop/Info.plist:5; M)
- [>] Screen question says "OddSnap takes screenshots and records the screen." (scripts/desktop/Info.plist:33; M)
- [>] Camera question says "OddSnap shows your camera in recordings when you turn that on." (scripts/desktop/Info.plist:35; M)
- [>] Microphone question says "OddSnap records your microphone when you turn that on." (scripts/desktop/Info.plist:37; M)
- [>] Sound question says "OddSnap records the sound of your Mac when you turn that on." (scripts/desktop/Info.plist:39; M)
- [>] Signed app may load parts downloaded later, for stickers and captions (scripts/desktop/OddSnap.entitlements:12; M)
- [>] Signed app may use the microphone (scripts/desktop/OddSnap.entitlements:15; M)
- [>] Signed app may use the camera (scripts/desktop/OddSnap.entitlements:17; M)

### Release tests that must pass
- [~] Each package is started, and must save a picture (scripts/desktop/try.sh:60; M/L)
- [x] On Linux the test presses Alt+Shift+S and drags an area (scripts/desktop/try.sh:41; L) with the shortcut of the test version, in scripts/try.ps1
- [x] The test starts it with the word "settings" (scripts/desktop/try.sh:37; M/L)
- [x] The test starts it with the word "fullscreen" (scripts/desktop/try.sh:48; M/L)
- [x] The test starts it with the word "history" (scripts/desktop/try.sh:50; M/L)
- [x] The test starts it with the word "capture" (scripts/desktop/try.sh:52; M/L)
- [>] Mac signature is checked strictly (.github/workflows/desktop.yml:140; M)

### Start and files
- [x] Without X or Xwayland it writes "OddSnap needs X or Xwayland, and neither is running." and ends (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:21; L) seen: L
- [x] A start without a screen says so only in the terminal and ends with code 1 (OddSnap.Desktop/App/App.Desktop.cs:21; L) seen: L
- [x] Makes the settings folder on a new account that has none (OddSnap.Desktop/App/App.Desktop.cs:13; M/L) seen: L
- [x] Mac settings are in Library/Application Support/OddSnap (scripts/desktop/try.sh:12; M) seen: M
- [x] Linux settings are in ~/.config/OddSnap or the folder of XDG_CONFIG_HOME (scripts/desktop/try.sh:15; L) seen: L
- [x] Captures go to an OddSnap folder in Pictures (Services/AppStoragePaths.cs:41; M/L) seen: L
- [x] History pictures go to "OddSnap History" in Pictures (Services/AppStoragePaths.cs:36; M/L) seen: L
- [x] Only one copy runs per user (OddSnap.Desktop/Services/SystemParts.cs:151; M/L) seen: L
- [x] A second start waits 250 ms for the first one to end, then talks to it (App/App.Startup.cs:43; M/L) seen: L
- [x] A second start opens Settings, or passes its command word on (App/App.Startup.cs:57; M/L) seen: L
- [x] A picture given at start is opened (App/App.Startup.cs:33; M/L) seen: L
- [x] Setup opens at the first start (App/App.Startup.cs:127; M/L) seen: L
- [x] Gives unused memory back when idle (OddSnap.Desktop/Native/System.cs:35; M/L) seen: L
- [~] Asks for screen permission before a capture, and stops when it is still not given (OddSnap.Desktop/App/App.Desktop.cs:29; M/L)
- [x] Follows a change of light, dark or accent while running (OddSnap.Desktop/Presentation/Theme.cs:10; M/L) seen: M/L
- [~] Recording speed limit follows the main monitor's refresh rate (OddSnap.Desktop/Helpers/HelperParts.cs:11; M/L)

### Updates
- [x] Looks for its own system and processor: osx or linux, arm64 or x64 (Services/UpdateService.cs:54; M/L) seen: L
- [x] First check comes 3 seconds after start (App/App.Startup.cs:156; M/L) seen: L
- [x] A check gives up after 8 seconds (Services/UpdateService.cs:128; M/L) seen: L
- [x] The answer is kept for 15 minutes (Services/UpdateService.cs:31; M/L) seen: L
- [x] Offers the AppImage or the dmg when it cannot update itself (Services/UpdateService.cs:117; M/L) seen: L
- [x] Says when GitHub has had too many questions (Services/UpdateService.cs:135; M/L) seen: L
- [x] Says when the check took too long (Services/UpdateService.cs:149; M/L) seen: L
- [x] Says when GitHub cannot be reached (Services/UpdateService.cs:153; M/L) seen: L
- [x] Says "You're up to date" (Services/UpdateService.cs:111; M/L) seen: L
- [x] Downloads the update, installs it and starts again (UI/Settings/SettingsWindow.Updates.cs:304; M/L) seen: L

### Shortcuts on both
- [x] All 19 shortcuts are there: capture, text, color, scan, ruler, sticker, record, fullscreen, active window, scroll, AI, center, freeform, last area, pin, recent, GIF, toolbar, copy only (OddSnap.Desktop/Services/HotkeyService.cs:39; M/L) seen: M
- [x] A key without Ctrl, Alt and so on is ignored unless it is safe (OddSnap.Desktop/Services/HotkeyService.cs:20; M/L) seen: M/L
- [~] Safe alone: F1 to F24, Print Screen, Scroll Lock, Pause (Helpers/HotkeyFormatter.cs:127; M/L)
- [x] A shortcut another program has is reported as not working (OddSnap.Desktop/Services/HotkeyService.cs:33; M/L) seen: L
- [x] The Windows key is called Super (Helpers/HotkeyFormatter.cs:7; L) seen: L
- [x] Mac shortcuts are shown as signs without plus: ⌃⌥⇧⌘ (Helpers/HotkeyFormatter.cs:20; M)
- [x] Redo is shown as Ctrl+Shift+Z (Helpers/HotkeyFormatter.cs:38; M/L) seen: L

### Shortcuts on Mac
- [~] Shortcuts need no permission (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:290; M)
- [x] Ctrl in a saved shortcut is Command, and the Windows key is Control (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:306; M) seen: M
- [x] Shortcuts follow the letters of the keyboard in use, like French (OddSnap.Desktop/Platform/Mac/MacKeys.cs:93; M) seen: M
- [x] Print Screen, Scroll Lock and Pause are F13, F14 and F15 (OddSnap.Desktop/Platform/Mac/MacKeys.cs:31; M) seen: M

### Shortcuts on Linux
- [x] X11: shortcuts are taken directly from the system (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:903; L) seen: L
- [x] X11: they also work with Caps Lock or Num Lock on (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:903; L) seen: L
- [x] X11: a held shortcut counts once (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:994; L) seen: L
- [~] Wayland without a portal: no shortcuts at all (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:1043; L)
- [x] KDE: shortcuts are listed in KDE's own settings (OddSnap.Desktop/Platform/Linux/KdeShortcuts.cs:21; L) seen: L
- [~] KDE: a shortcut that is taken is refused (OddSnap.Desktop/Platform/Linux/KdeShortcuts.cs:50; L)
- [~] KDE: F1 to F24 and number pad keys work (OddSnap.Desktop/Platform/Linux/KdeShortcuts.cs:104; L)
- [~] Other Wayland desktops: they are told all shortcuts at once, 0.5 s after the last change (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:1066; L)
- [x] GNOME 48 and others: the desktop may ask, and decides the keys in the end (OddSnap.Desktop/Platform/Linux/Portal.cs:333; L)
- [~] That question may stay open for 5 minutes (OddSnap.Desktop/Platform/Linux/Portal.cs:337; L)
- [~] GNOME before 48: they are added to GNOME's custom shortcuts as "OddSnap: name" (OddSnap.Desktop/Platform/Linux/GnomeShortcuts.cs:26; L)
- [~] GNOME before 48: the user's own custom shortcuts stay (OddSnap.Desktop/Platform/Linux/GnomeShortcuts.cs:33; L)
- [~] GNOME before 48: old ones of OddSnap are removed (OddSnap.Desktop/Platform/Linux/GnomeShortcuts.cs:31; L)
- [~] GNOME before 48: a shortcut starts OddSnap when it is not running (OddSnap.Desktop/Platform/Linux/GnomeShortcuts.cs:59; L)
- [~] A start from a shortcut does that action; ones that need a running app become capture (OddSnap.Desktop/Platform/Linux/GnomeShortcuts.cs:57; L)
- [~] COSMIC: they are added to its custom shortcuts (OddSnap.Desktop/Platform/Linux/CosmicShortcuts.cs:18; L)
- [~] COSMIC: a key the user already has there wins (OddSnap.Desktop/Platform/Linux/CosmicShortcuts.cs:63; L)
- [~] COSMIC: a file with comments or unknown parts is left alone (OddSnap.Desktop/Platform/Linux/CosmicShortcuts.cs:89; L)
- [~] When the desktop learns real shortcuts, the old custom ones are removed (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:1086; L)
- [~] A copy from a build folder does not change the desktop's shortcuts (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:1075; L)

### Capture on both
- [~] Capture shows its own controls outside the picture; where that is not possible they turn invisible for 50 ms (OddSnap.Desktop/Capture/CaptureWindows.cs:83; M/L)
- [x] White flash after a screenshot (OddSnap.Desktop/Capture/CaptureWindows.cs:118; M/L) seen: L
- [x] The flash has the shape of a freehand selection (OddSnap.Desktop/Capture/CaptureWindows.cs:125; M/L) seen: L
- [x] The flash ends before the next picture, so it is never in it (OddSnap.Desktop/Capture/CaptureWindows.cs:135; M/L) seen: L
- [~] A problem with the flash does not stop the screenshot (OddSnap.Desktop/Capture/CaptureWindows.cs:127; M/L)
- [x] Escape cancels while another program has the keyboard (OddSnap.Desktop/Capture/CaptureWindows.cs:159; M/L) seen: M/L
- [x] Keys of the capture bar work without the keyboard focus, all of them or none (OddSnap.Desktop/Capture/CaptureWindows.cs:186; L) seen: L
- [x] The keyboard goes back to the program used before (OddSnap.Desktop/Capture/CaptureWindows.cs:27; M/L) seen: M/L
- [x] Notices when a program is full screen (OddSnap.Desktop/Capture/CaptureWindows.cs:206; M/L) seen: L
- [x] Window detection takes the topmost window under the mouse (OddSnap.Desktop/Capture/WindowDetector.cs:62; M/L) seen: M/L
- [x] Windows of 2 pixels or less are ignored (OddSnap.Desktop/Capture/WindowDetector.cs:24; M/L) seen: L
- [x] Windows are listed once when a capture begins (OddSnap.Desktop/Capture/WindowDetector.cs:82; M/L) seen: L
- [x] Active window: says when there is none and to focus one (OddSnap.Desktop/Capture/WindowDetector.cs:40; M/L) seen: L
- [x] Active window: refuses OddSnap's own capture controls, with a message (OddSnap.Desktop/Capture/WindowDetector.cs:47; M/L) seen: L
- [x] Active window: refuses windows that are not normal ones, with a message (OddSnap.Desktop/Capture/WindowDetector.cs:54; M/L) seen: L
- [x] The mouse pointer is in the picture when that is on (OddSnap.Desktop/Capture/ScreenCapture.cs:38; M/L) seen: M/L
- [~] Emoji use the color emoji of the system (OddSnap.Desktop/Capture/EmojiRenderer.cs:18; M/L)
- [-] Pinned captures have the shadow of the system (UI/PinnedCaptureWindow.cs:78; M/L) **Not taken over:** in C# the pins on Linux have no shadow either
- [x] The wallpaper can be the backdrop of a picture (UI/BackdropWindow.cs:182; M/L) seen: L

### Capture on Mac
- [x] The capture screen covers one display, not all of them (OddSnap.Desktop/Capture/ScreenCapture.cs:13; M) seen: M
- [~] After the choice the capture screen lets clicks through (OddSnap.Desktop/Capture/CaptureWindows.cs:21; M)
- [~] Asks for the screen permission once (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:71; M)
- [~] Later it opens System Settings at Screen Recording instead (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:76; M)
- [~] macOS 14 and newer use the new way to take pictures, macOS 13 the old one (OddSnap.Desktop/Platform/Mac/MacScreen.cs:20; M)
- [~] A picture gives up after 5 seconds (OddSnap.Desktop/Platform/Mac/MacScreen.cs:14; M)
- [~] Says "macOS did not give a picture of the screen." when it fails (OddSnap.Desktop/Platform/Mac/MacScreen.cs:157; M)
- [~] Own windows stay out of pictures and recordings (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:158; M)
- [~] A single window is taken without shadow and with see-through corners, also when covered (OddSnap.Desktop/Platform/Mac/MacScreen.cs:114; M)
- [~] The pointer is taken at its sharpest size (OddSnap.Desktop/Platform/Mac/MacScreen.cs:205; M)
- [x] Window detection skips the menu bar, the Dock and invisible windows (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:109; M) seen: M
- [~] Parts of a window are found only with the Accessibility permission (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:240; M)
- [~] The search for parts stops after 0.3 seconds (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:248; M)
- [~] Scroll capture asks for permission the first time it turns the wheel (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:381; M)
- [~] One notch of scroll capture is 100 pixels (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:393; M)
- [~] The flash is above everything, also over full screen programs (OddSnap.Desktop/Platform/Mac/MacFlash.cs:16; M)
- [~] The flash of a window has round corners (OddSnap.Desktop/Platform/Mac/MacFlash.cs:74; M)
- [~] The flash stays smooth while the app is busy (OddSnap.Desktop/Platform/Mac/MacFlash.cs:48; M)
- [~] Capture tools are above menus and full screen programs, on every space (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:173; M)
- [~] The wallpaper backdrop shows an icon when a small picture would need a permission; macOS asks when it is chosen (UI/BackdropWindow.cs:184; M)
- [~] Only wallpapers that come with macOS are read without asking (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:466; M)
- [~] HEIC wallpapers are converted, for at most 5 seconds (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:473; M)

### Capture on Linux
- [x] The capture screen can cover all monitors (OddSnap.Desktop/Capture/ScreenCapture.cs:13; L) seen: L
- [x] After the choice the capture screen is hidden (OddSnap.Desktop/Capture/CaptureWindows.cs:21; L) seen: L
- [x] X11: the screen is read directly, with no question (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:150; L) seen: L
- [x] X11: only screens with 32 bits per pixel work (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:230; L) seen: L
- [x] X11: screens with 10 bits per color work (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:242; L) seen: L
- [x] X11: parts outside the monitors are black (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:376; L) seen: L
- [~] Says "The screen could not be read." when X11 fails (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:397; L)
- [x] KDE Wayland: pictures come from KDE itself, with no question (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:158; L)
- [~] KDE Wayland: a monitor that does not answer in 3 seconds counts as failed (OddSnap.Desktop/Platform/Linux/KdePictures.cs:37; L)
- [~] KDE Wayland: needs a hidden menu entry that OddSnap makes itself (OddSnap.Desktop/Services/UninstallService.cs:63; L)
- [x] Other Wayland desktops: pictures come from the desktop's portal (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:160; L)
- [~] The picture file the portal makes is deleted (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:177; L)
- [~] A portal picture of another size is scaled to fit (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:170; L)
- [~] When refused it says the desktop did not let OddSnap take a picture, and to allow it in the settings (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:161; L)
- [~] GNOME: a window "Allow screenshots" with Next and Cancel comes before GNOME's own question (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:122; L)
- [~] GNOME: the capture waits 0.4 s so the question is not in the picture (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:129; L)
- [~] The portal has 1 minute to answer (OddSnap.Desktop/Platform/Linux/Portal.cs:191; L)
- [~] X11: a covered window is taken alone when window effects are on (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:194; L)
- [x] X11: the shadow a program draws itself is cut off (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:207; L) seen: L
- [x] X11: the pointer is in pictures (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:79; L) seen: L
- [x] Window detection skips hidden windows, the desktop and other workspaces (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:438; L) seen: L
- [x] Window detection includes the title bar (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:443; L) seen: L
- [~] X11: parts of a window are found through the accessibility service (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:693; L)
- [x] X11: scroll capture can turn the wheel itself (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:724; L) seen: L
- [~] Wayland: scroll capture tells to scroll slowly by hand (Capture/ScrollingCaptureForm.cs:201; L)
- [x] The flash shows only when window effects are on (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:507; L) seen: L
- [x] The capture screen goes above panels and full screen programs (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:618; L) seen: L
- [~] KDE Wayland: the capture screen spans several monitors (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:639; L)
- [~] XFCE: the capture screen stays above other top windows (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:655; L)
- [~] GNOME: tool windows are shown again so they stay above the capture screen (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:601; L)
- [~] KDE Wayland: tool windows stay until the mouse button is let go (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:530; L)
- [x] Small tool windows are not moved by the window manager (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:513; L) seen: L
- [~] COSMIC: the pointer has the size and theme of the desktop (OddSnap.Desktop/Platform/Linux/CosmicCursor.cs:24; L)
- [x] Backdrop wallpaper is found on KDE (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:854; L) seen: L
- [x] Backdrop wallpaper is found on GNOME, the dark one in dark mode (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:856; L) seen: L

### Recording on both
- [~] Uses its own FFmpeg first, then the system's (OddSnap.Desktop/Capture/Recording.cs:18; M/L)
- [~] The system's FFmpeg counts only when it can make H.264 (OddSnap.Desktop/Capture/Recording.cs:27; M/L)
- [~] FFmpeg is downloaded with a percentage and needs no password (OddSnap.Desktop/Services/FfmpegDownload.cs:31; M/L)
- [~] A bad download says "The download was damaged. Try again." (OddSnap.Desktop/Services/FfmpegDownload.cs:57; M/L)
- [~] Says when there is no FFmpeg for this processor (OddSnap.Desktop/Services/FfmpegDownload.cs:27; M/L)
- [x] Clicks and keys can be shown in the recording (OddSnap.Desktop/Capture/Recording.cs:39; M/L) seen: M
- [x] Clicks on Stop and Pause are not shown (OddSnap.Desktop/Capture/Recording.cs:49; M/L) seen: M
- [x] Camera picture is 1280 by 720 at 30 frames (OddSnap.Desktop/Capture/Recording.cs:113; M/L) seen: L
- [x] When the chosen camera is gone, the first one is used (OddSnap.Desktop/Capture/Recording.cs:96; M/L) seen: M/L
- [x] Says "No camera was found." without one (OddSnap.Desktop/Capture/Recording.cs:96; M/L) seen: M/L
- [x] A camera that stops does not end the recording (OddSnap.Desktop/Capture/Recording.cs:137; M/L) seen: L
- [x] Without FFmpeg, OddSnap makes the GIF itself with the best 256 colors for each frame (OddSnap.Desktop/Capture/Recording.cs:174; M/L) seen: L
- [x] GIFs repeat forever (OddSnap.Desktop/Capture/Recording.cs:174; M/L) seen: M
- [x] The screen stays on while recording (OddSnap.Desktop/Native/System.cs:15; M/L) seen: L

### Recording on Mac
- [~] Records up to 60 frames a second (OddSnap.Desktop/Platform/Mac/MacScreen.cs:307; M)
- [~] An area over two displays is joined (OddSnap.Desktop/Platform/Mac/MacScreen.cs:301; M)
- [~] Fails when the first picture takes over 3 seconds (OddSnap.Desktop/Platform/Mac/MacScreen.cs:324; M)
- [~] The user can also stop it in the menu bar (OddSnap.Desktop/Platform/Mac/MacScreen.cs:261; M)
- [~] Showing keys asks for the Input Monitoring permission (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:344; M)
- [~] Clicks can be shown without a permission (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:343; M)
- [~] The camera list needs FFmpeg (OddSnap.Desktop/Capture/Recording.cs:85; M)

### Recording on Linux
- [x] X11: records directly, with no question (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:283; L) seen: L
- [x] Wayland: the desktop asks which monitors to share before the recording bar shows (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:266; L) seen: L
- [~] Wayland: that choice is remembered (OddSnap.Desktop/Platform/Linux/PipeWireStream.cs:43; L)
- [~] Wayland: the question may stay open for 2 minutes (OddSnap.Desktop/Platform/Linux/Portal.cs:232; L)
- [~] Wayland: needs GStreamer, and names the two packages to install (OddSnap.Desktop/Platform/Linux/PipeWireStream.cs:39; L)
- [~] Says "The desktop did not let OddSnap record the screen." when refused (OddSnap.Desktop/Platform/Linux/PipeWireStream.cs:42; L)
- [~] Says "Recording needs the desktop portal of your system." without one (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:264; L)
- [~] When another monitor was shared it says so and asks again next time (OddSnap.Desktop/Platform/Linux/PipeWireStream.cs:108; L)
- [~] An area over several shared monitors is joined (OddSnap.Desktop/Platform/Linux/PipeWireStream.cs:84; L)
- [~] A turned monitor is recorded the right way up (OddSnap.Desktop/Platform/Linux/PipeWireStream.cs:91; L)
- [~] Fails when the first frame takes over 8 seconds (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:289; L)
- [~] KDE: after 3 seconds without a frame it records from KDE's pictures (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:292; L)
- [~] KDE: records without GStreamer, from KDE's pictures (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:285; L)
- [~] When the user stops sharing, the recording ends and is kept (OddSnap.Desktop/Platform/Linux/PipeWireStream.cs:173; L)
- [~] Each camera is listed once (OddSnap.Desktop/Capture/Recording.cs:79; L)

### Sound
- [~] Linux: works with PulseAudio and PipeWire (OddSnap.Desktop/Platform/Linux/PulseSound.cs:9; L)
- [x] Linux: desktop sound is what the default speakers play (OddSnap.Desktop/Platform/Linux/PulseSound.cs:18; L) seen: L
- [x] Linux: the device list needs the program pactl (OddSnap.Desktop/Platform/Linux/PulseSound.cs:57; L) seen: L
- [x] Linux: speaker monitors are not listed as microphones (OddSnap.Desktop/Platform/Linux/PulseSound.cs:66; L) seen: L
- [x] Without a chosen device it uses the default (OddSnap.Desktop/Services/Sound.cs:49; M/L) seen: M/L
- [x] Records at 48 kHz in stereo (OddSnap.Desktop/Services/Sound.cs:62; M/L) seen: M/L
- [x] Mac: desktop sound needs only the screen permission (OddSnap.Desktop/Platform/Mac/MacDesktopSound.cs:9; M) seen: M
- [x] Mac: OddSnap's own sounds are left out (OddSnap.Desktop/Platform/Mac/MacScreen.cs:383; M) seen: M
- [x] Mac: 3 seconds without sound says "The microphone stopped." (OddSnap.Desktop/Platform/Mac/MacSound.cs:88; M) seen: M
- [~] Mac: the same for "The sound of the Mac stopped." (OddSnap.Desktop/Platform/Mac/MacDesktopSound.cs:39; M)
- [x] Own notification sounds can be any audio file with FFmpeg, cut to a maximum length (OddSnap.Desktop/Services/Sound.cs:196; M/L) seen: L
- [x] Without FFmpeg only 16-bit WAV works, others say they need FFmpeg (OddSnap.Desktop/Services/Sound.cs:211; M/L) seen: L
- [x] A file without sound says "The audio file has no sound." (OddSnap.Desktop/Services/Sound.cs:199; M/L) seen: L
- [x] A new sound cuts off the one that plays (OddSnap.Desktop/Services/Sound.cs:224; M/L) seen: L

### Clipboard
- [x] A copied capture has the picture, and the file too when saved (OddSnap.Desktop/Services/ClipboardService.cs:21; M/L) seen: L
- [x] Text can be copied (OddSnap.Desktop/Services/ClipboardService.cs:24; M/L) seen: L
- [x] Files can be copied (OddSnap.Desktop/Services/ClipboardService.cs:28; M/L) seen: L
- [~] Says "The file is no longer on disk." for a missing file (OddSnap.Desktop/Services/ClipboardService.cs:32; M/L)
- [x] Says "The clipboard is busy or unavailable. Try again in a moment." (OddSnap.Desktop/Services/ClipboardService.cs:51; M/L) seen: L
- [x] A copied picture file is preferred over the copied pixels (OddSnap.Desktop/Services/ClipboardService.cs:80; M/L) seen: L
- [x] The check for a picture does not load it (OddSnap.Desktop/Services/ClipboardService.cs:55; M/L) seen: L
- [x] A copy stays after OddSnap closes where the system allows it (OddSnap.Toolkit/Forms/Desktop.cs:124; M/L) seen: L

### Reading text
- [~] Mac uses the text reading of macOS (OddSnap.Desktop/Platform/Mac/MacTextReader.cs:9; M)
- [~] Mac: corrects words (OddSnap.Desktop/Platform/Mac/MacTextReader.cs:45; M)
- [x] Mac: reads English as second language (OddSnap.Desktop/Platform/Mac/MacTextReader.cs:46; M) seen: M
- [~] Mac: says when macOS cannot read the language (OddSnap.Desktop/Services/TextReaders.cs:14; M)
- [~] Mac: pictures up to 16384 pixels (OddSnap.Desktop/Platform/Mac/MacTextReader.cs:25; M)
- [x] Linux uses Tesseract, and says which package to install when missing (OddSnap.Desktop/Services/TextReaders.cs:15; L) seen: L
- [x] Linux: knows 39 languages (OddSnap.Desktop/Services/TextReaders.cs:41; L) seen: L
- [x] Linux: lists only languages that are installed (OddSnap.Desktop/Services/TextReaders.cs:89; L) seen: L
- [~] Linux: pictures up to 32000 pixels (OddSnap.Desktop/Services/TextReaders.cs:94; L)
- [x] Language order: the chosen one, the app's, English, then the first there is (OddSnap.Desktop/Services/TextReaders.cs:34; M/L) seen: L
- [~] Moving to another text reader makes History read all pictures again (OddSnap.Desktop/Services/TextReaders.cs:10; M/L)

### Notifications
- [x] Linux: system notifications are silent and do not stay in the list (OddSnap.Desktop/Platform/Linux/Portal.cs:383; L) seen: L
- [x] Linux: they have the OddSnap icon (OddSnap.Desktop/Platform/Linux/Portal.cs:383; L) seen: L
- [~] Mac: asks for permission before the first one (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:420; M)
- [~] Mac: only silent alerts (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:426; M)
- [x] Tray messages go to the notifications of the system (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:31; M/L) seen: L

### Tray and menu bar
- [x] Mac: the icon takes the color of the menu bar (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:18; M) seen: M
- [x] Linux: the icon is white in dark mode, and always on GNOME (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:76; L) seen: L
- [x] A click does the action chosen for left click (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:57; M/L) seen: M/L
- [x] A click while recording stops it (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:57; M/L) seen: M/L
- [x] A red dot shows while recording (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:83; M/L) seen: L
- [x] The tip then says to click to stop and right-click for the menu (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:49; M/L) seen: L
- [x] The menu is up to date each time it opens (OddSnap.Desktop/UI/TrayIcon.Desktop.cs:22; M/L) seen: M/L
- [x] The menu is drawn by the system (OddSnap.Desktop/Helpers/TrayMenu.cs:11; M/L) seen: L
- [x] Linux: shortcuts are in brackets after the names (OddSnap.Desktop/Helpers/TrayMenu.cs:14; L) seen: L

### Files, sharing and printing
- [x] Mac: shows a file selected in Finder (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:407; M) seen: M
- [x] Linux: shows a file selected in the file manager (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:748; L) seen: L
- [x] Linux: opens only the folder when the file manager cannot select (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:749; L) seen: L
- [~] A recording deleted in its editor goes to the trash; Delete in the preview and in History does not (OddSnap.Desktop/Native/System.cs:44, Services/RecordingDeletion.cs:51; M/L)
- [~] Says "name was not deleted." when that fails (OddSnap.Desktop/Native/System.cs:48; M/L)
- [x] Linux: a second file of the same name becomes "name 2" in the trash (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:765; L) seen: L
- [x] Linux: the trash knows where the file came from, so it can be restored (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:770; L) seen: L
- [~] Mac: Share opens the share menu of macOS at the mouse (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:536; M)
- [~] Mac: says "There is no window to open the share menu from." without one (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:545; M)
- [x] Print makes a PDF and opens it in the viewer of the system (OddSnap.Desktop/Services/SystemParts.cs:163; M/L) seen: L
- [x] Print files over a day old are deleted (OddSnap.Desktop/Services/SystemParts.cs:168; M/L) seen: L
- [x] WebP pictures open without a download (OddSnap.Desktop/Services/SystemParts.cs:154; M/L) seen: L
- [x] Open, save and folder windows are those of the system (OddSnap.Toolkit/Forms/Dialogs.cs:22; M/L) seen: L
- [x] Saving asks before it replaces a file (OddSnap.Toolkit/Wpf/Extras.cs:136; M/L) seen: L
- [x] Saving adds the file ending when it is missing (OddSnap.Toolkit/Wpf/Extras.cs:154; M/L) seen: L

### Extra programs and secrets
- [~] Python is installed with brew on Mac (OddSnap.Desktop/Services/SystemParts.cs:51; M)
- [x] Python is installed with apt, dnf, pacman or zypper on Linux (OddSnap.Desktop/Services/SystemParts.cs:51; L) seen: L
- [x] Linux shows the system's password window for that (OddSnap.Desktop/Services/SystemParts.cs:94; L) seen: L
- [x] Says "No package manager was found." without one (OddSnap.Desktop/Services/SystemParts.cs:90; M/L) seen: L
- [x] Python 3.11 to 3.14 work (OddSnap.Desktop/Services/SystemParts.cs:129; M/L) seen: L
- [x] Keys for upload services are saved encrypted (OddSnap.Desktop/Services/Secrets.cs:29; M/L) seen: L
- [x] The file that opens them can be read only by the user (OddSnap.Desktop/Services/Secrets.cs:23; M/L) seen: L

### Start with system and uninstall
- [x] Mac: starts with the system through a login item file (OddSnap.Desktop/Services/UninstallService.cs:117; M) seen: M
- [x] Linux: starts with the system through an autostart entry (OddSnap.Desktop/Services/UninstallService.cs:93; L) seen: L
- [x] A copy from a build folder never starts with the system (OddSnap.Desktop/Services/UninstallService.cs:28; M/L) seen: L
- [x] Linux: makes a menu entry with a 512 pixel icon (OddSnap.Desktop/Services/UninstallService.cs:41; L) seen: L
- [x] Linux: the menu entry can be turned off (OddSnap.Desktop/Services/UninstallService.cs:30; L) seen: L
- [x] Linux: the entry says "Screenshots, recordings and text from the screen" (OddSnap.Desktop/Services/UninstallService.cs:106; L) seen: L
- [x] Linux: the entry is found by screenshot, capture, record, gif and ocr (OddSnap.Desktop/Services/UninstallService.cs:112; L) seen: L
- [x] Uninstall moves the app or AppImage to the trash (OddSnap.Desktop/Services/UninstallService.cs:156; M/L) seen: L
- [x] Uninstall removes the GNOME shortcuts (OddSnap.Desktop/Services/UninstallService.cs:149; L) seen: L
- [x] Uninstall removes the COSMIC shortcuts (OddSnap.Desktop/Services/UninstallService.cs:151; L) seen: L
- [x] Uninstall removes the hidden KDE entry (OddSnap.Desktop/Services/UninstallService.cs:153; L) seen: L
- [x] Uninstall also deletes the app's data (App/App.Startup.cs:25; M/L) seen: L

### Words
- [x] Texts say macOS, Linux or "the system" instead of Windows (OddSnap.Desktop/Services/LocalizationService.Desktop.cs:28; M/L) seen: L
- [x] Texts say Mac instead of PC (OddSnap.Desktop/Services/LocalizationService.Desktop.cs:36; M)
- [~] Texts say ⌘ instead of Ctrl (OddSnap.Desktop/Services/LocalizationService.Desktop.cs:42; M)
- [x] Some texts have their own Mac or Linux version in every language (OddSnap.Desktop/Services/LocalizationService.Desktop.cs:44; M/L) seen: L

### Settings window
- [~] macOS 26: Apple's own sidebar with search, as in System Settings (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:16; M)
- [~] macOS 26: back and forward buttons above the page (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:77; M)
- [x] In the search box Up, Down, Enter and Escape work (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:88; M) seen: M
- [x] The sidebar is 232 wide with rows of 32 (OddSnap.Desktop/Platform/Mac/MacMenu.cs:15; M)
- [x] The sidebar shows the app's name, version and logo (OddSnap.Desktop/Platform/Mac/MacMenu.cs:90; M)
- [-] macOS 26: the sidebar is a round panel with room around it, but not on 27 (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:153; M) **Not taken over:** settings-appkit/src/window.rs:309 a real sidebar, macOS decides how it looks
- [x] The window cannot be narrower than the menu plus 484 (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:113; M) seen: M
- [x] A narrow window shows the page name in the title (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:161; M/L) seen: M/L
- [x] The Start menu card is hidden (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:132; M) seen: M
- [x] General has a gear icon (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:133; M) seen: M
- [x] The HDR setting is hidden (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:168; M/L) seen: M/L
- [x] The setting for all monitors is hidden (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:169; M) seen: M
- [x] Rows are joined in one box with lines between them (OddSnap.Toolkit/Wpf/Rows.cs:45; M/L)
- [x] Hidden rows leave no gap or double line (OddSnap.Toolkit/Wpf/Rows.cs:50; M/L) seen: M

### Window look
- [x] Mac: windows have the title bar and buttons of macOS (OddSnap.Desktop/UI/OddSnapWindowChrome.cs:39; M)
- [x] Mac: a tall title bar with the buttons lower (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:214; M)
- [-] Linux: OddSnap draws a GNOME style title bar, 46 high (OddSnap.Toolkit/Wpf/WindowFrame.cs:17; L) **Not taken over:** settings-gtk/src/window.rs:294 real title bar of libadwaita; other windows have the frame of the desktop
- [-] Linux: windows have corners of 14 and a soft shadow (OddSnap.Toolkit/Wpf/WindowFrame.cs:18; L) **Not taken over:** settings-gtk/src/window.rs:294 libadwaita and the desktop draw the frame, with their own sizes
- [-] Linux: without window effects corners are square and there is no shadow (OddSnap.Toolkit/Wpf/WindowFrame.cs:123; L) **Not taken over:** settings-gtk/src/window.rs:294 libadwaita and the desktop draw the frame, with their own sizes
- [-] Linux: a maximized window has no shadow or round corners (OddSnap.Toolkit/Wpf/WindowFrame.cs:122; L) **Not taken over:** settings-gtk/src/window.rs:294 libadwaita and the desktop draw the frame, with their own sizes
- [-] Linux: title bar of a window in the back is half faded (OddSnap.Toolkit/Wpf/WindowFrame.cs:128; L) **Not taken over:** settings-gtk/src/window.rs:294 libadwaita and the desktop draw the frame, with their own sizes
- [x] Linux: double click on the title bar maximizes or restores (OddSnap.Toolkit/Wpf/WindowFrame.cs:63; L) seen: L
- [x] Linux: dragging the title bar moves the window (OddSnap.Toolkit/Wpf/WindowFrame.cs:62; L) seen: L
- [x] GNOME: title buttons follow the user's order and side (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:795; L) seen: L
- [x] Other Linux desktops: minimize, maximize and close on the right (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:796; L) seen: L
- [~] Linux: the close button is always there (OddSnap.Toolkit/Wpf/WindowFrame.cs:75; L)
- [x] Linux: windows are resized at their edges (OddSnap.Toolkit/Wpf/Hosting.cs:353; L) seen: L
- [x] Title text is light or dark after the window color (OddSnap.Toolkit/Wpf/WindowFrame.cs:126; L) seen: L
- [~] What's new, questions and the toolbar are round panels without title bar (OddSnap.Desktop/UI/OddSnapWindowChrome.cs:28; M/L) **Partly:** the news and the toolbar are; a question has the title bar of the desktop
- [x] Tray popups do not take the keyboard (OddSnap.Desktop/UI/OddSnapWindowChrome.cs:120; M/L) seen: M
- [x] A window opens in the middle of the monitor with the mouse (OddSnap.Toolkit/Wpf/Window.cs:316; M/L) seen: M/L
- [x] A window opens inside the free area, not under panels (OddSnap.Toolkit/Wpf/Window.cs:331; M/L) seen: L
- [x] A question window blocks the others (OddSnap.Toolkit/Wpf/Window.cs:178; M/L) seen: L
- [x] After it closes, the window before it is active again (OddSnap.Toolkit/Wpf/Window.cs:196; M/L) seen: L
- [x] The main button comes last in questions (OddSnap.Desktop/Presentation/Look.Desktop.cs:16; M/L) seen: L

### Colors, fonts and icons
- [x] Mac: light and dark follow macOS (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:486; M) seen: M
- [x] Mac: the accent color follows macOS (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:488; M) seen: M
- [~] Mac: less motion follows macOS (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:485; M)
- [x] Linux: light and dark follow the desktop (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:802; L) seen: L
- [x] XFCE: dark when the theme's name has "dark" in it (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:805; L) seen: L
- [x] Linux: the accent color follows the desktop (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:816; L) seen: L
- [x] Linux: less motion follows the desktop's animation switch (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:826; L) seen: L
- [x] Accent without one from the system: blue 0,122,255 on Mac, #3584E4 on Linux (OddSnap.Desktop/Presentation/Theme.cs:26; M/L) seen: L
- [x] Text on the accent is black or white, whichever reads better (OddSnap.Toolkit/Wpf/SystemLook.cs:80; M/L) seen: L
- [~] Mac colors are those of macOS (OddSnap.Toolkit/Wpf/SystemLook.cs:88; M)
- [x] Linux colors are those of GNOME apps (OddSnap.Toolkit/Wpf/SystemLook.cs:123; L) seen: L
- [x] Text is 13 pixels on Mac and 11 points on Linux (OddSnap.Toolkit/Wpf/SystemLook.cs:27; M/L) seen: M
- [~] Mac: the system font, and Menlo for code (OddSnap.Toolkit/Platform/NativeFonts.cs:12; M)
- [x] GNOME: the font from its settings (OddSnap.Toolkit/Platform/NativeFonts.cs:39; L) seen: L
- [x] KDE: the font from its settings, else sans-serif (OddSnap.Toolkit/Platform/NativeFonts.cs:30; L) seen: L
- [x] Letters the font lacks come from another installed font (OddSnap.Toolkit/Drawing/Text.cs:142; M/L) seen: L
- [x] Mac: icons are Apple's own symbols (OddSnap.Desktop/Platform/Mac/MacIcons.cs:212; M)
- [~] Mac: OddSnap's icon is used where Apple has none (OddSnap.Desktop/Platform/Mac/MacIcons.cs:219; M)

### Glass and shadows
- [~] macOS 26: Liquid Glass behind menus and panels (OddSnap.Desktop/Platform/Mac/MacGlass.cs:14; M)
- [~] Older macOS: the blur of menus and sidebars (OddSnap.Desktop/Platform/Mac/MacGlass.cs:14; M)
- [~] Glass follows the macOS setting for less transparency (OddSnap.Desktop/Platform/Mac/MacGlass.cs:6; M)
- [~] A light veil over Liquid Glass keeps text readable (OddSnap.Toolkit/Wpf/Glass.cs:16; M)
- [~] Linux: popups have a drawn shadow of 18 (OddSnap.Toolkit/Wpf/Hosting.cs:669; L)
- [x] Linux: no popup shadow without window effects (OddSnap.Toolkit/Wpf/Hosting.cs:669; L) seen: L
- [x] Tips have no shadow (OddSnap.Toolkit/Wpf/Hosting.cs:669; M/L) seen: L

### Scaling and monitors
- [x] Mac: everything is as sharp as the densest display (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:24; M) seen: M
- [x] A monitor that is added or removed is noticed (OddSnap.Toolkit/Platform/Screens.cs:38; M/L) seen: M/L
- [-] Without any monitor it acts as if there were one of 1920 by 1080 (OddSnap.Toolkit/Platform/Screens.cs:56; M/L)
- [~] Every window fits at each interface scale (OddSnap.Desktop.Tests/LanguageTests.cs:55; M/L)

### Buttons, switches and lists
- [~] Mac: switches, buttons, checkboxes, lists and sliders are Apple's own (OddSnap.Desktop/Platform/Mac/MacControls.cs:13; M)
- [-] Mac: they are drawn by OddSnap when the interface is scaled (OddSnap.Toolkit/Wpf/SystemControls.cs:82; M) **Not taken over:** settings-appkit/src/controls.rs:52 the real sizes of macOS
- [x] Mac: a list in a row has a border only under the mouse (OddSnap.Desktop/Platform/Mac/MacControls.cs:202; M) seen: M
- [x] Mac: buttons that delete are red (OddSnap.Desktop/Platform/Mac/MacControls.cs:238; M) seen: M
- [x] Mac: a list opens with the keyboard (OddSnap.Desktop/Platform/Mac/MacControls.cs:64; M) seen: M
- [~] Switches are 36 by 16 on Mac (OddSnap.Toolkit/Looks/Mac.xaml:6; M)
- [-] Switches are 46 by 26 on Linux (OddSnap.Toolkit/Looks/Linux.xaml:6; L) **Not taken over:** settings-gtk/src/page.rs the real controls of libadwaita, with their sizes
- [-] A switch slides in 160 ms, at once with less motion (OddSnap.Toolkit/Wpf/Buttons.cs:334; M/L) **Not taken over:** settings-gtk/src/page.rs the real controls of libadwaita, with their sizes
- [x] A button acts only when the mouse is let go on it (OddSnap.Toolkit/Wpf/Buttons.cs:50; M/L) seen: L
- [x] Space and Enter press a button (OddSnap.Toolkit/Wpf/Buttons.cs:69; M/L) seen: L
- [~] Arrows move through round choices and start over at the end (OddSnap.Toolkit/Wpf/Buttons.cs:218; M/L)
- [x] Mac: clicking a button does not move the keyboard focus (OddSnap.Toolkit/Wpf/Buttons.cs:43; M) seen: M
- [x] F4 or Alt with Up or Down opens a list (OddSnap.Toolkit/Wpf/Lists.cs:459; M/L) seen: L
- [x] Space opens a closed list (OddSnap.Toolkit/Wpf/Lists.cs:497; M/L) seen: L
- [x] Up and Down change a closed list (OddSnap.Toolkit/Wpf/Lists.cs:491; M/L) seen: L
- [-] Typing letters jumps to an entry; a pause of 1 second starts over (OddSnap.Toolkit/Wpf/Lists.cs:504; M/L) **Not taken over:** the short lists of GTK work as in other programs of GNOME
- [x] The wheel over a closed list does not change it (OddSnap.Toolkit/Wpf/Lists.cs:454; M/L) seen: L
- [x] An open list is at most 420 high (OddSnap.Toolkit/Wpf/Lists.cs:253; M/L) seen: L
- [x] A slider moves with arrows, Page Up, Page Down, Home and End (OddSnap.Toolkit/Wpf/Scrolling.cs:556; M/L) seen: L
- [x] A click beside the slider knob jumps there (OddSnap.Toolkit/Wpf/Scrolling.cs:534; M/L) seen: L

### Keyboard and focus in windows
- [x] Tab goes on and Shift+Tab back, around at the end (OddSnap.Toolkit/Wpf/Input.cs:319; M/L) seen: M/L
- [x] Arrows go to the nearest control in that direction (OddSnap.Toolkit/Wpf/Input.cs:374; M/L) seen: L
- [x] The focus ring shows only after a key was used (OddSnap.Toolkit/Wpf/Input.cs:267; M/L) seen: L
- [~] The ring has the accent color, 3.5 wide on Mac and 2 on Linux (OddSnap.Toolkit/Wpf/Surface.cs:151; M/L)
- [x] Enter presses the main button (OddSnap.Toolkit/Wpf/Window.cs:437; M/L) seen: L
- [x] Escape presses Cancel (OddSnap.Toolkit/Wpf/Window.cs:440; M/L) seen: L
- [x] Mac: Command+W closes the window (OddSnap.Toolkit/Wpf/Window.cs:430; M) seen: M
- [x] Mac: Command does what Ctrl does elsewhere (OddSnap.Toolkit/Forms/Desktop.cs:39; M) seen: M
- [x] Mac: Control+click is a right click (OddSnap.Toolkit/Wpf/Hosting.cs:195; M) seen: M
- [x] The menu key and Shift+F10 open the right-click menu (OddSnap.Toolkit/Wpf/Input.cs:273; M/L) seen: L
- [x] A double click may take 500 ms (OddSnap.Toolkit/Forms/Desktop.cs:279; M/L) seen: L

### Menus and tips
- [x] Up, Down, Home, End, Enter, Space and Escape work in menus (OddSnap.Toolkit/Wpf/Popups.cs:156; M/L) seen: L
- [x] Right opens and Left closes a menu inside a menu (OddSnap.Toolkit/Wpf/Popups.cs:170; M/L) seen: L
- [x] A menu inside a menu opens after 180 ms (OddSnap.Toolkit/Wpf/Popups.cs:132; M/L) seen: L
- [x] The right mouse button also chooses (OddSnap.Toolkit/Wpf/Popups.cs:343; M/L) seen: L
- [x] A click beside a menu closes it (OddSnap.Toolkit/Wpf/Popups.cs:41; M/L) seen: M/L
- [x] The focus goes back to where it was (OddSnap.Toolkit/Wpf/Popups.cs:224; M/L) seen: L
- [-] Menu corners are 13 on Mac and 7 on Linux (OddSnap.Toolkit/Wpf/SystemLook.cs:52; M/L) **Not taken over:** desktop/src/drawn_menu.rs 8 on Linux; a Mac has its own menus
- [-] Tips come after 900 ms on Mac and 500 ms on Linux (OddSnap.Toolkit/Wpf/Popups.cs:365; M/L)
- [-] The next tip within 300 ms comes after 100 ms (OddSnap.Toolkit/Wpf/Popups.cs:397; M/L) **Not taken over:** from one button to the next there is no waiting
- [x] A tip stays as long as the mouse does (OddSnap.Toolkit/Wpf/Popups.cs:366; M/L) seen: L
- [x] A click closes a tip (OddSnap.Toolkit/Wpf/Input.cs:128; M/L) seen: L
- [-] A tip is 18 below the pointer (OddSnap.Toolkit/Wpf/Hosting.cs:696; M/L) **Not taken over:** windows/src/drawn/tip.rs a tip is beside its button
- [x] The mouse goes through a tip (OddSnap.Toolkit/Wpf/Hosting.cs:732; M/L) seen: L
- [x] Capture menus open to the left or up when there is no room (OddSnap.Toolkit/Forms/Menus.cs:232; M/L) seen: L
- [x] Capture menus have corners of 8 (OddSnap.Toolkit/Forms/Menus.cs:285; M/L) seen: L
- [x] Capture menus choose when the mouse is let go (OddSnap.Toolkit/Forms/Menus.cs:328; M/L) seen: L
- [x] Capture menus close when another window becomes active (OddSnap.Toolkit/Forms/Menus.cs:330; M/L) seen: L
- [x] Capture menus: Up and Down go around and skip what is off (OddSnap.Toolkit/Forms/Menus.cs:344; M/L) seen: L

### Text fields
- [x] Tab into a field of one line selects all (OddSnap.Toolkit/Wpf/TextInput.cs:133; M/L) seen: M/L
- [x] Double click selects a word (OddSnap.Toolkit/Wpf/TextInput.cs:174; M/L) seen: M/L
- [x] Triple click selects the line (OddSnap.Toolkit/Wpf/TextInput.cs:176; M/L) seen: M/L
- [x] Shift+click selects up to there (OddSnap.Toolkit/Wpf/TextInput.cs:179; M/L) seen: M/L
- [x] Dragging selects (OddSnap.Toolkit/Wpf/TextInput.cs:182; M/L) seen: M/L
- [x] Right click has Cut, Copy, Paste and Select all (OddSnap.Toolkit/Wpf/TextInput.cs:197; M/L) seen: L
- [x] A password cannot be cut or copied (OddSnap.Toolkit/Wpf/TextInput.cs:212; M/L) seen: M/L
- [x] A password shows as dots (OddSnap.Toolkit/Wpf/TextInput.cs:268; M/L) seen: M/L
- [~] The text cursor blinks every 530 ms (OddSnap.Toolkit/Wpf/TextInput.cs:228; M/L)
- [x] The text cursor is 2 wide on Mac and 1 on Linux (OddSnap.Toolkit/Wpf/TextInput.cs:355; M/L) seen: L
- [~] The selection is half faded when the field is not in use (OddSnap.Toolkit/Wpf/TextInput.cs:343; M/L)
- [~] Chinese, Japanese and so on: unfinished text is underlined in the field (OddSnap.Toolkit/Wpf/TextInput.cs:285; M/L)
- [~] Their choice window opens at the text cursor (OddSnap.Toolkit/Wpf/Hosting.cs:271; M/L)
- [x] Text over the limit is cut (OddSnap.Toolkit/Wpf/TextInput.cs:466; M/L) seen: L
- [x] Line breaks become spaces in a field of one line (OddSnap.Toolkit/Wpf/TextInput.cs:462; M/L) seen: L
- [x] Ctrl+Z undoes a word at a time (OddSnap.Toolkit/Wpf/TextInput.cs:453; M/L) seen: L
- [x] Ctrl+Shift+Z does it again (OddSnap.Toolkit/Wpf/TextInput.cs:613; M/L) seen: L
- [x] Ctrl+Y does too (OddSnap.Toolkit/Wpf/TextInput.cs:614; L) seen: L
- [x] Text the app put in itself cannot be undone (OddSnap.Toolkit/Wpf/TextInput.cs:431; M/L) seen: M/L
- [x] Going by word uses Alt on Mac and Ctrl on Linux (OddSnap.Toolkit/Wpf/TextInput.cs:603; M/L) seen: L
- [x] Command with Left or Right goes to the end of the line (OddSnap.Toolkit/Wpf/TextInput.cs:640; M) seen: M
- [x] Command with Up or Down goes to the start or end of the text (OddSnap.Toolkit/Wpf/TextInput.cs:642; M) seen: M
- [x] Command+Backspace deletes to the start of the line (OddSnap.Toolkit/Wpf/TextInput.cs:621; M) seen: M
- [x] Ctrl+Home and Ctrl+End go to the start or end (OddSnap.Toolkit/Wpf/TextInput.cs:648; L) seen: L
- [x] Shift+Insert pastes (OddSnap.Toolkit/Wpf/TextInput.cs:620; M/L) seen: L
- [x] Shift+Delete cuts (OddSnap.Toolkit/Wpf/TextInput.cs:623; L) seen: L
- [x] An emoji is one step for the text cursor (OddSnap.Toolkit/Wpf/TextInput.cs:529; M/L) seen: L
- [x] A hint shows in an empty field (OddSnap.Toolkit/Wpf/TextInput.cs:676; M/L) seen: L
- [x] A field can have a button that empties it (OddSnap.Toolkit/Wpf/TextInput.cs:690; M/L) seen: M/L
- [-] Text typed on the capture screen can be 32767 long (OddSnap.Toolkit/Forms/Control.cs:658; M/L)

### Scrolling
- [~] Scroll bars lie over the content and take no room (OddSnap.Toolkit/Wpf/Scrolling.cs:65; M/L)
- [~] They are 4 wide, 8 under the mouse (OddSnap.Toolkit/Wpf/Scrolling.cs:322; M/L)
- [~] They hide after 900 ms (OddSnap.Toolkit/Wpf/Scrolling.cs:263; M/L)
- [~] The handle is at least 32 long (OddSnap.Toolkit/Wpf/Scrolling.cs:261; M/L)
- [x] A click beside the handle jumps there (OddSnap.Toolkit/Wpf/Scrolling.cs:377; M/L) seen: L
- [x] One wheel notch is 48 pixels (OddSnap.Toolkit/Wpf/Scrolling.cs:400; M/L) seen: L
- [~] Shift with the wheel scrolls sideways (OddSnap.Toolkit/Wpf/Scrolling.cs:401; M/L)
- [~] At the end of a list the page around it scrolls on (OddSnap.Toolkit/Wpf/Scrolling.cs:407; M/L)
- [~] Page Up and Page Down move 90% of what is seen (OddSnap.Toolkit/Wpf/Scrolling.cs:415; M/L)
- [~] Ctrl+Home and Ctrl+End go to the start and end (OddSnap.Toolkit/Wpf/Scrolling.cs:417; M/L)
- [x] Small touchpad steps are added up (OddSnap.Toolkit/Wpf/Hosting.cs:227; M/L) seen: M

### Drag and drop
- [x] Captures can be dragged out as files (OddSnap.Toolkit/Wpf/DragDrop.cs:86; M/L) seen: L
- [-] Text is dragged when there is no file (OddSnap.Toolkit/Wpf/DragDrop.cs:89; M/L)
- [-] Files, text and pictures can be dropped on a window (OddSnap.Toolkit/Wpf/DragDrop.cs:106; M/L)
- [-] Files can be dropped on capture windows too (OddSnap.Toolkit/Forms/Form.cs:878; M/L)
- [x] The pointer shows where dropping is not possible (OddSnap.Toolkit/Wpf/DragDrop.cs:145; M/L) seen: L
- [x] A drag starts after 4 pixels (OddSnap.Toolkit/Wpf/Window.cs:587; M/L) seen: M

### Right to left
- [x] Arabic and Hebrew turn the whole window around (OddSnap.Toolkit/Wpf/FrameworkElement.cs:340; M/L) seen: L
- [x] Pictures and codes are not turned (OddSnap.Desktop.Tests/RightToLeftTests.cs:57; M/L) seen: L
- [x] Mixed text is put in the right order (OddSnap.Toolkit/Drawing/ReadingOrder.cs:28; M/L) seen: L
- [x] Arabic letters are joined (OddSnap.Toolkit/Drawing/Text.cs:148; M/L)
- [x] Left and Right swap in lists and sliders (OddSnap.Toolkit/Wpf/FrameworkElement.cs:354; M/L) seen: M
- [x] In text fields the arrows follow the reading direction (OddSnap.Toolkit/Wpf/TextInput.cs:633; M/L) seen: L
- [~] Lists open from the right edge (OddSnap.Toolkit/Wpf/Hosting.cs:673; M/L)
- [x] The capture menu begins at the right (OddSnap.Desktop.Tests/RightToLeftTests.cs:116; M/L) seen: M/L
- [x] Linux: title buttons move to the other side (OddSnap.Toolkit/Wpf/WindowFrame.cs:117; L) seen: L
- [x] Mac: window buttons move to the other side after the next start (OddSnap.Desktop/Platform/Mac/MacDesktop.cs:205; M) seen: M

### Accessibility
- [x] Mac: Apple's own controls have names for the screen reader (OddSnap.Desktop/Platform/Mac/MacControls.cs:192; M) seen: M
- [x] Linux: title buttons have names for the screen reader (OddSnap.Toolkit/Wpf/WindowFrame.cs:169; L) seen: L

### What the system check tries on a real computer
- [x] Prints the system, light or dark, accent, wallpaper and monitors (OddSnap.SystemCheck/Program.cs:48; M/L)
- [x] Tray icon shows (OddSnap.SystemCheck/Program.cs:58; M/L)
- [x] Apple's controls change the settings (OddSnap.SystemCheck/Program.cs:68; M) **Tried in:** settings-appkit/examples/pictures.rs seen: M
- [x] A search for "fps" and Enter opens Recording (OddSnap.SystemCheck/Controls.cs:116; M) **Tried in:** settings-appkit/examples/pictures.rs seen: M
- [x] There is a monitor (OddSnap.SystemCheck/Program.cs:72; M/L)
- [x] Capture is allowed (OddSnap.SystemCheck/Program.cs:73; M/L)
- [x] A picture has the right pixels (OddSnap.SystemCheck/Program.cs:107; M/L)
- [x] The whole screen can be taken (OddSnap.SystemCheck/Program.cs:115; M/L)
- [x] A window is found within 4 pixels of its place (OddSnap.SystemCheck/Program.cs:120; M/L) seen: M
- [x] The active window is found (OddSnap.SystemCheck/Program.cs:129; M/L)
- [x] One window can be taken alone (OddSnap.SystemCheck/Program.cs:135; M/L)
- [x] The flash is there within 100 ms (OddSnap.SystemCheck/Flashes.cs:57; M/L)
- [x] The flash is gone after 0.8 seconds (OddSnap.SystemCheck/Flashes.cs:61; M/L) seen: M/L
- [x] The flash is not in the next picture (OddSnap.SystemCheck/Flashes.cs:68; M/L)
- [x] Clicks go through the flash (OddSnap.SystemCheck/Flashes.cs:80; M/L) seen: M/L
- [x] 20 flashes in a row leave none behind (OddSnap.SystemCheck/Flashes.cs:101; M/L)
- [x] No flash with animations off (OddSnap.SystemCheck/Flashes.cs:45; M/L) **Tried in:** core/src/flash.rs, a test seen: L
- [x] The pointer can be moved (OddSnap.SystemCheck/Program.cs:143; M/L)
- [x] A shortcut works, and is given back (OddSnap.SystemCheck/Program.cs:153; M/L)
- [x] Pressed keys are seen for recordings (OddSnap.SystemCheck/Program.cs:167; M/L)
- [x] 5 wheel notches scroll 150 to 1500 pixels (OddSnap.SystemCheck/Program.cs:188; M/L) seen: M/L
- [x] Text goes through the clipboard, also Polish and Japanese (OddSnap.SystemCheck/Program.cs:211; M/L)
- [x] A picture goes through the clipboard, as PNG for others on Linux (OddSnap.SystemCheck/Program.cs:218; M/L)
- [x] Text in a picture is read (OddSnap.SystemCheck/Program.cs:231; M/L)
- [x] 60 pictures in a row work (OddSnap.SystemCheck/Program.cs:238; M/L)
- [x] FFmpeg downloads (OddSnap.SystemCheck/Program.cs:248; M/L) **Tried in:** .github/workflows/rust.yml with extras/examples/get_ffmpeg.rs seen: M/L
- [x] A 2.5 s video at 30 frames has over 45 frames (OddSnap.SystemCheck/Program.cs:256; M/L)
- [x] A GIF is made (OddSnap.SystemCheck/Program.cs:270; M/L)
- [x] Sound is recorded (OddSnap.SystemCheck/Program.cs:279; M/L) seen: L
- [x] A file goes to the trash (OddSnap.SystemCheck/Program.cs:286; M/L)
- [x] The screen is kept on (OddSnap.SystemCheck/Program.cs:293; M/L)
- [x] An own window is left out of the picture (OddSnap.SystemCheck/Program.cs:294; M/L)
- [ ] A mode called "look" saves pictures of every window and settings page (OddSnap.SystemCheck/Looks.cs:65; M/L) **In part:** settings-appkit/examples/pictures.rs, settings-gtk/tests/pictures.rs, desktop/examples/editor_pictures.rs settings and editor, not every window

### Behaviour named by the tests
- [~] A long caption list scrolls and can be corrected (OddSnap.Desktop.Tests/CaptionListTests.cs:20; M/L)
- [x] The flash is the same as on Windows (OddSnap.Desktop.Tests/CaptureFlashTests.cs:32; M/L) seen: L
- [x] Whole screen captures do not flash (OddSnap.Desktop.Tests/CaptureFlashTests.cs:52; M/L) seen: L
- [x] Dragging selects an area (OddSnap.Desktop.Tests/CaptureTests.cs:39; M/L) seen: L
- [x] The ruler works at every angle, with the magnifier (OddSnap.Desktop.Tests/CaptureTests.cs:66; M/L) seen: M/L
- [x] The magnifier lands where the button is let go (OddSnap.Desktop.Tests/CaptureTests.cs:91; M/L) seen: M/L
- [x] Escape closes the capture screen (OddSnap.Desktop.Tests/CaptureTests.cs:142; M/L) seen: L
- [x] The editor draws an arrow and undoes it (OddSnap.Desktop.Tests/CaptureTests.cs:158; M/L) seen: L
- [x] A pasted picture keeps its pixels (OddSnap.Desktop.Tests/ClipboardTests.cs:144; M/L) seen: L
- [x] A preview is left alone by the window manager (OddSnap.Desktop.Tests/DesktopTests.cs:23; L) seen: L
- [x] Without window effects a window is only where its picture is (OddSnap.Desktop.Tests/DesktopTests.cs:45; L) seen: L
- [~] Every icon is in the icon font (OddSnap.Desktop.Tests/IconTests.cs:16; M/L)
- [x] The volume is saved once, when the slider rests (OddSnap.Desktop.Tests/InputTests.cs:75; M/L) seen: L
- [x] Search finds a setting (OddSnap.Desktop.Tests/InputTests.cs:138; M/L) seen: M/L
- [x] A long tip wraps (OddSnap.Desktop.Tests/InputTests.cs:256; M/L) seen: L
- [-] Every text fits in every language (OddSnap.Desktop.Tests/LanguageTests.cs:17; M/L)
- [x] A capture can be dragged out of Recent captures as a file (OddSnap.Desktop.Tests/RecentCapturesTests.cs:41; M/L) seen: L
- [x] The search bar stays while History scrolls (OddSnap.Desktop.Tests/RecentCapturesTests.cs:137; M/L) seen: M/L
- [x] The editor plays a recording itself (OddSnap.Desktop.Tests/RecordingPlaybackTests.cs:19; M/L) seen: M/L
- [x] The timeline can be dragged (OddSnap.Desktop.Tests/RecordingPlaybackTests.cs:60; M/L) seen: M/L
- [x] Search hints are translated (OddSnap.Desktop.Tests/SettingsLookTests.cs:44; M/L) seen: M/L
- [x] No text names Windows (OddSnap.Desktop.Tests/SystemWordsTests.cs:42; M/L) seen: L

### Missing on Mac or Linux
- [-] Microsoft Store version and its updates (OddSnap.Desktop/Services/SystemParts.cs:15; M/L)
- [-] Updating FFmpeg and Python from inside OddSnap (OddSnap.Desktop/Services/SystemParts.cs:98; M/L)
- [-] HDR screens are not converted specially (OddSnap.Desktop/Capture/ScreenCapture.cs:9; M/L)
- [-] The faster recording path on the graphics card (OddSnap.Desktop/Capture/ScreenCapture.cs:73; M/L)
- [-] Snap Layouts on the maximize button (OddSnap.Desktop/UI/OddSnapWindowChrome.cs:102; M/L)
- [-] Typing a shortcut that the system keeps for itself (OddSnap.Desktop/UI/OddSnapWindowChrome.cs:112; M/L)
- [-] Capture screen over all monitors at once (OddSnap.Desktop/Capture/ScreenCapture.cs:12; M)
- [-] Running stickers on the graphics card (needs NVIDIA) (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:174; M)
- [-] Start menu setting (OddSnap.Desktop/UI/SettingsWindow.Desktop.cs:132; M)
- [-] Share button (OddSnap.Desktop/Services/ShareService.cs:3; L)
- [-] Wayland: turning the wheel in scroll capture (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:720; L)
- [-] Wayland: showing clicks and keys in recordings (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:701; L)
- [-] Wayland: finding windows that do not run through X (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:427; L)
- [-] Wayland: taking a covered window alone (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:183; L)
- [-] Wayland: the pointer in portal pictures (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:74; L)
- [-] Wayland: finding parts of a window (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:694; L)
- [-] Wayland: Escape while another program has the keyboard (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:699; L)
- [-] Linux: leaving own windows out of a picture; they are made invisible instead (OddSnap.Desktop/Platform/Linux/LinuxDesktop.cs:475; L)
- [-] Special care to stay above full screen games (OddSnap.Desktop/Capture/CaptureWindows.cs:14; M/L)
- [-] Following a high contrast setting (OddSnap.Desktop/Presentation/Theme.cs:8; M/L)
- [~] Pen input (OddSnap.Desktop/Native/User32.cs:29; M/L)
- [x] Icons in the tray menu (OddSnap.Desktop/Helpers/TrayMenu.cs:11; M/L) seen: L
- [-] Shortcuts in the menu bar menu (OddSnap.Desktop/Helpers/TrayMenu.cs:14; M)
- [-] Saving secrets in the Keychain or the desktop's key store (OddSnap.Desktop/Services/Secrets.cs:14; M/L)
- [x] The print window of the system; the PDF viewer prints (OddSnap.Desktop/Services/SystemParts.cs:163; M/L) seen: L
- [-] Sending to Word, PowerPoint and Excel (Services/OfficeExportService.cs:57; M/L)
- [-] Screen readers cannot see what OddSnap draws itself: most of the Linux windows and all capture screens (OddSnap.Toolkit/Wpf/Extras.cs:15; M/L)
- [-] Choosing which speakers are recorded; it is always all sound (OddSnap.Desktop/Platform/Mac/MacSound.cs:23; M)
- [-] An entry in the system's list of installed apps (OddSnap.Desktop/Services/UninstallService.cs:80; M/L)

## Only skimmed

These parts were not read in full, so something may be missing there.

### 1. Start, tray, shortcuts, setup, updates, logs
- .github/workflows/build.yml: the packaging steps are the same idea as in release.yml
- scripts/msix/New-MsixImages.ps1, README.md, Publish-Store.ps1 and scripts/winget/Submit-WingetSubmission.ps1, Publish-FirstWingetRelease.ps1: only for the developer
- scripts/Verify-ReleaseSignatures.ps1: not read; checks signatures before release
- scripts/readme-badges.mjs and refresh-star-history.yml: only pictures in the README
- OddSnap.Generator: turns window files into code when building; nothing to notice

### 2. Capture and the bar
- App/App.Capture.cs: lines 87-344 are recording, covered in the recording list
- Capture/RegionOverlayForm.Selection.cs: moves drawings, covered in the drawing list
- Capture/RegionOverlayForm.Preferences.cs: drawing choices, covered in the drawing list
- Capture/RegionOverlayForm.Paint.Pickers.cs: emoji and font pickers, covered in the drawing list
- Capture/CaptureOverlayHotPathWarmup.cs: only makes the first capture faster
- Capture/GdiBlitSource.cs: only for speed
- Capture/GdiPicture.cs: only for speed
- Capture/MonitorFrameStream.cs: only searched; the Windows service that reads monitors and windows
- Native/Shcore.cs, Native/Dwm.cs, Native/User32.cs: only searched; plain Windows calls
- OddSnap.Desktop/Platform/Mac/MacGlass.cs: not read; look of the bars on Mac
- OddSnap.Desktop/Platform/Linux/Portal.cs: read in part
- OddSnap.Desktop/Platform/Linux/X11.cs: read in part
- OddSnap.Desktop/Platform/Linux/CosmicCursor.cs: read in part

### 3. Drawing tools, editor, stickers, pins
- UI/ToastWindow.xaml.cs: only the "Open with" and Office part; the preview is another area
- UI/Settings/SettingsWindow.Stickers.cs: first 330 lines; the settings window is another area
- Capture/RegionOverlayForm.Adjust.cs: belongs to selecting an area

### 4. Preview, saving, history, uploads
- UI/Settings/SettingsWindow.UploadsAndMisc.cs: read the upload, test and AI parts; the plain field-saving code was only searched
- UI/Settings/SettingsWindow.Uploads.cs: the sticker model part belongs to stickers
- UI/SettingsWindow.xaml: only the history, upload and saving parts were searched
- Services/OfficeExportService.cs: the last part was not read
- OddSnap.Toolkit clipboard and Linux file window code: only the entry points
- The "Make smaller" window: belongs to the editor area

### 5. Settings, sounds, languages, look
- UI/Controls/CaptureDemo.cs: only times and steps read, not each drawing
- UI/Controls/ButtonBorder.cs, OddSnapTitleBar.xaml.cs, ProviderSection.cs: only draw the look
- UI/Settings/SettingsWindow.TextColorHistory.cs, SettingsWindow.CodeHistory.cs: belong to the History area
- OddSnap.Toolkit: the inside of the Mac and Linux window toolkit is outside this area
- OddSnap Localization/*.json, mac.json, linux.json: names and English words checked, not every translation
- Services/SoundPackSynth.cs: packs and lengths read, not every sound formula
- UI/Settings/SettingsWindow.Pages.g.cs: made by a tool

### 6. Recording, text, translation, codes, private info
- Capture/Nv12FrameCapturer.cs: comments and conditions only; speed work, no visible behaviour beyond the fallback
- Capture/Nv12Converter.cs: comments and conditions only; colour maths on the graphics card
- Services/PythonLauncherSelector.cs, Services/RuntimeModelOperationModels.cs: read, but they serve stickers (another area)
- UI/Settings/SettingsWindow.Recording.cs: history, sound and link parts left to the settings helper
- Capture/RegionOverlayForm.ColorSpectrum.cs: the colour popup for drawing, left to the drawing area

### 7. Mac and Linux
- OddSnap.Toolkit/Drawing/Graphics.cs, Images.cs, Shapes.cs, Icon.cs, Enums.cs: drawing plumbing, only searched
- OddSnap.Toolkit/Wpf/Xaml.cs, Styles.cs, Panels.cs, Shapes.cs, Drawing.cs, Imaging.cs, Elements.cs, FrameworkElement.cs, Controls.cs, Animation.cs, DependencyObject.cs, Dispatcher.cs, Primitives.cs, Events.cs, Markup.cs: layout and style plumbing, only searched
- OddSnap.Toolkit/Wpf/Lists.cs: lines 1-230 and 560-645 not read
- OddSnap.Toolkit/Forms/Basics.cs: small base types
- OddSnap.Toolkit/Looks/Mac.xaml, Linux.xaml: only the sizes at the top
- OddSnap.Desktop/Platform/Mac/ObjC.cs: only the way to call macOS
- OddSnap.Desktop/Localization/mac.json, linux.json: only that they exist, not each text
- OddSnap.Desktop.Tests: test names, not what is in the tests
- OddSnap.SystemCheck/Looks.cs: only which windows it saves
- scripts/desktop/setup-signing.sh: first 60 lines; only for the developer
