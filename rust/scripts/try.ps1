# Starts the real program as somebody new would, uses it and takes pictures of what it shows. Only for GitHub's machines,
# on Windows, Linux and macOS: it opens windows and makes sounds.
#
#   scripts/try.ps1 -Program <file> -Pictures <folder>
param(
    [Parameter(Mandatory)] [string] $Program,
    [Parameter(Mandatory)] [string] $Pictures
)

$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This is only for a machine of GitHub. It opens windows.' }
$Program = Resolve-Path $Program
New-Item -ItemType Directory -Force $Pictures | Out-Null
$Pictures = Resolve-Path $Pictures
$roaming = if ($IsWindows) { $env:APPDATA } elseif ($IsMacOS) { "$HOME/Library/Application Support" } elseif ($env:XDG_CONFIG_HOME) { $env:XDG_CONFIG_HOME } else { "$HOME/.config" }
# The name of the test version, see `program.rs`.
$data = Join-Path $roaming 'OddSnap Rust test'
if (Test-Path $data) { throw "It is already in use here: $data" }

if ($IsWindows) { Add-Type -AssemblyName System.Windows.Forms, System.Drawing }

function Save-Look([string] $name, [double] $seconds) {
    Start-Sleep -Milliseconds ($seconds * 1000)
    $file = Join-Path $Pictures "$name.png"
    if ($IsMacOS) { screencapture -x $file; return }
    if ($IsLinux) { import -window root $file; return }
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
    $graphics = [System.Drawing.Graphics]::FromImage($picture)
    $graphics.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
    $picture.Save($file)
    $graphics.Dispose()
    $picture.Dispose()
}

$script:count = 0
function Start-App([string[]] $arguments) {
    $script:count++
    $output = Join-Path $Pictures "output-$script:count"
    $options = @{ FilePath = $Program; PassThru = $true; RedirectStandardError = "$output.txt" }
    if ($arguments) { $options.ArgumentList = $arguments }
    Start-Process @options
}

# Where a program hangs that does not answer Windows any more.
function Show-Hang($app) {
    $debugger = Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/Debuggers/x64/cdb.exe" -ErrorAction Ignore
    if (-not $debugger) { Write-Host 'There is no debugger.'; return }
    & $debugger -p $app.Id -y (Split-Path $Program) -c '~*kn 60; qd' | Select-Object -First 400 | Write-Host
}

function Assert-Runs($app, [string] $when) {
    if (-not $app.HasExited) {
        $app.Refresh()
        if (-not $IsWindows -or $app.Responding) { return }
        Show-Hang $app
        throw "It hangs $when."
    }
    Save-Look 'closed' 0
    Get-ChildItem $Pictures -Filter output-*.txt | Get-Content | Write-Host
    Get-ChildItem (Join-Path $data 'logs') -ErrorAction Ignore | Get-Content -Tail 60 | Write-Host
    throw "It closed $when, with $($app.ExitCode)."
}

# What a window could not do is only written down, because the app goes on.
function Assert-Quiet {
    $said = Get-ChildItem $Pictures -Filter output-*.txt | Get-Content | Select-String 'nothing has the keyboard|settings window: '
    if ($said) { $said | Write-Host; throw 'A window could not do something.' }
}

function Stop-App($app) {
    if (-not $app.HasExited) { $app.Kill(); $app.WaitForExit() }
    Start-Sleep 1
}

$app = Start-App
Save-Look '1-first-start' 8
Assert-Runs $app 'at the first start'
if ($IsWindows) {
    # The button that goes on has the keyboard.
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.SendKeys]::SendWait('{ENTER}')
    Save-Look '1-next-page' 2
    Assert-Runs $app 'on the second page'
}
Stop-App $app

# The first start saved the shortcut of the test version, which stays.
$file = Join-Path $data 'settings.json'
$settings = if (Test-Path $file) { Get-Content $file -Raw | ConvertFrom-Json -AsHashtable } else { @{} }
$settings.HasCompletedSetup = $true
$settings.WriteDiagnosticLogs = $true
# Ctrl+Alt+Shift+R records at once what is dragged, and again ends it.
$settings.GifHotkeyModifiers = 7
$settings.GifHotkeyKey = 82
$settings.AdjustRecordingArea = $false
$settings.RecordingCountdownSeconds = 0
if ($IsLinux) { Copy-Item "$env:ODDSNAP_FFMPEG/ffmpeg*" $data }
New-Item -ItemType Directory -Force $data | Out-Null
$settings | ConvertTo-Json -Depth 20 | Set-Content $file
$app = Start-App
Save-Look '2-started' 5
Assert-Runs $app 'with settings'

