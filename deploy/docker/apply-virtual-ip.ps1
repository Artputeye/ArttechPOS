[CmdletBinding(SupportsShouldProcess = $true, ConfirmImpact = 'High')]
param(
    [Parameter(Mandatory = $true)]
    [ValidatePattern('^(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)$')]
    [string]$IpAddress,

    [Parameter(Mandatory = $true)]
    [ValidateRange(1, 65535)]
    [int]$Port,

    [Parameter(Mandatory = $true)]
    [ValidatePattern('^(?=.{1,248}\.local$)[a-zA-Z0-9](?:[a-zA-Z0-9.-]*[a-zA-Z0-9])?\.local$')]
    [string]$DomainName,

    [ValidatePattern('^[a-z0-9][a-z0-9-]{0,31}$')]
    [string]$ProjectId = 'arttechpos',

    [switch]$DeferContainerRestart
)

$ErrorActionPreference = 'Stop'
$composeFile = Join-Path $PSScriptRoot 'compose.yaml'
$envFile = Join-Path $PSScriptRoot 'production.env'
$firewallRuleName = "ArttechPOS-Web-$IpAddress-$Port"
$createdAddress = $false
$createdFirewallRule = $false
$backup = $null
$tempFile = "$envFile.tmp"

function Convert-IPv4ToUInt32([string]$Address) {
    $bytes = [System.Net.IPAddress]::Parse($Address).GetAddressBytes()
    [array]::Reverse($bytes)
    return [BitConverter]::ToUInt32($bytes, 0)
}

function Set-EnvValue([System.Collections.Generic.List[string]]$Lines, [string]$Name, [string]$Value) {
    $pattern = '^\s*' + [regex]::Escape($Name) + '\s*='
    $found = @($Lines | Where-Object { $_ -match $pattern })
    if ($found.Count -gt 1) { throw "production.env contains duplicate $Name entries; resolve them manually." }
    $newLine = "$Name=$Value"
    if ($found.Count -eq 1) {
        for ($index = 0; $index -lt $Lines.Count; $index++) {
            if ($Lines[$index] -match $pattern) { $Lines[$index] = $newLine; break }
        }
    } else {
        $Lines.Add($newLine)
    }
}

if (-not (Test-Path -LiteralPath $composeFile -PathType Leaf)) { throw "Compose file not found: $composeFile" }
if (-not (Test-Path -LiteralPath $envFile -PathType Leaf)) { throw "production.env not found: $envFile" }
if (-not ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'Run PowerShell as Administrator. No network or Docker settings were changed.'
}

$target = [System.Net.IPAddress]::Parse($IpAddress)
if ($target.AddressFamily -ne [System.Net.Sockets.AddressFamily]::InterNetwork) { throw 'Only IPv4 addresses are supported.' }

$defaultRoute = Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction Stop |
    Sort-Object RouteMetric, InterfaceMetric |
    Select-Object -First 1
if (-not $defaultRoute) { throw 'No active default network route was found.' }

$adapter = Get-NetIPConfiguration -InterfaceIndex $defaultRoute.InterfaceIndex -ErrorAction Stop
$primaryAddress = $adapter.IPv4Address | Where-Object { $_.IPAddress -notlike '169.254.*' } | Select-Object -First 1
if (-not $primaryAddress) { throw "No usable IPv4 address was found on adapter $($adapter.InterfaceAlias)." }

$prefixLength = [int]$primaryAddress.PrefixLength
$mask = if ($prefixLength -eq 0) { [uint32]0 } else { [uint32]([uint64]0xFFFFFFFF -shl (32 - $prefixLength)) }
$targetNumber = Convert-IPv4ToUInt32 $IpAddress
$serverNumber = Convert-IPv4ToUInt32 $primaryAddress.IPAddress
if (($targetNumber -band $mask) -ne ($serverNumber -band $mask)) {
    throw "The requested IP is not in the active LAN subnet ($($primaryAddress.IPAddress)/$prefixLength on $($adapter.InterfaceAlias))."
}
$hostMask = [uint32]([uint64]0xFFFFFFFF -bxor $mask)
$hostPart = [uint32]($targetNumber -band $hostMask)
if ($hostPart -eq 0 -or $hostPart -eq $hostMask) {
    throw 'The requested IP is the subnet network or broadcast address.'
}

$existing = Get-NetIPAddress -AddressFamily IPv4 -IPAddress $IpAddress -ErrorAction SilentlyContinue
if ($existing) { throw "IP $IpAddress is already configured on interface $($existing.InterfaceAlias). Choose an unused address." }

