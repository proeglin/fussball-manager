//! Glaubwürdige, spielerstärkenbasierte Spielsimulation mit Tagesform, Zufallsfaktor,
//! konsistenten Ereignissen und realistischen Spiel-/Spielerstatistiken.
use crate::model::*;
use crate::rng::Rng;
use std::collections::{HashMap, HashSet};

pub struct TeamStrength {
    pub attack: f64,
    pub defense: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct LineupRatings {
    pub gk: f64,
    pub def: f64,
    pub mid: f64,
    pub att: f64,
}

impl LineupRatings {
    /// Gewichtete Gesamtbewertung der 4 Mannschaftsteile (1 TW, 4 ABW, ~3–5 MF, ~1–3 ST).
    pub fn overall(&self) -> f64 {
        0.12 * self.gk + 0.30 * self.def + 0.30 * self.mid + 0.28 * self.att
    }
}

/// Berechnet den Positions-Passungsfaktor eines Spielers auf einem Formations-Slot:
/// - Hauptposition: 100 % (`1.00`, `Natural`)
/// - Feldspieler im Tor oder Torwart im Feld: −35 % (`0.65`, `OutOfPosition`)
/// - Verwandte Position / gleiche Linie (z. B. `LM` auf `LF`): −6 % (`0.94`, `Related`)
/// - Fremde Feldspieler-Linie (z. B. `IV` auf `ST`): −15 % (`0.85`, `OutOfPosition`)
pub fn slot_fit_factor(player_pos: Position, slot: FormationSlot) -> (f64, PositionFit) {
    if slot.preferred.contains(&player_pos) {
        (1.0, PositionFit::Natural)
    } else if slot.group == PositionGroup::Torwart || player_pos == Position::TW {
        (0.65, PositionFit::OutOfPosition)
    } else if slot.secondary.contains(&player_pos) || player_pos.line() == slot.group {
        (0.94, PositionFit::Related)
    } else {
        (0.85, PositionFit::OutOfPosition)
    }
}

/// Subtile taktische Charakteristik der Formation `(def_mult, mid_mult, att_mult)`.
pub fn formation_modifiers(formation: Formation) -> (f64, f64, f64) {
    match formation {
        Formation::F433 => (0.990, 1.000, 1.015),
        Formation::F442 => (1.000, 1.000, 1.000),
        Formation::F4231 => (1.000, 1.015, 1.000),
    }
}

fn slot_effective_rating(p: &Player, slot: FormationSlot) -> f64 {
    let (fit, _) = slot_fit_factor(p.position, slot);
    effective_rating_for_group(p, slot.group) * fit
}

/// Wählt deterministisch die stärkste verfügbare Startelf (11 fitte & nicht gesperrte Spieler)
/// optimal passend zu den 11 taktischen Slots der gewählten Formation.
pub fn suggest_lineup(club: &Club, formation: Formation) -> MatchLineup {
    let slots = formation.slots();
    let available: Vec<&Player> = club.players.iter().filter(|p| p.is_available()).collect();
    if available.is_empty() {
        return MatchLineup {
            formation,
            starter_ids: Vec::new(),
        };
    }

    let n_slots = slots.len().min(available.len());
    // Slots nach Spezifität ordnen: zuerst TW, dann Slots mit wenigen passenden Spielern.
    let mut slot_order: Vec<usize> = (0..n_slots).collect();
    slot_order.sort_by_key(|&idx| {
        let s = slots[idx];
        let pref_count = available
            .iter()
            .filter(|p| s.preferred.contains(&p.position))
            .count();
        let is_gk = if s.group == PositionGroup::Torwart {
            0usize
        } else {
            1usize
        };
        (is_gk, pref_count, s.preferred.len(), idx)
    });

    let mut assigned: Vec<Option<usize>> = vec![None; n_slots];
    let mut used: Vec<bool> = vec![false; available.len()];

    for &si in &slot_order {
        let slot = slots[si];
        let best = (0..available.len())
            .filter(|&pi| !used[pi])
            .max_by(|&a, &b| {
                let pa = available[a];
                let pb = available[b];
                let sa = slot_effective_rating(pa, slot);
                let sb = slot_effective_rating(pb, slot);
                sa.partial_cmp(&sb)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| pa.overall.cmp(&pb.overall))
                    .then_with(|| pb.id.cmp(&pa.id))
            });
        if let Some(pi) = best {
            assigned[si] = Some(pi);
            used[pi] = true;
        }
    }

    // Lokale 2-Opt-Verbesserung (Tausch zwischen Slots + ggf. Einwechslung eines stärkeren Bankspielers).
    for _ in 0..8 {
        let mut improved = false;
        for i in 0..n_slots {
            for j in (i + 1)..n_slots {
                let (Some(pi), Some(pj)) = (assigned[i], assigned[j]) else {
                    continue;
                };
                let cur = slot_effective_rating(available[pi], slots[i])
                    + slot_effective_rating(available[pj], slots[j]);
                let swapped = slot_effective_rating(available[pj], slots[i])
                    + slot_effective_rating(available[pi], slots[j]);
                if swapped > cur + 1e-6 {
                    assigned[i] = Some(pj);
                    assigned[j] = Some(pi);
                    improved = true;
                }
            }
        }
        for i in 0..n_slots {
            let Some(cur_pi) = assigned[i] else {
                continue;
            };
            let cur_score = slot_effective_rating(available[cur_pi], slots[i]);
            let best_bench = (0..available.len())
                .filter(|&pi| !used[pi])
                .max_by(|&a, &b| {
                    let sa = slot_effective_rating(available[a], slots[i]);
                    let sb = slot_effective_rating(available[b], slots[i]);
                    sa.partial_cmp(&sb)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| available[a].overall.cmp(&available[b].overall))
                        .then_with(|| available[b].id.cmp(&available[a].id))
                });
            if let Some(b_pi) = best_bench {
                if slot_effective_rating(available[b_pi], slots[i]) > cur_score + 1e-6 {
                    used[cur_pi] = false;
                    used[b_pi] = true;
                    assigned[i] = Some(b_pi);
                    improved = true;
                }
            }
        }
        if !improved {
            break;
        }
    }

    let starter_ids = assigned
        .into_iter()
        .flatten()
        .map(|pi| available[pi].id)
        .collect();

    MatchLineup {
        formation,
        starter_ids,
    }
}

