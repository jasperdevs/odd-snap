param(
    [Parameter(Mandatory = $true)]
    [string]$ManifestDirectory,

    [Parameter(Mandatory = $true)]
    [string]$GitHubToken,

    [string]$WingetCreatePath = (Join-Path $env:TEMP 'wingetcreate.exe')
)

$ErrorActionPreference = 'Stop'

# wingetcreate submits through the token owner's fork of microsoft/winget-pkgs and crashes
# when a repo named winget-pkgs exists there but is not a fork (for example after GitHub
# detaches a fork, or a renamed repo leaves a redirect behind). Make sure a real fork exists.
function Confirm-WingetFork {
    param([string]$Token)

    $headers = @{
        Authorization          = "Bearer $Token"
        Accept                 = 'application/vnd.github+json'
        'X-GitHub-Api-Version' = '2022-11-28'
    }
    $login = (Invoke-RestMethod -Uri 'https://api.github.com/user' -Headers $headers).login

    $existing = $null
    try {
        $existing = Invoke-RestMethod -Uri "https://api.github.com/repos/$login/winget-pkgs" -Headers $headers
    }
    catch {
        $existing = $null
    }

    $isRealFork = $null -ne $existing -and
        $existing.fork -and
        $existing.full_name -eq "$login/winget-pkgs" -and
        $existing.parent.full_name -eq 'microsoft/winget-pkgs'
    if ($isRealFork) {
        return
    }

    Write-Host "Creating a fork of microsoft/winget-pkgs for $login."
    Invoke-RestMethod -Method Post -Uri 'https://api.github.com/repos/microsoft/winget-pkgs/forks' -Headers $headers `
        -ContentType 'application/json' -Body (@{ name = 'winget-pkgs'; default_branch_only = $true } | ConvertTo-Json) | Out-Null

    # Forks are created asynchronously; wait until it answers as a fork.
    for ($attempt = 0; $attempt -lt 30; $attempt++) {
        Start-Sleep -Seconds 5
        try {
            $fork = Invoke-RestMethod -Uri "https://api.github.com/repos/$login/winget-pkgs" -Headers $headers
            if ($fork.fork -and $fork.full_name -eq "$login/winget-pkgs") {
                return
            }
        }
        catch {
            # Not ready yet.
        }
    }

    throw "The fork $login/winget-pkgs was not ready in time."
}

Confirm-WingetFork -Token $GitHubToken

if (-not (Test-Path $WingetCreatePath)) {
    Invoke-WebRequest 'https://aka.ms/wingetcreate/latest' -OutFile $WingetCreatePath
}

& $WingetCreatePath submit --token $GitHubToken $ManifestDirectory
if ($LASTEXITCODE -ne 0) {
    throw "wingetcreate submit failed with exit code $LASTEXITCODE."
}
