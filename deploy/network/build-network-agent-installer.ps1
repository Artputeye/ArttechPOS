param(
    [string]$OutputDirectory = (Join-Path (Split-Path $PSScriptRoot -Parent | Split-Path -Parent) 'dist')
)

$ErrorActionPreference = 'Stop'
$networkRoot = $PSScriptRoot
$python = (Get-Command python.exe -ErrorAction Stop).Source
$csc = Join-Path $env:WINDIR 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
if (-not (Test-Path -LiteralPath $csc -PathType Leaf)) { throw '.NET Framework C# compiler (csc.exe) is required on the build machine.' }
New-Item -ItemType Directory -Path $OutputDirectory -Force | Out-Null

$buildRoot = Join-Path $env:TEMP ('ArttechPOSNetworkAgent-' + [guid]::NewGuid().ToString('N'))
$stage = Join-Path $buildRoot 'payload'
$work = Join-Path $buildRoot 'pyinstaller'
$completed = $false
New-Item -ItemType Directory -Path $stage,$work -Force | Out-Null
try {
    & $python -m pip install --disable-pip-version-check pyinstaller -r (Join-Path $networkRoot 'requirements.txt')
    if ($LASTEXITCODE -ne 0) { throw "Build dependency installation failed with exit code $LASTEXITCODE." }
    & $python -m PyInstaller --clean --noconfirm --onefile --name mdns_responder --distpath $stage --workpath $work --specpath $buildRoot --collect-all zeroconf --collect-all ifaddr (Join-Path $networkRoot 'mdns_responder.py')
    if ($LASTEXITCODE -ne 0) { throw "PyInstaller failed with exit code $LASTEXITCODE." }

    $files = @('install-network-agent.ps1','network-agent.ps1','configure-mdns-windows.ps1','restart-app-after-network.ps1','mdns_responder.exe')
    foreach ($file in $files) {
        if ($file -ne 'mdns_responder.exe') { Copy-Item -LiteralPath (Join-Path $networkRoot $file) -Destination (Join-Path $stage $file) -Force }
    }

    $target = Join-Path $OutputDirectory 'ArttechPOS-Network-Agent-Setup.exe'
    Remove-Item -LiteralPath $target -Force -ErrorAction SilentlyContinue
    $compilerArgs = @('/nologo','/target:exe','/platform:anycpu','/optimize+',('/out:' + $target))
    foreach ($file in $files) {
        $payloadPath = Join-Path $stage $file
        $compilerArgs += ('/resource:' + $payloadPath + ',payload.' + $file)
    }
    $compilerArgs += (Join-Path $networkRoot 'installer-bootstrapper.cs')
    & $csc @compilerArgs
    if ($LASTEXITCODE -ne 0) { throw "C# installer bootstrapper compilation failed with exit code $LASTEXITCODE." }
    if (-not (Test-Path -LiteralPath $target -PathType Leaf)) { throw 'C# compiler did not create the installer EXE.' }

    & $target --verify-payload
    if ($LASTEXITCODE -ne 0) { throw "Embedded installer payload verification failed with exit code $LASTEXITCODE." }

    $fileInfo = Get-Item -LiteralPath $target
    $hash = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash
    Write-Output ('Installer: {0}' -f $fileInfo.FullName)
    Write-Output ('SizeBytes: {0}' -f $fileInfo.Length)
    Write-Output ('SHA256: {0}' -f $hash)
    $completed = $true
} finally {
    if ($completed) { Remove-Item -LiteralPath $buildRoot -Recurse -Force -ErrorAction SilentlyContinue }
    else { Write-Warning ('Build artifacts preserved for diagnosis: ' + $buildRoot) }
}
