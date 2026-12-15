<#
.SYNOPSIS
    Startet die Fussball-Saison-PWA lokal fuer PC & iPad (optional mit HTTPS-Tunnel).
.DESCRIPTION
    Baut bei Bedarf den WASM-Kern und das Vite-Web-Bundle nach frontend/dist,
    startet einen lokalen HTTP-Server (vite preview, inkl. application/wasm MIME-Type)
    und zeigt alle lokalen WLAN-IPv4-Adressen an.
    Kompatibel mit Windows PowerShell 5.1 und PowerShell 7+.
.PARAMETER Port
    Lokaler HTTP-Port (Standard: 4173).
.PARAMETER Build
    Erzwingt einen frischen WASM- und PWA-Build vor dem Start.
.PARAMETER Tunnel
    Startet zusaetzlich einen kostenlosen temporaeren HTTPS-Tunnel (via cloudflared),
    damit Safari auf dem iPad Service Worker & Offline-Installation voll unterstuetzt.
.EXAMPLE
    .\scripts\serve-pwa.ps1
.EXAMPLE
    .\scripts\serve-pwa.ps1 -Build -Tunnel
#>
[CmdletBinding()]
param(
    [int]$Port = 4173,
    [switch]$Build,
    [switch]$Tunnel
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$FrontendDir = Join-Path $RepoRoot "frontend"
$DistDir = Join-Path $FrontendDir "dist"
$DistIndex = Join-Path $DistDir "index.html"
$DistWasm = Join-Path $DistDir "wasm\sim_wasm_bg.wasm"

function Invoke-CheckedCommand {
    param(
        [string]$FilePath,
        [string[]]$Arguments,
        [string]$StepName
    )
    Write-Host "==> $StepName" -ForegroundColor Cyan
    & $FilePath @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "Schritt '$StepName' fehlgeschlagen (Exit-Code $LASTEXITCODE)."
    }
}

function Get-LocalLanIPv4Addresses {
    $ips = @()
    try {
        $ips = Get-NetIPAddress -AddressFamily IPv4 -ErrorAction Stop |
            Where-Object {
                $_.IPAddress -notlike "127.*" -and
                $_.IPAddress -notlike "169.254.*" -and
                $_.InterfaceAlias -notlike "*Loopback*" -and
                $_.InterfaceAlias -notlike "*vEthernet*"
            } |
            Select-Object -ExpandProperty IPAddress -Unique
    } catch {
        $ips = @()
    }
    return $ips
}

Push-Location $RepoRoot
try {
    $needsBuild = $Build -or (-not (Test-Path $DistIndex)) -or (-not (Test-Path $DistWasm))
    if ($needsBuild) {
        Invoke-CheckedCommand -FilePath "npm" -Arguments @("--prefix", "frontend", "run", "wasm") -StepName "WASM-Kern bauen (npm --prefix frontend run wasm)"
        Invoke-CheckedCommand -FilePath "npm" -Arguments @("--prefix", "frontend", "run", "build:web") -StepName "PWA-Bundle bauen (npm --prefix frontend run build:web)"
    } else {
        Write-Host "==> Vorhandenen Build in frontend/dist verwenden (mit -Build neu bauen)." -ForegroundColor DarkGray
    }

    $lanIps = Get-LocalLanIPv4Addresses

    Write-Host ""
    Write-Host "============================================================" -ForegroundColor Green
    Write-Host "  Fussball Saison PWA - Lokaler Server" -ForegroundColor Green
    Write-Host "============================================================" -ForegroundColor Green
    Write-Host "  Lokal:  http://localhost:$Port/"
    if ($lanIps.Count -gt 0) {
        foreach ($ip in $lanIps) {
            Write-Host "  WLAN:   http://${ip}:$Port/" -ForegroundColor Yellow
        }
    } else {
        Write-Host "  WLAN:   Keine aktive LAN/WLAN-IPv4-Adresse erkannt." -ForegroundColor DarkYellow
    }
    Write-Host ""
    Write-Host "  Hinweis fuer iPad / Safari:" -ForegroundColor Cyan
    Write-Host "  - Fuer reines Ausprobieren im WLAN reicht die http://<WLAN-IP>:$Port/-Adresse."
    Write-Host "  - Fuer Service Worker & Offline-Betrieb ('Zum Home-Bildschirm') verlangt"
    Write-Host "    iPadOS Safari zwingend HTTPS (z. B. via -Tunnel oder GitHub Pages)."
    Write-Host "============================================================" -ForegroundColor Green
    Write-Host ""

    if ($Tunnel) {
        $cloudflared = Get-Command "cloudflared" -ErrorAction SilentlyContinue
        $tailscale = Get-Command "tailscale" -ErrorAction SilentlyContinue

        if ($cloudflared) {
            Write-Host "==> Starte lokalen PWA-Server im Hintergrund und Cloudflare Quick Tunnel (HTTPS)..." -ForegroundColor Cyan
            Write-Host "    Beenden mit Strg+C (stoppt Tunnel und lokalen Server)." -ForegroundColor DarkGray
            $npxCmd = (Get-Command "npx.cmd" -ErrorAction SilentlyContinue)
            if (-not $npxCmd) { $npxCmd = Get-Command "npx" -ErrorAction Stop }

            $serverProc = Start-Process -FilePath $npxCmd.Source `
                -ArgumentList @("--prefix", "frontend", "vite", "preview", "--host", "127.0.0.1", "--port", "$Port", "--strictPort") `
                -WorkingDirectory $RepoRoot `
                -PassThru `
                -NoNewWindow
            try {
                Start-Sleep -Seconds 2
                if ($serverProc.HasExited) {
                    throw "Lokaler Vite-Preview-Server wurde unerwartet beendet (Port $Port belegt?)."
                }
                & $cloudflared.Source tunnel --url "http://127.0.0.1:$Port"
            } finally {
                if ($serverProc -and -not $serverProc.HasExited) {
                    Stop-Process -Id $serverProc.Id -Force -ErrorAction SilentlyContinue
                }
            }
            return
        } elseif ($tailscale) {
            Write-Host "==> 'cloudflared' nicht gefunden, aber 'tailscale' ist installiert." -ForegroundColor Yellow
            Write-Host "    Starte in einem zweiten Terminal fuer HTTPS im Tailnet:" -ForegroundColor Yellow
            Write-Host "      tailscale serve https / http://127.0.0.1:$Port" -ForegroundColor White
            Write-Host ""
        } else {
            Write-Host "==> Weder 'cloudflared' noch 'tailscale' gefunden." -ForegroundColor Yellow
            Write-Host "    Fuer sofortiges HTTPS auf dem iPad installiere cloudflared:" -ForegroundColor Yellow
            Write-Host "      winget install Cloudflare.cloudflared" -ForegroundColor White
            Write-Host "    Oder nutze GitHub Pages (dauerhaftes HTTPS, siehe README.md -> Weg A)." -ForegroundColor Yellow
            Write-Host "    Starte stattdessen den lokalen HTTP-Server im WLAN..." -ForegroundColor DarkGray
            Write-Host ""
        }
    }

    Write-Host "==> Starte Vite Preview auf 0.0.0.0:$Port (Beenden mit Strg+C)..." -ForegroundColor Cyan
    & npx --prefix frontend vite preview --host 0.0.0.0 --port $Port --strictPort
} finally {
    Pop-Location
}
