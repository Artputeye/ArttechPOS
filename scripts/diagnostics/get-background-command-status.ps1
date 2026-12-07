[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$JobId,
    [string]$OutputRoot = (Join-Path $env:USERPROFILE ".serena\jobs"),
    [ValidateRange(1, 500)][int]$Tail = 80
)
$ErrorActionPreference = "Stop"
$jobDirectory = Join-Path $OutputRoot $JobId
$statusPath = Join-Path $jobDirectory "status.json"
if (-not (Test-Path -LiteralPath $statusPath)) { throw "Unknown background job ID: $JobId" }
$status = Get-Content -LiteralPath $statusPath -Raw | ConvertFrom-Json
if ($status.state -in @("starting", "running") -and $status.worker_pid) {
    if (-not (Get-Process -Id ([int]$status.worker_pid) -ErrorAction SilentlyContinue)) { $status.state = "worker-exited-without-result" }
}
$status | ConvertTo-Json -Depth 4
if ($status.state -in @("completed", "failed")) {
    $outputPath = Join-Path $jobDirectory "output.log"
    $errorPath = Join-Path $jobDirectory "error.log"
    if (Test-Path -LiteralPath $outputPath) { Write-Output "--- OUTPUT (last $Tail lines) ---"; Get-Content -LiteralPath $outputPath -Tail $Tail }
    if (Test-Path -LiteralPath $errorPath) { Write-Output "--- ERROR (last $Tail lines) ---"; Get-Content -LiteralPath $errorPath -Tail $Tail }
}
