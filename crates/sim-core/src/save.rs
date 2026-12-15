//! Versioniertes Spielstand-Format (`SaveFile`) ohne OS- oder Zeit-Abhängigkeiten (WASM-tauglich).
use crate::model::MatchStatus;
use crate::state::GameState;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Aktuelle Schema-Version für exportierte und gespeicherte Spielstände.
pub const SAVE_SCHEMA_VERSION: u32 = 1;

/// Kompakte Metadaten eines Spielstands für Übersichten, Auto-Save-Status und Slot-Listen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveMeta {
    #[serde(default)]
    pub name: Option<String>,
    pub season_label: String,
    pub matchday: u16,
    pub total_steps: u16,
    #[serde(default)]
    pub step_label: String,
    pub competitions_count: usize,
    pub matches_played: usize,
    #[serde(default)]
    pub season_over: bool,
}

/// Vollständiger versionierter Spielstand-Umschlag.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SaveFile {
    pub schema_version: u32,
    #[serde(default)]
    pub saved_at: String,
    pub meta: SaveMeta,
    pub state: GameState,
}

/// Leichtgewichtiger Header ohne `GameState` für schnelles Auflisten von Speicherständen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveHeader {
    pub schema_version: u32,
    #[serde(default)]
    pub saved_at: String,
    pub meta: SaveMeta,
}

/// Berechnet aktuelle Metadaten aus einem `GameState`.
pub fn build_meta(state: &GameState, name: Option<String>) -> SaveMeta {
    let cleaned_name = name.map(|n| n.trim().to_string()).filter(|n| !n.is_empty());

    let season_label = state
        .leagues
        .first()
        .map(|l| l.season.clone())
        .or_else(|| state.competitions.first().map(|c| c.season.clone()))
        .unwrap_or_else(|| "2025/26".into());

    let matches_played = state
        .leagues
        .iter()
        .flat_map(|l| l.fixtures.iter())
        .chain(state.competitions.iter().flat_map(|c| c.fixtures.iter()))
        .filter(|m| m.status == MatchStatus::Played)
        .count();

    let step_label = state
        .current_step()
        .map(|s| s.label.clone())
        .unwrap_or_else(|| {
            if state.season_over() {
                "Saison beendet".into()
            } else {
                format!("{}. Spieltag", state.current_matchday)
            }
        });

    SaveMeta {
        name: cleaned_name,
        season_label,
        matchday: state.current_matchday,
        total_steps: state.max_matchday(),
        step_label,
        competitions_count: state.leagues.len() + state.competitions.len(),
        matches_played,
        season_over: state.season_over(),
    }
}

/// Erzeugt ein `SaveFile` für den aktuellen `GameState`.
pub fn to_save_file(state: &GameState, name: Option<String>, saved_at: Option<String>) -> SaveFile {
    SaveFile {
        schema_version: SAVE_SCHEMA_VERSION,
        saved_at: saved_at.unwrap_or_default(),
        meta: build_meta(state, name),
        state: state.clone(),
    }
}

/// Serialisiert den `GameState` als versioniertes JSON.
pub fn to_save_json(
    state: &GameState,
    name: Option<String>,
    saved_at: Option<String>,
) -> Result<String, String> {
    let envelope = to_save_file(state, name, saved_at);
    serde_json::to_string(&envelope)
        .map_err(|e| format!("Spielstand konnte nicht serialisiert werden: {e}"))
}

fn validate_raw_envelope(json: &str) -> Result<Value, String> {
    if json.trim().is_empty() {
        return Err("Spielstand-Datei ist leer.".into());
    }
    let raw: Value =
        serde_json::from_str(json).map_err(|e| format!("Ungültige JSON-Datei: {e}"))?;
    let obj = raw
        .as_object()
        .ok_or_else(|| "Ungültiges Spielstand-Format: JSON-Objekt erwartet.".to_string())?;

    let version = obj
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| {
            "Ungültiges Spielstand-Format: Feld 'schema_version' fehlt oder ist ungültig."
                .to_string()
        })?;

    if version != SAVE_SCHEMA_VERSION as u64 {
        return Err(format!(
            "Nicht unterstützte Spielstand-Version {version} (unterstützt: Version {SAVE_SCHEMA_VERSION})."
        ));
    }

    if !obj.contains_key("meta") {
        return Err("Ungültiges Spielstand-Format: Feld 'meta' fehlt.".into());
    }

    Ok(raw)
}

/// Liest und validiert nur den Header (`schema_version`, `saved_at`, `meta`) eines Spielstands.
pub fn parse_save_header(json: &str) -> Result<SaveHeader, String> {
    let raw = validate_raw_envelope(json)?;
    serde_json::from_value(raw).map_err(|e| format!("Spielstand-Metadaten sind ungültig: {e}"))
}

/// Validiert und deserialisiert einen vollständigen Spielstand.
pub fn from_save_json(json: &str) -> Result<SaveFile, String> {
    let raw = validate_raw_envelope(json)?;
    if raw.get("state").is_none() {
        return Err("Ungültiges Spielstand-Format: Feld 'state' fehlt.".into());
    }
    let save: SaveFile = serde_json::from_value(raw)
        .map_err(|e| format!("Spielstand-Struktur ist ungültig: {e}"))?;

    if save.state.leagues.is_empty() && save.state.competitions.is_empty() {
        return Err("Spielstand enthält keine Ligen oder Wettbewerbe.".into());
    }
    if save.state.current_matchday == 0 {
        return Err("Spielstand hat einen ungültigen Spieltag (0).".into());
    }
    if save.state.calendar.is_empty() {
        return Err("Spielstand enthält keinen Saisonkalender.".into());
    }

    Ok(save)
}
