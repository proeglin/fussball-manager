//! Persistente Spielstand-Speicherung auf Platte für die Tauri-Desktop-App.
//! Speichert im Tauri-App-Data-Verzeichnis unter `saves/` (`autosave.json` und `slots/*.json`).
use serde::Serialize;
use sim_core::achievements::AchievementProfile;
use sim_core::editor::CustomDatabase;
use sim_core::save::{from_save_json, parse_save_header, to_save_json, SaveMeta};
use sim_core::tournaments::TournamentState;
use sim_core::GameState;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::Manager;

#[derive(Clone, Debug, Serialize)]
pub struct SaveSlotInfo {
    pub id: String,
    pub name: String,
    pub saved_at: String,
    pub meta: SaveMeta,
    pub size_bytes: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct LoadedSave {
    pub overview: serde_json::Value,
    pub saved_at: String,
    pub meta: SaveMeta,
}

/// Löst das Basis-Datenverzeichnis mit optionalem `FUSSBALL_SAISON_DATA_DIR`-Override auf.
pub(crate) fn resolve_data_root_with_override(
    env_override: Option<&str>,
    default_dir: PathBuf,
) -> Result<PathBuf, String> {
    if let Some(raw) = env_override {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            fs::create_dir_all(&p)
                .map_err(|e| format!("App-Datenverzeichnis konnte nicht erstellt werden: {e}"))?;
            return Ok(p);
        }
    }
    fs::create_dir_all(&default_dir)
        .map_err(|e| format!("App-Datenverzeichnis konnte nicht erstellt werden: {e}"))?;
    Ok(default_dir)
}

/// Liefert das Basis-App-Data-Verzeichnis (versionsunabhängig über `tauri.conf.json` `identifier`).
/// Optional über `FUSSBALL_SAISON_DATA_DIR` für isolierte Tests überschreibbar.
pub fn app_data_root(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let env_override = std::env::var("FUSSBALL_SAISON_DATA_DIR").ok();
    if let Some(ref raw) = env_override {
        if !raw.trim().is_empty() {
            return resolve_data_root_with_override(Some(raw.as_str()), PathBuf::new());
        }
    }
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("App-Data-Verzeichnis nicht verfügbar: {e}"))?;
    resolve_data_root_with_override(None, base)
}

/// Liefert das benutzerisolierte Basisverzeichnis für Spielstände (`<root>/users/<slug>/saves`).
pub fn saves_dir_for_user(root: &Path, slug: &str) -> Result<PathBuf, String> {
    let user_dir = crate::auth::user_root_dir(root, slug)?;
    let base = user_dir.join("saves");
    fs::create_dir_all(base.join("slots"))
        .map_err(|e| format!("Speicherverzeichnis konnte nicht erstellt werden: {e}"))?;
    Ok(base)
}

/// Liefert den benutzerisolierten Dateipfad für die dauerhafte Custom-Datenbank
/// (`<root>/users/<slug>/custom-db/squad-overrides.json`).
pub fn custom_db_path_for_user(root: &Path, slug: &str) -> Result<PathBuf, String> {
    let user_dir = crate::auth::user_root_dir(root, slug)?;
    let dir = user_dir.join("custom-db");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Custom-DB-Verzeichnis konnte nicht erstellt werden: {e}"))?;
    Ok(dir.join("squad-overrides.json"))
}

/// Liefert den benutzerisolierten Dateipfad für das Achievement-Profil
/// (`<root>/users/<slug>/profile/achievements.json`).
pub fn achievements_path_for_user(root: &Path, slug: &str) -> Result<PathBuf, String> {
    let user_dir = crate::auth::user_root_dir(root, slug)?;
    let dir = user_dir.join("profile");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Profil-Verzeichnis konnte nicht erstellt werden: {e}"))?;
    Ok(dir.join("achievements.json"))
}

