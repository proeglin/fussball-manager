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
import datetime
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


@dataclass(frozen=True)
class Person:
    uid: int
    db_id: int
    person_type: int  # 1=non-player, 2=player, 3=official, 4=journalist, 5=hall-of-fame
    first_name: str
    last_name: str
    common_name: str
    full_name: str
    dob: Optional[str]  # ISO YYYY-MM-DD
    nation_index: Optional[int]
    nation_code: Optional[str]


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
        self.client_db_path = self.db_dir / "client_db.dat"
        self._archive: Optional[FmfArchive] = None
        self._client_archive: Optional[FmfArchive] = None

    @property
    def archive(self) -> FmfArchive:
        if self._archive is None:
            self._archive = FmfArchive(self.lang_db_path)
        return self._archive

    @property
    def client_archive(self) -> FmfArchive:
        if self._client_archive is None:
            self._client_archive = FmfArchive(self.client_db_path)
        return self._client_archive

    def load_name_tables(self) -> Tuple[List[str], List[str], List[str]]:
        """Load FM27 first-, last-, and common-name string tables from ``client_db.dat``."""
        tables: List[List[str]] = []
        for idx in range(3):
            raw = self.client_archive.read_table(f"name_table_extra_{idx}.dat")
            count, pos = _read_u32(raw, 8)
            arr: List[str] = []
            for _ in range(count):
                _, pos = _read_u32(raw, pos)
                text, pos = _read_str(raw, pos)
                arr.append(text)
            if pos != len(raw):
                raise ValueError(
                    f"Name table name_table_extra_{idx}.dat trailing bytes: {pos} != {len(raw)}"
                )
            tables.append(arr)
        return tables[0], tables[1], tables[2]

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

    def load_people(
        self,
        nations: Optional[List[Nation]] = None,
        player_types: Optional[set[int]] = None,
    ) -> List[Person]:
        """Extract people (UID, names, DOB, nation) from ``people_db.dat`` + ``client_db.dat``.

        ``people_db.dat`` holds all ~701,095 person records sequentially; each record begins with
        ``(db_id: u32, person_type: u8)`` and terminates with ``(db_id: u32, uid: u32, uid: u32)``.
        Names reference ``name_table_extra_{0,1,2}.dat`` in ``client_db.dat`` (first/last/common),
        followed by an optional UTF-8 full name and ``(day_of_year: u16, year: u16)``.
        """
        if nations is None:
            nations = self.load_nations(LANG_ENGLISH)
        first_names, last_names, common_names = self.load_name_tables()
        n0, n1, n2 = len(first_names), len(last_names), len(common_names)
        nation_codes = [n.code for n in nations]
        n_nations = len(nation_codes)

        dec = decompress_zstd_dat(self.db_dir / "people_db.dat")
        n_records = struct.unpack_from("<I", dec, 2)[0]
        total_len = len(dec)

        def _parse_name_slot(
            rec: bytes, off: int, max_idx: int, table: List[str]
        ) -> Optional[Tuple[str, int]]:
            if off + 5 > len(rec):
                return None
            idx = struct.unpack_from("<I", rec, off)[0]
            flag = rec[off + 4]
            if idx != 0xFFFFFFFF and idx >= max_idx:
                return None
            base_name = "" if idx == 0xFFFFFFFF else table[idx]
            if flag == 0:
                return base_name, off + 5
            if flag == 1:
                if off + 9 > len(rec):
                    return None
                slen = struct.unpack_from("<I", rec, off + 5)[0]
                if slen > 120 or off + 9 + slen + 15 > len(rec):
                    return None
                override = rec[off + 9 : off + 9 + slen].decode("utf-8", errors="replace")
                # Inline override payload: slen(4) + utf8(slen) + repeated_idx(4) + hash(4) + u16 + ...
                # Advance past repeated_idx + 11..13 trailing bytes by scanning for next valid slot.
                end_str = off + 9 + slen
                if struct.unpack_from("<I", rec, end_str)[0] != idx:
                    return None
                return override or base_name, end_str + 15
            return None

        people: List[Person] = []
        pos = 6
        parsed = 0
        while pos + 16 <= total_len and parsed < n_records:
            db_id = struct.unpack_from("<I", dec, pos)[0]
            ptype = dec[pos + 4]
            pat = struct.pack("<I", db_id)
            search_start = pos + 5
            found = -1
            while True:
                idx = dec.find(pat, search_start)
                if idx == -1 or idx + 12 > total_len:
                    break
                u1, u2 = struct.unpack_from("<II", dec, idx + 4)
                if u1 == u2 and u1 != 0 and u1 != 0xFFFFFFFF:
                    if parsed + 1 == n_records:
                        found = idx
                        break
                    elif idx + 17 <= total_len:
                        next_db_id = struct.unpack_from("<I", dec, idx + 12)[0]
                        next_ptype = dec[idx + 16]
                        if next_db_id < n_records and 1 <= next_ptype <= 6:
                            found = idx
                            break
                search_start = idx + 1
            if found == -1:
                break

            uid = struct.unpack_from("<I", dec, found + 4)[0]
            rec_end = found
            next_pos = found + 12

            if player_types is None or ptype in player_types:
                if ptype == 5:
                    # Hall-of-fame / retired compact record: full name only, no DOB
                    if pos + 13 <= rec_end:
                        slen = struct.unpack_from("<I", dec, pos + 9)[0]
                        if slen <= 120 and pos + 13 + slen <= rec_end:
                            full_n = dec[pos + 13 : pos + 13 + slen].decode(
                                "utf-8", errors="replace"
                            )
                            people.append(
                                Person(
                                    uid=uid,
                                    db_id=db_id,
                                    person_type=ptype,
                                    first_name="",
                                    last_name="",
                                    common_name="",
                                    full_name=full_n,
                                    dob=None,
                                    nation_index=None,
                                    nation_code=None,
                                )
                            )
                else:
                    rec = dec[pos:rec_end]
                    rlen = len(rec)
                    fn = ln = cn = full_n = ""
                    dob: Optional[str] = None
                    nat_idx: Optional[int] = None
                    matched = False

                    sp = 31
                    while True:
                        p = rec.find(b"\x03\x01", sp)
                        if p == -1 or p + 6 > rlen:
                            break
                        cand_nat = struct.unpack_from("<I", rec, p + 2)[0]
                        if cand_nat < n_nations:
                            doy, year = struct.unpack_from("<HH", rec, p - 12)
                            if 1 <= doy <= 366 and 1915 <= year <= 2018:
                                # Fast path: all 3 name slots have flag == 0 and empty full_name
                                o0 = p - 31
                                if (
                                    o0 >= 5
                                    and rec[o0 + 4] == 0
                                    and rec[o0 + 9] == 0
                                    and rec[o0 + 14] == 0
                                ):
                                    fn_i, _, ln_i, _, cn_i, _, slen = struct.unpack_from(
                                        "<IBIBIBI", rec, o0
                                    )
                                    if (
                                        slen == 0
                                        and (fn_i < n0 or fn_i == 0xFFFFFFFF)
                                        and (ln_i < n1 or ln_i == 0xFFFFFFFF)
                                        and (cn_i < n2 or cn_i == 0xFFFFFFFF)
                                        and not (
                                            fn_i == 0xFFFFFFFF
                                            and ln_i == 0xFFFFFFFF
                                            and cn_i == 0xFFFFFFFF
                                        )
                                    ):
                                        fn = "" if fn_i == 0xFFFFFFFF else first_names[fn_i]
                                        ln = "" if ln_i == 0xFFFFFFFF else last_names[ln_i]
                                        cn = "" if cn_i == 0xFFFFFFFF else common_names[cn_i]
                                        dob = (
                                            datetime.date(year, 1, 1)
                                            + datetime.timedelta(days=doy - 1)
                                        ).isoformat()
                                        nat_idx = cand_nat
                                        matched = True
                                        break
                                # Non-empty full_name with flag == 0 on all 3 name slots
                                max_slen = min(120, p - 36)
                                for slen_try in range(1, max_slen + 1):
                                    o = p - 31 - slen_try
                                    if (
                                        struct.unpack_from("<I", rec, o + 15)[0] == slen_try
                                        and rec[o + 4] == 0
                                        and rec[o + 9] == 0
                                        and rec[o + 14] == 0
                                    ):
                                        fn_i, _, ln_i, _, cn_i = struct.unpack_from("<IBIBI", rec, o)
                                        if (
                                            (fn_i < n0 or fn_i == 0xFFFFFFFF)
                                            and (ln_i < n1 or ln_i == 0xFFFFFFFF)
                                            and (cn_i < n2 or cn_i == 0xFFFFFFFF)
                                            and not (
                                                fn_i == 0xFFFFFFFF
                                                and ln_i == 0xFFFFFFFF
                                                and cn_i == 0xFFFFFFFF
                                            )
                                        ):
                                            fn = "" if fn_i == 0xFFFFFFFF else first_names[fn_i]
                                            ln = "" if ln_i == 0xFFFFFFFF else last_names[ln_i]
                                            cn = "" if cn_i == 0xFFFFFFFF else common_names[cn_i]
                                            full_n = rec[o + 19 : o + 19 + slen_try].decode(
                                                "utf-8", errors="replace"
                                            )
                                            dob = (
                                                datetime.date(year, 1, 1)
                                                + datetime.timedelta(days=doy - 1)
                                            ).isoformat()
                                            nat_idx = cand_nat
                                            matched = True
                                            break
                                if matched:
                                    break
                                # Fallback for inline localized name overrides (flag == 1):
                                # scan forward from the last 1900-01-01 sentinel before dob.
                                s_idx = rec.rfind(b"\x01\x00\x6c\x07", 0, p - 12)
                                if s_idx != -1:
                                    for delta in (13, 12, 11, 14):
                                        cur = s_idx + delta
                                        r_fn = _parse_name_slot(rec, cur, n0, first_names)
                                        if r_fn is None:
                                            continue
                                        fn_s, cur2 = r_fn
                                        # Allow +/-2 byte variance after inline override
                                        for pad1 in (0, 1, 2, -1):
                                            r_ln = _parse_name_slot(rec, cur2 + pad1, n1, last_names)
                                            if r_ln is None:
                                                continue
                                            ln_s, cur3 = r_ln
                                            for pad2 in (0, 1, 2, -1):
                                                r_cn = _parse_name_slot(
                                                    rec, cur3 + pad2, n2, common_names
                                                )
                                                if r_cn is None:
                                                    continue
                                                cn_s, cur4 = r_cn
                                                if cur4 + 4 <= p - 12:
                                                    f_len = struct.unpack_from("<I", rec, cur4)[0]
                                                    if cur4 + 4 + f_len == p - 12:
                                                        fn, ln, cn = fn_s, ln_s, cn_s
                                                        full_n = (
                                                            rec[cur4 + 4 : cur4 + 4 + f_len].decode(
                                                                "utf-8", errors="replace"
                                                            )
                                                            if f_len > 0
                                                            else ""
                                                        )
                                                        dob = (
                                                            datetime.date(year, 1, 1)
                                                            + datetime.timedelta(days=doy - 1)
                                                        ).isoformat()
                                                        nat_idx = cand_nat
                                                        matched = True
                                                        break
                                            if matched:
                                                break
                                        if matched:
                                            break
                                if matched:
                                    break
                        sp = p + 1

                    if matched:
                        people.append(
                            Person(
                                uid=uid,
                                db_id=db_id,
                                person_type=ptype,
                                first_name=fn,
                                last_name=ln,
                                common_name=cn,
                                full_name=full_n,
                                dob=dob,
                                nation_index=nat_idx,
                                nation_code=(
                                    nation_codes[nat_idx]
                                    if nat_idx is not None and nat_idx < n_nations
                                    else None
                                ),
                            )
                        )

            pos = next_pos
            parsed += 1

        return people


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
