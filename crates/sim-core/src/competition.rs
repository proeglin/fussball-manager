//! Pokal-/Europapokal-Wettbewerbe (Runden statt Spieltage) und der gemeinsame Saison-Kalender.
use crate::data::{
    default_budget, derive_short, ensure_playable_squad, generate_squad, real_squad, ClubDef, Ids,
    LeagueDef, SquadFileDef, SquadTemplate,
};
use crate::model::*;
use crate::rng::Rng;
use crate::table::{table_for, TableRow};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Deserialize)]
pub struct CompDef {
    pub id: String,
    pub name: String,
    pub country: String,
    pub season: String,
    /// Ligaphase (Champions League): feste Spieltage, danach qualifizieren sich `qualify` Teams.
    #[serde(default)]
    pub league_phase: Option<LeaguePhaseDef>,
    pub stages: Vec<StageDef>,
    pub participants: Vec<String>,
    #[serde(default)]
    pub external_clubs: Vec<ExternalDef>,
}

#[derive(Debug, Deserialize)]
pub struct LeaguePhaseDef {
    pub qualify: u16,
    pub matchdays: Vec<LeaguePhaseDay>,
}

#[derive(Debug, Deserialize)]
pub struct LeaguePhaseDay {
    pub matchday: u16,
    pub matches: Vec<LeaguePhaseMatch>,
}

#[derive(Debug, Deserialize)]
pub struct LeaguePhaseMatch {
    pub home: String,
    pub away: String,
    pub date: Option<String>,
}

/// K.o.-Stufe; `survivors` = Anzahl Teams, die nach der Stufe noch dabei sind.
#[derive(Debug, Deserialize)]
pub struct StageDef {
    pub name: String,
    pub date: String,
    pub survivors: u16,
}

/// Teilnehmer ohne Platz in einer der Ligen (bekommt einen generierten Kader).
#[derive(Debug, Deserialize)]
pub struct ExternalDef {
    pub name: String,
    pub short: Option<String>,
    pub strength: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub country: String,
}

/// Kanonische Anzeigereihenfolge für alle Pokalwettbewerbe in der gesamten App:
/// 1. Champions League, 2. Europa League, 3. DFB-Pokal, 4. FA-Cup, 5. Copa Del Rey, 6. Coppa Italia.
pub fn cup_order_index(id_or_name: &str) -> usize {
    let normalized = id_or_name
        .trim()
        .to_ascii_lowercase()
        .replace(['_', ' '], "-");
    match normalized.as_str() {
        "champions-league" | "uefa-champions-league" | "ucl" => 0,
        "europa-league" | "uefa-europa-league" | "uel" => 1,
        "dfb-pokal" => 2,
        "fa-cup" => 3,
        "copa-del-rey" => 4,
        "coppa-italia" => 5,
        _ => usize::MAX,
    }
}

/// Alle wählbaren Wettbewerbe (Ligen zuerst, Pokale in fester kanonischer Reihenfolge), ohne einen Spielstand zu bauen.
pub fn catalog<S: AsRef<str>, C: AsRef<str>>(
    leagues: &[S],
    comps: &[C],
) -> Result<Vec<CatalogEntry>, String> {
    let mut out = Vec::new();
    for s in leagues {
        let d: LeagueDef = serde_json::from_str(s.as_ref()).map_err(|e| e.to_string())?;
        out.push(CatalogEntry {
            id: d.id,
            name: d.name,
            kind: "league",
            country: d.country,
        });
    }
    let mut cups = Vec::new();
    for s in comps {
        let d: CompDef = serde_json::from_str(s.as_ref()).map_err(|e| e.to_string())?;
        cups.push(CatalogEntry {
            id: d.id,
            name: d.name,
            kind: "cup",
            country: d.country,
        });
    }
    cups.sort_by(|a, b| {
        cup_order_index(&a.id)
            .cmp(&cup_order_index(&b.id))
            .then_with(|| a.name.cmp(&b.name))
    });
    out.extend(cups);
    Ok(out)
}

impl Competition {
    pub fn champion(&self) -> Option<ClubId> {
        let last = self.rounds.last()?;
        if last.phase != RoundPhase::Knockout {
            return None;
        }
        self.fixtures
            .iter()
            .find(|m| m.matchday == last.number && m.status == MatchStatus::Played)
            .and_then(|m| m.winner)
    }

    fn round_done(&self, number: u16) -> bool {
        let mut any = false;
        for m in self.fixtures.iter().filter(|m| m.matchday == number) {
            any = true;
            if m.status != MatchStatus::Played {
                return false;
            }
        }
        any
    }

