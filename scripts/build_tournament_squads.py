#!/usr/bin/env python3
"""
Reproduzierbares Build-Skript für die historischen Nationalteam-Kader aller 15 Turniere
(WM 1998–2026 & EM 2000–2024) inkl. Spielerwerten (EA FC 27 Schema + 11 deutsche Positionen)
und stabiler Porträt-URL-Zuordnung (TheSportsDB + Wikimedia Commons).

Erzeugt:
  - crates/sim-core/data/tournaments/squads.json  (kompaktes, dedupliziertes Format)
  - frontend/src/lib/tournamentPlayerImages.json  (kompaktes Bild-URL-Mapping)

Nutzung:
  python scripts/build_tournament_squads.py [--fc27 ../players_fc27.csv] [--cache-dir <tmp>]
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import json
import os
import re
import sys
import time
import unicodedata
import urllib.parse
import urllib.request
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HISTORICAL_JSON = ROOT / "crates" / "sim-core" / "data" / "tournaments" / "historical.json"
CLUB_SQUADS_DIR = ROOT / "crates" / "sim-core" / "data" / "squads"
CARTOONS_JSON = ROOT / "frontend" / "src" / "lib" / "playerCartoons.json"
OUT_SQUADS_JSON = ROOT / "crates" / "sim-core" / "data" / "tournaments" / "squads.json"
OUT_IMAGES_JSON = ROOT / "frontend" / "src" / "lib" / "tournamentPlayerImages.json"

UA = "FussballSaisonManager/1.0 (https://github.com/proeglin85; open-data football sim)"

# 11 deutsche Positionen -> Index (muss exakt mit Rust Position::ALL übereinstimmen!)
POS_LIST = ["TW", "IV", "LV", "RV", "DM", "OM", "LM", "RM", "ST", "LF", "RF"]
POS_IDX = {p: i for i, p in enumerate(POS_LIST)}

WIKI_TOURNAMENT_PAGES = {
    "wc_1998": "1998_FIFA_World_Cup_squads",
    "euro_2000": "UEFA_Euro_2000_squads",
    "wc_2002": "2002_FIFA_World_Cup_squads",
    "euro_2004": "UEFA_Euro_2004_squads",
    "wc_2006": "2006_FIFA_World_Cup_squads",
    "euro_2008": "UEFA_Euro_2008_squads",
    "wc_2010": "2010_FIFA_World_Cup_squads",
    "euro_2012": "UEFA_Euro_2012_squads",
    "wc_2014": "2014_FIFA_World_Cup_squads",
    "euro_2016": "UEFA_Euro_2016_squads",
    "wc_2018": "2018_FIFA_World_Cup_squads",
    "euro_2020": "UEFA_Euro_2020_squads",
    "wc_2022": "2022_FIFA_World_Cup_squads",
    "euro_2024": "UEFA_Euro_2024_squads",
}

# FIFA-Code -> mögliche englische Überschriften auf Wikipedia & Nationalitäten in FC27
CODE_TO_ALIASES = {
    "ALB": ["Albania"],
    "ALG": ["Algeria"],
    "ANG": ["Angola"],
    "ARG": ["Argentina"],
    "AUS": ["Australia"],
    "AUT": ["Austria"],
    "BEL": ["Belgium"],
    "BIH": ["Bosnia and Herzegovina"],
    "BRA": ["Brazil"],
    "BUL": ["Bulgaria"],
    "CAN": ["Canada"],
    "CHI": ["Chile"],
    "CHN": ["China", "China PR"],
    "CIV": ["Ivory Coast", "Côte d'Ivoire", "Cote d'Ivoire"],
    "CMR": ["Cameroon"],
    "COD": ["DR Congo", "Congo DR", "Democratic Republic of the Congo"],
    "COL": ["Colombia"],
    "CPV": ["Cape Verde", "Cape Verde Islands", "Cabo Verde"],
    "CRC": ["Costa Rica"],
    "CRO": ["Croatia"],
    "CUW": ["Curaçao", "Curacao"],
    "CZE": ["Czech Republic", "Czechia"],
    "DEN": ["Denmark"],
    "ECU": ["Ecuador"],
    "EGY": ["Egypt"],
    "ENG": ["England"],
    "ESP": ["Spain"],
    "FIN": ["Finland"],
    "FRA": ["France"],
    "GEO": ["Georgia"],
    "GER": ["Germany"],
    "GHA": ["Ghana"],
    "GRE": ["Greece"],
    "HAI": ["Haiti"],
    "HON": ["Honduras"],
    "HUN": ["Hungary"],
    "IRL": ["Republic of Ireland", "Ireland"],
    "IRN": ["Iran", "IR Iran"],
    "IRQ": ["Iraq"],
    "ISL": ["Iceland"],
    "ITA": ["Italy"],
    "JAM": ["Jamaica"],
    "JOR": ["Jordan"],
    "JPN": ["Japan"],
    "KOR": ["South Korea", "Korea Republic"],
    "KSA": ["Saudi Arabia"],
    "LVA": ["Latvia"],
    "MAR": ["Morocco"],
    "MEX": ["Mexico"],
    "MKD": ["North Macedonia", "Macedonia"],
    "NED": ["Netherlands", "Holland"],
    "NGA": ["Nigeria"],
    "NIR": ["Northern Ireland"],
    "NOR": ["Norway"],
    "NZL": ["New Zealand"],
    "PAN": ["Panama"],
    "PAR": ["Paraguay"],
    "PER": ["Peru"],
    "POL": ["Poland"],
    "POR": ["Portugal"],
    "PRK": ["North Korea", "Korea DPR"],
    "QAT": ["Qatar"],
    "ROU": ["Romania"],
    "RSA": ["South Africa"],
    "RUS": ["Russia"],
    "SCG": ["Serbia and Montenegro"],
    "SCO": ["Scotland"],
    "SEN": ["Senegal"],
    "SRB": ["Serbia"],
    "SUI": ["Switzerland"],
    "SVK": ["Slovakia"],
    "SVN": ["Slovenia"],
    "SWE": ["Sweden"],
    "TOG": ["Togo"],
    "TRI": ["Trinidad and Tobago"],
    "TUN": ["Tunisia"],
    "TUR": ["Turkey", "Türkiye"],
    "UKR": ["Ukraine"],
    "URU": ["Uruguay"],
    "USA": ["United States", "USA"],
    "UZB": ["Uzbekistan"],
    "WAL": ["Wales"],
    "YUG": ["FR Yugoslavia", "Yugoslavia"],
}

ALIAS_TO_CODE = {}
for _code, _aliases in CODE_TO_ALIASES.items():
    for _a in _aliases:
        ALIAS_TO_CODE[_a.lower()] = _code

# Wikipedia-Seiten für aktuelle Nationalteams (Fallback für WM 2026 Teams mit < 23 FC27-Spielern)
WIKI_NATIONAL_TEAM_PAGE = {
    "RSA": "South_Africa_national_football_team",
    "QAT": "Qatar_national_football_team",
    "HAI": "Haiti_national_football_team",
    "CUW": "Curaçao_national_football_team",
    "EGY": "Egypt_national_football_team",
    "IRN": "Iran_national_football_team",
    "IRQ": "Iraq_national_football_team",
    "JOR": "Jordan_national_football_team",
    "UZB": "Uzbekistan_national_football_team",
    "PAN": "Panama_national_football_team",
    "NZL": "New_Zealand_national_football_team",
    "KSA": "Saudi_Arabia_national_football_team",
    "TUN": "Tunisia_national_football_team",
    "CAN": "Canada_national_football_team",
    "CPV": "Cape_Verde_national_football_team",
    "JAM": "Jamaica_national_football_team",
    "BOL": "Bolivia_national_football_team",
}

# Bekannte Top-Klubs (für historische Stärke-Kalibrierung)
TIER1_CLUBS = {
    "real madrid", "barcelona", "fc barcelona", "bayern munich", "bayern münchen", "fc bayern",
    "manchester united", "manchester city", "liverpool", "arsenal", "chelsea", "juventus",
    "ac milan", "milan", "inter milan", "internazionale", "inter", "paris saint-germain",
    "psg", "atletico madrid", "atlético madrid", "borussia dortmund", "ajax", "porto",
    "fc porto", "benfica", "valencia", "roma", "as roma", "lazio", "napoli", "sevilla",
    "tottenham hotspur", "tottenham", "lyon", "olympique lyonnais", "marseille",
    "bayer leverkusen", "rb leipzig", "psv eindhoven", "psv", "monaco", "as monaco",
    "deportivo la coruña", "parma", "fiorentina", "schalke 04", "werder bremen",
    "sporting cp", "feyenoord", "celtic", "rangers", "galatasaray", "fenerbahçe",
    "boca juniors", "river plate", "são paulo", "santos", "flamengo", "palmeiras", "corinthians",
}

# Historische Weltstars & Legenden (normierter Name -> Basis-Peak-Bonus)
LEGENDS_BOOST = {
    "zinedine zidane": 9, "ronaldo": 9, "ronaldinho": 9, "lionel messi": 10,
    "cristiano ronaldo": 10, "thierry henry": 8, "andres iniesta": 8, "xavi": 8,
    "gianluigi buffon": 8, "iker casillas": 8, "manuel neuer": 8, "philipp lahm": 8,
    "paolo maldini": 8, "fabio cannavaro": 8, "alessandro nesta": 7, "andrea pirlo": 8,
    "francesco totti": 7, "alessandro del piero": 7, "luis figo": 8, "rivaldo": 8,
    "cafu": 7, "roberto carlos": 8, "kaka": 8, "neymar": 8, "kylian mbappe": 9,
    "luka modric": 8, "toni kroos": 8, "thomas muller": 7, "miroslav klose": 7,
    "bastian schweinsteiger": 7, "michael ballack": 7, "oliver kahn": 8,
    "dennis bergkamp": 7, "arjen robben": 8, "wesley sneijder": 7, "robin van persie": 7,
    "virgil van dijk": 7, "pavel nedved": 8, "andriy shevchenko": 8, "david beckham": 7,
    "wayne rooney": 7, "steven gerrard": 7, "frank lampard": 7, "harry kane": 8,
    "jude bellingham": 8, "david villa": 7, "fernando torres": 7, "sergio ramos": 8,
    "carles puyol": 7, "sergio busquets": 7, "rodri": 8, "lamine yamal": 8,
    "luis suarez": 8, "diego forlan": 7, "edinson cavani": 7, "antoine griezmann": 7,
    "eden hazard": 8, "kevin de bruyne": 8, "robert lewandowski": 8, "erling haaland": 9,
    "zlatan ibrahimovic": 8, "patrick vieira": 7, "lilian thuram": 7, "didier drogba": 7,
    "samuel etoo": 8, "mohamed salah": 8, "sadio mane": 7, "son heung-min": 7,
    "heung-min son": 7, "gareth bale": 7, "mesut ozil": 7, "karim benzema": 8,
    "raul": 7, "fabien barthez": 6, "peter schmeichel": 7, "edwin van der sar": 7,
    "petr cech": 7, "thibaut courtois": 8, "alisson": 7, "emiliano martinez": 7,
    "gabriel batistuta": 8, "juan roman riquelme": 7, "angel di maria": 7,
    "sergio aguero": 7, "javier zanetti": 7, "hernan crespo": 7, "davor suker": 7,
    "roberto baggio": 8, "christian vieri": 7, "filippo inzaghi": 6, "ruud van nistelrooy": 7,
    "patrick kluivert": 7, "clarence seedorf": 7, "edgar davids": 7, "jaap stam": 7,
    "michael owen": 7, "alan shearer": 7, "rio ferdinand": 7, "john terry": 7,
    "ashley cole": 7, "paul scholes": 7, "roy keane": 7, "henrik larsson": 7,
    "hristo stoichkov": 7, "gheorghe hagi": 7, "carlos valderrama": 6, "james rodriguez": 7,
    "radamel falcao": 7, "alexis sanchez": 7, "arturo vidal": 7, "keylor navas": 7,
    "rafael marquez": 7, "cuauhtemoc blanco": 6, "landon donovan": 6, "clint dempsey": 6,
    "christian pulisic": 7, "hidetoshi nakata": 6, "shunsuke nakamura": 6, "keisuke honda": 6,
    "park ji-sung": 7, "ji-sung park": 7, "tim cahill": 6, "yaya toure": 7, "michael essien": 7,
    "jay-jay okocha": 7, "nwankwo kanu": 6, "el hadji diouf": 6, "achraf hakimi": 7,
    "vinicius junior": 8, "vinicius jr": 8, "pedri": 8, "jamal musiala": 8, "florian wirtz": 8,
    "bukayo saka": 8, "phil foden": 8, "lautaro martinez": 8, "federico valverde": 8,
}

# Bekannte Künstlernamen (Mononyme / Bühnennamen -> first_name="", last_name=name)
KNOWN_STAGE_NAMES = {
    "ronaldinho", "ronaldo", "rivaldo", "cafu", "kaka", "kaká", "neymar", "rodri", "pedri",
    "gavi", "xavi", "raúl", "raul", "deco", "pepe", "nani", "hulk", "fred", "oscar", "casemiro",
    "fabinho", "alisson", "ederson", "raphinha", "marquinhos", "richarlison", "danilo",
    "jorginho", "emerson", "dida", "lucio", "lúcio", "juan", "maicon", "ramires", "willian",
    "fernandinho", "bernard", "paulinho", "dante", "maxwell", "hernanes", "julio cesar",
    "júlio césar", "taffarel", "dunga", "bebeto", "romário", "romario", "edmundo", "denílson",
    "denilson", "juninho", "adriano", "robinho", "cicinho", "gilberto", "mineiro", "elano",
    "grafite", "luís fabiano", "luis fabiano", "michel bastos", "coutinho", "firmino",
    "gabriel jesus", "bremer", "antony", "rodrygo", "endrick", "savinho", "sávio",
    "vini jr.", "vinícius júnior", "vinícius jr.", "isco", "koke", "saúl", "thiago",
    "rodrigo", "joselu", "nacho", "vitinha", "palhinha", "chicharito", "joaquin", "joaquín",
    "guti", "míchel", "marchena", "cazorla", "sena", "senna", "simão", "maniche", "costinha",
    "pauleta", "postiga", "quaresma", "moutinho", "veloso", "coentrão", "danilo pereira",
    "neto", "malcom", "wendell", "yan couto", "bento", "militao", "militão",
}


def norm(s: str) -> str:
    s = unicodedata.normalize("NFKD", s)
    s = "".join(ch for ch in s if not unicodedata.combining(ch))
    s = re.sub(r"[^a-zA-Z0-9\s-]", " ", s).lower()
    return re.sub(r"\s+", " ", s).strip()


def stable_hash(text: str) -> int:
    return int(hashlib.blake2b(text.encode("utf-8"), digest_size=8).hexdigest(), 16)


def split_name(display_name: str) -> tuple[str, str]:
    clean = re.sub(r"\s+", " ", display_name).strip()
    if not clean:
        return ("", "Unbekannt")
    parts = clean.split(" ")
    if len(parts) == 1 or clean.lower() in KNOWN_STAGE_NAMES or norm(clean) in KNOWN_STAGE_NAMES:
        return ("", clean)
    return (parts[0], " ".join(parts[1:]))


def map_fc27_pos(raw_pos: str) -> str:
    p = raw_pos.strip().upper()
    mapping = {
        "GK": "TW",
        "CB": "IV",
        "LB": "LV", "LWB": "LV",
        "RB": "RV", "RWB": "RV",
        "CDM": "DM", "CM": "DM",
        "CAM": "OM",
        "LM": "LM",
        "RM": "RM",
        "ST": "ST", "CF": "ST",
        "LW": "LF",
        "RW": "RF",
    }
    return mapping.get(p, "DM")


def extract_fc27_attrs(row: dict, pos: str) -> list[int] | None:
    def g(k: str) -> int:
        v = row.get(k, "")
        try:
            return max(1, min(99, int(float(v))))
        except (ValueError, TypeError):
            return 0

    if pos == "TW":
        vals = [g("goalkeeping_diving"), g("goalkeeping_handling"), g("goalkeeping_kicking"),
                g("goalkeeping_positioning"), g("goalkeeping_reflexes")]
        return vals if all(v > 0 for v in vals) else None

    main = [g("pace"), g("shooting"), g("passing"), g("dribbling"), g("defending"), g("physicality")]
    if not all(v > 0 for v in main):
        return None
    if pos in ("IV", "LV", "RV"):
        det = [g("defending_awareness"), g("defending_standing_tackle"), g("defending_sliding_tackle")]
    elif pos in ("DM", "OM", "LM", "RM"):
        det = [g("skill_dribbling"), g("skill_curve"), g("skill_fk_accuracy"),
               g("skill_long_passing"), g("skill_ball_control")]
    else:
        det = [g("attacking_crossing"), g("attacking_finishing"), g("attacking_heading_accuracy"),
               g("attacking_short_passing"), g("attacking_volleys")]
    if not all(v > 0 for v in det):
        return None
    return main + det


class WikiClient:
    def __init__(self, cache_dir: Path):
        self.cache_dir = cache_dir
        self.cache_dir.mkdir(parents=True, exist_ok=True)
        self.last_req = 0.0

    def _get_json(self, url: str, cache_key: str) -> dict:
        cfile = self.cache_dir / f"{cache_key}.json"
        if cfile.exists():
            return json.loads(cfile.read_text(encoding="utf-8"))
        # Polite throttling
        elapsed = time.time() - self.last_req
        if elapsed < 0.12:
            time.sleep(0.12 - elapsed)
        req = urllib.request.Request(url, headers={"User-Agent": UA})
        for attempt in range(4):
            try:
                self.last_req = time.time()
                with urllib.request.urlopen(req, timeout=25) as resp:
                    data = json.loads(resp.read().decode("utf-8"))
                cfile.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
                return data
            except Exception as exc:
                if attempt == 3:
                    raise
                time.sleep(1.0 * (attempt + 1))
        return {}

    def fetch_wikitext(self, title: str) -> str | None:
        key = "wt_" + hashlib.md5(title.encode("utf-8")).hexdigest()
        url = "https://en.wikipedia.org/w/api.php?" + urllib.parse.urlencode({
            "action": "query",
            "prop": "revisions",
            "rvprop": "content",
            "rvslots": "main",
            "redirects": "1",
            "format": "json",
            "titles": title,
        })
        data = self._get_json(url, key)
        pages = data.get("query", {}).get("pages", {})
        if not pages:
            return None
        page = next(iter(pages.values()))
        if "missing" in page or "revisions" not in page:
            return None
        return page["revisions"][0]["slots"]["main"]["*"]

    def fetch_pageimages_batch(self, titles: list[str]) -> dict[str, str]:
        """Batch-Abfrage von bis zu 50 Wikipedia-Artikeln -> {title: thumbnail_url}."""
        if not titles:
            return {}
        joined = "|".join(titles)
        key = "img_" + hashlib.md5(joined.encode("utf-8")).hexdigest()
        url = "https://en.wikipedia.org/w/api.php?" + urllib.parse.urlencode({
            "action": "query",
            "prop": "pageimages",
            "piprop": "thumbnail",
            "pithumbsize": "400",
            "redirects": "1",
            "format": "json",
            "titles": joined,
        })
        data = self._get_json(url, key)
        q = data.get("query", {})
        norm_map = {n["from"]: n["to"] for n in q.get("normalized", [])}
        redir_map = {r["from"]: r["to"] for r in q.get("redirects", [])}
        pages_by_title = {}
        for p in q.get("pages", {}).values():
            t = p.get("title")
            thumb = p.get("thumbnail", {}).get("source")
            if t and thumb and is_valid_portrait_url(thumb):
                pages_by_title[t] = thumb

        out = {}
        for orig in titles:
            cur = norm_map.get(orig, orig)
            cur = redir_map.get(cur, cur)
            if cur in pages_by_title:
                out[orig] = pages_by_title[cur]
        return out


def is_valid_portrait_url(url: str) -> bool:
    low = url.lower()
    if low.endswith(".svg") or ".svg/" in low or ".svg.png" in low:
        return False
    bad_tokens = [
        "flag_of_", "kit_", "soccer_ball", "football_pitch", "no_image",
        "replace_this_image", "blank_", "crest", "logo", "coat_of_arms",
        "stadium", "map_of_", "location_", "emblem", "badge", "trophy",
    ]
    return not any(b in low for b in bad_tokens)


def strip_wiki_markup(val: str) -> str:
    val = re.sub(r"<ref[^>]*>.*?</ref>", "", val, flags=re.S | re.I)
    val = re.sub(r"<ref[^/]*/>", "", val, flags=re.I)
    val = re.sub(r"<!--.*?-->", "", val, flags=re.S)
    # {{sortname|First|Last|...}}
    m_sn = re.search(r"\{\{\s*sortname\s*\|([^|{}]+)\|([^|{}]+)", val, flags=re.I)
    if m_sn:
        return f"{m_sn.group(1).strip()} {m_sn.group(2).strip()}"
    # [[Target|Label]] -> Label, [[Target]] -> Target
    val = re.sub(r"\[\[[^|\]]+\|([^\]]+)\]\]", r"\1", val)
    val = re.sub(r"\[\[([^\]]+)\]\]", r"\1", val)
    # Remove remaining templates
    val = re.sub(r"\{\{[^{}]*\}\}", "", val)
    val = re.sub(r"'{2,}", "", val)
    val = re.sub(r"\([^)]*captain[^)]*\)", "", val, flags=re.I)
    val = re.sub(r"\(c\)", "", val, flags=re.I)
    val = re.sub(r"\s+", " ", val).strip(" |,;")
    return val


def extract_wiki_link_and_name(raw: str) -> tuple[str, str | None]:
    raw_clean = re.sub(r"<ref[^>]*>.*?</ref>", "", raw, flags=re.S | re.I)
    raw_clean = re.sub(r"<ref[^/]*/>", "", raw_clean, flags=re.I)
    raw_clean = re.sub(r"<!--.*?-->", "", raw_clean, flags=re.S)
    # {{sortname|First|Last|Article}}
    m_sn = re.search(r"\{\{\s*sortname\s*\|([^|{}]+)\|([^|{}]+)(?:\|([^|{}]+))?", raw_clean, flags=re.I)
    if m_sn:
        disp = f"{m_sn.group(1).strip()} {m_sn.group(2).strip()}"
        art = (m_sn.group(3) or disp).strip()
        if "=" in art:
            art = disp
        return (disp, art)
    m = re.search(r"\[\[([^|\]]+)(?:\|([^\]]+))?\]\]", raw_clean)
    if m:
        art = m.group(1).strip()
        disp = (m.group(2) or m.group(1)).strip()
        disp = re.sub(r"\s*\([^)]*\)$", "", disp).strip()
        disp = re.sub(r"'{2,}", "", disp).strip()
        return (disp, art)
    return (strip_wiki_markup(raw_clean), None)


def parse_age_from_template(raw: str, tourn_year: int) -> int:
    # {{birth date and age2|1998|6|10|1966|5|8}} or {{Birth date and age|1990|5|1}} or {{bda|...}}
    nums = [int(x) for x in re.findall(r"\b(\d{4})\b", raw)]
    birth_year = None
    for y in nums:
        if 1950 <= y <= tourn_year - 15:
            birth_year = y
    if birth_year:
        age = tourn_year - birth_year
        return max(16, min(45, age))
    # Fallback plain age number
    m_age = re.search(r"\b([1-4]\d)\b", raw)
    if m_age:
        return max(16, min(45, int(m_age.group(1))))
    return 26


def parse_int_field(raw: str, default: int = 0) -> int:
    m = re.search(r"\d+", raw or "")
    return int(m.group(0)) if m else default


def split_template_params(body: str) -> dict[str, str]:
    """Zerlegt Template-Parameter sauber unter Berücksichtigung verschachtelter {{}} und [[]]."""
    params = {}
    depth_brace = 0
    depth_brack = 0
    parts = []
    buf = []
    i = 0
    n = len(body)
    while i < n:
        ch = body[i]
        nxt = body[i + 1] if i + 1 < n else ""
        if ch == "{" and nxt == "{":
            depth_brace += 1
            buf.append("{{")
            i += 2
            continue
        if ch == "}" and nxt == "}":
            depth_brace = max(0, depth_brace - 1)
            buf.append("}}")
            i += 2
            continue
        if ch == "[" and nxt == "[":
            depth_brack += 1
            buf.append("[[")
            i += 2
            continue
        if ch == "]" and nxt == "]":
            depth_brack = max(0, depth_brack - 1)
            buf.append("]]")
            i += 2
            continue
        if ch == "|" and depth_brace == 0 and depth_brack == 0:
            parts.append("".join(buf))
            buf = []
            i += 1
            continue
        buf.append(ch)
        i += 1
    if buf:
        parts.append("".join(buf))
    for p in parts:
        if "=" in p:
            k, v = p.split("=", 1)
            params[k.strip().lower()] = v.strip()
    return params


def extract_templates(text: str, prefix_re: re.Pattern) -> list[dict[str, str]]:
    """Extrahiert alle {{nat fs ... player|...}} Templates sauber aus Wikitext."""
    out = []
    i = 0
    n = len(text)
    while True:
        m = prefix_re.search(text, i)
        if not m:
            break
        start = m.end()
        depth = 1
        j = start
        while j < n - 1 and depth > 0:
            two = text[j:j + 2]
            if two == "{{":
                depth += 1
                j += 2
            elif two == "}}":
                depth -= 1
                if depth == 0:
                    break
                j += 2
            else:
                j += 1
        body = text[start:j]
        out.append(split_template_params(body))
        i = j + 2
    return out


NAT_FS_RE = re.compile(r"\{\{\s*(?:nat\s+fs|national\s+football\s+squad)(?:\s+[a-z0-9]+)?\s+player\s*\|", re.I)


def parse_tournament_wikitext(wt: str, tourn_year: int) -> dict[str, list[dict]]:
    """Parst eine Wikipedia-Turnierkader-Seite -> {TEAM_CODE: [player_dict, ...]}."""
    # Zerlege nach Überschriften == ... == / === ... ===
    heading_re = re.compile(r"^(={2,4})\s*([^=\n]+?)\s*\1\s*$", re.M)
    matches = list(heading_re.finditer(wt))
    team_squads: dict[str, list[dict]] = {}

    for idx, m in enumerate(matches):
        heading = strip_wiki_markup(m.group(2)).strip()
        code = ALIAS_TO_CODE.get(heading.lower())
        if not code:
            continue
        sec_start = m.end()
        sec_end = matches[idx + 1].start() if idx + 1 < len(matches) else len(wt)
        section = wt[sec_start:sec_end]
        raw_players = extract_templates(section, NAT_FS_RE)
        if not raw_players:
            continue
        parsed = []
        for p in raw_players:
            name_raw = p.get("name", "")
            disp_name, wiki_title = extract_wiki_link_and_name(name_raw)
            if not disp_name or len(disp_name) < 2:
                continue
            pos_raw = (p.get("pos") or "MF").strip().upper()
            if pos_raw not in ("GK", "DF", "MF", "FW"):
                pos_raw = "MF"
            no = parse_int_field(p.get("no", ""), 0)
            age = parse_age_from_template(p.get("age", ""), tourn_year)
            caps = parse_int_field(p.get("caps", ""), 0)
            goals = parse_int_field(p.get("goals", ""), 0)
            club = strip_wiki_markup(p.get("club", ""))
            parsed.append({
                "name": disp_name,
                "wiki_title": wiki_title,
                "pos_raw": pos_raw,
                "no": no,
                "age": age,
                "caps": caps,
                "goals": goals,
                "club": club,
            })
        if len(parsed) >= 15 and code not in team_squads:
            team_squads[code] = parsed
    return team_squads


def parse_national_team_current_squad(wt: str, tourn_year: int) -> list[dict]:
    """Extrahiert den Abschnitt 'Current squad' aus einer Wikipedia-Nationalteam-Seite."""
    m = re.search(r"==+\s*Current squad\s*==+", wt, re.I)
    if not m:
        m = re.search(r"==+\s*Players\s*==+", wt, re.I)
    if not m:
        return []
    sub = wt[m.end():m.end() + 25000]
    # Stoppe vor "Recent call-ups"
    stop = re.search(r"==+\s*Recent call-?ups\s*==+", sub, re.I)
    if stop:
        sub = sub[:stop.start()]
    raw_players = extract_templates(sub, NAT_FS_RE)
    parsed = []
    for p in raw_players:
        disp_name, wiki_title = extract_wiki_link_and_name(p.get("name", ""))
        if not disp_name or len(disp_name) < 2:
            continue
        pos_raw = (p.get("pos") or "MF").strip().upper()
        if pos_raw not in ("GK", "DF", "MF", "FW"):
            pos_raw = "MF"
        parsed.append({
            "name": disp_name,
            "wiki_title": wiki_title,
            "pos_raw": pos_raw,
            "no": parse_int_field(p.get("no", ""), 0),
            "age": parse_age_from_template(p.get("age", ""), tourn_year),
            "caps": parse_int_field(p.get("caps", ""), 0),
            "goals": parse_int_field(p.get("goals", ""), 0),
            "club": strip_wiki_markup(p.get("club", "")),
        })
    return parsed


def load_fc27(path: Path):
    """Lädt players_fc27.csv (nur Herren) -> by_norm_name, by_nat."""
    by_name: dict[str, list[dict]] = defaultdict(list)
    by_nat: dict[str, list[dict]] = defaultdict(list)
    if not path.exists():
        print(f"WARNUNG: {path} nicht gefunden!", file=sys.stderr)
        return by_name, by_nat
    with path.open("r", encoding="utf-8-sig") as f:
        for r in csv.DictReader(f):
            if r.get("gender") == "Women's Football":
                continue
            ovr = int(float(r.get("overall_rating") or 65))
            pos = map_fc27_pos(r.get("position", "CM"))
            cname = (r.get("common_name") or "").strip()
            fname = (r.get("first_name") or "").strip()
            lname = (r.get("last_name") or "").strip()
            full = f"{fname} {lname}".strip()
            display = cname or full
            if not display:
                continue
            # Alter im Juni 2026
            bd = (r.get("birthdate") or "").strip()
            age = 25
            m_y = re.search(r"(19|20)\d{2}", bd)
            if m_y:
                age = max(16, min(44, 2026 - int(m_y.group(0))))
            entry = {
                "display": display,
                "first_name": fname,
                "last_name": lname,
                "overall": ovr,
                "pos": pos,
                "club": (r.get("club") or "").strip(),
                "nationality": (r.get("nationality") or "").strip(),
                "age_2026": age,
                "attrs": extract_fc27_attrs(r, pos),
            }
            for variant in {norm(display), norm(full)}:
                if variant:
                    by_name[variant].append(entry)
            if entry["nationality"]:
                by_nat[entry["nationality"].lower()].append(entry)
    for nat in by_nat:
        by_nat[nat].sort(key=lambda x: x["overall"], reverse=True)
    return by_name, by_nat


def load_cartoon_name_map() -> dict[str, str]:
    """Mappt normierten Spielernamen aus unseren 2026/27-Klubkadern -> TheSportsDB-Cartoon-URL."""
    cartoons = json.loads(CARTOONS_JSON.read_text(encoding="utf-8"))
    name_to_url: dict[str, str] = {}
    for sq_file in sorted(CLUB_SQUADS_DIR.glob("*.json")):
        data = json.loads(sq_file.read_text(encoding="utf-8"))
        for club in data.get("clubs", []):
            for p in club.get("players", []):
                api_id = p.get("api_id")
                url = cartoons.get(api_id) if api_id else None
                if not url:
                    continue
                n = norm(p.get("name", ""))
                if n and n not in name_to_url:
                    name_to_url[n] = url
    return name_to_url


def assign_tactical_positions(players: list[dict], fc27_by_name: dict[str, list[dict]], team_code: str) -> None:
    """Ordnet jedem Spieler eine der 11 deutschen Positionen (TW..RF) zu."""
    # Vorab FC27-Match für exakte Position nutzen
    for p in players:
        if "pos" in p and p["pos"] in POS_IDX:
            continue
        raw = p.get("pos_raw", "MF")
        if raw == "GK":
            p["pos"] = "TW"
            continue
        cands = fc27_by_name.get(norm(p["name"]), [])
        matched_pos = None
        for c in cands:
            c_nat_code = ALIAS_TO_CODE.get(c["nationality"].lower())
            if c_nat_code == team_code:
                matched_pos = c["pos"]
                break
        if matched_pos:
            # Konsistenz mit grober Wikipedia-Position prüfen
            if raw == "DF" and matched_pos in ("IV", "LV", "RV"):
                p["pos"] = matched_pos
                continue
            if raw == "MF" and matched_pos in ("DM", "OM", "LM", "RM"):
                p["pos"] = matched_pos
                continue
            if raw == "FW" and matched_pos in ("ST", "LF", "RF"):
                p["pos"] = matched_pos
                continue

    # Restliche DF / MF / FW realistisch & deterministisch verteilen
    df_indices = [i for i, p in enumerate(players) if "pos" not in p and p.get("pos_raw") == "DF"]
    mf_indices = [i for i, p in enumerate(players) if "pos" not in p and p.get("pos_raw") == "MF"]
    fw_indices = [i for i, p in enumerate(players) if "pos" not in p and p.get("pos_raw") == "FW"]

    # Verteidiger: klassische Nummern 2=RV, 3=LV, 4/5=IV, Rest verteilt IV/LV/RV (~50% IV, 25% LV, 25% RV)
    df_cycle = ["IV", "LV", "RV", "IV", "IV", "LV", "RV", "IV"]
    for idx_i, i in enumerate(df_indices):
        no = players[i].get("no", 0)
        if no == 2:
            players[i]["pos"] = "RV"
        elif no == 3:
            players[i]["pos"] = "LV"
        elif no in (4, 5):
            players[i]["pos"] = "IV"
        else:
            players[i]["pos"] = df_cycle[idx_i % len(df_cycle)]

    # Mittelfeld: 6/8=DM, 10=OM, 7/11=RM/LM, Rest ausgewogen
    mf_cycle = ["DM", "OM", "LM", "RM", "DM", "OM", "DM", "LM", "RM"]
    for idx_i, i in enumerate(mf_indices):
        no = players[i].get("no", 0)
        if no in (6, 8):
            players[i]["pos"] = "DM"
        elif no == 10:
            players[i]["pos"] = "OM"
        elif no == 7:
            players[i]["pos"] = "RM"
        elif no == 11:
            players[i]["pos"] = "LM"
        else:
            players[i]["pos"] = mf_cycle[idx_i % len(mf_cycle)]

    # Sturm: 9=ST, 7=RF, 11=LF, Rest ausgewogen
    fw_cycle = ["ST", "LF", "RF", "ST", "ST", "LF", "RF"]
    for idx_i, i in enumerate(fw_indices):
        no = players[i].get("no", 0)
        if no == 9:
            players[i]["pos"] = "ST"
        elif no == 7:
            players[i]["pos"] = "RF"
        elif no == 11:
            players[i]["pos"] = "LF"
        else:
            players[i]["pos"] = fw_cycle[idx_i % len(fw_cycle)]

    # Sicherheitsnetz
    for p in players:
        if p.get("pos") not in POS_IDX:
            p["pos"] = "DM"


def compute_player_overall(
    p: dict,
    team_strength: int,
    tourn_year: int,
    team_code: str,
    fc27_by_name: dict[str, list[dict]],
) -> tuple[int, list[int] | None]:
    """Berechnet realistische Gesamtstärke & optionale echte FC27-Attribute."""
    # Falls bereits direkt aus FC27 selektiert (WM 2026)
    if p.get("fc27_overall") is not None:
        return (max(50, min(95, int(p["fc27_overall"]))), p.get("fc27_attrs"))

    # Prüfe FC27-Match für neuere Turniere (ab 2018)
    nname = norm(p["name"])
    fc_match = None
    if tourn_year >= 2018:
        for c in fc27_by_name.get(nname, []):
            if ALIAS_TO_CODE.get(c["nationality"].lower()) == team_code:
                fc_match = c
                break
    if fc_match and tourn_year >= 2022:
        # Für 2022/2024 direkt FC27-Basis + leichte Anpassung Richtung Teamstärke
        ovr = round(fc_match["overall"] * 0.78 + team_strength * 0.22)
        if nname in LEGENDS_BOOST:
            ovr = max(ovr, min(93, team_strength + LEGENDS_BOOST[nname] - 2))
        return (max(52, min(94, ovr)), fc_match["attrs"])

    # Historische Herleitung aus Teamstärke + Metadaten (realistische Spreizung um team_strength)
    caps = int(p.get("caps", 0))
    goals = int(p.get("goals", 0))
    age = int(p.get("age", 26))
    club_low = (p.get("club") or "").lower()
    no = int(p.get("no", 0))

    # Basis liegt leicht unter Teamstärke, sodass Stammspieler ~team_strength und Stars darüber liegen
    score = float(team_strength) - 5.2

    # Erfahrung / Stammspieler-Signal (Länderspiele)
    if caps >= 90:
        score += 3.0
    elif caps >= 55:
        score += 2.2
    elif caps >= 30:
        score += 1.3
    elif caps >= 12:
        score += 0.4
    elif caps <= 3:
        score -= 2.2

    # Torgefahr-Bonus
    if goals >= 40:
        score += 2.4
    elif goals >= 20:
        score += 1.5
    elif goals >= 10:
        score += 0.7

    # Top-Klub-Bonus
    if any(tc in club_low for tc in TIER1_CLUBS):
        score += 1.8

    # Rückennummer-Signal (1..11 oft Stammelf)
    if 1 <= no <= 11:
        score += 1.1
    elif no >= 20:
        score -= 1.2

    # Alterskurve
    if 24 <= age <= 29:
        score += 0.6
    elif age <= 20:
        score -= 1.0
    elif age >= 35:
        score -= 1.4

    # Legenden-Bonus (setzt echte Weltstars sichtbar ab)
    if nname in LEGENDS_BOOST:
        score += LEGENDS_BOOST[nname] * 0.45

    # Leichter deterministischer Spieler-Spread (-1.8 .. +1.8)
    h = stable_hash(f"{tourn_year}:{team_code}:{nname}")
    jitter = ((h % 37) - 18) / 10.0
    score += jitter

    ovr = int(round(score))
    ovr = max(52, min(94, ovr))
    return (ovr, fc_match["attrs"] if fc_match else None)


def build_wc2026_squad(
    team_code: str,
    team_strength: int,
    fc27_by_nat: dict[str, list[dict]],
    wiki: WikiClient,
) -> tuple[list[dict], bool]:
    """Baut einen realistischen 26er-Kader für WM 2026 aus FC27 + Wikipedia Current Squad."""
    aliases = CODE_TO_ALIASES.get(team_code, [])
    pool: list[dict] = []
    for a in aliases:
        pool.extend(fc27_by_nat.get(a.lower(), []))

    # Dedupliziere FC27-Pool nach normalisiertem Namen
    seen = set()
    uniq_fc = []
    for c in sorted(pool, key=lambda x: x["overall"], reverse=True):
        k = norm(c["display"])
        if k not in seen:
            seen.add(k)
            uniq_fc.append(c)

    selected: list[dict] = []
    sel_names = set()

    def pick_from_fc(positions: set[str], limit: int):
        picked = 0
        for c in uniq_fc:
            if picked >= limit:
                break
            k = norm(c["display"])
            if k in sel_names or c["pos"] not in positions:
                continue
            sel_names.add(k)
            selected.append({
                "name": c["display"],
                "wiki_title": None,
                "pos": c["pos"],
                "pos_raw": "GK" if c["pos"] == "TW" else ("DF" if c["pos"] in ("IV", "LV", "RV") else ("MF" if c["pos"] in ("DM", "OM", "LM", "RM") else "FW")),
                "no": 0,
                "age": c["age_2026"],
                "caps": 15,
                "goals": 2,
                "club": c["club"],
                "fc27_overall": c["overall"],
                "fc27_attrs": c["attrs"],
            })
            picked += 1

    # Idealverteilung 26er-Kader: 3 TW, 8 ABW, 8 MF, 7 ST
    pick_from_fc({"TW"}, 3)
    pick_from_fc({"IV", "LV", "RV"}, 8)
    pick_from_fc({"DM", "OM", "LM", "RM"}, 8)
    pick_from_fc({"ST", "LF", "RF"}, 7)
    # Auffüllen aus übrigem FC27-Pool bis 26
    if len(selected) < 26:
        pick_from_fc(set(POS_LIST), 26 - len(selected))

    # Falls < 23 Spieler oder < 2 TW: Wikipedia Current Squad hinzuziehen
    gk_count = sum(1 for p in selected if p["pos"] == "TW")
    used_real = len(selected) >= 20
    if len(selected) < 23 or gk_count < 2:
        page = WIKI_NATIONAL_TEAM_PAGE.get(team_code)
        if not page and aliases:
            page = aliases[0].replace(" ", "_") + "_national_football_team"
        if page:
            wt = wiki.fetch_wikitext(page)
            if wt:
                wiki_players = parse_national_team_current_squad(wt, 2026)
                if wiki_players:
                    used_real = True
                # Zuerst fehlende TW ergänzen
                for wp in wiki_players:
                    if len(selected) >= 26:
                        break
                    k = norm(wp["name"])
                    if k in sel_names:
                        continue
                    if gk_count < 2 and wp["pos_raw"] == "GK":
                        sel_names.add(k)
                        wp["pos"] = "TW"
                        selected.append(wp)
                        gk_count += 1
                # Danach restliche Spieler bis 26
                for wp in wiki_players:
                    if len(selected) >= 26:
                        break
                    k = norm(wp["name"])
                    if k in sel_names:
                        continue
                    sel_names.add(k)
                    selected.append(wp)

    # Falls immer noch < 22 Spieler oder < 2 TW (absoluter Notfall-Fallback): deterministisch ergänzen
    while sum(1 for p in selected if p.get("pos") == "TW" or p.get("pos_raw") == "GK") < 2:
        idx = len(selected) + 1
        selected.append({
            "name": f"{team_code} Torwart {idx}",
            "wiki_title": None,
            "pos": "TW",
            "pos_raw": "GK",
            "no": 1 if idx == 1 else 12,
            "age": 26,
            "caps": 4,
            "goals": 0,
            "club": "",
        })
    fallback_pos = ["IV", "LV", "RV", "DM", "OM", "LM", "RM", "ST", "LF", "RF"]
    while len(selected) < 23:
        idx = len(selected) + 1
        fp = fallback_pos[idx % len(fallback_pos)]
        selected.append({
            "name": f"{team_code} Nationalspieler {idx}",
            "wiki_title": None,
            "pos": fp,
            "pos_raw": "DF" if fp in ("IV", "LV", "RV") else ("MF" if fp in ("DM", "OM", "LM", "RM") else "FW"),
            "no": idx,
            "age": 24,
            "caps": 3,
            "goals": 0,
            "club": "",
        })

    # Rückennummern 1..N sauber vergeben falls 0
    used_nos = {p["no"] for p in selected if 1 <= p.get("no", 0) <= 99}
    next_no = 1
    # TW bevorzugt 1, 12, 23
    for p in selected:
        if p.get("no", 0) == 0:
            if p.get("pos") == "TW":
                for cand in (1, 12, 23, 13, 22):
                    if cand not in used_nos:
                        p["no"] = cand
                        used_nos.add(cand)
                        break
            if p.get("no", 0) == 0:
                while next_no in used_nos:
                    next_no += 1
                p["no"] = next_no
                used_nos.add(next_no)

    return selected[:26], used_real


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--fc27", default=str(ROOT.parent / "players_fc27.csv"))
    parser.add_argument("--cache-dir", default=str(Path(os.environ.get("TEMP", "/tmp")) / "fm_wiki_cache"))
    parser.add_argument("--verify-images", type=int, default=12)
    args = parser.parse_args()

    hist = json.loads(HISTORICAL_JSON.read_text(encoding="utf-8"))
    fc27_by_name, fc27_by_nat = load_fc27(Path(args.fc27))
    cartoon_by_name = load_cartoon_name_map()
    wiki = WikiClient(Path(args.cache_dir))

    print(f"Geladen: {len(fc27_by_name)} FC27-Namensschlüssel, {len(cartoon_by_name)} TheSportsDB-Cartoons")

    # 1) Alle 14 historischen Turnierseiten von Wikipedia laden & parsen
    wiki_tournaments: dict[str, dict[str, list[dict]]] = {}
    for tid, page_title in WIKI_TOURNAMENT_PAGES.items():
        t_obj = next(t for t in hist["tournaments"] if t["id"] == tid)
        wt = wiki.fetch_wikitext(page_title)
        if not wt:
            print(f"FEHLER: Wikipedia-Seite {page_title} nicht gefunden!", file=sys.stderr)
            sys.exit(1)
        parsed = parse_tournament_wikitext(wt, t_obj["year"])
        expected_codes = [tm["code"] for g in t_obj["groups"] for tm in g["teams"]]
        missing = [c for c in expected_codes if c not in parsed]
        print(f"  {tid:10s} ({page_title}): {len(parsed)}/{len(expected_codes)} Teams geparst" + (f" | FEHLT: {missing}" if missing else ""))
        wiki_tournaments[tid] = parsed

    # 2) Alle 408 Team-Kader zusammenbauen
    raw_squads: dict[str, dict[str, list[dict]]] = {}
    real_team_count = 0
    total_team_count = 0
    all_wiki_titles: set[str] = set()
    player_wiki_title_by_norm: dict[str, str] = {}

    for t in hist["tournaments"]:
        tid = t["id"]
        tyear = t["year"]
        raw_squads[tid] = {}
        for g in t["groups"]:
            for tm in g["teams"]:
                code = tm["code"]
                strength = tm["strength"]
                total_team_count += 1
                if tid == "wc_2026":
                    squad, is_real = build_wc2026_squad(code, strength, fc27_by_nat, wiki)
                    if is_real:
                        real_team_count += 1
                else:
                    squad = wiki_tournaments.get(tid, {}).get(code)
                    if squad and len(squad) >= 18:
                        real_team_count += 1
                        squad = [dict(p) for p in squad]
                    else:
                        # Fallback: falls ein Team in Wikipedia eine abweichende Überschrift hatte
                        print(f"  WARNUNG: Fallback-Kader für {tid} {code} ({tm['name']})")
                        squad, _ = build_wc2026_squad(code, strength, fc27_by_nat, wiki)

                # Mindestens 2 TW sicherstellen
                if sum(1 for p in squad if p.get("pos") == "TW" or p.get("pos_raw") == "GK") < 2:
                    for p in squad:
                        if p.get("pos") != "TW" and p.get("pos_raw") != "GK":
                            p["pos"] = "TW"
                            p["pos_raw"] = "GK"
                            if sum(1 for x in squad if x.get("pos") == "TW" or x.get("pos_raw") == "GK") >= 2:
                                break

                assign_tactical_positions(squad, fc27_by_name, code)

                for p in squad:
                    ovr, attrs = compute_player_overall(p, strength, tyear, code, fc27_by_name)
                    p["overall"] = ovr
                    p["attrs"] = attrs
                    nk = norm(p["name"])
                    if p.get("wiki_title"):
                        all_wiki_titles.add(p["wiki_title"])
                        player_wiki_title_by_norm.setdefault(nk, p["wiki_title"])
                    elif nk not in cartoon_by_name:
                        # Für WM-2026-FC27-Spieler ohne TheSportsDB-Cartoon: direkter Wikipedia-Titel versuchen
                        all_wiki_titles.add(p["name"])
                        player_wiki_title_by_norm.setdefault(nk, p["name"])

                raw_squads[tid][code] = squad

    print(f"\nEchte Team-Kader: {real_team_count}/{total_team_count}")

    # 3) Wikimedia Commons Porträts per gebündelten 50er-Batch-Abfragen holen
    # Nur für Spieler abfragen, die noch keinen TheSportsDB-Cartoon haben
    needed_titles = sorted({
        wt for nk, wt in player_wiki_title_by_norm.items()
        if nk not in cartoon_by_name
    })
    print(f"Frage Wikimedia Commons Porträts für {len(needed_titles)} Wikipedia-Artikel ab (50er-Batches)...")
    wiki_images: dict[str, str] = {}
    batch_size = 50
    for i in range(0, len(needed_titles), batch_size):
        batch = needed_titles[i:i + batch_size]
        res = wiki.fetch_pageimages_batch(batch)
        wiki_images.update(res)
        if (i // batch_size) % 20 == 0:
            print(f"  Batch {i // batch_size + 1}/{(len(needed_titles) + batch_size - 1) // batch_size} -> {len(wiki_images)} Porträts bisher")

    print(f"Wikimedia-Porträts gefunden: {len(wiki_images)} / {len(needed_titles)}")

    # 4) Dedupliziertes kompaktes Format erzeugen
    player_table: list[list[str]] = []
    player_idx_map: dict[tuple[str, str, str], int] = {}
    club_table: list[str] = [""]
    club_idx_map: dict[str, int] = {"": 0}
    attrs_table: list[list[int]] = []
    attrs_idx_map: dict[tuple[int, ...], int] = {}
    images_out: dict[str, str] = {}

    squads_compact: dict[str, dict[str, list[list[int]]]] = {}
    total_entries = 0
    entries_with_image = 0
    unique_with_cartoon = 0
    unique_with_wiki = 0

    for tid, teams_map in raw_squads.items():
        squads_compact[tid] = {}
        for code, squad in teams_map.items():
            compact_list = []
            for p in squad:
                disp = re.sub(r"\s+", " ", p["name"]).strip()
                fn, ln = split_name(disp)
                pkey = (disp, fn, ln)
                nk = norm(disp)

                # Bild-URL bestimmen (Prio 1: TheSportsDB-Cartoon, Prio 2: Wikimedia Commons)
                img_url = cartoon_by_name.get(nk)
                img_src = "cartoon" if img_url else None
                if not img_url:
                    wt = p.get("wiki_title") or player_wiki_title_by_norm.get(nk)
                    if wt and wt in wiki_images:
                        img_url = wiki_images[wt]
                        img_src = "wiki"

                if pkey not in player_idx_map:
                    img_key = ""
                    if img_url:
                        img_key = f"p{len(player_table)}"
                        images_out[img_key] = img_url
                        if img_src == "cartoon":
                            unique_with_cartoon += 1
                        else:
                            unique_with_wiki += 1
                    player_idx_map[pkey] = len(player_table)
                    player_table.append([disp, fn, ln, img_key])

                p_idx = player_idx_map[pkey]
                # Falls der Spieler beim ersten Turnier kein Bild hatte, aber später doch eins hat:
                if not player_table[p_idx][3] and img_url:
                    img_key = f"p{p_idx}"
                    player_table[p_idx][3] = img_key
                    images_out[img_key] = img_url
                    if img_src == "cartoon":
                        unique_with_cartoon += 1
                    else:
                        unique_with_wiki += 1

                if player_table[p_idx][3]:
                    entries_with_image += 1

                club = re.sub(r"\s+", " ", p.get("club") or "").strip()
                if club not in club_idx_map:
                    club_idx_map[club] = len(club_table)
                    club_table.append(club)
                c_idx = club_idx_map[club]

                a_idx = -1
                if p.get("attrs"):
                    at = tuple(p["attrs"])
                    if at not in attrs_idx_map:
                        attrs_idx_map[at] = len(attrs_table)
                        attrs_table.append(list(at))
                    a_idx = attrs_idx_map[at]

                pos_i = POS_IDX[p["pos"]]
                no = max(1, min(99, int(p.get("no") or 0) or 99))
                age = max(16, min(45, int(p.get("age") or 25)))
                ovr = max(45, min(99, int(p["overall"])))

                compact_list.append([p_idx, pos_i, no, age, c_idx, ovr, a_idx])
                total_entries += 1

            squads_compact[tid][code] = compact_list

    out_payload = {
        "source": "Wikipedia MediaWiki API (WM 1998–2022, EM 2000–2024) & EA SPORTS FC 27 + Wikipedia Nationalteams (WM 2026)",
        "players": player_table,
        "clubs": club_table,
        "attrs": attrs_table,
        "squads": squads_compact,
    }

    OUT_SQUADS_JSON.write_text(json.dumps(out_payload, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    OUT_IMAGES_JSON.write_text(json.dumps(images_out, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")

    sq_size = OUT_SQUADS_JSON.stat().st_size
    im_size = OUT_IMAGES_JSON.stat().st_size
    print(f"\n=== FERTIG ===")
    print(f"squads.json: {sq_size:,} Bytes ({sq_size / 1024:.1f} KB)")
    print(f"tournamentPlayerImages.json: {im_size:,} Bytes ({im_size / 1024:.1f} KB)")
    print(f"Turniere: {len(squads_compact)}, Teams: {total_team_count} (echte Kader: {real_team_count})")
    print(f"Spieler-Einträge gesamt: {total_entries:,}, einzigartige Spieler: {len(player_table):,}")
    print(f"Bild-Abdeckung (Einträge): {entries_with_image:,}/{total_entries:,} ({entries_with_image * 100.0 / total_entries:.1f}%)")
    print(f"Bild-Abdeckung (einzigartige Spieler): {len(images_out):,}/{len(player_table):,} ({len(images_out) * 100.0 / len(player_table):.1f}%) [Cartoons: {unique_with_cartoon:,}, Wikimedia: {unique_with_wiki:,}]")

    # 5) Stichproben-HTTP-Prüfung (mind. 10 gematchte Wikimedia & TheSportsDB URLs -> HTTP 200)
    if args.verify_images > 0:
        wiki_sample = [u for u in images_out.values() if "wikimedia.org" in u][: args.verify_images // 2]
        tsdb_sample = [u for u in images_out.values() if "thesportsdb.com" in u][: args.verify_images - len(wiki_sample)]
        sample_urls = wiki_sample + tsdb_sample
        ok = 0
        for u in sample_urls:
            try:
                req = urllib.request.Request(u, method="HEAD", headers={"User-Agent": UA})
                with urllib.request.urlopen(req, timeout=15) as resp:
                    if resp.status == 200:
                        ok += 1
                    else:
                        print(f"  HTTP {resp.status}: {u}")
            except Exception as e:
                print(f"  HTTP ERR ({e}): {u}")
        print(f"Stichproben-HTTP-Check: {ok}/{len(sample_urls)} URLs -> HTTP 200")


if __name__ == "__main__":
    main()
