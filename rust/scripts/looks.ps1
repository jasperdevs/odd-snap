# Takes the same pictures of the real 0.11.4 and of this version: every page of the settings, light and dark, small and
# large, and from right to left. Only for GitHub's machines: it opens windows.
#
#   scripts/looks.ps1 -New <-Portable.zip of scripts/pack.sh> -Pictures <folder>
param(
    [Parameter(Mandatory)] [string] $New,
    [Parameter(Mandatory)] [string] $Pictures
)

$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This is only for a machine of GitHub. It opens windows.' }
$work = Join-Path $env:RUNNER_TEMP 'looks'
New-Item -ItemType Directory -Force $work, $Pictures | Out-Null
$processor = if ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64') { 'arm64' } else { 'x64' }
Invoke-WebRequest "https://github.com/jasperdevs/odd-snap/releases/download/v0.11.4/App-OddSnap-Portable-$processor.zip" -OutFile "$work\old.zip"
Copy-Item $New "$work\new.zip"
Get-ChildItem Env:DOTNET_ROOT* | Remove-Item
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Looks -Name Native -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(nint how);
[DllImport("user32.dll")] public static extern bool PrintWindow(nint window, nint to, uint how);
[DllImport("user32.dll")] public static extern bool GetWindowRect(nint window, int[] area);
'@
[Looks.Native]::SetProcessDpiAwarenessContext([IntPtr] -4) | Out-Null
# Otherwise the menu of the settings does not fit when everything is larger.
try { Set-DisplayResolution -Width 1920 -Height 1080 -Force } catch { Write-Host "The screen stays as it is: $_" }
Start-Sleep 2
$automation = [System.Windows.Automation.AutomationElement]
$scope = [System.Windows.Automation.TreeScope]

function Stop-All { Get-Process OddSnap -ErrorAction Ignore | Stop-Process -Force; Start-Sleep 1 }

function Save-Window([IntPtr] $window, [string] $file) {
    $area = [int[]]::new(4)
    [Looks.Native]::GetWindowRect($window, $area) | Out-Null
    $picture = [System.Drawing.Bitmap]::new($area[2] - $area[0], $area[3] - $area[1])
    $graphics = [System.Drawing.Graphics]::FromImage($picture)
    $to = $graphics.GetHdc()
    [Looks.Native]::PrintWindow($window, $to, 2) | Out-Null
    $graphics.ReleaseHdc($to)
    $graphics.Dispose()
    $picture.Save($file)
    $picture.Dispose()
}

# The list of pages is the one with the most lines that can be chosen, at the start of the window. There are ten.
function Get-Pages($window) {
    $kind = [System.Windows.Automation.PropertyCondition]::new($automation::IsSelectionItemPatternAvailableProperty, $true)
    $all = @($window.FindAll($scope::Descendants, $kind))
    $all | Group-Object { ($_.GetRuntimeId() | Select-Object -SkipLast 1) -join '.' } | Sort-Object Count -Descending | Select-Object -First 1 | ForEach-Object Group | Select-Object -First 10
}

$looks = @(
    @{ Name = 'light'; Light = 1; Scale = 1.0; Language = 'en' }
    @{ Name = 'dark'; Light = 0; Scale = 1.0; Language = 'en' }
    @{ Name = '120'; Light = 0; Scale = 1.2; Language = 'en' }
    @{ Name = '140'; Light = 1; Scale = 1.4; Language = 'en' }
    @{ Name = 'arabic'; Light = 0; Scale = 1.2; Language = 'ar' }
)
$folder = Join-Path $env:APPDATA 'OddSnap'
$counts = @{}
foreach ($version in 'old', 'new') {
    Expand-Archive "$work\$version.zip" "$work\$version"
    $program = (Get-ChildItem "$work\$version" -Filter OddSnap.exe -Recurse | Sort-Object Length -Descending | Select-Object -First 1).FullName
    foreach ($look in $looks) {
        Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize AppsUseLightTheme $look.Light
        Set-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize SystemUsesLightTheme $look.Light
        New-Item -ItemType Directory -Force $folder | Out-Null
        @{ HasCompletedSetup = $true; MuteSounds = $true; WriteDiagnosticLogs = $true; UiScale = $look.Scale; InterfaceLanguage = $look.Language; DisableAnimations = $true } | ConvertTo-Json | Set-Content "$folder\settings.json"
        $app = Start-Process $program -PassThru
        Start-Sleep 5
        Start-Process $program -ArgumentList settings -Wait
        Start-Sleep 5
        $app = Get-Process OddSnap | Where-Object MainWindowHandle -ne 0 | Select-Object -First 1
        if (-not $app) { throw "$version shows no settings with $($look.Name)." }
        $window = $automation::FromHandle($app.MainWindowHandle)
        $pages = @(Get-Pages $window)
        Write-Host "$version, $($look.Name): $($pages.Count) pages: $($pages.Current.Name -join ', ')"
        $counts["$version $($look.Name)"] = $pages.Count
        $to = Join-Path $Pictures $look.Name
        New-Item -ItemType Directory -Force $to | Out-Null
        for ($n = 0; $n -lt $pages.Count; $n++) {
            $pages[$n].GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
            Start-Sleep -Milliseconds 1200
            Save-Window $app.MainWindowHandle (Join-Path $to ('{0:00}-{1}.png' -f $n, $version))
        }
        Stop-All
        if ($look.Name -eq 'light') { Get-ChildItem $folder -Filter *.log -Recurse | Get-Content | Select-String 'WARN|ERROR' | ForEach-Object { "$version $($_.Line)" } }
        Remove-Item $folder -Recurse -Force
    }
}
# Next to each other, which is easier to look at. The old one is on the left.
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
foreach ($old in Get-ChildItem $Pictures -Filter *-old.png -Recurse) {
    $now = $old.FullName -replace '-old\.png$', '-new.png'
    if (Test-Path $now) {
        Join-Pictures $old.FullName $now ($old.FullName -replace '-old\.png$', '.png')
        Remove-Item $old.FullName, $now
    }
}
foreach ($look in $looks.Name) { if ($counts["old $look"] -ne $counts["new $look"]) { Write-Host "::warning::Not the same number of pages with $look." } }
exit 0
