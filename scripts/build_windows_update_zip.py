#!/usr/bin/env python3
"""Erzeugt das leichtgewichtige Windows Update-Release-ZIP ohne DLC-Neukopie.

Ausgabe: dlc-builds/fussball-saison-v<VERSION>-windows-update.zip
Inhalt:
  - fussball-saison.exe
  - update-windows.ps1
  - UPDATE-ANLEITUNG.txt
"""

from __future__ import annotations

import argparse
import hashlib
import json
import sys
import zipfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
TAURI_CONF = REPO_ROOT / "src-tauri" / "tauri.conf.json"
DEFAULT_OUT_DIR = REPO_ROOT / "dlc-builds"


def read_app_version() -> str:
    data = json.loads(TAURI_CONF.read_text(encoding="utf-8"))
    version = str(data.get("version", "")).strip()
    if not version:
        raise RuntimeError(f"Keine Version in {TAURI_CONF} gefunden.")
    return version


def find_release_exe(explicit: Path | None) -> Path:
    if explicit is not None:
        if not explicit.is_file():
            raise FileNotFoundError(f"Release-Binary nicht gefunden: {explicit}")
        return explicit

    candidates = [
        REPO_ROOT / "target" / "release" / "fussball-saison.exe",
        REPO_ROOT / "src-tauri" / "target" / "release" / "fussball-saison.exe",
    ]
    for path in candidates:
        if path.is_file():
            return path
    raise FileNotFoundError(
        "fussball-saison.exe nicht gefunden. Zuerst Release-Build ausfuehren:\n"
        "  node frontend/node_modules/@tauri-apps/cli/tauri.js build"
    )


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def render_update_ps1(version: str) -> str:
    return f"""<#
.SYNOPSIS
    Aktualisiert eine bestehende Windows-Installation von Fussball Saison auf v{version}.
.DESCRIPTION
    Ersetzt ausschliesslich fussball-saison.exe im Installationsordner und erstellt zuvor
    eine Sicherung (fussball-saison.exe.bak).
    Spielstaende, Sammelkarten, Editor-Daten und installierte Grafik-DLCs unter %APPDATA%
    bleiben vollstaendig unangetastet.
#>
[CmdletBinding()]
param(
    [string]$TargetDir,
    [switch]$Force
)

$ErrorActionPreference = 'Stop'
$ExeName = 'fussball-saison.exe'
$SourceExe = Join-Path $PSScriptRoot $ExeName

Write-Host "=== Fussball Saison Windows-Update (v{version}) ===" -ForegroundColor Green

if (-not (Test-Path -LiteralPath $SourceExe)) {{
    Write-Error "Neue Programmdatei nicht gefunden: $SourceExe"
    exit 1
}}

# 1. Laufende Instanz pruefen
$running = Get-Process -Name 'fussball-saison' -ErrorAction SilentlyContinue
if ($running) {{
    Write-Warning "Fussball Saison laeuft derzeit noch (PID: $(($running | ForEach-Object Id) -join ', '))."
    if (-not $Force) {{
        $answer = Read-Host "Soll Fussball Saison jetzt beendet werden, um das Update durchzufuehren? (j/N)"
        if ($answer -notmatch '^(j|ja|y|yes)$') {{
            Write-Host "Update abgebrochen. Bitte Fussball Saison schliessen und Skript erneut starten." -ForegroundColor Yellow
            exit 1
        }}
    }}
    $running | Stop-Process -Force
    Start-Sleep -Milliseconds 800
    if (Get-Process -Name 'fussball-saison' -ErrorAction SilentlyContinue) {{
        Write-Error "Fussball Saison konnte nicht beendet werden. Bitte manuell schliessen und erneut versuchen."
        exit 1
    }}
    Write-Host "Laufende Instanz beendet." -ForegroundColor Cyan
}}

# 2. Bestehenden Installationsordner finden
$resolvedDir = $null
if ($TargetDir) {{
    if (Test-Path -LiteralPath $TargetDir) {{
        $resolvedDir = (Resolve-Path -LiteralPath $TargetDir).Path
    }} else {{
        Write-Error "Angegebenes Zielverzeichnis existiert nicht: $TargetDir"
        exit 1
    }}
}} else {{
    $candidates = @(
        (Join-Path $env:LOCALAPPDATA 'Fussball Saison'),
        (Join-Path $env:LOCALAPPDATA 'Programs\\Fussball Saison'),
        (Join-Path $env:ProgramFiles 'Fussball Saison'),
        (Join-Path $env:ProgramFiles 'fussball-saison')
    ) | Where-Object {{ $_ -and (Test-Path -LiteralPath (Join-Path $_ $ExeName)) }}

    if ($candidates.Count -gt 0) {{
        $resolvedDir = $candidates[0]
    }}
}}

if (-not $resolvedDir) {{
    Write-Host ""
    Write-Warning "Bestehender Installationsordner wurde nicht automatisch gefunden."
    Write-Host "Bitte Zielordner explizit angeben, z. B.:"
    Write-Host '  .\\update-windows.ps1 -TargetDir "C:\\Pfad\\zu\\Fussball Saison"' -ForegroundColor Yellow
    Write-Host "Oder kopiere fussball-saison.exe manuell in deinen Programmordner."
    exit 1
}}

$TargetExe = Join-Path $resolvedDir $ExeName
$BackupExe = Join-Path $resolvedDir "$ExeName.bak"

Write-Host "Zielordner: $resolvedDir" -ForegroundColor Cyan

# 3. Backup erstellen & neue Binary kopieren
if (Test-Path -LiteralPath $TargetExe) {{
    Copy-Item -LiteralPath $TargetExe -Destination $BackupExe -Force
    Write-Host "Backup erstellt: $BackupExe" -ForegroundColor DarkGray
}}

Copy-Item -LiteralPath $SourceExe -Destination $TargetExe -Force

Write-Host ""
Write-Host "Update auf v{version} erfolgreich abgeschlossen!" -ForegroundColor Green
Write-Host "Deine Spielstaende, Sammelkarten, Editor-Daten und alle Grafik-DLCs unter"
Write-Host "  $env:APPDATA\\de.example.fussballsaison"
Write-Host "wurden nicht angetastet und bleiben vollstaendig erhalten."
"""


