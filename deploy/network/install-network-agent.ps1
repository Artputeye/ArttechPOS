[CmdletBinding()]
param(
    [ValidatePattern('^[a-z0-9][a-z0-9-]{0,31}$')]
    [string]$ProjectId = 'arttechpos',
    [string]$ProjectRoot,
    [string]$PayloadRoot = $PSScriptRoot
)

$ErrorActionPreference = 'Stop'
if ([string]::IsNullOrWhiteSpace($ProjectRoot)) {
    $candidate = Resolve-Path (Join-Path $PSScriptRoot '..\..') -ErrorAction SilentlyContinue
    if ($candidate -and (Test-Path (Join-Path $candidate.Path 'deploy\docker\compose.yaml'))) { $ProjectRoot = $candidate.Path }
}
while ([string]::IsNullOrWhiteSpace($ProjectRoot) -or -not (Test-Path (Join-Path $ProjectRoot 'deploy\docker\compose.yaml'))) {
    $ProjectRoot = Read-Host 'Enter the ArttechPOS project folder (contains deploy\docker\compose.yaml)'
    if ([string]::IsNullOrWhiteSpace($ProjectRoot)) { throw 'ArttechPOS project folder is required.' }
    $ProjectRoot = $ProjectRoot.Trim('"').Trim()
}
$projectRoot = (Resolve-Path -LiteralPath $ProjectRoot).Path
$PayloadRoot = (Resolve-Path -LiteralPath $PayloadRoot).Path
$composeFile = Join-Path $projectRoot 'deploy\docker\compose.yaml'
$envFile = Join-Path $projectRoot 'deploy\docker\production.env'
$programDataRoot = Join-Path $env:ProgramData 'ArttechPOS'

function Set-EnvValue([System.Collections.Generic.List[string]]$Lines, [string]$Name, [string]$Value) {
    $pattern = '^\s*' + [regex]::Escape($Name) + '\s*='
    $found = @($Lines | Where-Object { $_ -match $pattern })
    if ($found.Count -gt 1) { throw "production.env contains duplicate $Name entries." }
    if ($found.Count -eq 1) {
        for ($index = 0; $index -lt $Lines.Count; $index++) {
            if ($Lines[$index] -match $pattern) { $Lines[$index] = "$Name=$Value"; break }
        }
    } else { $Lines.Add("$Name=$Value") }
}
if (-not (Test-Path -LiteralPath $composeFile -PathType Leaf) -or -not (Test-Path -LiteralPath $envFile -PathType Leaf)) {
    throw 'Run this installer from the extracted ArttechPOS project folder. deploy/docker/compose.yaml and production.env must exist.'
}
if (-not ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    $arguments = '-NoProfile -ExecutionPolicy Bypass -File "' + $PSCommandPath + '" -ProjectId "' + $ProjectId + '" -ProjectRoot "' + $projectRoot + '" -PayloadRoot "' + $PayloadRoot + '"'
    $elevated = Start-Process -FilePath 'powershell.exe' -Verb RunAs -ArgumentList $arguments -Wait -PassThru
    if ($elevated.ExitCode -ne 0) { throw "Elevated installer failed with exit code $($elevated.ExitCode)." }
    return
}

$docker = Get-Command docker.exe -ErrorAction SilentlyContinue
if (-not $docker) { throw 'Docker CLI was not found. Install and start Docker Engine before installing the Network Agent.' }
$mdnsExecutable = Join-Path $PayloadRoot 'mdns_responder.exe'
if (-not (Test-Path -LiteralPath $mdnsExecutable -PathType Leaf)) { throw 'Bundled mDNS responder executable is missing. Rebuild the installer package.' }

New-Item -ItemType Directory -Path $programDataRoot -Force | Out-Null
Copy-Item -LiteralPath $mdnsExecutable -Destination (Join-Path $programDataRoot 'mdns_responder.exe') -Force
Copy-Item -LiteralPath (Join-Path $PayloadRoot 'network-agent.ps1') -Destination (Join-Path $programDataRoot 'network-agent.ps1') -Force
Copy-Item -LiteralPath (Join-Path $PayloadRoot 'configure-mdns-windows.ps1') -Destination (Join-Path $programDataRoot 'configure-mdns-windows.ps1') -Force
Copy-Item -LiteralPath (Join-Path $PayloadRoot 'restart-app-after-network.ps1') -Destination (Join-Path $programDataRoot 'restart-app-after-network.ps1') -Force