/// Berechnet die Mannschaftsteil-Ratings für eine gegebene `MatchLineup` (inkl. Positions-Passung
/// und taktischer Formations-Charakteristik).
pub fn evaluate_lineup(club: &Club, lineup: &MatchLineup) -> Lineup {
    let slots = lineup.formation.slots();
    let mut gk_vals: Vec<f64> = Vec::new();
    let mut def_vals: Vec<f64> = Vec::new();
    let mut mid_vals: Vec<f64> = Vec::new();
    let mut att_vals: Vec<f64> = Vec::new();
    let mut starters: Vec<PlayerId> = Vec::with_capacity(lineup.starter_ids.len());

    for (idx, &pid) in lineup.starter_ids.iter().enumerate() {
        let Some(p) = club.players.iter().find(|x| x.id == pid) else {
            continue;
        };
        starters.push(pid);
        let slot = slots[idx.min(slots.len() - 1)];
        let eff = slot_effective_rating(p, slot);
        match slot.group {
            PositionGroup::Torwart => gk_vals.push(eff),
            PositionGroup::Verteidigung => def_vals.push(eff),
            PositionGroup::Mittelfeld => mid_vals.push(eff),
            PositionGroup::Sturm => att_vals.push(eff),
        }
    }

    let shortfall_factor = if starters.len() < 11 {
        (starters.len() as f64 / 11.0).clamp(0.55, 1.0)
    } else {
        1.0
    };
    let (def_mod, mid_mod, att_mod) = formation_modifiers(lineup.formation);

    let line_avg = |vals: &[f64], mult: f64| -> f64 {
        let base = if vals.is_empty() { 35.0 } else { mean(vals) };
        (base * mult * shortfall_factor).clamp(30.0, 99.0)
    };

    Lineup {
        starters,
        ratings: LineupRatings {
            gk: line_avg(&gk_vals, 1.0),
            def: line_avg(&def_vals, def_mod),
            mid: line_avg(&mid_vals, mid_mod),
            att: line_avg(&att_vals, att_mod),
        },
    }
}

/// Kurzhelfer für API & Tests: nur die `LineupRatings` einer Aufstellung berechnen.
pub fn evaluate_lineup_ratings(club: &Club, lineup: &MatchLineup) -> LineupRatings {
    evaluate_lineup(club, lineup).ratings
}

