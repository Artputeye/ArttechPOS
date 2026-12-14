@echo off
set "LOG=%TEMP%\arttechpos-cargo-check.log"
cargo check --workspace > "%LOG%" 2>&1
set "RESULT=%ERRORLEVEL%"
type "%LOG%"
exit /b %RESULT%
