#!/usr/bin/env python3
"""Match all 288 sim-core clubs to FM27 kits and build the lossless Club Kits DLC ZIP.

Read-only against:
  - Verified 288 club FM27 IDs: ``scripts/fm27_id_map.json``
  - FM27 kits directory: ``K:\\Football_Data\\Kits`` (original PNGs copied 1:1 with ZIP_STORED)

Outputs:
  - ``frontend/src/lib/clubKits.json`` (committed to repo; compact club -> {fm_id, home, away} map)
  - ``dlc-builds/fussball-saison-club-kits-dlc.zip`` (gitignored; ZIP_STORED lossless PNG archive)
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import time
import zipfile

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent

DEFAULT_ID_MAP_PATH = SCRIPT_DIR / "fm27_id_map.json"
DEFAULT_KITS_DIR = Path(r"K:\Football_Data\Kits")
OUT_MAPPING_PATH = REPO_ROOT / "frontend" / "src" / "lib" / "clubKits.json"
OUT_ZIP_PATH = REPO_ROOT / "dlc-builds" / "fussball-saison-club-kits-dlc.zip"

PACK_ID = "club-kits"
PACK_NAME = "FM27 HD-Trikots"
PACK_VERSION = "1.0.0"


def scan_kits_dir(kits_dir: Path) -> dict[str, Path]:
    """Fast os.scandir over ``K:\\Football_Data\\Kits`` ignoring dotfiles."""
    if not kits_dir.is_dir():
        raise FileNotFoundError(f"Kits directory not found: {kits_dir}")

    files: dict[str, Path] = {}
    with os.scandir(kits_dir) as it:
        for entry in it:
            name = entry.name
            if name.startswith(".") or not name.endswith(".png"):
                continue
            if not entry.is_file():
                continue
            files[name] = Path(entry.path)
    return files


def build_kits_dlc(
    id_map_path: Path,
    kits_dir: Path,
    out_mapping_path: Path,
    out_zip_path: Path,
    skip_zip: bool = False,
) -> dict:
    t0 = time.perf_counter()

    with id_map_path.open("r", encoding="utf-8") as f:
        id_map = json.load(f)

    clubs: dict[str, dict] = id_map.get("clubs", {})
    if not clubs:
        raise ValueError(f"No clubs found in {id_map_path}")

    available_files = scan_kits_dir(kits_dir)

    mapping: dict[str, dict[str, object]] = {}
    # Deduplicate by arcname in case two entries ever share an fm_id
    zip_files: dict[str, Path] = {}

    home_matched = 0
    away_matched = 0
    third_matched = 0
    clubs_with_any = 0
    clubs_with_both = 0
    missing_clubs: list[str] = []

    for club_name in sorted(clubs.keys()):
        entry = clubs[club_name]
        fm_id = int(entry["fm27_id"])
        home_name = f"{fm_id}_home.png"
        away_name = f"{fm_id}_away.png"
        third_name = f"{fm_id}_third.png"

        has_home = home_name in available_files
        has_away = away_name in available_files
        has_third = third_name in available_files

        if has_home:
            home_matched += 1
            zip_files[f"kits/{home_name}"] = available_files[home_name]
        if has_away:
            away_matched += 1
            zip_files[f"kits/{away_name}"] = available_files[away_name]
        if has_third:
            third_matched += 1
        if has_home or has_away:
            clubs_with_any += 1
        else:
            missing_clubs.append(f"{club_name} (fm_id={fm_id})")
        if has_home and has_away:
            clubs_with_both += 1

        mapping[club_name] = {
            "fm_id": fm_id,
            "home": has_home,
            "away": has_away,
        }

    out_mapping_path.parent.mkdir(parents=True, exist_ok=True)
    out_mapping_path.write_text(
        json.dumps(mapping, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    total_png_bytes = sum(p.stat().st_size for p in zip_files.values())
    file_count = len(zip_files)
    zip_bytes = 0

    if not skip_zip:
        out_zip_path.parent.mkdir(parents=True, exist_ok=True)
        manifest = {
            "pack_id": PACK_ID,
            "name": PACK_NAME,
            "version": PACK_VERSION,
            "file_count": file_count,
            "total_bytes": total_png_bytes,
        }
        tmp_zip = out_zip_path.with_suffix(".zip.tmp")
        if tmp_zip.exists():
            tmp_zip.unlink()
        with zipfile.ZipFile(tmp_zip, "w", compression=zipfile.ZIP_STORED) as zf:
            zf.writestr(
                "manifest.json",
                (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
            )
            for arcname in sorted(zip_files.keys()):
                zf.write(zip_files[arcname], arcname=arcname)
        tmp_zip.replace(out_zip_path)
        zip_bytes = out_zip_path.stat().st_size

    elapsed = time.perf_counter() - t0
    stats = {
        "total_clubs": len(clubs),
        "home_matched": home_matched,
        "away_matched": away_matched,
        "third_available": third_matched,
        "clubs_with_any": clubs_with_any,
        "clubs_with_both": clubs_with_both,
        "missing_clubs_count": len(missing_clubs),
        "file_count": file_count,
        "total_png_bytes": total_png_bytes,
        "total_png_mib": round(total_png_bytes / (1024 * 1024), 2),
        "zip_bytes": zip_bytes,
        "zip_mib": round(zip_bytes / (1024 * 1024), 2),
        "mapping_bytes": out_mapping_path.stat().st_size,
        "elapsed_s": round(elapsed, 2),
    }

    print("=== FM27 Club Kits DLC Build ===")
    print(f"Klubs gesamt:                 {stats['total_clubs']}")
    print(f"Heimtrikots gematcht:         {home_matched} / {len(clubs)} ({home_matched / len(clubs) * 100:.2f}%)")
    print(f"Auswärtstrikots gematcht:     {away_matched} / {len(clubs)} ({away_matched / len(clubs) * 100:.2f}%)")
    print(f"Klubs mit mind. einem Trikot: {clubs_with_any} / {len(clubs)} ({clubs_with_any / len(clubs) * 100:.2f}%)")
    print(f"Klubs mit Heim + Auswärts:    {clubs_with_both} / {len(clubs)} ({clubs_with_both / len(clubs) * 100:.2f}%)")
    print(f"Dritt-Trikots vorhanden:      {third_matched} / {len(clubs)} (optional, nicht im Kern-DLC)")
    print(f"Gepackte Original-PNGs:       {file_count} Dateien")
    print(f"Original-PNGs Gesamtgröße:    {total_png_bytes:,} Bytes ({stats['total_png_mib']:.2f} MiB)")
    if not skip_zip:
        print(f"ZIP-Archiv (ZIP_STORED):      {zip_bytes:,} Bytes ({stats['zip_mib']:.2f} MiB) -> {out_zip_path}")
    print(f"Repo-Mapping:                 {stats['mapping_bytes']:,} Bytes -> {out_mapping_path}")
    print(f"Dauer:                        {elapsed:.2f} s")
    return stats


def main() -> None:
    parser = argparse.ArgumentParser(description="Build FM27 Club Kits DLC ZIP (lossless ZIP_STORED)")
    parser.add_argument("--id-map", type=Path, default=DEFAULT_ID_MAP_PATH)
    parser.add_argument("--kits-dir", type=Path, default=DEFAULT_KITS_DIR)
    parser.add_argument("--out-mapping", type=Path, default=OUT_MAPPING_PATH)
    parser.add_argument("--out-zip", type=Path, default=OUT_ZIP_PATH)
    parser.add_argument("--skip-zip", action="store_true")
    args = parser.parse_args()

    build_kits_dlc(
        id_map_path=args.id_map,
        kits_dir=args.kits_dir,
        out_mapping_path=args.out_mapping,
        out_zip_path=args.out_zip,
        skip_zip=args.skip_zip,
    )


if __name__ == "__main__":
    main()