# Without its icon nobody finds the menu.
function Test-Icon($app) {
    if ($IsLinux) { return [bool] (dbus-send --session --print-reply --dest=org.freedesktop.DBus / org.freedesktop.DBus.ListNames | Select-String "StatusNotifierItem-$($app.Id)-") }
    if ($IsMacOS) {
        $all = osascript -l JavaScript -e "ObjC.import('CoreGraphics'); ObjC.deepUnwrap(ObjC.castRefToObject(`$.CGWindowListCopyWindowInfo(1, 0))).filter(w => w.kCGWindowLayer == 25).map(w => w.kCGWindowOwnerPID).join(' ')"
        Write-Host "In the menu bar: $all. OddSnap is $($app.Id)."
        return $all -split ' ' -contains "$($app.Id)"
    }
    Add-Type -Namespace Try -Name Icon -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct Which { public int Size; public IntPtr Window; public int Id; public Guid Guid; }
[DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string kind, string title);
[DllImport("shell32.dll")] static extern int Shell_NotifyIconGetRect(ref Which which, int[] place);
public static int Find() {
    var which = new Which { Size = Marshal.SizeOf<Which>(), Window = FindWindowW("OddSnapRustTray", null), Id = 1 };
    return Shell_NotifyIconGetRect(ref which, new int[4]);
}
'@
    # 1 is behind the arrow.
    return [Try.Icon]::Find() -in 0, 1
}
if (-not (Test-Icon $app)) { throw 'The icon is not there.' }
'The icon is there.'
if ($IsWindows) {
    # What Windows sends for a click with the right button.
    Add-Type -Namespace Try -Name Menu -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowW(string kind, string title);
[DllImport("user32.dll")] static extern bool PostMessageW(IntPtr window, uint message, IntPtr w, IntPtr l);
[DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
public static void Click() { PostMessageW(FindWindowW("OddSnapRustTray", null), 0x8001, (IntPtr) 1, (IntPtr) 0x205); }
public static void Close() { PostMessageW(FindWindowW("OddSnapRustTray", null), 0x100, (IntPtr) 0x1B, IntPtr.Zero); }
public static bool IsOpen() { return IsWindowVisible(FindWindowW("#32768", null)); }
'@
    [Try.Menu]::Click()
    Save-Look '2-menu-of-the-icon' 1.5
    if (-not [Try.Menu]::IsOpen()) { throw 'A right click on the icon opens no menu.' }
    [Try.Menu]::Close()
    Start-Sleep 1
    if ([Try.Menu]::IsOpen()) { throw 'The menu of the icon does not close.' }
    'The menu of the icon opens.'
}

# Each of these goes to the one that runs.
$steps = @(@('settings', 4), @('fullscreen', 1.5), @('history', 3), @('capture', 3))
$number = 3
foreach ($step in $steps) {
    $other = Start-App $step[0]
    Save-Look "$number-$($step[0])" $step[1]
    if (-not $other.WaitForExit(10000)) { throw "A second one with '$($step[0])' did not end." }
    Assert-Runs $app "after '$($step[0])'"
    $number++
}

if ($IsLinux) {
    xdotool mousemove 500 300 mousedown 1 mousemove 600 380 mousemove 900 600
    Save-Look '7-selecting' 1
    xdotool mouseup 1
    Save-Look '8-captured' 2
    Assert-Runs $app 'after a capture'
    # Once more with the shortcut of the test version.
    $before = @(Get-ChildItem $data -Filter *.png -Recurse).Count
    xdotool key ctrl+alt+shift+s
    Start-Sleep 2
    xdotool mousemove 300 200 mousedown 1 mousemove 400 300 mousemove 700 500
    Save-Look '9-by-shortcut' 1
    xdotool mouseup 1
    Start-Sleep 3
    if (@(Get-ChildItem $data -Filter *.png -Recurse).Count -le $before) {
        Get-ChildItem (Join-Path $data 'logs') -ErrorAction Ignore | Get-Content -Tail 60 | Write-Host
        throw 'The shortcut took no picture.'
    }
}
if ($IsWindows) {
    Add-Type -Namespace Try -Name Mouse -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, nuint extra);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte code, uint flags, nuint extra);
'@
    [Try.Mouse]::SetCursorPos(300, 250) | Out-Null
    [Try.Mouse]::mouse_event(2, 0, 0, 0, 0)
    foreach ($step in 1..10) { [Try.Mouse]::mouse_event(1, 30, 20, 0, 0); Start-Sleep -Milliseconds 30 }
    Save-Look '7-selecting' 0.5
    [Try.Mouse]::mouse_event(4, 0, 0, 0, 0)
    Save-Look '8-captured' 2
    Assert-Runs $app 'after a capture'
}

