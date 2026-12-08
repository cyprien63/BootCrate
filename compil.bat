@echo off
rem Build Windows distributables:
rem   - portable folder with bootcrate.exe + VC++ runtime DLLs
rem   - portable zip
rem   - MSI (requires WiX Toolset v3: choco install wixtoolset -y)
setlocal enabledelayedexpansion
cd /d "%~dp0"

where cargo >nul 2>nul
if errorlevel 1 (
    echo Cargo introuvable. Installez Rust depuis https://rustup.rs/.
    pause
    exit /b 1
)

for /f "tokens=3" %%v in ('findstr /b "version = " Cargo.toml') do set "VERSION=%%v"
set "VERSION=%VERSION:"=%"
if "%VERSION%"=="" set "VERSION=0.1.0"

echo ▶ cargo build --release
cargo build --release
if errorlevel 1 exit /b 1

echo ▶ Dossier portable + zip
powershell -NoProfile -ExecutionPolicy Bypass -File "packaging\windows\build-portable.ps1" -Version %VERSION%
if errorlevel 1 exit /b 1
set "PORTABLE="
if exist "dist\portable-path.txt" set /p PORTABLE=<"dist\portable-path.txt"
if not defined PORTABLE (
    echo Erreur: chemin du dossier portable introuvable.
    exit /b 1
)

echo ▶ MSI
powershell -NoProfile -ExecutionPolicy Bypass -File "packaging\windows\build-msi.ps1" -PortableDir "%PORTABLE%" -Version %VERSION%
if errorlevel 1 (
    echo.
    echo ⚠ Le MSI n'a pas pu être généré. Installez WiX Toolset v3:
    echo     choco install wixtoolset -y
    echo   Le dossier portable et le zip restent disponibles dans dist\.
)

echo.
echo Artefacts dans dist\ :
dir /b dist
endlocal
