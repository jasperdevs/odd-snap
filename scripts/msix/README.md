# Microsoft Store package

```powershell
'win-x64', 'win-arm64', 'win-x86' | ForEach-Object { ./scripts/msix/Build-Msix.ps1 -Runtime $_ }
```

This makes `artifacts/msix/OddSnap-Store-<version>-<architecture>.msix`, one for each kind of PC. It needs PowerShell 7, the .NET 9 SDK and the Windows SDK. The package is
not signed: the Store signs it. The installer and portable copy on GitHub are built as before and do not use anything here.

| File | What it is |
| --- | --- |
| `identity.json` | The name and publisher. **The only place they are written.** They come from **Product identity** in Partner Center. The package family name is `jasperdevs.OddSnap_yz4b4p9aytwsm`, the Store ID `9N2JBW0TWHP4`. |
| `AppxManifest.xml` | What Windows is told about the app. The build fills in the parts in braces. |
| `New-MsixImages.ps1` | Makes every picture from `src/OddSnap/Assets/oddsnap.ico`, and those over 256 pixels from `assets/oddsnap-square.png`. Runs in each build, so a new logo only has to replace those files. |
| `THIRD-PARTY-NOTICES.txt` | The software in the package and its licenses. Add new dependencies here. |

The Store does not take versions that start with 0, so 0.10.22 becomes 1.10.22.0, and 1.0.0 will become 2.0.0.0.

## What is different in the Store copy

`Services/PackagedApp.cs` finds out whether OddSnap runs from its own package. If so:

- The parts for stickers and WebP pictures are in the package. The other versions download them when they are first used.
- The Store updates it. OddSnap does not look for updates, and **Check now** opens the updates page of the Store.
- Windows lists and removes it. **Uninstall** opens Installed apps, and the Start menu setting is hidden.
- It starts with Windows through a startup task, which is also under **Settings > Apps > Startup**. When it was turned off there, only the user can turn it on again.
- Settings, logs, downloaded models and Python parts are in `%LOCALAPPDATA%\Packages\<package>\LocalState`, and go when the app is uninstalled. Captures and history stay in Pictures.
- At its first start it takes over the settings of a copy from GitHub. Downloaded models, and drawings on earlier screenshots that could still be changed, are not taken over.

Only one OddSnap runs at a time, so uninstall the GitHub copy after changing to the one from the Store.

## Testing a package

Last done on December 22, 2026, with 1.10.22.0 for x64: it installed, ran and uninstalled cleanly, and passed the
certification kit. By hand, still to do: pressing the shortcuts, recording with microphone
and camera, installing FFmpeg, signing in with the startup task on, and "Open with".

1. Turn on Developer Mode in Windows Settings, close the other OddSnap and run
   `Add-AppxPackage -Register artifacts/msix/layout-x64/AppxManifest.xml`. Start it from the Start menu or as `OddSnap.exe`
   in Run: opened from the folder, it does not run as the package. `Get-AppxPackage *OddSnap* | Remove-AppxPackage` removes it.
   It shares the history in Pictures with the other OddSnap, so back that up first.
2. With it installed, run the certification kit in a terminal opened as administrator:
   `& "${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe" test -packagefullname <full name> -reportoutputpath <report.xml>`.
   The overall result should be PASS. Only **Blocked executables** fails, which is optional, see below.

### Blocked executables

The test looks for the names of command-line tools and for ways to start a program, in every file. The Store build leaves out
what it does not need: the updater (Velopack) and the `cmd.exe` call that deletes the installation folder. "Open with" no
longer uses `rundll32.exe` in any version. What stays:

- `OddSnap.dll` starts FFmpeg, winget, Python and Explorer, and opens links and files. Recording, installing FFmpeg, the
  optional models and "Show in folder" need that.
- .NET, WPF and the libraries start programs too (`System.Diagnostics.Process.dll`, `PresentationFramework.dll`,
  `Wpf.Ui.dll`, `AnimatedGif.dll`), and mention names like "cmd", "reg" and "MSBuild".
