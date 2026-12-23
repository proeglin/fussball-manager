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

fn is_false(v: &bool) -> bool {
    !*v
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

/// 6 Hauptwerte für Feldspieler (1..=99, EA SPORTS FC 27).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutfieldMainAttributes {
    pub pace: u8,
    pub shooting: u8,
    pub passing: u8,
    pub dribbling: u8,
    pub defending: u8,
    pub physicality: u8,
}

impl OutfieldMainAttributes {
    pub fn all_in_range(&self) -> bool {
        [
            self.pace,
            self.shooting,
            self.passing,
            self.dribbling,
            self.defending,
            self.physicality,
        ]
        .iter()
        .all(|&v| (1..=99).contains(&v))
    }

    fn adjust(&mut self, delta: i32, rng: &mut crate::rng::Rng) {
        let shift = |v: u8, d: i32, r: &mut crate::rng::Rng| -> u8 {
            let jitter = if d == 0 { 0 } else { r.range(-1, 1) };
            (v as i32 + d + jitter).clamp(1, 99) as u8
        };
        self.pace = shift(self.pace, delta, rng);
        self.shooting = shift(self.shooting, delta, rng);
        self.passing = shift(self.passing, delta, rng);
        self.dribbling = shift(self.dribbling, delta, rng);
        self.defending = shift(self.defending, delta, rng);
        self.physicality = shift(self.physicality, delta, rng);
    }
}

/// Positions-spezifische Detailattribute (1..=99, EA SPORTS FC 27).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayerAttributes {
    /// Torwart (`TW`): 5 Goalkeeping-Werte.
    Goalkeeper {
        diving: u8,
        handling: u8,
        kicking: u8,
        positioning: u8,
        reflexes: u8,
    },
    /// Verteidigung (`IV`, `LV`, `RV`): 6 Hauptwerte + 3 Detailwerte Defensive.
    Defender {
        #[serde(flatten)]
        main: OutfieldMainAttributes,
        awareness: u8,
        standing_tackle: u8,
        sliding_tackle: u8,
    },
    /// Mittelfeld (`DM`, `OM`, `LM`, `RM`): 6 Hauptwerte + 5 Detailwerte Technik.
    Midfielder {
        #[serde(flatten)]
        main: OutfieldMainAttributes,
        skill_dribbling: u8,
        curve: u8,
        fk_accuracy: u8,
        long_passing: u8,
        ball_control: u8,
    },
    /// Angriff / Sturm (`ST`, `LF`, `RF`): 6 Hauptwerte + 5 Detailwerte Angriff.
    Forward {
        #[serde(flatten)]
        main: OutfieldMainAttributes,
        crossing: u8,
        finishing: u8,
        heading_accuracy: u8,
        short_passing: u8,
        volleys: u8,
    },
}

