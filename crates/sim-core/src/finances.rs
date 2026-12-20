//! Glaubhaftes, einfaches Klub-Finanzmodell (Spieltags-Einnahmen, laufende Kosten & Saison-TV-Prämien).
//!
//! Grundprinzip:
//! - Laufende Spieltagskosten (Gehälter & Spielbetrieb) skalieren mit der wirtschaftlichen Größe
//!   des Klubs (65 % Referenzbudget `default_budget(strength)` + 35 % normierter Kader-Marktwert).
//! - Heimspiele bringen Ticket-/Stadioneinnahmen (proportional zu den Spieltagskosten + Prestige-Bonus).
//! - Ergebnis-Prämien belohnen Siege deutlich (auch auswärts positiv), Remis mit 35 % der Siegprämie
//!   (daheim leicht positiv bis neutral, auswärts leicht negativ) und Niederlagen mit 0 € (Netto-Minus).
//! - Pokal-, Europa-League- und Champions-League-Partien bieten spürbar höhere Prämien.
//! - Am Saisonende ersetzt eine platzierungs- und erfolgsabhängige TV-/Titelprämie die frühere Pauschale.
use crate::data::default_budget;
use crate::model::*;
use std::collections::{HashMap, HashSet};

/// Anteil der wirtschaftlichen Basis als laufende Kosten pro Spieltag (~1,15 % -> ~39–44 % pro Liga-Saison).
pub const OPERATING_COST_RATE: f64 = 0.0115;
/// Basis-Heimspieleinnahme als Anteil der eigenen laufenden Spieltagskosten (~42 %).
pub const HOME_GATE_BASE_RATE: f64 = 0.42;
/// Basis-Siegprämie als Vielfaches der eigenen laufenden Spieltagskosten (vor Wettbewerbsfaktor).
pub const WIN_BONUS_BASE_MULT: f64 = 1.56;
/// Unentschieden-Prämie als Anteil der Siegprämie (35 %).
pub const DRAW_BONUS_SHARE: f64 = 0.35;
/// Minimale laufende Spieltagskosten pro Spiel (Schutz für sehr kleine Vereine).
pub const MIN_MATCHDAY_COST: u64 = 50_000;

/// Wettbewerbskategorie für die Spieltags-Abrechnung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchFinanceKind {
    /// Top-5-Erstliga (Bundesliga, Premier League, LaLiga, Serie A, Ligue 1).
    TopLeagueTier1,
    /// Weitere europäische Erstliga (Eredivisie, Primeira Liga, Süper Lig, …).
    OtherLeagueTier1,
    /// Zweite Liga (2. Bundesliga, Championship, LaLiga 2, Serie B).
    LeagueTier2,
    /// Relegation / Aufstiegs-Playoffs.
    Postseason,
    /// Nationaler Pokal (DFB-Pokal, FA Cup, Copa del Rey, Coppa Italia, …).
    NationalCup,
    /// UEFA Europa League.
    EuropaLeague,
    /// UEFA Champions League.
    ChampionsLeague,
}

impl MatchFinanceKind {
    /// Bestimmt die Finanzkategorie einer Liga anhand von ID und Tier.
    pub fn from_league(league_id: &str, tier: u8) -> Self {
        if tier >= 2 {
            MatchFinanceKind::LeagueTier2
        } else if is_top5_league(league_id) {
            MatchFinanceKind::TopLeagueTier1
        } else {
            MatchFinanceKind::OtherLeagueTier1
        }
    }

    /// Bestimmt die Finanzkategorie eines Pokal-/Europapokal-Wettbewerbs anhand seiner ID.
    pub fn from_competition(comp_id: &str) -> Self {
        match comp_id {
            "champions-league" => MatchFinanceKind::ChampionsLeague,
            "europa-league" => MatchFinanceKind::EuropaLeague,
            _ => MatchFinanceKind::NationalCup,
        }
    }

    /// Multiplikator auf die Ergebnis-Prämie (Sieg / Remis).
    pub fn result_factor(self) -> f64 {
        match self {
            MatchFinanceKind::ChampionsLeague => 1.55,
            MatchFinanceKind::EuropaLeague => 1.25,
            MatchFinanceKind::NationalCup => 1.10,
            MatchFinanceKind::TopLeagueTier1 => 1.00,
            MatchFinanceKind::OtherLeagueTier1 => 0.93,
            MatchFinanceKind::Postseason => 0.95,
            MatchFinanceKind::LeagueTier2 => 0.86,
        }
    }

