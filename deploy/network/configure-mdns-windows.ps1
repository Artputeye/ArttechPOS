[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][ValidatePattern("^(?=.{1,248}\.local$)[a-zA-Z0-9](?:[a-zA-Z0-9.-]*[a-zA-Z0-9])?\.local$")][string]$DomainName,
    [Parameter(Mandatory = $true)][string]$IpAddress,
    [Parameter(Mandatory = $true)][ValidateRange(1,65535)][int]$Port,
    [ValidatePattern('^[a-z0-9][a-z0-9-]{0,31}$')][string]$ProjectId = 'arttechpos'
)
$ErrorActionPreference = "Stop"
$root = Join-Path $env:ProgramData "ArttechPOS"
New-Item -ItemType Directory -Path $root -Force | Out-Null
 $responder = Join-Path $root 'mdns_responder.exe'
if (-not (Test-Path -LiteralPath $responder -PathType Leaf)) { throw 'Bundled mDNS responder executable is missing. Run the Network Agent installer first.' }
$configPath = Join-Path $root "mdns.json"
$records = @()
if (Test-Path -LiteralPath $configPath) {
    $existingConfig = Get-Content -LiteralPath $configPath -Raw | ConvertFrom-Json
    $records = @($existingConfig.records | Where-Object { $_.project_id -ne $ProjectId -and $_.domain -ne $DomainName.ToLowerInvariant() })
}
$records += @{ project_id = $ProjectId; domain = $DomainName.ToLowerInvariant(); ip = $IpAddress; port = $Port }
$config = @{ records = $records } | ConvertTo-Json -Depth 5
[System.IO.File]::WriteAllText($configPath, $config, [System.Text.UTF8Encoding]::new($false))
$action = New-ScheduledTaskAction -Execute $responder
$trigger = New-ScheduledTaskTrigger -AtStartup
$principal = New-ScheduledTaskPrincipal -UserId 'SYSTEM' -LogonType ServiceAccount -RunLevel Highest
$settings = New-ScheduledTaskSettingsSet -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1) -ExecutionTimeLimit ([TimeSpan]::Zero)
Register-ScheduledTask -TaskName 'ArttechPOS-mDNS' -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null
New-NetFirewallRule -DisplayName 'ArttechPOS mDNS UDP 5353' -Name 'ArttechPOS-mDNS-UDP-5353' -Direction Inbound -Action Allow -Protocol UDP -LocalPort 5353 -RemoteAddress LocalSubnet -Profile Any -ErrorAction SilentlyContinue | Out-Null
Stop-ScheduledTask -TaskName 'ArttechPOS-mDNS' -ErrorAction SilentlyContinue
Start-ScheduledTask -TaskName 'ArttechPOS-mDNS'
Write-Host "mDNS responder configured: $DomainName -> $IpAddress"
