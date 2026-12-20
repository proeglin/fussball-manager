#!/usr/bin/env python3
"""Match all 288 fussball-manager clubs & 20 competitions to FM27 IDs and copy HD PNGs 1:1.

Never recompresses, resizes, or converts source PNGs — performs a strict 1:1 binary copy
from ``K:\\Football_Data\\Clubs`` and ``K:\\Football_Data\\Competitions``.
"""

from __future__ import annotations

import argparse
import glob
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
SQUADS_GLOB = str(REPO_ROOT / "crates" / "sim-core" / "data" / "squads" / "*.json")
CLUB_LOGOS_DIR = REPO_ROOT / "frontend" / "public" / "logos" / "clubs"
COMP_LOGOS_DIR = REPO_ROOT / "frontend" / "public" / "logos" / "competitions"
ID_MAP_PATH = REPO_ROOT / "scripts" / "fm27_id_map.json"
FRONTEND_CLUB_LOGOS_JSON = REPO_ROOT / "frontend" / "src" / "lib" / "clubLogos.json"

# Verified Men's Competition IDs in FM27 (2700_fm)
COMPETITION_FM27_IDS: Dict[str, int] = {
    "bundesliga": 22,          # Bundesliga
    "bundesliga2": 23,         # Bundesliga 2
    "premier-league": 11,      # Premier League
    "championship": 12,        # Sky Bet Championship
    "laliga": 67,              # Spanish First Division
    "laliga2": 68,             # Spanish Second Division
    "serie-a": 32,             # Italian Serie A
    "serie-b": 33,             # Serie BKT
    "ligue-1": 16,             # Ligue 1 McDonald's
    "eredivisie": 29,          # VriendenLoterij Eredivisie
    "superliga": 6,            # 3F Superliga
    "eliteserien": 1300397,    # Norwegian Premier Division
    "primeira-liga": 60,       # Portuguese Premier League
    "super-lig": 130286,       # Turkish Super League
    "pro-league": 1,           # Jupiler Pro League
    "chance-liga": 131287,     # Czech First Division (Chance Liga)
    "super-league-1": 129650,  # Greek Super League 1
    "austrian-bundesliga": 136543,  # Austrian Premier Division (Admiral Bundesliga)
    "scottish-premiership": 45,     # William Hill Premiership
    "ekstraklasa": 129558,     # PKO Bank Polski Ekstraklasa
    "dfb-pokal": 1301410,      # DFB-Pokal
    "fa-cup": 1301426,         # English FA Cup
    "copa-del-rey": 1301422,   # Spanish Cup
    "coppa-italia": 1301412,   # Italian Cup
    "champions-league": 1301394,  # UEFA Champions League
    "europa-league": 1301396,     # UEFA Europa League
}

LEAGUE_NATIONS: Dict[str, Optional[set[str]]] = {
    "bundesliga": {"GER"},
    "bundesliga2": {"GER"},
    "premier-league": {"ENG", "WAL"},
    "championship": {"ENG", "WAL"},
    "laliga": {"ESP"},
    "laliga2": {"ESP", "AND"},
    "serie-a": {"ITA"},
    "serie-b": {"ITA"},
    "ligue-1": {"FRA", "MON"},
    "eredivisie": {"NED"},
    "superliga": {"DEN"},
    "eliteserien": {"NOR"},
    "primeira-liga": {"POR"},
    "super-lig": {"TUR"},
    "pro-league": {"BEL"},
    "chance-liga": {"CZE"},
    "super-league-1": {"GRE"},
    "austrian-bundesliga": {"AUT"},
    "scottish-premiership": {"SCO"},
    "ekstraklasa": {"POL"},
    "extern": None,
}

