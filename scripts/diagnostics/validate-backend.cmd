@echo off
setlocal
set LOG=%TEMP%\arttechpos-backend-validation.log
del "%LOG%" 2>nul
cd /d D:\@Project\ArttechPOS\backend
if errorlevel 1 exit /b 1
cargo fmt --all > "%LOG%" 2>&1
if errorlevel 1 goto failed
cargo test --workspace >> "%LOG%" 2>&1
if errorlevel 1 goto failed
cargo clippy --workspace --all-targets -- -D warnings >> "%LOG%" 2>&1
if errorlevel 1 goto failed
type "%LOG%"
exit /b 0
:failed
set RESULT=%errorlevel%
type "%LOG%"
exit /b %RESULT%
