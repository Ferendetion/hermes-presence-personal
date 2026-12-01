param(
    [string]$HermesHome = $(if ($env:HERMES_HOME) { $env:HERMES_HOME } else { Join-Path $env:LOCALAPPDATA "hermes" })
)

$ErrorActionPreference = "Stop"

$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$SourceDir = Join-Path $RepoRoot "integrations\hermes-plugin"
$TargetDir = Join-Path $HermesHome "plugins\hermes-presence"

Write-Host "=== Hermes Presence Official Plugin Installer ===" -ForegroundColor Cyan
Write-Host ""
Write-Host "Source : $SourceDir"
Write-Host "Target : $TargetDir"
Write-Host ""
Write-Host "Permissions & Scope:" -ForegroundColor Yellow
Write-Host " - Runs inside Hermes CLI and Gateway processes via ctx.register_hook()"
Write-Host " - Subscribes to: on_session_start, pre_api_request, pre_tool_call,"
Write-Host "   post_tool_call, api_request_error, on_session_end, on_session_finalize,"
Write-Host "   on_session_reset, agent_loop_stopped"
Write-Host " - Writes ONLY sanitized metadata (activity, model, provider, toolName,"
Write-Host "   timestamps) to $HermesHome\presence\live-state.json"
Write-Host " - NEVER records prompts, responses, tool arguments, outputs, or secrets."
Write-Host ""

$confirm = Read-Host "Install this plugin into your active Hermes configuration? (y/N)"
if ($confirm -notin @("y", "Y", "yes", "YES")) {
    Write-Host "Installation cancelled. No files were modified." -ForegroundColor Yellow
    exit 0
}

New-Item -ItemType Directory -Force -Path $TargetDir | Out-Null
Copy-Item -Path (Join-Path $SourceDir "*") -Destination $TargetDir -Force

$autostart = Read-Host "Auto-start Discord RPC companion in the background whenever Hermes opens? (Y/n)"
if ($autostart -in @("", "y", "Y", "yes", "YES")) {
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [System.IO.File]::WriteAllText((Join-Path $TargetDir "companion-path.txt"), $RepoRoot.Path, $utf8NoBom)
    Write-Host "Auto-start enabled (saved companion path to companion-path.txt)." -ForegroundColor Green
}

Write-Host ""
Write-Host "Installed plugin to $TargetDir" -ForegroundColor Green

$hermesCmd = Get-Command hermes -ErrorAction SilentlyContinue
if ($hermesCmd) {
    Write-Host "Enabling plugin in Hermes..." -ForegroundColor Cyan
    & hermes plugins enable hermes-presence
} else {
    Write-Host "Run 'hermes plugins enable hermes-presence' to activate the plugin." -ForegroundColor Yellow
}

Write-Host "Restart Hermes CLI or Gateway for the plugin to take effect."
