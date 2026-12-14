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
        Self { gk: 3, df: 8, mf: 8, fw: 6 }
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
}

#[derive(Default)]
struct Ids {
    club: ClubId,
    player: PlayerId,
    matches: MatchId,
}

const FIRST: &[&str] = &[
    "Luca", "Jonas", "Mateo", "Noah", "Leon", "Marco", "Diego", "Karim", "Tom", "Felix", "Hugo", "Andrea",
    "Pablo", "Nico", "Emil", "Yusuf", "Jamal", "Rafael", "Sandro", "Theo", "Ivan", "Milan", "Oskar", "Liam",
    "Bruno", "Enzo", "Tim", "Declan", "Kai", "Mehdi",
];
const LAST: &[&str] = &[
    "Müller", "Rossi", "García", "Smith", "Silva", "Novak", "Fischer", "Bianchi", "López", "Jones", "Costa",
    "Weber", "Moreno", "Taylor", "Ferrari", "Schmidt", "Ruiz", "Brown", "Conte", "Hoffmann", "Santos", "Wagner",
    "Esposito", "Martín", "Walker", "Becker", "Romano", "Navarro", "Clarke", "Keller",
];

/// Marktwert (Euro) aus Stärke und Alter.
pub fn market_value(overall: u8, age: u8) -> u64 {
    let base = 50_000.0 * 1.17f64.powi(overall as i32 - 40);
    let age_factor = match age {
        0..=21 => 1.3,
        22..=25 => 1.1,
        26..=28 => 1.0,
        29..=31 => 0.75,
        _ => 0.45,
    };
    ((base * age_factor / 10_000.0).round() as u64) * 10_000
}

fn default_budget(strength: u8) -> u64 {
    (1_000_000.0 * 1.12f64.powi(strength as i32 - 40)) as u64
}

fn derive_short(name: &str) -> String {
    name.chars().filter(|c| c.is_alphabetic()).take(3).collect::<String>().to_uppercase()
}

fn generate_squad(def: &ClubDef, tpl: SquadTemplate, ids: &mut Ids, rng: &mut Rng) -> Vec<Player> {
    let mut players = Vec::new();
    let groups = [(Position::GK, tpl.gk), (Position::DF, tpl.df), (Position::MF, tpl.mf), (Position::FW, tpl.fw)];
    for (pos, count) in groups {
        let mut overalls: Vec<i32> =
            (0..count).map(|_| (def.strength as i32 + rng.range(-9, 5)).clamp(30, 95)).collect();
        overalls.sort_unstable_by(|a, b| b.cmp(a));
        for overall in overalls {
            let age = rng.range(18, 36) as u8;
            let name = format!(
                "{} {}",
                FIRST[rng.range(0, FIRST.len() as i32 - 1) as usize],
                LAST[rng.range(0, LAST.len() as i32 - 1) as usize]
            );
            ids.player += 1;
            players.push(Player {
                id: ids.player,
                name,
                position: pos,
                age,
                overall: overall as u8,
                market_value: market_value(overall as u8, age),
            });
        }
    }
    players
}

fn build_league(def: &LeagueDef, ids: &mut Ids, rng: &mut Rng) -> Result<League, String> {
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
                    Player {
                        id: ids.player,
                        name: p.name.clone(),
                        position: p.position,
                        age: p.age,
                        overall: p.overall,
                        market_value: p.market_value.unwrap_or_else(|| market_value(p.overall, p.age)),
                    }
                })
                .collect(),
            None => generate_squad(c, def.squad_template, ids, rng),
        };
        clubs.push(Club {
            id: ids.club,
            name: c.name.clone(),
            short: c.short.clone().unwrap_or_else(|| derive_short(&c.name)),
            league_id: def.id.clone(),
            strength: c.strength,
            budget: c.budget_m.map(|m| (m * 1e6) as u64).unwrap_or_else(|| default_budget(c.strength)),
            players,
        });
    }

    let mut order: Vec<ClubId> = clubs.iter().map(|c| c.id).collect();
    rng.shuffle(&mut order);
    let rounds = schedule::round_robin(&order);
    let mut fixtures = Vec::new();
    for (i, pairs) in rounds.iter().enumerate() {
        for (home, away) in pairs {
            ids.matches += 1;
            fixtures.push(Match {
                id: ids.matches,
                league_id: def.id.clone(),
                matchday: i as u16 + 1,
                home: *home,
                away: *away,
                status: MatchStatus::Scheduled,
                home_goals: 0,
                away_goals: 0,
                events: Vec::new(),
                manual: false,
            });
        }
    }
    Ok(League {
        id: def.id.clone(),
        name: def.name.clone(),
        country: def.country.clone(),
        tier: def.tier,
        season: def.season.clone(),
        clubs,
        fixtures,
        matchday_count: rounds.len() as u16,
    })
}

/// Baut alle Ligen aus JSON-Strings.
pub fn build_leagues<S: AsRef<str>>(sources: &[S], rng: &mut Rng) -> Result<Vec<League>, String> {
    let mut ids = Ids::default();
    let mut leagues: Vec<League> = Vec::new();
    for src in sources {
        let def: LeagueDef = serde_json::from_str(src.as_ref()).map_err(|e| format!("Liga-JSON ungültig: {e}"))?;
        if leagues.iter().any(|l| l.id == def.id) {
            return Err(format!("Doppelte Liga-ID '{}'", def.id));
        }
        leagues.push(build_league(&def, &mut ids, rng)?);
    }
    Ok(leagues)
}

pub fn embedded_sources() -> Vec<&'static str> {
    EMBEDDED_LEAGUES.iter().map(|(_, s)| *s).collect()
}