/// Liefert den benutzerisolierten Dateipfad für das Profilbild / Avatar
/// (`<root>/users/<slug>/profile/avatar.json`).
pub fn avatar_path_for_user(root: &Path, slug: &str) -> Result<PathBuf, String> {
    let user_dir = crate::auth::user_root_dir(root, slug)?;
    let dir = user_dir.join("profile");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("Profil-Verzeichnis konnte nicht erstellt werden: {e}"))?;
    Ok(dir.join("avatar.json"))
}

const MAX_AVATAR_DATA_URL_BYTES: usize = 700_000;

#[derive(Clone, Debug, Serialize, serde::Deserialize)]
struct StoredAvatar {
    #[serde(default)]
    data_url: String,
}

pub fn validate_avatar_data_url(data_url: &str) -> Result<&str, String> {
    let trimmed = data_url.trim();
    if trimmed.is_empty() {
        return Err("Avatar-Bilddaten dürfen nicht leer sein.".into());
    }
    if trimmed.len() > MAX_AVATAR_DATA_URL_BYTES {
        return Err("Das Avatar-Bild ist zu groß (maximal ca. 500 KB erlaubt).".into());
    }
    if !trimmed.starts_with("data:image/") || !trimmed.contains(";base64,") {
        return Err("Ungültiges Bildformat für den Benutzer-Avatar.".into());
    }
    Ok(trimmed)
}

pub fn read_user_avatar(path: &Path) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Benutzer-Avatar konnte nicht gelesen werden: {e}"))?;
    let parsed: StoredAvatar =
        serde_json::from_str(&raw).map_err(|e| format!("Benutzer-Avatar ist beschädigt: {e}"))?;
    if validate_avatar_data_url(&parsed.data_url).is_err() {
        return Ok(None);
    }
    Ok(Some(parsed.data_url))
}

pub fn write_user_avatar(path: &Path, data_url: &str) -> Result<(), String> {
    let clean = validate_avatar_data_url(data_url)?;
    let payload = StoredAvatar {
        data_url: clean.to_string(),
    };
    let json = serde_json::to_string(&payload)
        .map_err(|e| format!("Benutzer-Avatar konnte nicht serialisiert werden: {e}"))?;
    atomic_write(path, &json)
}

pub fn delete_user_avatar(path: &Path) -> Result<(), String> {
    if path.exists() {
        fs::remove_file(path)
            .map_err(|e| format!("Benutzer-Avatar konnte nicht entfernt werden: {e}"))?;
    }
    Ok(())
}

/// Liest die dauerhafte Custom-Datenbank (oder liefert eine leere, falls noch nicht vorhanden).
pub fn read_custom_db(path: &Path) -> Result<CustomDatabase, String> {
    if !path.exists() {
        return Ok(CustomDatabase::default());
    }
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Custom-Datenbank konnte nicht gelesen werden: {e}"))?;
    CustomDatabase::from_json(&raw)
}

/// Speichert die Custom-Datenbank atomar (`.tmp` + `rename`).
pub fn write_custom_db(path: &Path, db: &CustomDatabase) -> Result<(), String> {
    let json = db.to_json()?;
    atomic_write(path, &json)
}

/// Liest das spielstandübergreifende Achievement-Profil (oder liefert ein frisches Default-Profil).
pub fn read_achievements_profile(path: &Path) -> Result<AchievementProfile, String> {
    if !path.exists() {
        return Ok(AchievementProfile::default());
    }
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Achievement-Profil konnte nicht gelesen werden: {e}"))?;
    AchievementProfile::from_json(&raw)
}

/// Speichert das Achievement-Profil atomar (`.tmp` + `rename`).
pub fn write_achievements_profile(path: &Path, profile: &AchievementProfile) -> Result<(), String> {
    let json = profile.to_json()?;
    atomic_write(path, &json)
}

/// Speichert den laufenden historischen Turnierstand strikt getrennt vom Liga-Auto-Save
/// unter `<app_data_dir>/saves/tournament-autosave.json` atomar ab.
pub fn write_tournament_autosave(dir: &Path, state: &TournamentState) -> Result<(), String> {
    let json = state.to_json()?;
    let path = dir.join("tournament-autosave.json");
    atomic_write(&path, &json)
}

