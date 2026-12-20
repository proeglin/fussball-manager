//! Transferlogik: Spieler wechseln zwischen Vereinen (auch ligaübergreifend).
use crate::model::*;
use crate::state::GameState;
use serde::{de, Deserialize, Deserializer, Serialize};
use std::cmp::Ordering;

pub const MIN_SQUAD: usize = 16;
pub const MAX_SQUAD: usize = 40;
/// Der abgebende Verein verlangt mindestens diesen Anteil des Marktwerts.
pub const MIN_FEE_FACTOR: f64 = 0.9;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TransferRecord {
    pub matchday: u16,
    pub player_id: PlayerId,
    pub player_name: String,
    pub from_club: ClubId,
    pub to_club: ClubId,
    pub fee: u64,
}

/// Flexibler Positionsfilter für den Transfermarkt: unterstützt Einzelpositionen (`IV`, `LV`, `DM`, …)
/// sowie Mannschaftsteile (`TW`/`Torwart`, `ABW`/`Verteidigung`, `MF`/`Mittelfeld`, `ST_GRP`/`Sturm`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositionFilter {
    Exact(Position),
    Group(PositionGroup),
}

impl PositionFilter {
    pub fn matches(self, pos: Position) -> bool {
        match self {
            PositionFilter::Exact(p) => pos == p,
            PositionFilter::Group(g) => pos.line() == g,
        }
    }

    pub fn from_str_compat(raw: &str) -> Option<Self> {
        let s = raw.trim();
        match s.to_ascii_uppercase().as_str() {
            "TORWART" | "GK" => Some(PositionFilter::Group(PositionGroup::Torwart)),
            "ABW" | "VERTEIDIGUNG" | "DEF" | "DF" => {
                Some(PositionFilter::Group(PositionGroup::Verteidigung))
            }
            "MF" | "MITTELFELD" | "MID" => Some(PositionFilter::Group(PositionGroup::Mittelfeld)),
            "ST_GRP" | "STURM" | "ATT" | "FW" => Some(PositionFilter::Group(PositionGroup::Sturm)),
            _ => Position::from_str_compat(s).map(PositionFilter::Exact),
        }
    }
}

impl<'de> Deserialize<'de> for PositionFilter {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        PositionFilter::from_str_compat(&s)
            .ok_or_else(|| de::Error::custom(format!("Unbekannter Positionsfilter '{s}'")))
    }
}

/// Berechnet die realistische Ablöseforderung aus Marktwert und Vertrags-Restlaufzeit.
/// - `contract_until <= season_year`: ablösefrei (`0 €`).
/// - `contract_until == season_year + 1` (letztes Vertragsjahr): deutlicher Rabatt (~55 %).
/// - `2..=3` Jahre Restlaufzeit: ~100 % des Marktwerts.
/// - `>= 4` Jahre Restlaufzeit: leichter Aufschlag (~115 %).
pub fn transfer_fee(market_value: u64, contract_until: u16, season_year: u16) -> u64 {
    let years_left = contract_until.saturating_sub(season_year);
    let factor = match years_left {
        0 => return 0,
        1 => 0.55,
        2 | 3 => return market_value,
        _ => 1.15,
    };
    let raw = market_value as f64 * factor;
    let step = if raw >= 1_000_000.0 {
        100_000.0
    } else {
        50_000.0
    };
    (((raw / step).round() as u64) * step as u64).max(50_000)
}

