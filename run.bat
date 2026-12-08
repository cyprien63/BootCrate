@echo off
rem Launch BootCrate without a manual build step.
rem - Uses target\release\bootcrate.exe when present.
rem - Otherwise builds it with Cargo, then launches it.
setlocal
cd /d "%~dp0"

if exist "target\release\bootcrate.exe" (
    start "" "target\release\bootcrate.exe" %*
    exit /b 0
)

where cargo >nul 2>nul
if errorlevel 1 (
    echo Cargo introuvable. Installez Rust depuis https://rustup.rs/ ou utilisez un binaire deja compile.
    pause
    exit /b 1
)

cargo run --release -- %*