    pub fn league_phase_table(&self, names: &HashMap<ClubId, String>) -> Vec<TableRow> {
        let clubs: Vec<(ClubId, String)> = self
            .participants
            .iter()
            .map(|id| (*id, names.get(id).cloned().unwrap_or_default()))
            .collect();
        let fx: Vec<Match> = self
            .fixtures
            .iter()
            .filter(|m| self.rounds[m.matchday as usize - 1].phase == RoundPhase::LeaguePhase)
            .cloned()
            .collect();
        table_for(&clubs, &fx)
    }
}

/// Baut alle Wettbewerbe. Vereine werden über den Namen den Ligavereinen zugeordnet;
/// unbekannte Teilnehmer müssen unter `external_clubs` stehen und bekommen einen generierten Kader.
pub(crate) fn build_competitions<C: AsRef<str>>(
    sources: &[C],
    clubs: &[&Club],
    squads: &[SquadFileDef],
    overrides: Option<&crate::editor::CustomDatabase>,
    ids: &mut Ids,
    rng: &mut Rng,
) -> Result<(Vec<Competition>, Vec<Club>), String> {
    let mut by_name: HashMap<String, (ClubId, u8)> = HashMap::new();
    for c in clubs {
        by_name.entry(c.name.clone()).or_insert((c.id, c.strength));
    }
    let mut externals: Vec<Club> = Vec::new();
    let mut comps = Vec::new();
    for src in sources {
        let def: CompDef = serde_json::from_str(src.as_ref())
            .map_err(|e| format!("Wettbewerbsdatei ungültig: {e}"))?;
        for e in &def.external_clubs {
            if by_name.contains_key(&e.name) {
                continue;
            }
            ids.club += 1;
            let cdef = ClubDef {
                name: e.name.clone(),
                short: e.short.clone(),
                strength: e.strength,
                budget_m: None,
                players: None,
            };
            let mut players = real_squad(
                &cdef,
                1,
                squads.iter().find(|s| s.league_id == "extern"),
                ids,
            )
            .unwrap_or_else(|| generate_squad(&cdef, SquadTemplate::default(), ids, rng));
            ensure_playable_squad(&cdef, &mut players, ids, rng);
            if let Some(db) = overrides {
                crate::editor::apply_club_overrides(&e.name, &mut players, ids, db);
            }
            externals.push(Club {
                id: ids.club,
                name: e.name.clone(),
                short: e.short.clone().unwrap_or_else(|| derive_short(&e.name)),
                league_id: "extern".into(),
                strength: e.strength,
                budget: default_budget(e.strength),
                players,
                season_finance: ClubSeasonFinance::default(),
            });
            by_name.insert(e.name.clone(), (ids.club, e.strength));
        }
        comps.push(build_one(&def, &by_name, ids)?);
    }
    Ok((comps, externals))
}

fn build_one(
    def: &CompDef,
    by_name: &HashMap<String, (ClubId, u8)>,
    ids: &mut Ids,
) -> Result<Competition, String> {
    let find = |n: &str| {
        by_name
            .get(n)
            .copied()
            .ok_or_else(|| format!("Wettbewerb '{}': unbekannter Verein '{n}'", def.id))
    };
    let mut participants: Vec<(ClubId, u8)> = Vec::new();
    let mut seen = HashSet::new();
    for n in &def.participants {
        let (id, s) = find(n)?;
        if seen.insert(id) {
            participants.push((id, s));
        }
    }
    if participants.len() < 2 {
        return Err(format!("Wettbewerb '{}' braucht Teilnehmer", def.id));
    }
    let mut rounds: Vec<Round> = Vec::new();
    let mut fixtures: Vec<Match> = Vec::new();
    let mut qualify = 0u16;
    let mut alive = participants.len() as u16;
    if let Some(lp) = &def.league_phase {
        qualify = lp.qualify;
        alive = qualify;
        for day in &lp.matchdays {
            let number = rounds.len() as u16 + 1;
            let mut date: Option<String> = None;
            for f in &day.matches {
                let (home, away) = (find(&f.home)?.0, find(&f.away)?.0);
                if home == away {
                    return Err(format!("Wettbewerb '{}': Verein gegen sich selbst", def.id));
                }
                ids.matches += 1;
                fixtures.push(crate::data::new_match(
                    ids.matches,
                    &def.id,
                    number,
                    home,
                    away,
                    f.date.clone(),
                ));
                if let Some(d) = &f.date {
                    if date.as_ref().map_or(true, |x| d < x) {
                        date = Some(d.clone());
                    }
                }
            }
            rounds.push(Round {
                number,
                name: format!("Ligaphase Spieltag {}", day.matchday),
                date,
                phase: RoundPhase::LeaguePhase,
                step: 0,
                survivors: 0,
                generated: true,
                byes: Vec::new(),
            });
        }
    }
    for st in &def.stages {
        if alive <= st.survivors {
            continue; // Stufe entfällt, weil nicht genug Teams für Spiele vorhanden sind
        }
        let m = (alive - st.survivors).min(alive / 2);
        alive -= m;
        rounds.push(Round {
            number: rounds.len() as u16 + 1,
            name: st.name.clone(),
            date: Some(st.date.clone()),
            phase: RoundPhase::Knockout,
            step: 0,
            survivors: alive,
            generated: false,
            byes: Vec::new(),
        });
    }
    for w in rounds.windows(2) {
        if let (Some(a), Some(b)) = (&w[0].date, &w[1].date) {
            if a >= b {
                return Err(format!(
                    "Wettbewerb '{}': Runde '{}' liegt nicht nach '{}'",
                    def.id, w[1].name, w[0].name
                ));
            }
        }
    }
    let seeds = if def.league_phase.is_some() {
        Vec::new()
    } else {
        let mut p = participants.clone();
        p.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        p.iter().map(|x| x.0).collect()
    };
    Ok(Competition {
        id: def.id.clone(),
        name: def.name.clone(),
        country: def.country.clone(),
        season: def.season.clone(),
        rounds,
        fixtures,
        participants: participants.iter().map(|p| p.0).collect(),
        seeds,
        qualify,
    })
}

