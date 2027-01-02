# Compares the speed, memory and size of the real 0.11.4 with this version, one after the other on the same machine. Only
# for GitHub's machines: it opens windows.
#
#   scripts/measure.ps1 -New <-Portable.zip of scripts/pack.sh> -Result <file.md>
param(
    [Parameter(Mandatory)] [string] $New,
    [Parameter(Mandatory)] [string] $Result
)

$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This is only for a machine of GitHub. It opens windows.' }
$work = Join-Path $env:RUNNER_TEMP 'measure'
New-Item -ItemType Directory -Force $work, (Split-Path $Result) | Out-Null
Invoke-WebRequest 'https://github.com/jasperdevs/odd-snap/releases/download/v0.11.4/App-OddSnap-Portable-x64.zip' -OutFile "$work\old.zip"
Copy-Item $New "$work\new.zip"
Add-Type -AssemblyName System.Windows.Forms
Get-ChildItem Env:DOTNET_ROOT* | Remove-Item

# The logs of the two do not mean the same: 0.11.4 stops its clock before the window is shown. So this looks at the window.
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;

public static class Watch
{
    [StructLayout(LayoutKind.Sequential)] struct Area { public int Left, Top, Right, Bottom; }
    delegate bool Each(IntPtr window, IntPtr unused);
    [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr unused);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Area area);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr window, IntPtr to, uint how);
    [DllImport("gdi32.dll")] static extern IntPtr CreateCompatibleDC(IntPtr like);
    [DllImport("gdi32.dll")] static extern IntPtr CreateDIBSection(IntPtr like, int[] about, uint how, out IntPtr pixels, IntPtr file, uint start);
    [DllImport("gdi32.dll")] static extern IntPtr SelectObject(IntPtr to, IntPtr it);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr it);
    [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr it);

    static IntPtr Find(int process)
    {
        IntPtr found = IntPtr.Zero;
        EnumWindows((window, _) =>
        {
            GetWindowThreadProcessId(window, out uint owner);
            if (owner == process && IsWindowVisible(window) && GetWindowRect(window, out Area a) && a.Right - a.Left > 500 && a.Bottom - a.Top > 350)
                found = window;
            return found == IntPtr.Zero;
        }, IntPtr.Zero);
        return found;
    }

    static bool HasMany(int[] pixels, int wide, int high, double left, double top, double right, double bottom)
    {
        var colors = new HashSet<int>();
        for (int y = (int)(top * high); y < bottom * high; y++)
            for (int x = (int)(left * wide); x < right * wide; x++)
                if (colors.Add(pixels[y * wide + x]) && colors.Count > 12)
                    return true;
        return false;
    }

    /// The names of the pages and what is on the page can both be read.
    static bool IsDrawn(IntPtr window)
    {
        if (!GetWindowRect(window, out Area a)) return false;
        int wide = a.Right - a.Left, high = a.Bottom - a.Top;
        var pixels = new int[wide * high];
        IntPtr to = CreateCompatibleDC(IntPtr.Zero);
        // 40 bytes about the picture: from the top down, with 32 bits for each pixel.
        IntPtr picture = CreateDIBSection(to, new[] { 40, wide, -high, 1 | 32 << 16, 0, 0, 0, 0, 0, 0 }, 0, out IntPtr at, IntPtr.Zero, 0);
        IntPtr before = SelectObject(to, picture);
        PrintWindow(window, to, 2);
        Marshal.Copy(at, pixels, 0, pixels.Length);
        SelectObject(to, before);
        DeleteObject(picture);
        DeleteDC(to);
        return HasMany(pixels, wide, high, 0.03, 0.3, 0.2, 0.6) && HasMany(pixels, wide, high, 0.35, 0.2, 0.7, 0.6);
    }

    /// Until the command ended, and until its window is drawn, in milliseconds.
    public static double[] Open(string program, int process)
    {
        var watch = Stopwatch.StartNew();
        using var command = Process.Start(new ProcessStartInfo(program, "settings") { UseShellExecute = false });
        double shown = double.NaN;
        while (watch.Elapsed.TotalSeconds < 15)
        {
            IntPtr window = Find(process);
            if (window != IntPtr.Zero && IsDrawn(window)) { shown = watch.Elapsed.TotalMilliseconds; break; }
            Thread.Sleep(1);
        }
        command.WaitForExit();
        return new[] { (command.ExitTime - command.StartTime).TotalMilliseconds, shown };
    }
}
'@

function Get-Middle([double[]] $all) { if ($all) { ($all | Sort-Object)[[int][math]::Floor($all.Count / 2)] } else { [double]::NaN } }
function Stop-All { Get-Process OddSnap -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 1 }

