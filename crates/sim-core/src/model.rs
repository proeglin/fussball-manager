use serde::{de, Deserialize, Deserializer, Serialize};

pub type ClubId = u32;
pub type PlayerId = u32;
pub type MatchId = u32;
pub type LeagueId = String;

/// Mannschaftsteil (4 taktische Gruppen für Kader, Aufstellung und Filter).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PositionGroup {
    Torwart,
    Verteidigung,
    Mittelfeld,
    Sturm,
}

impl PositionGroup {
    pub const ALL: [PositionGroup; 4] = [
        PositionGroup::Torwart,
        PositionGroup::Verteidigung,
        PositionGroup::Mittelfeld,
        PositionGroup::Sturm,
    ];

    pub fn label_de(self) -> &'static str {
        match self {
            PositionGroup::Torwart => "Torwart",
            PositionGroup::Verteidigung => "Verteidigung",
            PositionGroup::Mittelfeld => "Mittelfeld",
            PositionGroup::Sturm => "Sturm",
        }
    }
}

/// 11 deutsche Taktik-Positionen.
/// Rückwärtskompatible Deserialisierung unterstützt v1-Saves (`GK`, `DF`, `MF`, `FW`) sowie englische Kürzel/Namen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Position {
    TW,
    IV,
    LV,
    RV,
    DM,
    OM,
    LM,
    RM,
    ST,
    LF,
    RF,
}

impl Position {
    pub const ALL: [Position; 11] = [
        Position::TW,
        Position::IV,
        Position::LV,
        Position::RV,
        Position::DM,
        Position::OM,
        Position::LM,
        Position::RM,
        Position::ST,
        Position::LF,
        Position::RF,
    ];

    /// Mannschaftsteil (Torwart / Verteidigung / Mittelfeld / Sturm).
    pub fn line(self) -> PositionGroup {
        match self {
            Position::TW => PositionGroup::Torwart,
            Position::IV | Position::LV | Position::RV => PositionGroup::Verteidigung,
            Position::DM | Position::OM | Position::LM | Position::RM => PositionGroup::Mittelfeld,
            Position::ST | Position::LF | Position::RF => PositionGroup::Sturm,
        }
    }

    /// Kurzcode (identisch zur JSON-Serialisierung).
    pub fn code(self) -> &'static str {
        match self {
            Position::TW => "TW",
            Position::IV => "IV",
            Position::LV => "LV",
            Position::RV => "RV",
            Position::DM => "DM",
            Position::OM => "OM",
            Position::LM => "LM",
            Position::RM => "RM",
            Position::ST => "ST",
            Position::LF => "LF",
            Position::RF => "RF",
        }
    }

    /// Deutscher Vollname der Position.
    pub fn label_de(self) -> &'static str {
        match self {
            Position::TW => "Torwart",
            Position::IV => "Innenverteidiger",
            Position::LV => "Linker Verteidiger",
            Position::RV => "Rechter Verteidiger",
            Position::DM => "Defensives Mittelfeld",
            Position::OM => "Offensives Mittelfeld",
            Position::LM => "Linkes Mittelfeld",
            Position::RM => "Rechtes Mittelfeld",
            Position::ST => "Stürmer",
            Position::LF => "Linker Flügelstürmer",
            Position::RF => "Rechter Flügelstürmer",
        }
    }

    pub fn is_gk(self) -> bool {
        self == Position::TW
    }

    /// Parst exakte deutsche Kürzel sowie v1-Save-Aliase (`GK`, `DF`, `MF`, `FW`) und englische Bezeichnungen.
    pub fn from_str_compat(raw: &str) -> Option<Position> {
        let s = raw.trim();
        match s.to_ascii_uppercase().as_str() {
            "TW" | "GK" | "GOALKEEPER" | "TORWART" => Some(Position::TW),
            "IV" | "DF" | "CB" | "CENTRE-BACK" | "CENTER-BACK" | "CENTRAL DEFENDER"
            | "DEFENDER" | "INNENVERTEIDIGER" => Some(Position::IV),
            "LV" | "LB" | "LWB" | "LEFT-BACK" | "LEFT BACK" | "LEFT WING-BACK"
            | "LINKER VERTEIDIGER" => Some(Position::LV),
            "RV"
            | "RB"
            | "RWB"
            | "RIGHT-BACK"
            | "RIGHT BACK"
            | "RIGHT WING-BACK"
            | "RECHTER VERTEIDIGER" => Some(Position::RV),
            "DM"
            | "MF"
            | "CDM"
            | "CM"
            | "DEFENSIVE MIDFIELD"
            | "CENTRAL MIDFIELD"
            | "MIDFIELDER"
            | "DEFENSIVES MITTELFELD" => Some(Position::DM),
            "OM" | "CAM" | "AM" | "ATTACKING MIDFIELD" | "OFFENSIVES MITTELFELD" => {
                Some(Position::OM)
            }
            "LM" | "LEFT MIDFIELD" | "LINKES MITTELFELD" => Some(Position::LM),
            "RM" | "RIGHT MIDFIELD" | "RECHTES MITTELFELD" => Some(Position::RM),
            "ST" | "FW" | "CF" | "CENTRE-FORWARD" | "CENTER-FORWARD" | "STRIKER"
            | "SECOND STRIKER" | "FORWARD" | "ATTACKER" | "STÜRMER" | "STUERMER" => {
                Some(Position::ST)
            }
            "LF" | "LW" | "LEFT WING" | "LEFT WINGER" | "LINKER FLÜGELSTÜRMER" => {
                Some(Position::LF)
            }
            "RF" | "RW" | "RIGHT WING" | "RIGHT WINGER" | "RECHTER FLÜGELSTÜRMER" => {
                Some(Position::RF)
            }
            _ => None,
        }
    }
}

