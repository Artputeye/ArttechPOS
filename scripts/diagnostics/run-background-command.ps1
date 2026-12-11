[CmdletBinding()]
param([Parameter(Mandatory = $true)][string]$JobDirectory)
$ErrorActionPreference = "Stop"
# PowerShell 7 can promote native stderr output (for example Cargo progress)
# into terminating errors when PSNativeCommandUseErrorActionPreference is enabled.
# Preserve the native process exit code as the source of truth instead.
$PSNativeCommandUseErrorActionPreference = $false
$configPath = Join-Path $JobDirectory "job.json"
$statusPath = Join-Path $JobDirectory "status.json"
$outputPath = Join-Path $JobDirectory "output.log"
$errorPath = Join-Path $JobDirectory "error.log"
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
$startedAt = Get-Date
$exitCode = 1
$failure = $null
[ordered]@{ job_id = $config.job_id; state = "running"; worker_pid = $PID; started_at = $startedAt.ToString("o") } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $statusPath -Encoding utf8
try {
    Push-Location -LiteralPath $config.working_directory
    try {
        $global:LASTEXITCODE = 0
        $commandBlock = [scriptblock]::Create([string]$config.command)
        # Native tools (Cargo, Docker, npm) commonly write progress to stderr.
        # PowerShell can surface that as ErrorRecords; keep the worker alive and
        # capture both streams, then use LASTEXITCODE as the process result.
        $previousErrorActionPreference = $ErrorActionPreference
        try {
            $ErrorActionPreference = "Continue"
            & $commandBlock *>&1 | Out-File -LiteralPath $outputPath -Encoding utf8
            $exitCode = [int]$global:LASTEXITCODE
        }
        finally {
            $ErrorActionPreference = $previousErrorActionPreference
        }
    }
    finally { Pop-Location }
}
catch {
    $failure = $_.Exception.Message
    $_ | Out-String | Set-Content -LiteralPath $errorPath -Encoding utf8
}
$finishedAt = Get-Date
$finalStatus = [ordered]@{
    job_id = $config.job_id
    state = if ($exitCode -eq 0 -and -not $failure) { "completed" } else { "failed" }
    worker_pid = $PID
    exit_code = $exitCode
    started_at = $startedAt.ToString("o")
    finished_at = $finishedAt.ToString("o")
    duration_seconds = [math]::Round(($finishedAt - $startedAt).TotalSeconds, 2)
    error = $failure
    output_file = $outputPath
    error_file = if (Test-Path -LiteralPath $errorPath) { $errorPath } else { $null }
}
$tempStatusPath = "$statusPath.tmp"
$finalStatus | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $tempStatusPath -Encoding utf8
Move-Item -LiteralPath $tempStatusPath -Destination $statusPath -Force
exit $exitCode
