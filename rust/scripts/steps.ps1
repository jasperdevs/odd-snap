# Takes the real 0.11.4 and this version through the same steps, with a picture of the screen after each: the capture
# screen, its bar and menus, the preview, the editor, a color, text, a recording and a long page. Only for GitHub's
# machines: it opens windows and uses the mouse and the keys.
#
#   scripts/steps.ps1 -New <-Portable.zip of scripts/pack.sh> -Pictures <folder> -Names <names.exe> [-Dark]
param(
    [Parameter(Mandatory)] [string] $New,
    [Parameter(Mandatory)] [string] $Pictures,
    # examples/names.rs
    [Parameter(Mandatory)] [string] $Names,
    [switch] $Dark
)

$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This is only for a machine of GitHub. It opens windows.' }
$work = Join-Path $env:RUNNER_TEMP "steps$(if ($Dark) { '-dark' })"
New-Item -ItemType Directory -Force $work, $Pictures | Out-Null
$processor = if ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64') { 'arm64' } else { 'x64' }
Invoke-WebRequest "https://github.com/jasperdevs/odd-snap/releases/download/v0.11.4/App-OddSnap-Portable-$processor.zip" -OutFile "$work\old.zip"
Copy-Item $New "$work\new.zip"
Get-ChildItem Env:DOTNET_ROOT* | Remove-Item
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -Namespace Steps -Name Native -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(nint how);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern nint FindWindowW(nint kind, string title);
[DllImport("user32.dll")] static extern bool ShowWindow(nint window, int how);
public static bool ShowPage(bool shows) { return ShowWindow(FindWindowW(0, "A page to capture"), shows ? 3 : 6); }
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, nuint extra);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte code, uint flags, nuint extra);
delegate bool Each(nint window, nint extra);
[DllImport("user32.dll")] static extern bool EnumWindows(Each each, nint extra);
[DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(nint window, out uint process);
[DllImport("user32.dll")] static extern nint SendMessageTimeoutW(nint window, uint message, nint w, nint l, uint how, uint milliseconds, out nint answer);
public static bool Answers(uint process) {
    var answers = true;
    EnumWindows((window, _) => {
        GetWindowThreadProcessId(window, out var its);
        if (its == process && SendMessageTimeoutW(window, 0, 0, 0, 2, 3000, out nint said) == 0) answers = false;
        return answers;
    }, 0);
    return answers;
}
'@
[Steps.Native]::SetProcessDpiAwarenessContext([IntPtr] -4) | Out-Null
# So that windows do not cover each other.
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { Write-Host "The screen stays as it is: $_" }
Start-Sleep 2
$env:PATH += ";$env:ODDSNAP_FFMPEG"
# The capture screen stays out of pictures, but here it has to be in them. This runs inside of 0.11.4.
$hook = Join-Path $work 'hook.dll'
@'
using System;
using System.Runtime.InteropServices;
using System.Threading;
internal class StartupHook {
    delegate bool Each(IntPtr window, IntPtr extra);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr extra);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool GetWindowDisplayAffinity(IntPtr window, out uint how);
    [DllImport("user32.dll")] static extern bool SetWindowDisplayAffinity(IntPtr window, uint how);
    [DllImport("kernel32.dll")] static extern uint GetCurrentProcessId();
    static readonly Each show = Show;
    static bool Show(IntPtr window, IntPtr extra) {
        uint process, how;
        GetWindowThreadProcessId(window, out process);
        if (process == GetCurrentProcessId() && GetWindowDisplayAffinity(window, out how) && how != 0) SetWindowDisplayAffinity(window, 0);
        return true;
    }
    static void Work() { while (true) { EnumWindows(show, IntPtr.Zero); Thread.Sleep(100); } }
    public static void Initialize() {
        Thread thread = new Thread(Work);
        thread.IsBackground = true;
        thread.Start();
    }
}
'@ | Set-Content "$work\hook.cs"
# The compiler of Windows, because what this PowerShell makes needs a newer .NET than 0.11.4 runs on.
& "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:library "/out:$hook" "$work\hook.cs" | Write-Host
$env:ODDSNAP_IN_PICTURES = '1'
$folder = Join-Path $env:APPDATA 'OddSnap'
$light = if ($Dark) { 0 } else { 1 }
foreach ($which in 'AppsUseLightTheme', 'SystemUsesLightTheme') { Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize $which $light }

