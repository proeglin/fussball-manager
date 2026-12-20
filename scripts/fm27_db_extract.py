#!/usr/bin/env python3
"""Reusable read-only FM27 database extractor (stdlib + Python 3.14+ compression.zstd).

Reads the local Football Manager 27 database under
``D:\\Programme\\Editor\\shared\\data\\database\\db\\2700\\2700_fm`` without modifying any
source files. Designed to be reused across M1 (clubs/competitions), M2 (nations/flags),
M3 (players/faces), and M4 (trophies/kits).

Binary layout notes (FM27 2700_fm):
  - ``lang_db.dat``: 12-byte TAD wrapper followed by an ``.fmf`` container
    (magic ``02 01 "fmf."``). At FMF offset 9 sits a ``uint32`` directory offset; the
    directory block (18 bytes after ``dir_off``) is Zstd-compressed and lists 400
    ``<lang>_<table>.dat`` entries (25 languages x 16 tables). File payloads start at
    FMF offset 26 and are individually Zstd-compressed.
  - Language IDs: ``8`` = English, ``11`` = German (Deutsch).
  - Tables:
      * ``<lang>_9.dat``  -> Nations (251 records)
      * ``<lang>_25.dat`` -> Competitions (8,084 records)
      * ``<lang>_3.dat``  -> Clubs (100,432 records, includes ``gender`` flag: 0=men, 1=women
                             and 0-based ``nation_index`` into Nations table)
  - ``basic_people_db.dat``: 12-byte TAD wrapper followed directly by a Zstd stream whose
    first ``uint32`` is the person count (~701k records). Exposed as a foundation for M3.
"""

from __future__ import annotations

import argparse
from compression import zstd
from dataclasses import dataclass
import json
from pathlib import Path
import struct
import sys
from typing import Dict, Iterable, List, Optional, Tuple

DEFAULT_DB_DIR = Path(r"D:\Programme\Editor\shared\data\database\db\2700\2700_fm")
DEFAULT_GRAPHICS_DIR = Path(r"K:\Football_Data")

LANG_ENGLISH = 8
LANG_GERMAN = 11

FMF_WRAPPER_OFFSET = 12
FMF_DATA_START = 26
FMF_DIR_ZSTD_OFFSET = 18


@dataclass(frozen=True)
class FmfEntry:
    name: str
    offset: int
    compressed_size: int
    uncompressed_size: int


@dataclass(frozen=True)
class Nation:
    index: int
    uid: int
    name: str
    short_name: str
    code: str
    nationality: str


@dataclass(frozen=True)
class Competition:
    uid: int
    name: str
    short_name: str
    code: str


@dataclass(frozen=True)
class Club:
    uid: int
    name: str
    short_name: str
    six_letter: str
    three_letter: str
    alt_name: str
    nickname: str
    gender: int  # 0 = men, 1 = women
    nation_index: int
    nation_uid: Optional[int]
    nation_name: Optional[str]
    nation_code: Optional[str]


@dataclass(frozen=True)
class BasicPeopleSummary:
    total_records: int
    decompressed_bytes: int


def _read_u32(buf: bytes | memoryview, pos: int) -> Tuple[int, int]:
    return struct.unpack_from("<I", buf, pos)[0], pos + 4


def _read_u16(buf: bytes | memoryview, pos: int) -> Tuple[int, int]:
    return struct.unpack_from("<H", buf, pos)[0], pos + 2


def _read_str(buf: bytes | memoryview, pos: int) -> Tuple[str, int]:
    length, pos = _read_u32(buf, pos)
    text = bytes(buf[pos : pos + length]).decode("utf-8", errors="replace")
    return text, pos + length


def decompress_zstd_dat(path: Path, header_offset: int = FMF_WRAPPER_OFFSET) -> bytes:
    """Decompress a standalone FM27 ``.dat`` file wrapped with a 12-byte TAD header."""
    raw = path.read_bytes()
    return zstd.decompress(raw[header_offset:])