$random = New-Object byte[] 32
$rng = [Security.Cryptography.RandomNumberGenerator]::Create()
try { $rng.GetBytes($random) } finally { $rng.Dispose() }
$token = ([BitConverter]::ToString($random)).Replace('-', '').ToLowerInvariant()
$agentConfigPath = Join-Path $programDataRoot 'network-agent.json'
$projects = @{}
if (Test-Path -LiteralPath $agentConfigPath) {
    $existingConfig = Get-Content -LiteralPath $agentConfigPath -Raw | ConvertFrom-Json
    foreach ($property in $existingConfig.projects.PSObject.Properties) {
        $projects[$property.Name] = $property.Value
    }
}
$projects[$ProjectId] = @{ project_root = $projectRoot; token = $token }
$config = @{ projects = $projects } | ConvertTo-Json -Depth 5
[System.IO.File]::WriteAllText($agentConfigPath, $config, [System.Text.UTF8Encoding]::new($false))

$lines = [System.Collections.Generic.List[string]]::new()
Get-Content -LiteralPath $envFile | ForEach-Object { $lines.Add($_) }
Set-EnvValue -Lines $lines -Name 'NETWORK_AGENT_URL' -Value 'http://host.docker.internal:8765'
Set-EnvValue -Lines $lines -Name 'NETWORK_AGENT_TOKEN' -Value $token
$tempEnv = "$envFile.network-agent.tmp"
[System.IO.File]::WriteAllLines($tempEnv, $lines.ToArray(), [System.Text.UTF8Encoding]::new($false))
Move-Item -LiteralPath $tempEnv -Destination $envFile -Force

$url = 'http://+:8765/'
& netsh.exe http delete urlacl "url=$url" 2>$null | Out-Null
& netsh.exe http add urlacl "url=$url" 'user="NT AUTHORITY\SYSTEM"' | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Could not reserve the Network Agent HTTP endpoint.' }

& icacls.exe $programDataRoot /inheritance:r /grant:r 'SYSTEM:(OI)(CI)F' 'Administrators:(OI)(CI)F' | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Could not restrict Network Agent configuration permissions.' }

$firewallName = 'ArttechPOS-Network-Agent-TCP-8765'
Get-NetFirewallRule -Name $firewallName -ErrorAction SilentlyContinue | Remove-NetFirewallRule
New-NetFirewallRule -Name $firewallName -DisplayName 'ArttechPOS Network Agent (Docker host bridge)' -Direction Inbound -Action Allow -Protocol TCP -LocalPort 8765 -RemoteAddress @('LocalSubnet','172.16.0.0/12','10.0.0.0/8','192.168.0.0/16') -Profile Any | Out-Null

$action = New-ScheduledTaskAction -Execute (Join-Path $env:SystemRoot 'System32\WindowsPowerShell\v1.0\powershell.exe') -Argument ('-NoProfile -ExecutionPolicy Bypass -File "' + (Join-Path $programDataRoot 'network-agent.ps1') + '"')
$trigger = New-ScheduledTaskTrigger -AtStartup
$principal = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -RestartCount 5 -RestartInterval (New-TimeSpan -Minutes 1) -ExecutionTimeLimit ([TimeSpan]::Zero)
Register-ScheduledTask -TaskName 'ArttechPOS-Network-Agent' -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null
Stop-ScheduledTask -TaskName 'ArttechPOS-Network-Agent' -ErrorAction SilentlyContinue
Start-ScheduledTask -TaskName 'ArttechPOS-Network-Agent'
$agentReady = $false
for ($attempt = 0; $attempt -lt 10; $attempt++) {
    try {
        $health = Invoke-RestMethod -Uri 'http://127.0.0.1:8765/health' -TimeoutSec 2
        if ($health.success) { $agentReady = $true; break }
    } catch {}
    Start-Sleep -Seconds 1
}
if (-not $agentReady) { throw 'Network Agent did not become ready. Check C:\ProgramData\ArttechPOS\network-agent.log and the scheduled task.' }

Push-Location (Join-Path $projectRoot 'deploy\docker')
try {
    & $docker.Source compose --env-file production.env -f compose.yaml config --quiet
    if ($LASTEXITCODE -ne 0) { throw 'Docker Compose configuration validation failed.' }
    & $docker.Source compose --env-file production.env -f compose.yaml up -d --no-deps app
    if ($LASTEXITCODE -ne 0) { throw "Could not recreate the ArttechPOS app container (docker exit code $LASTEXITCODE)." }
} finally { Pop-Location }

Write-Host ''
Write-Host 'ArttechPOS Network Agent installed successfully.' -ForegroundColor Green
Write-Host 'The app container was recreated to load its private Agent token.'
Write-Host 'Open Settings > Network to deploy the Virtual IP and mDNS hostname.'
Write-Host 'No token or database credentials are displayed.'
