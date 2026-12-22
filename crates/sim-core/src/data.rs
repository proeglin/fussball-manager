//! Liga-Definitionen (JSON) -> Spielmodell. Ligen sind reine Daten.
use crate::model::*;
use crate::rng::Rng;
use crate::schedule;
use serde::Deserialize;

include!(concat!(env!("OUT_DIR"), "/embedded_leagues.rs"));

#[derive(Debug, Deserialize)]
pub struct LeagueDef {
    pub id: String,
    pub name: String,
    pub country: String,
    pub tier: u8,
    pub season: String,
    #[serde(default)]
    pub squad_template: SquadTemplate,
    pub clubs: Vec<ClubDef>,
}

/// Kader-Grundstruktur: Anzahl Spieler je Position.
#[derive(Debug, Deserialize, Clone, Copy)]
#[serde(default)]
pub struct SquadTemplate {
    pub gk: u8,
    pub df: u8,
    pub mf: u8,
    pub fw: u8,
}

impl Default for SquadTemplate {
    fn default() -> Self {
        Self {
            gk: 3,
            df: 8,
            mf: 8,
            fw: 6,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct ClubDef {
    pub name: String,
    pub short: Option<String>,
    pub strength: u8,
    /// Transferbudget in Mio. Euro; sonst aus der Stärke abgeleitet.
    pub budget_m: Option<f64>,
    /// Optionaler expliziter Kader; sonst wird er aus `squad_template` generiert.
    pub players: Option<Vec<PlayerDef>>,
}

#[derive(Debug, Deserialize)]
pub struct PlayerDef {
    pub name: String,
    pub position: Position,
    pub age: u8,
    pub overall: u8,
    pub market_value: Option<u64>,
    #[serde(default)]
    pub contract_until: Option<u16>,
}

/// Echter Spielplan einer Liga: Spieltage mit Paarungen (Vereinsnamen wie in der Liga-Datei).
#[derive(Debug, Deserialize)]
pub struct ScheduleDef {
    pub league_id: String,
    pub matchdays: Vec<MatchdayDef>,
}

#[derive(Debug, Deserialize)]
pub struct MatchdayDef {
    pub matchday: u16,
    pub matches: Vec<FixtureDef>,
}

#[derive(Debug, Deserialize)]
pub struct FixtureDef {
    pub home: String,
    pub away: String,
    pub date: Option<String>,
}

/// Echte Kader einer Liga (z. B. aus TheSportsDB); Vereine werden über den Namen zugeordnet.
#[derive(Debug, Deserialize)]
pub struct SquadFileDef {
    pub league_id: String,
    pub clubs: Vec<ClubSquadDef>,
}

#[derive(Debug, Deserialize)]
pub struct ClubSquadDef {
    pub club: String,
    pub players: Vec<RealPlayerDef>,
}

#[derive(Debug, Deserialize)]
pub struct RealPlayerDef {
    pub api_id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
    pub position: Position,
    /// ISO-Datum `JJJJ-MM-TT`.
    pub born: Option<String>,
    /// Echte Gesamtstärke (EA SPORTS FC 27), sonst FNV-1a-Fallback.
    #[serde(default)]
    pub overall: Option<u8>,
    /// Vertragsende-Jahr (z. B. 2027..=2031).
    #[serde(default)]
    pub contract_until: Option<u16>,
    /// Echte Detailattribute (EA SPORTS FC 27), sonst deterministisch aus `overall` abgeleitet.
    #[serde(default)]
    pub attributes: Option<PlayerAttributes>,
}

/// Stichtag für die Altersberechnung (Saisonstart 2026/27).
const REFERENCE_DATE: (i32, u32, u32) = (2026, 8, 1);

fn fnv1a(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn age_from(born: Option<&str>) -> Option<u8> {
    let mut it = born?.split('-').map(|x| x.parse::<i32>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    let (ry, rm, rd) = REFERENCE_DATE;
    let mut age = ry - y;
    if (rm as i32, rd as i32) < (m, d) {
        age -= 1;
    }
    u8::try_from(age).ok()
}

/// Deterministische Fallback-Vertragslaufzeit für generierte oder unvollständige Spieler.
pub(crate) fn fallback_contract_until(
    seed_key: &str,
    age: u8,
    overall: u8,
    club_strength: u8,
    season_year: u16,
) -> u16 {
    let h = fnv1a(seed_key);
    let roll = (h >> 8) % 100;
    let years: u16 = if age >= 33 {
        if roll < 44 {
            1
        } else if roll < 88 {
            2
        } else {
            3
        }
    } else if (age <= 24 && overall + 2 >= club_strength) || overall >= 82 {
        if roll < 5 {
            1
        } else if roll < 15 {
            2
        } else if roll < 42 {
            3
        } else if roll < 76 {
            4
        } else {
            5
        }
    } else if overall + 4 < club_strength {
        if roll < 20 {
            1
        } else if roll < 52 {
            2
        } else if roll < 80 {
            3
        } else if roll < 95 {
            4
        } else {
            5
        }
    } else if roll < 13 {
        1
    } else if roll < 42 {
        2
    } else if roll < 74 {
        3
    } else if roll < 94 {
        4
    } else {
        5
    };
    season_year.saturating_add(years)
}

/// Kader aus echten Daten (EA SPORTS FC 27 Werte, mit deterministischem FNV-1a-Fallback).
pub(crate) fn real_squad(
    def: &ClubDef,
    tier: u8,
    squads: Option<&SquadFileDef>,
    ids: &mut Ids,
) -> Option<Vec<Player>> {
    let squad = squads?.clubs.iter().find(|c| c.club == def.name)?;
    if squad.players.is_empty() {
        return None;
    }
    Some(
        squad
            .players
            .iter()
            .map(|p| {
                ids.player += 1;
                let age = age_from(p.born.as_deref()).unwrap_or(26).clamp(15, 45);
                let h = fnv1a(&format!("{}|{}", p.name, def.name));
                let overall = p.overall.map(|v| v.clamp(1, 99)).unwrap_or_else(|| {
                    (def.strength as i32 - 12 + (h % 19) as i32).clamp(30, 95) as u8
                });
                let base_mv = market_value_for_club(overall, age, tier, def.strength);
                let value_noise = 0.95 + ((h >> 20) % 11) as f64 / 100.0;
                let raw_mv = base_mv as f64 * value_noise;
                let step = if raw_mv >= 1_000_000.0 {
                    100_000.0
                } else {
                    50_000.0
                };
                let market_value =
                    (((raw_mv / step).round() as u64) * step as u64).clamp(100_000, 180_000_000);
                let contract_until = p.contract_until.filter(|&y| y >= 2027).unwrap_or_else(|| {
                    fallback_contract_until(
                        &format!(
                            "contract|{}|{}",
                            p.api_id.as_deref().unwrap_or(&p.name),
                            def.name
                        ),
                        age,
                        overall,
                        def.strength,
                        2026,
                    )
                });
                let (first_name, last_name) = match (&p.first_name, &p.last_name) {
                    (Some(fn_), Some(ln_)) if !ln_.trim().is_empty() => {
                        (fn_.trim().to_string(), ln_.trim().to_string())
                    }
                    _ => split_display_name(&p.name),
                };
                let attributes = match p.attributes {
                    Some(a) if a.matches_position(p.position) && a.all_in_range() => a,
                    _ => PlayerAttributes::from_overall(p.position, overall, h),
                };
                Player {
                    id: ids.player,
                    name: p.name.clone(),
                    first_name,
                    last_name,
                    position: p.position,
                    age,
                    birth_date: p.born.clone(),
                    api_id: p.api_id.clone(),
                    overall,
                    market_value,
                    contract_until,
                    attributes,
                    stats: PlayerStats::default(),
                    suspension: None,
                    injury: None,
                    league_yellow_cards: 0,
                    last_development: None,
                }
            })
            .collect(),
    )
}

#[derive(Default)]
pub(crate) struct Ids {
    pub(crate) club: ClubId,
    pub(crate) player: PlayerId,
    pub(crate) matches: MatchId,
}

const FIRST: &[&str] = &[
    "Luca", "Jonas", "Mateo", "Noah", "Leon", "Marco", "Diego", "Karim", "Tom", "Felix", "Hugo",
    "Andrea", "Pablo", "Nico", "Emil", "Yusuf", "Jamal", "Rafael", "Sandro", "Theo", "Ivan",
    "Milan", "Oskar", "Liam", "Bruno", "Enzo", "Tim", "Declan", "Kai", "Mehdi",
];
const LAST: &[&str] = &[
    "Müller", "Rossi", "García", "Smith", "Silva", "Novak", "Fischer", "Bianchi", "López", "Jones",
    "Costa", "Weber", "Moreno", "Taylor", "Ferrari", "Schmidt", "Ruiz", "Brown", "Conte",
    "Hoffmann", "Santos", "Wagner", "Esposito", "Martín", "Walker", "Becker", "Romano", "Navarro",
    "Clarke", "Keller",
];

/// Generiert deterministisch einen realistischen Spielernamen für Nachwuchsspieler.
pub(crate) fn generate_player_name(rng: &mut Rng) -> String {
    format!(
        "{} {}",
        FIRST[rng.range(0, FIRST.len() as i32 - 1) as usize],
        LAST[rng.range(0, LAST.len() as i32 - 1) as usize]
    )
}

/// Marktwert (Euro) aus echter Gesamtstärke und Alter (kalibriert auf FC-27-Ratings, 100 Tsd. – 180 Mio. €).
pub fn market_value(overall: u8, age: u8) -> u64 {
    market_value_for_club(overall, age, 1, 78)
}

/// Marktwert (Euro) zusätzlich gewichtet nach Liganiveau (`tier`) und Vereinsstärke (`club_strength`).
pub fn market_value_for_club(overall: u8, age: u8, tier: u8, club_strength: u8) -> u64 {
    let base = 50_000.0 * 1.185f64.powi(overall as i32 - 44);
    let age_factor = match age {
        0..=18 => 1.15,
        19..=21 => 1.25,
        22..=25 => 1.12,
        26..=28 => 1.00,
        29..=30 => 0.78,
        31..=32 => 0.55,
        33..=34 => 0.35,
        35..=36 => 0.20,
        _ => 0.12,
    };
    let tier_factor = if tier <= 1 { 1.0 } else { 0.78 };
    let club_factor = (0.80 + (club_strength as f64 - 60.0) * 0.01).clamp(0.80, 1.08);
    let raw = base * age_factor * tier_factor * club_factor;
    let step = if raw >= 1_000_000.0 {
        100_000.0
    } else {
        50_000.0
    };
    (((raw / step).round() as u64) * step as u64).clamp(100_000, 180_000_000)
}

pub(crate) fn default_budget(strength: u8) -> u64 {
    (1_000_000.0 * 1.12f64.powi(strength as i32 - 40)) as u64
}

pub(crate) fn derive_short(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphabetic())
        .take(3)
        .collect::<String>()
        .to_uppercase()
}

pub(crate) fn generate_squad(
    def: &ClubDef,
    tpl: SquadTemplate,
    ids: &mut Ids,
    rng: &mut Rng,
) -> Vec<Player> {
    let mut players = Vec::new();
    let groups: [(&[Position], u8); 4] = [
        (&[Position::TW], tpl.gk),
        (
            &[Position::IV, Position::IV, Position::LV, Position::RV],
            tpl.df,
        ),
        (
            &[Position::DM, Position::OM, Position::LM, Position::RM],
            tpl.mf,
        ),
        (&[Position::ST, Position::LF, Position::RF], tpl.fw),
    ];
    for (positions, count) in groups {
        let mut overalls: Vec<i32> = (0..count)
            .map(|_| (def.strength as i32 + rng.range(-9, 5)).clamp(30, 95))
            .collect();
        overalls.sort_unstable_by(|a, b| b.cmp(a));
        for (idx, overall) in overalls.into_iter().enumerate() {
            let pos = positions[idx % positions.len()];
            let age = rng.range(18, 36) as u8;
            let first_name = FIRST[rng.range(0, FIRST.len() as i32 - 1) as usize].to_string();
            let last_name = LAST[rng.range(0, LAST.len() as i32 - 1) as usize].to_string();
            let name = format!("{first_name} {last_name}");
            ids.player += 1;
            let ovr = overall as u8;
            let attr_seed = fnv1a(&format!("{name}|{}|{}", def.name, ids.player));
            let contract_until = fallback_contract_until(
                &format!("gen|{name}|{}|{}", def.name, ids.player),
                age,
                ovr,
                def.strength,
                2026,
            );
            players.push(Player {
                id: ids.player,
                name,
                first_name,
                last_name,
                position: pos,
                age,
                birth_date: None,
                api_id: None,
                overall: ovr,
                market_value: market_value_for_club(ovr, age, 1, def.strength),
                contract_until,
                attributes: PlayerAttributes::from_overall(pos, ovr, attr_seed),
                stats: PlayerStats::default(),
                suspension: None,
                injury: None,
                league_yellow_cards: 0,
                last_development: None,
            });
        }
    }
    players
}

/// Stellt sicher, dass ein realer Kader mindestens 2 Torhüter, jede Feldspieler-Linie
/// (Verteidigung/Mittelfeld/Sturm) sowie mindestens 18 Spieler umfasst.
/// Bestehende vollständige Kader bleiben unverändert (kein RNG-Verbrauch).
pub(crate) fn ensure_playable_squad(
    def: &ClubDef,
    players: &mut Vec<Player>,
    ids: &mut Ids,
    rng: &mut Rng,
) {
    let gks = players
        .iter()
        .filter(|pl| pl.position == Position::TW)
        .count();
    if gks < 2 {
        let tpl = SquadTemplate {
            gk: (2 - gks) as u8,
            df: 0,
            mf: 0,
            fw: 0,
        };
        players.extend(generate_squad(def, tpl, ids, rng));
    }
    let has_def = players
        .iter()
        .any(|p| p.position.line() == PositionGroup::Verteidigung);
    let has_mid = players
        .iter()
        .any(|p| p.position.line() == PositionGroup::Mittelfeld);
    let has_fwd = players
        .iter()
        .any(|p| p.position.line() == PositionGroup::Sturm);
    if !has_def || !has_mid || !has_fwd {
        let tpl = SquadTemplate {
            gk: 0,
            df: if has_def { 0 } else { 2 },
            mf: if has_mid { 0 } else { 2 },
            fw: if has_fwd { 0 } else { 2 },
        };
        players.extend(generate_squad(def, tpl, ids, rng));
    }
    if players.len() < 18 {
        let missing = (18 - players.len()) as u8;
        let df = missing / 3;
        let mf = missing / 3;
        let fw = missing - df - mf;
        let tpl = SquadTemplate { gk: 0, df, mf, fw };
        players.extend(generate_squad(def, tpl, ids, rng));
    }
}

fn build_league(
    def: &LeagueDef,
    schedule: Option<&ScheduleDef>,
    squads: Option<&SquadFileDef>,
    overrides: Option<&crate::editor::CustomDatabase>,
    ids: &mut Ids,
    rng: &mut Rng,
) -> Result<League, String> {
    if def.clubs.len() < 2 {
        return Err(format!("Liga '{}' braucht mindestens 2 Vereine", def.id));
    }
    let mut clubs = Vec::new();
    for c in &def.clubs {
        ids.club += 1;
        let players = match &c.players {
            Some(list) => list
                .iter()
                .map(|p| {
                    ids.player += 1;
                    let (first_name, last_name) = split_display_name(&p.name);
                    let attr_seed = fnv1a(&format!("{}|{}|{}", p.name, c.name, ids.player));
                    Player {
                        id: ids.player,
                        name: p.name.clone(),
                        first_name,
                        last_name,
                        position: p.position,
                        age: p.age,
                        birth_date: None,
                        api_id: None,
                        overall: p.overall,
                        market_value: p.market_value.unwrap_or_else(|| {
                            market_value_for_club(p.overall, p.age, def.tier, c.strength)
                        }),
                        contract_until: p.contract_until.unwrap_or_else(|| {
                            fallback_contract_until(
                                &format!("def|{}|{}", p.name, c.name),
                                p.age,
                                p.overall,
                                c.strength,
                                2026,
                            )
                        }),
                        attributes: PlayerAttributes::from_overall(
                            p.position, p.overall, attr_seed,
                        ),
                        stats: PlayerStats::default(),
                        suspension: None,
                        injury: None,
                        league_yellow_cards: 0,
                        last_development: None,
                    }
                })
                .collect(),
            None => match real_squad(c, def.tier, squads, ids) {
                Some(mut p) => {
                    ensure_playable_squad(c, &mut p, ids, rng);
                    if let Some(db) = overrides {
                        crate::editor::apply_club_overrides(&c.name, &mut p, ids, db);
                    }
                    p
                }
                None => {
                    let mut p = generate_squad(c, def.squad_template, ids, rng);
                    if let Some(db) = overrides {
                        crate::editor::apply_club_overrides(&c.name, &mut p, ids, db);
                    }
                    p
                }
            },
        };
        clubs.push(Club {
            id: ids.club,
            name: c.name.clone(),
            short: c.short.clone().unwrap_or_else(|| derive_short(&c.name)),
            league_id: def.id.clone(),
            strength: c.strength,
            budget: c
                .budget_m
                .map(|m| (m * 1e6) as u64)
                .unwrap_or_else(|| default_budget(c.strength)),
            players,
            season_finance: ClubSeasonFinance::default(),
        });
    }

    let mut fixtures = Vec::new();
    let matchday_count;
    if let Some(sch) = schedule {
        let mut count = 0;
        for day in &sch.matchdays {
            count = count.max(day.matchday);
            for f in &day.matches {
                let find = |n: &str| {
                    clubs
                        .iter()
                        .find(|c| c.name == n)
                        .map(|c| c.id)
                        .ok_or_else(|| format!("Spielplan '{}': unbekannter Verein '{n}'", def.id))
                };
                let (home, away) = (find(&f.home)?, find(&f.away)?);
                if home == away {
                    return Err(format!(
                        "Spielplan '{}': Verein spielt gegen sich selbst ({})",
                        def.id, f.home
                    ));
                }
                ids.matches += 1;
                fixtures.push(new_match(
                    ids.matches,
                    &def.id,
                    day.matchday,
                    home,
                    away,
                    f.date.clone(),
                ));
            }
        }
        matchday_count = count;
    } else {
        let mut order: Vec<ClubId> = clubs.iter().map(|c| c.id).collect();
        rng.shuffle(&mut order);
        let rounds = schedule::round_robin(&order);
        for (i, pairs) in rounds.iter().enumerate() {
            for (home, away) in pairs {
                ids.matches += 1;
                fixtures.push(new_match(
                    ids.matches,
                    &def.id,
                    i as u16 + 1,
                    *home,
                    *away,
                    None,
                ));
            }
        }
        matchday_count = rounds.len() as u16;
    }
    Ok(League {
        id: def.id.clone(),
        name: def.name.clone(),
        country: def.country.clone(),
        tier: def.tier,
        season: def.season.clone(),
        clubs,
        fixtures,
        matchday_count,
    })
}

pub(crate) fn new_match(
    id: MatchId,
    league: &str,
    matchday: u16,
    home: ClubId,
    away: ClubId,
    date: Option<String>,
) -> Match {
    Match {
        id,
        league_id: league.to_string(),
        matchday,
        home,
        away,
        status: MatchStatus::Scheduled,
        home_goals: 0,
        away_goals: 0,
        events: Vec::new(),
        manual: false,
        date,
        step: 0,
        winner: None,
        stats: None,
        home_lineup: None,
        away_lineup: None,
        finance_settled: false,
    }
}

/// Baut alle Ligen aus JSON-Strings. Ligen ohne Spielplan bekommen einen generierten Doppelrunden-Plan.
pub fn parse_squads<Q: AsRef<str>>(squads: &[Q]) -> Result<Vec<SquadFileDef>, String> {
    squads
        .iter()
        .map(|s| serde_json::from_str(s.as_ref()).map_err(|e| format!("Kader-JSON ungültig: {e}")))
        .collect()
}

pub fn build_leagues<S: AsRef<str>, P: AsRef<str>, Q: AsRef<str>>(
    sources: &[S],
    schedules: &[P],
    squads: &[Q],
    rng: &mut Rng,
) -> Result<Vec<League>, String> {
    build_leagues_with_overrides(sources, schedules, squads, None, rng)
}

pub fn build_leagues_with_overrides<S: AsRef<str>, P: AsRef<str>, Q: AsRef<str>>(
    sources: &[S],
    schedules: &[P],
    squads: &[Q],
    overrides: Option<&crate::editor::CustomDatabase>,
    rng: &mut Rng,
) -> Result<Vec<League>, String> {
    let squad_files = parse_squads(squads)?;
    let mut sched: Vec<ScheduleDef> = Vec::new();
    for src in schedules {
        sched.push(
            serde_json::from_str(src.as_ref())
                .map_err(|e| format!("Spielplan-JSON ungültig: {e}"))?,
        );
    }
    let mut ids = Ids::default();
    let mut leagues: Vec<League> = Vec::new();
    for src in sources {
        let def: LeagueDef =
            serde_json::from_str(src.as_ref()).map_err(|e| format!("Liga-JSON ungültig: {e}"))?;
        if leagues.iter().any(|l| l.id == def.id) {
            return Err(format!("Doppelte Liga-ID '{}'", def.id));
        }
        let schedule = sched.iter().find(|s| s.league_id == def.id);
        let squad = squad_files.iter().find(|s| s.league_id == def.id);
        leagues.push(build_league(
            &def, schedule, squad, overrides, &mut ids, rng,
        )?);
    }
    Ok(leagues)
}

pub fn embedded_sources() -> Vec<&'static str> {
    EMBEDDED_LEAGUES.iter().map(|(_, s)| *s).collect()
}

pub fn embedded_squads() -> Vec<&'static str> {
    EMBEDDED_SQUADS.iter().map(|(_, s)| *s).collect()
}

pub fn embedded_league_ids() -> Vec<String> {
    embedded_sources()
        .iter()
        .filter_map(|s| serde_json::from_str::<LeagueDef>(s).ok().map(|d| d.id))
        .collect()
}

pub fn embedded_competitions() -> Vec<&'static str> {
    EMBEDDED_COMPETITIONS.iter().map(|(_, s)| *s).collect()
}

pub fn embedded_schedules() -> Vec<&'static str> {
    EMBEDDED_SCHEDULES.iter().map(|(_, s)| *s).collect()
}
