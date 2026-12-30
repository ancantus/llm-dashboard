<#
.SYNOPSIS
  Runs the LLM dashboard on localhost and exposes it over Tailscale Serve.

.DESCRIPTION
  Starts llm-dashboard.exe in the foreground with the given host-level
  settings, and points `tailscale serve --bg` at it so it is reachable at
  https://<machine>.<tailnet>.ts.net from any tailnet device. Nothing is
  published to the public internet (that would be `tailscale funnel`, which
  you should not use: the dashboard has no auth of its own).

  With -ExposeLlama, the llama-server API is also served over HTTPS on
  port 8443 of the same tailnet name.

  Stop the dashboard with Ctrl+C. The Serve configuration persists across
  reboots; remove it any time with `tailscale serve reset`.

.EXAMPLE
  .\run-tailscale.ps1
  .\run-tailscale.ps1 -ExposeLlama -LlamaHost 127.0.0.1
#>
param(
    [string]$Exe = "$PSScriptRoot\llm-dashboard.exe",
    [string]$Cache = "$HOME\ai\llama.cpp\models",
    [string]$DashboardHost = "127.0.0.1",
    [int]$DashboardPort = 3000,
    [string]$LlamaHost = "0.0.0.0",
    [int]$LlamaPort = 11434,
    [switch]$ExposeLlama
)

$ErrorActionPreference = 'Stop'
$dashboardUrl = "http://${DashboardHost}:$DashboardPort"

function Invoke-TailscaleStatus {
    $oldPreference = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $json = tailscale status --json 2>$null | Out-String
    }
    finally {
        $ErrorActionPreference = $oldPreference
    }
    if ($LASTEXITCODE -ne 0 -or -not $json) { return $null }
    return $json | ConvertFrom-Json
}

function Test-DashboardUp {
    try {
        $health = Invoke-RestMethod -Uri "$dashboardUrl/api/health" -TimeoutSec 2
        return $health.status -eq 'ok'
    }
    catch {
        return $false
    }
}

function Ensure-Serve {
    param(
        [string]$Target,
        [string[]]$PrefixArgs = @()
    )
    $status = tailscale serve status 2>$null | Out-String
    if ($status -match [regex]::Escape($Target)) {
        Write-Host "Serve already configured for $Target"
        return
    }
    Write-Host "Configuring Tailscale Serve for $Target ..."
    tailscale serve --bg @PrefixArgs $Target
    if ($LASTEXITCODE -ne 0) {
        throw "tailscale serve failed for $Target. Run 'tailscale serve status' for details."
    }
}

# --- Resolve the executable -------------------------------------------------
if (-not (Test-Path $Exe) -and (Test-Path '.\llm-dashboard.exe')) {
    $Exe = '.\llm-dashboard.exe'
}
if (-not (Test-Path $Exe)) {
    throw "llm-dashboard.exe not found at '$Exe'. Download the CI artifact or build with 'cargo build --release' and pass -Exe."
}

# --- Tailscale must be installed and up -------------------------------------
if (-not (Get-Command tailscale -ErrorAction SilentlyContinue)) {
    throw "tailscale CLI not found. Install Tailscale from https://tailscale.com/download/windows and sign in."
}
$ts = Invoke-TailscaleStatus
if (-not $ts -or $ts.BackendState -ne 'Running') {
    Write-Host 'Tailscale is not running; starting it (complete sign-in in the browser if prompted)...'
    tailscale up
    if ($LASTEXITCODE -ne 0) { throw 'tailscale up failed.' }
    $ts = Invoke-TailscaleStatus
    if (-not $ts -or $ts.BackendState -ne 'Running') {
        throw 'Tailscale is still not running. Run `tailscale up` manually and retry.'
    }
}
$dnsName = $ts.Self.DNSName.TrimEnd('.')
Write-Host "Tailscale machine: $dnsName"

# --- Point Serve at the dashboard (and optionally llama-server) -------------
Ensure-Serve -Target $dashboardUrl
Write-Host "Dashboard: https://$dnsName/"

if ($ExposeLlama) {
    $llamaUrl = "http://${LlamaHost}:$LlamaPort"
    Ensure-Serve -Target $llamaUrl -PrefixArgs @('--https=8443')
    Write-Host "llama-server API: https://${dnsName}:8443/"
}

# --- Start the dashboard ----------------------------------------------------
if (Test-DashboardUp) {
    Write-Host "Dashboard already responding at $dashboardUrl; not starting another instance."
    exit 0
}

Write-Host "Starting dashboard (Ctrl+C to stop)..."
& $Exe --interface $DashboardHost --port $DashboardPort --llama-host $LlamaHost --llama-port $LlamaPort --llama-cache $Cache
exit $LASTEXITCODE
