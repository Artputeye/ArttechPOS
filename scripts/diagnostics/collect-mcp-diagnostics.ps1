[CmdletBinding()]
param(
    [ValidateRange(1, 1440)]
    [int]$Minutes = 30,

    [string]$OutputRoot = (Join-Path $env:USERPROFILE ".serena\diagnostics")
)

$ErrorActionPreference = "Stop"
$timestamp = Get-Date -Format "yyyyMMdd-HHmmss"
$bundleDir = Join-Path $OutputRoot $timestamp
New-Item -ItemType Directory -Path $bundleDir -Force | Out-Null

$report = [System.Collections.Generic.List[string]]::new()
$report.Add("MCP diagnostics")
$report.Add("Captured: $(Get-Date -Format o)")
$report.Add("Window: last $Minutes minute(s)")
$report.Add("")

# 1) MCP tunnel/host layer: health plus redacted in-memory log export.
$tunnelClient = "C:\OpenAI-Tunnel\tunnel-client.exe"
if (-not (Test-Path $tunnelClient)) {
    $cmd = Get-Command "tunnel-client.exe" -ErrorAction SilentlyContinue
    if ($cmd) { $tunnelClient = $cmd.Source }
}

if (Test-Path $tunnelClient) {
    try {
        $healthInfo = New-Object System.Diagnostics.ProcessStartInfo
        $healthInfo.FileName = $tunnelClient
        $healthInfo.Arguments = "health --port 8080"
        $healthInfo.UseShellExecute = $false
        $healthInfo.CreateNoWindow = $true
        $healthInfo.RedirectStandardOutput = $true
        $healthInfo.RedirectStandardError = $true
        $healthProcess = New-Object System.Diagnostics.Process
        $healthProcess.StartInfo = $healthInfo
        [void]$healthProcess.Start()
        $healthStdoutTask = $healthProcess.StandardOutput.ReadToEndAsync()
        $healthStderrTask = $healthProcess.StandardError.ReadToEndAsync()
        if (-not $healthProcess.WaitForExit(8000)) {
            try { $healthProcess.Kill() } catch {}
            $healthProcess.WaitForExit()
            throw "tunnel-client health check exceeded 8 seconds and was terminated"
        }
        $healthOutput = $healthStdoutTask.GetAwaiter().GetResult()
        $healthError = $healthStderrTask.GetAwaiter().GetResult()
        $healthExitCode = $healthProcess.ExitCode
        $healthProcess.Dispose()
        $healthOutput | Out-File (Join-Path $bundleDir "mcp-host-health.txt") -Encoding utf8
        if (-not [string]::IsNullOrWhiteSpace($healthError)) { $healthError | Add-Content (Join-Path $bundleDir "mcp-host-health.txt") }
        if ($healthExitCode -ne 0) { throw "tunnel-client health exited with code $healthExitCode" }
        $report.Add("MCP host health: captured (8-second process limit)")
    }
    catch {
        $_ | Out-String | Out-File (Join-Path $bundleDir "mcp-host-health-error.txt") -Encoding utf8
        $report.Add("MCP host health: FAILED to query ($($_.Exception.Message))")
    }
}
else {
    $report.Add("MCP host health: tunnel-client executable not found")
}

$hostArchive = Join-Path $bundleDir "mcp-host-logs.tar.gz"
try {
    $exportUrl = "http://127.0.0.1:8080/api/logs/export?minutes=$Minutes"
    & curl.exe --fail --silent --show-error --connect-timeout 3 --max-time 8 $exportUrl --output $hostArchive
    if ($LASTEXITCODE -ne 0) { throw "curl exited with code $LASTEXITCODE" }
    $report.Add("MCP host logs: $hostArchive")
}
catch {
    if (Test-Path $hostArchive) { Remove-Item $hostArchive -Force }
    $report.Add("MCP host logs: FAILED to export ($($_.Exception.Message))")
}

# Persistent tunnel-client log file (available after the tunnel process starts with the updated profile).
$persistentHostLog = Join-Path $OutputRoot "tunnel-client.log"
if (Test-Path $persistentHostLog) {
    $hostLogCopy = Join-Path $bundleDir "tunnel-client.log"
    Copy-Item $persistentHostLog $hostLogCopy
    $report.Add("MCP host persistent log: $hostLogCopy")
}
else {
    $report.Add("MCP host persistent log: not present yet (restart tunnel-client to apply log.file setting)")
}

# PostgreSQL diagnostic events: metadata only (no SQL text or credentials).
$postgresEventLog = Join-Path $OutputRoot "postgres-command-events.jsonl"
if (Test-Path $postgresEventLog) {
    $postgresEventCopy = Join-Path $bundleDir "postgres-command-events.jsonl"
    Copy-Item $postgresEventLog $postgresEventCopy
    $report.Add("PostgreSQL command events: $postgresEventCopy")
}
else {
    $report.Add("PostgreSQL command events: no events recorded yet")
}

# 2) Serena server layer: copy several recent server logs without modifying the source.
$serenaLogRoot = Join-Path $env:USERPROFILE ".serena\logs"
$todayDir = Join-Path $serenaLogRoot (Get-Date -Format "yyyy-MM-dd")
$recentSerenaLogs = @()
if (Test-Path $todayDir) {
    # Keep several recent sessions: the newest file may be the active, still-empty log.
    $recentSerenaLogs = Get-ChildItem $todayDir -Filter "mcp_*.txt" -File |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 5
}
if ($recentSerenaLogs.Count -gt 0) {
    foreach ($log in $recentSerenaLogs) {
        $destination = Join-Path $bundleDir ("serena-" + $log.Name)
        Copy-Item $log.FullName $destination
        $report.Add("Serena server log: $destination (bytes=$($log.Length))")
    }
}
else {
    $report.Add("Serena server log: no log files found for today at $todayDir")
}

$report.Add("")
$report.Add("Note: MCP host archive is redacted by tunnel-client before export.")
$report.Add("The archive reflects the tunnel-client in-memory log buffer at capture time.")
$report.Add("It cannot contain failures that occur entirely upstream in the ChatGPT host before a request reaches this tunnel.")
$report | Out-File (Join-Path $bundleDir "diagnostic-summary.txt") -Encoding utf8

Write-Host "MCP diagnostics saved to: $bundleDir"
Get-Content (Join-Path $bundleDir "diagnostic-summary.txt")
