//! Stärkebasierte, xG-ähnliche Ergebnissimulation.
use crate::model::*;
use crate::rng::Rng;

pub struct TeamStrength {
    pub attack: f64,
    pub defense: f64,
}

pub struct MatchOutcome {
    pub home_goals: u8,
    pub away_goals: u8,
    pub events: Vec<Event>,
}

fn top_n(club: &Club, pos: Position, n: usize) -> Vec<f64> {
    let mut v: Vec<f64> = club
        .players
        .iter()
        .filter(|p| p.position == pos)
        .map(|p| p.overall as f64)
        .collect();
    v.sort_by(|a, b| b.partial_cmp(a).unwrap());
    v.truncate(n);
    v
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        40.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// Angriff: beste 2 FW + 3 MF. Abwehr: beste 4 DF + TW.
pub fn team_strength(club: &Club) -> TeamStrength {
    let mut att = top_n(club, Position::FW, 2);
    att.extend(top_n(club, Position::MF, 3));
    let mut def = top_n(club, Position::DF, 4);
    def.extend(top_n(club, Position::GK, 1));
    TeamStrength {
        attack: mean(&att),
        defense: mean(&def),
    }
}

const SLOPE: f64 = 0.035;

/// Erwartete Tore (Heim, Auswärts).
pub fn expected_goals(home: &Club, away: &Club) -> (f64, f64) {
    let (h, a) = (team_strength(home), team_strength(away));
    let hx = 1.5 * (SLOPE * (h.attack - a.defense)).exp();
    let ax = 1.2 * (SLOPE * (a.attack - h.defense)).exp();
    (hx.clamp(0.2, 4.5), ax.clamp(0.2, 4.5))
}

fn pick(
    club: &Club,
    exclude: Option<PlayerId>,
    pos_w: [f64; 4],
    rng: &mut Rng,
) -> Option<PlayerId> {
    let cands: Vec<&Player> = club
        .players
        .iter()
        .filter(|p| Some(p.id) != exclude)
        .collect();
    let weights: Vec<f64> = cands
        .iter()
        .map(|p| {
            let w = match p.position {
                Position::GK => pos_w[0],
                Position::DF => pos_w[1],
                Position::MF => pos_w[2],
                Position::FW => pos_w[3],
            };
            w * (p.overall as f64 / 50.0).powi(2)
        })
        .collect();
    rng.weighted_index(&weights).map(|i| cands[i].id)
}

fn gen_goals(club: &Club, opponent: &Club, goals: u8, rng: &mut Rng, out: &mut Vec<Event>) {
    for _ in 0..goals {
        let minute = rng.range(1, 93) as u8;
        if rng.chance(0.03) {
            // Eigentor eines Gegenspielers
            if let Some(p) = pick(opponent, None, [0.1, 3.0, 1.0, 0.3], rng) {
                out.push(Event {
                    minute,
                    club_id: opponent.id,
                    kind: EventKind::Goal {
                        scorer: p,
                        assist: None,
                        penalty: false,
                        own_goal: true,
                    },
                });
                continue;
            }
        }
        let penalty = rng.chance(0.08);
        let Some(scorer) = pick(club, None, [0.02, 1.0, 3.0, 6.0], rng) else {
            continue;
        };
        let assist = if !penalty && rng.chance(0.7) {
            pick(club, Some(scorer), [0.2, 2.0, 4.0, 3.0], rng)
        } else {
            None
        };
        out.push(Event {
            minute,
            club_id: club.id,
            kind: EventKind::Goal {
                scorer,
                assist,
                penalty,
                own_goal: false,
            },
        });
    }
}

fn gen_discipline(club: &Club, rng: &mut Rng, out: &mut Vec<Event>) {
    for _ in 0..rng.poisson(1.7) {
        if let Some(p) = pick(club, None, [0.3, 3.0, 3.0, 2.0], rng) {
            out.push(Event {
                minute: rng.range(5, 90) as u8,
                club_id: club.id,
                kind: EventKind::YellowCard { player: p },
            });
        }
    }
    if rng.chance(0.04) {
        if let Some(p) = pick(club, None, [0.3, 3.0, 3.0, 2.0], rng) {
            out.push(Event {
                minute: rng.range(20, 90) as u8,
                club_id: club.id,
                kind: EventKind::RedCard { player: p },
            });
        }
    }
    if rng.chance(0.06) {
        if let Some(p) = pick(club, None, [1.0, 1.0, 1.0, 1.0], rng) {
            out.push(Event {
                minute: rng.range(5, 85) as u8,
                club_id: club.id,
                kind: EventKind::Injury { player: p },
            });
        }
    }
}

pub fn simulate_match(home: &Club, away: &Club, rng: &mut Rng) -> MatchOutcome {
    let (hx, ax) = expected_goals(home, away);
    let (hg, ag) = (rng.poisson(hx).min(12) as u8, rng.poisson(ax).min(12) as u8);
    let mut events = Vec::new();
    gen_goals(home, away, hg, rng, &mut events);
    gen_goals(away, home, ag, rng, &mut events);
    gen_discipline(home, rng, &mut events);
    gen_discipline(away, rng, &mut events);
    events.sort_by_key(|e| e.minute);
    // Tore aus den Ereignissen ableiten, damit Ergebnis und Ticker konsistent sind.
    let (home_goals, away_goals) = score_from_events(home.id, away.id, &events);
    MatchOutcome {
        home_goals,
        away_goals,
        events,
    }
}

/// Spielstand aus Tor-Ereignissen (Eigentore zählen für den Gegner).
pub fn score_from_events(home: ClubId, away: ClubId, events: &[Event]) -> (u8, u8) {
    let (mut h, mut a) = (0u8, 0u8);
    for e in events {
        if let EventKind::Goal { own_goal, .. } = &e.kind {
            let side = match (*own_goal, e.club_id == home) {
                (false, true) | (true, false) => home,
                _ => away,
            };
            if side == home {
                h = h.saturating_add(1);
            } else {
                a = a.saturating_add(1);
            }
        }
    }
    (h, a)
}