    /// Prestige-Multiplikator auf die Heimspiel-Ticket-/Stadioneinnahmen.
    pub fn home_gate_prestige(self) -> f64 {
        match self {
            MatchFinanceKind::ChampionsLeague => 1.30,
            MatchFinanceKind::EuropaLeague => 1.18,
            MatchFinanceKind::NationalCup => 1.10,
            MatchFinanceKind::TopLeagueTier1 => 1.08,
            MatchFinanceKind::Postseason => 1.08,
            MatchFinanceKind::OtherLeagueTier1 => 1.00,
            MatchFinanceKind::LeagueTier2 => 0.95,
        }
    }
}

/// Prüft, ob eine Liga-ID zu den Top-5-Ligen Europas gehört.
pub fn is_top5_league(league_id: &str) -> bool {
    matches!(
        league_id,
        "bundesliga" | "premier-league" | "laliga" | "serie-a" | "ligue-1"
    )
}

/// Ergebnis aus Sicht eines Vereins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchResultKind {
    Win,
    Draw,
    Loss,
}

/// Berechnete Spieltags-Abrechnung für einen einzelnen Verein.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClubMatchFinance {
    pub home_income: u64,
    pub result_bonus: u64,
    pub operating_cost: u64,
}

impl ClubMatchFinance {
    pub fn total_income(self) -> u64 {
        self.home_income.saturating_add(self.result_bonus)
    }

    pub fn net(self) -> i64 {
        (self.total_income() as i128 - self.operating_cost as i128)
            .clamp(i64::MIN as i128, i64::MAX as i128) as i64
    }
}

/// Rundet Beträge auf saubere Schritte (10.000 € für Spieltags-Buchungen).
fn round_10k(val: f64) -> u64 {
    if val <= 0.0 {
        return 0;
    }
    ((val / 10_000.0).round() as u64) * 10_000
}

/// Rundet Saisonabschluss-Prämien auf saubere 50.000-€-Schritte.
fn round_50k(val: f64) -> u64 {
    if val <= 0.0 {
        return 0;
    }
    ((val / 50_000.0).round() as u64) * 50_000
}

/// Wirtschaftliche Referenzbasis eines Klubs:
/// Gewichteter Mix aus Referenzbudget `default_budget(club.strength)` (65 %) und normiertem
/// tatsächlichem Kader-Marktwert (`0.25 * sum(market_value)`, 35 %), gedeckelt auf `[0.5x, 2.0x]`
/// des Referenzbudgets. Teure Star-Kader verursachen dadurch spürbar höhere laufende Kosten.
pub fn club_economic_base(club: &Club) -> f64 {
    let ref_budget = default_budget(club.strength) as f64;
    let squad_value: u64 = club
        .players
        .iter()
        .fold(0u64, |acc, p| acc.saturating_add(p.market_value));
    let normalized_squad = squad_value as f64 * 0.25;
    let raw = if squad_value > 0 {
        0.65 * ref_budget + 0.35 * normalized_squad
    } else {
        ref_budget
    };
    raw.clamp(ref_budget * 0.50, ref_budget * 2.00)
}

/// Berechnet die laufenden Spieltagskosten (Gehälter & Spielbetrieb) für ein Spiel.
pub fn matchday_operating_cost(club: &Club) -> u64 {
    round_10k(club_economic_base(club) * OPERATING_COST_RATE).max(MIN_MATCHDAY_COST)
}

/// Bestimmt das sportliche Ergebnis `(home_result, away_result)` eines gewerteten Spiels.
/// Bei K.o.-Spielen zählt `winner` (inkl. Verlängerung/Elfmeterschießen) als Sieg.
pub fn match_result_kinds(m: &Match) -> (MatchResultKind, MatchResultKind) {
    if let Some(w) = m.winner {
        if w == m.home {
            return (MatchResultKind::Win, MatchResultKind::Loss);
        }
        if w == m.away {
            return (MatchResultKind::Loss, MatchResultKind::Win);
        }
    }
    if m.home_goals > m.away_goals {
        (MatchResultKind::Win, MatchResultKind::Loss)
    } else if m.away_goals > m.home_goals {
        (MatchResultKind::Loss, MatchResultKind::Win)
    } else {
        (MatchResultKind::Draw, MatchResultKind::Draw)
    }
}

