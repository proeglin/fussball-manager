//! Saisonabschluss, Auf- & Abstieg, Spieler-Entwicklung/Nachwuchs und Saisonwechsel.
use crate::competition::{self, civil_from_days, days_from_civil};
use crate::data::{self, market_value_for_club, new_match};
use crate::development::{
    self, ClubDevContext, DevelopmentEntry, DevelopmentPhase, DevelopmentReport,
};
use crate::finances;
use crate::model::*;
use crate::rng::Rng;
use crate::schedule;
use crate::state::GameState;
use crate::table::{self, TableRow};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Standard-Startjahr (Saison 2026/27).
pub const DEFAULT_SEASON_YEAR: u16 = 2026;

/// Rückwärtskompatibles Default-Startjahr für ältere v1-Spielstände ohne `season_year`.
pub(crate) fn legacy_default_season_year() -> u16 {
    2025
}

/// Formatiert ein Saison-Startjahr als Label (z. B. `2026` -> `"2026/27"`).
pub fn format_season_label(year: u16) -> String {
    format!("{year}/{:02}", (year + 1) % 100)
}

/// Liest das Startjahr aus einem Saison-Label (z. B. `"2026/27"` -> `Some(2026)`).
pub fn parse_season_year(label: &str) -> Option<u16> {
    let prefix = label.split('/').next()?.trim();
    if prefix.len() == 4 {
        prefix.parse::<u16>().ok()
    } else {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubSummary {
    pub club_id: ClubId,
    pub club_name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopScorerSummary {
    pub player_id: PlayerId,
    pub player_name: String,
    pub club_id: ClubId,
    pub club_name: String,
    pub goals: u16,
    pub assists: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeagueSeasonSummary {
    pub league_id: String,
    pub league_name: String,
    pub country: String,
    pub tier: u8,
    pub champion: ClubSummary,
    pub champion_points: u16,
    #[serde(default)]
    pub top_scorer: Option<TopScorerSummary>,
    #[serde(default)]
    pub promoted: Vec<ClubSummary>,
    #[serde(default)]
    pub relegated: Vec<ClubSummary>,
    /// TV- & Meisterprämie des Ligameisters zum Saisonabschluss.
    #[serde(default)]
    pub champion_season_bonus: u64,
    /// Gesamte TV- & Tabellenplatz-Ausschüttung dieser Liga zum Saisonabschluss.
    #[serde(default)]
    pub total_tv_payout: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CupSeasonSummary {
    pub competition_id: String,
    pub competition_name: String,
    pub country: String,
    pub winner: ClubSummary,
    #[serde(default)]
    pub runner_up: Option<ClubSummary>,
    pub final_score: String,
    #[serde(default)]
    pub decided_by_penalties: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromotionRelegationEntry {
    pub country: String,
    pub upper_league_id: String,
    pub upper_league_name: String,
    pub lower_league_id: String,
    pub lower_league_name: String,
    pub promoted: Vec<ClubSummary>,
    pub relegated: Vec<ClubSummary>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playoff_note: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeasonRolloverReport {
    pub retired_players: usize,
    pub youth_players_added: usize,
    pub players_improved: usize,
    pub players_declined: usize,
    pub clubs_promoted_relegated: usize,
    #[serde(default)]
    pub contracts_renewed: usize,
    #[serde(default)]
    pub contracts_expired: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeasonSummary {
    pub season_year: u16,
    pub season_label: String,
    pub leagues: Vec<LeagueSeasonSummary>,
    pub cups: Vec<CupSeasonSummary>,
    #[serde(default)]
    pub promotion_relegation: Vec<PromotionRelegationEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollover_report: Option<SeasonRolloverReport>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AdvanceSeasonResult {
    pub previous_season: String,
    pub new_season: String,
    pub new_season_year: u16,
    pub archived_summary: SeasonSummary,
    pub report: SeasonRolloverReport,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub development_report: Option<DevelopmentReport>,
}

/// Anzahl direkter Auf-/Absteiger je Ligen-Paar (Tier 1 <-> Tier 2).
pub fn promotion_relegation_spots(upper_id: &str, lower_id: &str) -> usize {
    match (upper_id, lower_id) {
        ("bundesliga", "bundesliga2") => 2,
        ("premier-league", "championship") => 3,
        ("laliga", "laliga2") => 3,
        ("serie-a", "serie-b") => 3,
        _ => 2,
    }
}

struct LeaguePair {
    upper_idx: usize,
    lower_idx: usize,
    spots: usize,
}

pub(crate) struct PostseasonSpec {
    pub id: String,
    pub name: String,
    pub country: String,
    pub upper_league_id: LeagueId,
    pub lower_league_id: LeagueId,
    pub kind: PostseasonKind,
    pub participants: Vec<ClubId>,
}

/// Bestimmt alle Postseason-Serien (Relegation / Aufstiegs-Playoffs) für aktive 1./2.-Liga-Paare.
pub(crate) fn collect_postseason_specs(leagues: &[League]) -> Vec<PostseasonSpec> {
    let pairs = find_league_pairs(leagues);
    let mut specs = Vec::new();
    for p in pairs {
        let upper = &leagues[p.upper_idx];
        let lower = &leagues[p.lower_idx];
        let upper_table = table::compute_table(upper);
        let lower_table = table::compute_table(lower);

        match (upper.id.as_str(), lower.id.as_str()) {
            ("bundesliga", "bundesliga2") => {
                if upper_table.len() >= 4 && lower_table.len() >= 3 {
                    let upper_16 = upper_table[upper_table.len() - 3].club_id;
                    let lower_3 = lower_table[2].club_id;
                    specs.push(PostseasonSpec {
                        id: "relegation-bundesliga".into(),
                        name: "Bundesliga-Relegation".into(),
                        country: upper.country.clone(),
                        upper_league_id: upper.id.clone(),
                        lower_league_id: lower.id.clone(),
                        kind: PostseasonKind::RelegationTwoLegged,
                        participants: vec![upper_16, lower_3],
                    });
                }
            }
            ("premier-league", "championship") => {
                if upper_table.len() >= 4 && lower_table.len() >= 6 {
                    specs.push(PostseasonSpec {
                        id: "playoffs-championship".into(),
                        name: "Championship-Playoffs".into(),
                        country: upper.country.clone(),
                        upper_league_id: upper.id.clone(),
                        lower_league_id: lower.id.clone(),
                        kind: PostseasonKind::PromotionPlayoffs,
                        participants: lower_table[2..6].iter().map(|r| r.club_id).collect(),
                    });
                }
            }
            ("laliga", "laliga2") => {
                if upper_table.len() >= 4 && lower_table.len() >= 6 {
                    specs.push(PostseasonSpec {
                        id: "playoffs-laliga2".into(),
                        name: "LaLiga-2-Playoffs".into(),
                        country: upper.country.clone(),
                        upper_league_id: upper.id.clone(),
                        lower_league_id: lower.id.clone(),
                        kind: PostseasonKind::PromotionPlayoffs,
                        participants: lower_table[2..6].iter().map(|r| r.club_id).collect(),
                    });
                }
            }
            ("serie-a", "serie-b") => {
                if upper_table.len() >= 4 && lower_table.len() >= 6 {
                    specs.push(PostseasonSpec {
                        id: "playoffs-serie-b".into(),
                        name: "Serie-B-Playoffs".into(),
                        country: upper.country.clone(),
                        upper_league_id: upper.id.clone(),
                        lower_league_id: lower.id.clone(),
                        kind: PostseasonKind::PromotionPlayoffs,
                        participants: lower_table[2..6].iter().map(|r| r.club_id).collect(),
                    });
                }
            }
            _ => {}
        }
    }
    specs
}

fn find_league_pairs(leagues: &[League]) -> Vec<LeaguePair> {
    let mut pairs = Vec::new();
    for (ui, upper) in leagues.iter().enumerate() {
        if upper.tier != 1 {
            continue;
        }
        if let Some((li, lower)) = leagues
            .iter()
            .enumerate()
            .find(|(_, l)| l.tier == 2 && l.country == upper.country)
        {
            let max_possible = upper.clubs.len().min(lower.clubs.len()) / 2;
            let spots = promotion_relegation_spots(&upper.id, &lower.id).min(max_possible);
            if spots > 0 {
                pairs.push(LeaguePair {
                    upper_idx: ui,
                    lower_idx: li,
                    spots,
                });
            }
        }
    }
    pairs
}

fn build_cup_summary(state: &GameState, comp: &Competition) -> Option<CupSeasonSummary> {
    let last_round = comp.rounds.last()?;
    let final_match = comp
        .fixtures
        .iter()
        .find(|m| m.matchday == last_round.number && m.status == MatchStatus::Played)?;
    let winner_id = final_match.winner.unwrap_or_else(|| {
        if final_match.home_goals >= final_match.away_goals {
            final_match.home
        } else {
            final_match.away
        }
    });
    let runner_up_id = if winner_id == final_match.home {
        final_match.away
    } else {
        final_match.home
    };
    let winner_name = state
        .club_any(winner_id)
        .map_or_else(String::new, |c| c.name.clone());
    let runner_up_name = state
        .club_any(runner_up_id)
        .map_or_else(String::new, |c| c.name.clone());
    let (wg, rg) = if winner_id == final_match.home {
        (final_match.home_goals, final_match.away_goals)
    } else {
        (final_match.away_goals, final_match.home_goals)
    };
    let decided_by_penalties = wg == rg;
    let final_score = if decided_by_penalties {
        format!("{wg}:{rg} n. E.")
    } else {
        format!("{wg}:{rg}")
    };
    Some(CupSeasonSummary {
        competition_id: comp.id.clone(),
        competition_name: comp.name.clone(),
        country: comp.country.clone(),
        winner: ClubSummary {
            club_id: winner_id,
            club_name: winner_name,
        },
        runner_up: Some(ClubSummary {
            club_id: runner_up_id,
            club_name: runner_up_name,
        }),
        final_score,
        decided_by_penalties,
    })
}

/// Erstellt die Zusammenfassung der abgeschlossenen Saison (Meister, Torschützenkönige, Pokalsieger, Auf-/Abstieg).
pub fn build_season_summary(state: &GameState) -> Result<SeasonSummary, String> {
    if !state.season_over() {
        return Err("Die aktuelle Saison ist noch nicht abgeschlossen.".into());
    }

    let tables: Vec<Vec<TableRow>> = state.leagues.iter().map(table::compute_table).collect();
    let pairs = find_league_pairs(&state.leagues);

    let mut promoted_by_league: HashMap<usize, Vec<ClubSummary>> = HashMap::new();
    let mut relegated_by_league: HashMap<usize, Vec<ClubSummary>> = HashMap::new();
    let mut promotion_relegation = Vec::new();

    for p in &pairs {
        let upper = &state.leagues[p.upper_idx];
        let lower = &state.leagues[p.lower_idx];
        let upper_table = &tables[p.upper_idx];
        let lower_table = &tables[p.lower_idx];

        let club_summary = |cid: ClubId| ClubSummary {
            club_id: cid,
            club_name: state
                .club_any(cid)
                .map_or_else(String::new, |c| c.name.clone()),
        };

        let matching_tie = state
            .postseason
            .iter()
            .find(|t| t.upper_league_id == upper.id && t.lower_league_id == lower.id);

        let (relegated, promoted, playoff_note) = match matching_tie {
            Some(tie) if tie.kind == PostseasonKind::RelegationTwoLegged => {
                // Direkt: Plätze 17–18 ab, Plätze 1–2 auf; Relegation: 16. vs. 3.
                let mut rel: Vec<ClubSummary> = upper_table
                    .iter()
                    .rev()
                    .take(2)
                    .rev()
                    .map(|r| ClubSummary {
                        club_id: r.club_id,
                        club_name: r.club_name.clone(),
                    })
                    .collect();
                let mut pro: Vec<ClubSummary> = lower_table
                    .iter()
                    .take(2)
                    .map(|r| ClubSummary {
                        club_id: r.club_id,
                        club_name: r.club_name.clone(),
                    })
                    .collect();

                let mut note = None;
                let leg1 = tie
                    .fixtures
                    .iter()
                    .find(|m| m.matchday == 1 && m.status == MatchStatus::Played);
                let leg2 = tie
                    .fixtures
                    .iter()
                    .find(|m| m.matchday == 2 && m.status == MatchStatus::Played);
                if let (Some(l1), Some(l2)) = (leg1, leg2) {
                    let upper_16 = tie.participants[0];
                    let lower_3 = tie.participants[1];
                    let upper_agg = l1.home_goals as u16 + l2.away_goals as u16;
                    let lower_agg = l1.away_goals as u16 + l2.home_goals as u16;
                    let penalties = upper_agg == lower_agg;
                    let winner_id = l2.winner.unwrap_or(if lower_agg > upper_agg {
                        lower_3
                    } else {
                        upper_16
                    });
                    let u_sum = club_summary(upper_16);
                    let l_sum = club_summary(lower_3);
                    let pen_txt = if penalties { " n. E." } else { "" };
                    if winner_id == lower_3 {
                        rel.insert(0, u_sum.clone());
                        pro.push(l_sum.clone());
                        note = Some(format!(
                            "Relegation gewonnen (Aufstieg): {} – {} {}:{} ges.{}",
                            l_sum.club_name, u_sum.club_name, lower_agg, upper_agg, pen_txt
                        ));
                    } else {
                        note = Some(format!(
                            "Relegation gewonnen (Klassenerhalt): {} – {} {}:{} ges.{}",
                            u_sum.club_name, l_sum.club_name, upper_agg, lower_agg, pen_txt
                        ));
                    }
                }
                (rel, pro, note)
            }
            Some(tie) if tie.kind == PostseasonKind::PromotionPlayoffs => {
                // Direkt: Plätze 18–20 ab (3), Plätze 1–2 auf (2) + Playoff-Sieger (1) = 3.
                let rel: Vec<ClubSummary> = upper_table
                    .iter()
                    .rev()
                    .take(p.spots)
                    .rev()
                    .map(|r| ClubSummary {
                        club_id: r.club_id,
                        club_name: r.club_name.clone(),
                    })
                    .collect();
                let mut pro: Vec<ClubSummary> = lower_table
                    .iter()
                    .take(2)
                    .map(|r| ClubSummary {
                        club_id: r.club_id,
                        club_name: r.club_name.clone(),
                    })
                    .collect();
                let mut note = None;
                if let Some(fin) = tie
                    .fixtures
                    .iter()
                    .find(|m| m.matchday == 2 && m.status == MatchStatus::Played)
                {
                    let winner_id = fin.winner.unwrap_or_else(|| {
                        if fin.home_goals >= fin.away_goals {
                            fin.home
                        } else {
                            fin.away
                        }
                    });
                    let loser_id = if winner_id == fin.home {
                        fin.away
                    } else {
                        fin.home
                    };
                    let (wg, lg) = if winner_id == fin.home {
                        (fin.home_goals, fin.away_goals)
                    } else {
                        (fin.away_goals, fin.home_goals)
                    };
                    let pen_txt = if wg == lg { " n. E." } else { "" };
                    let w_sum = club_summary(winner_id);
                    let l_sum = club_summary(loser_id);
                    if !pro.iter().any(|c| c.club_id == winner_id) {
                        pro.push(w_sum.clone());
                    }
                    note = Some(format!(
                        "Playoff-Sieger: {} ({}:{}{} vs. {})",
                        w_sum.club_name, wg, lg, pen_txt, l_sum.club_name
                    ));
                }
                (rel, pro, note)
            }
            _ => {
                // Fallback (z. B. älterer v1-Save ohne Postseason): direkte Plätze.
                let rel: Vec<ClubSummary> = upper_table
                    .iter()
                    .rev()
                    .take(p.spots)
                    .rev()
                    .map(|r| ClubSummary {
                        club_id: r.club_id,
                        club_name: r.club_name.clone(),
                    })
                    .collect();
                let pro: Vec<ClubSummary> = lower_table
                    .iter()
                    .take(p.spots)
                    .map(|r| ClubSummary {
                        club_id: r.club_id,
                        club_name: r.club_name.clone(),
                    })
                    .collect();
                (rel, pro, None)
            }
        };

        relegated_by_league.insert(p.upper_idx, relegated.clone());
        promoted_by_league.insert(p.lower_idx, promoted.clone());

        promotion_relegation.push(PromotionRelegationEntry {
            country: upper.country.clone(),
            upper_league_id: upper.id.clone(),
            upper_league_name: upper.name.clone(),
            lower_league_id: lower.id.clone(),
            lower_league_name: lower.name.clone(),
            promoted,
            relegated,
            playoff_note,
        });
    }

    let mut cups: Vec<CupSeasonSummary> = state
        .competitions
        .iter()
        .filter_map(|c| build_cup_summary(state, c))
        .collect();
    cups.sort_by(|a, b| {
        crate::competition::cup_order_index(&a.competition_id)
            .cmp(&crate::competition::cup_order_index(&b.competition_id))
            .then_with(|| a.competition_name.cmp(&b.competition_name))
    });

    let promoted_ids: HashSet<ClubId> = promotion_relegation
        .iter()
        .flat_map(|pr| pr.promoted.iter().map(|c| c.club_id))
        .collect();
    let (_, league_previews) = finances::compute_season_payouts(
        &state.leagues,
        &tables,
        &state.external_clubs,
        &promoted_ids,
        &cups,
    );

    let mut league_summaries = Vec::with_capacity(state.leagues.len());
    for (idx, league) in state.leagues.iter().enumerate() {
        let tbl = &tables[idx];
        let Some(first) = tbl.first() else {
            continue;
        };
        let top_scorer = table::top_scorers(state, league, 1)
            .into_iter()
            .next()
            .map(|s| TopScorerSummary {
                player_id: s.player_id,
                player_name: s.name,
                club_id: s.club_id,
                club_name: s.club_name,
                goals: s.goals,
                assists: s.assists,
            });
        let preview = league_previews.get(&league.id).copied().unwrap_or_default();
        league_summaries.push(LeagueSeasonSummary {
            league_id: league.id.clone(),
            league_name: league.name.clone(),
            country: league.country.clone(),
            tier: league.tier,
            champion: ClubSummary {
                club_id: first.club_id,
                club_name: first.club_name.clone(),
            },
            champion_points: first.points,
            top_scorer,
            promoted: promoted_by_league.remove(&idx).unwrap_or_default(),
            relegated: relegated_by_league.remove(&idx).unwrap_or_default(),
            champion_season_bonus: preview.champion_bonus,
            total_tv_payout: preview.total_tv_payout,
        });
    }

    Ok(SeasonSummary {
        season_year: state.season_year,
        season_label: state.season_label(),
        leagues: league_summaries,
        cups,
        promotion_relegation,
        rollover_report: None,
    })
}

/// Verschiebt ein ISO-Datum (`YYYY-MM-DD`) um `delta_years` Jahre (29. Feb -> 28. Feb).
fn shift_iso_date_years(date: &str, delta_years: i32) -> String {
    let parts: Vec<&str> = date.get(..10).unwrap_or(date).split('-').collect();
    if parts.len() != 3 {
        return date.to_string();
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        parts[0].parse::<i32>(),
        parts[1].parse::<u32>(),
        parts[2].parse::<u32>(),
    ) else {
        return date.to_string();
    };
    let ny = y + delta_years;
    let is_leap = (ny % 4 == 0 && ny % 100 != 0) || (ny % 400 == 0);
    let nd = if m == 2 && d == 29 && !is_leap { 28 } else { d };
    format!("{ny:04}-{m:02}-{nd:02}")
}

/// Verteilt `matchday_count` Spieltage realistisch zwischen August `year` und Mai `year + 1`.
fn generate_league_dates(season_year: u16, matchday_count: u16) -> Vec<String> {
    if matchday_count == 0 {
        return Vec::new();
    }
    let start_day = if matchday_count >= 42 {
        days_from_civil(season_year as i64, 8, 8)
    } else {
        days_from_civil(season_year as i64, 8, 15)
    };
    let end_day = days_from_civil(season_year as i64 + 1, 5, 22);
    if matchday_count == 1 {
        return vec![civil_from_days(start_day)];
    }
    let span = (end_day - start_day) as f64;
    let denom = (matchday_count - 1) as f64;
    let mut out = Vec::with_capacity(matchday_count as usize);
    let mut prev = i64::MIN;
    for k in 0..matchday_count {
        let mut d = start_day + ((k as f64 / denom) * span).round() as i64;
        if d <= prev {
            d = prev + 1;
        }
        prev = d;
        out.push(civil_from_days(d));
    }
    out
}

/// Prüft, ob ein Spieler nach dem Altern seine Karriere beendet.
fn should_retire(player: &Player, rng: &mut Rng) -> bool {
    let p = if player.position == Position::TW {
        match player.age {
            0..=37 => 0.0,
            38 => 0.15,
            39 => 0.30,
            40 => 0.50,
            41 => 0.75,
            _ => 1.0,
        }
    } else {
        match player.age {
            0..=35 => 0.0,
            36 => 0.20,
            37 => 0.35,
            38 => 0.55,
            39 => 0.75,
            _ => 1.0,
        }
    };
    p > 0.0 && (p >= 1.0 || rng.chance(p))
}

fn generate_youth_player(
    next_player_id: &mut PlayerId,
    pos: Position,
    club_strength: u8,
    league_tier: u8,
    new_season_year: u16,
    rng: &mut Rng,
) -> Player {
    *next_player_id += 1;
    let age = rng.range(17, 19) as u8;
    let overall = (club_strength as i32 - rng.range(8, 16)).clamp(42, 78) as u8;
    let name = data::generate_player_name(rng);
    let (first_name, last_name) = split_display_name(&name);
    let birth_year = new_season_year as i32 - age as i32;
    let birth_month = rng.range(1, 12);
    let birth_day = rng.range(1, 28);
    let contract_until = new_season_year.saturating_add(rng.range(4, 5) as u16);
    let attr_seed =
        (*next_player_id as u64).wrapping_mul(0x9e3779b97f4a7c15) ^ (new_season_year as u64);
    Player {
        id: *next_player_id,
        name,
        first_name,
        last_name,
        position: pos,
        age,
        birth_date: Some(format!("{birth_year:04}-{birth_month:02}-{birth_day:02}")),
        api_id: None,
        overall,
        market_value: market_value_for_club(overall, age, league_tier, club_strength),
        contract_until,
        attributes: PlayerAttributes::from_overall(pos, overall, attr_seed),
        stats: PlayerStats::default(),
        suspension: None,
        injury: None,
        league_yellow_cards: 0,
        last_development: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn update_club_squad_for_new_season(
    club: &mut Club,
    league_tier: u8,
    completed_season_year: u16,
    completed_season_label: &str,
    new_season_year: u16,
    state_seed: u64,
    club_dev_ctx: Option<&ClubDevContext>,
    next_player_id: &mut PlayerId,
    rng: &mut Rng,
    report: &mut SeasonRolloverReport,
    total_evaluated: &mut usize,
    all_dev_changes: &mut Vec<DevelopmentEntry>,
    league_counts: Option<&mut (String, usize, usize, usize)>,
) {
    let mut retired_positions: Vec<Position> = Vec::new();
    let mut kept_players: Vec<Player> = Vec::with_capacity(club.players.len());
    let mut league_counts = league_counts;

    let fallback_ctx = ClubDevContext {
        club_id: club.id,
        club_name: club.name.clone(),
        club_strength: club.strength,
        league_id: club.league_id.clone(),
        league_name: club.league_id.clone(),
        league_tier,
        league_avg_ovr: club.strength as f64,
        league_avg_ga_per_match: 1.35,
        matches_played: 0,
        goals_against: 0,
        clean_sheets: 0,
        team_overperformance: 0.0,
        is_champion: false,
        is_cup_winner: false,
        is_promoted: false,
        is_relegated: false,
    };
    let cctx = club_dev_ctx.unwrap_or(&fallback_ctx);

    for mut p in club.players.drain(..) {
        p.age = p.age.saturating_add(1);

        if should_retire(&p, rng) {
            retired_positions.push(p.position);
            report.retired_players += 1;
            continue;
        }

        // Saisonabschluss-Werteupdate exakt 1x (mit vollen Saisonstatistiken & neuem Alter),
        // integriert mit Attribut-, Gesamtstärke- und Marktwert-Kalibrierung.
        *total_evaluated += 1;
        match development::evaluate_and_apply_player(
            &mut p,
            cctx,
            DevelopmentPhase::SeasonEnd,
            completed_season_year,
            completed_season_label,
            state_seed,
        ) {
            Some(dev) => {
                if dev.delta > 0 {
                    report.players_improved += 1;
                    if let Some(lc) = league_counts.as_deref_mut() {
                        lc.1 += 1;
                    }
                } else if dev.delta < 0 {
                    report.players_declined += 1;
                    if let Some(lc) = league_counts.as_deref_mut() {
                        lc.2 += 1;
                    }
                }
                all_dev_changes.push(dev);
            }
            None => {
                if let Some(lc) = league_counts.as_deref_mut() {
                    lc.3 += 1;
                }
            }
        }

        // Saisonstatistiken, Karten & Ausfälle nach der Bewertung sauber für die neue Saison zurücksetzen.
        p.stats = PlayerStats::default();
        p.league_yellow_cards = 0;
        p.suspension = None;
        p.injury = None;

        // Auslaufende Verträge (`contract_until <= new_season_year`):
        // Großteil wird realistisch verlängert (+2 bis +4 Jahre je nach Alter),
        // vereinzelte Rand-/Veteranen-Verträge laufen auf `new_season_year` (ablösefrei!) aus.
        if p.contract_until <= new_season_year {
            let renew_prob = if p.overall + 3 >= club.strength && p.age <= 31 {
                0.92
            } else if p.age >= 33 || p.overall + 6 < club.strength {
                0.55
            } else {
                0.80
            };
            if rng.chance(renew_prob) {
                let ext: u16 = match p.age {
                    0..=25 => rng.range(3, 4) as u16,
                    26..=30 => rng.range(2, 4) as u16,
                    _ => 2,
                };
                p.contract_until = new_season_year.saturating_add(ext);
                report.contracts_renewed += 1;
            } else {
                p.contract_until = new_season_year;
                report.contracts_expired += 1;
            }
        }

        kept_players.push(p);
    }

    // Für jeden zurückgetretenen Spieler rückt ein Nachwuchsspieler auf derselben Position nach.
    for pos in retired_positions {
        kept_players.push(generate_youth_player(
            next_player_id,
            pos,
            club.strength,
            league_tier,
            new_season_year,
            rng,
        ));
        report.youth_players_added += 1;
    }

    // Sicherstellen, dass jeder Verein mindestens 2 Torhüter hat.
    let mut gk_count = kept_players
        .iter()
        .filter(|p| p.position == Position::TW)
        .count();
    while gk_count < 2 {
        kept_players.push(generate_youth_player(
            next_player_id,
            Position::TW,
            club.strength,
            league_tier,
            new_season_year,
            rng,
        ));
        report.youth_players_added += 1;
        gk_count += 1;
    }

    // Sicherstellen, dass der Kader spielfähig bleibt (mindestens 18 Spieler).
    let fill_cycle = [
        Position::IV,
        Position::DM,
        Position::ST,
        Position::LV,
        Position::OM,
        Position::LF,
        Position::RV,
        Position::RM,
        Position::RF,
        Position::LM,
    ];
    let mut fill_idx = 0usize;
    while kept_players.len() < 18 {
        let pos = fill_cycle[fill_idx % fill_cycle.len()];
        fill_idx += 1;
        kept_players.push(generate_youth_player(
            next_player_id,
            pos,
            club.strength,
            league_tier,
            new_season_year,
            rng,
        ));
        report.youth_players_added += 1;
    }

    club.players = kept_players;

    // Grundstärke des Vereins sanft an die Top-14 des aktuellen Kaders angleichen.
    if !club.players.is_empty() {
        let mut overalls: Vec<u8> = club.players.iter().map(|p| p.overall).collect();
        overalls.sort_unstable_by(|a, b| b.cmp(a));
        let take = overalls.len().min(14);
        let avg = overalls[..take].iter().map(|&x| x as f64).sum::<f64>() / take as f64;
        club.strength = avg.round().clamp(40.0, 95.0) as u8;
    }
}

/// Führt den vollständigen Saisonwechsel durch:
/// Prämien, Auf-/Abstieg, Spieler-Alterung/-Entwicklung/-Nachwuchs, Archivierung in `season_history`,
/// neue Berger-Spielpläne für alle Ligen, neue Pokale inkl. CL-Qualifikation und neuen Kalender.
pub fn advance_to_next_season(state: &mut GameState) -> Result<AdvanceSeasonResult, String> {
    if !state.season_over() {
        return Err("Die aktuelle Saison ist noch nicht abgeschlossen.".into());
    }

    let mut summary = build_season_summary(state)?;
    let previous_season = state.season_label();
    let new_season_year = state.season_year + 1;
    let new_season_label = format_season_label(new_season_year);

    // 1. Tabellen der abgeschlossenen Saison für TV-Prämien & CL-Qualifikation sichern (vor Liga-Tausch).
    let finished_tables: Vec<Vec<TableRow>> =
        state.leagues.iter().map(table::compute_table).collect();
    let finished_tier1_tables: Vec<(String, Vec<ClubId>)> = state
        .leagues
        .iter()
        .enumerate()
        .filter(|(_, l)| l.tier == 1)
        .map(|(idx, l)| {
            let ranked = finished_tables[idx].iter().map(|r| r.club_id).collect();
            (l.id.clone(), ranked)
        })
        .collect();

    // Pokalsieger vor dem Reset merken (für CL-Titelverteidiger & Boni).
    let prev_cup_champions: HashMap<String, ClubId> = state
        .competitions
        .iter()
        .filter_map(|c| c.champion().map(|cid| (c.id.clone(), cid)))
        .collect();

    // 2. Platzierungs- und erfolgsabhängige Saisonabschluss-Prämien (TV, Meister, Aufstieg, Pokal/Europa)
    //    sowie frischer Saisonstart der `season_finance`-Statistik.
    let champions: HashSet<ClubId> = summary.leagues.iter().map(|l| l.champion.club_id).collect();
    let cup_winners: HashSet<ClubId> = summary.cups.iter().map(|c| c.winner.club_id).collect();
    let promoted_ids: HashSet<ClubId> = summary
        .promotion_relegation
        .iter()
        .flat_map(|pr| pr.promoted.iter().map(|c| c.club_id))
        .collect();
    let relegated_ids: HashSet<ClubId> = summary
        .promotion_relegation
        .iter()
        .flat_map(|pr| pr.relegated.iter().map(|c| c.club_id))
        .collect();

    // Kontext für das Saisonabschluss-Werteupdate VOR Auf-/Abstieg & Stats-Reset einsammeln.
    let dev_ctx = development::build_context(
        state,
        &champions,
        &cup_winners,
        &promoted_ids,
        &relegated_ids,
    );

    let (payout_by_club, _) = finances::compute_season_payouts(
        &state.leagues,
        &finished_tables,
        &state.external_clubs,
        &promoted_ids,
        &summary.cups,
    );

    for club in state
        .leagues
        .iter_mut()
        .flat_map(|l| l.clubs.iter_mut())
        .chain(state.external_clubs.iter_mut())
    {
        let season_bonus = payout_by_club.get(&club.id).copied().unwrap_or(0);
        club.budget = club.budget.saturating_add(season_bonus);
        club.season_finance = ClubSeasonFinance {
            match_income: 0,
            operating_expenses: 0,
            season_bonus,
            transfer_net: 0,
        };
    }

    // 3. Auf- & Abstieg ausführen (Vereine zwischen Ober- und Unterliga tauschen).
    let mut report = SeasonRolloverReport::default();
    for entry in &summary.promotion_relegation {
        let Some(upper_idx) = state
            .leagues
            .iter()
            .position(|l| l.id == entry.upper_league_id)
        else {
            continue;
        };
        let Some(lower_idx) = state
            .leagues
            .iter()
            .position(|l| l.id == entry.lower_league_id)
        else {
            continue;
        };
        let relegated_ids: HashSet<ClubId> = entry.relegated.iter().map(|c| c.club_id).collect();
        let promoted_ids: HashSet<ClubId> = entry.promoted.iter().map(|c| c.club_id).collect();

        let upper_id = state.leagues[upper_idx].id.clone();
        let lower_id = state.leagues[lower_idx].id.clone();

        let mut going_down = Vec::new();
        let mut staying_up = Vec::new();
        for mut c in state.leagues[upper_idx].clubs.drain(..) {
            if relegated_ids.contains(&c.id) {
                c.league_id = lower_id.clone();
                going_down.push(c);
            } else {
                staying_up.push(c);
            }
        }

        let mut going_up = Vec::new();
        let mut staying_down = Vec::new();
        for mut c in state.leagues[lower_idx].clubs.drain(..) {
            if promoted_ids.contains(&c.id) {
                c.league_id = upper_id.clone();
                going_up.push(c);
            } else {
                staying_down.push(c);
            }
        }

        report.clubs_promoted_relegated += going_up.len() + going_down.len();
        staying_up.extend(going_up);
        staying_down.extend(going_down);
        state.leagues[upper_idx].clubs = staying_up;
        state.leagues[lower_idx].clubs = staying_down;
    }

    // 4. Spieler altern (+1 Jahr), leistungsbasierte Saisonabschluss-Entwicklung, Stats/Sperren/Verletzungen resetten, Karriereenden & Nachwuchs.
    let mut next_player_id: PlayerId = state
        .leagues
        .iter()
        .flat_map(|l| l.clubs.iter())
        .chain(state.external_clubs.iter())
        .flat_map(|c| c.players.iter())
        .map(|p| p.id)
        .max()
        .unwrap_or(0);

    let completed_season_year = state.season_year;
    let state_seed = state.seed;
    let mut total_dev_evaluated = 0usize;
    let mut all_dev_changes: Vec<DevelopmentEntry> = Vec::new();
    let mut league_dev_counts: HashMap<LeagueId, (String, usize, usize, usize)> = HashMap::new();

    let mut rng = state.rng_mut().clone();
    for league in &mut state.leagues {
        let tier = league.tier;
        for club in &mut league.clubs {
            let cctx = dev_ctx.clubs.get(&club.id);
            let lc_key = cctx
                .map(|c| c.league_id.clone())
                .unwrap_or_else(|| league.id.clone());
            let lc_name = cctx
                .map(|c| c.league_name.clone())
                .unwrap_or_else(|| league.name.clone());
            let lc = league_dev_counts
                .entry(lc_key)
                .or_insert_with(|| (lc_name, 0, 0, 0));
            update_club_squad_for_new_season(
                club,
                tier,
                completed_season_year,
                &previous_season,
                new_season_year,
                state_seed,
                cctx,
                &mut next_player_id,
                &mut rng,
                &mut report,
                &mut total_dev_evaluated,
                &mut all_dev_changes,
                Some(lc),
            );
        }
    }
    for club in &mut state.external_clubs {
        let cctx = dev_ctx.clubs.get(&club.id);
        update_club_squad_for_new_season(
            club,
            1,
            completed_season_year,
            &previous_season,
            new_season_year,
            state_seed,
            cctx,
            &mut next_player_id,
            &mut rng,
            &mut report,
            &mut total_dev_evaluated,
            &mut all_dev_changes,
            None,
        );
    }

    state.development_report_seq = state.development_report_seq.saturating_add(1);
    let dev_report = development::finalize_report(
        state.development_report_seq,
        DevelopmentPhase::SeasonEnd,
        completed_season_year,
        previous_season.clone(),
        0,
        total_dev_evaluated,
        all_dev_changes,
        league_dev_counts,
    );
    state.last_development_report = Some(dev_report.clone());
    state.winter_update_done = false;

    // 5. Abgeschlossene Saison inkl. Rollover-Bericht in der Chronik archivieren.
    summary.rollover_report = Some(report.clone());
    state.season_history.push(summary.clone());

    // 6. Neue Spielpläne (Berger / Kreismethode) für alle aktiven Ligen erzeugen.
    let mut next_match_id: MatchId = 0;
    for league in &mut state.leagues {
        league.season = new_season_label.clone();
        league.fixtures.clear();

        let mut order: Vec<ClubId> = league.clubs.iter().map(|c| c.id).collect();
        rng.shuffle(&mut order);
        let rounds = schedule::round_robin(&order);
        let matchday_count = rounds.len() as u16;
        let dates = generate_league_dates(new_season_year, matchday_count);

        for (i, pairs) in rounds.iter().enumerate() {
            let date = dates.get(i).cloned();
            for &(home, away) in pairs {
                next_match_id += 1;
                league.fixtures.push(new_match(
                    next_match_id,
                    &league.id,
                    i as u16 + 1,
                    home,
                    away,
                    date.clone(),
                ));
            }
        }
        league.matchday_count = matchday_count;
    }

    // Hilfs-Lookup: aktuelle Stärken aller Vereine.
    let club_strengths: HashMap<ClubId, u8> = state
        .leagues
        .iter()
        .flat_map(|l| l.clubs.iter())
        .chain(state.external_clubs.iter())
        .map(|c| (c.id, c.strength))
        .collect();

    // 7. Pokale, UEFA Champions League & UEFA Europa League für die neue Saison neu aufsetzen.
    // CL-Qualifikanten merken, damit die Europa League dynamisch die Plätze dahinter erhält.
    let cl_spots_for_league = |league_id: &str| -> usize {
        match league_id {
            "bundesliga" | "premier-league" | "laliga" | "serie-a" => 4,
            "ligue-1" => 3,
            "eredivisie" | "primeira-liga" | "super-lig" | "pro-league" => 2,
            "superliga"
            | "eliteserien"
            | "chance-liga"
            | "super-league-1"
            | "austrian-bundesliga"
            | "scottish-premiership"
            | "ekstraklasa" => 1,
            _ => 1,
        }
    };
    let el_spots_for_league = |league_id: &str| -> usize {
        match league_id {
            "bundesliga" | "premier-league" | "laliga" | "serie-a" => 2,
            "ligue-1" | "eredivisie" | "primeira-liga" | "super-lig" | "pro-league" => 2,
            "superliga"
            | "eliteserien"
            | "chance-liga"
            | "super-league-1"
            | "austrian-bundesliga"
            | "scottish-premiership"
            | "ekstraklasa" => 2,
            _ => 2,
        }
    };

    let mut cl_qualified_ids: HashSet<ClubId> = HashSet::new();

    // Reihenfolge sicherstellen: CL (oder andere Ligaphase-Wettbewerbe) vor Europa League.
    let mut comp_indices: Vec<usize> = (0..state.competitions.len()).collect();
    comp_indices.sort_by_key(|&i| {
        if state.competitions[i].id == "europa-league" {
            1u8
        } else {
            0u8
        }
    });

    for comp_idx in comp_indices {
        let comp = &mut state.competitions[comp_idx];
        comp.season = new_season_label.clone();
        comp.fixtures.clear();

        if comp.qualify > 0 {
            let is_el = comp.id == "europa-league";
            let target_count = comp.participants.len().max(comp.qualify as usize + 2);
            let mut qualified: Vec<ClubId> = Vec::new();
            let mut seen: HashSet<ClubId> = HashSet::new();

            let mut push_club = |cid: ClubId, allow_cl_overlap: bool| {
                if qualified.len() < target_count
                    && club_strengths.contains_key(&cid)
                    && (allow_cl_overlap || !cl_qualified_ids.contains(&cid))
                    && seen.insert(cid)
                {
                    qualified.push(cid);
                }
            };

            // Titelverteidiger zuerst (bei EL nur, falls nicht bereits für CL qualifiziert).
            if let Some(&title_holder) = prev_cup_champions.get(&comp.id) {
                push_club(title_holder, !is_el);
            }

            if is_el {
                // UEFA Europa League: Plätze direkt hinter den CL-Rängen jeder aktiven Top-Liga.
                for (lid, ranked) in &finished_tier1_tables {
                    let cl_n = cl_spots_for_league(lid);
                    let el_n = el_spots_for_league(lid);
                    for &cid in ranked.iter().skip(cl_n).take(el_n) {
                        push_club(cid, false);
                    }
                }
            } else {
                // UEFA Champions League: Top-Plätze jeder aktiven Top-Liga (Tier 1) der Vorsaison.
                for (lid, ranked) in &finished_tier1_tables {
                    let spots = cl_spots_for_league(lid);
                    for &cid in ranked.iter().take(spots) {
                        push_club(cid, true);
                    }
                }
            }

            // Europäische Externe (`league_id == "extern"`), nach Stärke absteigend.
            let mut euro_externals: Vec<(ClubId, u8)> = state
                .external_clubs
                .iter()
                .filter(|c| c.league_id == "extern")
                .map(|c| (c.id, c.strength))
                .collect();
            euro_externals.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            for (cid, _) in euro_externals {
                push_club(cid, !is_el);
            }

            // Weitere Externe (z. B. Top-Klubs aus nicht gewählten Top-Ligen), nach Stärke.
            let mut other_externals: Vec<(ClubId, u8)> = state
                .external_clubs
                .iter()
                .filter(|c| c.league_id != "extern")
                .map(|c| (c.id, c.strength))
                .collect();
            other_externals.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
            for (cid, _) in other_externals {
                push_club(cid, !is_el);
            }

            // Falls noch Plätze offen sind: nächste nicht-CL-Plätze der aktiven Top-Ligen.
            for (_, ranked) in &finished_tier1_tables {
                for &cid in ranked {
                    push_club(cid, !is_el);
                }
            }

            // Letzter Fallback (z. B. bei nur 1 sehr kleiner Liga + CL + EL): notfalls Überlappung zulassen.
            if is_el {
                for (_, ranked) in &finished_tier1_tables {
                    for &cid in ranked {
                        push_club(cid, true);
                    }
                }
                for ext in &state.external_clubs {
                    push_club(ext.id, true);
                }
            }

            // Gerade Teilnehmerzahl sicherstellen, falls möglich (für saubere Paarungen).
            if qualified.len() % 2 == 1 && qualified.len() > 2 {
                qualified.pop();
            }

            if !is_el {
                cl_qualified_ids.extend(qualified.iter().copied());
            }

            let lp_round_count = comp
                .rounds
                .iter()
                .filter(|r| r.phase == RoundPhase::LeaguePhase)
                .count();

            // Ligaphase-Spielplan per Kreismethode (erste `lp_round_count` Runden -> jeder spielt genau 1x pro Spieltag, kein Gegner doppelt).
            let mut shuffled = qualified.clone();
            rng.shuffle(&mut shuffled);
            let rr = schedule::round_robin(&shuffled);

            let mut new_rounds = Vec::with_capacity(comp.rounds.len());
            let mut lp_idx = 0usize;
            for r in &comp.rounds {
                let shifted_date = r.date.as_deref().map(|d| shift_iso_date_years(d, 1));
                if r.phase == RoundPhase::LeaguePhase {
                    let round_no = new_rounds.len() as u16 + 1;
                    if let Some(pairs) = rr.get(lp_idx) {
                        for &(home, away) in pairs {
                            next_match_id += 1;
                            comp.fixtures.push(new_match(
                                next_match_id,
                                &comp.id,
                                round_no,
                                home,
                                away,
                                shifted_date.clone(),
                            ));
                        }
                    }
                    lp_idx += 1;
                    new_rounds.push(Round {
                        number: round_no,
                        name: r.name.clone(),
                        date: shifted_date,
                        phase: RoundPhase::LeaguePhase,
                        step: 0,
                        survivors: 0,
                        generated: true,
                        byes: Vec::new(),
                    });
                } else {
                    let round_no = new_rounds.len() as u16 + 1;
                    new_rounds.push(Round {
                        number: round_no,
                        name: r.name.clone(),
                        date: shifted_date,
                        phase: RoundPhase::Knockout,
                        step: 0,
                        survivors: r.survivors,
                        generated: false,
                        byes: Vec::new(),
                    });
                }
            }

            // Falls weniger Qualifikanten als `comp.qualify`, Qualifikationsgrenze absichern.
            let _ = lp_round_count;
            comp.participants = qualified;
            comp.seeds = Vec::new();
            comp.rounds = new_rounds;
        } else {
            // Nationaler Pokal: alle aktuellen Vereine der aktiven Ligen dieses Landes
            // + externe Vereine, die zuvor im Pokal spielten (z. B. wenn nur 1 Liga des Landes aktiv ist).
            let mut participants: Vec<ClubId> = Vec::new();
            let mut seen: HashSet<ClubId> = HashSet::new();

            for league in state.leagues.iter().filter(|l| l.country == comp.country) {
                for club in &league.clubs {
                    if seen.insert(club.id) {
                        participants.push(club.id);
                    }
                }
            }
            let prev_set: HashSet<ClubId> = comp.participants.iter().copied().collect();
            for ext in &state.external_clubs {
                if prev_set.contains(&ext.id) && seen.insert(ext.id) {
                    participants.push(ext.id);
                }
            }
            if participants.len() < 2 {
                // Fallback: bisherige Teilnehmer behalten
                participants = comp
                    .participants
                    .iter()
                    .copied()
                    .filter(|id| club_strengths.contains_key(id))
                    .collect();
            }

            let mut seeded: Vec<(ClubId, u8)> = participants
                .iter()
                .map(|&id| (id, club_strengths.get(&id).copied().unwrap_or(50)))
                .collect();
            seeded.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));

            let mut alive = participants.len() as u16;
            let mut new_rounds = Vec::with_capacity(comp.rounds.len());
            for r in &comp.rounds {
                if alive <= r.survivors {
                    continue;
                }
                let m = (alive - r.survivors).min(alive / 2);
                alive -= m;
                new_rounds.push(Round {
                    number: new_rounds.len() as u16 + 1,
                    name: r.name.clone(),
                    date: r.date.as_deref().map(|d| shift_iso_date_years(d, 1)),
                    phase: RoundPhase::Knockout,
                    step: 0,
                    survivors: alive,
                    generated: false,
                    byes: Vec::new(),
                });
            }

            comp.participants = participants;
            comp.seeds = seeded.into_iter().map(|(id, _)| id).collect();
            comp.rounds = new_rounds;
        }
    }

    // 8. RNG zurückschreiben, Saisonjahr erhöhen, Postseason zurücksetzen, Kalender neu bauen und erste Pokalrunden auslosen.
    *state.rng_mut() = rng;
    state.season_year = new_season_year;
    state.postseason.clear();
    state.calendar = competition::build_calendar(&mut state.leagues, &mut state.competitions);
    state.current_matchday = 1;
    state.advance_competitions();

    Ok(AdvanceSeasonResult {
        previous_season,
        new_season: new_season_label,
        new_season_year,
        archived_summary: summary,
        report,
        development_report: Some(dev_report),
    })
}
