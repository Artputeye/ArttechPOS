$ErrorActionPreference = "Continue"
$PSNativeCommandUseErrorActionPreference = $false
Push-Location "deploy\docker"
try {
    docker compose --env-file production.env -f compose.yaml config -q
    if ($LASTEXITCODE -ne 0) { throw "Docker Compose configuration validation failed" }
    docker compose --env-file production.env -f compose.yaml build app
    if ($LASTEXITCODE -ne 0) { throw "Docker app image build failed" }
    docker compose --env-file production.env -f compose.yaml up -d --no-deps app
    if ($LASTEXITCODE -ne 0) { throw "Docker app deployment failed" }
    docker compose --env-file production.env -f compose.yaml ps
    if ($LASTEXITCODE -ne 0) { throw "Docker Compose status check failed" }
} finally {
    Pop-Location
}