#[derive(Clone, Debug)]
pub struct Lineup {
    pub starters: Vec<PlayerId>,
    pub ratings: LineupRatings,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SimOptions {
    /// Neutraler Austragungsort (z. B. Pokalfinale): kein Heimvorteil.
    pub neutral_venue: bool,
}

pub struct MatchOutcome {
    pub home_goals: u8,
    pub away_goals: u8,
    pub events: Vec<Event>,
    pub stats: MatchStats,
    pub player_deltas: Vec<(ClubId, PlayerId, PlayerStats)>,
}

const HOME_ADVANTAGE: f64 = 3.0;
const FORM_STD: f64 = 5.2;
const BASE_CHANCES: f64 = 10.5;
const CHANCE_SLOPE: f64 = 0.018;
const BASE_CONVERSION: f64 = 0.125;
const CONVERSION_SLOPE: f64 = 0.012;

fn gk_effective_rating(p: &Player) -> f64 {
    let ovr = p.overall as f64;
    match p.attributes {
        PlayerAttributes::Goalkeeper {
            diving,
            handling,
            kicking,
            positioning,
            reflexes,
        } => {
            let detail = 0.22 * diving as f64
                + 0.18 * handling as f64
                + 0.12 * kicking as f64
                + 0.24 * positioning as f64
                + 0.24 * reflexes as f64;
            0.55 * ovr + 0.45 * detail
        }
        _ => ovr,
    }
}

fn def_effective_rating(p: &Player) -> f64 {
    let ovr = p.overall as f64;
    match p.attributes {
        PlayerAttributes::Defender {
            main,
            awareness,
            standing_tackle,
            sliding_tackle,
        } => {
            let detail = 0.28 * main.defending as f64
                + 0.18 * main.physicality as f64
                + 0.22 * awareness as f64
                + 0.18 * standing_tackle as f64
                + 0.14 * sliding_tackle as f64;
            0.60 * ovr + 0.40 * detail
        }
        _ => ovr,
    }
}

fn mid_effective_rating(p: &Player) -> f64 {
    let ovr = p.overall as f64;
    match p.attributes {
        PlayerAttributes::Midfielder {
            main,
            skill_dribbling,
            curve,
            fk_accuracy,
            long_passing,
            ball_control,
        } => {
            let detail = 0.24 * main.passing as f64
                + 0.18 * main.dribbling as f64
                + 0.16 * skill_dribbling as f64
                + 0.16 * long_passing as f64
                + 0.16 * ball_control as f64
                + 0.06 * curve as f64
                + 0.04 * fk_accuracy as f64;
            0.60 * ovr + 0.40 * detail
        }
        _ => ovr,
    }
}

fn att_effective_rating(p: &Player) -> f64 {
    let ovr = p.overall as f64;
    match p.attributes {
        PlayerAttributes::Forward {
            main,
            crossing,
            finishing,
            heading_accuracy,
            volleys,
            ..
        } => {
            let detail = 0.24 * main.shooting as f64
                + 0.14 * main.pace as f64
                + 0.26 * finishing as f64
                + 0.12 * heading_accuracy as f64
                + 0.12 * volleys as f64
                + 0.12 * crossing as f64;
            0.60 * ovr + 0.40 * detail
        }
        _ => ovr,
    }
}

fn effective_rating_for_group(p: &Player, group: PositionGroup) -> f64 {
    match group {
        PositionGroup::Torwart => gk_effective_rating(p),
        PositionGroup::Verteidigung => def_effective_rating(p),
        PositionGroup::Mittelfeld => mid_effective_rating(p),
        PositionGroup::Sturm => att_effective_rating(p),
    }
}

fn goal_attr_factor(p: &Player) -> f64 {
    let base = (p.overall as f64).max(30.0);
    let score = match p.attributes {
        PlayerAttributes::Forward {
            main,
            finishing,
            heading_accuracy,
            volleys,
            ..
        } => {
            0.35 * finishing as f64
                + 0.30 * main.shooting as f64
                + 0.15 * main.pace as f64
                + 0.10 * heading_accuracy as f64
                + 0.10 * volleys as f64
        }
        PlayerAttributes::Midfielder {
            main,
            fk_accuracy,
            curve,
            ..
        } => 0.65 * main.shooting as f64 + 0.20 * curve as f64 + 0.15 * fk_accuracy as f64,
        PlayerAttributes::Defender { main, .. } => {
            0.6 * main.shooting as f64 + 0.4 * main.physicality as f64
        }
        PlayerAttributes::Goalkeeper { .. } => base,
    };
    (score / base).clamp(0.75, 1.35)
}

fn assist_attr_factor(p: &Player) -> f64 {
    let base = (p.overall as f64).max(30.0);
    let score = match p.attributes {
        PlayerAttributes::Midfielder {
            main,
            skill_dribbling,
            curve,
            long_passing,
            ball_control,
            ..
        } => {
            0.30 * main.passing as f64
                + 0.22 * long_passing as f64
                + 0.20 * ball_control as f64
                + 0.15 * skill_dribbling as f64
                + 0.13 * curve as f64
        }
        PlayerAttributes::Forward {
            main,
            crossing,
            short_passing,
            ..
        } => 0.40 * main.passing as f64 + 0.35 * crossing as f64 + 0.25 * short_passing as f64,
        PlayerAttributes::Defender { main, .. } => {
            0.70 * main.passing as f64 + 0.30 * main.pace as f64
        }
        PlayerAttributes::Goalkeeper { kicking, .. } => kicking as f64,
    };
    (score / base).clamp(0.75, 1.35)
}

fn card_attr_factor(p: &Player) -> f64 {
    match p.attributes {
        PlayerAttributes::Defender {
            main,
            awareness,
            standing_tackle,
            sliding_tackle,
        } => {
            // Hohes Defensivbewusstsein & faire Zweikämpfe senken das Kartenrisiko leicht;
            // ausgeprägte Grätsche/Physis erhöht es leicht (zentriert um 1.0).
            let clean = 0.55 * awareness as f64 + 0.45 * standing_tackle as f64;
            let aggro = 0.55 * sliding_tackle as f64 + 0.45 * main.physicality as f64;
            (1.0 + (aggro - clean) * 0.006).clamp(0.82, 1.22)
        }
        PlayerAttributes::Midfielder { main, .. } => {
            let delta = (main.physicality as f64 - main.defending as f64) * 0.003;
            (1.0 + delta).clamp(0.88, 1.15)
        }
        _ => 1.0,
    }
}

fn duel_attr_factor(p: &Player) -> f64 {
    let base = (p.overall as f64).max(30.0);
    let score = match p.attributes {
        PlayerAttributes::Defender {
            main,
            awareness,
            standing_tackle,
            ..
        } => {
            0.35 * main.physicality as f64
                + 0.30 * main.defending as f64
                + 0.20 * standing_tackle as f64
                + 0.15 * awareness as f64
        }
        PlayerAttributes::Midfielder {
            main, ball_control, ..
        } => {
            0.40 * main.physicality as f64
                + 0.30 * main.defending as f64
                + 0.30 * ball_control as f64
        }
        PlayerAttributes::Forward { main, .. } => {
            0.55 * main.physicality as f64 + 0.45 * main.dribbling as f64
        }
        PlayerAttributes::Goalkeeper { handling, .. } => handling as f64,
    };
    (score / base).clamp(0.82, 1.22)
}

fn top_n_group(club: &Club, group: PositionGroup, n: usize) -> Vec<f64> {
    let mut v: Vec<f64> = club
        .players
        .iter()
        .filter(|p| p.position.line() == group && p.is_available())
        .map(|p| effective_rating_for_group(p, group))
        .collect();
    v.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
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

/// Kompakte Teamstärke (Angriff/Abwehr) aus dem Kader.
pub fn team_strength(club: &Club) -> TeamStrength {
    let mut att = top_n_group(club, PositionGroup::Sturm, 2);
    att.extend(top_n_group(club, PositionGroup::Mittelfeld, 3));
    let mut def = top_n_group(club, PositionGroup::Verteidigung, 4);
    def.extend(top_n_group(club, PositionGroup::Torwart, 1));
    TeamStrength {
        attack: mean(&att),
        defense: mean(&def),
    }
}

/// Erwartete Tore (Heim, Auswärts) als deterministische Richtgröße ohne Zufallsrauschen.
pub fn expected_goals(home: &Club, away: &Club) -> (f64, f64) {
    let (h, a) = (team_strength(home), team_strength(away));
    let h_ch = (BASE_CHANCES * (CHANCE_SLOPE * (h.attack + HOME_ADVANTAGE - a.defense)).exp())
        .clamp(4.0, 20.0);
    let a_ch = (BASE_CHANCES
        * (CHANCE_SLOPE * (a.attack - (h.defense + HOME_ADVANTAGE * 0.5))).exp())
    .clamp(4.0, 20.0);
    let h_p =
        (BASE_CONVERSION * (CONVERSION_SLOPE * (h.attack - a.defense)).exp()).clamp(0.05, 0.28);
    let a_p =
        (BASE_CONVERSION * (CONVERSION_SLOPE * (a.attack - h.defense)).exp()).clamp(0.05, 0.28);
    ((h_ch * h_p).clamp(0.2, 4.5), (a_ch * a_p).clamp(0.2, 4.5))
}

/// Alias für `select_lineup`: wählt die Startelf ausschließlich aus verfügbaren Spielern.
pub fn select_starting_xi(club: &Club, rng: &mut Rng) -> Lineup {
    select_lineup(club, rng)
}

/// Wählt eine plausible Startelf (1 TW, 4 ABW, 3–4 MF, 2–3 ST) mit leichter Rotation/Tagesform
/// ausschließlich aus verfügbaren Spielern (gesperrte/verletzte Spieler werden ausgeschlossen)
/// und mit robustem Fallback für dünne Kader (< 11 verfügbare Spieler, 0–1 TW).
pub fn select_lineup(club: &Club, rng: &mut Rng) -> Lineup {
    let available: Vec<&Player> = club.players.iter().filter(|p| p.is_available()).collect();
    if available.is_empty() {
        return Lineup {
            starters: Vec::new(),
            ratings: LineupRatings {
                gk: 35.0,
                def: 35.0,
                mid: 35.0,
                att: 35.0,
            },
        };
    }

    // Leichte Tagesform/Rotation bei der Aufstellungswahl.
    let mut scored: Vec<(&Player, f64)> = available
        .iter()
        .copied()
        .map(|p| (p, p.overall as f64 + rng.standard_normal() * 2.8))
        .collect();
    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| b.0.overall.cmp(&a.0.overall))
            .then_with(|| a.0.id.cmp(&b.0.id))
    });

    let att_count = scored
        .iter()
        .filter(|(p, _)| p.position.line() == PositionGroup::Sturm)
        .count();
    let mid_count = scored
        .iter()
        .filter(|(p, _)| p.position.line() == PositionGroup::Mittelfeld)
        .count();
    // 4-3-3 vs 4-4-2 je nach Kaderstruktur + leichtem Zufall
    let use_433 = att_count >= 3 && (mid_count < 4 || rng.chance(0.45));
    let (target_mf, target_fw) = if use_433 {
        (3usize, 3usize)
    } else {
        (4usize, 2usize)
    };

    let mut chosen: HashSet<PlayerId> = HashSet::new();
    let mut gk_players: Vec<&Player> = Vec::new();
    let mut def_players: Vec<&Player> = Vec::new();
    let mut mid_players: Vec<&Player> = Vec::new();
    let mut att_players: Vec<&Player> = Vec::new();

    fn pick_into<'a>(
        scored: &[(&'a Player, f64)],
        target: &mut Vec<&'a Player>,
        chosen: &mut HashSet<PlayerId>,
        limit: usize,
        pred: impl Fn(Position) -> bool,
    ) {
        let mut added = 0usize;
        for &(p, _) in scored {
            if added >= limit {
                break;
            }
            if pred(p.position) && chosen.insert(p.id) {
                target.push(p);
                added += 1;
            }
        }
    }

    // 1. Torwart: 1 TW
    pick_into(&scored, &mut gk_players, &mut chosen, 1, |pos| {
        pos == Position::TW
    });

    // 2. Verteidigung: taktisch bevorzugt 2 IV + 1 LV + 1 RV, mit Fallback innerhalb Verteidigung
    pick_into(&scored, &mut def_players, &mut chosen, 2, |pos| {
        pos == Position::IV
    });
    pick_into(&scored, &mut def_players, &mut chosen, 1, |pos| {
        pos == Position::LV
    });
    pick_into(&scored, &mut def_players, &mut chosen, 1, |pos| {
        pos == Position::RV
    });
    if def_players.len() < 4 {
        let need = 4 - def_players.len();
        pick_into(&scored, &mut def_players, &mut chosen, need, |pos| {
            pos.line() == PositionGroup::Verteidigung
        });
    }

    // 3. Mittelfeld: ausgewogen (DM + OM + Flügel LM/RM), mit Fallback innerhalb Mittelfeld
    pick_into(&scored, &mut mid_players, &mut chosen, 1, |pos| {
        pos == Position::DM
    });
    pick_into(&scored, &mut mid_players, &mut chosen, 1, |pos| {
        pos == Position::OM
    });
    if target_mf >= 4 {
        pick_into(&scored, &mut mid_players, &mut chosen, 1, |pos| {
            pos == Position::LM
        });
        pick_into(&scored, &mut mid_players, &mut chosen, 1, |pos| {
            pos == Position::RM
        });
    } else {
        pick_into(&scored, &mut mid_players, &mut chosen, 1, |pos| {
            matches!(pos, Position::LM | Position::RM)
        });
    }
    if mid_players.len() < target_mf {
        let need = target_mf - mid_players.len();
        pick_into(&scored, &mut mid_players, &mut chosen, need, |pos| {
            pos.line() == PositionGroup::Mittelfeld
        });
    }

    // 4. Sturm: bevorzugt ST + LF/RF (im 4-3-3) bzw. ST + bester Stürmer (im 4-4-2), mit Fallback
    pick_into(&scored, &mut att_players, &mut chosen, 1, |pos| {
        pos == Position::ST
    });
    if target_fw >= 3 {
        pick_into(&scored, &mut att_players, &mut chosen, 1, |pos| {
            pos == Position::LF
        });
        pick_into(&scored, &mut att_players, &mut chosen, 1, |pos| {
            pos == Position::RF
        });
    }
    if att_players.len() < target_fw {
        let need = target_fw - att_players.len();
        pick_into(&scored, &mut att_players, &mut chosen, need, |pos| {
            pos.line() == PositionGroup::Sturm
        });
    }

    // Fallback: fehlender Torwart -> Feldspieler als Not-TW (mit Abzug)
    let mut emergency_gk = false;
    if gk_players.is_empty() {
        if let Some(&(p, _)) = scored.iter().find(|(p, _)| !chosen.contains(&p.id)) {
            chosen.insert(p.id);
            gk_players.push(p);
            emergency_gk = true;
        }
    }

    // Fehlende Feldspielerplätze bis auf 11 (bzw. alle verfügbaren) auffüllen.
    let target_total = 11usize.min(available.len());
    while chosen.len() < target_total {
        // Bevorzugt Feldspieler vor Ersatz-Torhütern
        let next = scored
            .iter()
            .find(|(p, _)| !chosen.contains(&p.id) && p.position != Position::TW)
            .or_else(|| scored.iter().find(|(p, _)| !chosen.contains(&p.id)));
        let Some(&(p, _)) = next else { break };
        chosen.insert(p.id);
        if def_players.len() < 4 {
            def_players.push(p);
        } else if mid_players.len() < target_mf {
            mid_players.push(p);
        } else {
            att_players.push(p);
        }
    }

    let mut starters: Vec<PlayerId> = Vec::with_capacity(chosen.len());
    starters.extend(gk_players.iter().map(|p| p.id));
    starters.extend(def_players.iter().map(|p| p.id));
    starters.extend(mid_players.iter().map(|p| p.id));
    starters.extend(att_players.iter().map(|p| p.id));

    let all_avg = mean(
        &starters
            .iter()
            .filter_map(|id| {
                available
                    .iter()
                    .find(|p| p.id == *id)
                    .map(|p| p.overall as f64)
            })
            .collect::<Vec<_>>(),
    );

    // Bei Unterbesetzung (< 11 verfügbare Spieler) sinkt die effektive Mannschaftsstärke spürbar.
    let shortfall_factor = if starters.len() < 11 {
        (starters.len() as f64 / 11.0).clamp(0.55, 1.0)
    } else {
        1.0
    };

    let gk_rating = if gk_players.is_empty() {
        (all_avg * 0.65).max(30.0)
    } else if emergency_gk {
        (gk_players[0].overall as f64 * 0.65).max(30.0)
    } else {
        gk_effective_rating(gk_players[0])
    };
    let avg_or = |v: &[&Player], group: PositionGroup| -> f64 {
        let base = if v.is_empty() {
            all_avg * 0.85
        } else {
            v.iter()
                .map(|p| effective_rating_for_group(p, group))
                .sum::<f64>()
                / v.len() as f64
        };
        (base * shortfall_factor).max(30.0)
    };

    Lineup {
        starters,
        ratings: LineupRatings {
            gk: (gk_rating * shortfall_factor).max(30.0),
            def: avg_or(&def_players, PositionGroup::Verteidigung),
            mid: avg_or(&mid_players, PositionGroup::Mittelfeld),
            att: avg_or(&att_players, PositionGroup::Sturm),
        },
    }
}

