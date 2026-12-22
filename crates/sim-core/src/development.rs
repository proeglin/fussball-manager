//! Realistische dynamische Spielerwert-Entwicklung (Winterpause / Jahreswechsel & Saisonabschluss).
//!
//! Bewertet jeden Spieler auf Basis seiner echten Saisonstatistiken, Team-Ergebnisse,
//! Spielpraxis und Alterskurve, passt positions- und leistungsbezogen die EA-FC-27-Detailattribute
//! sowie `overall` und `market_value` an und erzeugt nachvollziehbare Entwicklungsberichte.
use crate::competition;
use crate::data::market_value_for_club;
use crate::model::*;
use crate::rng::Rng;
use crate::state::GameState;
use crate::table;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Zeitpunkt eines Entwicklungs-Updates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DevelopmentPhase {
    Winter,
    SeasonEnd,
}

impl DevelopmentPhase {
    pub fn label_de(self) -> &'static str {
        match self {
            DevelopmentPhase::Winter => "Winterpause",
            DevelopmentPhase::SeasonEnd => "Saisonabschluss",
        }
    }

    pub fn seed_salt(self) -> u64 {
        match self {
            DevelopmentPhase::Winter => 0x5749_4E54_4552_u64,
            DevelopmentPhase::SeasonEnd => 0x5345_4153_4F4E_u64,
        }
    }
}

/// Letzte Wertveränderung eines einzelnen Spielers (abwärtskompatibel über `#[serde(default)]`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerDevelopmentDelta {
    pub phase: DevelopmentPhase,
    pub season_label: String,
    pub old_overall: u8,
    pub new_overall: u8,
    pub delta: i8,
    pub old_market_value: u64,
    pub new_market_value: u64,
    pub reason: String,
}

/// Ein einzelner Spieler-Eintrag im Entwicklungsbericht.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevelopmentEntry {
    pub player_id: PlayerId,
    pub player_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_id: Option<String>,
    pub club_id: ClubId,
    pub club_name: String,
    pub league_id: LeagueId,
    pub league_name: String,
    pub position: Position,
    pub age: u8,
    pub old_overall: u8,
    pub new_overall: u8,
    pub delta: i8,
    pub old_market_value: u64,
    pub new_market_value: u64,
    pub reason: String,
}

/// Kompakte Zusammenfassung je Liga innerhalb eines Entwicklungsberichts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueDevelopmentSummary {
    pub league_id: LeagueId,
    pub league_name: String,
    pub improved_count: usize,
    pub declined_count: usize,
    pub unchanged_count: usize,
}

/// Kompaktes Bericht-Objekt für das zuletzt ausgeführte Entwicklungs-Update.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevelopmentReport {
    pub id: u32,
    pub phase: DevelopmentPhase,
    pub phase_label: String,
    pub season_year: u16,
    pub season_label: String,
    #[serde(default)]
    pub trigger_step: u16,
    pub total_evaluated: usize,
    pub improved_count: usize,
    pub declined_count: usize,
    pub unchanged_count: usize,
    #[serde(default)]
    pub top_risers: Vec<DevelopmentEntry>,
    #[serde(default)]
    pub top_fallers: Vec<DevelopmentEntry>,
    /// Liga-gefilterte Top-Einträge (pro Liga bis zu 12 Auf- und 12 Absteiger, dedupliziert).
    #[serde(default)]
    pub entries: Vec<DevelopmentEntry>,
    #[serde(default)]
    pub by_league: Vec<LeagueDevelopmentSummary>,
}

/// Team-Kontext eines Vereins für die Leistungsbewertung seiner Spieler.
#[derive(Clone, Debug)]
pub(crate) struct ClubDevContext {
    pub club_id: ClubId,
    pub club_name: String,
    pub club_strength: u8,
    pub league_id: LeagueId,
    pub league_name: String,
    pub league_tier: u8,
    pub league_avg_ovr: f64,
    pub league_avg_ga_per_match: f64,
    pub matches_played: u16,
    pub goals_against: u16,
    pub clean_sheets: u16,
    /// Relative Tabellen-Über-/Unterperformance in `[-1.0, 1.0]`.
    pub team_overperformance: f64,
    pub is_champion: bool,
    pub is_cup_winner: bool,
    pub is_promoted: bool,
    pub is_relegated: bool,
}

/// Ergebnis der Saison-Kontext-Sammlung vor einem Entwicklungs-Durchlauf.
pub(crate) struct DevelopmentContext {
    pub clubs: HashMap<ClubId, ClubDevContext>,
}

/// Parst das Jahr aus einem ISO-Datum (`YYYY-MM-DD`).
fn parse_iso_year(date: &str) -> Option<u16> {
    date.get(..4)?.parse::<u16>().ok()
}

