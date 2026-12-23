<#
.SYNOPSIS
Builds the package for the Microsoft Store, in artifacts/msix. How to submit it is in README.md.

.DESCRIPTION
The package is not signed: the Store signs it. Needs PowerShell 7, the .NET 9 SDK and the Windows SDK.
The name and publisher are in identity.json and have to be the ones from Partner Center.
#>
#requires -Version 7
param(
    [ValidateSet('win-x64', 'win-arm64', 'win-x86')] [string] $Runtime = 'win-x64',
    [string] $OutputDirectory = (Join-Path $PSScriptRoot '..\..\artifacts\msix')
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$project = Join-Path $root 'src\OddSnap\OddSnap.csproj'
$architecture = $Runtime -replace '^win-', ''

function Invoke-Tool([string] $Tool, [string[]] $Arguments) {
    $log = & $Tool @Arguments 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) { throw "$(Split-Path $Tool -Leaf) failed ($LASTEXITCODE).`n$log" }
}

function Find-SdkTool([string] $Name) {
    $kits = Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10\bin'
    $tool = Get-ChildItem (Join-Path $kits '10.*') -Directory -ErrorAction SilentlyContinue |
        Sort-Object { [version]$_.Name } -Descending |
        ForEach-Object { Join-Path $_.FullName "x64\$Name" } |
        Where-Object { Test-Path -LiteralPath $_ } |
        Select-Object -First 1
    if (-not $tool) { throw "$Name was not found. Install the Windows SDK." }
    $tool
}

function ConvertTo-StoreVersion([string] $Version) {
    # The Store does not take versions that start with 0 and keeps the fourth number for itself.
    # One more in front keeps every later version higher: 0.10.22 is 1.10.22.0, and 1.0.0 will be 2.0.0.0.
    $parsed = [version]$Version
    "$($parsed.Major + 1).$($parsed.Minor).$($parsed.Build).0"
}

$identity = Get-Content (Join-Path $PSScriptRoot 'identity.json') -Raw | ConvertFrom-Json
if ($identity.publisher -eq 'CN=00000000-0000-0000-0000-000000000000') {
    Write-Warning 'identity.json still has placeholders, so the Store will not take this package. Fill in the values from Partner Center.'
}

[xml]$csproj = Get-Content $project -Raw
$version = ($csproj.Project.PropertyGroup.Version | Select-Object -First 1).Trim()

New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$output = (Resolve-Path $OutputDirectory).Path
$layout = Join-Path $output "layout-$architecture"
$work = Join-Path $output "obj-$architecture"
foreach ($folder in $layout, $work) {
    if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse -Force }
    New-Item -ItemType Directory -Path $folder | Out-Null
}

# Separate files rather than one: Windows can then load them where they are, and an update only downloads what changed.
Invoke-Tool 'dotnet' @('publish', $project, '-c', 'Release', '-r', $Runtime, '--self-contained', 'true', '-p:PublishSingleFile=false', '-p:StorePackage=true', '-o', $layout)
# The Store does not want an app to download its own code, so the parts that the other versions get later must be there.
$parts = @('libSkiaSharp.dll') + @(if ($architecture -ne 'x86') { 'onnxruntime.dll' })
foreach ($part in $parts) {
    if (-not (Test-Path -LiteralPath (Join-Path $layout $part))) { throw "$part is missing from the package." }
}
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $layout 'LICENSE.txt')
Copy-Item (Join-Path $PSScriptRoot 'THIRD-PARTY-NOTICES.txt') $layout

# The licenses that came with what is really in the package.
$licenses = New-Item -ItemType Directory -Path (Join-Path $layout 'Licenses')
$nuget = ((dotnet nuget locals global-packages --list) -replace '^global-packages:\s*', '').Trim()
$libraries = (Get-Content (Join-Path $layout 'OddSnap.deps.json') -Raw | ConvertFrom-Json).libraries.PSObject.Properties.Name
foreach ($library in $libraries) {
    $id, $libraryVersion = ($library -replace '^runtimepack\.', '').ToLowerInvariant().Split('/')
    Get-ChildItem (Join-Path $nuget "$id\$libraryVersion") -File -ErrorAction SilentlyContinue |
        Where-Object Name -Match '^(LICENSE|THIRD-?PARTY-?NOTICES)(\.\w+)?$' |
        ForEach-Object { Copy-Item $_.FullName (Join-Path $licenses "$id-$($_.BaseName).txt") }
}

$languages = @('en-us') + @(Get-ChildItem (Join-Path $root 'src\OddSnap\Localization') -Filter '*.json' |
        ForEach-Object BaseName | Where-Object { $_ -ne 'en' } | Sort-Object | ForEach-Object ToLowerInvariant)
$values = @{
    Name                 = $identity.name
    Publisher            = $identity.publisher
    PublisherDisplayName = $identity.publisherDisplayName
    DisplayName          = $identity.displayName
    Version              = ConvertTo-StoreVersion $version
    Architecture         = $architecture
}
$manifest = Get-Content (Join-Path $PSScriptRoot 'AppxManifest.xml') -Raw
foreach ($value in $values.GetEnumerator()) {
    $manifest = $manifest.Replace("{$($value.Key)}", [Security.SecurityElement]::Escape($value.Value))
}
$manifest = $manifest.Replace('<Resource Language="en-us" />', (($languages | ForEach-Object { "<Resource Language=""$_"" />" }) -join "`r`n    "))
$manifestPath = Join-Path $layout 'AppxManifest.xml'
[IO.File]::WriteAllText($manifestPath, $manifest)

# The index that tells Windows which picture is for which size. Only the pictures go in, so it is made apart from the app.
& (Join-Path $PSScriptRoot 'New-MsixImages.ps1') -OutputDirectory (Join-Path $work 'Images')
$makepri = Find-SdkTool 'makepri.exe'
$config = Join-Path $output "priconfig-$architecture.xml"
Invoke-Tool $makepri @('createconfig', '/cf', $config, '/dq', 'en-US', '/o')
[xml]$priConfig = Get-Content $config -Raw
# Left in, this would move the sizes to separate packages for a bundle.
$packaging = $priConfig.resources.SelectSingleNode('packaging')
if ($packaging) { [void]$priConfig.resources.RemoveChild($packaging) }
$priConfig.Save($config)
Invoke-Tool $makepri @('new', '/pr', $work, '/cf', $config, '/mn', $manifestPath, '/of', (Join-Path $layout 'resources.pri'), '/o')
Remove-Item -LiteralPath $config
Move-Item (Join-Path $work 'Images') $layout
Remove-Item -LiteralPath $work -Recurse -Force

$package = Join-Path $output "OddSnap-Store-$version-$architecture.msix"
Invoke-Tool (Find-SdkTool 'makeappx.exe') @('pack', '/d', $layout, '/p', $package, '/h', 'SHA256', '/o')
Write-Host "Built $package ($([Math]::Round((Get-Item $package).Length / 1MB)) MB, version $($values.Version))"