class FmfArchive:
    """Read-only parser for the ``.fmf`` container embedded inside ``lang_db.dat``."""

    def __init__(self, path: Path, wrapper_offset: int = FMF_WRAPPER_OFFSET) -> None:
        self.path = path
        self._raw = path.read_bytes()
        self._fmf = memoryview(self._raw)[wrapper_offset:]
        if bytes(self._fmf[:6]) != b"\x02\x01fmf.":
            raise ValueError(f"Not a valid FMF container at offset {wrapper_offset} in {path}")

        dir_off = struct.unpack_from("<I", self._fmf, 9)[0]
        dir_dec = zstd.decompress(bytes(self._fmf[dir_off + FMF_DIR_ZSTD_OFFSET :]))

        pos = 0
        self.root_name, pos = _read_str(dir_dec, pos)
        count, pos = _read_u32(dir_dec, pos)
        self.entries: Dict[str, FmfEntry] = {}
        for _ in range(count):
            stem, pos = _read_str(dir_dec, pos)
            ext, pos = _read_str(dir_dec, pos)
            off, csize, usize = struct.unpack_from("<QQQ", dir_dec, pos)
            pos += 24 + 16  # 3x uint64 + 2x int64 timestamps
            name = f"{stem}{ext}"
            self.entries[name] = FmfEntry(
                name=name,
                offset=off,
                compressed_size=csize,
                uncompressed_size=usize,
            )

    def list_files(self, prefix: Optional[str] = None) -> List[str]:
        names = sorted(self.entries.keys())
        if prefix is not None:
            names = [n for n in names if n.startswith(prefix)]
        return names

    def read_table(self, name: str) -> bytes:
        entry = self.entries[name]
        start = FMF_DATA_START + entry.offset
        end = start + entry.compressed_size
        return zstd.decompress(bytes(self._fmf[start:end]))


class FM27Database:
    """High-level read-only interface for FM27 Nations, Competitions, Clubs, and People."""

    def __init__(self, db_dir: Path = DEFAULT_DB_DIR) -> None:
        self.db_dir = Path(db_dir)
        self.lang_db_path = self.db_dir / "lang_db.dat"
        self._archive: Optional[FmfArchive] = None

    @property
    def archive(self) -> FmfArchive:
        if self._archive is None:
            self._archive = FmfArchive(self.lang_db_path)
        return self._archive

    def load_nations(self, lang: int = LANG_ENGLISH) -> List[Nation]:
        raw = self.archive.read_table(f"{lang}_9.dat")
        count, pos = _read_u32(raw, 8)
        nations: List[Nation] = []
        for idx in range(count):
            uid, pos = _read_u32(raw, pos)
            name, pos = _read_str(raw, pos)
            pos += 1  # gender/article flag
            short_name, pos = _read_str(raw, pos)
            pos += 1
            code, pos = _read_str(raw, pos)
            nationality, pos = _read_str(raw, pos)
            extra = raw[pos]
            pos += 1
            for _ in range(extra):
                _, pos = _read_str(raw, pos)
            nations.append(
                Nation(
                    index=idx,
                    uid=uid,
                    name=name,
                    short_name=short_name,
                    code=code,
                    nationality=nationality,
                )
            )
        if pos != len(raw):
            raise ValueError(f"Nation table {lang}_9.dat trailing bytes: {pos} != {len(raw)}")
        return nations

    def load_competitions(self, lang: int = LANG_ENGLISH) -> Dict[int, Competition]:
        raw = self.archive.read_table(f"{lang}_25.dat")
        count, pos = _read_u32(raw, 8)
        comps: Dict[int, Competition] = {}
        for _ in range(count):
            uid, pos = _read_u32(raw, pos)
            name, pos = _read_str(raw, pos)
            pos += 1
            short_name, pos = _read_str(raw, pos)
            pos += 1
            code, pos = _read_str(raw, pos)
            extra = raw[pos]
            pos += 1
            for _ in range(extra):
                _, pos = _read_str(raw, pos)
            comps[uid] = Competition(uid=uid, name=name, short_name=short_name, code=code)
        if pos != len(raw):
            raise ValueError(f"Competition table {lang}_25.dat trailing bytes: {pos} != {len(raw)}")
        return comps

    def load_clubs(
        self,
        lang: int = LANG_ENGLISH,
        nations: Optional[List[Nation]] = None,
        men_only: bool = False,
    ) -> Dict[int, Club]:
        if nations is None:
            nations = self.load_nations(lang=lang)
        raw = self.archive.read_table(f"{lang}_3.dat")
        count, pos = _read_u32(raw, 8)
        clubs: Dict[int, Club] = {}
        for _ in range(count):
            uid, pos = _read_u32(raw, pos)
            name, pos = _read_str(raw, pos)
            pos += 1
            short_name, pos = _read_str(raw, pos)
            pos += 1
            six_letter, pos = _read_str(raw, pos)
            three_letter, pos = _read_str(raw, pos)
            alt_name, pos = _read_str(raw, pos)
            pos += 1
            nickname, pos = _read_str(raw, pos)
            _flag0 = raw[pos]
            gender = raw[pos + 1]
            pos += 2
            nation_index, pos = _read_u16(raw, pos)
            _extra_name, pos = _read_str(raw, pos)

            if men_only and gender != 0:
                continue

            nat = nations[nation_index] if nation_index < len(nations) else None
            clubs[uid] = Club(
                uid=uid,
                name=name,
                short_name=short_name,
                six_letter=six_letter,
                three_letter=three_letter,
                alt_name=alt_name,
                nickname=nickname,
                gender=gender,
                nation_index=nation_index,
                nation_uid=nat.uid if nat else None,
                nation_name=nat.name if nat else None,
                nation_code=nat.code if nat else None,
            )
        if pos != len(raw):
            raise ValueError(f"Club table {lang}_3.dat trailing bytes: {pos} != {len(raw)}")
        return clubs

    def read_basic_people_summary(self) -> BasicPeopleSummary:
        """Proof-of-concept reader for ``basic_people_db.dat`` (foundation for M3)."""
        people_path = self.db_dir / "basic_people_db.dat"
        dec = decompress_zstd_dat(people_path)
        total_records = struct.unpack_from("<I", dec, 0)[0]
        return BasicPeopleSummary(total_records=total_records, decompressed_bytes=len(dec))