impl PlayerAttributes {
    /// Leitet deterministisch plausible, positions-typische Detailattribute aus Position und Gesamtstärke ab.
    pub fn from_overall(pos: Position, overall: u8, seed: u64) -> Self {
        let ovr = overall.clamp(1, 99) as i32;
        let jitter = |idx: u32, offset: i32| -> u8 {
            let j = ((seed >> ((idx * 5) % 48)) % 9) as i32 - 4;
            (ovr + offset + j).clamp(15, 99) as u8
        };
        match pos.line() {
            PositionGroup::Torwart => PlayerAttributes::Goalkeeper {
                diving: jitter(0, 1),
                handling: jitter(1, -1),
                kicking: jitter(2, -3),
                positioning: jitter(3, 0),
                reflexes: jitter(4, 2),
            },
            PositionGroup::Verteidigung => {
                let is_wb = matches!(pos, Position::LV | Position::RV);
                PlayerAttributes::Defender {
                    main: OutfieldMainAttributes {
                        pace: jitter(0, if is_wb { 3 } else { -6 }),
                        shooting: jitter(1, if is_wb { -16 } else { -24 }),
                        passing: jitter(2, if is_wb { -4 } else { -11 }),
                        dribbling: jitter(3, if is_wb { -3 } else { -12 }),
                        defending: jitter(4, if is_wb { -2 } else { 2 }),
                        physicality: jitter(5, if is_wb { -2 } else { 3 }),
                    },
                    awareness: jitter(6, if is_wb { -2 } else { 2 }),
                    standing_tackle: jitter(7, if is_wb { -1 } else { 3 }),
                    sliding_tackle: jitter(8, if is_wb { -2 } else { 1 }),
                }
            }
            PositionGroup::Mittelfeld => {
                let is_dm = pos == Position::DM;
                let is_wing = matches!(pos, Position::LM | Position::RM);
                PlayerAttributes::Midfielder {
                    main: OutfieldMainAttributes {
                        pace: jitter(
                            0,
                            if is_wing {
                                5
                            } else if is_dm {
                                -5
                            } else {
                                0
                            },
                        ),
                        shooting: jitter(1, if is_dm { -11 } else { -4 }),
                        passing: jitter(2, 1),
                        dribbling: jitter(3, if is_dm { -3 } else { 2 }),
                        defending: jitter(4, if is_dm { 2 } else { -18 }),
                        physicality: jitter(5, if is_dm { 2 } else { -8 }),
                    },
                    skill_dribbling: jitter(6, if is_dm { -4 } else { 3 }),
                    curve: jitter(7, if is_dm { -7 } else { 0 }),
                    fk_accuracy: jitter(8, if is_dm { -11 } else { -4 }),
                    long_passing: jitter(9, if is_dm { 1 } else { -1 }),
                    ball_control: jitter(10, 2),
                }
            }
            PositionGroup::Sturm => {
                let is_wing = matches!(pos, Position::LF | Position::RF);
                PlayerAttributes::Forward {
                    main: OutfieldMainAttributes {
                        pace: jitter(0, if is_wing { 6 } else { 1 }),
                        shooting: jitter(1, if is_wing { -2 } else { 2 }),
                        passing: jitter(2, if is_wing { -4 } else { -10 }),
                        dribbling: jitter(3, if is_wing { 4 } else { -1 }),
                        defending: jitter(4, -30),
                        physicality: jitter(5, if is_wing { -10 } else { -2 }),
                    },
                    crossing: jitter(6, if is_wing { 1 } else { -12 }),
                    finishing: jitter(7, if is_wing { -1 } else { 3 }),
                    heading_accuracy: jitter(8, if is_wing { -12 } else { 1 }),
                    short_passing: jitter(9, if is_wing { -2 } else { -4 }),
                    volleys: jitter(10, if is_wing { -4 } else { 0 }),
                }
            }
        }
    }

