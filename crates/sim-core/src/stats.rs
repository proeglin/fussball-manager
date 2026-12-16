//! Statistik-Center: Lese-Aggregation über abgeschlossene Spiele (Spieler- & Team-Statistiken).
use crate::model::*;
use crate::state::GameState;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Serialize)]
pub struct HighlightMatch {
    pub match_id: MatchId,
    pub competition_id: String,
    pub competition_name: String,
    pub matchday: u16,
    pub round_name: Option<String>,
    pub home_id: ClubId,
    pub home_name: String,
    pub away_id: ClubId,
    pub away_name: String,
    pub home_goals: u8,
    pub away_goals: u8,
    pub total_goals: u16,
}

#[derive(Clone, Debug, Serialize)]
pub struct StatsSummary {
    pub matches_played: u32,
    pub total_goals: u32,
    pub avg_goals_per_match: f64,
    pub avg_chances_per_match: f64,
    pub total_yellow_cards: u32,
    pub total_red_cards: u32,
    pub highest_scoring_match: Option<HighlightMatch>,
}

#[derive(Clone, Debug, Serialize)]
pub struct PlayerStatRow {
    pub player_id: PlayerId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_id: Option<String>,
    pub player_name: String,
    pub club_id: ClubId,
    pub club_name: String,
    pub position: Position,
    pub strength: u8,
    pub appearances: u16,
    pub goals: u16,
    pub penalties: u16,
    pub assists: u16,
    pub scorer_points: u16,
    pub yellow_cards: u16,
    pub red_cards: u16,
    pub card_points: u16,
    pub duels_won: u16,
    pub duels_total: u16,
    pub duel_win_pct: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub injury: Option<InjuryStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suspension: Option<SuspensionStatus>,
    pub league_yellow_cards: u16,
}

#[derive(Clone, Debug, Serialize)]
pub struct TeamStatRow {
    pub club_id: ClubId,
    pub club_name: String,
    pub matches_played: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub chances_for: u32,
    pub chances_against: u32,
    pub avg_chances_for: f64,
    pub conversion_pct: f64,
    pub duels_won: u32,
    pub duels_total: u32,
    pub duel_win_pct: f64,
    pub yellow_cards: u16,
    pub red_cards: u16,
    pub fairplay_points: u16,
}

#[derive(Clone, Debug, Serialize)]
pub struct StatsCenterView {
    pub competition_id: String,
    pub competition_name: String,
    /// `true`, wenn auf einen einzelnen Wettbewerb gefiltert wird.
    /// Tore, Elfmeter, Vorlagen und Karten stammen stets exakt aus den Spielereignissen des Filters;
    /// Einsätze und Zweikämpfe einzelner Spieler sind saisonübergreifend auf `Player.stats` gespeichert.
    pub is_filtered: bool,
    /// Dynamische Mindestanzahl Zweikämpfe für die Zweikampf-Rangliste.
    pub duel_min_threshold: u16,
    pub summary: StatsSummary,
    pub scorers: Vec<PlayerStatRow>,
    pub goals: Vec<PlayerStatRow>,
    pub assists: Vec<PlayerStatRow>,
    pub duels: Vec<PlayerStatRow>,
    pub cards: Vec<PlayerStatRow>,
    pub teams: Vec<TeamStatRow>,
}

#[derive(Default)]
struct EventPlayerAcc {
    goals: u16,
    penalties: u16,
    assists: u16,
    yellow_cards: u16,
    red_cards: u16,
}

#[derive(Default)]
struct TeamAcc {
    matches_played: u16,
    matches_with_stats: u16,
    goals_for: u16,
    goals_against: u16,
    goals_for_with_stats: u32,
    chances_for: u32,
    chances_against: u32,
    duels_won: u32,
    duels_total: u32,
    yellow_cards: u16,
    red_cards: u16,
}

fn round1(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    (v * 100.0).round() / 100.0
}

fn pct(num: u32, den: u32) -> f64 {
    if den == 0 {
        0.0
    } else {
        round1(((num as f64 / den as f64) * 100.0).clamp(0.0, 100.0))
    }
}