# The same page is behind both.
$page = Join-Path $work 'page.ps1'
@'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$form = [System.Windows.Forms.Form]@{ Text = 'A page to capture'; WindowState = 'Maximized'; BackColor = 'White' }
$list = [System.Windows.Forms.ListBox]@{ Dock = 'Fill'; Font = [System.Drawing.Font]::new('Segoe UI', 16); IntegralHeight = $false }
1..150 | ForEach-Object { $list.Items.Add("Line $_ of the page, with some words to read") | Out-Null }
$form.Controls.Add($list)
$form.ShowDialog()
'@ | Set-Content $page
Add-Type -AssemblyName System.Drawing
$picture = [System.Drawing.Bitmap]::new(1000, 600)
$graphics = [System.Drawing.Graphics]::FromImage($picture)
$graphics.Clear([System.Drawing.Color]::FromArgb(238, 243, 250))
foreach ($n in 0..14) { $graphics.DrawString("Row $n of a picture with words that can be blurred, blacked out or read", [System.Drawing.Font]::new('Segoe UI', 14), [System.Drawing.Brushes]::DimGray, 20, 10 + 39 * $n) }
$picture.Save("$work\picture.png")
$graphics.Dispose(); $picture.Dispose()
$behind = Start-Process pwsh -ArgumentList '-NoProfile', '-WindowStyle', 'Hidden', '-File', $page -PassThru
Start-Sleep 5

function Stop-All { Get-Process OddSnap -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 1 }
function Save-Look([string] $name, [double] $seconds = 1) {
    Start-Sleep -Milliseconds ($seconds * 1000)
    $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $picture = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
    $graphics = [System.Drawing.Graphics]::FromImage($picture)
    $graphics.CopyFromScreen($screen.Location, [System.Drawing.Point]::Empty, $screen.Size)
    $picture.Save((Join-Path $Pictures "$name-$version.png"))
    $graphics.Dispose(); $picture.Dispose()
    if (-not (Get-Process -Id $app.Id -ErrorAction Ignore)) { throw "$version ended before $name." }
}
function Move-To([int] $x, [int] $y) { [Steps.Native]::SetCursorPos($x, $y) | Out-Null; [Steps.Native]::mouse_event(1, 1, 0, 0, 0); Start-Sleep -Milliseconds 40 }
function Click-At([int] $x, [int] $y, [switch] $Right) {
    Move-To $x $y
    $down, $up = if ($Right) { 8, 16 } else { 2, 4 }
    [Steps.Native]::mouse_event($down, 0, 0, 0, 0); Start-Sleep -Milliseconds 60; [Steps.Native]::mouse_event($up, 0, 0, 0, 0)
}
function Drag([int] $x, [int] $y, [int] $right, [int] $bottom, [switch] $Hold) {
    Move-To $x $y
    [Steps.Native]::mouse_event(2, 0, 0, 0, 0)
    foreach ($n in 1..12) { Move-To ($x + ($right - $x) * $n / 12) ($y + ($bottom - $y) * $n / 12) }
    if (-not $Hold) { [Steps.Native]::mouse_event(4, 0, 0, 0, 0) }
}
function Press([byte[]] $keys) {
    foreach ($key in $keys) { [Steps.Native]::keybd_event($key, 0, 0, 0) }
    [array]::Reverse($keys)
    foreach ($key in $keys) { [Steps.Native]::keybd_event($key, 0, 2, 0) }
}
# What a screen reader finds in the windows of the app.
function Write-Parts([string] $where) { & $Names $app.Id | Set-Content (Join-Path $Pictures "$where-$version.txt") }
function Find-Part([string[]] $names) {
    foreach ($part in & $script:Names $app.Id) {
        $place, $kind, $name = $part -split "`t"
        if ($names | Where-Object { $name -eq $_ -or $name -like "$_ (*" -or $name -like "$_,*" }) {
            [int] $x, [int] $y, [int] $right, [int] $bottom = $place -split ' '
            if ($right -gt $x) { return @([int] (($x + $right) / 2), [int] (($y + $bottom) / 2)) }
        }
    }
    Write-Host "::warning::$version has no $($names -join ' or ')."
}
# One that fails must not hide the others.
function Step([string] $what, [scriptblock] $do) {
    try { & $do } catch { Write-Host "::warning::$version, ${what}: $_" }
    foreach ($n in 1..3) { Press 0x1B; Start-Sleep -Milliseconds 250 }
    if ($version -eq 'new' -and -not $script:hangs -and -not [Steps.Native]::Answers($app.Id)) {
        $script:hangs = $true
        Write-Host "::error::It hangs after $what."
        $debugger = Get-ChildItem "${env:ProgramFiles(x86)}/Windows Kits/10/Debuggers/x64/cdb.exe" -ErrorAction Ignore
        if ($debugger) { & $debugger -p $app.Id -y "$env:GITHUB_WORKSPACE/rust/target/released/x86_64-pc-windows-msvc/release" -c '~*kn 60; qd' | Select-Object -First 500 | Write-Host }
    }
}

