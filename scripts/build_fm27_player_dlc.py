#!/usr/bin/env python3
"""Match all 8,418 sim-core players to FM27 UIDs and build the lossless Player Faces DLC ZIP.

Read-only against:
  - FM27 database: ``D:\\Programme\\Editor\\shared\\data\\database\\db\\2700\\2700_fm``
  - FM27 player faces: ``K:\\Football_Data\\Player`` (original PNGs copied 1:1 with ZIP_STORED)

Outputs:
  - ``frontend/src/lib/playerFmIds.json`` (committed to repo; compact API-ID & name|dob -> FM UID map)
  - ``dlc-builds/fussball-saison-player-faces-dlc.zip`` (gitignored; ZIP_STORED lossless PNG archive)
"""

from __future__ import annotations

import argparse
from collections import defaultdict
import datetime
import json
import os
from pathlib import Path
import re
import sys
import time
import unicodedata
import zipfile

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
sys.path.insert(0, str(SCRIPT_DIR))

from fm27_db_extract import DEFAULT_DB_DIR, DEFAULT_GRAPHICS_DIR, FM27Database, Person

SQUADS_DIR = REPO_ROOT / "crates" / "sim-core" / "data" / "squads"
OUT_MAPPING_PATH = REPO_ROOT / "frontend" / "src" / "lib" / "playerFmIds.json"
OUT_ZIP_PATH = REPO_ROOT / "dlc-builds" / "fussball-saison-player-faces-dlc.zip"

_TRANSLIT = str.maketrans(
    {
        "ø": "o",
        "Ø": "o",
        "ł": "l",
        "Ł": "l",
        "đ": "d",
        "Đ": "d",
        "ð": "d",
        "Ð": "d",
        "þ": "th",
        "Þ": "th",
        "ß": "ss",
        "æ": "ae",
        "Æ": "ae",
        "œ": "oe",
        "Œ": "oe",
        "ı": "i",
        "İ": "i",
        "ğ": "g",
        "Ğ": "g",
        "ş": "s",
        "Ş": "s",
        "ç": "c",
        "Ç": "c",
        "ñ": "n",
        "Ñ": "n",
        "ü": "u",
        "Ü": "u",
        "ö": "o",
        "Ö": "o",
        "ä": "a",
        "Ä": "a",
    }
)
_NON_ALNUM_RE = re.compile(r"[^a-z0-9]+")
_SUFFIX_RE = re.compile(r"\b(jr|junior|sr|senior|ii|iii)\b$")


def norm_name(raw: str) -> str:
    if not raw:
        return ""
    s = raw.translate(_TRANSLIT)
    s = unicodedata.normalize("NFKD", s)
    s = "".join(ch for ch in s if not unicodedata.combining(ch))
    s = s.lower()
    s = _NON_ALNUM_RE.sub(" ", s).strip()
    return s


def strip_suffix(n: str) -> str:
    return _SUFFIX_RE.sub("", n).strip()


def scan_player_faces(faces_dir: Path) -> dict[int, Path]:
    """Fast os.scandir over ``K:\\Football_Data\\Player`` ignoring dotfiles and duplicates."""
    faces: dict[int, Path] = {}
    if not faces_dir.is_dir():
        raise FileNotFoundError(f"Player faces directory not found: {faces_dir}")

    with os.scandir(faces_dir) as it:
        for entry in it:
            name = entry.name
            if name.startswith(".") or not name.endswith(".png"):
                continue
            if " " in name or "(" in name or ")" in name:
                continue
            if not entry.is_file():
                continue
            stem = name[:-4]
            is_face_prefixed = False
            if stem.startswith("face_"):
                uid_str = stem[5:]
                is_face_prefixed = True
            else:
                uid_str = stem
            if not uid_str.isdigit():
                continue
            uid = int(uid_str)
            # Prefer `face_<uid>.png` when both exist
            if uid not in faces or is_face_prefixed:
                faces[uid] = Path(entry.path)
    return faces


