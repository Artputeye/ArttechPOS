$ErrorActionPreference = 'Stop'
$root = 'D:\@Project\ArttechPOS'
Set-Location -LiteralPath $root
$cargo = (Get-Command cargo.exe -ErrorAction Stop).Source
$steps = @(
    @{ Name = 'fmt'; Args = @('fmt', '--all') },
    @{ Name = 'test'; Args = @('test', '--workspace') },
    @{ Name = 'clippy'; Args = @('clippy', '--workspace', '--all-targets', '--', '-D', 'warnings') }
)
foreach ($step in $steps) {
    $stdout = Join-Path $env:TEMP ("arttechpos-auth-" + $step.Name + ".out")
    $stderr = Join-Path $env:TEMP ("arttechpos-auth-" + $step.Name + ".err")
    Remove-Item $stdout,$stderr -Force -ErrorAction SilentlyContinue
    $process = Start-Process -FilePath $cargo -ArgumentList $step.Args -WorkingDirectory $root -Wait -PassThru -NoNewWindow -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    Write-Output ("=== " + $step.Name + " (exit " + $process.ExitCode + ") ===")
    if (Test-Path $stdout) { Get-Content $stdout }
    if (Test-Path $stderr) { Get-Content $stderr }
    if ($process.ExitCode -ne 0) { exit $process.ExitCode }
}