/// Liest den gespeicherten historischen Turnierstand (oder `None`, falls keiner existiert).
pub fn read_tournament_autosave(dir: &Path) -> Result<Option<TournamentState>, String> {
    let path = dir.join("tournament-autosave.json");
    if !path.exists() {
        return Ok(None);
    }
    let json = fs::read_to_string(&path)
        .map_err(|e| format!("Turnier-Auto-Save konnte nicht gelesen werden: {e}"))?;
    TournamentState::from_json(&json).map(Some)
}

/// Löscht den gespeicherten historischen Turnierstand, falls vorhanden.
pub fn delete_tournament_autosave(dir: &Path) -> Result<(), String> {
    let path = dir.join("tournament-autosave.json");
    if path.exists() {
        fs::remove_file(&path)
            .map_err(|e| format!("Turnier-Auto-Save konnte nicht gelöscht werden: {e}"))?;
    }
    Ok(())
}

/// Schreibt eine Datei crash-sicher & atomar über eine eindeutige temporäre `.tmp`-Datei,
/// `sync_all()` und anschließendes `rename` (inkl. kurzem Windows-Retry bei Virenscanner-Locks).
pub fn atomic_write(target: &Path, content: &str) -> Result<(), String> {
    static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Verzeichnis konnte nicht erstellt werden: {e}"))?;
    }
    let file_name = target
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Ungültiger Ziel-Dateiname".to_string())?;
    let seq = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp = target.with_file_name(format!("{file_name}.{}.{seq}.tmp", std::process::id()));

    {
        let mut file = File::create(&tmp)
            .map_err(|e| format!("Temporäre Datei konnte nicht erstellt werden: {e}"))?;
        file.write_all(content.as_bytes()).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Temporäre Datei konnte nicht geschrieben werden: {e}")
        })?;
        file.sync_all().map_err(|e| {
            let _ = fs::remove_file(&tmp);
            format!("Temporäre Datei konnte nicht auf Datenträger synchronisiert werden: {e}")
        })?;
    }

    let mut last_err = None;
    for attempt in 0..5 {
        match fs::rename(&tmp, target) {
            Ok(()) => return Ok(()),
            Err(e) => {
                let retryable = matches!(
                    e.kind(),
                    std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::WouldBlock
                ) || matches!(e.raw_os_error(), Some(5 | 32 | 33));
                last_err = Some(e);
                if retryable && attempt < 4 {
                    thread::sleep(Duration::from_millis(20 * (attempt as u64 + 1)));
                    continue;
                }
                break;
            }
        }
    }

    let _ = fs::remove_file(&tmp);
    Err(format!(
        "Datei konnte nicht atomar gespeichert werden: {}",
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "unbekannter Fehler".to_string())
    ))
}

/// Strenge Validierung einer Slot-ID ohne Path-Traversal (nur ASCII `[a-zA-Z0-9_-]`).
pub fn validate_slot_id(id: &str) -> Result<&str, String> {
    if id.is_empty() || id.len() > 96 {
        return Err("Ungültige Speicherstand-ID.".into());
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("Ungültige Zeichen in der Speicherstand-ID.".into());
    }
    Ok(id)
}

