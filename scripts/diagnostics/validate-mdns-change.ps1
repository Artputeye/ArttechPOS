$ErrorActionPreference = "Continue"
$parseErrors = $null
[System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path "deploy\docker\apply-virtual-ip.ps1"), [ref]$null, [ref]$parseErrors) | Out-Null
if ($parseErrors.Count) { throw ($parseErrors | Out-String) }
$parseErrors = $null
[System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path "deploy\network\configure-mdns-windows.ps1"), [ref]$null, [ref]$parseErrors) | Out-Null
if ($parseErrors.Count) { throw ($parseErrors | Out-String) }
foreach ($script in @("deploy\network\network-agent.ps1", "deploy\network\install-network-agent.ps1", "deploy\network\restart-app-after-network.ps1")) {
    $parseErrors = $null
    [System.Management.Automation.Language.Parser]::ParseFile((Resolve-Path $script), [ref]$null, [ref]$parseErrors) | Out-Null
    if ($parseErrors.Count) { throw ($parseErrors | Out-String) }
}
$python = Get-Command python.exe -ErrorAction SilentlyContinue
if ($python) {
    & $python.Source -c "import ast,pathlib,sys; [ast.parse(pathlib.Path(p).read_text(encoding='utf-8'), filename=p) for p in sys.argv[1:]]" deploy\network\mdns_responder.py deploy\network\network-agent-linux.py
    if ($LASTEXITCODE -ne 0) { throw "Python syntax check failed" }
} else {
    Write-Output "Python not installed in validation environment; skipped Python syntax checks"
}
$bash = Get-Command bash.exe -ErrorAction SilentlyContinue
if (-not $bash) { $bash = Get-Command bash -ErrorAction SilentlyContinue }
$bashAvailable = $false
if ($bash) {
    & $bash.Source --version 2>$null | Out-Null
    $bashAvailable = ($LASTEXITCODE -eq 0)
}
if ($bashAvailable) {
    foreach ($script in @("deploy/network/install-network-agent-linux.sh", "deploy/network/apply-virtual-ip-linux.sh", "deploy/network/configure-mdns-linux.sh")) {
        & $bash.Source -n $script
        if ($LASTEXITCODE -ne 0) { throw "Bash syntax check failed: $script" }
    }
} else {
    Write-Output "A working Bash runtime is not available in this validation environment; skipped Linux shell syntax checks"
}
Push-Location frontend
try {
    npm run typecheck 2>$null
    if ($LASTEXITCODE -ne 0) { throw "Frontend typecheck failed" }
    npm run lint 2>$null
    if ($LASTEXITCODE -ne 0) { throw "Frontend lint failed" }
    npm run build 2>$null
    if ($LASTEXITCODE -ne 0) { throw "Frontend build failed" }
} finally {
    Pop-Location
}
