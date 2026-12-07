[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Command,
    [string]$WorkingDirectory = (Get-Location).Path,
    [string]$OutputRoot = (Join-Path $env:USERPROFILE ".serena\jobs")
)
$ErrorActionPreference = "Stop"
if (-not (Test-Path -LiteralPath $WorkingDirectory -PathType Container)) { throw "Working directory does not exist: $WorkingDirectory" }
$resolvedWorkingDirectory = (Resolve-Path -LiteralPath $WorkingDirectory).Path
$jobId = (Get-Date -Format "yyyyMMdd-HHmmss") + "-" + [guid]::NewGuid().ToString("N").Substring(0, 8)
$jobDirectory = Join-Path $OutputRoot $jobId
New-Item -ItemType Directory -Path $jobDirectory -Force | Out-Null
$config = [ordered]@{ job_id = $jobId; command = $Command; working_directory = $resolvedWorkingDirectory; created_at = (Get-Date).ToString("o") }
$config | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $jobDirectory "job.json") -Encoding utf8
[ordered]@{ job_id = $jobId; state = "starting"; worker_pid = $null; created_at = (Get-Date).ToString("o") } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $jobDirectory "status.json") -Encoding utf8
$workerScript = Join-Path $PSScriptRoot "run-background-command.ps1"
$worker = Start-Process -FilePath "powershell.exe" -ArgumentList @("-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File", $workerScript, "-JobDirectory", $jobDirectory) -WorkingDirectory $resolvedWorkingDirectory -WindowStyle Hidden -PassThru
[pscustomobject]@{ job_id = $jobId; state = "started"; worker_pid = $worker.Id; job_directory = $jobDirectory; status_file = (Join-Path $jobDirectory "status.json"); output_file = (Join-Path $jobDirectory "output.log"); error_file = (Join-Path $jobDirectory "error.log") } | ConvertTo-Json -Depth 4