def render_readme_txt(version: str) -> str:
    return f"""Fussball Saison v{version} - Windows Update-Release
==================================================

Dieses Update-Archiv aktualisiert eine bestehende Windows-Installation schnell
und ohne Neukopie deiner Grafik-DLCs.

Enthaltene Dateien:
  - fussball-saison.exe   (neue Programmversion v{version})
  - update-windows.ps1    (automatisches Update-Skript fuer Windows 11)
  - UPDATE-ANLEITUNG.txt  (diese Anleitung)

So fuehrst du das Update durch (empfohlen):
  1. Entpacke diese ZIP-Datei in einen beliebigen Ordner.
  2. Schliesse Fussball Saison, falls die App noch geoeffnet ist.
  3. Rechtsklick auf "update-windows.ps1" -> "Mit PowerShell ausfuehren"
     (oder in PowerShell im entpackten Ordner: .\\update-windows.ps1).
     Falls dein Programmordner an einem eigenen Ort liegt:
       .\\update-windows.ps1 -TargetDir "C:\\Pfad\\zu\\Fussball Saison"
  4. Das Skript sichert automatisch deine bisherige EXE als
     "fussball-saison.exe.bak" und kopiert nur die neue "fussball-saison.exe".

Manuelle Alternative:
  Kopiere einfach "fussball-saison.exe" in deinen bestehenden
  Installationsordner (Standard: %LOCALAPPDATA%\\Fussball Saison) und
  ueberschreibe die vorhandene Datei.

Deine Daten bleiben erhalten:
  Spielstaende, Sammelkarten, Editor-Daten und alle installierten Grafik-DLCs
  (Spielerbilder & Trikots) liegen getrennt unter:
    %APPDATA%\\de.example.fussballsaison
  und werden durch das Update niemals veraendert oder geloescht.
"""


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Baut das Windows Update-Release-ZIP (ohne DLC-Neukopie)."
    )
    parser.add_argument("--version", help="Version ueberschreiben (Standard: tauri.conf.json)")
    parser.add_argument("--exe", type=Path, help="Pfad zur Release fussball-saison.exe")
    parser.add_argument(
        "--out-dir",
        type=Path,
        default=DEFAULT_OUT_DIR,
        help="Zielordner (Standard: dlc-builds/)",
    )
    args = parser.parse_args()

    version = args.version or read_app_version()
    exe_path = find_release_exe(args.exe)
    args.out_dir.mkdir(parents=True, exist_ok=True)
    zip_path = args.out_dir / f"fussball-saison-v{version}-windows-update.zip"

    ps1_bytes = render_update_ps1(version).encode("utf-8-sig")
    readme_bytes = render_readme_txt(version).encode("utf-8")

    with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as zf:
        zf.write(exe_path, arcname="fussball-saison.exe")
        zf.writestr("update-windows.ps1", ps1_bytes)
        zf.writestr("UPDATE-ANLEITUNG.txt", readme_bytes)

    exe_sha = sha256_file(exe_path)
    zip_sha = sha256_file(zip_path)
    print(f"Windows Update-ZIP erstellt: {zip_path}")
    print(f"  fussball-saison.exe : {exe_path.stat().st_size:,} Bytes | SHA-256: {exe_sha}")
    print(f"  Update-ZIP          : {zip_path.stat().st_size:,} Bytes | SHA-256: {zip_sha}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
