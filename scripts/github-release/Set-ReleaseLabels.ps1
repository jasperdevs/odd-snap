# Gives the files of a release names that people understand. GitHub shows these instead of the file names,
# which have to stay the same because installed copies of OddSnap download files by name.
param(
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Repository,
    [switch] $WhatIf
)

$ErrorActionPreference = 'Stop'
$pcs = @{ x64 = 'most PCs (x64)'; arm64 = 'Windows on ARM'; x86 = 'older 32-bit PCs' }
$others = @{ 'linux-x64' = 'Linux (x64)'; 'linux-arm64' = 'Linux on Arm'; 'osx-arm64' = 'Macs with Apple silicon'; 'osx-x64' = 'Macs with Intel' }

function Get-Label([string] $name) {
    $pc = if ($name.Replace('-Linux-', '-linux-').Replace('-Mac-', '-osx-') -match '(linux|osx)-(x64|arm64)') { $others["$($Matches[1])-$($Matches[2])"] }
        elseif ($name -match '(x64|arm64|x86)') { $pcs[$Matches[1]] }
    switch -Regex ($name) {
        '\.AppImage$' { return "OddSnap for $pc" }
        '\.pkg$' { return "Installer for $pc" }
        '-Mac-.*\.zip$' { return "App alone for $pc" }
        '-Setup-' { return "Installer for $pc" }
        '-Portable-' { return "Portable copy for $pc" }
        '-delta\.nupkg$' { return "Automatic updates: small update for $pc" }
        '-full\.nupkg$' { return "Automatic updates: full update for $pc" }
        '^releases\.' { return "Automatic updates: list for $pc" }
        '\.winget' { return "For winget: $name" }
    }
}

$release = gh api "repos/$Repository/releases/tags/v$Version" | ConvertFrom-Json
if ($LASTEXITCODE -ne 0) { throw "Release v$Version was not found." }
foreach ($asset in $release.assets) {
    $label = Get-Label $asset.name
    if (-not $label) { continue }
    if ($WhatIf) { "$($asset.name) -> $label"; continue }
    gh api --method PATCH "repos/$Repository/releases/assets/$($asset.id)" -f "name=$($asset.name)" -f "label=$label" --silent
    if ($LASTEXITCODE -ne 0) { throw "The label of $($asset.name) could not be set." }
}
