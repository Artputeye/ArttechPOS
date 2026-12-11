[CmdletBinding()]
param(
    [string]$OutputDirectory = (Join-Path (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path "release")
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
$packageName = "arttechpos-windows-x86_64"
$packageDirectory = Join-Path $OutputDirectory $packageName

Push-Location $root
try {
    Write-Host "Building frontend..."
    Push-Location (Join-Path $root "frontend")
    try {
        npm ci
        if ($LASTEXITCODE -ne 0) { throw "npm ci failed with exit code $LASTEXITCODE" }
        npm run build
        if ($LASTEXITCODE -ne 0) { throw "Frontend build failed with exit code $LASTEXITCODE" }
    }
    finally { Pop-Location }

    Write-Host "Building backend binaries..."
    cargo build --manifest-path backend/Cargo.toml --release --bins
    if ($LASTEXITCODE -ne 0) { throw "Cargo build failed with exit code $LASTEXITCODE" }

    if (Test-Path $packageDirectory) {
        Remove-Item -LiteralPath $packageDirectory -Recurse -Force
    }
    New-Item -ItemType Directory -Path $packageDirectory | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $packageDirectory "bin") | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $packageDirectory "web") | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $packageDirectory "migrations") | Out-Null
    New-Item -ItemType Directory -Path (Join-Path $packageDirectory "scripts") | Out-Null

    Copy-Item (Join-Path $root "backend\target\release\arttechpos-api.exe") (Join-Path $packageDirectory "bin\arttechpos-api.exe")
    Copy-Item (Join-Path $root "backend\target\release\migrate.exe") (Join-Path $packageDirectory "bin\migrate.exe")
    Copy-Item (Join-Path $root "backend\target\release\bootstrap_manager.exe") (Join-Path $packageDirectory "bin\bootstrap_manager.exe")
    Copy-Item (Join-Path $root "frontend\dist\*") (Join-Path $packageDirectory "web") -Recurse
    Copy-Item (Join-Path $root "backend\migrations\*") (Join-Path $packageDirectory "migrations") -Recurse
    Copy-Item (Join-Path $root ".env.example") (Join-Path $packageDirectory ".env.example")
    Copy-Item (Join-Path $PSScriptRoot "start.ps1") (Join-Path $packageDirectory "scripts\start.ps1")
    Copy-Item (Join-Path $PSScriptRoot "migrate.ps1") (Join-Path $packageDirectory "scripts\migrate.ps1")
    Copy-Item (Join-Path $PSScriptRoot "bootstrap-manager.ps1") (Join-Path $packageDirectory "scripts\bootstrap-manager.ps1")
    Copy-Item (Join-Path $PSScriptRoot "README.md") (Join-Path $packageDirectory "README.md")

    $zipPath = "$packageDirectory.zip"
    if (Test-Path $zipPath) { Remove-Item -LiteralPath $zipPath -Force }
    Compress-Archive -Path (Join-Path $packageDirectory "*") -DestinationPath $zipPath -CompressionLevel Optimal

    Write-Host "Production package created:"
    Write-Host $packageDirectory
    Write-Host $zipPath
}
finally { Pop-Location }