fn card_pos_weight(pos: Position) -> f64 {
    match pos {
        Position::TW => 0.25,
        Position::DM => 3.8,
        Position::IV => 3.6,
        Position::LV | Position::RV => 3.1,
        Position::LM | Position::RM => 2.4,
        Position::OM => 2.1,
        Position::ST | Position::LF | Position::RF => 1.5,
    }
}

fn own_goal_pos_weight(pos: Position) -> f64 {
    match pos {
        Position::TW => 0.15,
        Position::IV => 4.0,
        Position::LV | Position::RV => 3.0,
        Position::DM => 1.8,
        Position::LM | Position::RM | Position::OM => 0.9,
        Position::ST | Position::LF | Position::RF => 0.3,
    }
}

fn goal_pos_weight(pos: Position) -> f64 {
    match pos {
        Position::ST => 7.5,
        Position::LF | Position::RF => 5.5,
        Position::OM => 4.2,
        Position::LM | Position::RM => 2.8,
        Position::DM => 1.5,
        Position::IV => 1.0,
        Position::LV | Position::RV => 0.7,
        Position::TW => 0.01,
    }
}

fn assist_pos_weight(pos: Position) -> f64 {
    match pos {
        Position::OM => 5.4,
        Position::LM | Position::RM | Position::LF | Position::RF => 4.6,
        Position::ST => 2.8,
        Position::DM => 2.6,
        Position::LV | Position::RV => 2.5,
        Position::IV => 0.9,
        Position::TW => 0.15,
    }
}

