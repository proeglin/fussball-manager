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
    /// Kalenderschritt (1-basiert), in dem das Spiel stattfindet.
    #[serde(default)]
    pub step: u16,
    /// Sieger bei K.o.-Spielen (auch nach Verlängerung/Elfmeterschießen).
    #[serde(default)]
    pub winner: Option<ClubId>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoundPhase {
    LeaguePhase,
    Knockout,
}

/// Runde eines Pokal-/Europapokal-Wettbewerbs (statt Spieltag einer Liga).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Round {
    /// 1-basiert, durchgehend über Ligaphase und K.o.-Runden.
    pub number: u16,
    pub name: String,
    pub date: Option<String>,
    pub phase: RoundPhase,
    /// Kalenderschritt, dem die Runde zugeordnet ist.
    pub step: u16,
    /// Anzahl Teams, die nach der K.o.-Runde noch dabei sind.
    pub survivors: u16,
    /// Ob die Paarungen schon ausgelost sind (K.o.-Runden entstehen aus den Siegern der Vorrunde).
    pub generated: bool,
    /// Vereine mit Freilos in dieser Runde (sie sind automatisch weiter).
    pub byes: Vec<ClubId>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Competition {
    pub id: String,
    pub name: String,
    pub country: String,
    pub season: String,
    pub rounds: Vec<Round>,
    pub fixtures: Vec<Match>,
    pub participants: Vec<ClubId>,
    /// Setzreihenfolge für die erste K.o.-Runde (nur Pokale ohne Ligaphase).
    pub seeds: Vec<ClubId>,
    /// Anzahl Qualifizierter der Ligaphase (0 = keine Ligaphase).
    pub qualify: u16,
}

/// Auswahl der simulierten Wettbewerbe (Teil des Spielstands).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Selection {
    pub leagues: Vec<String>,
    pub competitions: Vec<String>,
}

/// Ein Kalenderschritt: ein Liga-Spieltag oder eine Gruppe von Pokalrunden im selben Zeitfenster.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Step {
    pub label: String,
    pub date: Option<String>,
    pub league_day: Option<u16>,
    /// (Wettbewerbs-ID, Rundennummer)
    pub rounds: Vec<(String, u16)>,
}