/// Ermittelt deterministisch den Kalenderschritt (1-basiert), nach dessen Abschluss das
/// Winter-Update (Winterpause / Jahreswechsel) exakt einmal auslösen soll.
///
/// Primär: der letzte Kalenderschritt im Startjahr (`<= season_year`), auf den ein Schritt
/// im Folgejahr (`>= season_year + 1`) folgt (exakter Jahreswechsel / Hinrunden-Abschluss).
/// Fallback (für datenlose Test-Kalender): die Mitte der regulären Kalenderschritte.
pub fn winter_trigger_step(state: &GameState) -> Option<u16> {
    // Postseason-Schritte ignorieren, falls bereits generiert.
    let regular_len = if let Some(first_ps) = state.postseason.iter().map(|t| t.round1_step).min() {
        (first_ps.saturating_sub(1) as usize).min(state.calendar.len())
    } else {
        state.calendar.len()
    };
    if regular_len < 2 {
        return None;
    }

    let next_year = state.season_year.saturating_add(1);
    for idx in 0..(regular_len - 1) {
        let cur_year = state.calendar[idx].date.as_deref().and_then(parse_iso_year);
        let nxt_year = state.calendar[idx + 1]
            .date
            .as_deref()
            .and_then(parse_iso_year);
        if let (Some(cy), Some(ny)) = (cur_year, nxt_year) {
            if cy <= state.season_year && ny >= next_year {
                return Some((idx + 1) as u16);
            }
        }
    }

    // Fallback: datenloser oder jahresgleicher Kalender -> exakt nach der Hälfte der Schritte.
    let mid = (regular_len / 2) as u16;
    if mid >= 1 {
        Some(mid)
    } else {
        None
    }
}

/// Sammelt alle laufenden Saison-Statistiken, Tabellen-Abweichungen und Defensivwerte pro Verein.
pub(crate) fn build_context(
    state: &GameState,
    champions: &HashSet<ClubId>,
    cup_winners: &HashSet<ClubId>,
    promoted: &HashSet<ClubId>,
    relegated: &HashSet<ClubId>,
) -> DevelopmentContext {
    // 1. Gespielte Spiele, Gegentore & Zu-Null-Spiele je Verein über alle Wettbewerbe zählen.
    let mut matches_by_club: HashMap<ClubId, u16> = HashMap::new();
    let mut ga_by_club: HashMap<ClubId, u16> = HashMap::new();
    let mut cs_by_club: HashMap<ClubId, u16> = HashMap::new();

    let all_played = state
        .leagues
        .iter()
        .flat_map(|l| l.fixtures.iter())
        .chain(state.competitions.iter().flat_map(|c| c.fixtures.iter()))
        .chain(state.postseason.iter().flat_map(|t| t.fixtures.iter()))
        .filter(|m| m.status == MatchStatus::Played);

    for m in all_played {
        *matches_by_club.entry(m.home).or_insert(0) += 1;
        *matches_by_club.entry(m.away).or_insert(0) += 1;
        *ga_by_club.entry(m.home).or_insert(0) += m.away_goals as u16;
        *ga_by_club.entry(m.away).or_insert(0) += m.home_goals as u16;
        if m.away_goals == 0 {
            *cs_by_club.entry(m.home).or_insert(0) += 1;
        }
        if m.home_goals == 0 {
            *cs_by_club.entry(m.away).or_insert(0) += 1;
        }
    }

    let mut clubs: HashMap<ClubId, ClubDevContext> = HashMap::new();

    // 2. Liga-Kontexte berechnen (Durchschnittsstärke, Durchschnitts-Gegentore, erwarteter vs. echter Rang).
    for league in &state.leagues {
        let tbl = table::compute_table(league);
        let n = league.clubs.len().max(1);

        let league_avg_ovr = if league.clubs.is_empty() {
            72.0
        } else {
            league.clubs.iter().map(|c| c.strength as f64).sum::<f64>() / n as f64
        };

        let mut lg_played_matches = 0u32;
        let mut lg_total_goals = 0u32;
        for m in league
            .fixtures
            .iter()
            .filter(|m| m.status == MatchStatus::Played)
        {
            lg_played_matches += 1;
            lg_total_goals += (m.home_goals as u32) + (m.away_goals as u32);
        }
        let league_avg_ga_per_match = if lg_played_matches > 0 {
            (lg_total_goals as f64) / (2.0 * lg_played_matches as f64)
        } else {
            1.35
        };

        // Erwarteter Tabellenplatz nach Vereinsstärke (absteigend).
        let mut by_strength: Vec<(ClubId, u8)> =
            league.clubs.iter().map(|c| (c.id, c.strength)).collect();
        by_strength.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let expected_rank: HashMap<ClubId, usize> = by_strength
            .iter()
            .enumerate()
            .map(|(i, (cid, _))| (*cid, i + 1))
            .collect();

        let actual_rank: HashMap<ClubId, usize> =
            tbl.iter().map(|r| (r.club_id, r.rank as usize)).collect();

        for club in &league.clubs {
            let mp = matches_by_club.get(&club.id).copied().unwrap_or(0);
            let ga = ga_by_club.get(&club.id).copied().unwrap_or(0);
            let cs = cs_by_club.get(&club.id).copied().unwrap_or(0);

            let exp = expected_rank.get(&club.id).copied().unwrap_or(n / 2 + 1) as f64;
            let act = actual_rank.get(&club.id).copied().unwrap_or(exp as usize) as f64;
            let denom = (n as f64 * 0.45).max(3.0);
            let mut team_over = if mp >= 3 {
                ((exp - act) / denom).clamp(-1.0, 1.0)
            } else {
                0.0
            };

            let is_champ = champions.contains(&club.id);
            let is_cup = cup_winners.contains(&club.id);
            let is_pro = promoted.contains(&club.id);
            let is_rel = relegated.contains(&club.id);

            if is_champ {
                team_over = (team_over + 0.30).clamp(-1.0, 1.0);
            }
            if is_cup {
                team_over = (team_over + 0.20).clamp(-1.0, 1.0);
            }
            if is_pro {
                team_over = (team_over + 0.25).clamp(-1.0, 1.0);
            }
            if is_rel {
                team_over = (team_over - 0.30).clamp(-1.0, 1.0);
            }

            clubs.insert(
                club.id,
                ClubDevContext {
                    club_id: club.id,
                    club_name: club.name.clone(),
                    club_strength: club.strength,
                    league_id: league.id.clone(),
                    league_name: league.name.clone(),
                    league_tier: league.tier,
                    league_avg_ovr,
                    league_avg_ga_per_match,
                    matches_played: mp,
                    goals_against: ga,
                    clean_sheets: cs,
                    team_overperformance: team_over,
                    is_champion: is_champ,
                    is_cup_winner: is_cup,
                    is_promoted: is_pro,
                    is_relegated: is_rel,
                },
            );
        }
    }

    // 3. Externe Wettbewerbsteilnehmer (z. B. CL-/EL-Externe).
    for club in &state.external_clubs {
        let mp = matches_by_club.get(&club.id).copied().unwrap_or(0);
        let ga = ga_by_club.get(&club.id).copied().unwrap_or(0);
        let cs = cs_by_club.get(&club.id).copied().unwrap_or(0);
        let is_cup = cup_winners.contains(&club.id);
        clubs.insert(
            club.id,
            ClubDevContext {
                club_id: club.id,
                club_name: club.name.clone(),
                club_strength: club.strength,
                league_id: club.league_id.clone(),
                league_name: "International".to_string(),
                league_tier: 1,
                league_avg_ovr: club.strength as f64,
                league_avg_ga_per_match: 1.35,
                matches_played: mp,
                goals_against: ga,
                clean_sheets: cs,
                team_overperformance: if is_cup { 0.45 } else { 0.0 },
                is_champion: false,
                is_cup_winner: is_cup,
                is_promoted: false,
                is_relegated: false,
            },
        );
    }

    DevelopmentContext { clubs }
}

