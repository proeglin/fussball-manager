use serde::{Deserialize, Serialize};

pub type ClubId = u32;
pub type PlayerId = u32;
pub type MatchId = u32;
pub type LeagueId = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Position {
    GK,
    DF,
    MF,
    FW,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Player {
    pub id: PlayerId,
    pub name: String,
    pub position: Position,
    pub age: u8,
    /// Geburtsdatum (ISO), falls bekannt.
    #[serde(default)]
    pub birth_date: Option<String>,
    /// ID des Spielers bei TheSportsDB (zum Nachladen von Details).
    #[serde(default)]
    pub api_id: Option<String>,
    /// Gesamtstärke 1–99.
    pub overall: u8,
    /// Marktwert in Euro.
    pub market_value: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Club {
    pub id: ClubId,
    pub name: String,
    pub short: String,
    pub league_id: LeagueId,
    /// Grundstärke aus den Ligadaten (Orientierung, die Simulation nutzt den Kader).
    pub strength: u8,
    /// Transferbudget in Euro.
    pub budget: u64,
    pub players: Vec<Player>,
}

/// `club_id` ist der Verein, dem das Ereignis zugeordnet wird.
/// Beim Eigentor ist das der Verein des Spielers (das Tor zählt für den Gegner).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum EventKind {
    Goal {
        scorer: PlayerId,
        #[serde(default)]
        assist: Option<PlayerId>,
        #[serde(default)]
        penalty: bool,
        #[serde(default)]
        own_goal: bool,
    },
    YellowCard {
        player: PlayerId,
    },
    RedCard {
        player: PlayerId,
    },
    Substitution {
        player_out: PlayerId,
        player_in: PlayerId,
    },
    Injury {
        player: PlayerId,
    },
    PenaltyMissed {
        player: PlayerId,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Event {
    pub minute: u8,
    pub club_id: ClubId,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchStatus {
    Scheduled,
    Played,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Match {
    pub id: MatchId,
    pub league_id: LeagueId,
    pub matchday: u16,
    pub home: ClubId,
    pub away: ClubId,
    pub status: MatchStatus,
    pub home_goals: u8,
    pub away_goals: u8,
    pub events: Vec<Event>,
    /// true = Ergebnis per Live-Ticker eingegeben, false = automatisch simuliert.
    pub manual: bool,
    /// Ansetzungsdatum (YYYY-MM-DD), falls im Spielplan hinterlegt.
    #[serde(default)]
    pub date: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct League {
    pub id: LeagueId,
    pub name: String,
    pub country: String,
    pub tier: u8,
    pub season: String,
    pub clubs: Vec<Club>,
    pub fixtures: Vec<Match>,
    pub matchday_count: u16,
}

impl League {
    pub fn club(&self, id: ClubId) -> Option<&Club> {
        self.clubs.iter().find(|c| c.id == id)
    }
}