/// Erzeugt alle K.o.-Runden, deren Vorrunde komplett gespielt ist.
pub(crate) fn advance(
    comp: &mut Competition,
    names: &HashMap<ClubId, String>,
    next_match_id: &mut MatchId,
    rng: &mut Rng,
) {
    let mut lp_ranked = false;
    loop {
        let Some(idx) = comp.rounds.iter().position(|r| !r.generated) else {
            return;
        };
        let round_no = comp.rounds[idx].number;
        let mut alive: Vec<ClubId>;
        if idx == 0 || comp.rounds[idx - 1].phase == RoundPhase::LeaguePhase {
            if idx > 0 {
                if !comp.round_done(comp.rounds[idx - 1].number) {
                    return;
                }
                if !lp_ranked && comp.seeds.is_empty() {
                    comp.seeds = comp
                        .league_phase_table(names)
                        .iter()
                        .map(|r| r.club_id)
                        .collect();
                    lp_ranked = true;
                }
            }
            alive = comp.seeds.clone();
            if comp.qualify > 0 {
                alive.truncate(comp.qualify as usize);
            }
        } else {
            let prev = comp.rounds[idx - 1].number;
            if !comp.round_done(prev) {
                return;
            }
            alive = comp.rounds[idx - 1].byes.clone();
            alive.extend(
                comp.fixtures
                    .iter()
                    .filter(|m| m.matchday == prev)
                    .filter_map(|m| m.winner),
            );
            let rank = |id: &ClubId| {
                comp.seeds
                    .iter()
                    .position(|s| s == id)
                    .unwrap_or(usize::MAX)
            };
            alive.sort_by_key(rank);
        }
        let m = alive.len() - comp.rounds[idx].survivors as usize;
        let split = alive.len() - 2 * m;
        let byes = alive[..split].to_vec();
        let mut playing = alive[split..].to_vec();
        rng.shuffle(&mut playing);
        for pair in playing.chunks(2) {
            *next_match_id += 1;
            let mut mt = crate::data::new_match(
                *next_match_id,
                &comp.id,
                round_no,
                pair[0],
                pair[1],
                comp.rounds[idx].date.clone(),
            );
            mt.step = comp.rounds[idx].step;
            comp.fixtures.push(mt);
        }
        comp.rounds[idx].byes = byes;
        comp.rounds[idx].generated = true;
    }
}

pub(crate) fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Tage seit 1970-01-01 -> ISO-Datum (YYYY-MM-DD).
pub(crate) fn civil_from_days(z: i64) -> String {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}")
}

/// ISO-Datum (YYYY-MM-DD) -> Tage seit 1970-01-01.
pub fn day_number(date: &str) -> Option<i64> {
    let mut it = date.get(..10)?.split('-');
    let y = it.next()?.parse().ok()?;
    let m = it.next()?.parse().ok()?;
    let d = it.next()?.parse().ok()?;
    Some(days_from_civil(y, m, d))
}