fn pick_from_starters<'a>(
    starters: &[&'a Player],
    exclude: Option<PlayerId>,
    sent_off: &HashMap<PlayerId, u8>,
    minute: u8,
    pos_weight: impl Fn(Position) -> f64,
    strength_exp: i32,
    extra_factor: impl Fn(&Player) -> f64,
    rng: &mut Rng,
) -> Option<&'a Player> {
    let cands: Vec<&'a Player> = starters
        .iter()
        .copied()
        .filter(|p| Some(p.id) != exclude && sent_off.get(&p.id).map_or(true, |&rm| minute < rm))
        .collect();
    if cands.is_empty() {
        return None;
    }
    let weights: Vec<f64> = cands
        .iter()
        .map(|p| {
            let w = pos_weight(p.position);
            let s = (p.overall as f64 / 50.0).powi(strength_exp);
            (w * s * extra_factor(p)).max(0.0001)
        })
        .collect();
    rng.weighted_index(&weights).map(|i| cands[i])
}

/// Erzeugt Gelbe Karten, Gelb-Rote Karten und glatte Rote Karten für ein Team.
/// Garantiert, dass kein Spieler nach seiner Platzverweis-Minute weitere Karten erhält.
fn gen_discipline(
    club_id: ClubId,
    starters: &[&Player],
    defensive_pressure: f64,
    rng: &mut Rng,
    out: &mut Vec<Event>,
) -> HashMap<PlayerId, u8> {
    let mut sent_off: HashMap<PlayerId, u8> = HashMap::new();
    if starters.is_empty() {
        return sent_off;
    }

    // 1. Gelbe Karten chronologisch ziehen; 2. Gelbe für denselben Spieler -> Gelb-Rot.
    let yellow_lambda = (1.82 + 0.014 * defensive_pressure).clamp(1.2, 2.45);
    let n_yellows = rng.poisson(yellow_lambda).min(6) as usize;
    let mut minutes: Vec<u8> = (0..n_yellows).map(|_| rng.range(4, 92) as u8).collect();
    minutes.sort_unstable();

    let mut yellow_counts: HashMap<PlayerId, u8> = HashMap::new();
    let mut latest_yellow: HashMap<PlayerId, u8> = HashMap::new();
    for minute in minutes {
        let Some(p) = pick_from_starters(
            starters,
            None,
            &sent_off,
            minute,
            card_pos_weight,
            0,
            |pl| {
                // Bereits verwarnte Spieler agieren vorsichtiger -> realistische Gelb-Rot-Quote
                let caution = if yellow_counts.get(&pl.id).copied().unwrap_or(0) >= 1 {
                    0.22
                } else {
                    1.0
                };
                caution * card_attr_factor(pl)
            },
            rng,
        ) else {
            continue;
        };

        let count = yellow_counts.entry(p.id).or_insert(0);
        *count += 1;
        latest_yellow.insert(p.id, minute);
        out.push(Event {
            minute,
            club_id,
            kind: EventKind::YellowCard { player: p.id },
        });
        if *count >= 2 {
            sent_off.insert(p.id, minute);
            out.push(Event {
                minute,
                club_id,
                kind: EventKind::RedCard { player: p.id },
            });
        }
    }

    // 2. Seltene glatte Rote Karte nur für noch nicht vom Platz gestellte Spieler
    //    (stets nach einer eventuellen früheren Gelben Karte -> nie doppelte Rote Karte).
    let p_straight_red = (0.052 + 0.0008 * defensive_pressure).clamp(0.025, 0.09);
    if rng.chance(p_straight_red) {
        let cands: Vec<&Player> = starters
            .iter()
            .copied()
            .filter(|p| !sent_off.contains_key(&p.id))
            .filter(|p| latest_yellow.get(&p.id).copied().unwrap_or(0) < 88)
            .collect();
        if !cands.is_empty() {
            let weights: Vec<f64> = cands
                .iter()
                .map(|p| card_pos_weight(p.position) * card_attr_factor(p))
                .collect();
            if let Some(idx) = rng.weighted_index(&weights) {
                let p = cands[idx];
                let min_start = latest_yellow
                    .get(&p.id)
                    .map_or(10, |&m| m.saturating_add(1).max(10));
                if min_start <= 89 {
                    let minute = rng.range(min_start as i32, 89) as u8;
                    sent_off.insert(p.id, minute);
                    out.push(Event {
                        minute,
                        club_id,
                        kind: EventKind::RedCard { player: p.id },
                    });
                }
            }
        }
    }

    sent_off
}

/// Deterministische Sperrdauer bei glatter Roter Karte (~70 % 2 Spiele, ~30 % 3 Spiele).
pub fn roll_red_card_duration(rng: &mut Rng) -> u8 {
    if rng.chance(0.70) {
        2
    } else {
        3
    }
}

/// Deterministische Verletzungsdauer (1–6 Spiele) mit realistischer Verteilung.
pub fn roll_injury_duration(rng: &mut Rng) -> u8 {
    let r = rng.f64();
    if r < 0.25 {
        1
    } else if r < 0.53 {
        2
    } else if r < 0.73 {
        3
    } else if r < 0.86 {
        4
    } else if r < 0.94 {
        5
    } else {
        6
    }
}

/// Plausible Verletzungsbezeichnung passend zur Ausfalldauer.
pub fn pick_injury_kind(matches_out: u8, rng: &mut Rng) -> &'static str {
    let pool: &[&str] = match matches_out {
        0..=2 => &["Oberschenkelzerrung", "Bänderdehnung", "Muskelverletzung"],
        3..=4 => &[
            "Muskelverletzung",
            "Sprunggelenkverletzung",
            "Bänderdehnung",
        ],
        _ => &[
            "Sprunggelenkverletzung",
            "Knieverletzung",
            "Muskelverletzung",
        ],
    };
    pool[rng.range(0, pool.len() as i32 - 1) as usize]
}

