@echo off
setlocal enabledelayedexpansion

cd /d "%~dp0\.."

echo === Hermes Presence Personal - Windows Setup ===
echo.

where node >nul 2>&1
if errorlevel 1 (
    echo [ERROR] Node.js is not installed or not in PATH.
    echo Install Node.js 22.5+ LTS from https://nodejs.org/
    exit /b 1
)

echo [1/4] Installing npm dependencies...
call npm install
if errorlevel 1 (
    echo [ERROR] npm install failed.
    exit /b 1
)

echo [2/4] Building TypeScript...
call npm run build
if errorlevel 1 (
    echo [ERROR] TypeScript build failed.
    exit /b 1
)

if not exist ".env" (
    echo [3/4] Creating .env from .env.example...
    copy ".env.example" ".env" >nul
    echo       Edit .env and set your DISCORD_CLIENT_ID before running npm start.
) else (
    echo [3/4] .env already exists, keeping your current configuration.
)

echo [4/4] Running single-shot dry-run verification...
node dist/index.js --dry-run --once
if errorlevel 1 (
    echo [ERROR] Dry-run verification failed.
    exit /b 1
)

echo.
echo Setup complete!
echo - Set DISCORD_CLIENT_ID in .env
echo - Run: npm start
echo - Optional: run scripts\install-hermes-plugin.ps1 to enable live CLI+Gateway events
exit /b 0