- Some matches are chance: three or four bytes of compiled code that read like "csi" or "dnx", and the letters "reg" after
  an "ö" in the Swedish word "föregående".

Do not rename or hide anything to get past it. The notes for the testers say this:

> The optional "Blocked executables" check of the Windows App Certification Kit reports this app. OddSnap is a full-trust
> desktop app and starts other programs only for its features: FFmpeg to record and edit video, winget to install FFmpeg or
> Python and Python to run optional local models, all after the user asks for it, File Explorer to show a saved file, and
> the app that the user chooses to open a file or link. It does not start cmd, PowerShell, reg or other command-line
> shells. Those names are in the .NET runtime and other libraries, or are chance matches in compiled code and translations.

## In Partner Center

The name is reserved and the identity is filled in. A name that is not used within three months is released again.
Start a submission and go through its pages:

1. **Pricing and availability**: all markets, public, free.
2. **Properties**: category **Photo + video**, the privacy policy <https://getoddsnap.com/privacy>, the website and a support
   contact. Every desktop app needs a privacy policy, so the page has to be online first.
3. **Age ratings**: a utility, not a game. Say that people can share pictures through services they choose.
4. **Packages**: upload all three `.msix` files. The Store gives each PC the right one.
5. **Store listings**: a description, screenshots, the 300 x 300 logo, and the license. Start the description with what needs
   other software, which the Store requires: "Recording, trimming, and captioning video needs FFmpeg, which OddSnap can
   install for you. Some optional features need Python." Put "GPL-3.0,
   https://github.com/jasperdevs/odd-snap/blob/main/LICENSE" under additional license terms.
6. **Submission options**: explain `runFullTrust`. For example: "OddSnap is a WPF desktop app. It needs full trust to
   capture the screen and other windows, to use global keyboard shortcuts, and to run FFmpeg for recording." This is
   part of the normal review and needs no approval beforehand, but it can take a little longer. In the notes for the
   testers, say that OddSnap runs in the notification area and which shortcut takes a screenshot, and add the note about
   blocked executables from above.
7. **Submit for certification**, on the overview page.

## Updates from GitHub

The first version had to be submitted by hand. After that, every release is sent to the Store by `.github/workflows/store.yml`,
once four secrets are in the repository. Without them a release only shows a warning. `Publish-Store.ps1` puts the three
packages into one bundle, replaces the ones in the Store and takes "What's new" from `docs/CHANGELOG.md`, without what is
only for macOS or Linux. The description, pictures and price stay as they are. Microsoft checks each update before it goes out.

Get the secrets once:

1. In [Partner Center](https://partner.microsoft.com/dashboard), open the gear, then **Account settings > Tenants**, and choose
   **Create Microsoft Entra ID**. It is free. It makes a new sign-in that ends in `.onmicrosoft.com`. The page shows the
   **tenant ID** afterwards.
2. Sign in to Partner Center with that new sign-in. Under **Account settings > User management > Microsoft Entra applications**,
   choose **Add Microsoft Entra application > Create**, call it "GitHub" and give it the role **Manager**.
3. Open it there and choose **Add new key**. It shows the **client ID** and the **key**, the key only this once. It also shows
   when the key expires: make a new one before that and replace the secret.
4. The **seller ID** is under **Account settings > Identifiers**.
5. On GitHub, under **Settings > Secrets and variables > Actions**, add them as `STORE_TENANT_ID`, `STORE_CLIENT_ID`,
   `STORE_CLIENT_SECRET` (the key) and `STORE_SELLER_ID`.

Then try it: **Actions > Microsoft Store > Run workflow** with the draft box ticked. It uploads everything and leaves a draft in
Partner Center. Submit it there, or delete it. While a draft is open, a release replaces it.

By hand it still works too: raise the version in `OddSnap.csproj`, build, and upload the new packages.

Sources: [package requirements](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements),
[restricted capabilities](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations),
[Store policies 7.20](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies),
[AppData in packages](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes),
[submission pages](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/create-app-submission),
[startup tasks](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.startuptask). Read in December 2026.
