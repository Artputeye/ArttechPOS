[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$ProjectRoot
)
$ErrorActionPreference = 'Continue'
$logPath = Join-Path $env:ProgramData 'ArttechPOS\docker-restart.log'
Start-Sleep -Seconds 12
$composeDirectory = Join-Path $ProjectRoot 'deploy\docker'
try {
    Push-Location $composeDirectory
    try {
        & docker compose --env-file production.env -f compose.yaml up -d --no-deps app *>> $logPath
        $code = $LASTEXITCODE
    } finally { Pop-Location }
    Add-Content -LiteralPath $logPath -Value ('{0:u} Docker app restart exit code: {1}' -f (Get-Date), $code)
    exit $code
} catch {
    Add-Content -LiteralPath $logPath -Value ('{0:u} Docker app restart failed: {1}' -f (Get-Date), $_.Exception.Message)
    exit 1
}