    /// Berechnet die dynamische Gesamtstärke (`OVR`, 1..=99) positionsgewichtet aus den Einzelattributen.
    /// Exakte Ganzzahl-Gewichtung (Summe = 100) für 100% deterministische Übereinstimmung mit dem Frontend.
    pub fn compute_overall(&self, pos: Position) -> u8 {
        let weighted_sum: u32 = match self {
            PlayerAttributes::Goalkeeper {
                diving,
                handling,
                kicking,
                positioning,
                reflexes,
            } => {
                *diving as u32 * 25
                    + *handling as u32 * 23
                    + *kicking as u32 * 6
                    + *positioning as u32 * 21
                    + *reflexes as u32 * 25
            }
            PlayerAttributes::Defender {
                main,
                awareness,
                standing_tackle,
                sliding_tackle,
            } => {
                if matches!(pos, Position::LV | Position::RV) {
                    main.pace as u32 * 17
                        + main.shooting as u32
                        + main.passing as u32 * 9
                        + main.dribbling as u32 * 8
                        + main.defending as u32 * 20
                        + main.physicality as u32 * 6
                        + *awareness as u32 * 14
                        + *standing_tackle as u32 * 15
                        + *sliding_tackle as u32 * 10
                } else {
                    main.pace as u32 * 5
                        + main.shooting as u32
                        + main.passing as u32 * 2
                        + main.dribbling as u32
                        + main.defending as u32 * 26
                        + main.physicality as u32 * 14
                        + *awareness as u32 * 21
                        + *standing_tackle as u32 * 20
                        + *sliding_tackle as u32 * 10
                }
            }
            PlayerAttributes::Midfielder {
                main,
                skill_dribbling,
                curve,
                fk_accuracy,
                long_passing,
                ball_control,
            } => match pos {
                Position::DM => {
                    main.pace as u32 * 7
                        + main.shooting as u32 * 2
                        + main.passing as u32 * 16
                        + main.dribbling as u32 * 8
                        + main.defending as u32 * 20
                        + main.physicality as u32 * 14
                        + *skill_dribbling as u32 * 4
                        + *curve as u32 * 2
                        + *fk_accuracy as u32 * 2
                        + *long_passing as u32 * 13
                        + *ball_control as u32 * 12
                }
                Position::LM | Position::RM => {
                    main.pace as u32 * 18
                        + main.shooting as u32 * 9
                        + main.passing as u32 * 15
                        + main.dribbling as u32 * 17
                        + main.defending as u32
                        + main.physicality as u32
                        + *skill_dribbling as u32 * 15
                        + *curve as u32 * 5
                        + *fk_accuracy as u32
                        + *long_passing as u32 * 4
                        + *ball_control as u32 * 14
                }
                _ => {
                    main.pace as u32 * 6
                        + main.shooting as u32 * 12
                        + main.passing as u32 * 19
                        + main.dribbling as u32 * 17
                        + main.defending as u32
                        + main.physicality as u32
                        + *skill_dribbling as u32 * 14
                        + *curve as u32 * 4
                        + *fk_accuracy as u32 * 2
                        + *long_passing as u32 * 8
                        + *ball_control as u32 * 16
                }
            },
            PlayerAttributes::Forward {
                main,
                crossing,
                finishing,
                heading_accuracy,
                short_passing,
                volleys,
            } => {
                if matches!(pos, Position::LF | Position::RF) {
                    main.pace as u32 * 20
                        + main.shooting as u32 * 15
                        + main.passing as u32 * 5
                        + main.dribbling as u32 * 20
                        + main.defending as u32
                        + main.physicality as u32
                        + *crossing as u32 * 10
                        + *finishing as u32 * 16
                        + *heading_accuracy as u32
                        + *short_passing as u32 * 8
                        + *volleys as u32 * 3
                } else {
                    main.pace as u32 * 11
                        + main.shooting as u32 * 22
                        + main.passing as u32
                        + main.dribbling as u32 * 12
                        + main.defending as u32
                        + main.physicality as u32 * 8
                        + *crossing as u32
                        + *finishing as u32 * 24
                        + *heading_accuracy as u32 * 10
                        + *short_passing as u32 * 4
                        + *volleys as u32 * 6
                }
            }
        };
        ((weighted_sum + 50) / 100).clamp(1, 99) as u8
    }

    /// Prüft, ob die Attribut-Variante zur Positionsgruppe passt.
    pub fn matches_position(&self, pos: Position) -> bool {
        matches!(
            (self, pos.line()),
            (PlayerAttributes::Goalkeeper { .. }, PositionGroup::Torwart)
                | (
                    PlayerAttributes::Defender { .. },
                    PositionGroup::Verteidigung
                )
                | (
                    PlayerAttributes::Midfielder { .. },
                    PositionGroup::Mittelfeld
                )
                | (PlayerAttributes::Forward { .. }, PositionGroup::Sturm)
        )
    }