def index_graphics_pack(directory: Path, suffix: str) -> Dict[int, Path]:
    """Index ``<ID><suffix>`` PNG files in a graphics directory, ignoring dotfiles."""
    result: Dict[int, Path] = {}
    if not directory.is_dir():
        return result
    for entry in directory.iterdir():
        if not entry.is_file():
            continue
        name = entry.name
        if name.startswith(".") or not name.endswith(suffix):
            continue
        stem = name[: -len(suffix)]
        if stem.isdigit():
            result[int(stem)] = entry
    return result


def verify_database(db_dir: Path) -> int:
    db = FM27Database(db_dir)
    nations = db.load_nations(LANG_ENGLISH)
    comps = db.load_competitions(LANG_ENGLISH)
    clubs = db.load_clubs(LANG_ENGLISH, nations=nations)
    people = db.read_basic_people_summary()

    print(f"FMF root: {db.archive.root_name}, tables: {len(db.archive.entries)}")
    print(f"Nations:      {len(nations):,}")
    print(f"Competitions: {len(comps):,}")
    print(f"Clubs:        {len(clubs):,} (men: {sum(1 for c in clubs.values() if c.gender == 0):,})")
    print(
        f"People (M3):  {people.total_records:,} records "
        f"({people.decompressed_bytes / (1024 * 1024):.1f} MiB decompressed)"
    )

    known_clubs = {915: "FC Bayern", 679: "Manchester City", 1708: "Barcelona", 1736: "R. Madrid"}
    print("\nKnown clubs verification:")
    ok = True
    for uid, expected in known_clubs.items():
        club = clubs.get(uid)
        found = club is not None and expected.lower() in club.name.lower() and club.gender == 0
        status = "OK" if found else "FAIL"
        print(f"  [{status}] {uid}: {club.name if club else None} ({club.nation_code if club else '?'})")
        if not found:
            ok = False

    known_comps = {
        22: "Bundesliga",
        11: "Premier League",
        1301394: "UEFA Champions League",
    }
    print("\nKnown competitions verification:")
    for uid, expected in known_comps.items():
        comp = comps.get(uid)
        found = comp is not None and expected.lower() in comp.name.lower()
        status = "OK" if found else "FAIL"
        print(f"  [{status}] {uid}: {comp.name if comp else None}")
        if not found:
            ok = False

    return 0 if ok else 1


def main(argv: Optional[Iterable[str]] = None) -> int:
    parser = argparse.ArgumentParser(description="Read-only FM27 database extractor")
    parser.add_argument("--db-dir", type=Path, default=DEFAULT_DB_DIR)
    parser.add_argument("--verify", action="store_true", help="Verify FMF & core table parsing")
    parser.add_argument("--search-club", type=str, help="Search men's clubs by substring")
    parser.add_argument("--search-comp", type=str, help="Search competitions by substring")
    parser.add_argument("--lang", type=int, default=LANG_ENGLISH, help="Language ID (8=EN, 11=DE)")
    args = parser.parse_args(list(argv) if argv is not None else None)

    if args.verify:
        return verify_database(args.db_dir)

    db = FM27Database(args.db_dir)
    if args.search_club:
        q = args.search_club.lower()
        clubs = db.load_clubs(lang=args.lang, men_only=True)
        for c in clubs.values():
            if q in c.name.lower() or q in c.short_name.lower():
                print(f"{c.uid:10d} | {c.nation_code or '???'} | {c.name} ({c.short_name})")
        return 0

    if args.search_comp:
        q = args.search_comp.lower()
        comps = db.load_competitions(lang=args.lang)
        for c in comps.values():
            if q in c.name.lower() or q in c.short_name.lower():
                print(f"{c.uid:10d} | {c.code:5s} | {c.name} ({c.short_name})")
        return 0

    parser.print_help()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
