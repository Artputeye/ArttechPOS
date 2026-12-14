[CmdletBinding()]
param()
$ErrorActionPreference = "Stop"
$log = Join-Path $env:TEMP "arttechpos-clippy-$PID.log"
$command = 'cargo clippy --quiet --workspace --all-targets -- -D warnings > "' + $log + '" 2>&1'
cmd.exe /d /c $command
$exitCode = $LASTEXITCODE
if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log }
exit $exitCode