    /// Prüft, ob alle gespeicherten Attributwerte im gültigen Bereich `1..=99` liegen.
    pub fn all_in_range(&self) -> bool {
        match self {
            PlayerAttributes::Goalkeeper {
                diving,
                handling,
                kicking,
                positioning,
                reflexes,
            } => [diving, handling, kicking, positioning, reflexes]
                .iter()
                .all(|&&v| (1..=99).contains(&v)),
            PlayerAttributes::Defender {
                main,
                awareness,
                standing_tackle,
                sliding_tackle,
            } => {
                main.all_in_range()
                    && [awareness, standing_tackle, sliding_tackle]
                        .iter()
                        .all(|&&v| (1..=99).contains(&v))
            }
            PlayerAttributes::Midfielder {
                main,
                skill_dribbling,
                curve,
                fk_accuracy,
                long_passing,
                ball_control,
            } => {
                main.all_in_range()
                    && [
                        skill_dribbling,
                        curve,
                        fk_accuracy,
                        long_passing,
                        ball_control,
                    ]
                    .iter()
                    .all(|&&v| (1..=99).contains(&v))
            }
            PlayerAttributes::Forward {
                main,
                crossing,
                finishing,
                heading_accuracy,
                short_passing,
                volleys,
            } => {
                main.all_in_range()
                    && [
                        crossing,
                        finishing,
                        heading_accuracy,
                        short_passing,
                        volleys,
                    ]
                    .iter()
                    .all(|&&v| (1..=99).contains(&v))
            }
        }
    }

    /// Passt alle Detailattribute beim Saisonwechsel konsistent zur Gesamtstärke-Änderung an.
    pub fn adjust_for_delta(&mut self, delta: i32, rng: &mut crate::rng::Rng) {
        if delta == 0 {
            return;
        }
        let shift = |v: &mut u8, d: i32, r: &mut crate::rng::Rng| {
            let jitter = r.range(-1, 1);
            *v = (*v as i32 + d + jitter).clamp(1, 99) as u8;
        };
        match self {
            PlayerAttributes::Goalkeeper {
                diving,
                handling,
                kicking,
                positioning,
                reflexes,
            } => {
                shift(diving, delta, rng);
                shift(handling, delta, rng);
                shift(kicking, delta, rng);
                shift(positioning, delta, rng);
                shift(reflexes, delta, rng);
            }
            PlayerAttributes::Defender {
                main,
                awareness,
                standing_tackle,
                sliding_tackle,
            } => {
                main.adjust(delta, rng);
                shift(awareness, delta, rng);
                shift(standing_tackle, delta, rng);
                shift(sliding_tackle, delta, rng);
            }
            PlayerAttributes::Midfielder {
                main,
                skill_dribbling,
                curve,
                fk_accuracy,
                long_passing,
                ball_control,
            } => {
                main.adjust(delta, rng);
                shift(skill_dribbling, delta, rng);
                shift(curve, delta, rng);
                shift(fk_accuracy, delta, rng);
                shift(long_passing, delta, rng);
                shift(ball_control, delta, rng);
            }
            PlayerAttributes::Forward {
                main,
                crossing,
                finishing,
                heading_accuracy,
                short_passing,
                volleys,
            } => {
                main.adjust(delta, rng);
                shift(crossing, delta, rng);
                shift(finishing, delta, rng);
                shift(heading_accuracy, delta, rng);
                shift(short_passing, delta, rng);
                shift(volleys, delta, rng);
            }
        }
    }
}

/// Zerlegt einen Anzeigenamen in `(first_name, last_name)`.
/// Einzelwort-Namen (Künstlernamen) erhalten `first_name = ""` und `last_name = name`.
pub fn split_display_name(display_name: &str) -> (String, String) {
    let trimmed = display_name.trim();
    match trimmed.split_once(char::is_whitespace) {
        Some((first, rest)) => (first.trim().to_string(), rest.trim().to_string()),
        None => (String::new(), trimmed.to_string()),
    }
}

