[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Username,
    [Parameter(Mandatory = $true)][string]$Password,
    [string]$Email = "",
    [Parameter(Mandatory = $true)][string]$DisplayName
)
$ErrorActionPreference = "Stop"
$packageRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if (-not (Test-Path (Join-Path $packageRoot ".env"))) {
    throw "Missing .env. Configure the database before bootstrapping the first Manager."
}
$env:BOOTSTRAP_MANAGER_USERNAME = $Username
$env:BOOTSTRAP_MANAGER_PASSWORD = $Password
$env:BOOTSTRAP_MANAGER_DISPLAY_NAME = $DisplayName
if ($Email) { $env:BOOTSTRAP_MANAGER_EMAIL = $Email }
Push-Location $packageRoot
try {
    & (Join-Path $packageRoot "bin\bootstrap_manager.exe")
    if ($LASTEXITCODE -ne 0) { throw "Manager bootstrap failed with exit code $LASTEXITCODE" }
}
finally {
    Pop-Location
    Remove-Item Env:BOOTSTRAP_MANAGER_USERNAME -ErrorAction SilentlyContinue
    Remove-Item Env:BOOTSTRAP_MANAGER_PASSWORD -ErrorAction SilentlyContinue
    Remove-Item Env:BOOTSTRAP_MANAGER_DISPLAY_NAME -ErrorAction SilentlyContinue
    Remove-Item Env:BOOTSTRAP_MANAGER_EMAIL -ErrorAction SilentlyContinue
}
