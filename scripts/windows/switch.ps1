# Installs the candidate over the real 0.11.4 and 0.11.4 over the candidate, and looks whether settings and history
# stay. Only for GitHub's machines.
param([Parameter(Mandatory)] [Alias('Beta')] [string] $Setup)

$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This is only for a machine of GitHub.' }
$old = Join-Path $env:RUNNER_TEMP 'old'
gh release download v0.11.4 --repo jasperdevs/odd-snap --pattern App-OddSnap-Setup-x64.exe --dir $old
if ($LASTEXITCODE) { throw '0.11.4 could not be downloaded.' }
$normal = Join-Path $old 'App-OddSnap-Setup-x64.exe'
$folder = "$env:LOCALAPPDATA\JasperDevs.OddSnap\current"
$settings = "$env:APPDATA\OddSnap\settings.json"

function Stop-OddSnap { Get-Process OddSnap -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 2 }
function Install([string] $setup, [string] $version) {
    Stop-OddSnap
    $done = Start-Process $setup '--silent' -PassThru
    if (-not $done.WaitForExit(180000)) { throw "The installer of $version did not end." }
    if ($done.ExitCode) { throw "The installer of $version ended with $($done.ExitCode)." }
    Start-Sleep 3
    if ((Get-Content "$folder\sq.version" -Raw) -notmatch "<version>$([regex]::Escape($version))</version>") { throw "This is not $version." }
    if (-not (Get-Process OddSnap -ErrorAction Ignore)) { Start-Process "$folder\OddSnap.exe" }
    Start-Sleep 8
    if (-not (Get-Process OddSnap -ErrorAction Ignore)) { throw "$version closed." }
    Write-Output "$version is installed and runs."
}
function Get-Captures {
    $file = Get-ChildItem "$env:USERPROFILE\Pictures" -Recurse -Filter history.db -ErrorAction Ignore | Select-Object -First 1
    if (-not $file) { return 0 }
    [int](python -c 'import sqlite3, sys; print(sqlite3.connect(sys.argv[1]).execute("select count(*) from history_entries").fetchone()[0])' $file.FullName)
}
function New-Capture {
    $before = Get-Captures
    Start-Process "$folder\OddSnap.exe" fullscreen
    foreach ($i in 1..20) { Start-Sleep 1; if ((Get-Captures) -gt $before) { return } }
    throw 'A capture did not get into the history.'
}
function Assert-Kept([int] $captures) {
    if ((Get-Captures) -lt $captures) { throw "There were $captures captures, and now $(Get-Captures)." }
    $now = Get-Content $settings -Raw | ConvertFrom-Json
    if (-not $now.HasCompletedSetup -or $now.JpegQuality -ne 71) { throw 'The settings are not the same.' }
}

New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
'{"HasCompletedSetup":true,"SaveHistory":true,"JpegQuality":71}' | Set-Content $settings
$new = [regex]::Match((Get-Content src/OddSnap/OddSnap.csproj -Raw), '<Version>(.+?)</Version>').Groups[1].Value
Install $normal '0.11.4'
New-Capture
Install $Setup $new
Assert-Kept 1
New-Capture
Install $normal '0.11.4'
Assert-Kept 2
New-Capture
Stop-OddSnap
Write-Output "To $new and back: settings and history are kept."
