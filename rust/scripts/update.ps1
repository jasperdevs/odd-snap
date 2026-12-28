# Goes from the real 0.11.4 to this version and back, with settings and history, and removes it at the end. Only for
# GitHub's machines: it installs OddSnap and opens windows.
#
#   scripts/update.ps1 -Package <the -full.nupkg of scripts/pack.sh> -Version 0.11.5 -Pictures <folder>
param(
    [Parameter(Mandatory)] [string] $Package,
    [Parameter(Mandatory)] [string] $Version,
    [Parameter(Mandatory)] [string] $Pictures
)

$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This is only for a machine of GitHub. It installs OddSnap.' }
$old = '0.11.4'
$data = Join-Path $env:APPDATA 'OddSnap'
$app = Join-Path $env:LOCALAPPDATA 'JasperDevs.OddSnap'
$installed = Join-Path $app 'current\OddSnap.exe'
$images = [Environment]::GetFolderPath('MyPictures')
$history = Join-Path $images 'OddSnap History\history.db'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$menu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs\OddSnap.lnk'
if ((Test-Path $data) -or (Test-Path $app)) { throw "OddSnap is already in use here: $data, $app" }

$work = Join-Path $env:RUNNER_TEMP 'update'
New-Item -ItemType Directory -Force $work, $Pictures, $data | Out-Null
$new = (Resolve-Path $Package).Path
$small = (Resolve-Path ($Package -replace '-full\.nupkg$', '-delta.nupkg')).Path
$Pictures = Resolve-Path $Pictures
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

function Save-Look([string] $name, [int] $seconds) {
    Start-Sleep $seconds
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
    $graphics = [System.Drawing.Graphics]::FromImage($picture)
    $graphics.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
    $picture.Save((Join-Path $Pictures "$name.png"))
    $graphics.Dispose()
    $picture.Dispose()
}

function Stop-App {
    Get-Process OddSnap -ErrorAction Ignore | Stop-Process -Force
    while (Get-Process OddSnap -ErrorAction Ignore) { Start-Sleep -Milliseconds 100 }
}

function Get-Starts { @(Get-ChildItem (Join-Path $data 'logs') -Filter *.log -ErrorAction Ignore | Select-String 'perf.startup').Count }

function Start-App([string] $when) {
    $before = Get-Starts
    Start-Process $installed
    for ($i = 0; (Get-Starts) -le $before; $i++) {
        if ($i -ge 120) {
            Save-Look 'not-started' 0
            Get-ChildItem (Join-Path $data 'logs') -ErrorAction Ignore | Get-Content -Tail 40 | Write-Host
            throw "OddSnap did not start $when."
        }
        Start-Sleep -Milliseconds 500
    }
}

function Get-Captures {
    # Reads a copy, so nothing is locked.
    Copy-Item "$history*" $work -Force
    $code = 'import sqlite3, sys; print(sqlite3.connect(sys.argv[1]).execute("select count(*) from history_entries").fetchone()[0])'
    Set-Content (Join-Path $work 'count.py') $code
    [int](python (Join-Path $work 'count.py') (Join-Path $work 'history.db'))
}

# A capture of the whole screen has to be in the history afterwards.
function Add-Capture([string] $name) {
    $before = if (Test-Path $history) { Get-Captures } else { 0 }
    Start-Process $installed -ArgumentList 'fullscreen'
    Save-Look $name 5
    $after = Get-Captures
    Write-Host "Captures in history ($name): $before -> $after"
    if ($after -le $before) { throw "The capture is not in the history ($name)." }
}

# What a user chose has to stay the same through all of it.
$chosen = @{ InterfaceLanguage = 'de'; CaptureDelaySeconds = 0; ToastDurationSeconds = 7; FileNameTemplate = 'try-{year}-{rand}'; SoundVolume = 35; DisableAnimations = $true }
function Assert-Settings([string] $when) {
    $now = Get-Content (Join-Path $data 'settings.json') -Raw | ConvertFrom-Json
    foreach ($name in $chosen.Keys) {
        if ("$($now.$name)" -ne "$($chosen[$name])") { throw "$name is '$($now.$name)' and not '$($chosen[$name])' $when." }
    }
    Write-Host "The settings are the same $when."
}

function Assert-Version([string] $wanted) {
    $found = (Get-Item $installed).VersionInfo.FileVersion
    if (-not $found.StartsWith("$wanted.")) { throw "This is $found and not $wanted." }
    [xml] $about = Get-Content (Join-Path $app 'current\sq.version') -Raw
    if ($about.package.metadata.version -ne $wanted) { throw "The package says $($about.package.metadata.version) and not $wanted." }
    Write-Host "This is $wanted."
}

