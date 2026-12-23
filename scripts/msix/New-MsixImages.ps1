<#
.SYNOPSIS
Makes the pictures of the Microsoft Store package from OddSnap's icon, and the largest from the 1024 pixel logo.
Build-Msix.ps1 does this on every build, so a new logo only has to replace those two files.
#>
param(
    [Parameter(Mandatory)] [string] $OutputDirectory,
    [string] $Icon = (Join-Path $PSScriptRoot '..\..\src\OddSnap\Assets\oddsnap.ico'),
    [string] $Logo = (Join-Path $PSScriptRoot '..\..\assets\oddsnap-square.png')
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$iconPath = (Resolve-Path -LiteralPath $Icon).Path
$logoPath = (Resolve-Path -LiteralPath $Logo).Path
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null
$outputPath = (Resolve-Path -LiteralPath $OutputDirectory).Path

# The icon's own sizes, each drawn for that size.
$bytes = [IO.File]::ReadAllBytes($iconPath)
$frames = @(for ($i = 0; $i -lt [BitConverter]::ToUInt16($bytes, 4); $i++) {
        $width = $bytes[6 + 16 * $i]
        if ($width -eq 0) { 256 } else { [int]$width }
    }) | Sort-Object

function Save-Image([string] $Name, [int] $Canvas, [double] $Share = 1) {
    $size = [int][Math]::Round($Canvas * $Share)
    $frame = $frames | Where-Object { $_ -ge $size } | Select-Object -First 1
    $offset = [int][Math]::Floor(($Canvas - $size) / 2)

    # Enlarging the icon would blur it, so anything larger comes from the logo.
    $source = if ($frame) { [Drawing.Icon]::new($iconPath, $frame, $frame) } else { [Drawing.Bitmap]::new($logoPath) }
    $picture = if ($frame) { $source.ToBitmap() } else { $source }
    $image = [Drawing.Bitmap]::new($Canvas, $Canvas, [Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $graphics = [Drawing.Graphics]::FromImage($image)
    try {
        $graphics.InterpolationMode = 'HighQualityBicubic'
        $graphics.PixelOffsetMode = 'HighQuality'
        $graphics.DrawImage($picture, [Drawing.Rectangle]::new($offset, $offset, $size, $size))
        $image.Save((Join-Path $outputPath $Name), [Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $graphics.Dispose(); $image.Dispose(); $picture.Dispose(); $source.Dispose()
    }
}

foreach ($scale in 100, 125, 150, 200, 400) {
    Save-Image "Square44x44Logo.scale-$scale.png" ([int][Math]::Round(44 * $scale / 100))
    Save-Image "Square150x150Logo.scale-$scale.png" ([int][Math]::Round(150 * $scale / 100)) 0.66
    Save-Image "StoreLogo.scale-$scale.png" ([int][Math]::Round(50 * $scale / 100))
}

# The taskbar, Start and Alt+Tab. "Unplated" keeps Windows from putting it on a colored square.
foreach ($size in 16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 256) {
    foreach ($form in '', '_altform-unplated', '_altform-lightunplated') {
        Save-Image "Square44x44Logo.targetsize-$size$form.png" $size
    }
}
