param(
    [Parameter(Mandatory)] [string] $Setup,
    [Parameter(Mandatory)] [string[]] $Archives,
    [Parameter(Mandatory)] [string] $Thumbprint
)

$ErrorActionPreference = 'Stop'

function Assert-PublisherSignature([string] $Path) {
    $signature = Get-AuthenticodeSignature -LiteralPath $Path
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $Thumbprint) {
        throw "Unexpected publisher or invalid signature on $Path ($($signature.Status))."
    }
}

Assert-PublisherSignature $Setup
foreach ($archive in $Archives) {
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    $temp = Join-Path ([IO.Path]::GetTempPath()) "$([guid]::NewGuid()).exe"
    try {
        $entries = @($zip.Entries | Where-Object Name -eq 'OddSnap.exe')
        if ($entries.Count -eq 0) { throw "OddSnap.exe missing from $archive." }
        foreach ($entry in $entries) {
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $temp, $true)
            Assert-PublisherSignature $temp
        }
    } finally {
        $zip.Dispose()
        Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue
    }
}
