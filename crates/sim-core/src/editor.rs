//! Datenbank-Editor & dauerhafte Custom-Database-Overlay-Schicht (`CustomDatabase`).
//! Alle 180 Basis-Vereine (8 Ligen + 18 CL-Externe) liegen per `include_str!` eingebettet vor;
//! Änderungen aus dem Editor werden als sauberes Overlay (hinzugefügte / entfernte Spieler)
//! gespeichert und beim Start jeder neuen Saison automatisch angewendet.
use crate::competition::CompDef;
use crate::data::{
    self, derive_short, generate_squad, real_squad, ClubDef, Ids, LeagueDef, SquadFileDef,
    SquadTemplate,
};
use crate::model::*;
use crate::rng::Rng;
use crate::state::GameState;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

/// Aktuelle Schema-Version für `squad-overrides.json` / IndexedDB `custom_db`.
pub const CUSTOM_DB_SCHEMA_VERSION: u32 = 1;

/// Stichtag zur Altersberechnung (Saisonstart 2026/27).
const REFERENCE_DATE: (i32, u32, u32) = (2026, 8, 1);

pub const MIN_SQUAD_SIZE: usize = 11;
pub const MIN_STRENGTH: i64 = 35;
pub const MAX_STRENGTH: i64 = 99;
pub const MIN_MARKET_VALUE: i64 = 100_000;
pub const MAX_MARKET_VALUE: i64 = 500_000_000;
pub const MIN_CONTRACT_UNTIL: i64 = 2027;
pub const MAX_CONTRACT_UNTIL: i64 = 2036;
pub const MIN_AGE: i32 = 15;
pub const MAX_AGE: i32 = 50;

fn default_schema_version() -> u32 {
    CUSTOM_DB_SCHEMA_VERSION
}

/// Dauerhaft gespeicherte Datenbank-Anpassungen (Overlay über alle 180 Basis-Vereine).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomDatabase {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub clubs: BTreeMap<String, ClubSquadOverrides>,
}

impl Default for CustomDatabase {
    fn default() -> Self {
        Self {
            schema_version: CUSTOM_DB_SCHEMA_VERSION,
            clubs: BTreeMap::new(),
        }
    }
}

impl CustomDatabase {
    pub fn is_empty(&self) -> bool {
        self.clubs.values().all(ClubSquadOverrides::is_empty)
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self)
            .map_err(|e| format!("Custom-Datenbank konnte nicht serialisiert werden: {e}"))
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        if raw.trim().is_empty() {
            return Ok(Self::default());
        }
        let db: Self =
            serde_json::from_str(raw).map_err(|e| format!("Custom-Datenbank ungültig: {e}"))?;
        if db.schema_version != CUSTOM_DB_SCHEMA_VERSION {
            return Err(format!(
                "Nicht unterstützte Custom-Datenbank-Version {} (erwartet: {CUSTOM_DB_SCHEMA_VERSION}).",
                db.schema_version
            ));
        }
        Ok(db)
    }
}

/// Änderungen für einen einzelnen Verein.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubSquadOverrides {
    #[serde(default)]
    pub added_players: Vec<CustomPlayerEntry>,
    #[serde(default)]
    pub removed_player_keys: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub edited_players: BTreeMap<String, EditedPlayerEntry>,
}

impl ClubSquadOverrides {
    pub fn is_empty(&self) -> bool {
        self.added_players.is_empty()
            && self.removed_player_keys.is_empty()
            && self.edited_players.is_empty()
    }
}

/// Vom Benutzer im Editor bearbeiteter bestehender Basis-Spieler.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditedPlayerEntry {
    pub name: String,
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    pub position: Position,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub birth_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<u8>,
    pub strength: u8,
    pub market_value: u64,
    #[serde(default = "default_contract_until")]
    pub contract_until: u16,
    pub attributes: PlayerAttributes,
}

impl EditedPlayerEntry {
    pub fn effective_names(&self) -> (String, String) {
        if self.first_name.is_empty() && self.last_name.is_empty() {
            split_display_name(&self.name)
        } else {
            (self.first_name.clone(), self.last_name.clone())
        }
    }

    pub fn effective_strength(&self) -> u8 {
        if self.attributes.matches_position(self.position) && self.attributes.all_in_range() {
            self.attributes.compute_overall(self.position)
        } else {
            self.strength
        }
    }
}

/// Vom Benutzer im Editor neu angelegter Spieler.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomPlayerEntry {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub first_name: String,
    #[serde(default)]
    pub last_name: String,
    pub position: Position,
    pub birth_date: String,
    pub strength: u8,
    pub market_value: u64,
    #[serde(default = "default_contract_until")]
    pub contract_until: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attributes: Option<PlayerAttributes>,
}

impl CustomPlayerEntry {
    pub fn effective_names(&self) -> (String, String) {
        if self.first_name.is_empty() && self.last_name.is_empty() {
            split_display_name(&self.name)
        } else {
            (self.first_name.clone(), self.last_name.clone())
        }
    }

    pub fn effective_attributes(&self) -> PlayerAttributes {
        match self.attributes {
            Some(a) if a.matches_position(self.position) && a.all_in_range() => a,
            _ => PlayerAttributes::from_overall(
                self.position,
                self.strength,
                fnv1a(&format!("{}|{}", self.id, self.name)),
            ),
        }
    }
}

/// Eingabe für das Anlegen eines neuen Spielers (bewusst tolerant beim Deserialisieren,
/// damit die Vollständigkeitsprüfung alle fehlenden/ungültigen Felder sauber auf Deutsch meldet).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct NewPlayerInput {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
    #[serde(default)]
    pub position: Option<String>,
    #[serde(default)]
    pub birth_date: Option<String>,
    #[serde(default)]
    pub strength: Option<i64>,
    #[serde(default)]
    pub market_value: Option<i64>,
    #[serde(default)]
    pub contract_until: Option<i64>,
    #[serde(default)]
    pub attributes: Option<serde_json::Value>,
}