/// Bildet den Anzeigenamen aus Vor- und Nachname/Künstlername.
pub fn compose_display_name(first_name: &str, last_name: &str) -> String {
    let f = first_name.trim();
    let l = last_name.trim();
    if f.is_empty() {
        l.to_string()
    } else if l.is_empty() {
        f.to_string()
    } else {
        format!("{f} {l}")
    }
}

fn fnv1a_model(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Rückwärtskompatibles Default-Vertragsende (für v1-Saves & Custom-DB-Einträge ohne `contract_until`).
pub fn default_contract_until() -> u16 {
    2029
}

#[derive(Clone, Debug, Serialize)]
pub struct Player {
    pub id: PlayerId,
    /// Anzeigename (`common_name` bei Künstlername, sonst `"<first_name> <last_name>"`).
    pub name: String,
    /// Vorname (leer `""` bei Künstlername / `common_name`).
    #[serde(default)]
    pub first_name: String,
    /// Nachname oder Künstlername (`common_name`).
    #[serde(default)]
    pub last_name: String,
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
    /// Vertragsende-Jahr (z. B. 2027..=2031 zur Startsaison 2026/27).
    #[serde(default = "default_contract_until")]
    pub contract_until: u16,
    /// Positions-spezifische Detailattribute (EA SPORTS FC 27).
    pub attributes: PlayerAttributes,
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
    /// Letzte Wertveränderung aus dem dynamischen Entwicklungssystem (Winterpause / Saisonabschluss).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_development: Option<crate::development::PlayerDevelopmentDelta>,
}

#[derive(Deserialize)]
struct PlayerWire {
    id: PlayerId,
    name: String,
    #[serde(default)]
    first_name: String,
    #[serde(default)]
    last_name: String,
    position: Position,
    age: u8,
    #[serde(default)]
    birth_date: Option<String>,
    #[serde(default)]
    api_id: Option<String>,
    overall: u8,
    market_value: u64,
    #[serde(default = "default_contract_until")]
    contract_until: u16,
    #[serde(default)]
    attributes: Option<PlayerAttributes>,
    #[serde(default)]
    stats: PlayerStats,
    #[serde(default)]
    suspension: Option<SuspensionStatus>,
    #[serde(default)]
    injury: Option<InjuryStatus>,
    #[serde(default)]
    league_yellow_cards: u16,
    #[serde(default)]
    last_development: Option<crate::development::PlayerDevelopmentDelta>,
}

impl<'de> Deserialize<'de> for Player {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let w = PlayerWire::deserialize(deserializer)?;
        let (first_name, last_name) = if w.first_name.is_empty() && w.last_name.is_empty() {
            split_display_name(&w.name)
        } else {
            (w.first_name, w.last_name)
        };
        let attributes = match w.attributes {
            Some(a) if a.matches_position(w.position) => a,
            _ => PlayerAttributes::from_overall(
                w.position,
                w.overall,
                fnv1a_model(&format!("{}|{}", w.name, w.id)),
            ),
        };
        Ok(Player {
            id: w.id,
            name: w.name,
            first_name,
            last_name,
            position: w.position,
            age: w.age,
            birth_date: w.birth_date,
            api_id: w.api_id,
            overall: w.overall,
            market_value: w.market_value,
            contract_until: w.contract_until,
            attributes,
            stats: w.stats,
            suspension: w.suspension,
            injury: w.injury,
            league_yellow_cards: w.league_yellow_cards,
            last_development: w.last_development,
        })
    }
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

/// Saison-Finanzstatistik eines Vereins (abseits und inkl. Transfers).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubSeasonFinance {
    /// Heimspiel- + Sieg-/Remis-/Pokal-/Europa-Prämien der laufenden Saison.
    #[serde(default)]
    pub match_income: u64,
    /// Laufende Gehalts- & Betriebskosten der laufenden Saison.
    #[serde(default)]
    pub operating_expenses: u64,
    /// Zuletzt erhaltene Saisonabschluss-TV-/Titelprämie.
    #[serde(default)]
    pub season_bonus: u64,
    /// Netto-Transferbilanz der laufenden Saison (Verkäufe minus Käufe).
    #[serde(default)]
    pub transfer_net: i64,
}