# Explicit verified FM27 Club UIDs for pseudonyms, B-teams, or non-obvious names.
# All UIDs verified as men's clubs (gender == 0) in lang_db.dat.
EXPLICIT_CLUB_IDS: Dict[str, int] = {
    # Germany
    "1. FC Heidenheim": 880295,            # 1. FC Heidenheim 1846
    # Spain (incl. FM27 pseudonyms & LaLiga/LaLiga2 exact first teams)
    "Real Betis": 1733,                    # Real Hispalis
    "Real Sociedad": 1742,                 # Real San Sebastián
    "Real Sociedad B": 1743,               # Real San Sebastián B
    "Rayo Vallecano": 1729,                # Vallecano
    "CA Osasuna": 1685,                    # Atlético Pamplona
    "Celta de Vigo": 1724,                 # Vigo
    "Celta Fortuna": 2092,                 # Vigo B
    "Valencia CF": 1775,                   # Valencia
    "Racing de Santander": 1728,           # R. Santander
    "Getafe CF": 1710,                     # Getafe
    "Levante UD": 1717,                    # Levante
    "RCD Espanyol": 1725,                  # Espanyol
    "Sevilla FC": 1759,                    # Sevilla
    "Málaga CF": 2096,                     # Málaga
    "Villarreal CF": 1777,                 # Villarreal
    "Deportivo La Coruña": 1705,           # Coruña
    "Elche CF": 1707,                      # Elche
    "Granada CF": 1714,                    # Granada
    "Real Sporting de Gijón": 1744,        # S. Gijón
    "RCD Mallorca": 1726,                  # Mallorca
    "UD Almería": 1661,                    # Almería
    "CD Tenerife": 1680,                   # Tenerife
    "Real Valladolid": 1747,               # Valladolid
    "Cádiz CF": 1682,                      # Cádiz
    "Albacete Balompié": 1660,             # Albacete
    "UD Las Palmas": 1772,                 # Las Palmas
    "SD Eibar": 1753,                      # Eibar
    "Córdoba CF": 1704,                    # Córdoba
    "Girona FC": 814089,                   # Girona
    "CD Leganés": 1678,                    # Leganés
    "CE Sabadell": 1675,                   # Sabadell
    "Real Oviedo": 1741,                   # Oviedo (1740 is Oviedo B!)
    "Burgos CF": 4200566,                  # Burgos
    "FC Andorra": 1709,                    # F.C. Andorra
    "CD Castellón": 1690,                  # Castellón
    "AD Ceuta": 4203146,                   # A.D. Ceuta
    "CD Eldense": 4212207,                 # Eldense
    # Italy (Serie A + Serie B — verified real FM27 IDs)
    "Inter Mailand": 1135,                 # FC Internazionale Milano
    "AC Mailand": 1099,                    # Associazione Calcio Milan
    "SSC Neapel": 1150,                    # Napoli
    "Lazio Rom": 1140,                     # S.S. Lazio
    "Atalanta": 1106,                      # Atalanta
    "AS Rom": 1100,                        # Associazione Sportiva Roma
    "US Lecce": 1141,                      # Unione Sportiva Lecce
    "Venezia FC": 1179,                    # Venezia Football Club
    "Parma": 1156,                         # Parma Calcio 1913
    "Ascoli Calcio": 1105,                 # Ascoli Calcio 1898
    "FC Empoli": 1126,                     # Empoli Football Club
    "Modena FC": 1147,                     # Modena F.C. 2018 S.R.L
    "US Avellino 1912": 1108,              # Unione Sportiva Avellino 1912
    "SS Arezzo": 2185,                     # Arezzo
    "Carrarese Calcio": 1116,              # Carrarese Calcio 1908
    "Benevento Calcio": 2188,              # Benevento
    "LR Vicenza": 1181,                    # Lanerossi Vicenza
    "Palermo FC": 2194,                    # Palermo F.C.
    # France
    "Le Havre": 856,                       # Havre AC
    # Denmark
    "Odense BK": 545,                      # Odense Boldklub
    "FC Copenhagen": 505,                  # Football Club København
    # Norway
    "Sarpsborg 08": 53021327,              # Sarpsborg 08 FF
    # Portugal
    "Académico de Viseu": 2388,            # Académico de Viseu Futebol Clube
    "Alverca": 2391,                       # Futebol Clube de Alverca - SAD
    "Braga": 1488,                         # Sporting Clube de Braga
    "Marítimo": 1476,                      # Club Sport Marítimo - SAD
    "Nacional de Madeira": 2433,           # Clube Desportivo Nacional
    "Vitória de Guimarães": 1494,          # Vitória Sport Clube
    # Turkey
    "İstanbul Başakşehir": 130343,         # Başakşehir Futbol Kulübü
    # Extern (Europe)
    "Dinamo Zagreb": 432,                  # GNK Dinamo Zagreb
    "Red Bull Salzburg": 158,              # Fussballclub RB Salzburg
    "Sabah Baku": 59130752,                # Sabah Futbol Klubu (AZE)
    # Belgium (Pro League)
    "Royal Antwerp FC": 262,               # R Antwerp FC
    "Sp. Charleroi": 263,                  # Royal Charleroi Sporting Club
    "Standard Liège": 250,                 # R Standard de Liège
    "Waasland-Beveren": 539089,            # SK Beveren
    # Czechia (Chance Liga)
    "1. FC Slovácko": 131289,              # Slovácko
    "FC Baník Ostrava": 1300301,           # Baník Ostrava
    "FC Hradec Králové": 472,              # Hradec Kralové
    "FC Zbrojovka Brno": 465,              # Zbrojovka Brno
    "FC Zlín": 467,                        # Zlín
    "FK Mladá Boleslav": 136156,           # Mladá Boleslav
    "FK Pardubice": 5647950,               # Pardubice
    "SK Artis Brno": 5652987,              # Artis Brno
    "SK Sigma Olomouc": 473,               # Sigma Olomouc
    # Greece (Super League 1)
    "AE Kifisia": 36077318,                # AE Kifisias
    "Aris Thessaloniki": 969,              # AS Aris Thessalonikis
    "Iraklis Thessaloniki": 976,           # GS Iraklis Thessalonikis
    # Austria (Admiral Bundesliga)
    "FK Austria Wien": 152,                # Fussballklub Austria Vienna
    "SK Rapid Wien": 155,                  # Sportklub Rapid
    "SV Oberbank Ried": 159,               # Sportvereinigung Ried
    # Scotland (Scottish Premiership)
    "Dundee FC": 1555,                     # Dundee
    # Poland (Ekstraklasa)
    "KS Wieczysta Kraków": 2000028546,     # Wieczysta Kraków
    "Zagłębie Lubin": 1469,                # KGHM Zagłębie Lubin
}

