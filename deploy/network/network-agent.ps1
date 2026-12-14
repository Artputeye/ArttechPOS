$ErrorActionPreference = 'Stop'
$configPath = Join-Path $env:ProgramData 'ArttechPOS\network-agent.json'
$logPath = Join-Path $env:ProgramData 'ArttechPOS\network-agent.log'
$config = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
$listener = [System.Net.HttpListener]::new()
$listener.Prefixes.Add('http://+:8765/')
$listener.Start()

function Write-AgentLog([string]$Message) {
    Add-Content -LiteralPath $logPath -Value ('{0:u} {1}' -f (Get-Date), $Message)
}
function Send-Json($Context, [int]$Status, $Body) {
    $bytes = [Text.Encoding]::UTF8.GetBytes(($Body | ConvertTo-Json -Depth 5 -Compress))
    $Context.Response.StatusCode = $Status
    $Context.Response.ContentType = 'application/json; charset=utf-8'
    $Context.Response.ContentLength64 = $bytes.Length
    $Context.Response.OutputStream.Write($bytes, 0, $bytes.Length)
    $Context.Response.Close()
}
function Test-Token([string]$Presented, [string]$Expected) {
    if ([string]::IsNullOrWhiteSpace($Presented) -or $Presented.Length -ne $Expected.Length) { return $false }
    $a = [Text.Encoding]::UTF8.GetBytes($Presented)
    $b = [Text.Encoding]::UTF8.GetBytes($Expected)
    $diff = 0
    for ($i = 0; $i -lt $a.Length; $i++) { $diff = $diff -bor ($a[$i] -bxor $b[$i]) }
    return $diff -eq 0
}
function Test-DeployInput($InputObject) {
    $parsed = $null
    if (-not [System.Net.IPAddress]::TryParse([string]$InputObject.ip_address, [ref]$parsed)) { return $false }
    if ($parsed.AddressFamily -ne [System.Net.Sockets.AddressFamily]::InterNetwork) { return $false }
    $parts = ([string]$InputObject.ip_address).Split('.')
    if ($parts.Count -ne 4 -or [int]$parts[0] -lt 1 -or [int]$parts[0] -gt 223 -or [int]$parts[3] -lt 1 -or [int]$parts[3] -gt 255) { return $false }
    if ([int]$InputObject.port -lt 1 -or [int]$InputObject.port -gt 65535) { return $false }
    $name = ([string]$InputObject.hostname).ToLowerInvariant()
    if ($name.Length -gt 253 -or -not $name.EndsWith('.local')) { return $false }
    foreach ($label in $name.Split('.')) {
        if ($label.Length -lt 1 -or $label.Length -gt 63 -or $label -notmatch '^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$') { return $false }
    }
    return $true
}

Write-AgentLog 'Network Agent started.'
try {
    while ($listener.IsListening) {
        $context = $listener.GetContext()
        try {
            if ($context.Request.HttpMethod -eq 'GET' -and $context.Request.Url.AbsolutePath -eq '/health') {
                Send-Json $context 200 @{ success = $true; message = 'Network Agent is running'; output = $null }
                continue
            }
            if ($context.Request.HttpMethod -ne 'POST' -or $context.Request.Url.AbsolutePath -ne '/deploy') {
                Send-Json $context 404 @{ success = $false; message = 'Not found'; output = $null }
                continue
            }
            if ($context.Request.ContentLength64 -gt 4096) {
                Send-Json $context 413 @{ success = $false; message = 'Request too large'; output = $null }
                continue
            }
            $reader = [IO.StreamReader]::new($context.Request.InputStream, $context.Request.ContentEncoding)
            try { $payload = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
            $projectId = [string]$payload.project_id
            if ($projectId -notmatch '^[a-z0-9][a-z0-9-]{0,31}$') {
                Send-Json $context 400 @{ success = $false; message = 'Invalid project identifier'; output = $null }
                continue
            }
            $projectConfigProperty = $config.projects.PSObject.Properties[$projectId]
            if (-not $projectConfigProperty) {
                Send-Json $context 404 @{ success = $false; message = 'Project is not registered with this Network Agent'; output = $null }
                continue
            }
            $projectConfig = $projectConfigProperty.Value
            $authorization = $context.Request.Headers['Authorization']
            $presented = if ($authorization -match '^Bearer (.+)$') { $Matches[1] } else { '' }
            if (-not (Test-Token $presented ([string]$projectConfig.token))) {
                Send-Json $context 401 @{ success = $false; message = 'Unauthorized'; output = $null }
                continue
            }
            if (-not (Test-DeployInput $payload)) {
                Send-Json $context 400 @{ success = $false; message = 'Invalid deployment settings'; output = $null }
                continue
            }
            $projectRoot = [string]$projectConfig.project_root
            $scriptPath = Join-Path $projectRoot 'deploy\docker\apply-virtual-ip.ps1'
            if (-not (Test-Path -LiteralPath $scriptPath -PathType Leaf)) {
                Send-Json $context 503 @{ success = $false; message = 'ArttechPOS deployment script was not found'; output = $null }
                continue
            }
            $arguments = @('-NoProfile','-ExecutionPolicy','Bypass','-File',('"' + $scriptPath + '"'),
                '-IpAddress',([string]$payload.ip_address),'-Port',([string]$payload.port),
                '-DomainName',([string]$payload.hostname),'-ProjectId',$projectId,'-DeferContainerRestart','-Confirm:$false')
            $start = [Diagnostics.ProcessStartInfo]::new()
            $start.FileName = (Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe')
            $start.Arguments = $arguments -join ' '
            $start.WorkingDirectory = $projectRoot
            $start.UseShellExecute = $false
            $start.CreateNoWindow = $true
            $start.RedirectStandardOutput = $true
            $start.RedirectStandardError = $true
            $process = [Diagnostics.Process]::new()
            $process.StartInfo = $start
            [void]$process.Start()
            $stdoutTask = $process.StandardOutput.ReadToEndAsync()
            $stderrTask = $process.StandardError.ReadToEndAsync()
            if (-not $process.WaitForExit(210000)) {
                try { $process.Kill() } catch {}
                Send-Json $context 504 @{ success = $false; message = 'Network deployment timed out'; output = $null }
                continue
            }
            $output = $stdoutTask.Result
            $errors = $stderrTask.Result
            $combined = ($output + [Environment]::NewLine + $errors).Trim()
            if ($process.ExitCode -eq 0) {
                Write-AgentLog ('Deployment succeeded for {0}: {1} / {2}' -f $projectId, $payload.ip_address, $payload.hostname)
                Send-Json $context 200 @{ success = $true; message = 'Network settings deployed successfully'; output = $combined }
            } else {
                Write-AgentLog ('Deployment failed for {0} with exit code {1}: {2}' -f $projectId, $process.ExitCode, $combined)
                Send-Json $context 500 @{ success = $false; message = ('Deployment failed (exit code {0})' -f $process.ExitCode); output = $combined }
            }
        } catch {
            Write-AgentLog ('Request failed: ' + $_.Exception.Message)
            try { Send-Json $context 500 @{ success = $false; message = 'Network Agent request failed'; output = $_.Exception.Message } } catch {}
        }
    }
} finally {
    $listener.Stop()
    $listener.Close()
    Write-AgentLog 'Network Agent stopped.'
}