impl ClubSeasonFinance {
    pub fn is_empty(&self) -> bool {
        self.match_income == 0
            && self.operating_expenses == 0
            && self.season_bonus == 0
            && self.transfer_net == 0
    }

    /// Operativer Saison-Saldo (Spieltags-Einnahmen minus laufende Betriebskosten).
    pub fn operating_balance(&self) -> i64 {
        (self.match_income as i128 - self.operating_expenses as i128)
            .clamp(i64::MIN as i128, i64::MAX as i128) as i64
    }

    /// Gesamtsaldo der laufenden Saison (operativer Saldo plus Netto-Transferbilanz).
    pub fn total_balance(&self) -> i64 {
        self.operating_balance().saturating_add(self.transfer_net)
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
    /// Kompakte Saison-Finanzstatistik (abwärtskompatibel zu v0.4.0-Saves via `#[serde(default)]`).
    #[serde(default, skip_serializing_if = "ClubSeasonFinance::is_empty")]
    pub season_finance: ClubSeasonFinance,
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

/// Taktische Grundformation für Startaufstellungen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Formation {
    #[default]
    #[serde(rename = "4-3-3", alias = "F433")]
    F433,
    #[serde(rename = "4-4-2", alias = "F442")]
    F442,
    #[serde(rename = "4-2-3-1", alias = "F4231")]
    F4231,
}

/// Ein taktischer Slot (1 von 11) innerhalb einer `Formation`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FormationSlot {
    pub label: &'static str,
    pub group: PositionGroup,
    pub preferred: &'static [Position],
    pub secondary: &'static [Position],
}

/// Passgenauigkeit eines Spielers auf einem taktischen Formations-Slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PositionFit {
    /// Hauptposition (100 % Stärke).
    Natural,
    /// Verwandte Position / Linie (leichte Einbuße, −6 %).
    Related,
    /// Fremde Linie oder Feldspieler im Tor / TW im Feld (−15 % bzw. −35 %).
    OutOfPosition,
}

const SLOTS_433: [FormationSlot; 11] = [
    FormationSlot {
        label: "TW",
        group: PositionGroup::Torwart,
        preferred: &[Position::TW],
        secondary: &[],
    },
    FormationSlot {
        label: "LV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::LV],
        secondary: &[Position::RV, Position::IV, Position::LM],
    },
    FormationSlot {
        label: "IV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::IV],
        secondary: &[Position::LV, Position::RV, Position::DM],
    },
    FormationSlot {
        label: "IV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::IV],
        secondary: &[Position::LV, Position::RV, Position::DM],
    },
    FormationSlot {
        label: "RV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::RV],
        secondary: &[Position::LV, Position::IV, Position::RM],
    },
    FormationSlot {
        label: "DM",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::DM],
        secondary: &[Position::OM, Position::IV, Position::LM, Position::RM],
    },
    FormationSlot {
        label: "DM/OM",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::DM, Position::OM],
        secondary: &[Position::LM, Position::RM],
    },
    FormationSlot {
        label: "OM",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::OM],
        secondary: &[Position::DM, Position::LM, Position::RM, Position::ST],
    },
    FormationSlot {
        label: "LF",
        group: PositionGroup::Sturm,
        preferred: &[Position::LF],
        secondary: &[Position::LM, Position::RF, Position::ST],
    },
    FormationSlot {
        label: "ST",
        group: PositionGroup::Sturm,
        preferred: &[Position::ST],
        secondary: &[Position::LF, Position::RF, Position::OM],
    },
    FormationSlot {
        label: "RF",
        group: PositionGroup::Sturm,
        preferred: &[Position::RF],
        secondary: &[Position::RM, Position::LF, Position::ST],
    },
];