/// Aggregiert Wettbewerbs-KPIs, Spieler-Ranglisten und Team-Statistiken für `"all"`/`None`
/// oder eine konkrete Liga- bzw. Pokal-ID.
pub fn stats_center(
    state: &GameState,
    competition_id: Option<&str>,
) -> Result<StatsCenterView, String> {
    let filter_id = match competition_id {
        None | Some("") | Some("all") => None,
        Some(id) => Some(id),
    };

    let (comp_id_out, comp_name_out, is_filtered) = match filter_id {
        None => ("all".to_string(), "Alle Wettbewerbe".to_string(), false),
        Some(id) => {
            if let Some(l) = state.league(id) {
                (l.id.clone(), l.name.clone(), true)
            } else if let Some(c) = state.competition(id) {
                (c.id.clone(), c.name.clone(), true)
            } else if let Some(t) = state.postseason_tie(id) {
                (t.id.clone(), t.name.clone(), true)
            } else {
                return Err(format!("Wettbewerb '{id}' nicht gefunden"));
            }
        }
    };

    let comp_names: HashMap<&str, &str> = state
        .leagues
        .iter()
        .map(|l| (l.id.as_str(), l.name.as_str()))
        .chain(
            state
                .competitions
                .iter()
                .map(|c| (c.id.as_str(), c.name.as_str())),
        )
        .chain(
            state
                .postseason
                .iter()
                .map(|t| (t.id.as_str(), t.name.as_str())),
        )
        .collect();

    let club_name = |id: ClubId| -> String {
        state
            .club_any(id)
            .map_or_else(|| format!("#{id}"), |c| c.name.clone())
    };

    let played_matches: Vec<&Match> = state
        .leagues
        .iter()
        .flat_map(|l| l.fixtures.iter())
        .chain(state.competitions.iter().flat_map(|c| c.fixtures.iter()))
        .chain(state.postseason.iter().flat_map(|t| t.fixtures.iter()))
        .filter(|m| m.status == MatchStatus::Played)
        .filter(|m| filter_id.map_or(true, |id| m.league_id == id))
        .collect();

    let mut matches_played = 0u32;
    let mut matches_with_stats = 0u32;
    let mut total_goals = 0u32;
    let mut total_chances = 0u32;
    let mut total_yellow_cards = 0u32;
    let mut total_red_cards = 0u32;
    let mut highest_match: Option<(u16, u16, MatchId, &Match)> = None;

    let mut player_events: HashMap<PlayerId, EventPlayerAcc> = HashMap::new();
    let mut team_accs: HashMap<ClubId, TeamAcc> = HashMap::new();
    let mut active_clubs: HashSet<ClubId> = HashSet::new();

    for m in &played_matches {
        matches_played += 1;
        let hg = m.home_goals as u16;
        let ag = m.away_goals as u16;
        let m_goals = hg + ag;
        total_goals += m_goals as u32;

        active_clubs.insert(m.home);
        active_clubs.insert(m.away);

        let better = match highest_match {
            None => true,
            Some((best_goals, best_step, best_id, _)) => {
                m_goals > best_goals
                    || (m_goals == best_goals
                        && (m.step > best_step || (m.step == best_step && m.id < best_id)))
            }
        };
        if better {
            highest_match = Some((m_goals, m.step, m.id, *m));
        }

        {
            let h = team_accs.entry(m.home).or_default();
            h.matches_played += 1;
            h.goals_for += hg;
            h.goals_against += ag;
        }
        {
            let a = team_accs.entry(m.away).or_default();
            a.matches_played += 1;
            a.goals_for += ag;
            a.goals_against += hg;
        }

        if let Some(st) = &m.stats {
            matches_with_stats += 1;
            let hc = st.home_chances as u32;
            let ac = st.away_chances as u32;
            let hd = st.home_duels_won as u32;
            let ad = st.away_duels_won as u32;
            let td = hd + ad;
            total_chances += hc + ac;

            {
                let h = team_accs.entry(m.home).or_default();
                h.matches_with_stats += 1;
                h.goals_for_with_stats += hg as u32;
                h.chances_for += hc;
                h.chances_against += ac;
                h.duels_won += hd;
                h.duels_total += td;
            }
            {
                let a = team_accs.entry(m.away).or_default();
                a.matches_with_stats += 1;
                a.goals_for_with_stats += ag as u32;
                a.chances_for += ac;
                a.chances_against += hc;
                a.duels_won += ad;
                a.duels_total += td;
            }
        }

        for e in &m.events {
            match &e.kind {
                EventKind::Goal {
                    scorer,
                    assist,
                    penalty,
                    own_goal,
                } => {
                    if !own_goal {
                        let acc = player_events.entry(*scorer).or_default();
                        acc.goals = acc.goals.saturating_add(1);
                        if *penalty {
                            acc.penalties = acc.penalties.saturating_add(1);
                        }
                        if let Some(a) = assist {
                            player_events.entry(*a).or_default().assists += 1;
                        }
                    }
                }
                EventKind::YellowCard { player } => {
                    total_yellow_cards += 1;
                    player_events.entry(*player).or_default().yellow_cards += 1;
                    if let Some(t) = team_accs.get_mut(&e.club_id) {
                        t.yellow_cards = t.yellow_cards.saturating_add(1);
                    }
                }
                EventKind::RedCard { player } => {
                    total_red_cards += 1;
                    player_events.entry(*player).or_default().red_cards += 1;
                    if let Some(t) = team_accs.get_mut(&e.club_id) {
                        t.red_cards = t.red_cards.saturating_add(1);
                    }
                }
                _ => {}
            }
        }
    }

    let highest_scoring_match = highest_match.map(|(m_goals, _, _, m)| {
        let round_name = state
            .competition(&m.league_id)
            .and_then(|c| c.rounds.get(m.matchday as usize - 1))
            .map(|r| r.name.clone());
        HighlightMatch {
            match_id: m.id,
            competition_id: m.league_id.clone(),
            competition_name: comp_names
                .get(m.league_id.as_str())
                .copied()
                .unwrap_or(&m.league_id)
                .to_string(),
            matchday: m.matchday,
            round_name,
            home_id: m.home,
            home_name: club_name(m.home),
            away_id: m.away,
            away_name: club_name(m.away),
            home_goals: m.home_goals,
            away_goals: m.away_goals,
            total_goals: m_goals,
        }
    });

    let summary = StatsSummary {
        matches_played,
        total_goals,
        avg_goals_per_match: if matches_played == 0 {
            0.0
        } else {
            round2(total_goals as f64 / matches_played as f64)
        },
        avg_chances_per_match: if matches_with_stats == 0 {
            0.0
        } else {
            round1(total_chances as f64 / matches_with_stats as f64)
        },
        total_yellow_cards,
        total_red_cards,
        highest_scoring_match,
    };

    // Spielerzeilen aufbauen: bei 0 Spielen im Filter sauber leer.
    let mut all_rows: Vec<PlayerStatRow> = Vec::new();
    if matches_played > 0 {
        let mut candidate_players: HashSet<PlayerId> = player_events.keys().copied().collect();
        for cid in &active_clubs {
            if let Some(club) = state.club_any(*cid) {
                for p in &club.players {
                    if p.stats.appearances > 0 || p.stats.duels_total > 0 {
                        candidate_players.insert(p.id);
                    }
                }
            }
        }

        let mut sorted_ids: Vec<PlayerId> = candidate_players.into_iter().collect();
        sorted_ids.sort_unstable();

        for pid in sorted_ids {
            let Some((club, p)) = state.find_player(pid) else {
                continue;
            };
            let ev = player_events.get(&pid);
            let goals = ev.map_or(0, |e| e.goals);
            let penalties = ev.map_or(0, |e| e.penalties);
            let assists = ev.map_or(0, |e| e.assists);
            let yellow_cards = ev.map_or(0, |e| e.yellow_cards);
            let red_cards = ev.map_or(0, |e| e.red_cards);
            let scorer_points = goals.saturating_add(assists);
            let card_points = yellow_cards.saturating_add(red_cards.saturating_mul(3));
            let duels_won = p.stats.duels_won;
            let duels_total = p.stats.duels_total;
            let duel_win_pct = pct(duels_won as u32, duels_total as u32);

            all_rows.push(PlayerStatRow {
                player_id: p.id,
                api_id: p.api_id.clone(),
                player_name: p.name.clone(),
                club_id: club.id,
                club_name: club.name.clone(),
                position: p.position,
                strength: p.overall,
                appearances: p.stats.appearances,
                goals,
                penalties,
                assists,
                scorer_points,
                yellow_cards,
                red_cards,
                card_points,
                duels_won,
                duels_total,
                duel_win_pct,
                injury: p.injury.clone(),
                suspension: p.suspension.clone(),
                league_yellow_cards: p.league_yellow_cards,
            });
        }
    }

    let max_duels = all_rows.iter().map(|r| r.duels_total).max().unwrap_or(0);
    let duel_min_threshold = if max_duels == 0 {
        0
    } else {
        (max_duels / 2).min(15).max(5).min(max_duels)
    };

    let mut scorers: Vec<PlayerStatRow> = all_rows
        .iter()
        .filter(|r| r.scorer_points > 0)
        .cloned()
        .collect();
    scorers.sort_by(|a, b| {
        b.scorer_points
            .cmp(&a.scorer_points)
            .then(b.goals.cmp(&a.goals))
            .then(b.assists.cmp(&a.assists))
            .then(a.player_name.cmp(&b.player_name))
            .then(a.player_id.cmp(&b.player_id))
    });

    let mut goals: Vec<PlayerStatRow> = all_rows.iter().filter(|r| r.goals > 0).cloned().collect();
    goals.sort_by(|a, b| {
        b.goals
            .cmp(&a.goals)
            .then(b.assists.cmp(&a.assists))
            .then(a.penalties.cmp(&b.penalties))
            .then(a.player_name.cmp(&b.player_name))
            .then(a.player_id.cmp(&b.player_id))
    });

    let mut assists: Vec<PlayerStatRow> =
        all_rows.iter().filter(|r| r.assists > 0).cloned().collect();
    assists.sort_by(|a, b| {
        b.assists
            .cmp(&a.assists)
            .then(b.goals.cmp(&a.goals))
            .then(a.player_name.cmp(&b.player_name))
            .then(a.player_id.cmp(&b.player_id))
    });

    let mut duels: Vec<PlayerStatRow> = all_rows
        .iter()
        .filter(|r| r.duels_total > 0 && r.duels_total >= duel_min_threshold)
        .cloned()
        .collect();
    duels.sort_by(|a, b| {
        b.duel_win_pct
            .total_cmp(&a.duel_win_pct)
            .then(b.duels_won.cmp(&a.duels_won))
            .then(b.duels_total.cmp(&a.duels_total))
            .then(a.player_name.cmp(&b.player_name))
            .then(a.player_id.cmp(&b.player_id))
    });

    let mut cards: Vec<PlayerStatRow> = all_rows
        .iter()
        .filter(|r| r.card_points > 0)
        .cloned()
        .collect();
    cards.sort_by(|a, b| {
        b.card_points
            .cmp(&a.card_points)
            .then(b.red_cards.cmp(&a.red_cards))
            .then(b.yellow_cards.cmp(&a.yellow_cards))
            .then(a.player_name.cmp(&b.player_name))
            .then(a.player_id.cmp(&b.player_id))
    });

    let mut teams: Vec<TeamStatRow> = team_accs
        .into_iter()
        .filter(|(_, t)| t.matches_played > 0)
        .map(|(cid, t)| {
            let avg_chances_for = if t.matches_with_stats == 0 {
                0.0
            } else {
                round1(t.chances_for as f64 / t.matches_with_stats as f64)
            };
            let conversion_pct = pct(t.goals_for_with_stats, t.chances_for);
            let duel_win_pct = pct(t.duels_won, t.duels_total);
            let fairplay_points = t.yellow_cards.saturating_add(t.red_cards.saturating_mul(3));
            TeamStatRow {
                club_id: cid,
                club_name: club_name(cid),
                matches_played: t.matches_played,
                goals_for: t.goals_for,
                goals_against: t.goals_against,
                chances_for: t.chances_for,
                chances_against: t.chances_against,
                avg_chances_for,
                conversion_pct,
                duels_won: t.duels_won,
                duels_total: t.duels_total,
                duel_win_pct,
                yellow_cards: t.yellow_cards,
                red_cards: t.red_cards,
                fairplay_points,
            }
        })
        .collect();

    teams.sort_by(|a, b| {
        b.goals_for
            .cmp(&a.goals_for)
            .then(b.conversion_pct.total_cmp(&a.conversion_pct))
            .then(a.club_name.cmp(&b.club_name))
            .then(a.club_id.cmp(&b.club_id))
    });

    Ok(StatsCenterView {
        competition_id: comp_id_out,
        competition_name: comp_name_out,
        is_filtered,
        duel_min_threshold,
        summary,
        scorers,
        goals,
        assists,
        duels,
        cards,
        teams,
    })
}
