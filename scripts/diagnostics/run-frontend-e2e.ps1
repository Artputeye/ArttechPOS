$ErrorActionPreference = "Stop"
$log = Join-Path $env:TEMP "arttechpos-sales-e2e-$PID.log"
$command = 'npm run test:e2e > "' + $log + '" 2>&1'
cmd.exe /d /c $command
$code = $LASTEXITCODE
if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log }
exit $code
