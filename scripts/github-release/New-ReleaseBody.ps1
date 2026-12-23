# Writes the text of a GitHub release: the download first, then what changed.
param(
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Repository,
    [Parameter(Mandatory)] [string] $ChangelogPath,
    [Parameter(Mandatory)] [string] $OutputPath
)

$ErrorActionPreference = 'Stop'
$files = "https://github.com/$Repository/releases/download/v$Version"
$changes = (Get-Content -LiteralPath $ChangelogPath -Raw).Trim()

# The website shows only what comes after "What's new" (site/src/components/ReleaseCard.tsx).
$body = @"
### [Download OddSnap for Windows]($files/App-OddSnap-Setup-x64.exe)

Already have it? Open Settings and choose **Check for updates**.

## What's new

$changes

Something not working? [Report a problem](https://github.com/$Repository/issues/new/choose).

## Other downloads

| Your PC | Installer | Portable, nothing to install |
| --- | --- | --- |
| Most PCs (x64) | [Download]($files/App-OddSnap-Setup-x64.exe) | [Download]($files/App-OddSnap-Portable-x64.zip) |
| Windows on ARM | [Download]($files/App-OddSnap-Setup-arm64.exe) | [Download]($files/App-OddSnap-Portable-arm64.zip) |
| Older 32-bit PCs | [Download]($files/App-OddSnap-Setup-x86.exe) | [Download]($files/App-OddSnap-Portable-x86.zip) |

Or with winget: ``winget install --id JasperDevs.OddSnap -e``
"@
Set-Content -LiteralPath $OutputPath -Value $body -Encoding utf8