function Send-RecordShortcut {
    if ($IsLinux) { xdotool key ctrl+alt+shift+r; return }
    $keys = 0x11, 0x12, 0x10, 0x52
    foreach ($key in $keys) { [Try.Mouse]::keybd_event($key, 0, 0, 0) }
    [array]::Reverse($keys)
    foreach ($key in $keys) { [Try.Mouse]::keybd_event($key, 0, 2, 0) }
}

# From the shortcut to the film in the editor. A Mac asks its user first.
if (-not $IsMacOS) {
    # The preview of the capture before goes away.
    Start-Sleep 6
    Send-RecordShortcut
    Start-Sleep 2
    if ($IsLinux) {
        xdotool mousemove 200 150 mousedown 1 mousemove 300 200 mousemove 600 450
        Save-Look '10-area-to-record' 0.5
        xdotool mouseup 1
    } else {
        [Try.Mouse]::SetCursorPos(200, 150) | Out-Null
        [Try.Mouse]::mouse_event(2, 0, 0, 0, 0)
        foreach ($step in 1..10) { [Try.Mouse]::SetCursorPos(200 + 40 * $step, 150 + 30 * $step) | Out-Null; Start-Sleep -Milliseconds 30 }
        Save-Look '10-area-to-record' 0.5
        [Try.Mouse]::mouse_event(4, 0, 0, 0, 0)
    }
    Save-Look '11-recording' 3
    Assert-Runs $app 'while it records'
    Send-RecordShortcut
    $film = $null
    for ($i = 0; $i -lt 60 -and -not $film; $i++) {
        Start-Sleep -Milliseconds 500
        if (Get-ChildItem (Join-Path $data 'logs') -Filter *.log | Select-String 'perf.recording.stop') { $film = Get-ChildItem $data -Filter *.mp4 -Recurse | Select-Object -First 1 }
    }
    Save-Look '12-recording-editor' 4
    Assert-Runs $app 'after a recording'
    if (-not $film) {
        Get-ChildItem (Join-Path $data 'logs') | Get-Content -Tail 60 | Write-Host
        throw 'There is no recording.'
    }
    $ffmpeg = if ($IsLinux) { "$data/ffmpeg" } else { 
        $winget = Get-ChildItem "$env:LOCALAPPDATA/Microsoft/WinGet/Packages" -Filter ffmpeg.exe -Recurse -ErrorAction Ignore | Select-Object -First 1
        if ($winget) { $winget.FullName } else { 'ffmpeg' }
    }
    $about = (& $ffmpeg -hide_banner -i $film.FullName 2>&1 | Out-String)
    $global:LASTEXITCODE = 0
    $seconds = if ($about -match 'Duration: 00:00:(\d+\.\d+)') { [double] $Matches[1] } else { 0 }
    if ($seconds -lt 2 -or $about -notmatch 'Video: h264.* 400x300') { throw "The recording is not right: $about" }
    Write-Host "A recording of $seconds s, $($film.Length) bytes."
}

if ($IsWindows) {
    # As with Quit in the menu. The settings were open, and their controls have to let it end well.
    Add-Type -Namespace Try -Name Loop -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool PostThreadMessageW(uint thread, uint message, nuint w, nint l);
'@
    $first = $app.Threads | Sort-Object StartTime | Select-Object -First 1
    [Try.Loop]::PostThreadMessageW($first.Id, 0x12, 0, 0) | Out-Null
    $hasEnded = $app.WaitForExit(15000)
    if (-not $hasEnded) { throw 'It does not end.' }
    if ($app.ExitCode) { throw "It ended with $($app.ExitCode)." }
}
Stop-App $app

$logs = Join-Path $data 'logs'
if (Test-Path $logs) {
    Copy-Item $logs (Join-Path $Pictures 'logs') -Recurse
    Get-ChildItem $logs | Get-Content | Select-String 'perf\.|ERROR|WARN' | ForEach-Object { $_.Line }
}
$saved = @(Get-ChildItem $data -Filter *.png -Recurse -ErrorAction Ignore)
"Saved: $($saved.FullName -join ', ')"
if ($IsWindows) { Assert-Quiet }
# A Mac asks its user first, and on GitHub's machines nobody answers.
if ($saved.Count -eq 0) {
    if ($IsMacOS) { Write-Host '::warning::No picture was saved.' } else { throw 'No picture was saved.' }
}