/// Bewertet die Saisonleistung eines Spielers relativ zur Erwartung aus Stärke, Position & Liga-Niveau.
/// Liefert `(performance_score, primary_signal)` mit `performance_score` typischerweise in `[-2.0, +2.0]`.
pub(crate) fn compute_performance_score(
    player: &Player,
    ctx: &ClubDevContext,
    phase: DevelopmentPhase,
) -> (f64, PerfSignal) {
    let apps = player.stats.appearances as f64;
    let club_mp = ctx.matches_played.max(1) as f64;
    let play_ratio = (apps / club_mp).clamp(0.0, 1.0);

    let min_sample = match phase {
        DevelopmentPhase::Winter => 6.0,
        DevelopmentPhase::SeasonEnd => 10.0,
    };
    let sample_weight = (apps / min_sample).clamp(0.0, 1.0);

    let ovr = player.overall as f64;
    let ovr_above_league = (ovr - ctx.league_avg_ovr) / 10.0;

    // Disziplin-Faktor (Karten pro Spiel).
    let cards_penalty = if apps > 0.0 {
        let red_rate = player.stats.red_cards as f64 / apps;
        let yellow_rate = player.stats.yellow_cards as f64 / apps;
        (red_rate * 2.2 + (yellow_rate - 0.30).max(0.0) * 0.9).clamp(0.0, 0.75)
    } else {
        0.0
    };

    // Zweikampfquote relativ zur Stärke-Erwartung.
    let duel_score = if player.stats.duels_total >= 12 {
        let rate = player.stats.duels_won as f64 / player.stats.duels_total as f64;
        let expected = (0.48 + (ovr - 72.0) * 0.0045).clamp(0.40, 0.62);
        ((rate - expected) * 6.0).clamp(-1.0, 1.0)
    } else {
        0.0
    };

    // Team-Defensivwerte.
    let team_ga_per_match = if ctx.matches_played > 0 {
        ctx.goals_against as f64 / ctx.matches_played as f64
    } else {
        ctx.league_avg_ga_per_match
    };
    let clean_sheet_rate = if ctx.matches_played > 0 {
        ctx.clean_sheets as f64 / ctx.matches_played as f64
    } else {
        0.25
    };
    let expected_ga = (ctx.league_avg_ga_per_match - ovr_above_league * 0.28).clamp(0.65, 2.15);
    let expected_cs = (0.27 + ovr_above_league * 0.08).clamp(0.14, 0.50);
    let def_ga_score = ((expected_ga - team_ga_per_match) * 1.45).clamp(-1.3, 1.3);
    let cs_score = ((clean_sheet_rate - expected_cs) * 3.0).clamp(-0.9, 1.0);

    let goals_per_app = if apps > 0.0 {
        player.stats.goals as f64 / apps
    } else {
        0.0
    };
    let assists_per_app = if apps > 0.0 {
        player.stats.assists as f64 / apps
    } else {
        0.0
    };

    let mut raw_perf = match player.position {
        Position::ST => {
            let exp_g = (0.20 + (ovr - 64.0) * 0.015).clamp(0.16, 0.62);
            let exp_contrib = exp_g * 1.24;
            let actual_contrib = goals_per_app + 0.65 * assists_per_app;
            let goal_diff = (goals_per_app - exp_g) / 0.22;
            let contrib_diff = (actual_contrib - exp_contrib) / 0.26;
            (0.65 * goal_diff + 0.35 * contrib_diff - cards_penalty * 0.5).clamp(-2.0, 2.2)
        }
        Position::LF | Position::RF => {
            let exp_contrib = (0.19 + (ovr - 64.0) * 0.013).clamp(0.15, 0.55);
            let actual_contrib = goals_per_app + 0.80 * assists_per_app;
            let contrib_diff = (actual_contrib - exp_contrib) / 0.24;
            (0.85 * contrib_diff + 0.15 * duel_score - cards_penalty * 0.5).clamp(-2.0, 2.2)
        }
        Position::OM | Position::LM | Position::RM => {
            let exp_contrib = (0.14 + (ovr - 64.0) * 0.010).clamp(0.12, 0.44);
            let actual_contrib = goals_per_app + 0.90 * assists_per_app;
            let contrib_diff = (actual_contrib - exp_contrib) / 0.22;
            (0.72 * contrib_diff + 0.28 * duel_score - cards_penalty * 0.6).clamp(-1.9, 2.1)
        }
        Position::DM => {
            let exp_contrib = (0.07 + (ovr - 65.0) * 0.004).clamp(0.05, 0.20);
            let actual_contrib = goals_per_app + 0.85 * assists_per_app;
            let contrib_diff = ((actual_contrib - exp_contrib) / 0.18).clamp(-1.0, 1.3);
            (0.45 * duel_score + 0.35 * def_ga_score + 0.25 * contrib_diff - cards_penalty * 0.8)
                .clamp(-1.8, 2.0)
        }
        Position::IV => {
            let goal_bonus = (goals_per_app * 2.5).clamp(0.0, 0.55);
            (0.48 * def_ga_score + 0.24 * cs_score + 0.32 * duel_score + goal_bonus
                - cards_penalty * 0.85)
                .clamp(-1.8, 2.0)
        }
        Position::LV | Position::RV => {
            let off_bonus = ((goals_per_app + 0.85 * assists_per_app) * 2.4).clamp(0.0, 0.75);
            (0.40 * def_ga_score + 0.20 * cs_score + 0.28 * duel_score + off_bonus
                - cards_penalty * 0.75)
                .clamp(-1.8, 2.0)
        }
        Position::TW => {
            (0.60 * def_ga_score + 0.45 * cs_score - cards_penalty * 0.5).clamp(-1.8, 2.0)
        }
    };

    // Stichprobengröße berücksichtigen (wenig Einsätze -> Performance-Signal gedämpft).
    raw_perf *= sample_weight;

    // Team- & Tabellen-Kontext für Stammspieler.
    if play_ratio >= 0.40 {
        raw_perf += ctx.team_overperformance * 0.38 * play_ratio;
    }

    // Spielpraxis-Faktor: dauerhaft Bank/Tribüne vs. Stammplatz.
    let mut low_play_time = false;
    if ctx.matches_played >= 5 {
        if play_ratio < 0.20 {
            low_play_time = true;
            if player.age <= 23 {
                raw_perf -= 0.28;
            } else if player.age <= 31 {
                raw_perf -= 0.34;
            } else {
                raw_perf -= 0.22;
            }
        } else if play_ratio >= 0.65 && player.age <= 23 {
            raw_perf += 0.22;
        }
    }

    let signal = if low_play_time && raw_perf < -0.15 {
        PerfSignal::LowPlayTime
    } else if raw_perf >= 0.55 {
        PerfSignal::Overperformed
    } else if raw_perf <= -0.55 {
        PerfSignal::Underperformed
    } else {
        PerfSignal::Steady
    };

    (raw_perf.clamp(-2.2, 2.2), signal)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PerfSignal {
    Overperformed,
    Steady,
    Underperformed,
    LowPlayTime,
}

/// Berechnet die kombinierte Stärke-Veränderung (`delta`) aus Performance, Alterskurve,
/// Entwicklungszeitpunkt und kleiner deterministischer Varianz.
fn compute_overall_delta(
    player: &Player,
    ctx: &ClubDevContext,
    perf: f64,
    phase: DevelopmentPhase,
    rng: &mut Rng,
) -> i8 {
    let phase_scale = match phase {
        DevelopmentPhase::Winter => 0.58,
        DevelopmentPhase::SeasonEnd => 1.00,
    };

    let play_ratio = if ctx.matches_played > 0 {
        (player.stats.appearances as f64 / ctx.matches_played as f64).clamp(0.0, 1.0)
    } else {
        0.5
    };

    let is_gk = player.position == Position::TW;

    // Realistische Alterskurve (Basis-Trend + Leistungs-Sensitivität).
    let age_and_perf = match player.age {
        0..=21 => {
            // Talente: hohes Aufwärtspotenzial bei Spielpraxis & Leistung, sanfte Korrektur bei schwacher Phase.
            let room = if player.overall + 3 < ctx.club_strength {
                0.35
            } else {
                0.0
            };
            let base = if play_ratio >= 0.35 {
                0.70 + room
            } else {
                0.15 + room * 0.4
            };
            let perf_part = if perf >= 0.0 {
                perf * 1.25
            } else {
                perf * 0.45
            };
            base + perf_part
        }
        22..=25 => {
            // Aufbau: solides Wachstum bei Überperformance/Stammplatz.
            let base = if play_ratio >= 0.40 { 0.28 } else { -0.05 };
            let perf_part = if perf >= 0.0 {
                perf * 1.10
            } else {
                perf * 0.70
            };
            base + perf_part
        }
        26..=29 => {
            // Prime: primär leistungsgetrieben.
            perf * 1.05
        }
        30..=32 => {
            // Erfahren: leichte altersbedingte Dämpfung, durch starke Leistungen kompensierbar.
            let drag = if is_gk { -0.15 } else { -0.40 };
            drag + perf * 0.95
        }
        33..=34 if is_gk => {
            // Erfahrene Torhüter bleiben bis 34 noch sehr stabil.
            -0.25 + perf * 0.85
        }
        _ => {
            // Veteranen (>= 33 Feldspieler, >= 35 TW): spürbarer altersbedingter Rückgang,
            // durch herausragende Saison abfederbar.
            let years_over = if is_gk {
                player.age.saturating_sub(35) as f64
            } else {
                player.age.saturating_sub(33) as f64
            };
            let base_decline = if is_gk {
                -0.55 - years_over * 0.28
            } else {
                -0.95 - years_over * 0.38
            };
            let perf_cushion = if perf >= 0.0 {
                (perf * 0.75).min(1.1)
            } else {
                perf * 0.75
            };
            base_decline + perf_cushion
        }
    };

    // Kleine deterministische Varianz für realistische Streuung.
    let jitter = rng.range(-24, 24) as f64 / 100.0;
    let scaled = age_and_perf * phase_scale + jitter;

    let (min_step, max_step) = match phase {
        DevelopmentPhase::Winter => (-2, 3),
        DevelopmentPhase::SeasonEnd => (-4, 4),
    };

    // Sanfte Totzone um 0, damit nicht jeder Spieler bei marginalen Schwankungen springt.
    let raw_delta = if scaled.abs() < 0.42 {
        0
    } else {
        scaled.round() as i32
    };

    raw_delta.clamp(min_step, max_step) as i8
}

/// Passt einen einzelnen Attributwert an und clampt geänderte Werte strikt auf `40..=99`.
fn shift_attr(val: &mut u8, delta: i32, rng: &mut Rng) {
    if delta == 0 {
        return;
    }
    let jitter = if delta.abs() >= 2 {
        rng.range(-1, 1)
    } else {
        0
    };
    let eff = delta + jitter;
    if eff == 0 {
        return;
    }
    *val = (*val as i32 + eff).clamp(40, 99) as u8;
}

/// Passt die EA-FC-27-Detailattribute positions-, alters- und leistungsbezogen konsistent zum
/// `overall`-Delta an. Alle modifizierten Detailwerte bleiben im Bereich `40..=99`.
pub(crate) fn apply_position_attributes(player: &mut Player, delta: i8, rng: &mut Rng) {
    let d = delta as i32;
    if d == 0 {
        return;
    }
    let aging_decline = d < 0 && player.age >= 31;
    let heavy_phys_drop = if aging_decline { (d - 1).max(-5) } else { d };
    let mild_tech_drop = if aging_decline { (d + 1).min(0) } else { d };
    let scored_well = player.stats.goals >= 5;
    let assisted_well = player.stats.assists >= 4;

    let pos = player.position;
    match &mut player.attributes {
        PlayerAttributes::Goalkeeper {
            diving,
            handling,
            kicking,
            positioning,
            reflexes,
        } => {
            if aging_decline {
                shift_attr(reflexes, heavy_phys_drop, rng);
                shift_attr(diving, heavy_phys_drop, rng);
                shift_attr(handling, mild_tech_drop, rng);
                shift_attr(positioning, mild_tech_drop, rng);
                shift_attr(kicking, d, rng);
            } else {
                shift_attr(diving, d, rng);
                shift_attr(handling, d, rng);
                shift_attr(kicking, d, rng);
                shift_attr(positioning, d, rng);
                shift_attr(reflexes, d, rng);
            }
        }
        PlayerAttributes::Defender {
            main,
            awareness,
            standing_tackle,
            sliding_tackle,
        } => {
            let is_wb = matches!(pos, Position::LV | Position::RV);
            shift_attr(&mut main.defending, d, rng);
            shift_attr(
                awareness,
                if aging_decline { mild_tech_drop } else { d },
                rng,
            );
            shift_attr(standing_tackle, d, rng);
            shift_attr(sliding_tackle, d, rng);
            shift_attr(&mut main.physicality, heavy_phys_drop, rng);
            shift_attr(&mut main.pace, heavy_phys_drop, rng);
            if is_wb || assisted_well || d < 0 {
                shift_attr(&mut main.passing, mild_tech_drop, rng);
                shift_attr(&mut main.dribbling, mild_tech_drop, rng);
            }
            if scored_well && d > 0 {
                shift_attr(&mut main.shooting, d, rng);
            }
        }
        PlayerAttributes::Midfielder {
            main,
            skill_dribbling,
            curve,
            fk_accuracy,
            long_passing,
            ball_control,
        } => {
            let is_dm = pos == Position::DM;
            let is_wing = matches!(pos, Position::LM | Position::RM);
            shift_attr(&mut main.passing, mild_tech_drop, rng);
            shift_attr(&mut main.dribbling, mild_tech_drop, rng);
            shift_attr(long_passing, mild_tech_drop, rng);
            shift_attr(ball_control, mild_tech_drop, rng);
            shift_attr(&mut main.pace, heavy_phys_drop, rng);
            shift_attr(&mut main.physicality, heavy_phys_drop, rng);
            if is_dm {
                shift_attr(&mut main.defending, d, rng);
            } else {
                shift_attr(skill_dribbling, mild_tech_drop, rng);
                shift_attr(curve, mild_tech_drop, rng);
                shift_attr(fk_accuracy, mild_tech_drop, rng);
                if scored_well || d < 0 || !is_wing {
                    shift_attr(&mut main.shooting, mild_tech_drop, rng);
                }
            }
            if is_wing && d > 0 {
                shift_attr(&mut main.pace, d, rng);
            }
        }
        PlayerAttributes::Forward {
            main,
            crossing,
            finishing,
            heading_accuracy,
            short_passing,
            volleys,
        } => {
            let is_wing = matches!(pos, Position::LF | Position::RF);
            shift_attr(
                &mut main.shooting,
                if aging_decline { mild_tech_drop } else { d },
                rng,
            );
            shift_attr(
                finishing,
                if aging_decline { mild_tech_drop } else { d },
                rng,
            );
            shift_attr(volleys, mild_tech_drop, rng);
            shift_attr(&mut main.dribbling, mild_tech_drop, rng);
            shift_attr(&mut main.pace, heavy_phys_drop, rng);
            shift_attr(&mut main.physicality, heavy_phys_drop, rng);
            shift_attr(short_passing, mild_tech_drop, rng);
            if is_wing || assisted_well {
                shift_attr(&mut main.passing, mild_tech_drop, rng);
                shift_attr(crossing, mild_tech_drop, rng);
            } else {
                shift_attr(heading_accuracy, d, rng);
            }
        }
    }
}

/// Erzeugt eine kurze, prägnante deutsche Begründung für die Spielerentwicklung.
fn build_reason(
    player: &Player,
    ctx: &ClubDevContext,
    delta: i8,
    signal: PerfSignal,
    phase: DevelopmentPhase,
) -> String {
    let goals = player.stats.goals;
    let assists = player.stats.assists;
    let is_gk = player.position == Position::TW;
    let is_def = player.position.line() == PositionGroup::Verteidigung;
    let is_fwd = player.position.line() == PositionGroup::Sturm;

    if delta > 0 {
        if is_fwd && goals >= 6 {
            return format!("Überperformt ({goals} Tore)");
        }
        if !is_gk && assists >= 5 {
            return format!("Überperformt ({assists} Vorlagen)");
        }
        if !is_gk && goals + assists >= 8 {
            return format!("Stark ({goals} T / {assists} V)");
        }
        if (is_gk || is_def) && ctx.clean_sheets >= 6 && signal == PerfSignal::Overperformed {
            return format!("Defensivstark ({}× zu Null)", ctx.clean_sheets);
        }
        if player.age <= 21 {
            return if signal == PerfSignal::Overperformed {
                "Talent-Durchbruch".to_string()
            } else {
                "Talententwicklung".to_string()
            };
        }
        if ctx.is_champion && phase == DevelopmentPhase::SeasonEnd {
            return "Meister-Form".to_string();
        }
        if ctx.is_cup_winner && phase == DevelopmentPhase::SeasonEnd {
            return "Pokalsieger-Form".to_string();
        }
        if ctx.is_promoted && phase == DevelopmentPhase::SeasonEnd {
            return "Aufstiegs-Form".to_string();
        }
        if signal == PerfSignal::Overperformed {
            return match phase {
                DevelopmentPhase::Winter => "Starke Hinrunde".to_string(),
                DevelopmentPhase::SeasonEnd => "Starke Saison".to_string(),
            };
        }
        return "Stetige Entwicklung".to_string();
    }

    if delta < 0 {
        if (is_gk && player.age >= 35) || (!is_gk && player.age >= 33) {
            return "Altersbedingt".to_string();
        }
        if signal == PerfSignal::LowPlayTime {
            return "Wenig Spielpraxis".to_string();
        }
        if player.age >= 30 && signal != PerfSignal::Underperformed {
            return "Altersbedingte Dämpfung".to_string();
        }
        if is_fwd && player.stats.appearances >= 8 && goals <= 2 {
            return format!("Unterperformt ({goals} Tore)");
        }
        if ctx.is_relegated && phase == DevelopmentPhase::SeasonEnd {
            return "Abstiegs-Formtief".to_string();
        }
        return "Unterperformt".to_string();
    }

    "Stabil".to_string()
}

/// Wendet die realistische Entwicklung auf einen einzelnen Spieler an und liefert bei einer
/// tatsächlichen Veränderung einen `DevelopmentEntry` zurück.
pub(crate) fn evaluate_and_apply_player(
    player: &mut Player,
    ctx: &ClubDevContext,
    phase: DevelopmentPhase,
    season_year: u16,
    season_label: &str,
    seed: u64,
) -> Option<DevelopmentEntry> {
    let player_seed = seed
        ^ (season_year as u64).wrapping_mul(0x9e3779b97f4a7c15)
        ^ phase.seed_salt()
        ^ (player.id as u64).wrapping_mul(0xbf58476d1ce4e5b9);
    let mut rng = Rng::new(player_seed);

    let (perf, signal) = compute_performance_score(player, ctx, phase);
    let raw_delta = compute_overall_delta(player, ctx, perf, phase, &mut rng);

    let old_overall = player.overall;
    // Spieler, die in der Basisdatenbank unter 40 starten, dürfen nicht durch Clampen künstlich
    // auf 40 hochspringen, wenn `raw_delta <= 0` ist.
    let min_ovr = old_overall.min(40) as i32;
    let new_overall = if raw_delta == 0 {
        old_overall
    } else {
        (old_overall as i32 + raw_delta as i32).clamp(min_ovr, 99) as u8
    };
    let delta = (new_overall as i16 - old_overall as i16) as i8;
    let old_mv = player.market_value;

    if delta != 0 {
        player.overall = new_overall;
        apply_position_attributes(player, delta, &mut rng);
    }

    // Marktwert immer sauber aktualisieren (insb. bei Saisonabschluss wegen Alter +1 oder OVR-Änderung).
    let new_mv = market_value_for_club(
        player.overall,
        player.age,
        ctx.league_tier,
        ctx.club_strength,
    );
    player.market_value = new_mv;

    if delta == 0 {
        // Alte Delta-Badges beim nächsten Update entfernen, damit nur das aktuelle Update angezeigt wird.
        player.last_development = None;
        return None;
    }

    let reason = build_reason(player, ctx, delta, signal, phase);
    player.last_development = Some(PlayerDevelopmentDelta {
        phase,
        season_label: season_label.to_string(),
        old_overall,
        new_overall,
        delta,
        old_market_value: old_mv,
        new_market_value: new_mv,
        reason: reason.clone(),
    });

    Some(DevelopmentEntry {
        player_id: player.id,
        player_name: player.name.clone(),
        api_id: player.api_id.clone(),
        club_id: ctx.club_id,
        club_name: ctx.club_name.clone(),
        league_id: ctx.league_id.clone(),
        league_name: ctx.league_name.clone(),
        position: player.position,
        age: player.age,
        old_overall,
        new_overall,
        delta,
        old_market_value: old_mv,
        new_market_value: new_mv,
        reason,
    })
}

/// Erstellt aus den gesammelten Spieler-Änderungen ein kompaktes `DevelopmentReport`-Objekt.
pub(crate) fn finalize_report(
    id: u32,
    phase: DevelopmentPhase,
    season_year: u16,
    season_label: String,
    trigger_step: u16,
    total_evaluated: usize,
    all_changes: Vec<DevelopmentEntry>,
    league_counts: HashMap<LeagueId, (String, usize, usize, usize)>,
) -> DevelopmentReport {
    let mut improved_count = 0usize;
    let mut declined_count = 0usize;
    for e in &all_changes {
        if e.delta > 0 {
            improved_count += 1;
        } else if e.delta < 0 {
            declined_count += 1;
        }
    }
    let unchanged_count = total_evaluated.saturating_sub(improved_count + declined_count);

    let mut risers: Vec<DevelopmentEntry> = all_changes
        .iter()
        .filter(|e| e.delta > 0)
        .cloned()
        .collect();
    risers.sort_by(|a, b| {
        b.delta
            .cmp(&a.delta)
            .then(b.new_overall.cmp(&a.new_overall))
            .then(
                b.new_market_value
                    .saturating_sub(b.old_market_value)
                    .cmp(&a.new_market_value.saturating_sub(a.old_market_value)),
            )
            .then(a.player_id.cmp(&b.player_id))
    });

    let mut fallers: Vec<DevelopmentEntry> = all_changes
        .iter()
        .filter(|e| e.delta < 0)
        .cloned()
        .collect();
    fallers.sort_by(|a, b| {
        a.delta
            .cmp(&b.delta)
            .then(b.old_overall.cmp(&a.old_overall))
            .then(
                b.old_market_value
                    .saturating_sub(b.new_market_value)
                    .cmp(&a.old_market_value.saturating_sub(a.new_market_value)),
            )
            .then(a.player_id.cmp(&b.player_id))
    });

    let top_risers: Vec<DevelopmentEntry> = risers.iter().take(30).cloned().collect();
    let top_fallers: Vec<DevelopmentEntry> = fallers.iter().take(30).cloned().collect();

    // Pro Liga Top-12 Aufsteiger + Top-12 Absteiger sichern, damit der Liga-Filter im Frontend
    // für jede aktive Liga aussagekräftige Ergebnisse hat, ohne den Spielstand aufzublähen.
    let mut seen_ids: HashSet<PlayerId> = HashSet::new();
    let mut entries: Vec<DevelopmentEntry> = Vec::new();
    let mut push_unique = |e: &DevelopmentEntry| {
        if seen_ids.insert(e.player_id) {
            entries.push(e.clone());
        }
    };

    for e in &top_risers {
        push_unique(e);
    }
    for e in &top_fallers {
        push_unique(e);
    }

    let mut per_league_risers: HashMap<&str, usize> = HashMap::new();
    for e in &risers {
        let c = per_league_risers.entry(e.league_id.as_str()).or_insert(0);
        if *c < 12 {
            *c += 1;
            push_unique(e);
        }
    }
    let mut per_league_fallers: HashMap<&str, usize> = HashMap::new();
    for e in &fallers {
        let c = per_league_fallers.entry(e.league_id.as_str()).or_insert(0);
        if *c < 12 {
            *c += 1;
            push_unique(e);
        }
    }

    let mut by_league: Vec<LeagueDevelopmentSummary> = league_counts
        .into_iter()
        .map(
            |(league_id, (league_name, imp, dec, unc))| LeagueDevelopmentSummary {
                league_id,
                league_name,
                improved_count: imp,
                declined_count: dec,
                unchanged_count: unc,
            },
        )
        .collect();
    by_league.sort_by(|a, b| a.league_name.cmp(&b.league_name));

    DevelopmentReport {
        id,
        phase,
        phase_label: phase.label_de().to_string(),
        season_year,
        season_label,
        trigger_step,
        total_evaluated,
        improved_count,
        declined_count,
        unchanged_count,
        top_risers,
        top_fallers,
        entries,
        by_league,
    }
}

/// Führt das einmalige **Winter-Werteupdate** (Winterpause / Jahreswechsel) auf allen Vereinen
/// im laufenden Spielstand aus und speichert den `DevelopmentReport` im `GameState`.
pub fn apply_winter_development(state: &mut GameState, trigger_step: u16) -> DevelopmentReport {
    let empty = HashSet::new();
    let ctx_map = build_context(state, &empty, &empty, &empty, &empty);
    let season_year = state.season_year;
    let season_label = state.season_label();
    let seed = state.seed;

    let mut total_evaluated = 0usize;
    let mut all_changes: Vec<DevelopmentEntry> = Vec::new();
    let mut league_counts: HashMap<LeagueId, (String, usize, usize, usize)> = HashMap::new();

    for league in &mut state.leagues {
        let entry = league_counts
            .entry(league.id.clone())
            .or_insert_with(|| (league.name.clone(), 0, 0, 0));
        for club in &mut league.clubs {
            let Some(cctx) = ctx_map.clubs.get(&club.id) else {
                continue;
            };
            for player in &mut club.players {
                total_evaluated += 1;
                match evaluate_and_apply_player(
                    player,
                    cctx,
                    DevelopmentPhase::Winter,
                    season_year,
                    &season_label,
                    seed,
                ) {
                    Some(dev) => {
                        if dev.delta > 0 {
                            entry.1 += 1;
                        } else if dev.delta < 0 {
                            entry.2 += 1;
                        }
                        all_changes.push(dev);
                    }
                    None => {
                        entry.3 += 1;
                    }
                }
            }
            // Vereinsstärke sanft an die Top-14 angleichen.
            refresh_club_strength(club);
        }
    }

    for club in &mut state.external_clubs {
        let Some(cctx) = ctx_map.clubs.get(&club.id) else {
            continue;
        };
        for player in &mut club.players {
            total_evaluated += 1;
            if let Some(dev) = evaluate_and_apply_player(
                player,
                cctx,
                DevelopmentPhase::Winter,
                season_year,
                &season_label,
                seed,
            ) {
                all_changes.push(dev);
            }
        }
        refresh_club_strength(club);
    }

    state.development_report_seq = state.development_report_seq.saturating_add(1);
    let report = finalize_report(
        state.development_report_seq,
        DevelopmentPhase::Winter,
        season_year,
        season_label,
        trigger_step,
        total_evaluated,
        all_changes,
        league_counts,
    );
    state.winter_update_done = true;
    state.last_development_report = Some(report.clone());
    report
}

/// Gleicht die Vereinsstärke sanft an die Top-14 des Kaders an.
pub(crate) fn refresh_club_strength(club: &mut Club) {
    if club.players.is_empty() {
        return;
    }
    let mut overalls: Vec<u8> = club.players.iter().map(|p| p.overall).collect();
    overalls.sort_unstable_by(|a, b| b.cmp(a));
    let take = overalls.len().min(14);
    let avg = overalls[..take].iter().map(|&x| x as f64).sum::<f64>() / take as f64;
    club.strength = avg.round().clamp(40.0, 95.0) as u8;
}

/// Prüft, ob ein Kalenderschritt ein Datum besitzt, das im Vergleich zum vorherigen Schritt
/// den Jahreswechsel markiert (Hilfsfunktion für Diagnostik/Tests).
#[allow(dead_code)]
pub(crate) fn step_day_number(date: Option<&str>) -> Option<i64> {
    date.and_then(competition::day_number)
}
