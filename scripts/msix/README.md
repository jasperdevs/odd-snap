# Microsoft Store package

```powershell
./scripts/msix/Build-Msix.ps1
```

This makes `artifacts/msix/OddSnap-Store-<version>-x64.msix`. It needs the .NET 9 SDK and the Windows SDK. The package is
not signed: the Store signs it. The installer and portable copy on GitHub are built as before and do not use anything here.

| File | What it is |
| --- | --- |
| `identity.json` | The name and publisher. **The only place they are written.** They come from Partner Center. |
| `AppxManifest.xml` | What Windows is told about the app. The build fills in the parts in braces. |
| `New-MsixImages.ps1` | Makes every picture from `src/OddSnap/Assets/oddsnap.ico`, and those over 256 pixels from `assets/oddsnap-square.png`. Runs in each build, so a new logo only has to replace those files. |
| `THIRD-PARTY-NOTICES.txt` | The software in the package and its licenses. Add new dependencies here. |

The Store does not take versions that start with 0, so 0.10.22 becomes 1.10.22.0, and 1.0.0 will become 2.0.0.0.

## What is different in the Store copy

`Services/PackagedApp.cs` finds out whether OddSnap runs from its own package. If so:

- The Store updates it. OddSnap does not look for updates, and **Check now** opens the updates page of the Store.
- Windows lists and removes it. **Uninstall** opens Installed apps, and the Start menu setting is hidden.
- It starts with Windows through a startup task, which is also under **Settings > Apps > Startup**. When it was turned off there, only the user can turn it on again.
- Settings, logs, downloaded models and Python parts are in `%LOCALAPPDATA%\Packages\<package>\LocalState`, and go when the app is uninstalled. Captures and history stay in Pictures.
- At its first start it takes over the settings of a copy from GitHub. Downloaded models, and drawings on earlier screenshots that could still be changed, are not taken over.

Only one OddSnap runs at a time, so uninstall the GitHub copy after changing to the one from the Store.

## Before the first submission

1. Test the installed package. Turn on Developer Mode in Windows Settings, close the other OddSnap and run
   `Add-AppxPackage -Register artifacts/msix/layout-x64/AppxManifest.xml`. Check shortcuts (also Win+Shift+S), capture,
   recording with microphone and camera, installing FFmpeg, starting with Windows, and "Open with".
   `Get-AppxPackage *OddSnap* | Remove-AppxPackage` removes it.
2. Run the certification kit in a terminal opened as administrator:
   `& "${env:ProgramFiles(x86)}\Windows Kits\10\App Certification Kit\appcert.exe" test -appxpackagepath <package> -reportoutputpath <report.xml>`.
   It installs the package, so sign a copy of it with a test certificate that this PC trusts first.

## In Partner Center

1. Register as an individual developer at <https://storedeveloper.microsoft.com>. It is free and asks for an ID and a selfie.
   Starting anywhere else shows the old registration, which has a fee.
2. Create an app and reserve the name **OddSnap**. An unused reservation ends after three months.
3. Open **Product identity** and copy these to `identity.json`: Package/Identity/Name to `name`, Package/Identity/Publisher
   to `publisher`, and Package/Properties/PublisherDisplayName to `publisherDisplayName`. If the reserved name is not
   OddSnap, change `displayName` too. Build again.
4. Start a submission: free, the countries, category **Photo + video**, and the age rating questions.
   Say that people can share pictures through services they choose.
5. Privacy policy: <https://getoddsnap.com/privacy>. It is required for every desktop app, so it has to be online first.
6. Upload the `.msix` under **Packages**.
7. Under **Submission options**, explain `runFullTrust`. For example: "OddSnap is a WPF desktop app. It needs full trust to
   capture the screen and other windows, to use global keyboard shortcuts, and to run FFmpeg for recording." This is
   part of the normal review and needs no approval beforehand, but it can take a little longer.
8. Store listing: a description, at least one screenshot, and the license. Start the description with what needs other
   software, which the Store requires: "Recording video needs FFmpeg, which OddSnap can install for you. Some optional
   features install Python." Put "GPL-3.0, https://github.com/jasperdevs/odd-snap/blob/main/LICENSE" under additional license terms.
9. In the notes for the testers: OddSnap runs in the notification area, and which shortcut takes a screenshot.
10. Submit.

For each update: raise the version in `OddSnap.csproj`, build, and upload the new package.

Sources: [package requirements](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements),
[restricted capabilities](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/app-capability-declarations),
[Store policies 7.20](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies),
[AppData in packages](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes),
[registration](https://learn.microsoft.com/en-us/windows/apps/publish/whats-new-individual-developer),
[startup tasks](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.startuptask). Read in December 2026.