/// Berechnet das neue Vertragsende beim Käuferverein nach einem Transfer (`season_year + 3..=5` je nach Alter).
pub fn new_contract_until(age: u8, season_year: u16) -> u16 {
    let years = match age {
        0..=24 => 5,
        25..=29 => 4,
        _ => 3,
    };
    season_year.saturating_add(years)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarketSortBy {
    #[default]
    MarketValue,
    Age,
    Position,
    Strength,
    ContractUntil,
    Club,
    TransferFee,
    Name,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortDir {
    Asc,
    #[default]
    Desc,
}

/// Taktische Reihenfolge für die Positionssortierung im Transfermarkt (`TW -> RF`).
pub fn position_sort_rank(pos: Position) -> u8 {
    match pos {
        Position::TW => 0,
        Position::IV => 1,
        Position::LV => 2,
        Position::RV => 3,
        Position::DM => 4,
        Position::OM => 5,
        Position::LM => 6,
        Position::RM => 7,
        Position::ST => 8,
        Position::LF => 9,
        Position::RF => 10,
    }
}

fn cmp_str_ci(a: &str, b: &str) -> Ordering {
    let a_empty = a.trim().is_empty();
    let b_empty = b.trim().is_empty();
    match (a_empty, b_empty) {
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct MarketFilter {
    pub league_id: Option<LeagueId>,
    pub club_id: Option<ClubId>,
    pub position: Option<PositionFilter>,
    pub min_overall: Option<u8>,
    pub max_value: Option<u64>,
    pub name: Option<String>,
    /// Nur auslaufende/ablösefreie Verträge (`contract_until <= season_year + 1`).
    #[serde(default)]
    pub expiring_only: bool,
    pub limit: Option<usize>,
    /// Sortierspalte über den gesamten gefilterten Spielerpool (Default: `market_value`).
    #[serde(default)]
    pub sort_by: Option<MarketSortBy>,
    /// Sortierrichtung (`asc` oder `desc`, Default: `desc`).
    #[serde(default)]
    pub sort_dir: Option<SortDir>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MarketEntry {
    #[serde(flatten)]
    pub player: Player,
    pub club_id: ClubId,
    pub club_name: String,
    pub league_id: LeagueId,
    /// Tatsächliche Ablöseforderung inkl. Vertragslaufzeit-Modifikator (0 € bei ablösefrei).
    pub transfer_fee: u64,
}

pub fn search_market(state: &GameState, f: &MarketFilter) -> Vec<MarketEntry> {
    let needle = f.name.as_ref().map(|n| n.to_lowercase());
    let season_year = state.season_year;
    // Auch Wettbewerbsteilnehmer außerhalb der gewählten Ligen sind Teil des Marktes (league_id = ihre Herkunftsliga, "extern" bei Europapokal-Gästen).
    let mut out: Vec<MarketEntry> = state
        .leagues
        .iter()
        .flat_map(|l| l.clubs.iter())
        .chain(state.external_clubs.iter())
        .filter(|c| f.league_id.as_ref().map_or(true, |id| &c.league_id == id))
        .filter(|c| f.club_id.map_or(true, |id| c.id == id))
        .flat_map(|c| {
            c.players.iter().map(move |p| MarketEntry {
                transfer_fee: transfer_fee(p.market_value, p.contract_until, season_year),
                player: p.clone(),
                club_id: c.id,
                club_name: c.name.clone(),
                league_id: c.league_id.clone(),
            })
        })
        .filter(|e| f.position.map_or(true, |pf| pf.matches(e.player.position)))
        .filter(|e| f.min_overall.map_or(true, |m| e.player.overall >= m))
        .filter(|e| f.max_value.map_or(true, |m| e.player.market_value <= m))
        .filter(|e| !f.expiring_only || e.player.contract_until <= season_year + 1)
        .filter(|e| {
            needle
                .as_ref()
                .map_or(true, |n| e.player.name.to_lowercase().contains(n))
        })
        .collect();
    let sort_by = f.sort_by.unwrap_or_default();
    let sort_dir = f.sort_dir.unwrap_or_default();
    out.sort_by(|a, b| {
        let primary = match sort_by {
            MarketSortBy::MarketValue => a.player.market_value.cmp(&b.player.market_value),
            MarketSortBy::TransferFee => a.transfer_fee.cmp(&b.transfer_fee),
            MarketSortBy::Age => a.player.age.cmp(&b.player.age),
            MarketSortBy::Strength => a.player.overall.cmp(&b.player.overall),
            MarketSortBy::ContractUntil => a.player.contract_until.cmp(&b.player.contract_until),
            MarketSortBy::Position => {
                position_sort_rank(a.player.position).cmp(&position_sort_rank(b.player.position))
            }
            MarketSortBy::Club => cmp_str_ci(&a.club_name, &b.club_name),
            MarketSortBy::Name => cmp_str_ci(&a.player.name, &b.player.name),
        };
        let ordered = match sort_dir {
            SortDir::Asc => primary,
            SortDir::Desc => primary.reverse(),
        };
        ordered
            .then_with(|| b.player.market_value.cmp(&a.player.market_value))
            .then_with(|| a.player.id.cmp(&b.player.id))
    });
    out.truncate(f.limit.unwrap_or(100));
    out
}

/// Führt einen Transfer aus. `fee` = None -> berechnete Ablöseforderung (`transfer_fee`).
pub fn transfer(
    state: &mut GameState,
    player_id: PlayerId,
    to_club: ClubId,
    fee: Option<u64>,
) -> Result<TransferRecord, String> {
    let (from_club, value, contract_until, name) = {
        let (club, p) = state
            .find_player(player_id)
            .ok_or("Spieler nicht gefunden")?;
        (club.id, p.market_value, p.contract_until, p.name.clone())
    };
    if from_club == to_club {
        return Err("Spieler gehört bereits diesem Verein".into());
    }
    let asking_fee = transfer_fee(value, contract_until, state.season_year);
    let fee = fee.unwrap_or(asking_fee);
    let min_fee = if asking_fee == 0 {
        0
    } else {
        (asking_fee as f64 * MIN_FEE_FACTOR) as u64
    };
    if fee < min_fee {
        return Err(format!("Angebot zu niedrig (mindestens {min_fee} €)"));
    }
    {
        let buyer = state
            .club_any(to_club)
            .ok_or("Käuferverein nicht gefunden")?;
        let seller = state
            .club_any(from_club)
            .ok_or("Verkäuferverein nicht gefunden")?;
        if buyer.budget < fee {
            return Err("Budget des Käufers reicht nicht".into());
        }
        if buyer.players.len() >= MAX_SQUAD {
            return Err(format!("Kader des Käufers ist voll ({MAX_SQUAD})"));
        }
        if seller.players.len() <= MIN_SQUAD {
            return Err(format!(
                "Verkäufer würde unter Mindestkader ({MIN_SQUAD}) fallen"
            ));
        }
    }

    let season_year = state.season_year;
    let mut player = {
        let seller = state.find_club_mut(from_club).unwrap();
        let pos = seller
            .players
            .iter()
            .position(|p| p.id == player_id)
            .unwrap();
        seller.budget = seller.budget.saturating_add(fee);
        seller.season_finance.transfer_net = seller
            .season_finance
            .transfer_net
            .saturating_add(fee as i64);
        seller.players.remove(pos)
    };
    player.contract_until = new_contract_until(player.age, season_year);
    let buyer = state.find_club_mut(to_club).unwrap();
    buyer.budget = buyer.budget.saturating_sub(fee);
    buyer.season_finance.transfer_net =
        buyer.season_finance.transfer_net.saturating_sub(fee as i64);
    buyer.players.push(player);

    let record = TransferRecord {
        matchday: state.current_matchday,
        player_id,
        player_name: name,
        from_club,
        to_club,
        fee,
    };
    state.transfers.push(record.clone());
    Ok(record)
}
