<#
.SYNOPSIS
Builds the package for the Microsoft Store, in artifacts/msix. How to submit it is in README.md.

.DESCRIPTION
The package is not signed: the Store signs it. Needs PowerShell 7, Rust, Git and the Windows SDK.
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

# The same program as in the other downloads. It finds out by itself that it runs from a package.
# The bash of Git: the one of Windows starts Linux.
$bash = Join-Path (git --exec-path) '..\..\..\bin\bash.exe'
if (-not (Test-Path -LiteralPath $bash)) { throw 'The bash of Git for Windows was not found.' }
$env:STORE = $layout -replace '\\', '/'
try { Invoke-Tool $bash @((Join-Path $root 'rust\scripts\pack.sh'), $Runtime, $version) } finally { Remove-Item Env:STORE }
# The Store does not want an app to download its own code, so the part that the other versions get later must be there.
$parts = @('OddSnap.exe', 'whisper.dll', 'msvcp140.dll') + @(if ($architecture -ne 'x86') { 'onnxruntime.dll' })
foreach ($part in $parts) {
    if (-not (Test-Path -LiteralPath (Join-Path $layout $part))) { throw "$part is missing from the package." }
}
Copy-Item (Join-Path $root 'LICENSE') (Join-Path $layout 'LICENSE.txt')
Copy-Item (Join-Path $PSScriptRoot 'THIRD-PARTY-NOTICES.txt') $layout

# The licenses that came with what is really in the package.
$licenses = New-Item -ItemType Directory -Path (Join-Path $layout 'Licenses')
$isLicense = '^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICENSE|THIRD-?PARTY-?NOTICES)([-.][\w.-]+)?$'
$target = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc'; x86 = 'i686-pc-windows-msvc' }[$architecture]
$cargo = @('--manifest-path', (Join-Path $root 'rust\Cargo.toml'), '--locked')
$used = cargo tree @cargo -p oddsnap-windows --target $target -e normal --prefix none --format '{p}'
if ($LASTEXITCODE -ne 0) { throw 'cargo tree failed.' }
$used = @($used | ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } | Sort-Object -Unique)
$all = cargo metadata @cargo --format-version 1 --filter-platform $target
if ($LASTEXITCODE -ne 0) { throw 'cargo metadata failed.' }
foreach ($library in ($all | ConvertFrom-Json -AsHashtable).packages) {
    # The ones without a source are OddSnap itself.
    if (-not $library.source -or "$($library.name) v$($library.version)" -notin $used) { continue }
    $folder = Split-Path $library.manifest_path
    $own = @(Get-ChildItem $folder -File | Where-Object Name -Match $isLicense)
    # Some only have the license of the library in them, in its own folder.
    if (-not $own) { $own = @(Get-ChildItem $folder -File -Recurse -Depth 2 | Where-Object Name -Match $isLicense) }
    foreach ($file in $own) { Copy-Item $file.FullName (Join-Path $licenses "$($library.name)-$($file.Name -replace '\.(txt|md)$').txt") }
    if (-not $own) { Set-Content (Join-Path $licenses "$($library.name).txt") "$($library.name) $($library.version), $($library.license)`n$($library.authors -join ', ')`n$($library.repository)" }
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
foreach ($file in Get-ChildItem (Join-Path $root "artifacts\build-$Runtime") -Filter '*.nupkg') {
    $zip = [IO.Compression.ZipFile]::OpenRead($file.FullName)
    try {
        $zip.Entries | Where-Object { $_.FullName -eq $_.Name -and $_.Name -match $isLicense } |
            ForEach-Object { [IO.Compression.ZipFileExtensions]::ExtractToFile($_, (Join-Path $licenses "$($file.BaseName)-$([IO.Path]::GetFileNameWithoutExtension($_.Name)).txt"), $true) }
    } finally { $zip.Dispose() }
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