foreach ($version in 'old', 'new') {
    Expand-Archive "$work\$version.zip" "$work\$version"
    $program = (Get-ChildItem "$work\$version" -Filter OddSnap.exe -Recurse | Sort-Object Length -Descending | Select-Object -First 1).FullName
    foreach ($about in Get-ChildItem "$work\$version" -Filter *.runtimeconfig.json -Recurse) {
        $all = Get-Content $about -Raw | ConvertFrom-Json -AsHashtable
        $all.runtimeOptions.configProperties ??= @{}
        $all.runtimeOptions.configProperties['System.StartupHookProvider.IsSupported'] = $true
        $all | ConvertTo-Json -Depth 20 | Set-Content $about
    }
    if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
    New-Item -ItemType Directory -Force $folder | Out-Null
    # Alt+Shift+L is for a long page.
    @{ HasCompletedSetup = $true; MuteSounds = $true; WriteDiagnosticLogs = $true; DisableAnimations = $true; InterfaceLanguage = 'en'; ShowNewsAfterUpdate = $false
        ScrollCaptureHotkeyModifiers = 5; ScrollCaptureHotkeyKey = 0x4C; AdjustRecordingArea = $true } | ConvertTo-Json | Set-Content "$folder\settings.json"
    Move-To 500 700
    $env:DOTNET_STARTUP_HOOKS = $hook
    $app = Start-Process $program -PassThru
    Start-Sleep 6
    if ($version -eq 'old' -and $app.HasExited) {
        Write-Host '::warning::0.11.4 does not start with the hook. Its capture screen stays out of the pictures.'
        $env:DOTNET_STARTUP_HOOKS = $null
        $app = Start-Process $program -PassThru
        Start-Sleep 6
    }

    Step 'the capture screen' {
        Start-Process $program -ArgumentList capture -Wait
        Move-To 400 420
        Save-Look '01-capture' 1.5
        Write-Parts '01-capture'
        $more = Find-Part 'More', 'More tools', 'More options'
        if ($more) { Click-At @more; Save-Look '02-more'; Write-Parts '02-more'; Click-At @more; Start-Sleep 1 }
        $color = Find-Part 'Color', 'Colors'
        if ($color) { Click-At @color; Save-Look '03-color'; Click-At @color; Start-Sleep 1 }
        $arrow = Find-Part 'Arrow'
        if ($arrow) { Move-To @arrow; Save-Look '04-tip' 1.5; Click-At @arrow; Save-Look '05-arrow'; Drag 250 500 600 600; Save-Look '06-drawn' }
        Click-At 500 560 -Right
        Save-Look '07-right-click'
    }
    Step 'a capture' {
        $began = Get-Date
        Start-Process $program -ArgumentList capture -Wait
        Start-Sleep 1
        Drag 200 250 640 560 -Hold
        Save-Look '08-selecting' 0.5
        [Steps.Native]::mouse_event(4, 0, 0, 0, 0)
        Save-Look '09-preview' 2
        Write-Parts '09-preview'
        Move-To 1700 900
        Save-Look '10-over-preview'
        # The newest picture, wherever it was saved.
        $saved = Get-ChildItem $HOME -Filter *.png -Recurse -ErrorAction Ignore | Where-Object LastWriteTime -gt $began | Where-Object FullName -notmatch 'AppData|thumb' | Sort-Object LastWriteTime | Select-Object -Last 1
        if (-not $saved) { throw 'no picture was saved' }
        if ($saved) {
            Start-Process $program -ArgumentList 'edit', "`"$($saved.FullName)`"" -Wait
            Save-Look '11-editor' 2.5
            Write-Parts '11-editor'
            $arrow = Find-Part 'Rectangle', 'Arrow'
            if ($arrow) { Click-At @arrow; Drag 800 440 1000 560; Save-Look '12-editor-drawn' }
            Click-At 900 500 -Right
            Save-Look '13-editor-menu'
            Press 0x1B
            # Alt+F4 asks what to do with the drawing.
            Press 0x12, 0x73
            Save-Look '14-editor-question' 1.5
            Write-Parts '14-editor-question'
            $discard = Find-Part 'Discard', "Don't save"
            if ($discard) { Click-At @discard }
        }
    }
    Step 'recent captures' { Start-Process $program -ArgumentList recent -Wait; Save-Look '15-recent' 2; Write-Parts '15-recent' }
    Step 'the quick toolbar' { Start-Process $program -ArgumentList toolbar -Wait; Save-Look '16-toolbar' 2; Write-Parts '16-toolbar' }
    Step 'a color' { Press 0x12, 0x10, 0x43; Start-Sleep 1; Move-To 330 300; Save-Look '17-picker'; Click-At 330 300; Save-Look '18-picked' 1.5 }
    Step 'text' { Press 0x12, 0x10, 0x54; Start-Sleep 1; Drag 60 100 700 400; Save-Look '19-text' 5; Write-Parts '19-text'; $done = Find-Part 'Close'; if ($done) { Click-At @done } }
    Step 'a recording' { Press 0x12, 0x10, 0x52; Start-Sleep 1.5; Drag 200 250 640 560; Save-Look '20-area-of-recording' 1.5; Write-Parts '20-area-of-recording'
        $start = Find-Part 'Start', 'Start recording', 'Record'
        if ($start) { Click-At @start } else { Press 0x0D }
        Save-Look '22-recording' 5
        Write-Parts '22-recording'
        Press 0x12, 0x10, 0x52
        Save-Look '23-recorded' 4
        $edit = Find-Part 'Edit', 'Edit recording', 'Open in editor'
        if ($edit) { Click-At @edit; Save-Look '24-recording-editor' 4; Write-Parts '24-recording-editor' }
    }
    Step 'a long page' { Press 0x12, 0x10, 0x4C; Start-Sleep 1.5; Drag 100 150 800 600; Save-Look '21-long-page' 2.5; Write-Parts '21-long-page'
        $done = Find-Part 'Done', 'Finish', 'Stop'
        if ($done) { Click-At @done } else { Press 0x0D }
        Save-Look '25-long-page-done' 3
        $pin = Find-Part 'Pin on top'
        if ($pin) { Click-At @pin; Save-Look '26-pinned' 1.5; Click-At 750 420 -Right; Save-Look '27-menu-of-pin' }
    }
    Step 'every tool of the editor' {
        Copy-Item "$work\picture.png" "$work\$version-picture.png"
        $before = (Get-FileHash "$work\$version-picture.png").Hash
        $began = Get-Date
        Start-Process $program -ArgumentList 'edit', "`"$work\$version-picture.png`"" -Wait
        Start-Sleep 2.5
        # Its title, so that the first key goes to it.
        Click-At 900 124; Start-Sleep -Milliseconds 500
        $at = 540
        # Rectangle, circle, line, arrow, curved arrow, draw.
        foreach ($tool in 'R', 'O', 'L', 'A', 'J', 'D') { Press ([byte][char] $tool); Start-Sleep -Milliseconds 150; Drag $at 300 ($at + 100) 370; $at += 145; Start-Sleep -Milliseconds 150 }
        $at = 540
        # Highlight, black out, blur, eraser, ruler.
        foreach ($tool in 'H', 'X', 'B', 'E', 'U') { Press ([byte][char] $tool); Start-Sleep -Milliseconds 150; Drag $at 430 ($at + 100) 490; $at += 145; Start-Sleep -Milliseconds 150 }
        Save-Look '30-tools'
        Press ([byte][char] 'N'); foreach ($x in 560, 620, 680) { Click-At $x 580; Start-Sleep -Milliseconds 700 }
        Press ([byte][char] 'G'); Click-At 800 580; Start-Sleep -Milliseconds 300
        Press ([byte][char] 'T'); Click-At 950 570; Start-Sleep -Milliseconds 400
        foreach ($key in 'HELLO'.ToCharArray()) { Press ([byte] $key); Start-Sleep -Milliseconds 40 }
        Save-Look '31-typing'
        Press 0x1B
        Press ([byte][char] 'V')
        Click-At 1350 700
        Save-Look '32-steps-and-text'
        foreach ($n in 1..3) { Press 0x11, 0x5A; Start-Sleep -Milliseconds 100 }
        Save-Look '33-undone'
        foreach ($n in 1..3) { Press 0x11, 0x59; Start-Sleep -Milliseconds 100 }
        # The rectangle: 20 to the right with the keys, then a copy, which is turned around.
        Click-At 540 335; Start-Sleep -Milliseconds 300
        foreach ($n in 1..2) { Press 0x10, 0x27; Start-Sleep -Milliseconds 100 }
        Press 0x11, 0x44
        Save-Look '34-moved-and-copied'
        Press 0x2E
        Press ([byte][char] 'M'); Save-Look '35-emoji' 1.5; Write-Parts '35-emoji'; Press 0x1B
        Press ([byte][char] 'S'); Drag 900 640 1200 740; Save-Look '36-spotlight'
        Press 0x11, 0x5A
        foreach ($what in @('37-turn', 'Rotate or flip'), @('38-size', 'Resize'), @('39-add', 'Add a picture')) {
            $button = Find-Part $what[1]
            if ($button) { Click-At @button; Save-Look $what[0] 1.5; Write-Parts $what[0]; Press 0x1B; Start-Sleep -Milliseconds 400 }
        }
        Press 0x11, 0x42; Save-Look '40-background' 2; Write-Parts '40-background'; Press 0x1B; Start-Sleep -Milliseconds 500
        Click-At 900 124; Start-Sleep -Milliseconds 500
        Press ([byte][char] 'C'); Start-Sleep -Milliseconds 300; Drag 560 280 1300 700 -Hold; Save-Look '41-crop'
        [Steps.Native]::mouse_event(4, 0, 0, 0, 0); Start-Sleep -Milliseconds 300; Press 0x0D; Save-Look '42-cropped'
        foreach ($n in 1..3) { Press 0x11, 0xBB; Start-Sleep -Milliseconds 100 }
        Save-Look '43-larger'
        Press 0x11, 0x30
        # Now with an answer: the background goes around the picture.
        Press 0x11, 0x42; Start-Sleep 2
        $apply = Find-Part 'Apply'
        if ($apply) { Click-At @apply } else { Press 0x0D }
        Start-Sleep 1; Click-At 900 124; Save-Look '44-with-background'
        Press 0x11, 0x53
        Save-Look '45-saved' 3
        $made = Get-ChildItem $HOME -Filter *.png -Recurse -ErrorAction Ignore | Where-Object LastWriteTime -gt $began | Where-Object FullName -notmatch 'AppData|thumb' | Sort-Object LastWriteTime | Select-Object -Last 1
        Write-Host "$version saved the edited picture as a new file: $([bool] $made). The picture itself is the same: $($before -eq (Get-FileHash "$work\$version-picture.png").Hash)."
        if (-not $made -and $before -ne (Get-FileHash "$work\$version-picture.png").Hash) { $made = Get-Item "$work\$version-picture.png" }
        if ($made) {
            Copy-Item $made.FullName (Join-Path $Pictures "46-file-$version.png")
            Start-Process $program -ArgumentList 'edit', "`"$($made.FullName)`"" -Wait
            Start-Sleep 2.5
            # It opens behind the page, because the page was used last.
            [Steps.Native]::ShowPage($false) | Out-Null; Start-Sleep 1
            # The drawings are still there: this takes the text away.
            Click-At 900 124; Press ([byte][char] 'V'); Click-At 950 570; Start-Sleep -Milliseconds 300; Save-Look '47-opened-again'
            Press 0x2E; Save-Look '48-one-less'
            [Steps.Native]::ShowPage($true) | Out-Null
        }
    }
    Stop-All
    Get-ChildItem $folder -Filter *.log -Recurse | Get-Content | Select-String 'WARN|ERROR|perf' | ForEach-Object { "$version $($_.Line)" }
    Remove-Item $folder -Recurse -Force
}
Stop-Process $behind
# Next to each other. The old one is on the left.
Add-Type -AssemblyName System.Drawing
function Join-Pictures([string] $left, [string] $right, [string] $to) {
    $both = [System.Drawing.Image]::FromFile($left), [System.Drawing.Image]::FromFile($right)
    $all = [System.Drawing.Bitmap]::new($both[0].Width + $both[1].Width + 6, [Math]::Max($both[0].Height, $both[1].Height))
    $graphics = [System.Drawing.Graphics]::FromImage($all)
    $graphics.Clear([System.Drawing.Color]::Magenta)
    $graphics.DrawImage($both[0], 0, 0, $both[0].Width, $both[0].Height)
    $graphics.DrawImage($both[1], $both[0].Width + 6, 0, $both[1].Width, $both[1].Height)
    $graphics.Dispose(); $both.Dispose()
    $all.Save($to); $all.Dispose()
}
foreach ($old in Get-ChildItem $Pictures -Filter *-old.png) {
    $now = $old.FullName -replace '-old\.png$', '-new.png'
    if (Test-Path $now) {
        Join-Pictures $old.FullName $now ($old.FullName -replace '-old\.png$', '.png')
        Remove-Item $old.FullName, $now
    }
}
exit 0
