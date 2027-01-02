# Gives a machine of GitHub a second monitor, a sound card with a microphone, and a camera, none of which exist. Only for
# those machines: it installs drivers.
#
#   scripts/devices.ps1
$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This is only for a machine of GitHub. It installs drivers.' }
$isArm = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64'
$processor = if ($isArm) { 'ARM64' } else { 'x64' }
$work = Join-Path $env:RUNNER_TEMP 'devices'
New-Item -ItemType Directory -Force $work | Out-Null

function Get-Part([string] $name, [string] $address, [string] $sum) {
    $file = Join-Path $work "$name.zip"
    Invoke-WebRequest $address -OutFile $file
    if ((Get-FileHash $file).Hash -ne $sum) { throw "$name is not the file it was." }
    Expand-Archive $file (Join-Path $work $name)
    Join-Path $work $name
}

# Windows asks about whoever made a driver, unless it knows them.
function Install-Part([string] $folder, [string] $id) {
    $about = Get-ChildItem $folder -Filter *.inf -Recurse | Select-Object -First 1
    if (-not $about) { throw "There is no driver in $folder." }
    foreach ($list in Get-ChildItem $about.Directory -Filter *.cat) {
        $maker = (Get-AuthenticodeSignature $list.FullName).SignerCertificate
        if (-not $maker) { continue }
        $file = Join-Path $work "$($maker.Thumbprint).cer"
        [IO.File]::WriteAllBytes($file, $maker.Export('Cert'))
        Import-Certificate $file -CertStoreLocation Cert:\LocalMachine\TrustedPublisher | Out-Null
        Write-Host "$($about.Name) is by $($maker.Subject)"
    }
    & $installer install $about.FullName $id | Write-Host
    Start-Sleep 5
}

# All of these are free to use, and with a fixed content.
$folder = Get-Part 'nefcon' 'https://github.com/nefarius/nefcon/releases/download/v1.21.1/nefcon_v1.21.1.zip' '28292f4b1417484db6ad23c47ffc18ea99d3de3bdb3bbbe60c8ed11703a3780a'
$installer = (Get-ChildItem $folder -Filter nefconc.exe -Recurse | Where-Object DirectoryName -match $processor | Select-Object -First 1).FullName

try {
    $sum = if ($isArm) { '7cab01391c58219fd37d04d01114a1f9b55241c321b3b0b074ffbaa3868c2274' } else { '9238068c6288e05445381e7bfb111d71e1a554d44f5f9293d5156d181c83c066' }
    $folder = Get-Part 'monitor' "https://github.com/VirtualDrivers/Virtual-Display-Driver/releases/download/26.12.3/VirtualDisplayDriver-$processor.Driver.Only.zip" $sum
    New-Item -ItemType Directory -Force C:\VirtualDisplayDriver | Out-Null
    Get-ChildItem $folder -Filter vdd_settings.xml -Recurse | Select-Object -First 1 | Copy-Item -Destination C:\VirtualDisplayDriver
    # It only has large ones, and a second monitor is often smaller than the first.
    $settings = [xml](Get-Content C:\VirtualDisplayDriver\vdd_settings.xml -Raw)
    $sizes = $settings.SelectSingleNode('//resolutions')
    foreach ($size in (1600, 900), (1366, 768), (1280, 720), (1024, 768)) {
        $more = $sizes.SelectSingleNode('resolution').CloneNode($true)
        $more.SelectSingleNode('width').InnerText, $more.SelectSingleNode('height').InnerText = $size
        $sizes.AppendChild($more) | Out-Null
    }
    $settings.Save('C:\VirtualDisplayDriver\vdd_settings.xml')
    Install-Part $folder 'Root\MttVDD'
} catch { Write-Host "::warning::No second monitor: $_" }

# There is none for Arm.
if (-not $isArm) { try {
    $folder = Get-Part 'sound' 'https://github.com/VirtualDrivers/Virtual-Audio-Driver/releases/download/25.7.14/Virtual.Audio.Driver.Signed.-.25.7.14.zip' 'dd10560994de65a7e587fb8b93c0d7e9838292d9c3566a0976c2786d727292bd'
    Install-Part $folder 'ROOT\VirtualAudioDriver'
    foreach ($service in 'AudioEndpointBuilder', 'Audiosrv') {
        Set-Service $service -StartupType Automatic
        Restart-Service $service -Force
    }
} catch { Write-Host "::warning::No sound card: $_" } }

# On these machines Windows says no to every program that wants to hear or see something.
foreach ($what in 'microphone', 'webcam') {
    foreach ($root in 'HKCU:', 'HKLM:') {
        foreach ($key in '', '\NonPackaged') {
            $place = "$root\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\$what$key"
            New-Item $place -Force | Out-Null
            Set-ItemProperty $place Value Allow
        }
    }
}

try {
    $source = Join-Path $work 'camera'
    git clone -q https://github.com/smourier/VCamSample $source
    git -C $source checkout -q 58b6d4b0e0c2c97fdffd66d23e7c8da6b89f570d
    $visual = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -property installationPath
    $build = Get-ChildItem "$visual\MSBuild\Current\Bin" -Filter MSBuild.exe -Recurse | Select-Object -First 1
    $tools = Get-ChildItem "$visual\MSBuild\Microsoft\VC" -Directory -Recurse -Depth 5 | Where-Object Name -match '^v14[345]$' | Sort-Object Name -Descending | Select-Object -First 1
    & $build.FullName "$source\VCamSample.sln" -restore -p:RestorePackagesConfig=true -p:Configuration=Release -p:Platform=$processor "-p:PlatformToolset=$($tools.Name)" -m -v:minimal -nologo | Select-Object -Last 15 | Write-Host
    # The part of Windows that shares cameras runs as somebody else, who has to be able to read it.
    $place = 'C:\OddSnapCamera'
    New-Item -ItemType Directory -Force $place | Out-Null
    Get-ChildItem $source -Include VCamSample.exe, VCamSampleSource.dll -Recurse | Copy-Item -Destination $place -Force
    icacls $place /grant '*S-1-5-19:(OI)(CI)RX' '*S-1-5-18:(OI)(CI)RX' | Out-Null
    $done = Start-Process regsvr32 -ArgumentList '/s', "$place\VCamSampleSource.dll" -Wait -PassThru
    if ($done.ExitCode) { throw "It could not be registered: $($done.ExitCode)" }
    # The camera is there for as long as this runs. Its window would be in the pictures.
    Start-Process "$place\VCamSample.exe" -WindowStyle Minimized
    Start-Sleep 5
} catch { Write-Host "::warning::No camera: $_" }

Get-PnpDevice -PresentOnly | Where-Object { $_.Class -in 'Display', 'Monitor', 'MEDIA', 'AudioEndpoint', 'Camera', 'Image' } | Format-Table Status, Class, FriendlyName -AutoSize | Out-String | Write-Host
exit 0