/// Erzeugt realistische Spielverletzungen (~0,14 pro Team/Spiel).
/// Berücksichtigt bereits erfolgte Platzverweise und Gelbe Karten, damit ein verletzter Spieler
/// ab seiner Verletzungsminute keine weiteren Ereignisse im selben Spiel hat.
fn gen_injuries(
    club_id: ClubId,
    starters: &[&Player],
    sent_off: &HashMap<PlayerId, u8>,
    existing_events: &[Event],
    rng: &mut Rng,
    out: &mut Vec<Event>,
) -> HashMap<PlayerId, u8> {
    let mut injured: HashMap<PlayerId, u8> = HashMap::new();
    if starters.is_empty() {
        return injured;
    }

    let mut latest_card_min: HashMap<PlayerId, u8> = HashMap::new();
    for e in existing_events {
        if e.club_id == club_id {
            if let EventKind::YellowCard { player } = &e.kind {
                latest_card_min
                    .entry(*player)
                    .and_modify(|m| *m = (*m).max(e.minute))
                    .or_insert(e.minute);
            }
        }
    }

    // ~13,5 % für 1. Verletzung, ~1,5 % für seltene 2. Verletzung -> ~0,14 pro Team/Spiel.
    let chances = [0.135f64, 0.015f64];
    for p_inj in chances {
        if !rng.chance(p_inj) {
            break;
        }
        let cands: Vec<&Player> = starters
            .iter()
            .copied()
            .filter(|p| !sent_off.contains_key(&p.id) && !injured.contains_key(&p.id))
            .filter(|p| latest_card_min.get(&p.id).copied().unwrap_or(0) < 88)
            .collect();
        if cands.is_empty() {
            break;
        }
        let weights: Vec<f64> = cands
            .iter()
            .map(|p| match p.position.line() {
                PositionGroup::Torwart => 0.35,
                PositionGroup::Verteidigung => 1.15,
                PositionGroup::Mittelfeld => 1.25,
                PositionGroup::Sturm => 1.10,
            })
            .collect();
        let Some(idx) = rng.weighted_index(&weights) else {
            break;
        };
        let p = cands[idx];
        let min_start = latest_card_min
            .get(&p.id)
            .map_or(8, |&m| m.saturating_add(1).max(8));
        if min_start > 89 {
            continue;
        }
        let minute = rng.range(min_start as i32, 89) as u8;
        let matches_out = roll_injury_duration(rng);
        let injury_kind = pick_injury_kind(matches_out, rng).to_string();
        injured.insert(p.id, minute);
        out.push(Event {
            minute,
            club_id,
            kind: EventKind::Injury {
                player: p.id,
                injury_kind: Some(injury_kind),
                matches_out: Some(matches_out),
            },
        });
    }

    injured
}

fn merge_unavailable(
    sent_off: &HashMap<PlayerId, u8>,
    injured: &HashMap<PlayerId, u8>,
) -> HashMap<PlayerId, u8> {
    let mut merged = sent_off.clone();
    for (&pid, &min) in injured {
        merged
            .entry(pid)
            .and_modify(|m| *m = (*m).min(min))
            .or_insert(min);
    }
    merged
}

fn man_down_fraction(sent_off: &HashMap<PlayerId, u8>) -> f64 {
    sent_off
        .values()
        .map(|&m| (90.0 - (m.min(90) as f64)) / 90.0)
        .sum::<f64>()
        .min(1.5)
}

fn draw_goal_minute(rng: &mut Rng) -> u8 {
    if rng.chance(0.06) {
        rng.range(91, 94) as u8
    } else {
        rng.range(1, 90) as u8
    }
}

fn gen_goals(
    club_id: ClubId,
    starters: &[&Player],
    own_sent_off: &HashMap<PlayerId, u8>,
    opp_id: ClubId,
    opp_starters: &[&Player],
    opp_sent_off: &HashMap<PlayerId, u8>,
    goals: u8,
    rng: &mut Rng,
    out: &mut Vec<Event>,
) {
    for _ in 0..goals {
        let minute = draw_goal_minute(rng);

        // Eigentor (~2,5 %, ohne Vorlage)
        if rng.chance(0.025) {
            if let Some(p) = pick_from_starters(
                opp_starters,
                None,
                opp_sent_off,
                minute,
                own_goal_pos_weight,
                0,
                |_| 1.0,
                rng,
            ) {
                out.push(Event {
                    minute,
                    club_id: opp_id,
                    kind: EventKind::Goal {
                        scorer: p.id,
                        assist: None,
                        penalty: false,
                        own_goal: true,
                    },
                });
                continue;
            }
        }

        // Elfmeter (~9 %, ohne Vorlage)
        let penalty = rng.chance(0.09);
        let Some(scorer) = pick_from_starters(
            starters,
            None,
            own_sent_off,
            minute,
            goal_pos_weight,
            2,
            goal_attr_factor,
            rng,
        ) else {
            continue;
        };

        // ~75 % der regulären Tore haben einen Vorlagengeber (nie identisch mit Schütze)
        let assist = if !penalty && rng.chance(0.75) {
            pick_from_starters(
                starters,
                Some(scorer.id),
                own_sent_off,
                minute,
                assist_pos_weight,
                2,
                assist_attr_factor,
                rng,
            )
            .map(|p| p.id)
        } else {
            None
        };

        out.push(Event {
            minute,
            club_id,
            kind: EventKind::Goal {
                scorer: scorer.id,
                assist,
                penalty,
                own_goal: false,
            },
        });
    }
}

