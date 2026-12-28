# Takes the real 0.11.4 and this version through the same steps, with a picture of the screen after each: the capture
# screen, its bar and menus, the preview, the editor, a color, text, a recording and a long page. Only for GitHub's
# machines: it opens windows and uses the mouse and the keys.
#
#   scripts/steps.ps1 -New <-Portable.zip of scripts/pack.sh> -Pictures <folder> [-Dark]
param(
    [Parameter(Mandatory)] [string] $New,
    [Parameter(Mandatory)] [string] $Pictures,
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
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Steps -Name Native -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(nint how);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, nuint extra);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte code, uint flags, nuint extra);
'@
[Steps.Native]::SetProcessDpiAwarenessContext([IntPtr] -4) | Out-Null
$automation = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]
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
function Get-Parts {
    $mine = [System.Windows.Automation.PropertyCondition]::new($automation::ProcessIdProperty, $app.Id)
    foreach ($window in $automation::RootElement.FindAll($scope::Children, $mine)) {
        $window
        $window.FindAll($scope::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
    }
}
function Write-Parts([string] $where) {
    $names = @(Get-Parts | ForEach-Object { "$($_.Current.ControlType.ProgrammaticName -replace 'ControlType\.'): $($_.Current.Name)" })
    $names | Set-Content (Join-Path $Pictures "$where-$version.txt")
}
function Find-Part([string[]] $names) {
    foreach ($part in Get-Parts) {
        $name = $part.Current.Name
        if ($names | Where-Object { $name -eq $_ -or $name -like "$_ (*" -or $name -like "$_,*" }) {
            $place = $part.Current.BoundingRectangle
            if ($place.Width -gt 0) { return @([int] ($place.X + $place.Width / 2), [int] ($place.Y + $place.Height / 2)) }
        }
    }
    Write-Host "::warning::$version has no $($names -join ' or ')."
}
# One that fails must not hide the others.
function Step([string] $what, [scriptblock] $do) {
    try { & $do } catch { Write-Host "::warning::$version, ${what}: $_" }
    foreach ($n in 1..3) { Press 0x1B; Start-Sleep -Milliseconds 250 }
}

foreach ($version in 'old', 'new') {
    Expand-Archive "$work\$version.zip" "$work\$version"
    $program = (Get-ChildItem "$work\$version" -Filter OddSnap.exe -Recurse | Sort-Object Length -Descending | Select-Object -First 1).FullName
    if (Test-Path $folder) { Remove-Item $folder -Recurse -Force }
    New-Item -ItemType Directory -Force $folder | Out-Null
    # Alt+Shift+L is for a long page.
    @{ HasCompletedSetup = $true; MuteSounds = $true; WriteDiagnosticLogs = $true; DisableAnimations = $true; InterfaceLanguage = 'en'
        ScrollCaptureHotkeyModifiers = 5; ScrollCaptureHotkeyKey = 0x4C; AdjustRecordingArea = $true } | ConvertTo-Json | Set-Content "$folder\settings.json"
    Move-To 500 700
    $app = Start-Process $program -PassThru
    Start-Sleep 6

    Step 'the capture screen' {
        Start-Process $program -ArgumentList capture -Wait
        Move-To 400 420
        Save-Look '01-capture' 1.5
        Write-Parts '01-capture'
        $more = Find-Part 'More', 'More tools', 'More options'
        if ($more) { Click-At @more; Save-Look '02-more'; Write-Parts '02-more'; Press 0x1B }
        $color = Find-Part 'Color', 'Colors'
        if ($color) { Click-At @color; Save-Look '03-color'; Press 0x1B }
        $arrow = Find-Part 'Arrow'
        if ($arrow) { Move-To @arrow; Save-Look '04-tip' 1.5; Click-At @arrow; Save-Look '05-arrow'; Drag 250 500 600 600; Save-Look '06-drawn' }
        Click-At 500 560 -Right
        Save-Look '07-right-click'
    }
    Step 'a capture' {
        Start-Process $program -ArgumentList capture -Wait
        Start-Sleep 1
        Drag 200 250 640 560 -Hold
        Save-Look '08-selecting' 0.5
        [Steps.Native]::mouse_event(4, 0, 0, 0, 0)
        Save-Look '09-preview' 2
        Write-Parts '09-preview'
        $preview = Find-Part 'Edit', 'Edit capture', 'Open in editor'
        if ($preview) {
            Move-To @preview
            Save-Look '10-over-preview'
            Click-At @preview
            Save-Look '11-editor' 2.5
            Write-Parts '11-editor'
            $arrow = Find-Part 'Rectangle', 'Arrow'
            if ($arrow) { Click-At @arrow; Drag 400 330 620 430; Save-Look '12-editor-drawn' }
            Click-At 520 380 -Right
            Save-Look '13-editor-menu'
            Press 0x1B
            Press 0x1B
            Save-Look '14-editor-question'
            $discard = Find-Part 'Discard', "Don't save"
            if ($discard) { Click-At @discard }
        }
    }
    Step 'recent captures' { Start-Process $program -ArgumentList recent -Wait; Save-Look '15-recent' 2; Write-Parts '15-recent' }
    Step 'the quick toolbar' { Start-Process $program -ArgumentList toolbar -Wait; Save-Look '16-toolbar' 2; Write-Parts '16-toolbar' }
    Step 'a color' { Press 0x12, 0x10, 0x43; Start-Sleep 1; Move-To 330 300; Save-Look '17-picker'; Click-At 330 300; Save-Look '18-picked' 1.5 }
    Step 'text' { Press 0x12, 0x10, 0x54; Start-Sleep 1; Drag 60 100 700 400; Save-Look '19-text' 5; Write-Parts '19-text'; $done = Find-Part 'Close'; if ($done) { Click-At @done } }
    Step 'a recording' { Press 0x12, 0x10, 0x52; Start-Sleep 1.5; Drag 200 250 640 560; Save-Look '20-area-of-recording' 1.5; Write-Parts '20-area-of-recording' }
    Step 'a long page' { Press 0x12, 0x10, 0x4C; Start-Sleep 1.5; Drag 100 150 800 600; Save-Look '21-long-page' 2.5; Write-Parts '21-long-page' }
    Stop-All
    Get-ChildItem $folder -Filter *.log -Recurse | Get-Content | Select-String 'WARN|ERROR' | ForEach-Object { "$version $($_.Line)" }
    Remove-Item $folder -Recurse -Force
}
Stop-Process $behind
foreach ($old in Get-ChildItem $Pictures -Filter *-old.png) {
    $now = $old.FullName -replace '-old\.png$', '-new.png'
    if (Test-Path $now) {
        magick $old.FullName $now -bordercolor '#ff00ff' -border 2 +append ($old.FullName -replace '-old\.png$', '.png')
        Remove-Item $old.FullName, $now
    }
}
exit 0