function Measure-One([string] $name) {
    $folder = Join-Path $work $name
    Expand-Archive "$work\$name.zip" $folder
    $program = (Get-ChildItem $folder -Filter OddSnap.exe -Recurse | Sort-Object Length -Descending | Select-Object -First 1).FullName
    $places = $folder, (Join-Path $env:APPDATA 'OddSnap')
    # The first start says where the settings are.
    $app = Start-Process $program -PassThru
    Start-Sleep 10
    Stop-All
    $settings = Get-ChildItem $places -Filter settings.json -Recurse -ErrorAction Ignore | Select-Object -First 1
    $file = if ($settings) { $settings.FullName } else { Join-Path $env:APPDATA 'OddSnap\settings.json' }
    New-Item -ItemType Directory -Force (Split-Path $file) | Out-Null
    '{"HasCompletedSetup":true,"WriteDiagnosticLogs":true,"MuteSounds":true}' | Set-Content $file
    function Read-Log([string] $what) {
        $lines = Get-ChildItem $places -Filter *.log -Recurse -ErrorAction Ignore | Get-Content | Select-String ([regex]::Escape($what))
        @($lines | ForEach-Object { if ($_.Line -match '(\d+(?:\.\d+)?) ?ms') { [double] $Matches[1] } })
    }

    foreach ($n in 1..6) {
        $app = Start-Process $program -PassThru
        Start-Sleep 5
        if ($n -lt 6) { Stop-All }
    }
    # It gives memory back when nothing happened for a while.
    Start-Sleep 25
    $app = Get-Process OddSnap | Sort-Object WorkingSet64 -Descending | Select-Object -First 1
    $idle = ($app.PrivateMemorySize64 / 1MB), ($app.WorkingSet64 / 1MB)
    $before = $app.TotalProcessorTime
    Start-Sleep 20
    $app.Refresh()
    $used = ($app.TotalProcessorTime - $before).TotalMilliseconds / 20
    foreach ($n in 1..12) {
        Start-Process $program -ArgumentList capture -Wait
        Start-Sleep -Milliseconds 1500
        [System.Windows.Forms.SendKeys]::SendWait('{ESC}')
        Start-Sleep -Milliseconds 700
    }
    $app.Refresh()
    $rightAfter = $app.PrivateMemorySize64 / 1MB
    Start-Sleep 30
    $app.Refresh()
    $captured = $app.PrivateMemorySize64 / 1MB
    $first = [Watch]::Open($program, $app.Id)[1]
    Start-Sleep 30
    $app.Refresh()
    $later = $app.PrivateMemorySize64 / 1MB
    # What the command itself takes, with the window there already.
    $alone = Get-Middle (1..5 | ForEach-Object { [Watch]::Open($program, $app.Id)[0] })
    # The first one also loads what they are made of.
    $kept = [System.Collections.Generic.List[double]]::new()
    $again = foreach ($n in 1..7) {
        $app.CloseMainWindow() | Out-Null
        Start-Sleep 2
        $app.Refresh()
        $kept.Add([math]::Round($app.PrivateMemorySize64 / 1MB, 1))
        [Watch]::Open($program, $app.Id)[1]
        Start-Sleep 3
        $app.Refresh()
    }
    Write-Host "$name settings: first $first, again $again, the command alone $alone. MB after each closing: $kept"
    $app.CloseMainWindow() | Out-Null
    Start-Sleep 40
    $app.Refresh()
    $closed = $app.PrivateMemorySize64 / 1MB
    $lines = Get-ChildItem $places -Filter *.log -Recurse -ErrorAction Ignore | Get-Content
    $lines | Set-Content (Join-Path (Split-Path $Result) "log-$name.txt")
    $found = [ordered]@{
        'Start until the shortcuts work, ms' = Get-Middle (Read-Log 'perf.startup')
        'Shortcut until the bar is there, ms' = Get-Middle (Read-Log 'perf.capture.overlay-shown')
        'Settings for the first time, ms' = $first - $alone
        'Settings, ms' = (Get-Middle $again) - $alone
        'Memory of its own when idle, MB' = $idle[0]
        'In use when idle, MB' = $idle[1]
        'Memory of its own right after 12 captures, MB' = $rightAfter
        'And 30 s later, MB' = $captured
        'With the settings open, MB' = $later
        'And 40 s after closing them, MB' = $closed
        'Processor when idle, ms per second' = $used
        'Download, MB' = (Get-Item "$work\$name.zip").Length / 1MB
        'Installed, MB' = (Get-ChildItem (Split-Path $program) -Recurse -File | Where-Object FullName -notmatch '\\logs\\' | Measure-Object Length -Sum).Sum / 1MB
    }
    Stop-All
    Get-ChildItem (Join-Path $env:APPDATA 'OddSnap') -ErrorAction Ignore | Remove-Item -Recurse -Force
    $found
}

$old = Measure-One 'old'
$now = Measure-One 'new'
$table = @('| | 0.11.4 | Rust |', '|---|---|---|') + ($old.Keys | ForEach-Object { '| {0} | {1:0.0} | {2:0.0} |' -f $_, $old[$_], $now[$_] })
$table | Set-Content $Result
$table | Write-Host
if ($env:GITHUB_STEP_SUMMARY) { $table | Add-Content $env:GITHUB_STEP_SUMMARY }
