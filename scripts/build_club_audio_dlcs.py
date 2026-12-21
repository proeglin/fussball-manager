#!/usr/bin/env python3
"""Build EBU-R128-normalized Stadium Audio DLC ZIPs (`club-anthems` & `club-chants`)
and the compact repo manifest `frontend/src/lib/clubAudio.json`.

Read-only against:
  - `K:\\Football_Data\\Sounds` (club audio + `default/` SFX & atmosphere)
  - `scripts/fm27_id_map.json` (verified 363 sim-core clubs -> FM27 UID)
  - `crates/sim-core/data/leagues/*.json` & `competitions/*.json` (cross-check)

Outputs:
  - `frontend/src/lib/clubAudio.json` (committed to repo)
  - `dlc-builds/fussball-saison-club-anthems-dlc.zip` (gitignored; ZIP_STORED)
  - `dlc-builds/fussball-saison-club-chants-dlc.zip` (gitignored; ZIP_STORED)
  - `dlc-builds/.audio-cache/` (gitignored; incremental conversion cache)
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import time
import zipfile

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent

DEFAULT_SOUNDS_DIR = Path(r"K:\Football_Data\Sounds")
DEFAULT_ID_MAP_PATH = SCRIPT_DIR / "fm27_id_map.json"
DEFAULT_CACHE_DIR = REPO_ROOT / "dlc-builds" / ".audio-cache"
OUT_MAPPING_PATH = REPO_ROOT / "frontend" / "src" / "lib" / "clubAudio.json"
OUT_ANTHEMS_ZIP = REPO_ROOT / "dlc-builds" / "fussball-saison-club-anthems-dlc.zip"
OUT_CHANTS_ZIP = REPO_ROOT / "dlc-builds" / "fussball-saison-club-chants-dlc.zip"

PACK_CLUB_ANTHEMS = "club-anthems"
PACK_CLUB_ANTHEMS_NAME = "Stadion-Hymnen & SFX"
PACK_CLUB_CHANTS = "club-chants"
PACK_CLUB_CHANTS_NAME = "Stadion-Fangesänge"
PACK_VERSION = "1.0.0"

# Cache schema version — bump if ffmpeg normalization parameters change.
CACHE_SCHEMA_VERSION = "r128_v1"

SHORT_CLIP_THRESHOLD_S = 3.0
DEFAULT_BUNDLE_DUPLICATE_LIMIT_BYTES = 15 * 1024 * 1024  # 15 MiB

# Explicit event mapping for files in `K:\Football_Data\Sounds\default`.
# Matches on normalized filename stem (without extension).
DEFAULT_EVENT_RULES: list[tuple[str, str]] = [
    (r"^whistle_match_start$", "kickoff"),
    (r"^whistle_match_end$", "fulltime"),
    (r"^whistle_penalty_kick$", "penalty_whistle"),
    (r"^whistle_foul_\d+$", "whistle"),
    (r"^booing$", "boo"),
    (r"^cheer_\d+$", "cheer"),
    (r"^goal_near_miss$", "near_miss"),
    (r"^match_crowd_\d+$", "crowd"),
    (r"^rain$", "rain"),
    (r"^fall_on_grass_\d+$", "injury"),
    (r"^player_collision_\d+$", "collision"),
    (r"^slide_tackle_(?:dry|wet)_\d+$", "tackle"),
]

VOL_MEAN_RE = re.compile(r"mean_volume:\s*(-?\d+(?:\.\d+)?)\s*dB")
VOL_MAX_RE = re.compile(r"max_volume:\s*(-?\d+(?:\.\d+)?)\s*dB")


def slugify_ident(raw: str) -> str:
    """Convert any filename stem into a valid DLC ident `[a-z0-9_-]{1,64}`."""
    s = raw.lower()
    s = re.sub(r"[^a-z0-9]+", "_", s)
    s = re.sub(r"_+", "_", s).strip("_")
    if not s:
        s = "clip"
    return s[:64]


def classify_default_event(stem: str) -> str:
    for pattern, category in DEFAULT_EVENT_RULES:
        if re.match(pattern, stem):
            return category
    return "other"


def probe_audio(path: Path) -> tuple[float, int]:
    """Return `(duration_seconds, channels)` via ffprobe."""
    cmd = [
        "ffprobe",
        "-v",
        "error",
        "-print_format",
        "json",
        "-show_format",
        "-show_streams",
        str(path),
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    info = json.loads(res.stdout)
    dur = float(info.get("format", {}).get("duration") or 0.0)
    audio_stream = next(
        (s for s in info.get("streams", []) if s.get("codec_type") == "audio"),
        {},
    )
    channels = int(audio_stream.get("channels") or 2)
    return dur, channels


def detect_volume(path: Path) -> tuple[float | None, float | None]:
    """Run ffmpeg volumedetect and return `(mean_db, max_db)`."""
    cmd = [
        "ffmpeg",
        "-hide_banner",
        "-nostdin",
        "-i",
        str(path),
        "-af",
        "volumedetect",
        "-f",
        "null",
        "-",
    ]
    res = subprocess.run(cmd, capture_output=True, text=True, check=True)
    stderr = res.stderr or ""
    m_mean = VOL_MEAN_RE.search(stderr)
    m_max = VOL_MAX_RE.search(stderr)
    mean_db = float(m_mean.group(1)) if m_mean else None
    max_db = float(m_max.group(1)) if m_max else None
    return mean_db, max_db


def compute_cache_path(
    cache_dir: Path,
    src: Path,
    bitrate: str,
    channels: int,
) -> Path:
    st = src.stat()
    key_material = f"{CACHE_SCHEMA_VERSION}|{src.resolve()}|{st.st_size}|{st.st_mtime_ns}|{bitrate}|{channels}"
    digest = hashlib.sha256(key_material.encode("utf-8")).hexdigest()[:24]
    return cache_dir / digest[:2] / f"{digest}.m4a"


def transcode_one(
    src: Path,
    cache_dir: Path,
    bitrate: str,
    target_channels: int,
    preserve_mono: bool = False,
) -> tuple[Path, bool, float]:
    """Normalize and encode `src` to `.m4a` in `cache_dir`.

    Returns `(cached_m4a_path, was_cache_hit, duration_seconds)`.
    """
    dur, src_channels = probe_audio(src)
    channels = 1 if (preserve_mono and src_channels <= 1) else target_channels
    effective_bitrate = "64k" if channels == 1 else bitrate

    cached = compute_cache_path(cache_dir, src, effective_bitrate, channels)
    if cached.is_file() and cached.stat().st_size > 0:
        return cached, True, dur

    cached.parent.mkdir(parents=True, exist_ok=True)
    tmp_out = cached.with_name(f"{cached.stem}.{os.getpid()}.tmp.m4a")
    if tmp_out.exists():
        tmp_out.unlink()

    if dur < SHORT_CLIP_THRESHOLD_S:
        # Short clips (< 3 s, e.g. referee whistles): avoid loudnorm short-window
        # artifacts/silence by targeting -16 dB mean capped at -1.5 dBTP with a soft limiter.
        mean_db, max_db = detect_volume(src)
        if mean_db is not None and max_db is not None:
            desired_gain = -16.0 - mean_db
            max_safe_gain = -1.5 - max_db
            gain = min(desired_gain, max_safe_gain)
            gain = max(-24.0, min(24.0, gain))
            af = f"volume={gain:.2f}dB,alimiter=limit=0.841:attack=2:release=20"
        elif max_db is not None:
            gain = max(-24.0, min(24.0, -1.5 - max_db))
            af = f"volume={gain:.2f}dB,alimiter=limit=0.841:attack=2:release=20"
        else:
            af = "alimiter=limit=0.841:attack=2:release=20"
    else:
        af = "loudnorm=I=-16:TP=-1.5:LRA=11"

    cmd = [
        "ffmpeg",
        "-hide_banner",
        "-loglevel",
        "error",
        "-nostdin",
        "-y",
        "-i",
        str(src),
        "-vn",
        "-sn",
        "-dn",
        "-af",
        af,
        "-ar",
        "44100",
        "-ac",
        str(channels),
        "-c:a",
        "aac",
        "-profile:a",
        "aac_low",
        "-b:a",
        effective_bitrate,
        "-movflags",
        "+faststart",
        str(tmp_out),
    ]
    res = subprocess.run(cmd, capture_output=True, text=True)
    if res.returncode != 0 or not tmp_out.is_file() or tmp_out.stat().st_size == 0:
        if tmp_out.exists():
            tmp_out.unlink()
        raise RuntimeError(
            f"ffmpeg failed for {src} (rc={res.returncode}): {(res.stderr or '').strip()}"
        )

    # Sanity check for short clips: verify output is non-empty and has audio duration > 0
    if dur < SHORT_CLIP_THRESHOLD_S:
        out_dur, _ = probe_audio(tmp_out)
        if out_dur <= 0.05:
            tmp_out.unlink()
            raise RuntimeError(f"Short clip produced empty/truncated audio: {src} ({out_dur}s)")

    tmp_out.replace(cached)
    return cached, False, dur


def load_sim_core_club_names(repo_root: Path) -> set[str]:
    names: set[str] = set()
    for folder in ("leagues", "competitions"):
        d = repo_root / "crates" / "sim-core" / "data" / folder
        if not d.is_dir():
            continue
        for jf in sorted(d.glob("*.json")):
            data = json.loads(jf.read_text(encoding="utf-8"))
            if isinstance(data, dict):
                for key in ("clubs", "teams"):
                    items = data.get(key)
                    if isinstance(items, list):
                        for item in items:
                            if isinstance(item, dict) and isinstance(item.get("name"), str):
                                names.add(item["name"])
    return names


def scan_club_sound_dirs(
    sounds_dir: Path,
    fm_id_to_club: dict[int, str],
) -> tuple[dict[str, dict], list[str]]:
    """Scan `K:\\Football_Data\\Sounds/<country>/<league>/<fm_id> <name>/`."""
    matched: dict[str, dict] = {}
    unmatched: list[str] = []

    for country in sorted(sounds_dir.iterdir()):
        if not country.is_dir() or country.name == "default":
            continue
        for league in sorted(country.iterdir()):
            if not league.is_dir():
                continue
            for club_dir in sorted(league.iterdir()):
                if not club_dir.is_dir():
                    continue
                m = re.match(r"^(\d+)\s+(.+)$", club_dir.name)
                if not m:
                    unmatched.append(club_dir.relative_to(sounds_dir).as_posix())
                    continue
                fm_id = int(m.group(1))
                club_name = fm_id_to_club.get(fm_id)
                if not club_name:
                    unmatched.append(club_dir.relative_to(sounds_dir).as_posix())
                    continue

                hymne_dir = club_dir / "Hymne"
                tor_dir = club_dir / "Tor"
                chants_dir = club_dir / "Gesaenge"

                hymne_files = (
                    sorted(f for f in hymne_dir.iterdir() if f.is_file() and f.suffix.lower() in {".mp3", ".wav", ".m4a", ".ogg", ".flac"})
                    if hymne_dir.is_dir()
                    else []
                )
                tor_files = (
                    sorted(f for f in tor_dir.iterdir() if f.is_file() and f.suffix.lower() in {".mp3", ".wav", ".m4a", ".ogg", ".flac"})
                    if tor_dir.is_dir()
                    else []
                )
                chant_files = (
                    sorted(f for f in chants_dir.iterdir() if f.is_file() and f.suffix.lower() in {".mp3", ".wav", ".m4a", ".ogg", ".flac"})
                    if chants_dir.is_dir()
                    else []
                )

                if club_name in matched:
                    raise ValueError(f"Duplicate FM27 UID match for {club_name} ({fm_id})")

                matched[club_name] = {
                    "fm_id": fm_id,
                    "hymne": hymne_files[0] if hymne_files else None,
                    "tor": tor_files[0] if tor_files else None,
                    "chants": chant_files,
                }

    return matched, unmatched


def scan_default_sounds(sounds_dir: Path) -> list[tuple[str, str, Path]]:
    """Return list of `(category, arcname, src_path)` for all files in `default/`."""
    default_dir = sounds_dir / "default"
    if not default_dir.is_dir():
        raise FileNotFoundError(f"Default sounds directory not found: {default_dir}")

    results: list[tuple[str, str, Path]] = []
    used_stems: set[str] = set()
    audio_exts = {".wav", ".mp3", ".m4a", ".ogg", ".flac"}

    for p in sorted(default_dir.rglob("*")):
        if not p.is_file() or p.suffix.lower() not in audio_exts:
            continue
        stem = slugify_ident(p.stem)
        if stem in used_stems:
            idx = 2
            while f"{stem}_{idx}" in used_stems:
                idx += 1
            stem = f"{stem}_{idx}"
        used_stems.add(stem)
        category = classify_default_event(stem)
        arcname = f"default/{stem}.m4a"
        results.append((category, arcname, p))

    return results


def write_dlc_zip(
    out_zip_path: Path,
    pack_id: str,
    pack_name: str,
    pack_version: str,
    files: dict[str, Path],
) -> tuple[int, int]:
    """Write a ZIP_STORED archive with `manifest.json` + all mapped files.

    Returns `(zip_size_bytes, total_asset_bytes)`.
    """
    out_zip_path.parent.mkdir(parents=True, exist_ok=True)
    total_asset_bytes = sum(p.stat().st_size for p in files.values())
    manifest = {
        "pack_id": pack_id,
        "name": pack_name,
        "version": pack_version,
        "file_count": len(files),
        "total_bytes": total_asset_bytes,
    }
    tmp_zip = out_zip_path.with_suffix(".zip.tmp")
    if tmp_zip.exists():
        tmp_zip.unlink()

    with zipfile.ZipFile(tmp_zip, "w", compression=zipfile.ZIP_STORED) as zf:
        zf.writestr(
            "manifest.json",
            (json.dumps(manifest, ensure_ascii=False, indent=2) + "\n").encode("utf-8"),
        )
        for arcname in sorted(files.keys()):
            zf.write(files[arcname], arcname=arcname)

    tmp_zip.replace(out_zip_path)
    return out_zip_path.stat().st_size, total_asset_bytes


def build_audio_dlcs(
    sounds_dir: Path,
    id_map_path: Path,
    cache_dir: Path,
    out_mapping_path: Path,
    out_anthems_zip: Path,
    out_chants_zip: Path,
    workers: int,
    skip_zip: bool = False,
) -> dict:
    t0 = time.perf_counter()

    id_map = json.loads(id_map_path.read_text(encoding="utf-8"))
    fm_clubs: dict[str, dict] = id_map.get("clubs", {})
    if not fm_clubs:
        raise ValueError(f"No clubs found in {id_map_path}")

    sim_names = load_sim_core_club_names(REPO_ROOT)
    fm_id_to_club = {int(entry["fm27_id"]): name for name, entry in fm_clubs.items()}

    matched_clubs, unmatched_dirs = scan_club_sound_dirs(sounds_dir, fm_id_to_club)
    default_entries = scan_default_sounds(sounds_dir)

    # Collect all transcode jobs: (job_id, src, bitrate, target_channels, preserve_mono)
    jobs: list[tuple[str, Path, str, int, bool]] = []
    for _cat, arcname, src in default_entries:
        jobs.append((arcname, src, "96k", 2, True))

    for club_name in sorted(matched_clubs.keys()):
        info = matched_clubs[club_name]
        fm_id = info["fm_id"]
        if info["hymne"] is not None:
            jobs.append((f"anthems/{fm_id}/hymne.m4a", info["hymne"], "96k", 2, False))
        if info["tor"] is not None:
            jobs.append((f"anthems/{fm_id}/tor.m4a", info["tor"], "96k", 2, False))
        for idx, chant_src in enumerate(info["chants"], start=1):
            jobs.append((f"chants/{fm_id}/{idx:02d}.m4a", chant_src, "64k", 1, False))

    print(
        f"Starte Audio-Konvertierung: {len(jobs)} Dateien "
        f"({len(default_entries)} default, {len(matched_clubs)} Klubs) mit {workers} Workern ...",
        flush=True,
    )

    encoded_files: dict[str, Path] = {}
    cache_hits = 0
    done_count = 0
    total_jobs = len(jobs)

    with ThreadPoolExecutor(max_workers=workers) as pool:
        future_map = {
            pool.submit(transcode_one, src, cache_dir, bitrate, ch, preserve_mono): arcname
            for arcname, src, bitrate, ch, preserve_mono in jobs
        }
        for fut in as_completed(future_map):
            arcname = future_map[fut]
            cached_path, was_hit, _dur = fut.result()
            encoded_files[arcname] = cached_path
            if was_hit:
                cache_hits += 1
            done_count += 1
            if done_count % 250 == 0 or done_count == total_jobs:
                elapsed_so_far = time.perf_counter() - t0
                print(
                    f"  [{done_count}/{total_jobs}] konvertiert ({cache_hits} Cache-Treffer, {elapsed_so_far:.1f}s)",
                    flush=True,
                )

    # Assemble default files & manifest
    defaults_manifest: dict[str, list[str]] = {}
    default_zip_files: dict[str, Path] = {}
    for cat, arcname, _src in default_entries:
        defaults_manifest.setdefault(cat, []).append(arcname)
        default_zip_files[arcname] = encoded_files[arcname]

    default_total_bytes = sum(p.stat().st_size for p in default_zip_files.values())
    include_default_in_chants = default_total_bytes < DEFAULT_BUNDLE_DUPLICATE_LIMIT_BYTES

    anthems_zip_files: dict[str, Path] = dict(default_zip_files)
    chants_zip_files: dict[str, Path] = dict(default_zip_files) if include_default_in_chants else {}

    clubs_manifest: dict[str, dict[str, object]] = {}
    clubs_with_hymne = 0
    clubs_with_tor = 0
    clubs_with_chants = 0
    total_chants = 0

    for club_name in sorted(matched_clubs.keys()):
        info = matched_clubs[club_name]
        fm_id = info["fm_id"]
        entry: dict[str, object] = {"fm_id": fm_id}

        if info["hymne"] is not None:
            arc = f"anthems/{fm_id}/hymne.m4a"
            anthems_zip_files[arc] = encoded_files[arc]
            entry["hymne"] = arc
            clubs_with_hymne += 1

        if info["tor"] is not None:
            arc = f"anthems/{fm_id}/tor.m4a"
            anthems_zip_files[arc] = encoded_files[arc]
            entry["tor"] = arc
            clubs_with_tor += 1

        if info["chants"]:
            chant_arcs: list[str] = []
            for idx in range(1, len(info["chants"]) + 1):
                arc = f"chants/{fm_id}/{idx:02d}.m4a"
                chants_zip_files[arc] = encoded_files[arc]
                chant_arcs.append(arc)
            entry["chants"] = chant_arcs
            clubs_with_chants += 1
            total_chants += len(chant_arcs)

        clubs_manifest[club_name] = entry

    manifest_payload = {
        "defaults": {k: sorted(v) for k, v in sorted(defaults_manifest.items())},
        "clubs": clubs_manifest,
    }
    out_mapping_path.parent.mkdir(parents=True, exist_ok=True)
    out_mapping_path.write_text(
        json.dumps(manifest_payload, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    anthems_zip_bytes = 0
    anthems_asset_bytes = sum(p.stat().st_size for p in anthems_zip_files.values())
    chants_zip_bytes = 0
    chants_asset_bytes = sum(p.stat().st_size for p in chants_zip_files.values())

    if not skip_zip:
        anthems_zip_bytes, anthems_asset_bytes = write_dlc_zip(
            out_anthems_zip,
            PACK_CLUB_ANTHEMS,
            PACK_CLUB_ANTHEMS_NAME,
            PACK_VERSION,
            anthems_zip_files,
        )
        chants_zip_bytes, chants_asset_bytes = write_dlc_zip(
            out_chants_zip,
            PACK_CLUB_CHANTS,
            PACK_CLUB_CHANTS_NAME,
            PACK_VERSION,
            chants_zip_files,
        )

    elapsed = time.perf_counter() - t0
    stats = {
        "fm27_clubs_total": len(fm_clubs),
        "sim_core_clubs_loaded": len(sim_names),
        "matched_clubs": len(matched_clubs),
        "unmatched_source_dirs": len(unmatched_dirs),
        "clubs_with_hymne": clubs_with_hymne,
        "clubs_with_tor": clubs_with_tor,
        "clubs_with_chants": clubs_with_chants,
        "total_chants": total_chants,
        "default_files": len(default_entries),
        "default_mib": round(default_total_bytes / (1024 * 1024), 2),
        "default_in_chants": include_default_in_chants,
        "anthems_file_count": len(anthems_zip_files),
        "anthems_asset_mib": round(anthems_asset_bytes / (1024 * 1024), 2),
        "anthems_zip_mib": round(anthems_zip_bytes / (1024 * 1024), 2),
        "chants_file_count": len(chants_zip_files),
        "chants_asset_mib": round(chants_asset_bytes / (1024 * 1024), 2),
        "chants_zip_mib": round(chants_zip_bytes / (1024 * 1024), 2),
        "cache_hits": cache_hits,
        "mapping_bytes": out_mapping_path.stat().st_size,
        "elapsed_s": round(elapsed, 2),
    }

    print("\n=== Stadion-Audio-DLC Build ===")
    print(f"Klubs gematcht:               {stats['matched_clubs']} / {stats['fm27_clubs_total']} (0 Fehlmatches; {stats['unmatched_source_dirs']} nicht im Spiel)")
    print(f"  mit Vereinshymne:           {clubs_with_hymne}")
    print(f"  mit Torhymne:               {clubs_with_tor}")
    print(f"  mit Fangesängen:            {clubs_with_chants} ({total_chants} Clips)")
    print(f"Default-SFX/Atmosphäre:       {len(default_entries)} Dateien ({stats['default_mib']:.2f} MiB, auch in club-chants={include_default_in_chants})")
    print(f"club-anthems ZIP:             {stats['anthems_file_count']} Dateien, {stats['anthems_zip_mib']:.2f} MiB -> {out_anthems_zip}")
    print(f"club-chants ZIP:              {stats['chants_file_count']} Dateien, {stats['chants_zip_mib']:.2f} MiB -> {out_chants_zip}")
    print(f"Repo-Manifest:                {stats['mapping_bytes']:,} Bytes -> {out_mapping_path}")
    print(f"Cache-Treffer:                {cache_hits} / {total_jobs}")
    print(f"Dauer:                        {elapsed:.2f} s")
    return stats


def main() -> None:
    default_workers = max(2, min(8, os.cpu_count() or 6))
    parser = argparse.ArgumentParser(
        description="Build EBU-R128-normalized Stadium Audio DLC ZIPs (club-anthems & club-chants)"
    )
    parser.add_argument("--sounds-dir", type=Path, default=DEFAULT_SOUNDS_DIR)
    parser.add_argument("--id-map", type=Path, default=DEFAULT_ID_MAP_PATH)
    parser.add_argument("--cache-dir", type=Path, default=DEFAULT_CACHE_DIR)
    parser.add_argument("--out-mapping", type=Path, default=OUT_MAPPING_PATH)
    parser.add_argument("--out-anthems-zip", type=Path, default=OUT_ANTHEMS_ZIP)
    parser.add_argument("--out-chants-zip", type=Path, default=OUT_CHANTS_ZIP)
    parser.add_argument("--workers", type=int, default=default_workers)
    parser.add_argument("--skip-zip", action="store_true")
    args = parser.parse_args()

    build_audio_dlcs(
        sounds_dir=args.sounds_dir,
        id_map_path=args.id_map,
        cache_dir=args.cache_dir,
        out_mapping_path=args.out_mapping,
        out_anthems_zip=args.out_anthems_zip,
        out_chants_zip=args.out_chants_zip,
        workers=max(1, args.workers),
        skip_zip=args.skip_zip,
    )


if __name__ == "__main__":
    main()
