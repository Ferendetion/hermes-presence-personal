param(
    [string]$HermesHome = $(if ($env:HERMES_HOME) { $env:HERMES_HOME } else { Join-Path $env:LOCALAPPDATA "hermes" })
)

$ErrorActionPreference = "Stop"

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$SourceDir = Join-Path $RepoRoot "integrations\gateway-hook"
$TargetDir = Join-Path $HermesHome "hooks\hermes-presence-gateway"

Write-Host "=== Hermes Presence Gateway Hook Installer ===" -ForegroundColor Cyan
Write-Host ""
Write-Host "Source : $SourceDir"
Write-Host "Target : $TargetDir"
Write-Host ""
Write-Host "SECURITY NOTICE:" -ForegroundColor Red
Write-Host " - Hermes Gateway Hooks execute inside the Gateway process WITHOUT a sandbox."
Write-Host " - Gateway Hooks ONLY fire during Gateway sessions (Telegram, Discord, etc.),"
Write-Host "   NOT in CLI sessions. Prefer install-hermes-plugin.ps1 for both CLI + Gateway."
Write-Host " - This hook writes ONLY sanitized metadata to $HermesHome\presence\live-state.json"
Write-Host "   and ignores message/response text."
Write-Host ""

$confirm = Read-Host "Review complete. Install Gateway Hook into $TargetDir? (y/N)"
if ($confirm -notin @("y", "Y", "yes", "YES")) {
    Write-Host "Installation cancelled. No files were modified." -ForegroundColor Yellow
    exit 0
}

New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
Copy-Item -Path (Join-Path $SourceDir "*") -Destination $TargetDir -Force

Write-Host ""
Write-Host "Installed Gateway Hook to $TargetDir" -ForegroundColor Green
Write-Host "Restart your Hermes Gateway for the hook to take effect."