const SLOTS_442: [FormationSlot; 11] = [
    FormationSlot {
        label: "TW",
        group: PositionGroup::Torwart,
        preferred: &[Position::TW],
        secondary: &[],
    },
    FormationSlot {
        label: "LV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::LV],
        secondary: &[Position::RV, Position::IV, Position::LM],
    },
    FormationSlot {
        label: "IV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::IV],
        secondary: &[Position::LV, Position::RV, Position::DM],
    },
    FormationSlot {
        label: "IV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::IV],
        secondary: &[Position::LV, Position::RV, Position::DM],
    },
    FormationSlot {
        label: "RV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::RV],
        secondary: &[Position::LV, Position::IV, Position::RM],
    },
    FormationSlot {
        label: "LM",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::LM],
        secondary: &[Position::LF, Position::DM, Position::OM, Position::RM],
    },
    FormationSlot {
        label: "DM",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::DM],
        secondary: &[Position::OM, Position::IV, Position::LM, Position::RM],
    },
    FormationSlot {
        label: "OM",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::OM],
        secondary: &[Position::DM, Position::LM, Position::RM, Position::ST],
    },
    FormationSlot {
        label: "RM",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::RM],
        secondary: &[Position::RF, Position::DM, Position::OM, Position::LM],
    },
    FormationSlot {
        label: "ST",
        group: PositionGroup::Sturm,
        preferred: &[Position::ST],
        secondary: &[Position::LF, Position::RF, Position::OM],
    },
    FormationSlot {
        label: "ST",
        group: PositionGroup::Sturm,
        preferred: &[Position::ST],
        secondary: &[Position::LF, Position::RF, Position::OM],
    },
];

const SLOTS_4231: [FormationSlot; 11] = [
    FormationSlot {
        label: "TW",
        group: PositionGroup::Torwart,
        preferred: &[Position::TW],
        secondary: &[],
    },
    FormationSlot {
        label: "LV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::LV],
        secondary: &[Position::RV, Position::IV, Position::LM],
    },
    FormationSlot {
        label: "IV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::IV],
        secondary: &[Position::LV, Position::RV, Position::DM],
    },
    FormationSlot {
        label: "IV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::IV],
        secondary: &[Position::LV, Position::RV, Position::DM],
    },
    FormationSlot {
        label: "RV",
        group: PositionGroup::Verteidigung,
        preferred: &[Position::RV],
        secondary: &[Position::LV, Position::IV, Position::RM],
    },
    FormationSlot {
        label: "DM",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::DM],
        secondary: &[Position::OM, Position::IV, Position::LM, Position::RM],
    },
    FormationSlot {
        label: "DM",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::DM],
        secondary: &[Position::OM, Position::IV, Position::LM, Position::RM],
    },
    FormationSlot {
        label: "LM/LF",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::LM, Position::LF],
        secondary: &[Position::OM, Position::RM, Position::RF],
    },
    FormationSlot {
        label: "OM",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::OM],
        secondary: &[Position::DM, Position::LM, Position::RM, Position::ST],
    },
    FormationSlot {
        label: "RM/RF",
        group: PositionGroup::Mittelfeld,
        preferred: &[Position::RM, Position::RF],
        secondary: &[Position::OM, Position::LM, Position::LF],
    },
    FormationSlot {
        label: "ST",
        group: PositionGroup::Sturm,
        preferred: &[Position::ST],
        secondary: &[Position::LF, Position::RF, Position::OM],
    },
];

impl Formation {
    pub const ALL: [Formation; 3] = [Formation::F433, Formation::F442, Formation::F4231];