/// Verteilt Team-Zweikämpfe (gesamt & gewonnen) konsistent auf die Startelf.
fn distribute_duels(
    starters: &[&Player],
    sent_off: &HashMap<PlayerId, u8>,
    team_duels_total: u16,
    team_duels_won: u16,
    rng: &mut Rng,
) -> HashMap<PlayerId, (u16, u16)> {
    let mut result: HashMap<PlayerId, (u16, u16)> = HashMap::new();
    if starters.is_empty() || team_duels_total == 0 {
        return result;
    }

    let weights: Vec<f64> = starters
        .iter()
        .map(|p| {
            let pos_w = match p.position {
                Position::TW => 0.15,
                Position::DM => 1.60,
                Position::IV => 1.45,
                Position::LV | Position::RV => 1.30,
                Position::LM | Position::RM => 1.25,
                Position::OM => 1.15,
                Position::ST => 0.95,
                Position::LF | Position::RF => 0.85,
            };
            let play_frac = sent_off
                .get(&p.id)
                .map_or(1.0, |&m| (m.max(5) as f64 / 90.0).min(1.0));
            let noise = (1.0 + rng.standard_normal() * 0.15).clamp(0.6, 1.4);
            (pos_w * duel_attr_factor(p) * play_frac * noise).max(0.05)
        })
        .collect();
    let total_w: f64 = weights.iter().sum();

    // Gesamt-Zweikämpfe aufteilen
    let mut totals: Vec<u16> = weights
        .iter()
        .map(|w| ((team_duels_total as f64) * (w / total_w)).floor() as u16)
        .collect();
    let n = totals.len();
    let mut rem = team_duels_total.saturating_sub(totals.iter().sum::<u16>());
    let mut idx = 0;
    while rem > 0 {
        totals[idx % n] += 1;
        rem -= 1;
        idx += 1;
    }

    // Gewonnene Zweikämpfe aufteilen (immer <= duels_total je Spieler)
    let win_ratio = team_duels_won as f64 / team_duels_total as f64;
    let mut won: Vec<u16> = totals
        .iter()
        .map(|&t| ((t as f64 * win_ratio).floor() as u16).min(t))
        .collect();
    let mut won_sum: u16 = won.iter().sum();

    // Restliche Siege verteilen
    let mut i = 0;
    while won_sum < team_duels_won && i < totals.len() * 4 {
        let j = i % totals.len();
        if won[j] < totals[j] {
            won[j] += 1;
            won_sum += 1;
        }
        i += 1;
    }
    while won_sum > team_duels_won && i < totals.len() * 8 {
        let j = i % totals.len();
        if won[j] > 0 {
            won[j] -= 1;
            won_sum -= 1;
        }
        i += 1;
    }

    for (k, p) in starters.iter().enumerate() {
        result.insert(p.id, (won[k], totals[k]));
    }
    result
}

fn event_sort_rank(kind: &EventKind) -> u8 {
    match kind {
        EventKind::Goal { .. } => 0,
        EventKind::YellowCard { .. } => 1,
        EventKind::RedCard { .. } => 2,
        EventKind::PenaltyMissed { .. } => 3,
        EventKind::Injury { .. } => 4,
        EventKind::Substitution { .. } => 5,
    }
}

pub fn simulate_match(home: &Club, away: &Club, rng: &mut Rng) -> MatchOutcome {
    simulate_match_with_options(home, away, SimOptions::default(), rng)
}

pub fn simulate_match_with_options(
    home: &Club,
    away: &Club,
    options: SimOptions,
    rng: &mut Rng,
) -> MatchOutcome {
    simulate_match_with_lineups(home, away, options, None, None, rng)
}

fn lineup_is_valid_for_club(club: &Club, ml: &MatchLineup) -> bool {
    if ml.starter_ids.len() != 11 {
        return false;
    }
    let mut seen: HashSet<PlayerId> = HashSet::with_capacity(11);
    ml.starter_ids.iter().all(|&pid| {
        seen.insert(pid)
            && club
                .players
                .iter()
                .find(|p| p.id == pid)
                .map_or(false, |p| p.is_available())
    })
}