/// Erzeugt eine sichere, dateisystemtaugliche Slug-ID für einen benannten Slot.
pub fn make_slot_id(slots_dir: &Path, name: &str, saved_at: &str) -> String {
    let ts: String = saved_at
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(15)
        .collect();
    let ts_part = if ts.is_empty() {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("{secs}")
    } else {
        ts
    };

    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in name.chars() {
        let lower = ch.to_ascii_lowercase();
        let mapped = match lower {
            'a'..='z' | '0'..='9' => Some(lower),
            'ä' => {
                slug.push_str("ae");
                prev_dash = false;
                None
            }
            'ö' => {
                slug.push_str("oe");
                prev_dash = false;
                None
            }
            'ü' => {
                slug.push_str("ue");
                prev_dash = false;
                None
            }
            'ß' => {
                slug.push_str("ss");
                prev_dash = false;
                None
            }
            _ => {
                if !prev_dash && !slug.is_empty() {
                    slug.push('-');
                    prev_dash = true;
                }
                None
            }
        };
        if let Some(c) = mapped {
            slug.push(c);
            prev_dash = false;
        }
        if slug.len() >= 40 {
            break;
        }
    }
    let slug = slug.trim_matches('-');
    let base = if slug.is_empty() {
        format!("{ts_part}_spielstand")
    } else {
        format!("{ts_part}_{slug}")
    };

    let mut candidate = base.clone();
    let mut suffix = 2u32;
    while slots_dir.join(format!("{candidate}.json")).exists() {
        candidate = format!("{base}-{suffix}");
        suffix += 1;
    }
    candidate
}

fn fallback_iso_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // Howard Hinnants ziviler Kalenderalgorithmus (UTC, ohne externe Crates).
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

pub fn normalize_timestamp(saved_at: Option<String>) -> String {
    saved_at
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(fallback_iso_timestamp)
}

pub fn write_autosave(
    dir: &Path,
    state: &GameState,
    saved_at: Option<String>,
) -> Result<SaveSlotInfo, String> {
    let ts = normalize_timestamp(saved_at);
    let json = to_save_json(state, Some("Auto-Save".into()), Some(ts.clone()))?;
    let path = dir.join("autosave.json");
    atomic_write(&path, &json)?;
    let header = parse_save_header(&json)?;
    Ok(SaveSlotInfo {
        id: "autosave".into(),
        name: "Auto-Save".into(),
        saved_at: header.saved_at,
        meta: header.meta,
        size_bytes: json.len(),
    })
}

pub fn read_autosave_info(dir: &Path) -> Result<Option<SaveSlotInfo>, String> {
    let path = dir.join("autosave.json");
    if !path.exists() {
        return Ok(None);
    }
    let json = fs::read_to_string(&path)
        .map_err(|e| format!("Auto-Save konnte nicht gelesen werden: {e}"))?;
    let header = parse_save_header(&json)?;
    Ok(Some(SaveSlotInfo {
        id: "autosave".into(),
        name: header
            .meta
            .name
            .clone()
            .unwrap_or_else(|| "Auto-Save".into()),
        saved_at: header.saved_at,
        meta: header.meta,
        size_bytes: json.len(),
    }))
}

pub fn read_autosave_file(dir: &Path) -> Result<Option<sim_core::save::SaveFile>, String> {
    let path = dir.join("autosave.json");
    if !path.exists() {
        return Ok(None);
    }
    let json = fs::read_to_string(&path)
        .map_err(|e| format!("Auto-Save konnte nicht gelesen werden: {e}"))?;
    from_save_json(&json).map(Some)
}

