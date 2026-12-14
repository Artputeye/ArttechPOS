$ErrorActionPreference = "Stop"
$paths = @("/health/live","/health/ready","/","/settings/network","/pos","/customer-display","/back-office","/settings/users","/settings/inventory")
foreach ($path in $paths) {
    $response = Invoke-WebRequest -UseBasicParsing -Uri ("http://localhost:18080" + $path) -TimeoutSec 10
    Write-Output ($path + " " + [int]$response.StatusCode)
    if ([int]$response.StatusCode -ne 200) { throw "Unexpected HTTP status for $path" }
}