/// Berechnet Einnahmen & Ausgaben eines Vereins für ein einzelnes Spiel.
pub fn compute_club_match_finance(
    club: &Club,
    kind: MatchFinanceKind,
    is_home: bool,
    neutral_venue: bool,
    result: MatchResultKind,
) -> ClubMatchFinance {
    let operating_cost = matchday_operating_cost(club);
    let cost_f = operating_cost as f64;

    let home_income = if neutral_venue {
        // Neutrales Finale: beide Finalisten teilen sich die Stadioneinnahmen (je 50 %).
        round_10k(cost_f * HOME_GATE_BASE_RATE * kind.home_gate_prestige() * 0.5)
    } else if is_home {
        round_10k(cost_f * HOME_GATE_BASE_RATE * kind.home_gate_prestige())
    } else {
        0
    };

    let full_win_bonus = cost_f * WIN_BONUS_BASE_MULT * kind.result_factor();
    let result_bonus = match result {
        MatchResultKind::Win => round_10k(full_win_bonus),
        MatchResultKind::Draw => round_10k(full_win_bonus * DRAW_BONUS_SHARE),
        MatchResultKind::Loss => 0,
    };

    ClubMatchFinance {
        home_income,
        result_bonus,
        operating_cost,
    }
}

/// Wendet eine berechnete Spieltags-Abrechnung sicher auf Budget und Saisonstatistik eines Vereins an.
pub fn apply_club_match_finance(club: &mut Club, mf: ClubMatchFinance) {
    let income = mf.total_income();
    club.budget = club
        .budget
        .saturating_add(income)
        .saturating_sub(mf.operating_cost);
    club.season_finance.match_income = club.season_finance.match_income.saturating_add(income);
    club.season_finance.operating_expenses = club
        .season_finance
        .operating_expenses
        .saturating_add(mf.operating_cost);
}

/// Berechnet die platzierungsabhängige TV- & Tabellenplatz-Prämie einer Liga für Rang `rank` (1-basiert).
pub fn league_tv_bonus(
    club_strength: u8,
    league_id: &str,
    tier: u8,
    rank: usize,
    total_clubs: usize,
) -> u64 {
    let ref_budget = default_budget(club_strength) as f64;
    let rank_ratio = if total_clubs > 1 {
        let clamped_rank = rank.clamp(1, total_clubs);
        1.0 - (clamped_rank - 1) as f64 / (total_clubs - 1) as f64
    } else {
        1.0
    };
    // Staffelung: letzter Platz ~2,0 %, Mittelfeld ~4,8 %, Meister ~10,0 % des Referenzbudgets.
    let share = 0.020 + 0.080 * rank_ratio.powf(1.5);
    let tier_mult = if tier >= 2 {
        0.85
    } else if is_top5_league(league_id) {
        1.00
    } else {
        0.90
    };
    round_50k(ref_budget * share * tier_mult).max(200_000)
}

/// Berechnet den Meister-Titelbonus einer Liga.
pub fn league_champion_bonus(club_strength: u8, tier: u8) -> u64 {
    let ref_budget = default_budget(club_strength) as f64;
    let raw = if tier <= 1 {
        (ref_budget * 0.035).clamp(400_000.0, 8_000_000.0)
    } else {
        (ref_budget * 0.035).clamp(250_000.0, 2_500_000.0)
    };
    round_50k(raw)
}

/// Berechnet den Aufstiegs-Bonus für Aufsteiger in die 1. Liga.
pub fn promotion_bonus(club_strength: u8) -> u64 {
    let ref_budget = default_budget(club_strength) as f64;
    round_50k((ref_budget * 0.04).clamp(400_000.0, 4_000_000.0))
}