/// Maximaler Abstand (Tage), innerhalb dessen Pokalrunden verschiedener Wettbewerbe zu einem Schritt werden.
const MERGE_DAYS: i64 = 3;

struct Item {
    day: i64,
    league_day: Option<u16>,
    comp: usize,
    round: usize,
    date: Option<String>,
}

/// Baut den chronologischen Kalender. Liga-Spieltag k liegt beim Median der Termine aller Ligen;
/// Pokalrunden liegen an ihrem eigenen Datum und damit in der Lücke zwischen den Liga-Spieltagen.
pub fn build_calendar(leagues: &mut [League], comps: &mut [Competition]) -> Vec<Step> {
    let max_day = leagues.iter().map(|l| l.matchday_count).max().unwrap_or(0);
    let mut items: Vec<Item> = Vec::new();
    let mut prev = i64::MIN;
    let mut prev_date: Option<String> = None;
    for k in 1..=max_day {
        let mut days: Vec<(i64, String)> = leagues
            .iter()
            .flat_map(|l| l.fixtures.iter().filter(|m| m.matchday == k))
            .filter_map(|m| m.date.clone())
            .filter_map(|d| day_number(&d).map(|n| (n, d)))
            .collect();
        days.sort();
        let (day, date) = match days.get(days.len() / 2) {
            Some((n, d)) => (*n, Some(d.clone())),
            None if prev == i64::MIN => (0, None),
            None => (prev + 7, None),
        };
        let (day, date) = if day < prev {
            (prev, prev_date.clone())
        } else {
            (day, date)
        };
        prev = day;
        prev_date = date.clone();
        items.push(Item {
            day,
            league_day: Some(k),
            comp: 0,
            round: 0,
            date,
        });
    }
    for (ci, c) in comps.iter().enumerate() {
        for (ri, r) in c.rounds.iter().enumerate() {
            if let Some(d) = r.date.as_deref() {
                if let Some(n) = day_number(d) {
                    items.push(Item {
                        day: n,
                        league_day: None,
                        comp: ci,
                        round: ri,
                        date: r.date.clone(),
                    });
                }
            }
        }
    }
    // Ligatage vor Pokalrunden am selben Datum; sonst stabil nach Wettbewerb/Runde.
    items.sort_by_key(|i| (i.day, i.league_day.is_none(), i.comp, i.round));

    let mut steps: Vec<Step> = Vec::new();
    let mut group_start = i64::MIN;
    for it in &items {
        if let Some(k) = it.league_day {
            steps.push(Step {
                label: format!("Spieltag {k}"),
                date: it.date.clone(),
                league_day: Some(k),
                rounds: Vec::new(),
            });
            group_start = i64::MIN;
            continue;
        }
        let c = &comps[it.comp];
        let r = &c.rounds[it.round];
        let label = format!("{} – {}", c.name, r.name);
        let can_merge = group_start != i64::MIN
            && it.day - group_start <= MERGE_DAYS
            && steps.last().map_or(false, |s| {
                s.league_day.is_none() && !s.rounds.iter().any(|(id, _)| *id == c.id)
            });
        if can_merge {
            let s = steps.last_mut().unwrap();
            s.label = format!("{} · {}", s.label, label);
            s.rounds.push((c.id.clone(), r.number));
        } else {
            steps.push(Step {
                label,
                date: it.date.clone(),
                league_day: None,
                rounds: vec![(c.id.clone(), r.number)],
            });
            group_start = it.day;
        }
    }

    let mut step_of_round: HashMap<(String, u16), u16> = HashMap::new();
    for (i, s) in steps.iter().enumerate() {
        for r in &s.rounds {
            step_of_round.insert(r.clone(), i as u16 + 1);
        }
    }
    let step_of_day: HashMap<u16, u16> = steps
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.league_day.map(|k| (k, i as u16 + 1)))
        .collect();
    for l in leagues.iter_mut() {
        for m in &mut l.fixtures {
            m.step = step_of_day.get(&m.matchday).copied().unwrap_or(0);
        }
    }
    for c in comps.iter_mut() {
        let id = c.id.clone();
        for r in &mut c.rounds {
            r.step = step_of_round
                .get(&(id.clone(), r.number))
                .copied()
                .unwrap_or(0);
        }
        let steps_by_round: HashMap<u16, u16> =
            c.rounds.iter().map(|r| (r.number, r.step)).collect();
        for m in &mut c.fixtures {
            m.step = steps_by_round.get(&m.matchday).copied().unwrap_or(0);
        }
    }
    steps
}
