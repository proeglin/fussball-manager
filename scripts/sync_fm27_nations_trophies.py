#!/usr/bin/env python3
"""Match all historical tournament & league nations plus 22 competition trophies to FM27 IDs
and copy original HD PNGs 1:1 without recompression, scaling, or format conversion.

Sources (read-only):
  - K:\\Football_Data\\Nations\\<FM_NATION_ID>_nation.png
  - K:\\Football_Data\\Trophies\\<FM_COMP_ID>.png
"""

from __future__ import annotations

import argparse
import json
from pathlib import Path
import re
import shutil
import unicodedata
from typing import Dict, List, Optional, Tuple

from fm27_db_extract import (
    DEFAULT_DB_DIR,
    DEFAULT_GRAPHICS_DIR,
    FM27Database,
    LANG_ENGLISH,
    LANG_GERMAN,
    index_graphics_pack,
)

REPO_ROOT = Path(__file__).resolve().parent.parent
TOURNAMENTS_PATH = REPO_ROOT / "crates" / "sim-core" / "data" / "tournaments" / "historical.json"
ID_MAP_PATH = REPO_ROOT / "scripts" / "fm27_id_map.json"

NATION_LOGOS_DIR = REPO_ROOT / "frontend" / "public" / "logos" / "nations"
TROPHY_LOGOS_DIR = REPO_ROOT / "frontend" / "public" / "logos" / "trophies"

FRONTEND_NATION_LOGOS_JSON = REPO_ROOT / "frontend" / "src" / "lib" / "nationLogos.json"
FRONTEND_TROPHY_LOGOS_JSON = REPO_ROOT / "frontend" / "src" / "lib" / "trophyLogos.json"

# The 10 countries of our 14 domestic leagues (ensures they are always included).
LEAGUE_COUNTRIES: Dict[str, str] = {
    "Deutschland": "GER",
    "England": "ENG",
    "Spanien": "ESP",
    "Italien": "ITA",
    "Frankreich": "FRA",
    "Niederlande": "NED",
    "Dänemark": "DEN",
    "Norwegen": "NOR",
    "Portugal": "POR",
    "Türkei": "TUR",
    "Belgien": "BEL",
    "Tschechien": "CZE",
    "Griechenland": "GRE",
    "Österreich": "AUT",
    "Schottland": "SCO",
    "Polen": "POL",
}

# Verified FM27 competition IDs for international historical tournaments.
INTERNATIONAL_TROPHY_IDS: Dict[str, int] = {
    "world_cup": 1301385,  # FIFA World Cup (WC)
    "euro": 1301388,       # European Football Championship (EC)
}


def norm(s: str) -> str:
    s = s.lower().strip()
    s = (
        s.replace("ø", "o")
        .replace("æ", "ae")
        .replace("ß", "ss")
        .replace("ı", "i")
        .replace("ł", "l")
    )
    s = unicodedata.normalize("NFKD", s)
    s = "".join(ch for ch in s if not unicodedata.combining(ch))
    return re.sub(r"[^a-z0-9]+", " ", s).strip()


def collect_required_nations() -> Dict[str, str]:
    """Return mapping of FIFA 3-letter code -> German display name."""
    hist = json.loads(TOURNAMENTS_PATH.read_text(encoding="utf-8"))
    by_code: Dict[str, str] = {}
    for t in hist.get("tournaments", []):
        for g in t.get("groups", []):
            for tm in g.get("teams", []):
                code = str(tm["code"]).upper()
                name = str(tm["name"])
                by_code.setdefault(code, name)
    for name, code in LEAGUE_COUNTRIES.items():
        by_code.setdefault(code, name)
    return by_code


