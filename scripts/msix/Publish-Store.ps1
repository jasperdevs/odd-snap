<#
.SYNOPSIS
Sends the packages in artifacts/msix to the Microsoft Store as an update, with what is new from docs/CHANGELOG.md.

.DESCRIPTION
Build-Msix.ps1 makes the packages, one for each kind of PC. The Store takes one file from its command-line tool, so they are
put into one bundle first. The description, pictures and price stay as they are in the Store. The tool (msstore) has to be
signed in already, see .github/workflows/store.yml.

.PARAMETER Draft
Leaves the update as a draft in Partner Center, to look at and submit there.

.PARAMETER BundleOnly
Makes the bundle and shows the notes, and sends nothing.
#>
#requires -Version 7
param(
    [string] $PackageDirectory = (Join-Path $PSScriptRoot '..\..\artifacts\msix'),
    [string] $Changelog = (Join-Path $PSScriptRoot '..\..\docs\CHANGELOG.md'),
    [switch] $Draft,
    [switch] $BundleOnly
)

$ErrorActionPreference = 'Stop'
$storeId = (Get-Content (Join-Path $PSScriptRoot 'identity.json') -Raw | ConvertFrom-Json).storeId
$folder = (Resolve-Path $PackageDirectory).Path
[xml]$csproj = Get-Content (Join-Path $PSScriptRoot '..\..\src\OddSnap\OddSnap.csproj') -Raw
$version = ($csproj.Project.PropertyGroup.Version | Select-Object -First 1).Trim()

function Invoke-Store([string[]] $Arguments) {
    $log = & msstore @Arguments
    if ($LASTEXITCODE -ne 0) { throw "msstore $($Arguments[0..1] -join ' ') failed ($LASTEXITCODE).`n$($log -join "`n")" }
    $log
}

# What the Store shows under "What's new in this version". It is only for Windows, and takes 1500 characters.
$lines = Get-Content -LiteralPath $Changelog |
    Where-Object { $_ -notmatch '^\s*-.*\b(Mac|macOS|Linux)\b' -or $_ -match '\bWindows\b' } |
    ForEach-Object { $_ -replace '^#+\s*', '' -replace '\*\*|`', '' -replace '\[([^\]]+)\]\([^)]+\)', '$1' }
$notes = ($lines -join "`n").Trim()
if ($notes.Length -gt 1500) { $notes = $notes.Substring(0, $notes.LastIndexOf("`n", 1499)).TrimEnd() }
Write-Host "What's new:`n$notes`n"

$packages = 'x64', 'arm64', 'x86' | ForEach-Object { Get-Item -LiteralPath (Join-Path $folder "OddSnap-Store-$version-$_.msix") }

$makeappx = Get-ChildItem (Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin\10.*\x64\makeappx.exe') |
    Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $makeappx) { throw 'makeappx.exe was not found. Install the Windows SDK.' }
$bundle = Join-Path $folder "OddSnap-Store-$version.msixbundle"
$files = Join-Path $folder 'bundle.txt'
@('[Files]') + @($packages | ForEach-Object { "`"$($_.FullName)`" `"$($_.Name)`"" }) | Set-Content -LiteralPath $files
# The version of the packages in it. Without one, a bundle gets today's date, and later ones would have to be higher.
$parsed = [version]$version
$log = & $makeappx.FullName bundle /f $files /p $bundle /bv "$($parsed.Major + 1).$($parsed.Minor).$($parsed.Build).0" /o 2>&1
if ($LASTEXITCODE -ne 0) { throw "makeappx failed ($LASTEXITCODE).`n$($log -join "`n")" }
Write-Host "Built $bundle ($([Math]::Round((Get-Item $bundle).Length / 1MB)) MB)"
if ($BundleOnly) { return }

# A draft first. It starts as a copy of what is in the Store, so everything but the packages stays.
Invoke-Store @('publish', $bundle, '--appId', $storeId, '--replacePackages', '--noCommit', '--uploadTimeout', '3600') | Out-Host

$submission = (Invoke-Store @('submission', 'get', $storeId)) -join "`n" | ConvertFrom-Json -Depth 100
foreach ($listing in $submission.Listings.PSObject.Properties.Value) {
    $listing.BaseListing | Add-Member -NotePropertyName ReleaseNotes -NotePropertyValue $notes -Force
}
$changed = Join-Path $folder 'submission.json'
$submission | ConvertTo-Json -Depth 100 | Set-Content -LiteralPath $changed -Encoding utf8
Invoke-Store @('submission', 'update', $storeId, $changed) | Out-Null

if ($Draft) {
    Write-Host 'The update is a draft in Partner Center now. Submit it there.'
    return
}

Invoke-Store @('submission', 'publish', $storeId) | Out-Host
Write-Host 'Microsoft checks the update now. It reaches everyone when that is done.'
