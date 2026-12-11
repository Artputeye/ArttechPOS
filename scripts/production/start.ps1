$ErrorActionPreference = "Stop"
$packageRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$env:APP_WEB_DIR = Join-Path $packageRoot "web"
if (-not (Test-Path (Join-Path $packageRoot ".env"))) {
    throw "Missing .env. Copy .env.example to .env and configure this server before starting."
}
Push-Location $packageRoot
try {
    & (Join-Path $packageRoot "bin\arttechpos-api.exe")
    if ($LASTEXITCODE -ne 0) { throw "ArttechPOS exited with code $LASTEXITCODE" }
}
finally { Pop-Location }