function Set-Version([string] $package) {
    Stop-App
    $step = Start-Process (Join-Path $app 'Update.exe') -ArgumentList '--silent', 'apply', '--norestart', '--package', "`"$package`"" -Wait -PassThru
    if ($step.ExitCode -ne 0) { throw "Update.exe ended with $($step.ExitCode) for $package." }
}

function Assert-Entries([string] $when) {
    $starts = (Get-ItemProperty $run).OddSnap
    if ($starts -ne "`"$installed`"") { throw "Starting with Windows runs '$starts' $when." }
    for ($i = 0; -not (Test-Path $menu); $i++) {
        if ($i -ge 20) { throw "There is nothing in the Start menu $when." }
        Start-Sleep -Milliseconds 250
    }
}

Write-Host "--- The real $old"
$from = "https://github.com/jasperdevs/odd-snap/releases/download/v$old"
Invoke-WebRequest "$from/App-OddSnap-Setup-x64.exe" -OutFile "$work\setup.exe"
Invoke-WebRequest "$from/OddSnap-Update-$old-win-x64-full.nupkg" -OutFile "$work\old-full.nupkg"
$settings = @{ HasCompletedSetup = $true; WriteDiagnosticLogs = $true } + $chosen
$settings | ConvertTo-Json | Set-Content (Join-Path $data 'settings.json')
$step = Start-Process "$work\setup.exe" -ArgumentList '--silent' -Wait -PassThru
if ($step.ExitCode -ne 0 -or -not (Test-Path $installed)) { throw "Setup ended with $($step.ExitCode)." }
Stop-App
Start-App "as $old"
Assert-Version $old
Add-Capture 'update-1-old'
Assert-Settings "in $old"

Write-Host "--- To $Version"
Set-Version $new
Assert-Version $Version
Start-App "as $Version"
Assert-Settings 'after the update'
Assert-Entries 'after the update'
Start-Process $installed -ArgumentList 'history'
Save-Look 'update-2-history' 5
Add-Capture 'update-3-new'
Stop-App
# Without the library of .NET nothing of the old version may be left beside it.
Get-ChildItem (Join-Path $app 'current') | ForEach-Object { Write-Host "  $($_.Name) $([math]::Round($_.Length / 1MB, 1)) MB" }

Write-Host "--- Back to $old"
# As `Updater::download` does it: a newer package that stays would be put in place at the next start.
Get-ChildItem (Join-Path $app 'packages') -Filter "*$Version*" | Remove-Item
Set-Version "$work\old-full.nupkg"
Assert-Version $old
Start-App "as $old again"
Assert-Settings 'after going back'
Start-Process $installed -ArgumentList 'history'
Save-Look 'update-4-history-back' 6
Add-Capture 'update-5-back'

Write-Host "--- To $Version again, with the small update"
# As the app does it: the package that is there and the small one make the new one.
$made = Join-Path $work 'made-full.nupkg'
Stop-App
$step = Start-Process (Join-Path $app 'Update.exe') -ArgumentList 'patch', '--old', "`"$work\old-full.nupkg`"", '--delta', "`"$small`"", '--output', "`"$made`"" -Wait -PassThru
if ($step.ExitCode -ne 0 -or -not (Test-Path $made)) { throw "The small update did not work: $($step.ExitCode)." }
Write-Host ('{0:0.0} MB instead of {1:0.0} MB' -f ((Get-Item $small).Length / 1MB), ((Get-Item $new).Length / 1MB))
Set-Version $made
Assert-Version $Version
Start-App "as $Version again"
Assert-Settings 'after the small update'

Write-Host '--- Removing the new version'
Assert-Entries 'the second time'
Stop-App
$captures = Get-Captures
$step = Start-Process (Join-Path $app 'Update.exe') -ArgumentList '--uninstall', '--silent' -Wait -PassThru
Start-Sleep 3
if (Test-Path $installed) { throw "OddSnap is still there. Update.exe ended with $($step.ExitCode)." }
if ((Get-ItemProperty $run).OddSnap) { throw 'It would still start with Windows.' }
if (Test-Path $menu) { throw 'It is still in the Start menu.' }
if ((Get-Captures) -ne $captures) { throw 'Captures are gone from the history.' }
Write-Host 'Everything worked.'
Get-ChildItem (Join-Path $data 'logs') -ErrorAction Ignore | Copy-Item -Destination $Pictures