impl<'de> Deserialize<'de> for Position {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = String::deserialize(deserializer)?;
        Position::from_str_compat(&s)
            .ok_or_else(|| de::Error::custom(format!("Unbekannte Position '{s}'")))
    }
}

/// Kompakte Saisonstatistiken eines Spielers (akkumuliert aus gespielten Partien).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerStats {
    #[serde(default)]
    pub appearances: u16,
    #[serde(default)]
    pub goals: u16,
    #[serde(default)]
    pub assists: u16,
    #[serde(default)]
    pub yellow_cards: u16,
    #[serde(default)]
    pub red_cards: u16,
    #[serde(default)]
    pub duels_won: u16,
    #[serde(default)]
    pub duels_total: u16,
}

impl PlayerStats {
    pub fn is_empty(&self) -> bool {
        self.appearances == 0
            && self.goals == 0
            && self.assists == 0
            && self.yellow_cards == 0
            && self.red_cards == 0
            && self.duels_won == 0
            && self.duels_total == 0
    }

    pub fn add_assign(&mut self, other: &PlayerStats) {
        self.appearances = self.appearances.saturating_add(other.appearances);
        self.goals = self.goals.saturating_add(other.goals);
        self.assists = self.assists.saturating_add(other.assists);
        self.yellow_cards = self.yellow_cards.saturating_add(other.yellow_cards);
        self.red_cards = self.red_cards.saturating_add(other.red_cards);
        self.duels_won = self.duels_won.saturating_add(other.duels_won);
        self.duels_total = self.duels_total.saturating_add(other.duels_total);
    }
}

fn is_zero_u16(v: &u16) -> bool {
    *v == 0
}

/// Grund einer Spielsperre.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SuspensionReason {
    RedCard,
    SecondYellow,
    YellowAccumulation,
}

/// Aktive Spielsperre eines Spielers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuspensionStatus {
    pub reason: SuspensionReason,
    pub matches_remaining: u8,
}

/// Aktive Verletzung eines Spielers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InjuryStatus {
    pub kind: String,
    pub matches_remaining: u8,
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
    /// Akkumulierte Saisonstatistiken.
    #[serde(default, skip_serializing_if = "PlayerStats::is_empty")]
    pub stats: PlayerStats,
    /// Aktive Spielsperre (z. B. nach Rot, Gelb-Rot oder 5. Gelber Karte).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suspension: Option<SuspensionStatus>,
    /// Aktive Verletzung.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub injury: Option<InjuryStatus>,
    /// Akkumulierte Gelbe Karten im Ligabetrieb (für Gelbsperre bei 5., 10., 15., ...).
    #[serde(default, skip_serializing_if = "is_zero_u16")]
    pub league_yellow_cards: u16,
}

impl Player {
    pub fn is_suspended(&self) -> bool {
        self.suspension
            .as_ref()
            .map_or(false, |s| s.matches_remaining > 0)
    }

    pub fn is_injured(&self) -> bool {
        self.injury
            .as_ref()
            .map_or(false, |i| i.matches_remaining > 0)
    }

    pub fn is_available(&self) -> bool {
        !self.is_suspended() && !self.is_injured()
    }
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
        #[serde(default, skip_serializing_if = "Option::is_none")]
        injury_kind: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        matches_out: Option<u8>,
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

/// Kompakte Spielstatistiken für simulierte (und ggf. ausgewertete) Partien.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchStats {
    #[serde(default)]
    pub home_chances: u8,
    #[serde(default)]
    pub away_chances: u8,
    #[serde(default)]
    pub home_duels_won: u16,
    #[serde(default)]
    pub away_duels_won: u16,
    #[serde(default)]
    pub home_yellow_cards: u8,
    #[serde(default)]
    pub away_yellow_cards: u8,
    #[serde(default)]
    pub home_red_cards: u8,
    #[serde(default)]
    pub away_red_cards: u8,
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
    /// Kompakte Spielstatistiken (Torchancen, Zweikämpfe, Karten).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stats: Option<MatchStats>,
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