def main() -> int:
    parser = argparse.ArgumentParser(description="Match and sync FM27 HD nation logos & trophies")
    parser.add_argument("--db-dir", type=Path, default=DEFAULT_DB_DIR)
    parser.add_argument("--graphics-dir", type=Path, default=DEFAULT_GRAPHICS_DIR)
    parser.add_argument("--apply", action="store_true", help="Copy PNGs 1:1 and write JSON maps")
    args = parser.parse_args()

    db = FM27Database(args.db_dir)
    nats_en = db.load_nations(LANG_ENGLISH)
    nats_de = db.load_nations(LANG_GERMAN)
    comps_en = db.load_competitions(LANG_ENGLISH)

    en_by_uid = {n.uid: n for n in nats_en}
    de_by_uid = {n.uid: n for n in nats_de}

    nation_pack = index_graphics_pack(args.graphics_dir / "Nations", "_nation.png")
    trophy_pack = index_graphics_pack(args.graphics_dir / "Trophies", ".png")

    # Index FM27 nations by FIFA code and normalized EN/DE names
    by_code_idx: Dict[str, List[int]] = {}
    by_name_idx: Dict[str, List[int]] = {}
    for n in nats_en:
        by_code_idx.setdefault(n.code.upper(), []).append(n.uid)
        for nm in (n.name, n.short_name):
            k = norm(nm)
            if k:
                by_name_idx.setdefault(k, []).append(n.uid)
    for n in nats_de:
        for nm in (n.name, n.short_name):
            k = norm(nm)
            if k:
                by_name_idx.setdefault(k, []).append(n.uid)

    # 1. Match Nations
    required_nations = collect_required_nations()
    nation_map: Dict[str, Dict[str, object]] = {}
    nation_missing: List[Tuple[str, str]] = []

    for code in sorted(required_nations):
        de_name = required_nations[code]
        candidates: List[int] = []
        for u in by_name_idx.get(norm(de_name), []):
            if u not in candidates:
                candidates.append(u)
        for u in by_code_idx.get(code, []):
            if u not in candidates:
                candidates.append(u)

        uid: Optional[int] = None
        for cand in candidates:
            if cand in nation_pack:
                uid = cand
                break

        if uid is None:
            nation_missing.append((code, de_name))
            continue

        src = nation_pack[uid]
        en = en_by_uid[uid]
        de = de_by_uid[uid]
        filename = f"{code.lower()}.png"
        nation_map[code] = {
            "name": de_name,
            "fm27_id": uid,
            "fm27_code": en.code,
            "fm27_name_en": en.name,
            "fm27_name_de": de.name,
            "file": filename,
            "bytes": src.stat().st_size,
        }

    # 2. Match Trophies (20 seasonal competitions from fm27_id_map.json + world_cup + euro)
    existing_id_map = json.loads(ID_MAP_PATH.read_text(encoding="utf-8"))
    comp_ids: Dict[str, int] = {
        cid: int(info["fm27_id"]) for cid, info in existing_id_map["competitions"].items()
    }
    comp_ids.update(INTERNATIONAL_TROPHY_IDS)

    trophy_map: Dict[str, Dict[str, object]] = {}
    trophy_missing: List[str] = []

    for cid, uid in comp_ids.items():
        comp = comps_en.get(uid)
        src = trophy_pack.get(uid)
        if comp is None or src is None:
            trophy_missing.append(cid)
            continue
        filename = f"{cid}.png"
        trophy_map[cid] = {
            "fm27_id": uid,
            "fm27_name": comp.name,
            "file": filename,
            "bytes": src.stat().st_size,
        }

    nation_bytes = sum(int(v["bytes"]) for v in nation_map.values())
    trophy_bytes = sum(int(v["bytes"]) for v in trophy_map.values())

    print(
        f"Nations matched:  {len(nation_map)} / {len(required_nations)} "
        f"({nation_bytes / (1024 * 1024):.2f} MiB)"
    )
    if nation_missing:
        print("Unmatched nations (will use FIFA code badge fallback):")
        for code, de_name in nation_missing:
            print(f"  {code}: {de_name}")

    print(
        f"Trophies matched: {len(trophy_map)} / {len(comp_ids)} "
        f"({trophy_bytes / (1024 * 1024):.2f} MiB)"
    )
    if trophy_missing:
        print("Missing trophies:", trophy_missing)

    if not args.apply:
        print("\nDry-run complete. Re-run with --apply to copy PNGs 1:1 and write JSON maps.")
        return 0

    # Strict 1:1 binary copy — NO recompression, NO scaling, NO format conversion!
    NATION_LOGOS_DIR.mkdir(parents=True, exist_ok=True)
    TROPHY_LOGOS_DIR.mkdir(parents=True, exist_ok=True)

    for code, info in nation_map.items():
        src = nation_pack[int(info["fm27_id"])]
        dst = NATION_LOGOS_DIR / str(info["file"])
        shutil.copyfile(src, dst)
        if dst.stat().st_size != src.stat().st_size:
            raise RuntimeError(f"Byte-size mismatch copying nation {code}")

    for cid, info in trophy_map.items():
        src = trophy_pack[int(info["fm27_id"])]
        dst = TROPHY_LOGOS_DIR / str(info["file"])
        shutil.copyfile(src, dst)
        if dst.stat().st_size != src.stat().st_size:
            raise RuntimeError(f"Byte-size mismatch copying trophy {cid}")

    # Update scripts/fm27_id_map.json (preserve M1 competitions & clubs, add nations & trophies)
    existing_id_map["nations"] = nation_map
    existing_id_map["trophies"] = trophy_map
    ID_MAP_PATH.write_text(
        json.dumps(existing_id_map, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    # Write frontend/src/lib/nationLogos.json (code -> filename)
    frontend_nations = {code: str(info["file"]) for code, info in sorted(nation_map.items())}
    FRONTEND_NATION_LOGOS_JSON.write_text(
        json.dumps(frontend_nations, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    # Write frontend/src/lib/trophyLogos.json (comp_id -> filename)
    frontend_trophies = {cid: str(info["file"]) for cid, info in sorted(trophy_map.items())}
    FRONTEND_TROPHY_LOGOS_JSON.write_text(
        json.dumps(frontend_trophies, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    print(f"\nCopied {len(nation_map)} nation PNGs 1:1 to {NATION_LOGOS_DIR}")
    print(f"Copied {len(trophy_map)} trophy PNGs 1:1 to {TROPHY_LOGOS_DIR}")
    print(f"Updated {ID_MAP_PATH}")
    print(f"Wrote {FRONTEND_NATION_LOGOS_JSON} and {FRONTEND_TROPHY_LOGOS_JSON}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