    pub fn code(self) -> &'static str {
        match self {
            Formation::F433 => "4-3-3",
            Formation::F442 => "4-4-2",
            Formation::F4231 => "4-2-3-1",
        }
    }

    pub fn slots(self) -> &'static [FormationSlot; 11] {
        match self {
            Formation::F433 => &SLOTS_433,
            Formation::F442 => &SLOTS_442,
            Formation::F4231 => &SLOTS_4231,
        }
    }
}

/// Gespeicherte Startaufstellung (Formation + exakt 11 eindeutige Spieler-IDs in Slot-Reihenfolge).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchLineup {
    pub formation: Formation,
    pub starter_ids: Vec<PlayerId>,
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
    /// Optionale benutzerdefinierte Startaufstellung Heim (v1-Save-kompatibel).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_lineup: Option<MatchLineup>,
    /// Optionale benutzerdefinierte Startaufstellung Gast (v1-Save-kompatibel).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_lineup: Option<MatchLineup>,
    /// Schutz gegen Doppelverbuchung der Spieltags-Finanzen (v0.4.0-Save-kompatibel).
    #[serde(default, skip_serializing_if = "is_false")]
    pub finance_settled: bool,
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

/// Art einer Postseason-Entscheidungsserie zwischen 1. und 2. Liga.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PostseasonKind {
    /// Zweibeinige Relegation (z. B. 16. Bundesliga vs. 3. 2. Bundesliga): Hin- & Rückspiel ohne Auswärtstorregel.
    RelegationTwoLegged,
    /// Aufstiegs-Playoffs der Plätze 3–6 der 2. Liga: Halbfinale (3 vs. 6, 4 vs. 5) -> Finale.
    PromotionPlayoffs,
}

/// Eine automatisch erzeugte Postseason-Serie (Relegation oder Aufstiegs-Playoffs).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PostseasonTie {
    pub id: String,
    pub name: String,
    pub country: String,
    pub upper_league_id: LeagueId,
    pub lower_league_id: LeagueId,
    pub kind: PostseasonKind,
    /// Teilnehmer-IDs:
    /// - `RelegationTwoLegged`: `[upper_16, lower_3]`
    /// - `PromotionPlayoffs`: `[lower_3, lower_4, lower_5, lower_6]`
    pub participants: Vec<ClubId>,
    /// Spiele der Serie (`matchday = 1`: Hinspiel / Halbfinale, `matchday = 2`: Rückspiel / Finale).
    pub fixtures: Vec<Match>,
    pub round1_step: u16,
    pub round2_step: u16,
    #[serde(default)]
    pub round2_generated: bool,
}

impl PostseasonTie {
    /// Rundenbezeichnung für ein Spiel dieser Postseason-Serie.
    pub fn round_name(&self, round: u16) -> &'static str {
        match (self.kind, round) {
            (PostseasonKind::RelegationTwoLegged, 1) => "Hinspiel",
            (PostseasonKind::RelegationTwoLegged, _) => "Rückspiel",
            (PostseasonKind::PromotionPlayoffs, 1) => "Halbfinale",
            (PostseasonKind::PromotionPlayoffs, _) => "Finale",
        }
    }

    /// Liefert bei einer zweibeinigen Relegation für das Rückspiel die Tore aus dem Hinspiel
    /// aus Sicht des Rückspiel-Heimteams und Rückspiel-Gastteams `(prior_home_goals, prior_away_goals)`.
    pub fn prior_leg_goals_for(&self, m: &Match) -> Option<(u8, u8)> {
        if self.kind != PostseasonKind::RelegationTwoLegged || m.matchday != 2 {
            return None;
        }
        let leg1 = self
            .fixtures
            .iter()
            .find(|f| f.matchday == 1 && f.status == MatchStatus::Played)?;
        // Im Hinspiel war `m.away` Heimteam und `m.home` Gastteam.
        Some((leg1.away_goals, leg1.home_goals))
    }
}