ALIASES: Dict[str, List[str]] = {
    "FC Bologna": ["Bologna"],
    "FC Turin": ["Torino"],
    "Genua": ["Genoa"],
    "AC Pisa": ["Pisa"],
    "US Sassuolo": ["Sassuolo"],
    "US Cremonese": ["Cremonese"],
    "ACF Fiorentina": ["Fiorentina"],
    "Como 1907": ["Como"],
    "Hellas Verona": ["Verona", "Hellas Verona"],
    "AC Monza": ["Monza"],
    "Südtirol": ["FC Südtirol", "Südtirol"],
    "US Catanzaro": ["Catanzaro"],
    "Real Madrid": ["R. Madrid", "Real Madrid"],
    "FC Barcelona": ["Barcelona"],
    "Atlético de Madrid": ["A. Madrid", "Atlético"],
    "Athletic Club": ["Athletic Club", "A. Bilbao"],
    "Deportivo Alavés": ["Alavés", "Deportivo Alavés"],
    "Paris SG": ["Paris Saint-Germain", "PSG", "Paris SG"],
    "Monaco": ["AS Monaco"],
    "Marseille": ["Olympique de Marseille", "Marseille"],
    "Lyon": ["Olympique Lyonnais", "Lyon"],
    "Nice": ["OGC Nice"],
    "Rennes": ["Stade Rennais", "Rennes"],
    "Lille OSC": ["LOSC", "Lille"],
    "Brest": ["Stade Brestois", "Brest"],
    "Strasbourg": ["RC Strasbourg", "Strasbourg"],
    "Lorient": ["FC Lorient"],
    "Auxerre": ["AJ Auxerre"],
    "Angers": ["Angers SCO"],
    "Toulouse": ["Toulouse FC"],
    "Troyes": ["ESTAC Troyes", "Troyes"],
    "Le Mans": ["Le Mans FC"],
    "FC Copenhagen": ["F.C. København", "København"],
    "Brøndby": ["Brøndby IF"],
    "Sønderjyske": ["SønderjyskE"],
    "Viborg": ["Viborg FF"],
    "Lyngby": ["Lyngby BK"],
    "AGF Aarhus": ["AGF"],
    "PSV Eindhoven": ["PSV"],
    "Ajax": ["AFC Ajax", "Ajax"],
    "Twente": ["FC Twente"],
    "Utrecht": ["FC Utrecht"],
    "Groningen": ["FC Groningen"],
    "Heerenveen": ["sc Heerenveen"],
    "Cambuur": ["SC Cambuur"],
    "Excelsior": ["Excelsior Rotterdam", "SBV Excelsior"],
    "Telstar": ["SC Telstar", "Telstar"],
    "AZ Alkmaar": ["AZ"],
    "NEC Nijmegen": ["N.E.C.", "NEC"],
    "Aalesund": ["Aalesunds FK"],
    "Brann": ["SK Brann"],
    "Fredrikstad": ["Fredrikstad FK"],
    "Kristiansund": ["Kristiansund BK"],
    "Lillestrøm": ["Lillestrøm SK"],
    "Molde": ["Molde FK"],
    "Rosenborg": ["Rosenborg BK"],
    "Sandefjord": ["Sandefjord Fotball"],
    "Start": ["IK Start"],
    "Tromsø": ["Tromsø IL"],
    "Bodø/Glimt": ["FK Bodø/Glimt", "Bodø/Glimt"],
    "Benfica": ["SL Benfica", "Benfica"],
    "Sporting CP": ["Sporting CP"],
    "Famalicao": ["FC Famalicão", "Famalicão"],
    "Arouca": ["FC Arouca"],
    "Casa Pia": ["Casa Pia AC"],
    "Estoril Praia": ["GD Estoril Praia", "Estoril"],
    "Estrela Amadora": ["CF Estrela da Amadora", "Estrela da Amadora"],
    "Moreirense": ["Moreirense FC"],
    "Rio Ave": ["Rio Ave FC"],
    "Santa Clara": ["CD Santa Clara"],
    "Torreense": ["SCU Torreense", "Torreense"],
    "Amed": ["Amed Sportif", "Amed SK", "Amedspor"],
    "Çorum": ["Çorum FK"],
    "Erzurumspor": ["Erzurumspor FK"],
    "Gaziantep": ["Gaziantep FK"],
    "Rizespor": ["Çaykur Rizespor", "Rizespor"],
    "AEK Athen": ["AEK", "AEK Athens"],
    "Slavia Prague": ["Slavia Praha", "SK Slavia Praha"],
    "Sparta Prague": ["Sparta Praha", "AC Sparta Praha"],
    "Sturm Graz": ["SK Sturm Graz"],
    "Anderlecht": ["RSC Anderlecht"],
    "Union Saint-Gilloise": ["Union SG", "Royale Union Saint-Gilloise"],
    "Omonia Nicosia": ["Omonoia", "AC Omonia", "Omonia"],
    "Sabah Baku": ["Sabah", "Sabah FK"],
    "Celje": ["NK Celje"],
    "Ferencváros": ["Ferencvárosi TC", "Ferencváros"],
    "Hapoel Be'er Sheva": ["Hapoel Be'er-Sheva", "Hapoel Beer Sheva"],
    "Viktoria Plzeň": ["FC Viktoria Plzeň", "Viktoria Plzeň"],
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


def load_squad_clubs() -> List[Tuple[str, str]]:
    clubs: List[Tuple[str, str]] = []
    for path in sorted(glob.glob(SQUADS_GLOB)):
        data = json.loads(Path(path).read_text(encoding="utf-8"))
        lid = data["league_id"]
        for c in data["clubs"]:
            clubs.append((lid, c["club"]))
    return clubs


def main() -> int:
    parser = argparse.ArgumentParser(description="Match and sync FM27 HD club & competition logos")
    parser.add_argument("--db-dir", type=Path, default=DEFAULT_DB_DIR)
    parser.add_argument("--graphics-dir", type=Path, default=DEFAULT_GRAPHICS_DIR)
    parser.add_argument("--apply", action="store_true", help="Copy PNGs 1:1 and write JSON maps")
    args = parser.parse_args()

    db = FM27Database(args.db_dir)
    nations = db.load_nations(LANG_ENGLISH)
    comps_en = db.load_competitions(LANG_ENGLISH)
    clubs_en = db.load_clubs(LANG_ENGLISH, nations=nations, men_only=True)
    clubs_de = db.load_clubs(LANG_GERMAN, nations=nations, men_only=True)

    club_pack = index_graphics_pack(args.graphics_dir / "Clubs", "_club.png")
    comp_pack = index_graphics_pack(args.graphics_dir / "Competitions", "_comp.png")

    # Build lookup index for men's clubs with available PNGs
    by_norm: Dict[str, List[int]] = {}
    for uid, c in clubs_en.items():
        if uid not in club_pack:
            continue
        de = clubs_de.get(uid)
        names = {c.name, c.short_name, c.alt_name}
        if de:
            names.update({de.name, de.short_name, de.alt_name})
        for nm in names:
            k = norm(nm)
            if k:
                by_norm.setdefault(k, []).append(uid)

    # 1. Verify all 20 competitions
    comp_map: Dict[str, Dict[str, object]] = {}
    comp_missing: List[str] = []
    for cid, uid in COMPETITION_FM27_IDS.items():
        comp = comps_en.get(uid)
        src = comp_pack.get(uid)
        if comp is None or src is None:
            comp_missing.append(cid)
        else:
            comp_map[cid] = {
                "fm27_id": uid,
                "fm27_name": comp.name,
                "file": f"{cid}.png",
                "bytes": src.stat().st_size,
            }

    # 2. Match all 288 clubs
    squad_clubs = load_squad_clubs()
    club_map: Dict[str, Dict[str, object]] = {}
    unmatched: List[Tuple[str, str]] = []
    suspicious: List[str] = []

    for lid, cname in squad_clubs:
        uid: Optional[int] = None
        if cname in EXPLICIT_CLUB_IDS:
            cand = EXPLICIT_CLUB_IDS[cname]
            if cand in clubs_en and cand in club_pack:
                uid = cand
            else:
                raise RuntimeError(f"Explicit UID {cand} for {cname} missing in DB or pack!")
        else:
            allowed_nats = LEAGUE_NATIONS[lid]
            search_names = [cname] + ALIASES.get(cname, [])
            cands: List[int] = []
            for sn in search_names:
                for u in by_norm.get(norm(sn), []):
                    c = clubs_en[u]
                    if allowed_nats is not None and c.nation_code not in allowed_nats:
                        continue
                    if u not in cands:
                        cands.append(u)
            if cands:
                def _score(u: int) -> Tuple[int, int, int]:
                    c = clubs_en[u]
                    de = clubs_de.get(u)
                    exact = 0
                    for sn in search_names:
                        snn = norm(sn)
                        if norm(c.name) == snn or (de and norm(de.name) == snn):
                            exact = max(exact, 3)
                        elif norm(c.short_name) == snn or (de and norm(de.short_name) == snn):
                            exact = max(exact, 2)
                    bad = 0
                    if " b" not in cname.lower() and " ii" not in cname.lower():
                        if any(x in c.name.lower() for x in [" u19", " u21", " u23", " b", " ii", " reserves"]):
                            bad = 1
                    return (bad, -exact, u)

                cands.sort(key=_score)
                uid = cands[0]

        if uid is None:
            unmatched.append((lid, cname))
            continue

        c = clubs_en[uid]
        if c.gender != 0:
            raise RuntimeError(f"Gender violation for {cname} -> {uid} ({c.name})")
        src = club_pack[uid]
        club_map[cname] = {
            "league_id": lid,
            "fm27_id": uid,
            "fm27_name": c.name,
            "nation": c.nation_code,
            "file": f"{uid}.png",
            "bytes": src.stat().st_size,
        }
        if uid > 100000 and cname not in EXPLICIT_CLUB_IDS:
            suspicious.append(f"  [HIGH UID] [{lid:14s}] {cname:26s} -> {uid:10d} | {c.name} [{c.nation_code}]")

    total_club_bytes = sum(int(v["bytes"]) for v in club_map.values())
    total_comp_bytes = sum(int(v["bytes"]) for v in comp_map.values())

    print(f"Competitions matched: {len(comp_map)} / {len(COMPETITION_FM27_IDS)} ({total_comp_bytes / (1024*1024):.2f} MB)")
    if comp_missing:
        print("Missing competitions:", comp_missing)
    print(f"Clubs matched:        {len(club_map)} / {len(squad_clubs)} ({total_club_bytes / (1024*1024):.2f} MB)")
    if unmatched:
        print("Unmatched clubs:")
        for lid, cn in unmatched:
            print(f"  [{lid}] {cn}")
    if suspicious:
        print(f"\nHigh-UID matches to double-check ({len(suspicious)}):")
        for line in suspicious:
            print(line)

    # Check for duplicate FM27 IDs across different clubs
    seen_uids: Dict[int, str] = {}
    dupes: List[str] = []
    for cname, info in club_map.items():
        u = int(info["fm27_id"])
        if u in seen_uids:
            dupes.append(f"  DUPLICATE UID {u}: {seen_uids[u]!r} vs {cname!r}")
        seen_uids[u] = cname
    if dupes:
        print("\nDUPLICATE UIDs:")
        for d in dupes:
            print(d)
        return 1

    if not args.apply:
        print("\nDry-run complete. Re-run with --apply to copy PNGs 1:1 and write JSON maps.")
        return 0 if not unmatched and not comp_missing else 1

    # Apply: 1:1 binary copy (NO recompression!)
    CLUB_LOGOS_DIR.mkdir(parents=True, exist_ok=True)
    COMP_LOGOS_DIR.mkdir(parents=True, exist_ok=True)

    for cid, info in comp_map.items():
        src = comp_pack[int(info["fm27_id"])]
        dst = COMP_LOGOS_DIR / str(info["file"])
        shutil.copyfile(src, dst)

    for cname, info in club_map.items():
        src = club_pack[int(info["fm27_id"])]
        dst = CLUB_LOGOS_DIR / str(info["file"])
        shutil.copyfile(src, dst)

    # Write scripts/fm27_id_map.json (compact metadata map, no raw 700k dump)
    id_map_payload = {
        "source_db": "2700_fm",
        "competitions": comp_map,
        "clubs": club_map,
    }
    ID_MAP_PATH.write_text(
        json.dumps(id_map_payload, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    # Write frontend/src/lib/clubLogos.json (compact name -> filename map)
    frontend_map = {cname: str(info["file"]) for cname, info in sorted(club_map.items())}
    FRONTEND_CLUB_LOGOS_JSON.write_text(
        json.dumps(frontend_map, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    print(f"\nCopied {len(comp_map)} competition PNGs to {COMP_LOGOS_DIR}")
    print(f"Copied {len(club_map)} club PNGs to {CLUB_LOGOS_DIR}")
    print(f"Wrote {ID_MAP_PATH} and {FRONTEND_CLUB_LOGOS_JSON}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