/// Eingabe für das Bearbeiten eines bestehenden Spielers (Basis oder Custom).
#[derive(Clone, Debug, Default, Deserialize)]
pub struct EditPlayerInput {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub first_name: Option<String>,
    #[serde(default)]
    pub last_name: Option<String>,
    #[serde(default)]
    pub position: Option<String>,
    #[serde(default)]
    pub birth_date: Option<String>,
    #[serde(default)]
    pub market_value: Option<i64>,
    #[serde(default)]
    pub contract_until: Option<i64>,
    #[serde(default)]
    pub attributes: Option<serde_json::Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FieldValidationError {
    pub field: &'static str,
    pub message: String,
}

/// Kurzübersicht eines Vereins für die Mannschaftssuche im Editor.
#[derive(Clone, Debug, Serialize)]
pub struct EditorClubSummary {
    pub club_name: String,
    pub short: String,
    pub league_id: String,
    pub league_name: String,
    pub country: String,
    pub strength: u8,
    pub player_count: usize,
    pub modified: bool,
    pub added_count: usize,
    pub removed_count: usize,
    pub edited_count: usize,
}

/// Ein Spieler in der Editor-Kaderansicht (Basis oder Custom).
#[derive(Clone, Debug, Serialize)]
pub struct EditorPlayerView {
    pub player_key: String,
    pub is_custom: bool,
    pub is_edited: bool,
    pub name: String,
    pub first_name: String,
    pub last_name: String,
    pub position: Position,
    pub birth_date: Option<String>,
    pub age: u8,
    pub strength: u8,
    pub market_value: u64,
    pub contract_until: u16,
    pub attributes: PlayerAttributes,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_id: Option<String>,
}

/// Vollständige Editor-Ansicht eines gewählten Vereins.
#[derive(Clone, Debug, Serialize)]
pub struct EditorClubDetail {
    pub club_name: String,
    pub short: String,
    pub league_id: String,
    pub league_name: String,
    pub country: String,
    pub strength: u8,
    pub player_count: usize,
    pub modified: bool,
    pub added_count: usize,
    pub removed_count: usize,
    pub edited_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live_synced: Option<bool>,
    pub players: Vec<EditorPlayerView>,
}

fn fnv1a(s: &str) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Stabiler Schlüssel zur eindeutigen Identifikation eines Basis-Spielers über Neustarts hinweg.
pub fn base_player_key(api_id: Option<&str>, name: &str, birth_date: Option<&str>) -> String {
    if let Some(id) = api_id.map(str::trim).filter(|s| !s.is_empty()) {
        return format!("api:{id}");
    }
    format!(
        "base:{}|{}",
        name.trim(),
        birth_date.map(str::trim).unwrap_or("")
    )
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// Prüft ein Geburtsdatum strikt im Format `YYYY-MM-DD` inkl. Schaltjahr-/Monatstage-Check
/// und berechnet das Alter zum Saisonstart 2026/27 (`2026-08-01`).
pub fn validate_birth_date(raw: &str) -> Result<(String, u8), String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Bitte ein Geburtsdatum im Format JJJJ-MM-TT eingeben.".into());
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err("Ungültiges Geburtsdatum: Format JJJJ-MM-TT erforderlich.".into());
    }
    if !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
        || !bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        return Err("Ungültiges Geburtsdatum: Format JJJJ-MM-TT erforderlich.".into());
    }
    let year: i32 = trimmed[0..4]
        .parse()
        .map_err(|_| "Ungültiges Geburtsjahr.".to_string())?;
    let month: u32 = trimmed[5..7]
        .parse()
        .map_err(|_| "Ungültiger Geburtsmonat.".to_string())?;
    let day: u32 = trimmed[8..10]
        .parse()
        .map_err(|_| "Ungültiger Geburtstag.".to_string())?;
    if !(1..=12).contains(&month) {
        return Err("Ungültiges Geburtsdatum: Monat muss zwischen 01 und 12 liegen.".into());
    }
    let max_day = days_in_month(year, month);
    if day < 1 || day > max_day {
        return Err(format!(
            "Ungültiges Kalenderdatum ({trimmed}): Monat {month:02} hat im Jahr {year} höchstens {max_day} Tage."
        ));
    }
    let (ry, rm, rd) = REFERENCE_DATE;
    let mut age = ry - year;
    if (rm, rd) < (month, day) {
        age -= 1;
    }
    if !(MIN_AGE..=MAX_AGE).contains(&age) {
        return Err(format!(
            "Unrealistisches Alter ({age} Jahre zur Saison 2026/27): erlaubt sind {MIN_AGE} bis {MAX_AGE} Jahre."
        ));
    }
    Ok((trimmed.to_string(), age as u8))
}

/// Parst strikt eine der 11 deutschen Taktik-Positionen (`TW`..`RF`).
pub fn parse_strict_position(raw: &str) -> Option<Position> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "TW" => Some(Position::TW),
        "IV" => Some(Position::IV),
        "LV" => Some(Position::LV),
        "RV" => Some(Position::RV),
        "DM" => Some(Position::DM),
        "OM" => Some(Position::OM),
        "LM" => Some(Position::LM),
        "RM" => Some(Position::RM),
        "ST" => Some(Position::ST),
        "LF" => Some(Position::LF),
        "RF" => Some(Position::RF),
        _ => None,
    }
}

/// Berechnet das Alter aus einem ISO-Geburtsdatum zum Saisonstart 2026/27 (mit Fallback 26).
pub fn age_from_iso(born: &str) -> u8 {
    validate_birth_date(born).map(|(_, age)| age).unwrap_or(26)
}

fn read_attr_u8(
    obj: &serde_json::Map<String, serde_json::Value>,
    key: &str,
    label: &str,
    errors: &mut Vec<FieldValidationError>,
) -> Option<u8> {
    let Some(val) = obj.get(key) else {
        errors.push(FieldValidationError {
            field: "attributes",
            message: format!("Detailwert „{label}“ fehlt (1–99 erforderlich)."),
        });
        return None;
    };
    let n = val
        .as_i64()
        .or_else(|| val.as_f64().filter(|f| f.fract() == 0.0).map(|f| f as i64));
    match n {
        Some(v) if (1..=99).contains(&v) => Some(v as u8),
        _ => {
            errors.push(FieldValidationError {
                field: "attributes",
                message: format!(
                    "Detailwert „{label}“ muss eine ganze Zahl zwischen 1 und 99 sein."
                ),
            });
            None
        }
    }
}