pub fn simulate_match_with_lineups(
    home: &Club,
    away: &Club,
    options: SimOptions,
    home_lineup: Option<&MatchLineup>,
    away_lineup: Option<&MatchLineup>,
    rng: &mut Rng,
) -> MatchOutcome {
    let h_lineup = match home_lineup {
        Some(ml) if lineup_is_valid_for_club(home, ml) => evaluate_lineup(home, ml),
        _ => select_lineup(home, rng),
    };
    let a_lineup = match away_lineup {
        Some(ml) if lineup_is_valid_for_club(away, ml) => evaluate_lineup(away, ml),
        _ => select_lineup(away, rng),
    };

    let h_starters: Vec<&Player> = h_lineup
        .starters
        .iter()
        .filter_map(|id| home.players.iter().find(|p| p.id == *id))
        .collect();
    let a_starters: Vec<&Player> = a_lineup
        .starters
        .iter()
        .filter_map(|id| away.players.iter().find(|p| p.id == *id))
        .collect();

    let hr = h_lineup.ratings;
    let ar = a_lineup.ratings;

    let home_bonus = if options.neutral_venue {
        0.0
    } else {
        HOME_ADVANTAGE
    };
    let form_h = rng.standard_normal() * FORM_STD;
    let form_a = rng.standard_normal() * FORM_STD;

    let h_off = 0.55 * hr.att + 0.45 * hr.mid + home_bonus + form_h;
    let h_def = 0.60 * hr.def + 0.40 * hr.mid + home_bonus * 0.5 + form_h * 0.5;
    let a_off = 0.55 * ar.att + 0.45 * ar.mid + form_a;
    let a_def = 0.60 * ar.def + 0.40 * ar.mid + form_a * 0.5;

    let mut events = Vec::new();

    // 1. Disziplin (Karten) und Verletzungen bestimmen -> Unterzahl dämpft Chancen,
    //    vom Platz gestellte oder verletzte Spieler erhalten danach keine Ereignisse mehr.
    let h_sent_off = gen_discipline(home.id, &h_starters, a_off - h_def, rng, &mut events);
    let a_sent_off = gen_discipline(away.id, &a_starters, h_off - a_def, rng, &mut events);

    let mut injury_events = Vec::new();
    let h_injured = gen_injuries(
        home.id,
        &h_starters,
        &h_sent_off,
        &events,
        rng,
        &mut injury_events,
    );
    let a_injured = gen_injuries(
        away.id,
        &a_starters,
        &a_sent_off,
        &events,
        rng,
        &mut injury_events,
    );
    events.extend(injury_events);

    let h_unavailable = merge_unavailable(&h_sent_off, &h_injured);
    let a_unavailable = merge_unavailable(&a_sent_off, &a_injured);

    let h_man_down = man_down_fraction(&h_sent_off);
    let a_man_down = man_down_fraction(&a_sent_off);

    let h_att_mult = (1.0 - 0.22 * h_man_down).max(0.45);
    let a_att_mult = (1.0 - 0.22 * a_man_down).max(0.45);
    let h_opp_boost = (1.0 + 0.14 * a_man_down).min(1.35);
    let a_opp_boost = (1.0 + 0.14 * h_man_down).min(1.35);

    // 2. Torchancen aus Mannschaftsteilen + Heimvorteil + Tagesform + Unterzahl.
    let h_exp_chances =
        (BASE_CHANCES * (CHANCE_SLOPE * (h_off - a_def)).exp() * h_att_mult * h_opp_boost)
            .clamp(4.0, 20.0);
    let a_exp_chances =
        (BASE_CHANCES * (CHANCE_SLOPE * (a_off - h_def)).exp() * a_att_mult * a_opp_boost)
            .clamp(4.0, 20.0);

    let home_chances = rng.poisson(h_exp_chances).clamp(2, 24) as u8;
    let away_chances = rng.poisson(a_exp_chances).clamp(2, 24) as u8;

    // 3. Tore per Chancenverwertung (immer chances >= goals).
    let h_fin = hr.att + form_h * 0.4 - (0.55 * ar.gk + 0.45 * ar.def + form_a * 0.4);
    let a_fin = ar.att + form_a * 0.4 - (0.55 * hr.gk + 0.45 * hr.def + form_h * 0.4);
    let p_h = (BASE_CONVERSION * (CONVERSION_SLOPE * h_fin).exp()).clamp(0.05, 0.28);
    let p_a = (BASE_CONVERSION * (CONVERSION_SLOPE * a_fin).exp()).clamp(0.05, 0.28);

    let mut hg = 0u8;
    for _ in 0..home_chances {
        if rng.chance(p_h) && hg < 10 {
            hg += 1;
        }
    }
    let mut ag = 0u8;
    for _ in 0..away_chances {
        if rng.chance(p_a) && ag < 10 {
            ag += 1;
        }
    }

    // 4. Torereignisse (Schütze, Vorlage, Elfmeter, Eigentor) mit Minuten- und Ausfallschutz.
    gen_goals(
        home.id,
        &h_starters,
        &h_unavailable,
        away.id,
        &a_starters,
        &a_unavailable,
        hg,
        rng,
        &mut events,
    );
    gen_goals(
        away.id,
        &a_starters,
        &a_unavailable,
        home.id,
        &h_starters,
        &h_unavailable,
        ag,
        rng,
        &mut events,
    );

    events.sort_by_key(|e| (e.minute, event_sort_rank(&e.kind)));

    // 5. Zweikampfwerte (realistisch ~90–125 gesamt, Quoten korreliert mit MF + ABW + Tagesform).
    let total_duels = rng.range(92, 124) as u16;
    let h_duel_rating =
        0.55 * hr.mid + 0.45 * hr.def + home_bonus * 0.5 + form_h * 0.4 - 6.0 * h_man_down;
    let a_duel_rating = 0.55 * ar.mid + 0.45 * ar.def + form_a * 0.4 - 6.0 * a_man_down;
    let p_home_duel =
        (0.50 + 0.004 * (h_duel_rating - a_duel_rating) + rng.standard_normal() * 0.025)
            .clamp(0.38, 0.62);
    let home_duels_won = ((total_duels as f64) * p_home_duel).round() as u16;
    let away_duels_won = total_duels.saturating_sub(home_duels_won);

    // 6. Karten aus Ereignissen zählen (100 % Konsistenz zwischen MatchStats und Events).
    let (mut home_yellow_cards, mut away_yellow_cards, mut home_red_cards, mut away_red_cards) =
        (0u8, 0u8, 0u8, 0u8);
    for e in &events {
        match &e.kind {
            EventKind::YellowCard { .. } => {
                if e.club_id == home.id {
                    home_yellow_cards = home_yellow_cards.saturating_add(1);
                } else {
                    away_yellow_cards = away_yellow_cards.saturating_add(1);
                }
            }
            EventKind::RedCard { .. } => {
                if e.club_id == home.id {
                    home_red_cards = home_red_cards.saturating_add(1);
                } else {
                    away_red_cards = away_red_cards.saturating_add(1);
                }
            }
            _ => {}
        }
    }

    // 7. Spieler-Statistik-Deltas akkumulieren (Einsätze, Tore, Vorlagen, Karten, Zweikämpfe).
    let h_duels = distribute_duels(
        &h_starters,
        &h_unavailable,
        total_duels,
        home_duels_won,
        rng,
    );
    let a_duels = distribute_duels(
        &a_starters,
        &a_unavailable,
        total_duels,
        away_duels_won,
        rng,
    );

    let mut delta_map: HashMap<(ClubId, PlayerId), PlayerStats> = HashMap::new();
    for p in &h_starters {
        let (dw, dt) = h_duels.get(&p.id).copied().unwrap_or((0, 0));
        delta_map.insert(
            (home.id, p.id),
            PlayerStats {
                appearances: 1,
                duels_won: dw,
                duels_total: dt,
                ..PlayerStats::default()
            },
        );
    }
    for p in &a_starters {
        let (dw, dt) = a_duels.get(&p.id).copied().unwrap_or((0, 0));
        delta_map.insert(
            (away.id, p.id),
            PlayerStats {
                appearances: 1,
                duels_won: dw,
                duels_total: dt,
                ..PlayerStats::default()
            },
        );
    }
    accumulate_event_stats(&events, &mut delta_map);

    let mut player_deltas: Vec<(ClubId, PlayerId, PlayerStats)> = delta_map
        .into_iter()
        .map(|((cid, pid), st)| (cid, pid, st))
        .collect();
    player_deltas.sort_by_key(|(cid, pid, _)| (*cid, *pid));

    // Tore aus den Ereignissen ableiten, damit Ergebnis und Ticker immer konsistent sind.
    let (home_goals, away_goals) = score_from_events(home.id, away.id, &events);
    let stats = MatchStats {
        home_chances: home_chances.max(home_goals),
        away_chances: away_chances.max(away_goals),
        home_duels_won,
        away_duels_won,
        home_yellow_cards,
        away_yellow_cards,
        home_red_cards,
        away_red_cards,
    };

    MatchOutcome {
        home_goals,
        away_goals,
        events,
        stats,
        player_deltas,
    }
}

/// Extrahiert Spieler-Statistiken (Tore, Vorlagen, Karten) aus beliebigen Spielereignissen.
pub fn accumulate_event_stats(
    events: &[Event],
    delta_map: &mut HashMap<(ClubId, PlayerId), PlayerStats>,
) {
    for e in events {
        match &e.kind {
            EventKind::Goal {
                scorer,
                assist,
                own_goal,
                ..
            } => {
                if !own_goal {
                    delta_map.entry((e.club_id, *scorer)).or_default().goals += 1;
                    if let Some(a) = assist {
                        delta_map.entry((e.club_id, *a)).or_default().assists += 1;
                    }
                }
            }
            EventKind::YellowCard { player } => {
                delta_map
                    .entry((e.club_id, *player))
                    .or_default()
                    .yellow_cards += 1;
            }
            EventKind::RedCard { player } => {
                delta_map.entry((e.club_id, *player)).or_default().red_cards += 1;
            }
            _ => {}
        }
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