def load_sim_players(squads_dir: Path) -> list[dict]:
    players: list[dict] = []
    for path in sorted(squads_dir.glob("*.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        league_id = data.get("league_id", path.stem)
        for club in data.get("clubs", []):
            club_name = club.get("club", "")
            for p in club.get("players", []):
                players.append(
                    {
                        "api_id": str(p["api_id"]),
                        "name": p.get("name", ""),
                        "first_name": p.get("first_name", ""),
                        "last_name": p.get("last_name", ""),
                        "born": p.get("born", ""),
                        "club": club_name,
                        "league": league_id,
                    }
                )
    return players


def person_name_variants(p: Person) -> set[str]:
    variants: set[str] = set()
    fn = norm_name(p.first_name)
    ln = norm_name(p.last_name)
    cn = norm_name(p.common_name)
    full = norm_name(p.full_name)

    if fn and ln:
        variants.add(f"{fn} {ln}")
        fn_first = fn.split()[0]
        ln_last = ln.split()[-1]
        variants.add(f"{fn_first} {ln_last}")
        if len(ln.split()) > 1:
            variants.add(f"{fn_first} {ln.split()[0]}")
    if cn:
        variants.add(cn)
        variants.add(strip_suffix(cn))
    if full:
        variants.add(full)
    if not fn and ln:
        variants.add(ln)
    if fn and not ln:
        variants.add(fn)

    # Add suffix-stripped forms
    for v in list(variants):
        sv = strip_suffix(v)
        if sv:
            variants.add(sv)
    variants.discard("")
    return variants


def person_tokens(p: Person) -> set[str]:
    toks: set[str] = set()
    for field in (p.first_name, p.last_name, p.common_name, p.full_name):
        n = norm_name(field)
        if n:
            toks.update(n.split())
    return toks


def parse_iso_date(s: str) -> datetime.date | None:
    if not s or len(s) != 10:
        return None
    try:
        return datetime.date.fromisoformat(s)
    except ValueError:
        return None


def pick_best(candidates: list[Person]) -> Person:
    """Prefer active player records (person_type == 2) over staff/officials."""
    return min(candidates, key=lambda p: (0 if p.person_type == 2 else 1, p.uid))


def match_players(
    sim_players: list[dict],
    people: list[Person],
    faces: dict[int, Path],
) -> tuple[dict[int, tuple[Person, str]], dict[str, int]]:
    """Run 3-stage strict matching, keeping only FM27 people with existing face PNGs."""
    # Pre-filter to FM27 people who actually have a PNG in K:\Football_Data\Player
    people_with_face = [p for p in people if p.uid in faces and p.dob is not None]

    by_dob_name: dict[tuple[str, str], list[Person]] = defaultdict(list)
    by_dob: dict[str, list[Person]] = defaultdict(list)
    by_year_fullname: dict[tuple[str, str], list[Person]] = defaultdict(list)
    by_mmdd_fullname: dict[tuple[str, str], list[Person]] = defaultdict(list)

    for p in people_with_face:
        assert p.dob is not None
        by_dob[p.dob].append(p)
        variants = person_name_variants(p)
        for v in variants:
            by_dob_name[(p.dob, v)].append(p)
        year = p.dob[:4]
        mmdd = p.dob[5:]
        fn = norm_name(p.first_name)
        ln = norm_name(p.last_name)
        if fn and ln:
            fl = f"{fn} {ln}"
            by_year_fullname[(year, fl)].append(p)
            by_mmdd_fullname[(mmdd, fl)].append(p)
        cn = norm_name(p.common_name)
        if cn and " " in cn:
            by_year_fullname[(year, cn)].append(p)
            by_mmdd_fullname[(mmdd, cn)].append(p)

    # Pre-compute token sets per person only when needed
    token_cache: dict[int, set[str]] = {}

    def get_tokens(p: Person) -> set[str]:
        t = token_cache.get(p.uid)
        if t is None:
            t = person_tokens(p)
            token_cache[p.uid] = t
        return t

    matched: dict[int, tuple[Person, str]] = {}
    stage_counts: dict[str, int] = {
        "stage1_exact_name_dob": 0,
        "stage1_tokens_dob": 0,
        "stage2_name_dob_pm1": 0,
        "stage3_fullname_year": 0,
    }

    for idx, sp in enumerate(sim_players):
        born = sp["born"]
        born_date = parse_iso_date(born)
        n_display = norm_name(sp["name"])
        n_first = norm_name(sp["first_name"])
        n_last = norm_name(sp["last_name"])
        n_fl = f"{n_first} {n_last}".strip()

        query_names: list[str] = []
        for cand in (n_display, n_fl, strip_suffix(n_display), strip_suffix(n_fl)):
            if cand and cand not in query_names:
                query_names.append(cand)
        if not n_first and n_last and n_last not in query_names:
            query_names.append(n_last)

        # --- Stage 1a: Exact normalized name + exact DOB ---
        hit: Person | None = None
        if born:
            cands: list[Person] = []
            for q in query_names:
                cands.extend(by_dob_name.get((born, q), ()))
            if cands:
                # Deduplicate by UID
                uniq = {c.uid: c for c in cands}
                hit = pick_best(list(uniq.values()))
                matched[idx] = (hit, "stage1_exact_name_dob")
                stage_counts["stage1_exact_name_dob"] += 1
                continue

        # --- Stage 1b: Token subset + exact DOB (safe middle-name / compound-name matcher) ---
        if born and born in by_dob:
            q_toks = set(n_display.split())
            if n_first and n_last:
                q_toks_fl = set(n_fl.split())
            else:
                q_toks_fl = q_toks
            pool = by_dob[born]
            token_hits: list[Person] = []
            for p in pool:
                pt = get_tokens(p)
                if len(q_toks) >= 2 and q_toks.issubset(pt):
                    token_hits.append(p)
                elif len(q_toks_fl) >= 2 and q_toks_fl.issubset(pt):
                    token_hits.append(p)
                elif len(q_toks) == 1:
                    only = next(iter(q_toks))
                    if len(only) >= 5 and only in pt and (
                        norm_name(p.common_name) == only
                        or norm_name(p.first_name) == only
                        or norm_name(p.last_name) == only
                    ):
                        token_hits.append(p)
            if len(token_hits) == 1:
                matched[idx] = (token_hits[0], "stage1_tokens_dob")
                stage_counts["stage1_tokens_dob"] += 1
                continue
            elif len(token_hits) > 1:
                # Only accept if all hits are the same person or strictly 1 player-type match
                p2 = [c for c in token_hits if c.person_type == 2]
                if len(p2) == 1:
                    matched[idx] = (p2[0], "stage1_tokens_dob")
                    stage_counts["stage1_tokens_dob"] += 1
                    continue

        # --- Stage 2: Exact normalized name (or >=2-token subset) + DOB +/- 1 day ---
        if born_date is not None:
            pm1_dates = [
                (born_date - datetime.timedelta(days=1)).isoformat(),
                (born_date + datetime.timedelta(days=1)).isoformat(),
            ]
            cands2: list[Person] = []
            for d_str in pm1_dates:
                for q in query_names:
                    cands2.extend(by_dob_name.get((d_str, q), ()))
            if not cands2:
                q_toks = set(n_display.split())
                if len(q_toks) >= 2:
                    for d_str in pm1_dates:
                        for p in by_dob.get(d_str, ()):
                            if q_toks.issubset(get_tokens(p)):
                                cands2.append(p)
            if cands2:
                uniq2 = {c.uid: c for c in cands2}
                if len(uniq2) == 1:
                    matched[idx] = (next(iter(uniq2.values())), "stage2_name_dob_pm1")
                    stage_counts["stage2_name_dob_pm1"] += 1
                    continue
                p2 = [c for c in uniq2.values() if c.person_type == 2]
                if len(p2) == 1:
                    matched[idx] = (p2[0], "stage2_name_dob_pm1")
                    stage_counts["stage2_name_dob_pm1"] += 1
                    continue

        # --- Stage 3: Strict full first+last name + exact birth year (unique candidate only!) ---
        if born and len(born) >= 4 and n_first and n_last:
            year = born[:4]
            cands3 = by_year_fullname.get((year, n_fl), [])
            if not cands3 and n_display != n_fl and " " in n_display:
                cands3 = by_year_fullname.get((year, n_display), [])
            uniq3 = {c.uid: c for c in cands3}
            if len(uniq3) == 1:
                matched[idx] = (next(iter(uniq3.values())), "stage3_fullname_year")
                stage_counts["stage3_fullname_year"] += 1
                continue
            elif len(uniq3) > 1:
                p2 = [c for c in uniq3.values() if c.person_type == 2]
                if len(p2) == 1:
                    matched[idx] = (p2[0], "stage3_fullname_year")
                    stage_counts["stage3_fullname_year"] += 1
                    continue

            # Stage 3b: Exact full first+last name + exact MM-DD birthday + year +/- 1 (catches 1-year source typo like Marvin Schwäbe)
            if len(born) == 10 and born[:4].isdigit():
                mmdd = born[5:]
                y_int = int(born[:4])
                cands3b = [
                    c
                    for c in by_mmdd_fullname.get((mmdd, n_fl), [])
                    if c.dob and c.dob[:4].isdigit() and abs(int(c.dob[:4]) - y_int) == 1
                ]
                uniq3b = {c.uid: c for c in cands3b}
                if len(uniq3b) == 1:
                    matched[idx] = (next(iter(uniq3b.values())), "stage3_fullname_year")
                    stage_counts["stage3_fullname_year"] += 1
                    continue

    return matched, stage_counts


def build_dlc_zip(
    out_zip: Path,
    matched_uids: list[int],
    faces: dict[int, Path],
) -> tuple[int, int, int]:
    """Pack original PNGs 1:1 lossless with ZIP_STORED + manifest.json."""
    out_zip.parent.mkdir(parents=True, exist_ok=True)
    tmp_zip = out_zip.with_suffix(".zip.tmp")

    unique_uids = sorted(set(matched_uids))
    total_png_bytes = 0
    for uid in unique_uids:
        total_png_bytes += faces[uid].stat().st_size

    manifest = {
        "pack_id": "player-faces",
        "name": "FM27 HD-Spielerbilder",
        "version": "1.0.0",
        "file_count": len(unique_uids),
        "total_bytes": total_png_bytes,
    }
    manifest_bytes = json.dumps(manifest, ensure_ascii=False, indent=2).encode("utf-8")

    with zipfile.ZipFile(tmp_zip, mode="w", compression=zipfile.ZIP_STORED) as zf:
        zf.writestr("manifest.json", manifest_bytes)
        for uid in unique_uids:
            src = faces[uid]
            zf.write(src, arcname=f"players/{uid}.png", compress_type=zipfile.ZIP_STORED)

    os.replace(tmp_zip, out_zip)
    return len(unique_uids), total_png_bytes, out_zip.stat().st_size


def main() -> int:
    parser = argparse.ArgumentParser(description="Build FM27 player ID map & lossless DLC ZIP")
    parser.add_argument("--db-dir", type=Path, default=DEFAULT_DB_DIR)
    parser.add_argument("--faces-dir", type=Path, default=DEFAULT_GRAPHICS_DIR / "Player")
    parser.add_argument("--out-map", type=Path, default=OUT_MAPPING_PATH)
    parser.add_argument("--out-zip", type=Path, default=OUT_ZIP_PATH)
    parser.add_argument("--skip-zip", action="store_true", help="Only build playerFmIds.json")
    args = parser.parse_args()

    t0 = time.time()
    sim_players = load_sim_players(SQUADS_DIR)
    print(f"Loaded {len(sim_players):,} sim-core players from {SQUADS_DIR}")

    t1 = time.time()
    faces = scan_player_faces(args.faces_dir)
    print(f"Scanned {len(faces):,} unique player face PNGs in {args.faces_dir} ({time.time()-t1:.2f}s)")

    t2 = time.time()
    db = FM27Database(args.db_dir)
    people = db.load_people()
    print(f"Loaded {len(people):,} FM27 people ({time.time()-t2:.2f}s)")

    t3 = time.time()
    matched, stage_counts = match_players(sim_players, people, faces)
    total = len(sim_players)
    n_matched = len(matched)
    pct = (n_matched / total * 100.0) if total else 0.0
    print(f"\nMatched {n_matched:,} / {total:,} players ({pct:.2f}%) in {time.time()-t3:.2f}s:")
    for stage, cnt in stage_counts.items():
        print(f"  - {stage:25s}: {cnt:5,d} ({cnt / total * 100:.2f}%)")

    # Write compact playerFmIds.json
    by_api_id: dict[str, str] = {}
    by_name_dob: dict[str, str] = {}
    for idx, sp in enumerate(sim_players):
        if idx not in matched:
            continue
        person, _stage = matched[idx]
        uid_str = str(person.uid)
        aid = sp["api_id"]
        if aid:
            by_api_id[aid] = uid_str
        if sp["born"]:
            nk = f"{norm_name(sp['name'])}|{sp['born']}"
            if nk not in by_name_dob:
                by_name_dob[nk] = uid_str

    payload = {
        "byApiId": by_api_id,
        "byNameDob": by_name_dob,
    }
    args.out_map.parent.mkdir(parents=True, exist_ok=True)
    args.out_map.write_text(
        json.dumps(payload, ensure_ascii=False, separators=(",", ":")),
        encoding="utf-8",
    )
    print(
        f"\nWrote {args.out_map} ({args.out_map.stat().st_size / 1024:.1f} KiB, "
        f"{len(by_api_id):,} api_id entries, {len(by_name_dob):,} name|dob entries)"
    )

    # Verify required spotlight players
    spotlight = [
        "Erling Haaland",
        "Kylian Mbappé",
        "Jamal Musiala",
        "Lamine Yamal",
        "Manuel Neuer",
        "Harry Kane",
        "Florian Wirtz",
        "Marvin Schwäbe",
    ]
    print("\nSpotlight player verification:")
    for target in spotlight:
        t_norm = norm_name(target)
        hits = [(i, sp) for i, sp in enumerate(sim_players) if norm_name(sp["name"]) == t_norm]
        if not hits:
            print(f"  [MISS-SIM] {target} not in sim-core squads")
            continue
        for i, sp in hits:
            m = matched.get(i)
            if m:
                p, stg = m
                sz = faces[p.uid].stat().st_size / 1024
                print(
                    f"  [OK] {sp['name']:18s} ({sp['born']}, {sp['club']}) -> "
                    f"UID {p.uid} ({p.first_name} {p.last_name}, {p.dob}, {stg}, {sz:.1f} KiB)"
                )
            else:
                print(f"  [UNMATCHED] {sp['name']} ({sp['born']}, {sp['club']})")

    if not args.skip_zip:
        t4 = time.time()
        matched_uids = [p.uid for p, _ in matched.values()]
        file_count, png_bytes, zip_bytes = build_dlc_zip(args.out_zip, matched_uids, faces)
        print(
            f"\nBuilt {args.out_zip} in {time.time()-t4:.2f}s:\n"
            f"  - Unique PNGs:  {file_count:,}\n"
            f"  - PNG total:    {png_bytes / (1024 * 1024):.2f} MiB ({png_bytes:,} bytes)\n"
            f"  - ZIP size:     {zip_bytes / (1024 * 1024):.2f} MiB ({zip_bytes:,} bytes)"
        )

    print(f"\nTotal elapsed: {time.time()-t0:.2f}s")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