fn validate_attributes(
    pos: Position,
    raw: Option<&serde_json::Value>,
    errors: &mut Vec<FieldValidationError>,
) -> Option<PlayerAttributes> {
    let Some(val) = raw else {
        errors.push(FieldValidationError {
            field: "attributes",
            message: "Bitte alle positionsabhängigen Detailwerte (1–99) vollständig ausfüllen."
                .into(),
        });
        return None;
    };
    let Some(obj) = val.as_object() else {
        errors.push(FieldValidationError {
            field: "attributes",
            message: "Detailwerte haben ein ungültiges Format.".into(),
        });
        return None;
    };

    let expected_kind = match pos.line() {
        PositionGroup::Torwart => "goalkeeper",
        PositionGroup::Verteidigung => "defender",
        PositionGroup::Mittelfeld => "midfielder",
        PositionGroup::Sturm => "forward",
    };
    if let Some(kind) = obj.get("kind").and_then(|v| v.as_str()) {
        if kind != expected_kind {
            errors.push(FieldValidationError {
                field: "attributes",
                message: format!(
                    "Detailwerte passen nicht zur Position {} (erwartet: {expected_kind}, erhalten: {kind}).",
                    pos.code()
                ),
            });
            return None;
        }
    }

    let before = errors.len();
    match pos.line() {
        PositionGroup::Torwart => {
            let diving = read_attr_u8(obj, "diving", "Hechten", errors);
            let handling = read_attr_u8(obj, "handling", "Ballsicherheit", errors);
            let kicking = read_attr_u8(obj, "kicking", "Abschlag", errors);
            let positioning = read_attr_u8(obj, "positioning", "Stellungsspiel", errors);
            let reflexes = read_attr_u8(obj, "reflexes", "Reflexe", errors);
            if errors.len() == before {
                Some(PlayerAttributes::Goalkeeper {
                    diving: diving?,
                    handling: handling?,
                    kicking: kicking?,
                    positioning: positioning?,
                    reflexes: reflexes?,
                })
            } else {
                None
            }
        }
        PositionGroup::Verteidigung => {
            let pace = read_attr_u8(obj, "pace", "Tempo", errors);
            let shooting = read_attr_u8(obj, "shooting", "Schießen", errors);
            let passing = read_attr_u8(obj, "passing", "Passen", errors);
            let dribbling = read_attr_u8(obj, "dribbling", "Dribbling", errors);
            let defending = read_attr_u8(obj, "defending", "Defensive", errors);
            let physicality = read_attr_u8(obj, "physicality", "Physis", errors);
            let awareness = read_attr_u8(obj, "awareness", "Defensivbewusstsein", errors);
            let standing_tackle = read_attr_u8(obj, "standing_tackle", "Faire Zweikämpfe", errors);
            let sliding_tackle = read_attr_u8(obj, "sliding_tackle", "Grätsche", errors);
            if errors.len() == before {
                Some(PlayerAttributes::Defender {
                    main: OutfieldMainAttributes {
                        pace: pace?,
                        shooting: shooting?,
                        passing: passing?,
                        dribbling: dribbling?,
                        defending: defending?,
                        physicality: physicality?,
                    },
                    awareness: awareness?,
                    standing_tackle: standing_tackle?,
                    sliding_tackle: sliding_tackle?,
                })
            } else {
                None
            }
        }
        PositionGroup::Mittelfeld => {
            let pace = read_attr_u8(obj, "pace", "Tempo", errors);
            let shooting = read_attr_u8(obj, "shooting", "Schießen", errors);
            let passing = read_attr_u8(obj, "passing", "Passen", errors);
            let dribbling = read_attr_u8(obj, "dribbling", "Dribbling", errors);
            let defending = read_attr_u8(obj, "defending", "Defensive", errors);
            let physicality = read_attr_u8(obj, "physicality", "Physis", errors);
            let skill_dribbling = read_attr_u8(obj, "skill_dribbling", "Technik-Dribbling", errors);
            let curve = read_attr_u8(obj, "curve", "Effet", errors);
            let fk_accuracy = read_attr_u8(obj, "fk_accuracy", "Freistoßpräzision", errors);
            let long_passing = read_attr_u8(obj, "long_passing", "Lange Pässe", errors);
            let ball_control = read_attr_u8(obj, "ball_control", "Ballkontrolle", errors);
            if errors.len() == before {
                Some(PlayerAttributes::Midfielder {
                    main: OutfieldMainAttributes {
                        pace: pace?,
                        shooting: shooting?,
                        passing: passing?,
                        dribbling: dribbling?,
                        defending: defending?,
                        physicality: physicality?,
                    },
                    skill_dribbling: skill_dribbling?,
                    curve: curve?,
                    fk_accuracy: fk_accuracy?,
                    long_passing: long_passing?,
                    ball_control: ball_control?,
                })
            } else {
                None
            }
        }
        PositionGroup::Sturm => {
            let pace = read_attr_u8(obj, "pace", "Tempo", errors);
            let shooting = read_attr_u8(obj, "shooting", "Schießen", errors);
            let passing = read_attr_u8(obj, "passing", "Passen", errors);
            let dribbling = read_attr_u8(obj, "dribbling", "Dribbling", errors);
            let defending = read_attr_u8(obj, "defending", "Defensive", errors);
            let physicality = read_attr_u8(obj, "physicality", "Physis", errors);
            let crossing = read_attr_u8(obj, "crossing", "Flanken", errors);
            let finishing = read_attr_u8(obj, "finishing", "Abschluss", errors);
            let heading_accuracy =
                read_attr_u8(obj, "heading_accuracy", "Kopfballpräzision", errors);
            let short_passing = read_attr_u8(obj, "short_passing", "Kurze Pässe", errors);
            let volleys = read_attr_u8(obj, "volleys", "Volleys", errors);
            if errors.len() == before {
                Some(PlayerAttributes::Forward {
                    main: OutfieldMainAttributes {
                        pace: pace?,
                        shooting: shooting?,
                        passing: passing?,
                        dribbling: dribbling?,
                        defending: defending?,
                        physicality: physicality?,
                    },
                    crossing: crossing?,
                    finishing: finishing?,
                    heading_accuracy: heading_accuracy?,
                    short_passing: short_passing?,
                    volleys: volleys?,
                })
            } else {
                None
            }
        }
    }
}

