//! Eigenständige Turnier-Engine für historische Welt- und Europameisterschaften (ab 1998)
//! auf Basis echter OpenFootball-Originaldaten.
//!
//! Strikt isoliert vom Liga-`GameState`: eigener Zustand, eigene Serialisierung, eigene Persistenz.
use crate::model::{
    Club, ClubId, ClubSeasonFinance, Event, EventKind, Formation, MatchLineup,
    OutfieldMainAttributes, Player, PlayerAttributes, PlayerId, PlayerStats, Position,
    PositionGroup,
};
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

pub const TOURNAMENT_HOME_CLUB_ID: ClubId = 1;
pub const TOURNAMENT_AWAY_CLUB_ID: ClubId = 2;
pub const TOURNAMENT_HOME_PLAYER_BASE: PlayerId = 100_000;
pub const TOURNAMENT_AWAY_PLAYER_BASE: PlayerId = 200_000;

fn is_false(v: &bool) -> bool {
    !*v
}

const HISTORICAL_JSON: &str = include_str!("../data/tournaments/historical.json");
const SQUADS_JSON: &str = include_str!("../data/tournaments/squads.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TournamentKind {
    WorldCup,
    Euro,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TournamentFormat {
    Euro16,
    Euro24,
    Wc32,
    Wc48,
}

impl TournamentFormat {
    pub fn label(self) -> &'static str {
        match self {
            Self::Euro16 => "16 Teams · 4 Gruppen",
            Self::Euro24 => "24 Teams · 6 Gruppen",
            Self::Wc32 => "32 Teams · 8 Gruppen",
            Self::Wc48 => "48 Teams · 12 Gruppen",
        }
    }

    pub fn has_third_place_match(self) -> bool {
        matches!(self, Self::Wc32 | Self::Wc48)
    }

    pub fn best_thirds_count(self) -> usize {
        match self {
            Self::Euro16 | Self::Wc32 => 0,
            Self::Euro24 => 4,
            Self::Wc48 => 8,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StageKind {
    Group,
    RoundOf32,
    RoundOf16,
    QuarterFinal,
    SemiFinal,
    ThirdPlace,
    Final,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionType {
    Regular,
    ExtraTime,
    Penalties,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoricalDataset {
    pub source: String,
    pub tournaments: Vec<TournamentDefinition>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentDefinition {
    pub id: String,
    pub kind: TournamentKind,
    pub year: u16,
    pub name: String,
    pub host: String,
    pub format: TournamentFormat,
    pub groups: Vec<GroupDefinition>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupDefinition {
    pub name: String,
    pub teams: Vec<TeamDefinition>,
    pub fixtures: Vec<FixtureDefinition>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamDefinition {
    pub code: String,
    pub name: String,
    pub strength: u8,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixtureDefinition {
    pub matchday: u8,
    pub home: String,
    pub away: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentCatalogEntry {
    pub id: String,
    pub kind: TournamentKind,
    pub year: u16,
    pub name: String,
    pub host: String,
    pub format: TournamentFormat,
    pub format_label: String,
    pub team_count: usize,
    pub group_count: usize,
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentTeam {
    pub code: String,
    pub name: String,
    pub strength: u8,
    pub group: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentMatchStats {
    pub home_chances: u8,
    pub away_chances: u8,
    pub home_duels_pct: u8,
    pub away_duels_pct: u8,
    pub home_yellow: u8,
    pub away_yellow: u8,
    pub home_red: u8,
    pub away_red: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TournamentMatchEventKind {
    Goal,
    YellowCard,
    RedCard,
    Substitution,
    Injury,
    PenaltyMissed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentMatchEvent {
    pub minute: u8,
    pub team_code: String,
    pub kind: TournamentMatchEventKind,
    pub player_name: String,
    pub player_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assist_name: Option<String>,
    #[serde(default)]
    pub penalty: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub own_goal: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_in_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_in_key: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentPlayer {
    pub player_key: String,
    pub name: String,
    pub first_name: String,
    pub last_name: String,
    pub position: Position,
    pub shirt_number: u8,
    pub age: u8,
    pub club: String,
    pub overall: u8,
    pub attributes: PlayerAttributes,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_key: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TournamentTeamSquad {
    pub tournament_id: String,
    pub tournament_name: String,
    pub year: u16,
    pub team_code: String,
    pub team_name: String,
    pub average_overall: f64,
    pub players: Vec<TournamentPlayer>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentScorerRow {
    pub player_key: String,
    pub player_name: String,
    pub team_code: String,
    pub team_name: String,
    pub position: Position,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_key: Option<String>,
    pub goals: u16,
    pub assists: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentMatch {
    pub id: u32,
    pub stage: StageKind,
    pub round_order: u8,
    pub round_label: String,
    pub group: Option<String>,
    pub bracket_slot: Option<String>,
    pub knockout: bool,
    pub home_code: String,
    pub home_name: String,
    pub away_code: String,
    pub away_name: String,
    pub played: bool,
    pub home_goals: Option<u8>,
    pub away_goals: Option<u8>,
    pub decision: Option<DecisionType>,
    pub penalty_home: Option<u8>,
    pub penalty_away: Option<u8>,
    pub winner_code: Option<String>,
    pub stats: Option<TournamentMatchStats>,
    #[serde(default)]
    pub events: Vec<TournamentMatchEvent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_lineup: Option<MatchLineup>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_lineup: Option<MatchLineup>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupTableRow {
    pub rank: u8,
    pub code: String,
    pub name: String,
    pub strength: u8,
    pub group: String,
    pub played: u8,
    pub won: u8,
    pub drawn: u8,
    pub lost: u8,
    pub goals_for: u16,
    pub goals_against: u16,
    pub goal_diff: i16,
    pub points: u16,
    pub qualified: bool,
    pub qualification_note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupTableView {
    pub group: String,
    pub rows: Vec<GroupTableRow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundSummary {
    pub round_order: u8,
    pub label: String,
    pub stage: StageKind,
    pub total_matches: usize,
    pub played_matches: usize,
    pub complete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentTeamRef {
    pub code: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentState {
    pub id: String,
    pub kind: TournamentKind,
    pub year: u16,
    pub name: String,
    pub host: String,
    pub format: TournamentFormat,
    pub source: String,
    pub seed: u64,
    pub rng_step: u64,
    pub teams: Vec<TournamentTeam>,
    pub group_names: Vec<String>,
    pub matches: Vec<TournamentMatch>,
    pub current_round: u8,
    pub finished: bool,
    pub champion: Option<String>,
    pub runner_up: Option<String>,
    pub third_place: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TournamentView {
    pub id: String,
    pub kind: TournamentKind,
    pub year: u16,
    pub name: String,
    pub host: String,
    pub format: TournamentFormat,
    pub format_label: String,
    pub source: String,
    pub current_round: u8,
    pub current_round_label: String,
    pub group_stage_complete: bool,
    pub finished: bool,
    pub champion: Option<TournamentTeamRef>,
    pub runner_up: Option<TournamentTeamRef>,
    pub third_place: Option<TournamentTeamRef>,
    pub groups: Vec<GroupTableView>,
    pub best_thirds: Vec<GroupTableRow>,
    pub rounds: Vec<RoundSummary>,
    pub matches: Vec<TournamentMatch>,
    #[serde(default)]
    pub top_scorers: Vec<TournamentScorerRow>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TournamentSaveEnvelope {
    schema_version: u32,
    state: TournamentState,
}

const TOURNAMENT_SAVE_VERSION: u32 = 1;

#[derive(Deserialize)]
struct CompactSquadsFile {
    players: Vec<[String; 4]>,
    clubs: Vec<String>,
    attrs: Vec<Vec<u8>>,
    squads: BTreeMap<String, BTreeMap<String, Vec<[i32; 7]>>>,
}

static DATASET: OnceLock<HistoricalDataset> = OnceLock::new();
static COMPACT_SQUADS: OnceLock<CompactSquadsFile> = OnceLock::new();

pub fn dataset() -> &'static HistoricalDataset {
    DATASET.get_or_init(|| {
        serde_json::from_str(HISTORICAL_JSON)
            .expect("Eingebettete OpenFootball-Turnierdaten (historical.json) ungültig")
    })
}

fn compact_squads() -> &'static CompactSquadsFile {
    COMPACT_SQUADS.get_or_init(|| {
        serde_json::from_str(SQUADS_JSON)
            .expect("Eingebettete Nationalteam-Kader (squads.json) ungültig")
    })
}

fn stable_player_seed(tournament_id: &str, team_code: &str, name: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in tournament_id
        .as_bytes()
        .iter()
        .chain(b":")
        .chain(team_code.as_bytes())
        .chain(b":")
        .chain(name.as_bytes())
    {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    if h == 0 {
        1
    } else {
        h
    }
}

fn decode_compact_attrs(
    pos: Position,
    overall: u8,
    seed: u64,
    raw: Option<&[u8]>,
) -> PlayerAttributes {
    if let Some(a) = raw {
        match (pos.line(), a.len()) {
            (PositionGroup::Torwart, 5) => {
                return PlayerAttributes::Goalkeeper {
                    diving: a[0].clamp(1, 99),
                    handling: a[1].clamp(1, 99),
                    kicking: a[2].clamp(1, 99),
                    positioning: a[3].clamp(1, 99),
                    reflexes: a[4].clamp(1, 99),
                };
            }
            (PositionGroup::Verteidigung, 9) => {
                return PlayerAttributes::Defender {
                    main: OutfieldMainAttributes {
                        pace: a[0].clamp(1, 99),
                        shooting: a[1].clamp(1, 99),
                        passing: a[2].clamp(1, 99),
                        dribbling: a[3].clamp(1, 99),
                        defending: a[4].clamp(1, 99),
                        physicality: a[5].clamp(1, 99),
                    },
                    awareness: a[6].clamp(1, 99),
                    standing_tackle: a[7].clamp(1, 99),
                    sliding_tackle: a[8].clamp(1, 99),
                };
            }
            (PositionGroup::Mittelfeld, 11) => {
                return PlayerAttributes::Midfielder {
                    main: OutfieldMainAttributes {
                        pace: a[0].clamp(1, 99),
                        shooting: a[1].clamp(1, 99),
                        passing: a[2].clamp(1, 99),
                        dribbling: a[3].clamp(1, 99),
                        defending: a[4].clamp(1, 99),
                        physicality: a[5].clamp(1, 99),
                    },
                    skill_dribbling: a[6].clamp(1, 99),
                    curve: a[7].clamp(1, 99),
                    fk_accuracy: a[8].clamp(1, 99),
                    long_passing: a[9].clamp(1, 99),
                    ball_control: a[10].clamp(1, 99),
                };
            }
            (PositionGroup::Sturm, 11) => {
                return PlayerAttributes::Forward {
                    main: OutfieldMainAttributes {
                        pace: a[0].clamp(1, 99),
                        shooting: a[1].clamp(1, 99),
                        passing: a[2].clamp(1, 99),
                        dribbling: a[3].clamp(1, 99),
                        defending: a[4].clamp(1, 99),
                        physicality: a[5].clamp(1, 99),
                    },
                    crossing: a[6].clamp(1, 99),
                    finishing: a[7].clamp(1, 99),
                    heading_accuracy: a[8].clamp(1, 99),
                    short_passing: a[9].clamp(1, 99),
                    volleys: a[10].clamp(1, 99),
                };
            }
            _ => {}
        }
    }
    PlayerAttributes::from_overall(pos, overall, seed)
}

/// Lädt den vollständigen Nationalteam-Kader für ein Turnier anhand Team-Code oder Team-Name.
pub fn team_squad(
    tournament_id: &str,
    team_code: Option<&str>,
    team_name: Option<&str>,
) -> Result<TournamentTeamSquad, String> {
    let ds = dataset();
    let t_def = ds
        .tournaments
        .iter()
        .find(|t| t.id == tournament_id)
        .ok_or_else(|| format!("Unbekanntes historisches Turnier: {tournament_id}"))?;

    let matched_team = t_def
        .groups
        .iter()
        .flat_map(|g| g.teams.iter())
        .find(|tm| {
            if let Some(c) = team_code {
                if tm.code.eq_ignore_ascii_case(c.trim()) {
                    return true;
                }
            }
            if let Some(n) = team_name {
                if tm.name.eq_ignore_ascii_case(n.trim()) {
                    return true;
                }
            }
            false
        })
        .ok_or_else(|| {
            format!(
                "Team {:?} / {:?} in Turnier '{}' nicht gefunden.",
                team_code, team_name, tournament_id
            )
        })?;

    let sq_data = compact_squads();
    let entries = sq_data
        .squads
        .get(&t_def.id)
        .and_then(|m| m.get(&matched_team.code))
        .ok_or_else(|| {
            format!(
                "Kein Kader für {} ({}) in Turnier '{}' hinterlegt.",
                matched_team.name, matched_team.code, tournament_id
            )
        })?;

    let mut players = Vec::with_capacity(entries.len());
    for row in entries {
        let p_idx = row[0] as usize;
        let pos_idx = (row[1] as usize).min(Position::ALL.len() - 1);
        let shirt_number = row[2].clamp(1, 99) as u8;
        let age = row[3].clamp(15, 48) as u8;
        let club_idx = row[4] as usize;
        let overall = row[5].clamp(45, 99) as u8;
        let attrs_idx = row[6];

        let p_rec = sq_data
            .players
            .get(p_idx)
            .ok_or_else(|| format!("Ungültiger Spieler-Index {p_idx}"))?;
        let club = sq_data.clubs.get(club_idx).cloned().unwrap_or_default();
        let pos = Position::ALL[pos_idx];
        let seed = stable_player_seed(&t_def.id, &matched_team.code, &p_rec[0]);
        let raw_attrs = if attrs_idx >= 0 {
            sq_data.attrs.get(attrs_idx as usize).map(|v| v.as_slice())
        } else {
            None
        };
        let attributes = decode_compact_attrs(pos, overall, seed, raw_attrs);
        let image_key = if p_rec[3].is_empty() {
            None
        } else {
            Some(p_rec[3].clone())
        };

        players.push(TournamentPlayer {
            player_key: format!("p{p_idx}"),
            name: p_rec[0].clone(),
            first_name: p_rec[1].clone(),
            last_name: p_rec[2].clone(),
            position: pos,
            shirt_number,
            age,
            club,
            overall,
            attributes,
            image_key,
        });
    }

    let avg = if players.is_empty() {
        matched_team.strength as f64
    } else {
        let sum: f64 = players.iter().map(|p| p.overall as f64).sum();
        ((sum / players.len() as f64) * 10.0).round() / 10.0
    };

    Ok(TournamentTeamSquad {
        tournament_id: t_def.id.clone(),
        tournament_name: t_def.name.clone(),
        year: t_def.year,
        team_code: matched_team.code.clone(),
        team_name: matched_team.name.clone(),
        average_overall: avg,
        players,
    })
}

/// Wählt eine realistische 11er-Startelf (1 TW + 4 ABW + 3-4 MF + 2-3 ST) aus dem Kader.
pub fn select_starting_eleven<'a>(players: &'a [TournamentPlayer]) -> Vec<&'a TournamentPlayer> {
    fn take<'a>(
        xi: &mut Vec<&'a TournamentPlayer>,
        used: &mut HashSet<&'a str>,
        list: &[&'a TournamentPlayer],
        n: usize,
    ) {
        let mut count = 0;
        for &p in list {
            if count >= n || xi.len() >= 11 {
                break;
            }
            if used.insert(p.player_key.as_str()) {
                xi.push(p);
                count += 1;
            }
        }
    }

    let by_ovr = |group: PositionGroup| -> Vec<&'a TournamentPlayer> {
        let mut v: Vec<&'a TournamentPlayer> = players
            .iter()
            .filter(|p| p.position.line() == group)
            .collect();
        v.sort_by(|a, b| {
            b.overall
                .cmp(&a.overall)
                .then_with(|| a.shirt_number.cmp(&b.shirt_number))
        });
        v
    };
    let gks = by_ovr(PositionGroup::Torwart);
    let defs = by_ovr(PositionGroup::Verteidigung);
    let mids = by_ovr(PositionGroup::Mittelfeld);
    let fwds = by_ovr(PositionGroup::Sturm);

    let mut xi: Vec<&'a TournamentPlayer> = Vec::with_capacity(11);
    let mut used: HashSet<&'a str> = HashSet::new();

    take(&mut xi, &mut used, &gks, 1);
    take(&mut xi, &mut used, &defs, 4);
    take(&mut xi, &mut used, &mids, 4);
    take(&mut xi, &mut used, &fwds, 2);

    // Restliche Plätze (falls eine Gruppe dünn besetzt war) mit stärksten verbleibenden Feldspielern füllen
    if xi.len() < 11 {
        let mut rest: Vec<&'a TournamentPlayer> = players
            .iter()
            .filter(|p| !p.position.is_gk() && !used.contains(p.player_key.as_str()))
            .collect();
        rest.sort_by(|a, b| b.overall.cmp(&a.overall));
        let need = 11 - xi.len();
        take(&mut xi, &mut used, &rest, need);
    }
    xi
}

fn effective_team_strength(tournament_id: &str, team_code: &str, fallback_strength: u8) -> u8 {
    let Ok(sq) = team_squad(tournament_id, Some(team_code), None) else {
        return fallback_strength;
    };
    let xi = select_starting_eleven(&sq.players);
    if xi.is_empty() {
        return fallback_strength;
    }
    let xi_avg: f64 = xi.iter().map(|p| p.overall as f64).sum::<f64>() / xi.len() as f64;
    ((xi_avg * 0.65 + fallback_strength as f64 * 0.35).round() as i32).clamp(45, 99) as u8
}

fn scorer_weight(p: &TournamentPlayer) -> f64 {
    let pos_w = match p.position {
        Position::ST => 5.4,
        Position::LF | Position::RF => 4.2,
        Position::OM => 3.1,
        Position::LM | Position::RM => 2.2,
        Position::DM => 1.1,
        Position::IV => 0.75,
        Position::LV | Position::RV => 0.65,
        Position::TW => 0.02,
    };
    let ovr_bonus = ((p.overall as f64 - 60.0) / 18.0).clamp(0.4, 2.2);
    pos_w * ovr_bonus
}

fn assist_weight(p: &TournamentPlayer) -> f64 {
    let pos_w = match p.position {
        Position::OM => 4.5,
        Position::LM | Position::RM | Position::LF | Position::RF => 3.8,
        Position::DM => 2.6,
        Position::LV | Position::RV => 2.2,
        Position::ST => 2.0,
        Position::IV => 0.6,
        Position::TW => 0.08,
    };
    let ovr_bonus = ((p.overall as f64 - 60.0) / 20.0).clamp(0.4, 2.0);
    pos_w * ovr_bonus
}

fn pick_weighted<'a>(
    rng: &mut Rng,
    pool: &[&'a TournamentPlayer],
    weight_fn: impl Fn(&TournamentPlayer) -> f64,
    exclude_key: Option<&str>,
) -> Option<&'a TournamentPlayer> {
    let mut total = 0.0;
    let mut items = Vec::with_capacity(pool.len());
    for &p in pool {
        if exclude_key == Some(p.player_key.as_str()) {
            continue;
        }
        let w = weight_fn(p).max(0.01);
        total += w;
        items.push((p, total));
    }
    if items.is_empty() {
        return None;
    }
    let roll = rng.f64() * total;
    for (p, cum) in &items {
        if roll <= *cum {
            return Some(*p);
        }
    }
    items.last().map(|(p, _)| *p)
}

fn generate_team_match_events(
    rng: &mut Rng,
    tournament_id: &str,
    team_code: &str,
    reg_goals: u8,
    et_goals: u8,
    yellow_cards: u8,
    red_cards: u8,
    events: &mut Vec<TournamentMatchEvent>,
) {
    let Ok(sq) = team_squad(tournament_id, Some(team_code), None) else {
        return;
    };
    let xi = select_starting_eleven(&sq.players);
    if xi.is_empty() {
        return;
    }
    // Pool für Ereignisse: Startelf + Top-3 Einwechselspieler
    let xi_keys: HashSet<&str> = xi.iter().map(|p| p.player_key.as_str()).collect();
    let mut bench: Vec<&TournamentPlayer> = sq
        .players
        .iter()
        .filter(|p| !p.position.is_gk() && !xi_keys.contains(p.player_key.as_str()))
        .collect();
    bench.sort_by(|a, b| b.overall.cmp(&a.overall));
    let mut active_pool: Vec<&TournamentPlayer> = xi.clone();
    active_pool.extend(bench.into_iter().take(3));

    for i in 0..(reg_goals as usize + et_goals as usize) {
        let is_et = i >= reg_goals as usize;
        let minute = if is_et {
            rng.range(91, 120) as u8
        } else {
            rng.range(2, 90) as u8
        };
        if let Some(scorer) = pick_weighted(rng, &active_pool, scorer_weight, None) {
            let penalty = rng.chance(0.11);
            let assist_name = if !penalty && rng.chance(0.72) {
                pick_weighted(rng, &active_pool, assist_weight, Some(&scorer.player_key))
                    .map(|a| a.name.clone())
            } else {
                None
            };
            events.push(TournamentMatchEvent {
                minute,
                team_code: team_code.to_string(),
                kind: TournamentMatchEventKind::Goal,
                player_name: scorer.name.clone(),
                player_key: scorer.player_key.clone(),
                image_key: scorer.image_key.clone(),
                assist_name,
                penalty,
                own_goal: false,
                player_in_name: None,
                player_in_key: None,
            });
        }
    }

    let outfield_xi: Vec<&TournamentPlayer> =
        xi.iter().copied().filter(|p| !p.position.is_gk()).collect();
    let card_pool = if outfield_xi.is_empty() {
        &xi
    } else {
        &outfield_xi
    };

    for _ in 0..yellow_cards {
        let minute = rng.range(8, 89) as u8;
        let idx = rng.range(0, (card_pool.len() - 1) as i32) as usize;
        let p = card_pool[idx];
        events.push(TournamentMatchEvent {
            minute,
            team_code: team_code.to_string(),
            kind: TournamentMatchEventKind::YellowCard,
            player_name: p.name.clone(),
            player_key: p.player_key.clone(),
            image_key: p.image_key.clone(),
            assist_name: None,
            penalty: false,
            own_goal: false,
            player_in_name: None,
            player_in_key: None,
        });
    }

    for _ in 0..red_cards {
        let minute = rng.range(25, 89) as u8;
        let idx = rng.range(0, (card_pool.len() - 1) as i32) as usize;
        let p = card_pool[idx];
        events.push(TournamentMatchEvent {
            minute,
            team_code: team_code.to_string(),
            kind: TournamentMatchEventKind::RedCard,
            player_name: p.name.clone(),
            player_key: p.player_key.clone(),
            image_key: p.image_key.clone(),
            assist_name: None,
            penalty: false,
            own_goal: false,
            player_in_name: None,
            player_in_key: None,
        });
    }
}

pub fn catalog() -> Vec<TournamentCatalogEntry> {
    let ds = dataset();
    let mut list: Vec<TournamentCatalogEntry> = ds
        .tournaments
        .iter()
        .map(|t| TournamentCatalogEntry {
            id: t.id.clone(),
            kind: t.kind,
            year: t.year,
            name: t.name.clone(),
            host: t.host.clone(),
            format: t.format,
            format_label: t.format.label().to_string(),
            team_count: t.groups.iter().map(|g| g.teams.len()).sum(),
            group_count: t.groups.len(),
            source: ds.source.clone(),
        })
        .collect();
    list.sort_by(|a, b| b.year.cmp(&a.year).then_with(|| a.name.cmp(&b.name)));
    list
}

/// Konvertiert einen Turnier-Nationalkader in eine deterministische `Club`-Sicht für Aufstellungs-
/// und Live-Ticker-Masken (`player_id = player_base + index_im_kader`).
pub fn squad_to_club(
    sq: &TournamentTeamSquad,
    club_id: ClubId,
    player_base: PlayerId,
    fallback_strength: u8,
) -> Club {
    let players = sq
        .players
        .iter()
        .enumerate()
        .map(|(idx, tp)| Player {
            id: player_base + idx as u32,
            name: tp.name.clone(),
            first_name: tp.first_name.clone(),
            last_name: tp.last_name.clone(),
            position: tp.position,
            age: tp.age,
            birth_date: None,
            api_id: tp.image_key.clone(),
            overall: tp.overall,
            market_value: 0,
            contract_until: sq.year as u16,
            attributes: tp.attributes,
            stats: PlayerStats::default(),
            suspension: None,
            injury: None,
            league_yellow_cards: 0,
            last_development: None,
        })
        .collect();
    Club {
        id: club_id,
        name: sq.team_name.clone(),
        short: sq.team_code.clone(),
        league_id: sq.tournament_id.clone(),
        strength: fallback_strength,
        budget: 0,
        players,
        season_finance: ClubSeasonFinance::default(),
    }
}

impl TournamentState {
    pub fn match_clubs(&self, match_id: u32) -> Result<(&TournamentMatch, Club, Club), String> {
        let m = self
            .matches
            .iter()
            .find(|m| m.id == match_id)
            .ok_or_else(|| format!("Spiel #{match_id} nicht gefunden."))?;
        let home_sq = team_squad(&self.id, Some(&m.home_code), None)?;
        let away_sq = team_squad(&self.id, Some(&m.away_code), None)?;
        let home_str = self
            .team_by_code(&m.home_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let away_str = self
            .team_by_code(&m.away_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let home_club = squad_to_club(
            &home_sq,
            TOURNAMENT_HOME_CLUB_ID,
            TOURNAMENT_HOME_PLAYER_BASE,
            home_str,
        );
        let away_club = squad_to_club(
            &away_sq,
            TOURNAMENT_AWAY_CLUB_ID,
            TOURNAMENT_AWAY_PLAYER_BASE,
            away_str,
        );
        Ok((m, home_club, away_club))
    }

    pub fn set_match_lineup(
        &mut self,
        match_id: u32,
        is_home: bool,
        formation: Formation,
        starter_ids: Vec<PlayerId>,
    ) -> Result<(), String> {
        let idx = self
            .matches
            .iter()
            .position(|m| m.id == match_id)
            .ok_or_else(|| format!("Spiel #{match_id} nicht gefunden."))?;
        if self.matches[idx].played {
            return Err(
                "Aufstellung kann für ein bereits gespieltes Spiel nicht mehr geändert werden."
                    .into(),
            );
        }
        let (_, home_club, away_club) = self.match_clubs(match_id)?;
        let club = if is_home { &home_club } else { &away_club };
        if starter_ids.len() != 11 {
            return Err(format!(
                "Eine Startelf muss genau 11 Spieler enthalten (erhalten: {}).",
                starter_ids.len()
            ));
        }
        let mut seen = HashSet::with_capacity(11);
        for &pid in &starter_ids {
            if !seen.insert(pid) {
                return Err("Ein Spieler darf nicht doppelt in der Startelf stehen.".into());
            }
            if !club.players.iter().any(|p| p.id == pid) {
                return Err(format!("Spieler #{pid} gehört nicht zu {}.", club.name));
            }
        }
        let lineup = MatchLineup {
            formation,
            starter_ids,
        };
        if is_home {
            self.matches[idx].home_lineup = Some(lineup);
        } else {
            self.matches[idx].away_lineup = Some(lineup);
        }
        Ok(())
    }

    pub fn clear_match_lineup(&mut self, match_id: u32, is_home: bool) -> Result<(), String> {
        let idx = self
            .matches
            .iter()
            .position(|m| m.id == match_id)
            .ok_or_else(|| format!("Spiel #{match_id} nicht gefunden."))?;
        if self.matches[idx].played {
            return Err(
                "Aufstellung kann für ein bereits gespieltes Spiel nicht mehr zurückgesetzt werden."
                    .into(),
            );
        }
        if is_home {
            self.matches[idx].home_lineup = None;
        } else {
            self.matches[idx].away_lineup = None;
        }
        Ok(())
    }

    /// Übernimmt ein vollständig selbst simuliertes Spiel inkl. Live-Ticker-Ereignissen
    /// (Tore, Vorlagen, Karten, Wechsel, Verletzungen, K.o.-Verlängerung/Elfmeterschießen)
    /// konsistent in das historische Turnier.
    pub fn submit_manual_match(
        &mut self,
        match_id: u32,
        events: Vec<Event>,
        winner_id: Option<ClubId>,
    ) -> Result<(u8, u8), String> {
        let idx = self
            .matches
            .iter()
            .position(|m| m.id == match_id)
            .ok_or_else(|| format!("Spiel #{match_id} nicht gefunden."))?;

        let m_round = self.matches[idx].round_order;
        let m_knockout = self.matches[idx].knockout;
        let home_code = self.matches[idx].home_code.clone();
        let away_code = self.matches[idx].away_code.clone();

        if !m_knockout && self.has_knockout_matches() {
            return Err(
                "Die Gruppenphase ist bereits abgeschlossen und die K.o.-Runde läuft.".into(),
            );
        }
        if m_knockout && m_round < self.current_round {
            return Err(
                "Abgeschlossene K.o.-Runden können nach dem Weiterkommen nicht mehr geändert werden."
                    .into(),
            );
        }

        let home_sq = team_squad(&self.id, Some(&home_code), None)?;
        let away_sq = team_squad(&self.id, Some(&away_code), None)?;

        let resolve_player =
            |club_id: ClubId, pid: PlayerId| -> Result<(&str, &TournamentPlayer), String> {
                if club_id == TOURNAMENT_HOME_CLUB_ID {
                    let offset = pid
                        .checked_sub(TOURNAMENT_HOME_PLAYER_BASE)
                        .ok_or_else(|| format!("Ungültige Heim-Spieler-ID #{pid}"))?
                        as usize;
                    let p = home_sq
                        .players
                        .get(offset)
                        .ok_or_else(|| format!("Heim-Spieler #{pid} nicht im Kader gefunden"))?;
                    Ok((home_code.as_str(), p))
                } else if club_id == TOURNAMENT_AWAY_CLUB_ID {
                    let offset = pid
                        .checked_sub(TOURNAMENT_AWAY_PLAYER_BASE)
                        .ok_or_else(|| format!("Ungültige Gast-Spieler-ID #{pid}"))?
                        as usize;
                    let p = away_sq
                        .players
                        .get(offset)
                        .ok_or_else(|| format!("Gast-Spieler #{pid} nicht im Kader gefunden"))?;
                    Ok((away_code.as_str(), p))
                } else {
                    Err(format!("Ungültige Team-ID #{club_id}"))
                }
            };

        let mut home_goals: u8 = 0;
        let mut away_goals: u8 = 0;
        let mut has_extra_time_goal = false;
        let mut home_yellow: u8 = 0;
        let mut away_yellow: u8 = 0;
        let mut yellows_by_player: HashMap<(ClubId, PlayerId), u8> = HashMap::new();
        let mut direct_reds_by_player: HashMap<(ClubId, PlayerId), u8> = HashMap::new();
        let mut t_events: Vec<TournamentMatchEvent> = Vec::with_capacity(events.len());

        for ev in &events {
            let minute = ev.minute.min(130);
            match &ev.kind {
                EventKind::Goal {
                    scorer,
                    assist,
                    penalty,
                    own_goal,
                } => {
                    let (team_code, p) = resolve_player(ev.club_id, *scorer)?;
                    let assist_name = if !*own_goal {
                        if let Some(aid) = assist {
                            let (_, ap) = resolve_player(ev.club_id, *aid)?;
                            Some(ap.name.clone())
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    let for_home = (ev.club_id == TOURNAMENT_HOME_CLUB_ID) != *own_goal;
                    if for_home {
                        home_goals = home_goals.saturating_add(1);
                    } else {
                        away_goals = away_goals.saturating_add(1);
                    }
                    if minute > 90 {
                        has_extra_time_goal = true;
                    }
                    t_events.push(TournamentMatchEvent {
                        minute,
                        team_code: team_code.to_string(),
                        kind: TournamentMatchEventKind::Goal,
                        player_name: p.name.clone(),
                        player_key: p.player_key.clone(),
                        image_key: p.image_key.clone(),
                        assist_name,
                        penalty: *penalty,
                        own_goal: *own_goal,
                        player_in_name: None,
                        player_in_key: None,
                    });
                }
                EventKind::YellowCard { player } => {
                    let (team_code, p) = resolve_player(ev.club_id, *player)?;
                    if ev.club_id == TOURNAMENT_HOME_CLUB_ID {
                        home_yellow = home_yellow.saturating_add(1);
                    } else {
                        away_yellow = away_yellow.saturating_add(1);
                    }
                    *yellows_by_player.entry((ev.club_id, *player)).or_insert(0) += 1;
                    t_events.push(TournamentMatchEvent {
                        minute,
                        team_code: team_code.to_string(),
                        kind: TournamentMatchEventKind::YellowCard,
                        player_name: p.name.clone(),
                        player_key: p.player_key.clone(),
                        image_key: p.image_key.clone(),
                        assist_name: None,
                        penalty: false,
                        own_goal: false,
                        player_in_name: None,
                        player_in_key: None,
                    });
                }
                EventKind::RedCard { player } => {
                    let (team_code, p) = resolve_player(ev.club_id, *player)?;
                    *direct_reds_by_player
                        .entry((ev.club_id, *player))
                        .or_insert(0) += 1;
                    t_events.push(TournamentMatchEvent {
                        minute,
                        team_code: team_code.to_string(),
                        kind: TournamentMatchEventKind::RedCard,
                        player_name: p.name.clone(),
                        player_key: p.player_key.clone(),
                        image_key: p.image_key.clone(),
                        assist_name: None,
                        penalty: false,
                        own_goal: false,
                        player_in_name: None,
                        player_in_key: None,
                    });
                }
                EventKind::Substitution {
                    player_out,
                    player_in,
                } => {
                    let (team_code, p_out) = resolve_player(ev.club_id, *player_out)?;
                    let (_, p_in) = resolve_player(ev.club_id, *player_in)?;
                    t_events.push(TournamentMatchEvent {
                        minute,
                        team_code: team_code.to_string(),
                        kind: TournamentMatchEventKind::Substitution,
                        player_name: p_out.name.clone(),
                        player_key: p_out.player_key.clone(),
                        image_key: p_out.image_key.clone(),
                        assist_name: None,
                        penalty: false,
                        own_goal: false,
                        player_in_name: Some(p_in.name.clone()),
                        player_in_key: Some(p_in.player_key.clone()),
                    });
                }
                EventKind::Injury { player, .. } => {
                    let (team_code, p) = resolve_player(ev.club_id, *player)?;
                    t_events.push(TournamentMatchEvent {
                        minute,
                        team_code: team_code.to_string(),
                        kind: TournamentMatchEventKind::Injury,
                        player_name: p.name.clone(),
                        player_key: p.player_key.clone(),
                        image_key: p.image_key.clone(),
                        assist_name: None,
                        penalty: false,
                        own_goal: false,
                        player_in_name: None,
                        player_in_key: None,
                    });
                }
                EventKind::PenaltyMissed { player } => {
                    let (team_code, p) = resolve_player(ev.club_id, *player)?;
                    t_events.push(TournamentMatchEvent {
                        minute,
                        team_code: team_code.to_string(),
                        kind: TournamentMatchEventKind::PenaltyMissed,
                        player_name: p.name.clone(),
                        player_key: p.player_key.clone(),
                        image_key: p.image_key.clone(),
                        assist_name: None,
                        penalty: true,
                        own_goal: false,
                        player_in_name: None,
                        player_in_key: None,
                    });
                }
            }
        }

        if home_goals > 20 || away_goals > 20 {
            return Err("Unrealistische Torzahl (maximal 20 Tore pro Team).".into());
        }

        let mut home_red: u8 = 0;
        let mut away_red: u8 = 0;
        let mut carded: HashSet<(ClubId, PlayerId)> = HashSet::new();
        carded.extend(yellows_by_player.keys().copied());
        carded.extend(direct_reds_by_player.keys().copied());
        for (cid, pid) in carded {
            let r = direct_reds_by_player.get(&(cid, pid)).copied().unwrap_or(0);
            let y = yellows_by_player.get(&(cid, pid)).copied().unwrap_or(0);
            let add_red = if r > 0 {
                r
            } else if y >= 2 {
                1
            } else {
                0
            };
            if cid == TOURNAMENT_HOME_CLUB_ID {
                home_red = home_red.saturating_add(add_red);
            } else {
                away_red = away_red.saturating_add(add_red);
            }
        }

        let home_str_base = self
            .team_by_code(&home_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let away_str_base = self
            .team_by_code(&away_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let home_str = effective_team_strength(&self.id, &home_code, home_str_base);
        let away_str = effective_team_strength(&self.id, &away_code, away_str_base);

        let (decision, pen_home, pen_away, winner_code) = if m_knockout {
            if home_goals > away_goals {
                let dec = if has_extra_time_goal {
                    DecisionType::ExtraTime
                } else {
                    DecisionType::Regular
                };
                (Some(dec), None, None, Some(home_code.clone()))
            } else if away_goals > home_goals {
                let dec = if has_extra_time_goal {
                    DecisionType::ExtraTime
                } else {
                    DecisionType::Regular
                };
                (Some(dec), None, None, Some(away_code.clone()))
            } else {
                let mut pen_rng = self.next_rng(match_id as u64 ^ 0x50454E);
                let home_wins = match winner_id {
                    Some(TOURNAMENT_HOME_CLUB_ID) => true,
                    Some(TOURNAMENT_AWAY_CLUB_ID) => false,
                    None => {
                        let p_home =
                            (0.5 + (home_str as f64 - away_str as f64) * 0.004).clamp(0.35, 0.65);
                        pen_rng.f64() < p_home
                    }
                    Some(other) => {
                        return Err(format!("Ungültige Sieger-ID #{other} im Elfmeterschießen."));
                    }
                };
                let (ph, pa) = generate_penalty_score(&mut pen_rng, home_wins);
                let w = if home_wins {
                    home_code.clone()
                } else {
                    away_code.clone()
                };
                (Some(DecisionType::Penalties), Some(ph), Some(pa), Some(w))
            }
        } else {
            let winner = if home_goals > away_goals {
                Some(home_code.clone())
            } else if away_goals > home_goals {
                Some(away_code.clone())
            } else {
                None
            };
            (Some(DecisionType::Regular), None, None, winner)
        };

        let mut stat_rng = self.next_rng(match_id as u64 ^ 0x4D414E55);
        let mut stats = synthesize_stats(&mut stat_rng, home_str, away_str, home_goals, away_goals);
        stats.home_yellow = home_yellow;
        stats.away_yellow = away_yellow;
        stats.home_red = home_red;
        stats.away_red = away_red;

        t_events.sort_by_key(|e| e.minute);

        let m = &mut self.matches[idx];
        m.played = true;
        m.home_goals = Some(home_goals);
        m.away_goals = Some(away_goals);
        m.decision = decision;
        m.penalty_home = pen_home;
        m.penalty_away = pen_away;
        m.winner_code = winner_code;
        m.stats = Some(stats);
        m.events = t_events;

        self.maybe_advance_rounds();
        Ok((home_goals, away_goals))
    }

    pub fn start(tournament_id: &str, seed: u64) -> Result<Self, String> {
        let ds = dataset();
        let def = ds
            .tournaments
            .iter()
            .find(|t| t.id == tournament_id)
            .ok_or_else(|| format!("Unbekanntes historisches Turnier: {tournament_id}"))?;

        let mut teams = Vec::new();
        let mut team_names = HashMap::new();
        let mut group_names = Vec::new();
        for g in &def.groups {
            group_names.push(g.name.clone());
            for t in &g.teams {
                teams.push(TournamentTeam {
                    code: t.code.clone(),
                    name: t.name.clone(),
                    strength: t.strength,
                    group: g.name.clone(),
                });
                team_names.insert(t.code.clone(), t.name.clone());
            }
        }

        let mut matches = Vec::new();
        let mut next_id = 1u32;
        for md in 1..=3u8 {
            for g in &def.groups {
                for f in g.fixtures.iter().filter(|f| f.matchday == md) {
                    let home_name = team_names
                        .get(&f.home)
                        .cloned()
                        .ok_or_else(|| format!("Unbekanntes Team: {}", f.home))?;
                    let away_name = team_names
                        .get(&f.away)
                        .cloned()
                        .ok_or_else(|| format!("Unbekanntes Team: {}", f.away))?;
                    matches.push(TournamentMatch {
                        id: next_id,
                        stage: StageKind::Group,
                        round_order: md,
                        round_label: format!("Gruppenphase – Spieltag {md}"),
                        group: Some(g.name.clone()),
                        bracket_slot: None,
                        knockout: false,
                        home_code: f.home.clone(),
                        home_name,
                        away_code: f.away.clone(),
                        away_name,
                        played: false,
                        home_goals: None,
                        away_goals: None,
                        decision: None,
                        penalty_home: None,
                        penalty_away: None,
                        winner_code: None,
                        stats: None,
                        events: Vec::new(),
                        home_lineup: None,
                        away_lineup: None,
                    });
                    next_id += 1;
                }
            }
        }

        Ok(Self {
            id: def.id.clone(),
            kind: def.kind,
            year: def.year,
            name: def.name.clone(),
            host: def.host.clone(),
            format: def.format,
            source: ds.source.clone(),
            seed: if seed == 0 { 1 } else { seed },
            rng_step: 0,
            teams,
            group_names,
            matches,
            current_round: 1,
            finished: false,
            champion: None,
            runner_up: None,
            third_place: None,
        })
    }

    pub fn to_json(&self) -> Result<String, String> {
        let env = TournamentSaveEnvelope {
            schema_version: TOURNAMENT_SAVE_VERSION,
            state: self.clone(),
        };
        serde_json::to_string(&env)
            .map_err(|e| format!("Turnierstand konnte nicht serialisiert werden: {e}"))
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        let env: TournamentSaveEnvelope = serde_json::from_str(json)
            .map_err(|e| format!("Turnierstand konnte nicht geladen werden: {e}"))?;
        if env.schema_version != TOURNAMENT_SAVE_VERSION {
            return Err(format!(
                "Nicht unterstützte Turnier-Speicherversion: {}",
                env.schema_version
            ));
        }
        Ok(env.state)
    }

    fn team_by_code(&self, code: &str) -> Option<&TournamentTeam> {
        self.teams.iter().find(|t| t.code == code)
    }

    fn team_ref(&self, code: &str) -> TournamentTeamRef {
        let name = self
            .team_by_code(code)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| code.to_string());
        TournamentTeamRef {
            code: code.to_string(),
            name,
        }
    }

    fn next_rng(&mut self, salt: u64) -> Rng {
        self.rng_step = self.rng_step.wrapping_add(1);
        let mixed = self
            .seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(self.rng_step.wrapping_mul(1442695040888963407))
            ^ salt.wrapping_mul(0x9E3779B97F4A7C15);
        Rng::new(if mixed == 0 { 1 } else { mixed })
    }

    pub fn group_stage_complete(&self) -> bool {
        self.matches
            .iter()
            .filter(|m| m.stage == StageKind::Group)
            .all(|m| m.played)
    }

    fn has_knockout_matches(&self) -> bool {
        self.matches.iter().any(|m| m.knockout)
    }

    pub fn compute_group_tables(&self) -> (Vec<GroupTableView>, Vec<GroupTableRow>) {
        let mut stats_map: HashMap<&str, GroupTableRow> = self
            .teams
            .iter()
            .map(|t| {
                (
                    t.code.as_str(),
                    GroupTableRow {
                        rank: 0,
                        code: t.code.clone(),
                        name: t.name.clone(),
                        strength: t.strength,
                        group: t.group.clone(),
                        played: 0,
                        won: 0,
                        drawn: 0,
                        lost: 0,
                        goals_for: 0,
                        goals_against: 0,
                        goal_diff: 0,
                        points: 0,
                        qualified: false,
                        qualification_note: None,
                    },
                )
            })
            .collect();

        for m in self
            .matches
            .iter()
            .filter(|m| m.stage == StageKind::Group && m.played)
        {
            let (Some(hg), Some(ag)) = (m.home_goals, m.away_goals) else {
                continue;
            };
            if let Some(h) = stats_map.get_mut(m.home_code.as_str()) {
                h.played += 1;
                h.goals_for += hg as u16;
                h.goals_against += ag as u16;
                h.goal_diff = h.goals_for as i16 - h.goals_against as i16;
                if hg > ag {
                    h.won += 1;
                    h.points += 3;
                } else if hg == ag {
                    h.drawn += 1;
                    h.points += 1;
                } else {
                    h.lost += 1;
                }
            }
            if let Some(a) = stats_map.get_mut(m.away_code.as_str()) {
                a.played += 1;
                a.goals_for += ag as u16;
                a.goals_against += hg as u16;
                a.goal_diff = a.goals_for as i16 - a.goals_against as i16;
                if ag > hg {
                    a.won += 1;
                    a.points += 3;
                } else if hg == ag {
                    a.drawn += 1;
                    a.points += 1;
                } else {
                    a.lost += 1;
                }
            }
        }

        let cmp_rows = |a: &GroupTableRow, b: &GroupTableRow| {
            b.points
                .cmp(&a.points)
                .then_with(|| b.goal_diff.cmp(&a.goal_diff))
                .then_with(|| b.goals_for.cmp(&a.goals_for))
                .then_with(|| b.strength.cmp(&a.strength))
                .then_with(|| a.code.cmp(&b.code))
        };

        let mut groups = Vec::with_capacity(self.group_names.len());
        let mut thirds = Vec::new();

        for g_name in &self.group_names {
            let mut rows: Vec<GroupTableRow> = self
                .teams
                .iter()
                .filter(|t| &t.group == g_name)
                .filter_map(|t| stats_map.get(t.code.as_str()).cloned())
                .collect();
            rows.sort_by(cmp_rows);
            for (idx, row) in rows.iter_mut().enumerate() {
                row.rank = (idx + 1) as u8;
                if idx < 2 {
                    row.qualified = true;
                    row.qualification_note = Some("Direkt qualifiziert".to_string());
                }
            }
            if let Some(third) = rows.get(2) {
                thirds.push(third.clone());
            }
            groups.push(GroupTableView {
                group: g_name.clone(),
                rows,
            });
        }

        let best_thirds_count = self.format.best_thirds_count();
        let mut best_thirds = Vec::new();
        if best_thirds_count > 0 {
            thirds.sort_by(cmp_rows);
            let mut qualified_third_codes = HashSet::new();
            for (idx, row) in thirds.iter_mut().enumerate() {
                row.rank = (idx + 1) as u8;
                if idx < best_thirds_count {
                    row.qualified = true;
                    row.qualification_note = Some("Bester Gruppendritter".to_string());
                    qualified_third_codes.insert(row.code.clone());
                } else {
                    row.qualified = false;
                    row.qualification_note = None;
                }
            }
            for g in &mut groups {
                if let Some(third) = g.rows.get_mut(2) {
                    if qualified_third_codes.contains(&third.code) {
                        third.qualified = true;
                        third.qualification_note = Some("Bester Gruppendritter".to_string());
                    }
                }
            }
            best_thirds = thirds;
        }

        (groups, best_thirds)
    }

    pub fn set_match_result(
        &mut self,
        match_id: u32,
        home_goals: u8,
        away_goals: u8,
        penalty_winner: Option<&str>,
    ) -> Result<(), String> {
        if home_goals > 20 || away_goals > 20 {
            return Err("Unrealistische Torzahl (maximal 20 Tore pro Team).".into());
        }
        let idx = self
            .matches
            .iter()
            .position(|m| m.id == match_id)
            .ok_or_else(|| format!("Spiel #{match_id} nicht gefunden."))?;

        let m_round = self.matches[idx].round_order;
        let m_knockout = self.matches[idx].knockout;
        let home_code = self.matches[idx].home_code.clone();
        let away_code = self.matches[idx].away_code.clone();

        if !m_knockout && self.has_knockout_matches() {
            return Err(
                "Die Gruppenphase ist bereits abgeschlossen und die K.o.-Runde läuft.".into(),
            );
        }
        if m_knockout && m_round < self.current_round {
            return Err(
                "Abgeschlossene K.o.-Runden können nach dem Weiterkommen nicht mehr geändert werden."
                    .into(),
            );
        }

        let (decision, pen_home, pen_away, winner_code) = if m_knockout {
            if home_goals > away_goals {
                (Some(DecisionType::Regular), None, None, Some(home_code))
            } else if away_goals > home_goals {
                (Some(DecisionType::Regular), None, None, Some(away_code))
            } else {
                let winner = penalty_winner.ok_or_else(|| {
                    "Bei Unentschieden in der K.o.-Runde bitte den Sieger im Elfmeterschießen angeben."
                })?;
                if winner != home_code && winner != away_code {
                    return Err(format!(
                        "Ungültiger Elfmeterschießen-Sieger '{winner}' (erwartet {home_code} oder {away_code})."
                    ));
                }
                let mut rng = self.next_rng(match_id as u64 ^ 0x50454E);
                let (ph, pa) = generate_penalty_score(&mut rng, winner == home_code);
                (
                    Some(DecisionType::Penalties),
                    Some(ph),
                    Some(pa),
                    Some(winner.to_string()),
                )
            }
        } else {
            let winner = if home_goals > away_goals {
                Some(home_code)
            } else if away_goals > home_goals {
                Some(away_code)
            } else {
                None
            };
            (Some(DecisionType::Regular), None, None, winner)
        };

        let home_str_base = self
            .team_by_code(&self.matches[idx].home_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let away_str_base = self
            .team_by_code(&self.matches[idx].away_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let home_code_ev = self.matches[idx].home_code.clone();
        let away_code_ev = self.matches[idx].away_code.clone();
        let home_str = effective_team_strength(&self.id, &home_code_ev, home_str_base);
        let away_str = effective_team_strength(&self.id, &away_code_ev, away_str_base);
        let mut rng = self.next_rng(match_id as u64 ^ 0x53544154);
        let stats = synthesize_stats(&mut rng, home_str, away_str, home_goals, away_goals);

        let mut events = Vec::new();
        generate_team_match_events(
            &mut rng,
            &self.id,
            &home_code_ev,
            home_goals,
            0,
            stats.home_yellow,
            stats.home_red,
            &mut events,
        );
        generate_team_match_events(
            &mut rng,
            &self.id,
            &away_code_ev,
            away_goals,
            0,
            stats.away_yellow,
            stats.away_red,
            &mut events,
        );
        events.sort_by_key(|e| e.minute);

        let m = &mut self.matches[idx];
        m.played = true;
        m.home_goals = Some(home_goals);
        m.away_goals = Some(away_goals);
        m.decision = decision;
        m.penalty_home = pen_home;
        m.penalty_away = pen_away;
        m.winner_code = winner_code;
        m.stats = Some(stats);
        m.events = events;

        self.maybe_advance_rounds();
        Ok(())
    }

    pub fn simulate_match(&mut self, match_id: u32) -> Result<(), String> {
        let idx = self
            .matches
            .iter()
            .position(|m| m.id == match_id)
            .ok_or_else(|| format!("Spiel #{match_id} nicht gefunden."))?;

        if self.matches[idx].played {
            return Err("Dieses Spiel wurde bereits ausgetragen.".into());
        }

        let home_code = self.matches[idx].home_code.clone();
        let away_code = self.matches[idx].away_code.clone();
        let knockout = self.matches[idx].knockout;
        let home_str_base = self
            .team_by_code(&home_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let away_str_base = self
            .team_by_code(&away_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let home_str = effective_team_strength(&self.id, &home_code, home_str_base);
        let away_str = effective_team_strength(&self.id, &away_code, away_str_base);

        let mut rng =
            self.next_rng((match_id as u64) << 16 | (home_str as u64) << 8 | away_str as u64);

        // Realistische Turnier-Erwartungswerte (neutraler Platz, leichtes Stärkedelta + Turnier-Zufall)
        let diff = (home_str as f64 - away_str as f64) / 14.0;
        let upset_home = rng.standard_normal() * 0.22;
        let upset_away = rng.standard_normal() * 0.22;
        let base = if knockout { 1.15 } else { 1.25 };
        let lambda_h = (base + diff * 0.55 + upset_home).clamp(0.28, 3.6);
        let lambda_a = (base - diff * 0.55 + upset_away).clamp(0.28, 3.6);

        let reg_hg = rng.poisson(lambda_h).min(9) as u8;
        let reg_ag = rng.poisson(lambda_a).min(9) as u8;
        let mut hg = reg_hg;
        let mut ag = reg_ag;
        let mut et_hg = 0u8;
        let mut et_ag = 0u8;

        let (decision, pen_home, pen_away, winner_code) = if knockout {
            if hg > ag {
                (
                    Some(DecisionType::Regular),
                    None,
                    None,
                    Some(home_code.clone()),
                )
            } else if ag > hg {
                (
                    Some(DecisionType::Regular),
                    None,
                    None,
                    Some(away_code.clone()),
                )
            } else {
                // Verlängerung (30 Min.)
                et_hg = rng.poisson((lambda_h * 0.28).clamp(0.08, 1.1)).min(3) as u8;
                et_ag = rng.poisson((lambda_a * 0.28).clamp(0.08, 1.1)).min(3) as u8;
                hg = hg.saturating_add(et_hg);
                ag = ag.saturating_add(et_ag);
                if hg > ag {
                    (
                        Some(DecisionType::ExtraTime),
                        None,
                        None,
                        Some(home_code.clone()),
                    )
                } else if ag > hg {
                    (
                        Some(DecisionType::ExtraTime),
                        None,
                        None,
                        Some(away_code.clone()),
                    )
                } else {
                    // Elfmeterschießen
                    let p_home =
                        (0.5 + (home_str as f64 - away_str as f64) * 0.004).clamp(0.35, 0.65);
                    let home_wins = rng.f64() < p_home;
                    let (ph, pa) = generate_penalty_score(&mut rng, home_wins);
                    let w = if home_wins {
                        home_code.clone()
                    } else {
                        away_code.clone()
                    };
                    (Some(DecisionType::Penalties), Some(ph), Some(pa), Some(w))
                }
            }
        } else {
            let winner = if hg > ag {
                Some(home_code.clone())
            } else if ag > hg {
                Some(away_code.clone())
            } else {
                None
            };
            (Some(DecisionType::Regular), None, None, winner)
        };

        let stats = synthesize_stats(&mut rng, home_str, away_str, hg, ag);
        let mut events = Vec::new();
        generate_team_match_events(
            &mut rng,
            &self.id,
            &home_code,
            reg_hg,
            et_hg,
            stats.home_yellow,
            stats.home_red,
            &mut events,
        );
        generate_team_match_events(
            &mut rng,
            &self.id,
            &away_code,
            reg_ag,
            et_ag,
            stats.away_yellow,
            stats.away_red,
            &mut events,
        );
        events.sort_by_key(|e| e.minute);

        let m = &mut self.matches[idx];
        m.played = true;
        m.home_goals = Some(hg);
        m.away_goals = Some(ag);
        m.decision = decision;
        m.penalty_home = pen_home;
        m.penalty_away = pen_away;
        m.winner_code = winner_code;
        m.stats = Some(stats);
        m.events = events;

        self.maybe_advance_rounds();
        Ok(())
    }

    pub fn simulate_round(&mut self, round: Option<u8>) -> Result<usize, String> {
        if self.finished {
            return Ok(0);
        }
        let target_round = round.unwrap_or(self.current_round);
        let ids: Vec<u32> = self
            .matches
            .iter()
            .filter(|m| m.round_order == target_round && !m.played)
            .map(|m| m.id)
            .collect();

        for id in &ids {
            self.simulate_match(*id)?;
        }
        Ok(ids.len())
    }

    fn next_match_id(&self) -> u32 {
        self.matches.iter().map(|m| m.id).max().unwrap_or(0) + 1
    }

    fn push_ko_match(
        &mut self,
        stage: StageKind,
        round_order: u8,
        round_label: &str,
        bracket_slot: &str,
        home_code: String,
        away_code: String,
    ) {
        let id = self.next_match_id();
        let home_name = self.team_ref(&home_code).name;
        let away_name = self.team_ref(&away_code).name;
        self.matches.push(TournamentMatch {
            id,
            stage,
            round_order,
            round_label: round_label.to_string(),
            group: None,
            bracket_slot: Some(bracket_slot.to_string()),
            knockout: true,
            home_code,
            home_name,
            away_code,
            away_name,
            played: false,
            home_goals: None,
            away_goals: None,
            decision: None,
            penalty_home: None,
            penalty_away: None,
            winner_code: None,
            stats: None,
            events: Vec::new(),
            home_lineup: None,
            away_lineup: None,
        });
    }

    fn maybe_advance_rounds(&mut self) {
        loop {
            if self.finished {
                break;
            }
            let cur = self.current_round;
            let cur_matches: Vec<&TournamentMatch> = self
                .matches
                .iter()
                .filter(|m| m.round_order == cur)
                .collect();
            if cur_matches.is_empty() || !cur_matches.iter().all(|m| m.played) {
                break;
            }

            // Gruppenphase Spieltag 1 -> 2 -> 3
            if cur < 3 {
                self.current_round = cur + 1;
                continue;
            }

            // Ende der Gruppenphase (Runde 3) -> erste K.o.-Runde erzeugen
            if cur == 3 {
                if !self.group_stage_complete() {
                    break;
                }
                if !self.has_knockout_matches() {
                    self.generate_first_knockout_round();
                }
                self.current_round = 4;
                continue;
            }

            // K.o.-Runde abgeschlossen -> nächste K.o.-Runde oder Turnierende
            let stage = cur_matches[0].stage;
            match stage {
                StageKind::RoundOf32 => {
                    let winners = self.round_winners(cur);
                    for (i, pair) in winners.chunks(2).enumerate() {
                        if pair.len() == 2 {
                            self.push_ko_match(
                                StageKind::RoundOf16,
                                cur + 1,
                                "Achtelfinale",
                                &format!("AF {}", i + 1),
                                pair[0].clone(),
                                pair[1].clone(),
                            );
                        }
                    }
                    self.current_round = cur + 1;
                }
                StageKind::RoundOf16 => {
                    let winners = self.round_winners(cur);
                    for (i, pair) in winners.chunks(2).enumerate() {
                        if pair.len() == 2 {
                            self.push_ko_match(
                                StageKind::QuarterFinal,
                                cur + 1,
                                "Viertelfinale",
                                &format!("VF {}", i + 1),
                                pair[0].clone(),
                                pair[1].clone(),
                            );
                        }
                    }
                    self.current_round = cur + 1;
                }
                StageKind::QuarterFinal => {
                    let winners = self.round_winners(cur);
                    for (i, pair) in winners.chunks(2).enumerate() {
                        if pair.len() == 2 {
                            self.push_ko_match(
                                StageKind::SemiFinal,
                                cur + 1,
                                "Halbfinale",
                                &format!("HF {}", i + 1),
                                pair[0].clone(),
                                pair[1].clone(),
                            );
                        }
                    }
                    self.current_round = cur + 1;
                }
                StageKind::SemiFinal => {
                    let winners = self.round_winners(cur);
                    let losers = self.round_losers(cur);
                    if self.format.has_third_place_match() && losers.len() == 2 {
                        self.push_ko_match(
                            StageKind::ThirdPlace,
                            cur + 1,
                            "Finalrunde",
                            "Platz 3",
                            losers[0].clone(),
                            losers[1].clone(),
                        );
                    }
                    if winners.len() == 2 {
                        self.push_ko_match(
                            StageKind::Final,
                            cur + 1,
                            if self.format.has_third_place_match() {
                                "Finalrunde"
                            } else {
                                "Finale"
                            },
                            "Finale",
                            winners[0].clone(),
                            winners[1].clone(),
                        );
                    }
                    self.current_round = cur + 1;
                }
                StageKind::ThirdPlace | StageKind::Final => {
                    if let Some(final_m) = self.matches.iter().find(|m| m.stage == StageKind::Final)
                    {
                        if let Some(w) = &final_m.winner_code {
                            self.champion = Some(w.clone());
                            let ru = if *w == final_m.home_code {
                                final_m.away_code.clone()
                            } else {
                                final_m.home_code.clone()
                            };
                            self.runner_up = Some(ru);
                        }
                    }
                    if let Some(p3_m) = self
                        .matches
                        .iter()
                        .find(|m| m.stage == StageKind::ThirdPlace)
                    {
                        self.third_place = p3_m.winner_code.clone();
                    }
                    self.finished = true;
                    break;
                }
                StageKind::Group => break,
            }
        }
    }

    fn round_winners(&self, round_order: u8) -> Vec<String> {
        self.matches
            .iter()
            .filter(|m| m.round_order == round_order)
            .filter_map(|m| m.winner_code.clone())
            .collect()
    }

    fn round_losers(&self, round_order: u8) -> Vec<String> {
        self.matches
            .iter()
            .filter(|m| m.round_order == round_order)
            .filter_map(|m| {
                let w = m.winner_code.as_ref()?;
                if *w == m.home_code {
                    Some(m.away_code.clone())
                } else {
                    Some(m.home_code.clone())
                }
            })
            .collect()
    }

    fn generate_first_knockout_round(&mut self) {
        let (groups, best_thirds) = self.compute_group_tables();
        let mut by_group: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for g in &groups {
            by_group.insert(
                g.group.clone(),
                g.rows.iter().map(|r| r.code.clone()).collect(),
            );
        }
        let get = |g: &str, pos: usize| -> String {
            by_group
                .get(g)
                .and_then(|v| v.get(pos))
                .cloned()
                .unwrap_or_default()
        };

        match self.format {
            TournamentFormat::Euro16 => {
                let pairs = [
                    ("VF 1", get("A", 0), get("B", 1)),
                    ("VF 2", get("C", 0), get("D", 1)),
                    ("VF 3", get("B", 0), get("A", 1)),
                    ("VF 4", get("D", 0), get("C", 1)),
                ];
                for (slot, h, a) in pairs {
                    self.push_ko_match(StageKind::QuarterFinal, 4, "Viertelfinale", slot, h, a);
                }
            }
            TournamentFormat::Euro24 => {
                let winner_groups = ["B", "C", "E", "F"];
                let thirds: Vec<(String, String)> = best_thirds
                    .iter()
                    .take(4)
                    .map(|r| (r.group.clone(), r.code.clone()))
                    .collect();
                let assigned = assign_thirds_avoiding_same_group(&winner_groups, &thirds);
                let pairs = [
                    ("AF 1", get("B", 0), assigned[0].clone()),
                    ("AF 2", get("A", 0), get("C", 1)),
                    ("AF 3", get("F", 0), assigned[3].clone()),
                    ("AF 4", get("D", 1), get("E", 1)),
                    ("AF 5", get("E", 0), assigned[2].clone()),
                    ("AF 6", get("D", 0), get("F", 1)),
                    ("AF 7", get("C", 0), assigned[1].clone()),
                    ("AF 8", get("A", 1), get("B", 1)),
                ];
                for (slot, h, a) in pairs {
                    self.push_ko_match(StageKind::RoundOf16, 4, "Achtelfinale", slot, h, a);
                }
            }
            TournamentFormat::Wc32 => {
                let pairs = [
                    ("AF 1", get("A", 0), get("B", 1)),
                    ("AF 2", get("C", 0), get("D", 1)),
                    ("AF 3", get("E", 0), get("F", 1)),
                    ("AF 4", get("G", 0), get("H", 1)),
                    ("AF 5", get("B", 0), get("A", 1)),
                    ("AF 6", get("D", 0), get("C", 1)),
                    ("AF 7", get("F", 0), get("E", 1)),
                    ("AF 8", get("H", 0), get("G", 1)),
                ];
                for (slot, h, a) in pairs {
                    self.push_ko_match(StageKind::RoundOf16, 4, "Achtelfinale", slot, h, a);
                }
            }
            TournamentFormat::Wc48 => {
                let winner_groups = ["A", "B", "D", "E", "G", "I", "K", "L"];
                let thirds: Vec<(String, String)> = best_thirds
                    .iter()
                    .take(8)
                    .map(|r| (r.group.clone(), r.code.clone()))
                    .collect();
                let assigned = assign_thirds_avoiding_same_group(&winner_groups, &thirds);
                let pairs = [
                    ("16F 1", get("A", 0), assigned[0].clone()),
                    ("16F 2", get("C", 0), get("F", 1)),
                    ("16F 3", get("E", 0), assigned[3].clone()),
                    ("16F 4", get("A", 1), get("B", 1)),
                    ("16F 5", get("I", 0), assigned[5].clone()),
                    ("16F 6", get("D", 1), get("G", 1)),
                    ("16F 7", get("K", 0), assigned[6].clone()),
                    ("16F 8", get("H", 0), get("J", 1)),
                    ("16F 9", get("B", 0), assigned[1].clone()),
                    ("16F 10", get("F", 0), get("C", 1)),
                    ("16F 11", get("D", 0), assigned[2].clone()),
                    ("16F 12", get("E", 1), get("I", 1)),
                    ("16F 13", get("G", 0), assigned[4].clone()),
                    ("16F 14", get("J", 0), get("H", 1)),
                    ("16F 15", get("L", 0), assigned[7].clone()),
                    ("16F 16", get("K", 1), get("L", 1)),
                ];
                for (slot, h, a) in pairs {
                    self.push_ko_match(StageKind::RoundOf32, 4, "Sechzehntelfinale", slot, h, a);
                }
            }
        }
    }

    pub fn view(&self) -> TournamentView {
        let (groups, best_thirds) = self.compute_group_tables();

        let mut round_map: BTreeMap<u8, (String, StageKind, usize, usize)> = BTreeMap::new();
        for m in &self.matches {
            let entry = round_map
                .entry(m.round_order)
                .or_insert_with(|| (m.round_label.clone(), m.stage, 0, 0));
            entry.2 += 1;
            if m.played {
                entry.3 += 1;
            }
        }
        let rounds: Vec<RoundSummary> = round_map
            .into_iter()
            .map(
                |(round_order, (label, stage, total, played))| RoundSummary {
                    round_order,
                    label,
                    stage,
                    total_matches: total,
                    played_matches: played,
                    complete: total > 0 && played == total,
                },
            )
            .collect();

        let current_round_label = if self.finished {
            "Turnier abgeschlossen".to_string()
        } else {
            rounds
                .iter()
                .find(|r| r.round_order == self.current_round)
                .map(|r| r.label.clone())
                .unwrap_or_else(|| format!("Runde {}", self.current_round))
        };

        let top_scorers = self.compute_top_scorers(25);

        TournamentView {
            id: self.id.clone(),
            kind: self.kind,
            year: self.year,
            name: self.name.clone(),
            host: self.host.clone(),
            format: self.format,
            format_label: self.format.label().to_string(),
            source: self.source.clone(),
            current_round: self.current_round,
            current_round_label,
            group_stage_complete: self.group_stage_complete(),
            finished: self.finished,
            champion: self.champion.as_deref().map(|c| self.team_ref(c)),
            runner_up: self.runner_up.as_deref().map(|c| self.team_ref(c)),
            third_place: self.third_place.as_deref().map(|c| self.team_ref(c)),
            groups,
            best_thirds,
            rounds,
            matches: self.matches.clone(),
            top_scorers,
        }
    }

    pub fn compute_top_scorers(&self, limit: usize) -> Vec<TournamentScorerRow> {
        let mut goal_map: HashMap<(String, String), (String, Option<String>, u16)> = HashMap::new();
        let mut assist_map: HashMap<(String, String), u16> = HashMap::new();

        for m in self.matches.iter().filter(|m| m.played) {
            for ev in &m.events {
                if ev.kind == TournamentMatchEventKind::Goal && !ev.own_goal {
                    let key = (ev.team_code.clone(), ev.player_key.clone());
                    let entry = goal_map
                        .entry(key)
                        .or_insert_with(|| (ev.player_name.clone(), ev.image_key.clone(), 0));
                    entry.2 = entry.2.saturating_add(1);
                    if let Some(ref aname) = ev.assist_name {
                        let akey = (ev.team_code.clone(), aname.clone());
                        *assist_map.entry(akey).or_insert(0) += 1;
                    }
                }
            }
        }

        // Nachschlage-Cache für Positionen der Torschützen
        let mut pos_cache: HashMap<(String, String), Position> = HashMap::new();
        let mut rows: Vec<TournamentScorerRow> = goal_map
            .into_iter()
            .map(
                |((team_code, player_key), (player_name, image_key, goals))| {
                    let team_name = self.team_ref(&team_code).name;
                    let assists = assist_map
                        .get(&(team_code.clone(), player_name.clone()))
                        .copied()
                        .unwrap_or(0);
                    let position = *pos_cache
                        .entry((team_code.clone(), player_key.clone()))
                        .or_insert_with(|| {
                            team_squad(&self.id, Some(&team_code), None)
                                .ok()
                                .and_then(|sq| {
                                    sq.players
                                        .into_iter()
                                        .find(|p| p.player_key == player_key)
                                        .map(|p| p.position)
                                })
                                .unwrap_or(Position::ST)
                        });
                    TournamentScorerRow {
                        player_key,
                        player_name,
                        team_code,
                        team_name,
                        position,
                        image_key,
                        goals,
                        assists,
                    }
                },
            )
            .collect();

        rows.sort_by(|a, b| {
            b.goals
                .cmp(&a.goals)
                .then_with(|| b.assists.cmp(&a.assists))
                .then_with(|| a.player_name.cmp(&b.player_name))
        });
        rows.truncate(limit);
        rows
    }
}

/// Ordnet beste Gruppendritte so zu den Gruppensiegern zu, dass kein Team in der ersten K.o.-Runde
/// gegen den eigenen Gruppensieger antritt (Backtracking über max. 8 Slots).
fn assign_thirds_avoiding_same_group(
    winner_groups: &[&str],
    thirds: &[(String, String)],
) -> Vec<String> {
    fn backtrack(
        idx: usize,
        winner_groups: &[&str],
        thirds: &[(String, String)],
        used: &mut [bool],
        out: &mut Vec<String>,
    ) -> bool {
        if idx == winner_groups.len() {
            return true;
        }
        for i in 0..thirds.len() {
            if !used[i] && thirds[i].0 != winner_groups[idx] {
                used[i] = true;
                out.push(thirds[i].1.clone());
                if backtrack(idx + 1, winner_groups, thirds, used, out) {
                    return true;
                }
                out.pop();
                used[i] = false;
            }
        }
        false
    }

    let mut used = vec![false; thirds.len()];
    let mut out = Vec::with_capacity(winner_groups.len());
    if backtrack(0, winner_groups, thirds, &mut used, &mut out) {
        out
    } else {
        thirds.iter().map(|(_, code)| code.clone()).collect()
    }
}

fn generate_penalty_score(rng: &mut Rng, home_wins: bool) -> (u8, u8) {
    let patterns: &[(u8, u8)] = &[
        (5, 4),
        (4, 3),
        (5, 3),
        (4, 2),
        (3, 2),
        (6, 5),
        (7, 6),
        (4, 1),
    ];
    let idx = rng.range(0, (patterns.len() - 1) as i32) as usize;
    let (hi, lo) = patterns[idx];
    if home_wins {
        (hi, lo)
    } else {
        (lo, hi)
    }
}

fn synthesize_stats(
    rng: &mut Rng,
    home_str: u8,
    away_str: u8,
    hg: u8,
    ag: u8,
) -> TournamentMatchStats {
    let diff = (home_str as i16 - away_str as i16) as f64;
    let hc = ((hg as f64) * 2.2 + 3.5 + diff * 0.12 + rng.standard_normal() * 1.5)
        .round()
        .clamp(hg as f64 + 1.0, 18.0) as u8;
    let ac = ((ag as f64) * 2.2 + 3.5 - diff * 0.12 + rng.standard_normal() * 1.5)
        .round()
        .clamp(ag as f64 + 1.0, 18.0) as u8;
    let home_duels = (50.0 + diff * 0.35 + rng.standard_normal() * 3.2)
        .round()
        .clamp(38.0, 62.0) as u8;
    let away_duels = 100u8.saturating_sub(home_duels);
    let hy = rng.range(0, 4) as u8;
    let ay = rng.range(0, 4) as u8;
    let hr = if rng.chance(0.04) { 1 } else { 0 };
    let ar = if rng.chance(0.04) { 1 } else { 0 };

    TournamentMatchStats {
        home_chances: hc,
        away_chances: ac,
        home_duels_pct: home_duels,
        away_duels_pct: away_duels,
        home_yellow: hy,
        away_yellow: ay,
        home_red: hr,
        away_red: ar,
    }
}
