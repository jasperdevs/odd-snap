# Writes the text of a GitHub release: the download first, then what changed.
param(
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Repository,
    [Parameter(Mandatory)] [string] $ChangelogPath,
    [Parameter(Mandatory)] [string] $OutputPath
)

$ErrorActionPreference = 'Stop'
$files = "https://github.com/$Repository/releases/download/v$Version"
# The same buttons as in the README, as they were in this version.
$pictures = "https://raw.githubusercontent.com/$Repository/v$Version/assets/readme"
$changes = (Get-Content -LiteralPath $ChangelogPath -Raw).Trim()

# The website and the app show only what is under "What's new" (site/src/components/ReleaseCard.tsx, ReleaseNotes.cs).
$body = @"
<p>
  <a href="$files/App-OddSnap-Setup-x64.exe"><img src="$pictures/windows.svg" alt="Windows: most PCs (x64)" height="48" /></a>
  &nbsp;
  <a href="$files/App-OddSnap-Mac-arm64.dmg"><img src="$pictures/mac.svg" alt="Mac with Apple silicon" height="48" /></a>
  &nbsp;
  <a href="$files/App-OddSnap-Linux-x64.AppImage"><img src="$pictures/linux.svg" alt="Linux: most computers (x64)" height="48" /></a>
</p>

These are for most computers. For others, see [Other downloads](#other-downloads).

Already installed? Go to **Settings** and select **Check for updates**.

## What's new

$changes

Found a bug? [Report it here](https://github.com/$Repository/issues/new/choose).

## Other downloads

| Your PC | Installer | Portable |
| --- | --- | --- |
| Most PCs (x64) | [Download]($files/App-OddSnap-Setup-x64.exe) | [Download]($files/App-OddSnap-Portable-x64.zip) |
| Windows on ARM | [Download]($files/App-OddSnap-Setup-arm64.exe) | [Download]($files/App-OddSnap-Portable-arm64.zip) |
| Older 32-bit PCs | [Download]($files/App-OddSnap-Setup-x86.exe) | [Download]($files/App-OddSnap-Portable-x86.zip) |

| Your Mac or Linux computer | Download |
| --- | --- |
| Mac with Apple silicon | [Download]($files/App-OddSnap-Mac-arm64.dmg) |
| Mac with Intel | [Download]($files/App-OddSnap-Mac-x64.dmg) |
| Linux (x64) | [Download]($files/App-OddSnap-Linux-x64.AppImage) |
| Linux (Arm64) | [Download]($files/App-OddSnap-Linux-arm64.AppImage) |

With winget: ``winget install --id JasperDevs.OddSnap -e``
"@
Set-Content -LiteralPath $OutputPath -Value $body -Encoding utf8