/// Vollständigkeits- und Plausibilitätsprüfung für einen neuen Spieler.
pub fn validate_new_player(
    club_name: &str,
    input: &NewPlayerInput,
    existing_players: &[EditorPlayerView],
    existing_custom_ids: &[String],
) -> Result<CustomPlayerEntry, Vec<FieldValidationError>> {
    let mut errors = Vec::new();

    // 1. Name (Vorname optional bei Künstlername; Nachname/Künstlername Pflicht; Fallback auf legacy `name`)
    let has_split = input.first_name.is_some() || input.last_name.is_some();
    let (cleaned_first, cleaned_last, cleaned_name) = if has_split {
        let f = input
            .first_name
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let l = input
            .last_name
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if l.is_empty() {
            errors.push(FieldValidationError {
                field: "last_name",
                message: "Bitte einen Nachnamen oder Künstlernamen eingeben.".into(),
            });
        }
        let disp = compose_display_name(&f, &l);
        (f, l, disp)
    } else {
        let full = input
            .name
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let (f, l) = split_display_name(&full);
        (f, l, full)
    };

    let name_len = cleaned_name.chars().count();
    if cleaned_name.is_empty() {
        if !has_split {
            errors.push(FieldValidationError {
                field: "name",
                message: "Bitte einen Spielernamen eingeben.".into(),
            });
        }
    } else if name_len < 2 {
        errors.push(FieldValidationError {
            field: if has_split { "last_name" } else { "name" },
            message: "Der Spielername muss mindestens 2 Zeichen lang sein.".into(),
        });
    } else if name_len > 80 {
        errors.push(FieldValidationError {
            field: if has_split { "last_name" } else { "name" },
            message: "Der Spielername darf höchstens 80 Zeichen lang sein.".into(),
        });
    }

    // 2. Position
    let parsed_pos = match input.position.as_deref().map(str::trim) {
        None | Some("") => {
            errors.push(FieldValidationError {
                field: "position",
                message: "Bitte eine Position auswählen.".into(),
            });
            None
        }
        Some(raw) => match parse_strict_position(raw) {
            Some(p) => Some(p),
            None => {
                errors.push(FieldValidationError {
                    field: "position",
                    message: format!(
                        "Ungültige Position „{raw}“. Erlaubt sind: TW, IV, LV, RV, DM, OM, LM, RM, ST, LF, RF."
                    ),
                });
                None
            }
        },
    };

    // 3. Geburtsdatum
    let parsed_birth = match input.birth_date.as_deref() {
        None => {
            errors.push(FieldValidationError {
                field: "birth_date",
                message: "Bitte ein Geburtsdatum im Format JJJJ-MM-TT eingeben.".into(),
            });
            None
        }
        Some(raw) => match validate_birth_date(raw) {
            Ok((iso, _age)) => Some(iso),
            Err(msg) => {
                errors.push(FieldValidationError {
                    field: "birth_date",
                    message: msg,
                });
                None
            }
        },
    };

    // 4. Marktwert
    let parsed_market_value = match input.market_value {
        None => {
            errors.push(FieldValidationError {
                field: "market_value",
                message: "Bitte einen Marktwert größer als 0 € eingeben.".into(),
            });
            None
        }
        Some(v) if !(MIN_MARKET_VALUE..=MAX_MARKET_VALUE).contains(&v) => {
            errors.push(FieldValidationError {
                field: "market_value",
                message: "Marktwert muss zwischen 0,1 Mio. € und 500 Mio. € liegen.".into(),
            });
            None
        }
        Some(v) => Some(v as u64),
    };

    // 5. Vertragslaufzeit (Pflichtfeld 2027..=2036)
    let parsed_contract_until = match input.contract_until {
        None => {
            errors.push(FieldValidationError {
                field: "contract_until",
                message: format!(
                    "Bitte ein Vertragsende zwischen {MIN_CONTRACT_UNTIL} und {MAX_CONTRACT_UNTIL} eingeben."
                ),
            });
            None
        }
        Some(v) if !(MIN_CONTRACT_UNTIL..=MAX_CONTRACT_UNTIL).contains(&v) => {
            errors.push(FieldValidationError {
                field: "contract_until",
                message: format!(
                    "Vertragsende muss zwischen {MIN_CONTRACT_UNTIL} und {MAX_CONTRACT_UNTIL} liegen (eingegeben: {v})."
                ),
            });
            None
        }
        Some(v) => Some(v as u16),
    };

    // 6. Positionsabhängige Detailattribute (strikt 1..=99) -> Gesamtwert wird dynamisch berechnet!
    let parsed_attributes = if let Some(pos) = parsed_pos {
        validate_attributes(pos, input.attributes.as_ref(), &mut errors)
    } else {
        None
    };

    // 7. Duplikat-Prüfung im selben Verein (Name case-insensitive + Geburtsdatum)
    if !cleaned_name.is_empty() {
        if let Some(ref bdate) = parsed_birth {
            let name_lower = cleaned_name.to_lowercase();
            let duplicate = existing_players.iter().any(|p| {
                p.name.trim().to_lowercase() == name_lower
                    && p.birth_date.as_deref().map(str::trim) == Some(bdate.as_str())
            });
            if duplicate {
                errors.push(FieldValidationError {
                    field: "name",
                    message: format!(
                        "Ein Spieler „{cleaned_name}“ mit Geburtsdatum {bdate} existiert in diesem Verein bereits."
                    ),
                });
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let position = parsed_pos.unwrap();
    let birth_date = parsed_birth.unwrap();
    let market_value = parsed_market_value.unwrap();
    let contract_until = parsed_contract_until.unwrap();
    let attributes = parsed_attributes.unwrap();
    let strength = attributes.compute_overall(position);

    // Eindeutige, deterministische Custom-ID erzeugen
    let base_hash = fnv1a(&format!(
        "{club_name}|{cleaned_name}|{birth_date}|{}",
        position.code()
    ));
    let mut id = format!("custom:{base_hash:016x}");
    let mut suffix = 2u32;
    while existing_custom_ids.contains(&id) {
        id = format!("custom:{base_hash:016x}-{suffix}");
        suffix += 1;
    }

    Ok(CustomPlayerEntry {
        id,
        name: cleaned_name,
        first_name: cleaned_first,
        last_name: cleaned_last,
        position,
        birth_date,
        strength,
        market_value,
        contract_until,
        attributes: Some(attributes),
    })
}

fn format_validation_errors(errors: &[FieldValidationError]) -> String {
    errors
        .iter()
        .map(|e| e.message.as_str())
        .collect::<Vec<_>>()
        .join(" ")
}

struct BaseClubRecord {
    club_name: String,
    short: String,
    league_id: String,
    league_name: String,
    country: String,
    strength: u8,
    base_players: Vec<Player>,
}

/// Lädt alle 180 Basis-Vereine (8 Ligen + 18 CL-Externe) samt ihrer unveränderten Basis-Kader.
fn load_base_clubs() -> Result<Vec<BaseClubRecord>, String> {
    let squad_files: Vec<SquadFileDef> = data::parse_squads(&data::embedded_squads())?;
    let mut ids = Ids::default();
    let mut rng = Rng::new(1);
    let mut out = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    for src in data::embedded_sources() {
        let def: LeagueDef =
            serde_json::from_str(src).map_err(|e| format!("Liga-JSON ungültig: {e}"))?;
        let squad_file = squad_files.iter().find(|s| s.league_id == def.id);
        for c in &def.clubs {
            let players = match real_squad(c, def.tier, squad_file, &mut ids) {
                Some(mut p) => {
                    let gks = p.iter().filter(|pl| pl.position == Position::TW).count();
                    if gks < 2 {
                        let tpl = SquadTemplate {
                            gk: (2 - gks) as u8,
                            df: 0,
                            mf: 0,
                            fw: 0,
                        };
                        p.extend(generate_squad(c, tpl, &mut ids, &mut rng));
                    }
                    p
                }
                None => generate_squad(c, def.squad_template, &mut ids, &mut rng),
            };
            seen_names.insert(c.name.clone());
            out.push(BaseClubRecord {
                club_name: c.name.clone(),
                short: c.short.clone().unwrap_or_else(|| derive_short(&c.name)),
                league_id: def.id.clone(),
                league_name: def.name.clone(),
                country: def.country.clone(),
                strength: c.strength,
                base_players: players,
            });
        }
    }

    let extern_squads = squad_files.iter().find(|s| s.league_id == "extern");
    for src in data::embedded_competitions() {
        let def: CompDef =
            serde_json::from_str(src).map_err(|e| format!("Wettbewerbsdatei ungültig: {e}"))?;
        for e in &def.external_clubs {
            if seen_names.contains(&e.name) {
                continue;
            }
            let cdef = ClubDef {
                name: e.name.clone(),
                short: e.short.clone(),
                strength: e.strength,
                budget_m: None,
                players: None,
            };
            let mut players = real_squad(&cdef, 1, extern_squads, &mut ids).unwrap_or_else(|| {
                generate_squad(&cdef, SquadTemplate::default(), &mut ids, &mut rng)
            });
            let gks = players
                .iter()
                .filter(|p| p.position == Position::TW)
                .count();
            if gks < 2 {
                let tpl = SquadTemplate {
                    gk: (2 - gks) as u8,
                    df: 0,
                    mf: 0,
                    fw: 0,
                };
                players.extend(generate_squad(&cdef, tpl, &mut ids, &mut rng));
            }
            seen_names.insert(e.name.clone());
            out.push(BaseClubRecord {
                club_name: e.name.clone(),
                short: e.short.clone().unwrap_or_else(|| derive_short(&e.name)),
                league_id: "extern".into(),
                league_name: "CL-Externe".into(),
                country: "Europa".into(),
                strength: e.strength,
                base_players: players,
            });
        }
    }

    Ok(out)
}

fn effective_players_for(
    base: &BaseClubRecord,
    overrides: Option<&ClubSquadOverrides>,
) -> Vec<EditorPlayerView> {
    let removed: HashSet<&str> = overrides
        .map(|o| o.removed_player_keys.iter().map(String::as_str).collect())
        .unwrap_or_default();
    let edited = overrides.map(|o| &o.edited_players);

    let mut list: Vec<EditorPlayerView> = base
        .base_players
        .iter()
        .filter_map(|p| {
            let key = base_player_key(p.api_id.as_deref(), &p.name, p.birth_date.as_deref());
            if removed.contains(key.as_str()) {
                return None;
            }
            if let Some(ed) = edited.and_then(|map| map.get(&key)) {
                let (first_name, last_name) = ed.effective_names();
                let birth_date = ed.birth_date.clone().or_else(|| p.birth_date.clone());
                let age = birth_date
                    .as_deref()
                    .map(age_from_iso)
                    .or(ed.age)
                    .unwrap_or(p.age);
                return Some(EditorPlayerView {
                    player_key: key,
                    is_custom: false,
                    is_edited: true,
                    name: ed.name.clone(),
                    first_name,
                    last_name,
                    position: ed.position,
                    birth_date,
                    age,
                    strength: ed.effective_strength(),
                    market_value: ed.market_value,
                    contract_until: ed.contract_until,
                    attributes: ed.attributes,
                    api_id: p.api_id.clone(),
                });
            }
            Some(EditorPlayerView {
                player_key: key,
                is_custom: false,
                is_edited: false,
                name: p.name.clone(),
                first_name: p.first_name.clone(),
                last_name: p.last_name.clone(),
                position: p.position,
                birth_date: p.birth_date.clone(),
                age: p.age,
                strength: p.overall,
                market_value: p.market_value,
                contract_until: p.contract_until,
                attributes: p.attributes,
                api_id: p.api_id.clone(),
            })
        })
        .collect();

    if let Some(ov) = overrides {
        for c in &ov.added_players {
            let (first_name, last_name) = c.effective_names();
            list.push(EditorPlayerView {
                player_key: c.id.clone(),
                is_custom: true,
                is_edited: false,
                name: c.name.clone(),
                first_name,
                last_name,
                position: c.position,
                birth_date: Some(c.birth_date.clone()),
                age: age_from_iso(&c.birth_date),
                strength: c.strength,
                market_value: c.market_value,
                contract_until: c.contract_until,
                attributes: c.effective_attributes(),
                api_id: None,
            });
        }
    }

    list
}

fn build_club_detail(
    base: &BaseClubRecord,
    db: &CustomDatabase,
    live_synced: Option<bool>,
) -> EditorClubDetail {
    let ov = db.clubs.get(&base.club_name);
    let players = effective_players_for(base, ov);
    let added_count = ov.map_or(0, |o| o.added_players.len());
    let removed_count = ov.map_or(0, |o| o.removed_player_keys.len());
    let edited_count = ov.map_or(0, |o| o.edited_players.len());
    let modified = added_count > 0 || removed_count > 0 || edited_count > 0;
    EditorClubDetail {
        club_name: base.club_name.clone(),
        short: base.short.clone(),
        league_id: base.league_id.clone(),
        league_name: base.league_name.clone(),
        country: base.country.clone(),
        strength: base.strength,
        player_count: players.len(),
        modified,
        added_count,
        removed_count,
        edited_count,
        live_synced,
        players,
    }
}

/// Wendet `CustomDatabase`-Overrides auf einen frisch geladenen Vereins-Kader an.
pub(crate) fn apply_club_overrides(
    club_name: &str,
    players: &mut Vec<Player>,
    ids: &mut Ids,
    db: &CustomDatabase,
) {
    let Some(ov) = db.clubs.get(club_name) else {
        return;
    };
    if ov.is_empty() {
        return;
    }
    if !ov.removed_player_keys.is_empty() {
        let removed: HashSet<&str> = ov.removed_player_keys.iter().map(String::as_str).collect();
        players.retain(|p| {
            let key = base_player_key(p.api_id.as_deref(), &p.name, p.birth_date.as_deref());
            !removed.contains(key.as_str())
        });
    }
    if !ov.edited_players.is_empty() {
        for p in players.iter_mut() {
            let key = base_player_key(p.api_id.as_deref(), &p.name, p.birth_date.as_deref());
            if let Some(ed) = ov.edited_players.get(&key) {
                let (first_name, last_name) = ed.effective_names();
                p.name = ed.name.clone();
                p.first_name = first_name;
                p.last_name = last_name;
                p.position = ed.position;
                if let Some(ref bd) = ed.birth_date {
                    p.birth_date = Some(bd.clone());
                    p.age = age_from_iso(bd);
                } else if let Some(age) = ed.age {
                    p.age = age;
                }
                p.overall = ed.effective_strength();
                p.market_value = ed.market_value;
                p.contract_until = ed.contract_until;
                if ed.attributes.matches_position(ed.position) && ed.attributes.all_in_range() {
                    p.attributes = ed.attributes;
                }
            }
        }
    }
    for c in &ov.added_players {
        ids.player += 1;
        let (first_name, last_name) = c.effective_names();
        players.push(Player {
            id: ids.player,
            name: c.name.clone(),
            first_name,
            last_name,
            position: c.position,
            age: age_from_iso(&c.birth_date),
            birth_date: Some(c.birth_date.clone()),
            api_id: None,
            overall: c.strength,
            market_value: c.market_value,
            contract_until: c.contract_until,
            attributes: c.effective_attributes(),
            stats: PlayerStats::default(),
            suspension: None,
            injury: None,
            league_yellow_cards: 0,
            last_development: None,
        });
    }
}

/// Durchsuchbare Liste aller 180 Vereine (optional nach Suchbegriff und/oder Liga gefiltert).
pub fn list_clubs(
    db: &CustomDatabase,
    query: Option<&str>,
    league: Option<&str>,
) -> Result<Vec<EditorClubSummary>, String> {
    let base_clubs = load_base_clubs()?;
    let q = query
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty());
    let lg = league
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty() && s != "all");

    let mut out = Vec::new();
    for base in &base_clubs {
        if let Some(ref lfilter) = lg {
            if base.league_id.to_lowercase() != *lfilter
                && base.league_name.to_lowercase() != *lfilter
            {
                continue;
            }
        }
        if let Some(ref needle) = q {
            let matches = base.club_name.to_lowercase().contains(needle)
                || base.short.to_lowercase().contains(needle)
                || base.league_name.to_lowercase().contains(needle)
                || base.country.to_lowercase().contains(needle);
            if !matches {
                continue;
            }
        }
        let ov = db.clubs.get(&base.club_name);
        let players = effective_players_for(base, ov);
        let added_count = ov.map_or(0, |o| o.added_players.len());
        let removed_count = ov.map_or(0, |o| o.removed_player_keys.len());
        let edited_count = ov.map_or(0, |o| o.edited_players.len());
        out.push(EditorClubSummary {
            club_name: base.club_name.clone(),
            short: base.short.clone(),
            league_id: base.league_id.clone(),
            league_name: base.league_name.clone(),
            country: base.country.clone(),
            strength: base.strength,
            player_count: players.len(),
            modified: added_count > 0 || removed_count > 0 || edited_count > 0,
            added_count,
            removed_count,
            edited_count,
        });
    }
    Ok(out)
}

/// Liefert den aktuellen Datenbank-Kader eines Vereins (Basis + Overrides).
pub fn get_club(db: &CustomDatabase, club_name: &str) -> Result<EditorClubDetail, String> {
    let base_clubs = load_base_clubs()?;
    let base = base_clubs
        .iter()
        .find(|c| c.club_name == club_name)
        .ok_or_else(|| format!("Verein „{club_name}“ nicht in der Datenbank gefunden."))?;
    Ok(build_club_detail(base, db, None))
}

/// Validiert und fügt einen neuen Spieler dauerhaft zur Custom-Datenbank hinzu.
pub fn add_player(
    db: &mut CustomDatabase,
    club_name: &str,
    input: &NewPlayerInput,
) -> Result<(EditorClubDetail, CustomPlayerEntry), String> {
    let base_clubs = load_base_clubs()?;
    let base = base_clubs
        .iter()
        .find(|c| c.club_name == club_name)
        .ok_or_else(|| format!("Verein „{club_name}“ nicht in der Datenbank gefunden."))?;

    let ov = db.clubs.get(&base.club_name);
    let existing_players = effective_players_for(base, ov);
    let existing_custom_ids: Vec<String> = ov
        .map(|o| o.added_players.iter().map(|p| p.id.clone()).collect())
        .unwrap_or_default();

    let entry = validate_new_player(
        &base.club_name,
        input,
        &existing_players,
        &existing_custom_ids,
    )
    .map_err(|errs| format_validation_errors(&errs))?;

    db.clubs
        .entry(base.club_name.clone())
        .or_default()
        .added_players
        .push(entry.clone());

    let detail = build_club_detail(base, db, None);
    Ok((detail, entry))
}

/// Validiert Änderungen an einem bestehenden Spieler (Basis- oder Custom-Spieler)
/// und berechnet den Gesamtwert (`OVR`) dynamisch aus den Einzelattributen.
fn validate_edit_player(
    target: &EditorPlayerView,
    input: &EditPlayerInput,
    existing_players: &[EditorPlayerView],
) -> Result<EditedPlayerEntry, Vec<FieldValidationError>> {
    let mut errors = Vec::new();

    // 1. Name
    let has_split = input.first_name.is_some() || input.last_name.is_some();
    let (cleaned_first, cleaned_last, cleaned_name) = if has_split {
        let f = input
            .first_name
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let l = input
            .last_name
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if l.is_empty() {
            errors.push(FieldValidationError {
                field: "last_name",
                message: "Bitte einen Nachnamen oder Künstlernamen eingeben.".into(),
            });
        }
        let disp = compose_display_name(&f, &l);
        (f, l, disp)
    } else if let Some(raw_name) = input.name.as_deref() {
        let full = raw_name.trim().to_string();
        let (f, l) = split_display_name(&full);
        (f, l, full)
    } else {
        (
            target.first_name.clone(),
            target.last_name.clone(),
            target.name.clone(),
        )
    };

    let name_len = cleaned_name.chars().count();
    if cleaned_name.is_empty() {
        if !has_split {
            errors.push(FieldValidationError {
                field: "name",
                message: "Bitte einen Spielernamen eingeben.".into(),
            });
        }
    } else if name_len < 2 {
        errors.push(FieldValidationError {
            field: if has_split { "last_name" } else { "name" },
            message: "Der Spielername muss mindestens 2 Zeichen lang sein.".into(),
        });
    } else if name_len > 80 {
        errors.push(FieldValidationError {
            field: if has_split { "last_name" } else { "name" },
            message: "Der Spielername darf höchstens 80 Zeichen lang sein.".into(),
        });
    }

    // 2. Position
    let parsed_pos = match input.position.as_deref().map(str::trim) {
        None => Some(target.position),
        Some("") => {
            errors.push(FieldValidationError {
                field: "position",
                message: "Bitte eine Position auswählen.".into(),
            });
            None
        }
        Some(raw) => match parse_strict_position(raw) {
            Some(p) => Some(p),
            None => {
                errors.push(FieldValidationError {
                    field: "position",
                    message: format!(
                        "Ungültige Position „{raw}“. Erlaubt sind: TW, IV, LV, RV, DM, OM, LM, RM, ST, LF, RF."
                    ),
                });
                None
            }
        },
    };

    // 2b. Torwart-Schutz beim Positionswechsel vom letzten Torwart weg
    if target.position == Position::TW && parsed_pos.is_some_and(|p| p != Position::TW) {
        let gk_count = existing_players
            .iter()
            .filter(|p| p.position == Position::TW)
            .count();
        if gk_count <= 1 {
            errors.push(FieldValidationError {
                field: "position",
                message: "Mindestens ein Torwart (TW) muss im Kader verbleiben.".into(),
            });
        }
    }

    // 3. Geburtsdatum (bei bestehenden generierten Spielern ohne Geburtsdatum optional, sonst strikt)
    let (parsed_birth, parsed_age) = match input.birth_date.as_deref().map(str::trim) {
        None => (target.birth_date.clone(), Some(target.age)),
        Some("") if target.birth_date.is_none() && !target.is_custom => (None, Some(target.age)),
        Some(raw) => match validate_birth_date(raw) {
            Ok((iso, age)) => (Some(iso), Some(age)),
            Err(msg) => {
                errors.push(FieldValidationError {
                    field: "birth_date",
                    message: msg,
                });
                (None, None)
            }
        },
    };

    // 4. Marktwert
    let parsed_market_value = match input.market_value {
        None => Some(target.market_value),
        Some(v) if !(MIN_MARKET_VALUE..=MAX_MARKET_VALUE).contains(&v) => {
            errors.push(FieldValidationError {
                field: "market_value",
                message: "Marktwert muss zwischen 0,1 Mio. € und 500 Mio. € liegen.".into(),
            });
            None
        }
        Some(v) => Some(v as u64),
    };

    // 5. Vertragsende
    let parsed_contract_until = match input.contract_until {
        None => Some(target.contract_until),
        Some(v) if !(MIN_CONTRACT_UNTIL..=MAX_CONTRACT_UNTIL).contains(&v) => {
            errors.push(FieldValidationError {
                field: "contract_until",
                message: format!(
                    "Vertragsende muss zwischen {MIN_CONTRACT_UNTIL} und {MAX_CONTRACT_UNTIL} liegen (eingegeben: {v})."
                ),
            });
            None
        }
        Some(v) => Some(v as u16),
    };

    // 6. Detailattribute -> dynamische OVR-Berechnung
    let parsed_attributes = if let Some(pos) = parsed_pos {
        validate_attributes(pos, input.attributes.as_ref(), &mut errors)
    } else {
        None
    };

    // 7. Duplikat-Prüfung (alle anderen Spieler im selben Verein)
    if !cleaned_name.is_empty() {
        if let Some(ref bdate) = parsed_birth {
            let name_lower = cleaned_name.to_lowercase();
            let duplicate = existing_players.iter().any(|p| {
                p.player_key != target.player_key
                    && p.name.trim().to_lowercase() == name_lower
                    && p.birth_date.as_deref().map(str::trim) == Some(bdate.as_str())
            });
            if duplicate {
                errors.push(FieldValidationError {
                    field: "name",
                    message: format!(
                        "Ein Spieler „{cleaned_name}“ mit Geburtsdatum {bdate} existiert in diesem Verein bereits."
                    ),
                });
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let position = parsed_pos.unwrap();
    let attributes = parsed_attributes.unwrap();
    let strength = attributes.compute_overall(position);

    Ok(EditedPlayerEntry {
        name: cleaned_name,
        first_name: cleaned_first,
        last_name: cleaned_last,
        position,
        birth_date: parsed_birth,
        age: parsed_age,
        strength,
        market_value: parsed_market_value.unwrap(),
        contract_until: parsed_contract_until.unwrap(),
        attributes,
    })
}

/// Bearbeitet einen bestehenden Basis- oder Custom-Spieler dauerhaft in der Custom-Datenbank.
/// Der Gesamtwert (`strength` / `OVR`) wird stets dynamisch aus den Einzelattributen berechnet.
pub fn edit_player(
    db: &mut CustomDatabase,
    club_name: &str,
    player_key: &str,
    input: &EditPlayerInput,
) -> Result<(EditorClubDetail, EditorPlayerView, EditorPlayerView), String> {
    let base_clubs = load_base_clubs()?;
    let base = base_clubs
        .iter()
        .find(|c| c.club_name == club_name)
        .ok_or_else(|| format!("Verein „{club_name}“ nicht in der Datenbank gefunden."))?;

    let existing_players = effective_players_for(base, db.clubs.get(&base.club_name));
    let before = existing_players
        .iter()
        .find(|p| p.player_key == player_key)
        .cloned()
        .ok_or_else(|| "Spieler wurde in diesem Verein nicht gefunden.".to_string())?;

    let edited = validate_edit_player(&before, input, &existing_players)
        .map_err(|errs| format_validation_errors(&errs))?;

    let club_ov = db.clubs.entry(base.club_name.clone()).or_default();
    if before.is_custom {
        let Some(custom) = club_ov
            .added_players
            .iter_mut()
            .find(|p| p.id == player_key)
        else {
            return Err("Custom-Spieler wurde nicht gefunden.".to_string());
        };
        custom.name = edited.name.clone();
        custom.first_name = edited.first_name.clone();
        custom.last_name = edited.last_name.clone();
        custom.position = edited.position;
        if let Some(ref bd) = edited.birth_date {
            custom.birth_date = bd.clone();
        }
        custom.strength = edited.strength;
        custom.market_value = edited.market_value;
        custom.contract_until = edited.contract_until;
        custom.attributes = Some(edited.attributes);
    } else {
        club_ov
            .edited_players
            .insert(player_key.to_string(), edited);
    }

    let detail = build_club_detail(base, db, None);
    let after = detail
        .players
        .iter()
        .find(|p| p.player_key == player_key)
        .cloned()
        .ok_or_else(|| "Bearbeiteter Spieler konnte nicht geladen werden.".to_string())?;
    Ok((detail, before, after))
}

/// Entfernt einen Spieler dauerhaft aus der Custom-Datenbank (mit Mindestkader- & Torwart-Schutz).
pub fn remove_player(
    db: &mut CustomDatabase,
    club_name: &str,
    player_key: &str,
) -> Result<(EditorClubDetail, EditorPlayerView), String> {
    let base_clubs = load_base_clubs()?;
    let base = base_clubs
        .iter()
        .find(|c| c.club_name == club_name)
        .ok_or_else(|| format!("Verein „{club_name}“ nicht in der Datenbank gefunden."))?;

    let current = effective_players_for(base, db.clubs.get(&base.club_name));
    let target = current
        .iter()
        .find(|p| p.player_key == player_key)
        .cloned()
        .ok_or_else(|| "Spieler wurde in diesem Verein nicht gefunden.".to_string())?;

    if current.len() <= MIN_SQUAD_SIZE {
        return Err(format!(
            "Mindestkader unterschritten: Ein Verein benötigt mindestens {MIN_SQUAD_SIZE} Spieler."
        ));
    }

    if target.position == Position::TW {
        let gk_count = current
            .iter()
            .filter(|p| p.position == Position::TW)
            .count();
        if gk_count <= 1 {
            return Err("Mindestens ein Torwart (TW) muss im Kader verbleiben.".into());
        }
    }

    let entry = db.clubs.entry(base.club_name.clone()).or_default();
    if target.is_custom {
        entry.added_players.retain(|p| p.id != player_key);
    } else {
        entry.edited_players.remove(player_key);
        if !entry.removed_player_keys.iter().any(|k| k == player_key) {
            entry.removed_player_keys.push(player_key.to_string());
        }
    }

    if entry.is_empty() {
        db.clubs.remove(&base.club_name);
    }

    let detail = build_club_detail(base, db, None);
    Ok((detail, target))
}

/// Setzt einen einzelnen Verein auf die eingebetteten Standarddaten zurück.
pub fn reset_club(db: &mut CustomDatabase, club_name: &str) -> Result<EditorClubDetail, String> {
    let base_clubs = load_base_clubs()?;
    let base = base_clubs
        .iter()
        .find(|c| c.club_name == club_name)
        .ok_or_else(|| format!("Verein „{club_name}“ nicht in der Datenbank gefunden."))?;
    db.clubs.remove(&base.club_name);
    Ok(build_club_detail(base, db, None))
}

/// Setzt alle Datenbank-Änderungen zurück.
pub fn reset_all(db: &mut CustomDatabase) {
    db.clubs.clear();
}

/// Prüft, ob eine `PlayerId` im laufenden Spielstand bereits in Spielereignissen oder Transfers referenziert ist.
fn player_is_referenced_in_state(state: &GameState, pid: PlayerId) -> bool {
    let in_events = state
        .leagues
        .iter()
        .flat_map(|l| l.fixtures.iter())
        .chain(state.competitions.iter().flat_map(|c| c.fixtures.iter()))
        .flat_map(|m| m.events.iter())
        .any(|e| match &e.kind {
            EventKind::Goal { scorer, assist, .. } => *scorer == pid || *assist == Some(pid),
            EventKind::YellowCard { player }
            | EventKind::RedCard { player }
            | EventKind::Injury { player, .. }
            | EventKind::PenaltyMissed { player } => *player == pid,
            EventKind::Substitution {
                player_out,
                player_in,
            } => *player_out == pid || *player_in == pid,
        });
    if in_events {
        return true;
    }
    state.transfers.iter().any(|t| t.player_id == pid)
}

fn max_player_id(state: &GameState) -> PlayerId {
    state
        .leagues
        .iter()
        .flat_map(|l| l.clubs.iter())
        .chain(state.external_clubs.iter())
        .flat_map(|c| c.players.iter())
        .map(|p| p.id)
        .max()
        .unwrap_or(0)
}

fn find_club_mut_by_name<'a>(state: &'a mut GameState, club_name: &str) -> Option<&'a mut Club> {
    state
        .leagues
        .iter_mut()
        .flat_map(|l| l.clubs.iter_mut())
        .chain(state.external_clubs.iter_mut())
        .find(|c| c.name == club_name)
}

/// Übernimmt einen neu angelegten Spieler sicher (ohne ID-Konflikt) in einen laufenden Spielstand,
/// falls der Verein dort aktiv ist.
pub fn sync_add_to_state(
    state: &mut GameState,
    club_name: &str,
    entry: &CustomPlayerEntry,
) -> bool {
    let next_id = max_player_id(state) + 1;
    let Some(club) = find_club_mut_by_name(state, club_name) else {
        return false;
    };
    let dup = club.players.iter().any(|p| {
        p.name.eq_ignore_ascii_case(&entry.name)
            && p.birth_date.as_deref() == Some(entry.birth_date.as_str())
    });
    if dup {
        return false;
    }
    let (first_name, last_name) = entry.effective_names();
    club.players.push(Player {
        id: next_id,
        name: entry.name.clone(),
        first_name,
        last_name,
        position: entry.position,
        age: age_from_iso(&entry.birth_date),
        birth_date: Some(entry.birth_date.clone()),
        api_id: None,
        overall: entry.strength,
        market_value: entry.market_value,
        contract_until: entry.contract_until,
        attributes: entry.effective_attributes(),
        stats: PlayerStats::default(),
        suspension: None,
        injury: None,
        league_yellow_cards: 0,
        last_development: None,
    });
    true
}

/// Übernimmt die Bearbeitung eines Spielers sicher in einen laufenden Spielstand,
/// falls der Verein dort aktiv ist.
pub fn sync_edit_to_state(
    state: &mut GameState,
    club_name: &str,
    before: &EditorPlayerView,
    after: &EditorPlayerView,
) -> bool {
    let Some(club) = find_club_mut_by_name(state, club_name) else {
        return false;
    };
    let found = club.players.iter_mut().find(|p| {
        if before.is_custom {
            p.name.eq_ignore_ascii_case(&before.name)
                && p.birth_date.as_deref() == before.birth_date.as_deref()
        } else {
            let key = base_player_key(p.api_id.as_deref(), &p.name, p.birth_date.as_deref());
            key == before.player_key
                || (p.name.eq_ignore_ascii_case(&before.name)
                    && p.birth_date.as_deref() == before.birth_date.as_deref())
        }
    });
    let Some(player) = found else {
        return false;
    };
    player.name = after.name.clone();
    player.first_name = after.first_name.clone();
    player.last_name = after.last_name.clone();
    player.position = after.position;
    player.birth_date = after.birth_date.clone();
    player.age = after.age;
    player.overall = after.strength;
    player.market_value = after.market_value;
    player.contract_until = after.contract_until;
    player.attributes = after.attributes;
    true
}

/// Entfernt einen Spieler sicher aus einem laufenden Spielstand, sofern keine Spielereignis-
/// oder Transfer-Referenzen beschädigt werden und der Mindestkader erhalten bleibt.
pub fn sync_remove_from_state(
    state: &mut GameState,
    club_name: &str,
    removed: &EditorPlayerView,
) -> bool {
    let target_pid = {
        let club = state
            .leagues
            .iter()
            .flat_map(|l| l.clubs.iter())
            .chain(state.external_clubs.iter())
            .find(|c| c.name == club_name);
        let Some(club) = club else {
            return false;
        };
        if club.players.len() <= MIN_SQUAD_SIZE {
            return false;
        }
        let found = club.players.iter().find(|p| {
            if removed.is_custom {
                p.name.eq_ignore_ascii_case(&removed.name)
                    && p.birth_date.as_deref() == removed.birth_date.as_deref()
            } else {
                base_player_key(p.api_id.as_deref(), &p.name, p.birth_date.as_deref())
                    == removed.player_key
            }
        });
        let Some(player) = found else {
            return false;
        };
        if player.position == Position::TW {
            let gks = club
                .players
                .iter()
                .filter(|p| p.position == Position::TW)
                .count();
            if gks <= 1 {
                return false;
            }
        }
        player.id
    };

    if player_is_referenced_in_state(state, target_pid) {
        return false;
    }

    if let Some(club) = find_club_mut_by_name(state, club_name) {
        let before = club.players.len();
        club.players.retain(|p| p.id != target_pid);
        return club.players.len() < before;
    }
    false
}
