//! Eigenständige Turnier-Engine für historische Welt- und Europameisterschaften (ab 1998)
//! auf Basis echter OpenFootball-Originaldaten.
//!
//! Strikt isoliert vom Liga-`GameState`: eigener Zustand, eigene Serialisierung, eigene Persistenz.
use crate::rng::Rng;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

const HISTORICAL_JSON: &str = include_str!("../data/tournaments/historical.json");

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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct TournamentSaveEnvelope {
    schema_version: u32,
    state: TournamentState,
}

const TOURNAMENT_SAVE_VERSION: u32 = 1;

static DATASET: OnceLock<HistoricalDataset> = OnceLock::new();

pub fn dataset() -> &'static HistoricalDataset {
    DATASET.get_or_init(|| {
        serde_json::from_str(HISTORICAL_JSON)
            .expect("Eingebettete OpenFootball-Turnierdaten (historical.json) ungültig")
    })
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

impl TournamentState {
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

        let home_str = self
            .team_by_code(&self.matches[idx].home_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let away_str = self
            .team_by_code(&self.matches[idx].away_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let mut rng = self.next_rng(match_id as u64 ^ 0x53544154);
        let stats = synthesize_stats(&mut rng, home_str, away_str, home_goals, away_goals);

        let m = &mut self.matches[idx];
        m.played = true;
        m.home_goals = Some(home_goals);
        m.away_goals = Some(away_goals);
        m.decision = decision;
        m.penalty_home = pen_home;
        m.penalty_away = pen_away;
        m.winner_code = winner_code;
        m.stats = Some(stats);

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
        let home_str = self
            .team_by_code(&home_code)
            .map(|t| t.strength)
            .unwrap_or(75);
        let away_str = self
            .team_by_code(&away_code)
            .map(|t| t.strength)
            .unwrap_or(75);

        let mut rng =
            self.next_rng((match_id as u64) << 16 | (home_str as u64) << 8 | away_str as u64);

        // Realistische Turnier-Erwartungswerte (neutraler Platz, leichtes Stärkedelta + Turnier-Zufall)
        let diff = (home_str as f64 - away_str as f64) / 14.0;
        let upset_home = rng.standard_normal() * 0.22;
        let upset_away = rng.standard_normal() * 0.22;
        let base = if knockout { 1.15 } else { 1.25 };
        let lambda_h = (base + diff * 0.55 + upset_home).clamp(0.28, 3.6);
        let lambda_a = (base - diff * 0.55 + upset_away).clamp(0.28, 3.6);

        let mut hg = rng.poisson(lambda_h).min(9) as u8;
        let mut ag = rng.poisson(lambda_a).min(9) as u8;

        let (decision, pen_home, pen_away, winner_code) = if knockout {
            if hg > ag {
                (Some(DecisionType::Regular), None, None, Some(home_code))
            } else if ag > hg {
                (Some(DecisionType::Regular), None, None, Some(away_code))
            } else {
                // Verlängerung (30 Min.)
                let et_h = rng.poisson((lambda_h * 0.28).clamp(0.08, 1.1)).min(3) as u8;
                let et_a = rng.poisson((lambda_a * 0.28).clamp(0.08, 1.1)).min(3) as u8;
                hg = hg.saturating_add(et_h);
                ag = ag.saturating_add(et_a);
                if hg > ag {
                    (Some(DecisionType::ExtraTime), None, None, Some(home_code))
                } else if ag > hg {
                    (Some(DecisionType::ExtraTime), None, None, Some(away_code))
                } else {
                    // Elfmeterschießen
                    let p_home =
                        (0.5 + (home_str as f64 - away_str as f64) * 0.004).clamp(0.35, 0.65);
                    let home_wins = rng.f64() < p_home;
                    let (ph, pa) = generate_penalty_score(&mut rng, home_wins);
                    let w = if home_wins { home_code } else { away_code };
                    (Some(DecisionType::Penalties), Some(ph), Some(pa), Some(w))
                }
            }
        } else {
            let winner = if hg > ag {
                Some(home_code)
            } else if ag > hg {
                Some(away_code)
            } else {
                None
            };
            (Some(DecisionType::Regular), None, None, winner)
        };

        let stats = synthesize_stats(&mut rng, home_str, away_str, hg, ag);
        let m = &mut self.matches[idx];
        m.played = true;
        m.home_goals = Some(hg);
        m.away_goals = Some(ag);
        m.decision = decision;
        m.penalty_home = pen_home;
        m.penalty_away = pen_away;
        m.winner_code = winner_code;
        m.stats = Some(stats);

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
        }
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
