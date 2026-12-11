$ErrorActionPreference = "Stop"
$packageRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if (-not (Test-Path (Join-Path $packageRoot ".env"))) {
    throw "Missing .env. Copy .env.example to .env and configure DATABASE_URL first."
}
Push-Location $packageRoot
try {
    & (Join-Path $packageRoot "bin\migrate.exe")
    if ($LASTEXITCODE -ne 0) { throw "Database migration failed with exit code $LASTEXITCODE" }
}
finally { Pop-Location }
