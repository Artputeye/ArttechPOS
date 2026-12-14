@echo off
setlocal
set "INSTALLER=%~dp0..\..\dist\ArttechPOS-Network-Agent-Setup.exe"
if not exist "%INSTALLER%" (
  echo Installer EXE was not found.
  echo Build it first with deploy\network\build-network-agent-installer.ps1
  pause
  exit /b 1
)
start "" "%INSTALLER%"
endlocal