$neighbor = Get-NetNeighbor -AddressFamily IPv4 -IPAddress $IpAddress -ErrorAction SilentlyContinue |
    Where-Object { $_.State -in @('Reachable', 'Stale', 'Delay', 'Probe') } |
    Select-Object -First 1
if ($neighbor) { throw "IP $IpAddress already appears in the local neighbor table (MAC $($neighbor.LinkLayerAddress)). Choose another IP." }

$lines = [System.Collections.Generic.List[string]]::new()
Get-Content -LiteralPath $envFile | ForEach-Object { $lines.Add($_) }
Set-EnvValue -Lines $lines -Name 'HOST_IP' -Value $IpAddress
Set-EnvValue -Lines $lines -Name 'HOST_PORT' -Value $Port

$action = "Add $IpAddress/$prefixLength to $($adapter.InterfaceAlias), allow TCP $Port from the local subnet, bind ArttechPOS Docker to that IP and recreate only the app container"
if (-not $PSCmdlet.ShouldProcess($action, 'Apply ArttechPOS Virtual IP')) { return }

try {
    New-NetIPAddress -InterfaceIndex $defaultRoute.InterfaceIndex -IPAddress $IpAddress -PrefixLength $prefixLength -SkipAsSource $true | Out-Null
    $createdAddress = $true

    New-NetFirewallRule -DisplayName $firewallRuleName -Name $firewallRuleName -Direction Inbound -Action Allow -Protocol TCP -LocalAddress $IpAddress -LocalPort $Port -RemoteAddress LocalSubnet -Profile Any | Out-Null
    $createdFirewallRule = $true

    $backup = "$envFile.backup-$(Get-Date -Format 'yyyyMMdd-HHmmss')"
    Copy-Item -LiteralPath $envFile -Destination $backup
    [System.IO.File]::WriteAllLines($tempFile, $lines.ToArray(), [System.Text.UTF8Encoding]::new($false))
    Move-Item -LiteralPath $tempFile -Destination $envFile -Force

    if (-not $DeferContainerRestart) {
        Push-Location $PSScriptRoot
        try {
            & docker compose --env-file production.env -f compose.yaml up -d --no-deps app
            if ($LASTEXITCODE -ne 0) { throw "docker compose failed with exit code $LASTEXITCODE" }
        } finally {
            Pop-Location
        }
    }

    & (Join-Path $PSScriptRoot "..\network\configure-mdns-windows.ps1") -DomainName $DomainName -IpAddress $IpAddress -Port $Port -ProjectId $ProjectId
    if ($DeferContainerRestart) {
        $projectRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
        $restartScript = Join-Path $PSScriptRoot "..\network\restart-app-after-network.ps1"
        if (-not (Test-Path -LiteralPath $restartScript -PathType Leaf)) { throw "Deferred Docker restart script not found: $restartScript" }
        $restartArgs = '-NoProfile -ExecutionPolicy Bypass -File "' + $restartScript + '" -ProjectRoot "' + $projectRoot + '"'
        Start-Process -FilePath 'powershell.exe' -ArgumentList $restartArgs -WindowStyle Hidden
        Write-Host "Docker app restart queued. The current browser connection may be interrupted briefly."
    }

    Write-Host "ArttechPOS Virtual IP: $IpAddress"
    Write-Host ('ArttechPOS URL: http://{0}:{1}' -f $IpAddress, $Port)
    Write-Host "mDNS hostname: $DomainName -> $IpAddress"
    Write-Host "Adapter: $($adapter.InterfaceAlias); subnet prefix: /$prefixLength"
    Write-Host "Backup: $backup"
} catch {
    if ($backup -and (Test-Path -LiteralPath $backup)) {
        Copy-Item -LiteralPath $backup -Destination $envFile -Force
        Push-Location $PSScriptRoot
        try {
            & docker compose --env-file production.env -f compose.yaml up -d --no-deps app
            if ($LASTEXITCODE -ne 0) { Write-Warning 'Docker app rollback failed; inspect the previous configuration manually.' }
        } finally {
            Pop-Location
        }
    }
    if ($createdFirewallRule) { Remove-NetFirewallRule -Name $firewallRuleName -ErrorAction SilentlyContinue }
    if ($createdAddress) { Remove-NetIPAddress -InterfaceIndex $defaultRoute.InterfaceIndex -IPAddress $IpAddress -Confirm:$false -ErrorAction SilentlyContinue }
    if (Test-Path -LiteralPath $tempFile) { Remove-Item -LiteralPath $tempFile -Force }
    throw
}