/// Berechnet die Pokal-/Europapokal-Finalprämie (Sieger & optional Finalist).
pub fn cup_final_bonuses(
    comp_id: &str,
    winner_strength: u8,
    runner_up_strength: Option<u8>,
) -> (u64, u64) {
    let w_ref = default_budget(winner_strength) as f64;
    let r_ref = runner_up_strength.map(|rs| default_budget(rs) as f64);
    match comp_id {
        "champions-league" => {
            let w = round_50k((w_ref * 0.08).clamp(4_000_000.0, 14_000_000.0));
            let r = r_ref
                .map(|rr| round_50k((rr * 0.04).clamp(2_000_000.0, 7_000_000.0)))
                .unwrap_or(0);
            (w, r)
        }
        "europa-league" => {
            let w = round_50k((w_ref * 0.06).clamp(2_500_000.0, 8_000_000.0));
            let r = r_ref
                .map(|rr| round_50k((rr * 0.03).clamp(1_250_000.0, 4_000_000.0)))
                .unwrap_or(0);
            (w, r)
        }
        _ => {
            let w = round_50k((w_ref * 0.035).clamp(500_000.0, 4_500_000.0));
            let r = r_ref
                .map(|rr| round_50k((rr * 0.0175).clamp(250_000.0, 2_250_000.0)))
                .unwrap_or(0);
            (w, r)
        }
    }
}

/// Moderate Basis-Auffrischung für externe Wettbewerbsteilnehmer ohne aktive Liga.
pub fn external_club_season_bonus(club_strength: u8) -> u64 {
    round_50k(default_budget(club_strength) as f64 * 0.04).max(200_000)
}

/// Kompakte Übersicht der Saisonabschluss-Ausschüttung je Liga (für `SeasonEndModal`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LeaguePayoutPreview {
    pub champion_bonus: u64,
    pub total_tv_payout: u64,
}

/// Berechnet alle Saisonabschluss-Prämien (TV-/Tabellenplatz + Meister + Aufstieg + Pokal/Europa)
/// für alle Vereine sowie die Liga-Vorschauwerte.
pub fn compute_season_payouts(
    leagues: &[League],
    tables: &[Vec<crate::table::TableRow>],
    external_clubs: &[Club],
    promoted_ids: &HashSet<ClubId>,
    cups: &[crate::season::CupSeasonSummary],
) -> (HashMap<ClubId, u64>, HashMap<String, LeaguePayoutPreview>) {
    let mut strength_by_id: HashMap<ClubId, u8> = HashMap::new();
    for c in leagues
        .iter()
        .flat_map(|l| l.clubs.iter())
        .chain(external_clubs.iter())
    {
        strength_by_id.insert(c.id, c.strength);
    }

    let mut payout_by_club: HashMap<ClubId, u64> = HashMap::new();
    let mut league_previews: HashMap<String, LeaguePayoutPreview> = HashMap::new();

    for (idx, league) in leagues.iter().enumerate() {
        let Some(tbl) = tables.get(idx) else {
            continue;
        };
        let total = tbl.len();
        let mut total_tv = 0u64;
        let mut champ_total = 0u64;

        for (pos, row) in tbl.iter().enumerate() {
            let rank = pos + 1;
            let strength = strength_by_id.get(&row.club_id).copied().unwrap_or(65);
            let tv = league_tv_bonus(strength, &league.id, league.tier, rank, total);
            total_tv = total_tv.saturating_add(tv);
            let mut club_bonus = tv;

            if rank == 1 {
                let title = league_champion_bonus(strength, league.tier);
                club_bonus = club_bonus.saturating_add(title);
                champ_total = club_bonus;
            }
            if promoted_ids.contains(&row.club_id) {
                club_bonus = club_bonus.saturating_add(promotion_bonus(strength));
            }
            *payout_by_club.entry(row.club_id).or_insert(0) += club_bonus;
        }

        league_previews.insert(
            league.id.clone(),
            LeaguePayoutPreview {
                champion_bonus: champ_total,
                total_tv_payout: total_tv,
            },
        );
    }

    for ext in external_clubs {
        let base = external_club_season_bonus(ext.strength);
        *payout_by_club.entry(ext.id).or_insert(0) += base;
    }

    for cup in cups {
        let w_str = strength_by_id
            .get(&cup.winner.club_id)
            .copied()
            .unwrap_or(75);
        let r_str = cup
            .runner_up
            .as_ref()
            .and_then(|r| strength_by_id.get(&r.club_id).copied());
        let (w_bonus, r_bonus) = cup_final_bonuses(&cup.competition_id, w_str, r_str);
        *payout_by_club.entry(cup.winner.club_id).or_insert(0) += w_bonus;
        if let Some(ru) = &cup.runner_up {
            if r_bonus > 0 {
                *payout_by_club.entry(ru.club_id).or_insert(0) += r_bonus;
            }
        }
    }

    (payout_by_club, league_previews)
}
