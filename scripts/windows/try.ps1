# Installs the packaged OddSnap, uses it and takes pictures of what it shows, then updates it. For CI, on a machine
# without anybody's files.
#
#   scripts/windows/try.ps1 -Setup <setup.exe> -Update <full.nupkg> -Pictures <folder>
param(
    [Parameter(Mandatory)] [string] $Setup,
    [Parameter(Mandatory)] [string] $Update,
    [Parameter(Mandatory)] [string] $Pictures
)

$ErrorActionPreference = 'Stop'
$data = Join-Path $env:APPDATA 'OddSnap'
$app = Join-Path $env:LOCALAPPDATA 'JasperDevs.OddSnap'
$program = Join-Path $app 'current\OddSnap.exe'
$saved = Join-Path ([Environment]::GetFolderPath('MyPictures')) 'OddSnap'
if ((Test-Path $data) -or (Test-Path $app)) { throw "OddSnap is already in use here: $data, $app" }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
New-Item -ItemType Directory -Force $Pictures, $data | Out-Null
'{"HasCompletedSetup":true,"WriteDiagnosticLogs":true}' | Set-Content (Join-Path $data 'settings.json')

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

function Get-Starts { @(Get-ChildItem (Join-Path $data 'logs') -Filter *.log -ErrorAction Ignore | Select-String 'perf.startup').Count }

function Stop-App {
    Get-Process OddSnap -ErrorAction Ignore | Stop-Process -Force
    while (Get-Process OddSnap -ErrorAction Ignore) { Start-Sleep -Milliseconds 100 }
}

# A .NET that the machine has for building must not be the one that is found: nobody has these.
Get-ChildItem Env:DOTNET_ROOT* | Remove-Item

function Write-State {
    Get-Process | Where-Object { $_.MainWindowTitle -or $_.Name -like 'OddSnap*' } | Format-Table Id, Name, MainWindowTitle, StartTime | Out-String | Write-Host
    Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Level = 1, 2; StartTime = (Get-Date).AddMinutes(-5) } -ErrorAction Ignore |
        Select-Object -First 5 | ForEach-Object { Write-Host $_.ProviderName; Write-Host $_.Message }
    Get-ChildItem (Join-Path $data 'logs') -ErrorAction Ignore | Get-Content -Tail 40 | Write-Host
}

# It is in the log once the shortcuts work, which with these settings happens without a question to anybody.
function Start-App([string] $when) {
    $before = Get-Starts
    Start-Process $program
    for ($i = 0; (Get-Starts) -le $before; $i++) {
        if ($i -ge 120) {
            Save-Look 'not-started' 0
            Write-State
            throw "OddSnap did not start $when."
        }
        Start-Sleep -Milliseconds 500
    }
    if (Test-Path (Join-Path $app 'current\OddSnap')) { throw "OddSnap takes itself for a portable copy $when." }
}

$run = Start-Process $Setup -ArgumentList '--silent' -Wait -PassThru
if ($run.ExitCode -ne 0 -or -not (Test-Path $program)) { throw "Setup ended with $($run.ExitCode)." }
Stop-App

foreach ($n in 1..5) {
    Start-App "the $n. time"
    if ($n -lt 5) { Stop-App }
}

Start-Process $program -ArgumentList 'settings'
Save-Look '1-settings' 6
Start-Process $program -ArgumentList 'fullscreen'
Save-Look '2-fullscreen' 4
Start-Process $program -ArgumentList 'capture'
Save-Look '3-area' 4
if (-not (Get-Process OddSnap -ErrorAction Ignore)) { throw 'OddSnap closed.' }
Stop-App

$run = Start-Process (Join-Path $app 'Update.exe') -ArgumentList '--silent', 'apply', '--norestart', '--package', "`"$(Resolve-Path $Update)`"" -Wait -PassThru
if ($run.ExitCode -ne 0) { throw "The update ended with $($run.ExitCode)." }
Start-App 'after an update'
Save-Look '4-updated' 3
Stop-App

Copy-Item (Join-Path $data 'logs') (Join-Path $Pictures 'logs') -Recurse
Get-ChildItem (Join-Path $data 'logs') | Get-Content | Select-String 'perf.startup|ERROR|WARN' | ForEach-Object { $_.Line }
$files = @(Get-ChildItem $saved -Filter *.png -Recurse -ErrorAction Ignore)
"Saved: $($files.FullName -join ', ')"
if ($files.Count -eq 0) { throw 'No picture was saved.' }
