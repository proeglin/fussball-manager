//! Tabellenberechnung und Torschützenliste.
use crate::model::*;
use crate::state::GameState;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Clone, Debug, Serialize)]
pub struct TableRow {
    pub rank: u16,
    pub club_id: ClubId,
    pub club_name: String,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub goal_diff: i32,
    pub points: u16,
    /// Ausgang der letzten maximal 5 gespielten Ligaspiele chronologisch ('W' / 'U' / 'L').
    pub form: Vec<char>,
}

pub fn compute_table(league: &League) -> Vec<TableRow> {
    let clubs: Vec<(ClubId, String)> = league
        .clubs
        .iter()
        .map(|c| (c.id, c.name.clone()))
        .collect();
    table_for(&clubs, &league.fixtures)
}

/// Historische Liga-Tabelle exakt zum Stand nach Abschluss von Spieltag `max_matchday`.
pub fn compute_table_up_to_matchday(league: &League, max_matchday: u16) -> Vec<TableRow> {
    let clubs: Vec<(ClubId, String)> = league
        .clubs
        .iter()
        .map(|c| (c.id, c.name.clone()))
        .collect();
    let filtered: Vec<Match> = league
        .fixtures
        .iter()
        .filter(|m| m.status == MatchStatus::Played && m.matchday <= max_matchday)
        .cloned()
        .collect();
    table_for(&clubs, &filtered)
}

/// Tabelle aus beliebigen Vereinen und Spielen (Liga oder Ligaphase eines Europapokals).
pub fn table_for(clubs: &[(ClubId, String)], fixtures: &[Match]) -> Vec<TableRow> {
    let mut rows: Vec<TableRow> = clubs
        .iter()
        .map(|(id, name)| TableRow {
            rank: 0,
            club_id: *id,
            club_name: name.clone(),
            played: 0,
            won: 0,
            drawn: 0,
            lost: 0,
            goals_for: 0,
            goals_against: 0,
            goal_diff: 0,
            points: 0,
            form: Vec::new(),
        })
        .collect();
    let idx: HashMap<ClubId, usize> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| (r.club_id, i))
        .collect();

    let mut played: Vec<&Match> = fixtures
        .iter()
        .filter(|m| m.status == MatchStatus::Played)
        .collect();
    played.sort_by_key(|m| (m.step, m.matchday, m.id));

    for m in played {
        let (hg, ag) = (m.home_goals as u16, m.away_goals as u16);
        for (club, gf, ga) in [(m.home, hg, ag), (m.away, ag, hg)] {
            let r = &mut rows[idx[&club]];
            r.played += 1;
            r.goals_for += gf;
            r.goals_against += ga;
            match gf.cmp(&ga) {
                std::cmp::Ordering::Greater => {
                    r.won += 1;
                    r.points += 3;
                    r.form.push('W');
                }
                std::cmp::Ordering::Equal => {
                    r.drawn += 1;
                    r.points += 1;
                    r.form.push('U');
                }
                std::cmp::Ordering::Less => {
                    r.lost += 1;
                    r.form.push('L');
                }
            }
        }
    }
    for r in &mut rows {
        r.goal_diff = r.goals_for as i32 - r.goals_against as i32;
        if r.form.len() > 5 {
            let drop_n = r.form.len() - 5;
            r.form.drain(0..drop_n);
        }
    }
    rows.sort_by(|a, b| {
        b.points
            .cmp(&a.points)
            .then(b.goal_diff.cmp(&a.goal_diff))
            .then(b.goals_for.cmp(&a.goals_for))
            .then(a.club_name.cmp(&b.club_name))
    });
    for (i, r) in rows.iter_mut().enumerate() {
        r.rank = i as u16 + 1;
    }
    rows
}

#[derive(Clone, Debug, Serialize)]
pub struct ScorerRow {
    pub player_id: PlayerId,
    pub name: String,
    pub club_id: ClubId,
    pub club_name: String,
    pub goals: u16,
    pub assists: u16,
}

/// Torschützenliste (ohne Eigentore), sortiert nach Toren, dann Vorlagen.
pub fn top_scorers(state: &GameState, league: &League, limit: usize) -> Vec<ScorerRow> {
    let mut stats: HashMap<PlayerId, (u16, u16)> = HashMap::new();
    for m in league
        .fixtures
        .iter()
        .filter(|m| m.status == MatchStatus::Played)
    {
        for e in &m.events {
            if let EventKind::Goal {
                scorer,
                assist,
                own_goal,
                ..
            } = &e.kind
            {
                if !own_goal {
                    stats.entry(*scorer).or_default().0 += 1;
                    if let Some(a) = assist {
                        stats.entry(*a).or_default().1 += 1;
                    }
                }
            }
        }
    }
    let mut rows: Vec<ScorerRow> = stats
        .into_iter()
        .filter_map(|(pid, (goals, assists))| {
            let (club, p) = state.find_player(pid)?;
            Some(ScorerRow {
                player_id: pid,
                name: p.name.clone(),
                club_id: club.id,
                club_name: club.name.clone(),
                goals,
                assists,
            })
        })
        .filter(|r| r.goals > 0)
        .collect();
    rows.sort_by(|a, b| {
        b.goals
            .cmp(&a.goals)
            .then(b.assists.cmp(&a.assists))
            .then(a.name.cmp(&b.name))
    });
    rows.truncate(limit);
    rows
}
