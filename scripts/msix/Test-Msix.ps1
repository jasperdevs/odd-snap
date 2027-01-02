<#
.SYNOPSIS
Installs what Build-Msix.ps1 made, starts it from the package and removes it again. Only for GitHub's machines.
#>
#requires -Version 7
param([ValidateSet('win-x64', 'win-x86')] [string] $Runtime = 'win-x64')

$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This is only for a machine of GitHub. It installs OddSnap, which shares its history with the one that is there.' }
$layout = (Resolve-Path (Join-Path $PSScriptRoot "..\..\artifacts\msix\layout-$($Runtime -replace '^win-')")).Path
# Developer Mode, for a package that is not signed.
reg add HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock /t REG_DWORD /f /v AllowDevelopmentWithoutDevLicense /d 1 | Out-Null
if (-not (Get-Command Add-AppxPackage -ErrorAction Ignore)) { Import-Module Appx -UseWindowsPowerShell }
Add-AppxPackage -Register (Join-Path $layout 'AppxManifest.xml')
$package = Get-AppxPackage '*OddSnap*'
if (-not $package) { throw 'The package is not there after installing it.' }
Write-Host "Installed $($package.PackageFullName)"
# Only the copy from the Store has its settings and its log there. A first start writes nothing before it is set up.
$data = Join-Path $env:LOCALAPPDATA "Packages\$($package.PackageFamilyName)\LocalState"
New-Item $data -ItemType Directory -Force | Out-Null
@{ HasCompletedSetup = $true; MuteSounds = $true; WriteDiagnosticLogs = $true } | ConvertTo-Json | Set-Content (Join-Path $data 'settings.json')
# Opened from its folder it would not run as the package.
Start-Process explorer.exe "shell:AppsFolder\$($package.PackageFamilyName)!OddSnap"
$until = (Get-Date).AddSeconds(40)
do {
    Start-Sleep 2
    $app = Get-Process OddSnap -ErrorAction Ignore | Select-Object -First 1
    $log = Get-ChildItem (Join-Path $data 'logs') -Filter *.log -ErrorAction Ignore | Get-Content
} until (($app -and $log -match 'perf.startup') -or (Get-Date) -gt $until)
if (-not $app) { throw 'OddSnap did not start.' }
if (-not ($log -match 'perf.startup')) { throw "OddSnap does not use its folder $data." }
Start-Sleep 5
$app.Refresh()
if ($app.HasExited -or -not $app.Responding) { throw 'OddSnap did not stay open.' }
Write-Host "It runs from $($app.Path) and wrote:`n$($log -join "`n")"
$app | Stop-Process -Force
Start-Sleep 1
$package | Remove-AppxPackage
if (Get-AppxPackage '*OddSnap*') { throw 'The package is still there after removing it.' }
