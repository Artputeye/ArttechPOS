[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'High')]
param(
    [Parameter(Mandatory = $true)]
    [ValidateRange(1, 65535)]
    [int]$Port
)

$ErrorActionPreference = 'Stop'
$composeFile = Join-Path $PSScriptRoot 'compose.yaml'
$envFile = Join-Path $PSScriptRoot 'production.env'

if (-not (Test-Path -LiteralPath $composeFile -PathType Leaf)) { throw "Compose file not found: $composeFile" }
if (-not (Test-Path -LiteralPath $envFile -PathType Leaf)) { throw "production.env not found: $envFile" }

$lines = [System.Collections.Generic.List[string]]::new()
Get-Content -LiteralPath $envFile | ForEach-Object { $lines.Add($_) }
$matches = @($lines | Where-Object { $_ -match '^\s*HOST_PORT\s*=' })
if ($matches.Count -gt 1) { throw 'production.env contains duplicate HOST_PORT entries; resolve them manually.' }

$newLine = "HOST_PORT=$Port"
if ($matches.Count -eq 1) {
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^\s*HOST_PORT\s*=') { $lines[$i] = $newLine; break }
    }
} else {
    $lines.Add($newLine)
}

$backup = "$envFile.backup-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
if (-not $PSCmdlet.ShouldProcess("ArttechPOS Docker host port", "Set HOST_PORT=$Port and recreate app container")) { return }

Copy-Item -LiteralPath $envFile -Destination $backup
$tempFile = "$envFile.tmp"
try {
    [System.IO.File]::WriteAllLines($tempFile, $lines.ToArray(), [System.Text.UTF8Encoding]::new($false))
    Move-Item -LiteralPath $tempFile -Destination $envFile -Force
    Push-Location $PSScriptRoot
    try {
        & docker compose --env-file production.env -f compose.yaml up -d --no-deps app
        if ($LASTEXITCODE -ne 0) { throw "docker compose failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
    Write-Host "ArttechPOS host port is now configured as $Port."
    Write-Host "Backup: $backup"
} catch {
    Copy-Item -LiteralPath $backup -Destination $envFile -Force
    if (Test-Path -LiteralPath $tempFile) { Remove-Item -LiteralPath $tempFile -Force }
    Push-Location $PSScriptRoot
    try {
        & docker compose --env-file production.env -f compose.yaml up -d --no-deps app
        if ($LASTEXITCODE -ne 0) { Write-Warning "Automatic rollback of the app container failed; use the backup at $backup and inspect Docker manually." }
    } finally {
        Pop-Location
    }
    throw
}