pub fn list_slots_in_dir(dir: &Path) -> Result<Vec<SaveSlotInfo>, String> {
    let slots_dir = dir.join("slots");
    if !slots_dir.exists() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(&slots_dir)
        .map_err(|e| format!("Speicherstände konnten nicht gelesen werden: {e}"))?;
    let mut items = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        if validate_slot_id(stem).is_err() {
            continue;
        }
        let Ok(json) = fs::read_to_string(&path) else {
            continue;
        };
        if let Ok(header) = parse_save_header(&json) {
            let name = header
                .meta
                .name
                .clone()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| stem.to_string());
            items.push(SaveSlotInfo {
                id: stem.to_string(),
                name,
                saved_at: header.saved_at,
                meta: header.meta,
                size_bytes: json.len(),
            });
        }
    }
    items.sort_by(|a, b| {
        b.saved_at
            .cmp(&a.saved_at)
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(items)
}

pub fn write_slot_in_dir(
    dir: &Path,
    state: &GameState,
    name: String,
    saved_at: Option<String>,
) -> Result<SaveSlotInfo, String> {
    let trimmed = name.trim().to_string();
    if trimmed.is_empty() {
        return Err("Bitte einen Namen für den Spielstand eingeben.".into());
    }
    let slots_dir = dir.join("slots");
    fs::create_dir_all(&slots_dir)
        .map_err(|e| format!("Slot-Verzeichnis konnte nicht erstellt werden: {e}"))?;
    let ts = normalize_timestamp(saved_at);
    let id = make_slot_id(&slots_dir, &trimmed, &ts);
    let json = to_save_json(state, Some(trimmed.clone()), Some(ts))?;
    let path = slots_dir.join(format!("{id}.json"));
    atomic_write(&path, &json)?;
    let header = parse_save_header(&json)?;
    Ok(SaveSlotInfo {
        id,
        name: trimmed,
        saved_at: header.saved_at,
        meta: header.meta,
        size_bytes: json.len(),
    })
}

pub fn read_slot_in_dir(dir: &Path, id: &str) -> Result<sim_core::save::SaveFile, String> {
    let clean = validate_slot_id(id)?;
    let path = dir.join("slots").join(format!("{clean}.json"));
    if !path.exists() {
        return Err("Speicherstand nicht gefunden.".into());
    }
    let json = fs::read_to_string(&path)
        .map_err(|e| format!("Speicherstand konnte nicht gelesen werden: {e}"))?;
    from_save_json(&json)
}

pub fn delete_slot_in_dir(dir: &Path, id: &str) -> Result<(), String> {
    let clean = validate_slot_id(id)?;
    let path = dir.join("slots").join(format!("{clean}.json"));
    if !path.exists() {
        return Err("Speicherstand nicht gefunden.".into());
    }
    fs::remove_file(&path).map_err(|e| format!("Speicherstand konnte nicht gelöscht werden: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_id_validation_blocks_path_traversal() {
        assert!(validate_slot_id("../secret").is_err());
        assert!(validate_slot_id("..\\secret").is_err());
        assert!(validate_slot_id("foo/bar").is_err());
        assert!(validate_slot_id("foo.json").is_err());
        assert!(validate_slot_id("").is_err());
        assert!(validate_slot_id("20261215T190000Z_saison-2025-26").is_ok());
    }

    #[test]
    fn autosave_and_slots_roundtrip_atomically() {
        let dir = std::env::temp_dir().join(format!("fussball_saison_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut state = GameState::new_embedded_with(
            7,
            Some(sim_core::Selection {
                leagues: vec!["bundesliga".into()],
                competitions: vec![],
            }),
        )
        .unwrap();
        state.finish_matchday().unwrap();

        let auto_info = write_autosave(&dir, &state, Some("2026-12-15T18:00:00Z".into())).unwrap();
        assert_eq!(auto_info.meta.matchday, 2);
        assert!(dir.join("autosave.json").exists());
        assert!(!dir.join("autosave.json.tmp").exists());

        let loaded_auto = read_autosave_file(&dir).unwrap().unwrap();
        assert_eq!(loaded_auto.state.current_matchday, 2);

        let slot = write_slot_in_dir(
            &dir,
            &state,
            "Saison 2025/26 – Spieltag 2".into(),
            Some("2026-12-15T18:05:00Z".into()),
        )
        .unwrap();
        let list = list_slots_in_dir(&dir).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, slot.id);
        assert_eq!(list[0].name, "Saison 2025/26 – Spieltag 2");

        let loaded_slot = read_slot_in_dir(&dir, &slot.id).unwrap();
        assert_eq!(loaded_slot.state.current_matchday, 2);

        delete_slot_in_dir(&dir, &slot.id).unwrap();
        assert!(list_slots_in_dir(&dir).unwrap().is_empty());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_db_roundtrip_atomically() {
        let dir = std::env::temp_dir().join(format!("fussball_saison_cdb_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("squad-overrides.json");

        assert!(read_custom_db(&path).unwrap().is_empty());

        let mut db = CustomDatabase::default();
        sim_core::editor::add_player(
            &mut db,
            "FC Bayern München",
            &sim_core::editor::NewPlayerInput {
                name: Some("Tauri Testspieler".into()),
                first_name: None,
                last_name: None,
                position: Some("OM".into()),
                birth_date: Some("2001-03-14".into()),
                strength: Some(82),
                market_value: Some(15_000_000),
                contract_until: Some(2030),
                attributes: Some(serde_json::json!({
                    "kind": "midfielder",
                    "pace": 80,
                    "shooting": 78,
                    "passing": 84,
                    "dribbling": 85,
                    "defending": 55,
                    "physicality": 70,
                    "skill_dribbling": 85,
                    "curve": 80,
                    "fk_accuracy": 76,
                    "long_passing": 82,
                    "ball_control": 85
                })),
            },
        )
        .unwrap();

        write_custom_db(&path, &db).unwrap();
        assert!(path.exists());
        assert!(!dir.join("squad-overrides.json.tmp").exists());

        let loaded = read_custom_db(&path).unwrap();
        assert_eq!(loaded, db);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tournament_autosave_is_isolated_from_league_autosave() {
        let dir =
            std::env::temp_dir().join(format!("fussball_saison_tourn_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let mut t = sim_core::tournaments::TournamentState::start("wc_2014", 2014).unwrap();
        t.simulate_round(None).unwrap();

        write_tournament_autosave(&dir, &t).unwrap();
        assert!(dir.join("tournament-autosave.json").exists());
        assert!(!dir.join("autosave.json").exists());

        let loaded = read_tournament_autosave(&dir).unwrap().unwrap();
        assert_eq!(loaded, t);

        delete_tournament_autosave(&dir).unwrap();
        assert!(read_tournament_autosave(&dir).unwrap().is_none());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn achievements_profile_roundtrip_atomically() {
        let dir = std::env::temp_dir().join(format!("fussball_saison_ach_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("profile").join("achievements.json");

        let empty = read_achievements_profile(&path).unwrap();
        assert_eq!(empty.schema_version, 1);
        assert!(empty.unlocked.is_empty());

        let mut profile = AchievementProfile::default();
        profile.stats.matches_simulated = 12;
        profile.stats.transfers_completed = 3;
        profile.stats.max_goals_in_match = 7;
        profile.stats.max_transfer_fee_eur = 45_000_000;
        profile.stats.custom_flags.insert("secret_badge".into());
        profile.unlocked.insert(
            "ach_01".into(),
            sim_core::achievements::UnlockedAchievement {
                id: "ach_01".into(),
                unlocked_at_iso: "2026-12-18T11:00:00Z".into(),
                context_note: Some("Spieltag 1".into()),
            },
        );

        write_achievements_profile(&path, &profile).unwrap();
        assert!(path.exists());
        assert!(!dir.join("profile").join("achievements.json.tmp").exists());

        let loaded = read_achievements_profile(&path).unwrap();
        assert_eq!(loaded, profile);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_root_override_uses_env_dir_when_set_and_falls_back_otherwise() {
        let base =
            std::env::temp_dir().join(format!("fussball_saison_root_{}", std::process::id()));
        let default_dir = base.join("default");
        let override_dir = base.join("isolated");
        let _ = fs::remove_dir_all(&base);

        let resolved_override = resolve_data_root_with_override(
            Some(override_dir.to_str().unwrap()),
            default_dir.clone(),
        )
        .unwrap();
        assert_eq!(resolved_override, override_dir);
        assert!(override_dir.is_dir());
        assert!(!default_dir.exists());

        let resolved_blank =
            resolve_data_root_with_override(Some("   "), default_dir.clone()).unwrap();
        assert_eq!(resolved_blank, default_dir);
        assert!(default_dir.is_dir());

        let resolved_none = resolve_data_root_with_override(None, default_dir.clone()).unwrap();
        assert_eq!(resolved_none, default_dir);

        let _ = fs::remove_dir_all(&base);
    }
}
