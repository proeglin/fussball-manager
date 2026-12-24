//! Benutzerverwaltung, Passwort-Hashing (PBKDF2-HMAC-SHA256) und Legacy-Datenmigration.
//! Speichert die Benutzer-Registry unter `<app_data_dir>/users.json` und isolierte Benutzerdaten
//! unter `<app_data_dir>/users/<slug>/`. Klartext-Passwörter werden niemals gespeichert.
use crate::storage::{atomic_write, normalize_timestamp};
use serde::{Deserialize, Serialize};
use sim_core::password::{hash_password_with_salt, verify_password, DEFAULT_PBKDF2_ITERATIONS};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const REGISTRY_SCHEMA_VERSION: u32 = 1;
const SALT_BYTES: usize = 16;
const DEFAULT_ADMIN_USERNAME: &str = "admin";
const DEFAULT_ADMIN_PASSWORD: &str = "123";

fn default_schema_version() -> u32 {
    REGISTRY_SCHEMA_VERSION
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthUser {
    pub slug: String,
    pub username: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthStatus {
    pub authenticated: bool,
    pub user: Option<AuthUser>,
    pub has_users: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserRecord {
    #[serde(default)]
    pub slug: String,
    pub username: String,
    pub password_hash: String,
    #[serde(default)]
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserRegistry {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub users: Vec<UserRecord>,
}

impl Default for UserRegistry {
    fn default() -> Self {
        Self {
            schema_version: REGISTRY_SCHEMA_VERSION,
            users: Vec::new(),
        }
    }
}

/// Validiert und normalisiert einen Benutzernamen (Trimmen, 2–32 Zeichen, nur ASCII `[a-zA-Z0-9_-]`).
/// Gibt `(display_name, lowercase_slug)` zurück.
pub fn validate_and_normalize_username(raw: &str) -> Result<(String, String), String> {
    let trimmed = raw.trim();
    if trimmed.len() < 2 {
        return Err("Der Benutzername muss mindestens 2 Zeichen lang sein.".into());
    }
    if trimmed.len() > 32 {
        return Err("Der Benutzername darf höchstens 32 Zeichen lang sein.".into());
    }
    if !trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(
            "Der Benutzername darf nur Buchstaben (A–Z), Ziffern (0–9), Unterstrich (_) und Bindestrich (-) enthalten."
                .into(),
        );
    }
    let slug = trimmed.to_ascii_lowercase();
    Ok((trimmed.to_string(), slug))
}

/// Prüft einen gespeicherten Slug streng gegen Path-Traversal.
pub fn validate_user_slug(slug: &str) -> Result<&str, String> {
    if slug.len() < 2 || slug.len() > 32 {
        return Err("Ungültiger Benutzer-Schlüssel.".into());
    }
    if !slug
        .bytes()
        .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
    {
        return Err("Ungültige Zeichen im Benutzer-Schlüssel.".into());
    }
    Ok(slug)
}

fn validate_password(password: &str) -> Result<(), String> {
    if password.is_empty() {
        return Err("Bitte ein Passwort eingeben.".into());
    }
    if password.len() > 256 {
        return Err("Das Passwort darf höchstens 256 Zeichen lang sein.".into());
    }
    Ok(())
}

/// Hasht ein Passwort mit zufälligem 16-Byte-Salt und PBKDF2-HMAC-SHA256.
pub fn hash_password(password: &str) -> Result<String, String> {
    validate_password(password)?;
    let mut salt = [0u8; SALT_BYTES];
    getrandom::getrandom(&mut salt)
        .map_err(|e| format!("Zufalls-Salt konnte nicht erzeugt werden: {e}"))?;
    hash_password_with_salt(password, &salt, DEFAULT_PBKDF2_ITERATIONS)
}

pub fn registry_path(root: &Path) -> PathBuf {
    root.join("users.json")
}

pub fn registry_backup_path(root: &Path) -> PathBuf {
    root.join("users.json.bak")
}

fn backup_path_for(path: &Path) -> PathBuf {
    path.with_file_name("users.json.bak")
}

pub fn user_root_dir(root: &Path, slug: &str) -> Result<PathBuf, String> {
    let clean = validate_user_slug(slug)?;
    Ok(root.join("users").join(clean))
}

pub fn ensure_user_dirs(root: &Path, slug: &str) -> Result<PathBuf, String> {
    let user_dir = user_root_dir(root, slug)?;
    fs::create_dir_all(user_dir.join("saves").join("slots"))
        .map_err(|e| format!("Benutzer-Speicherverzeichnis konnte nicht erstellt werden: {e}"))?;
    fs::create_dir_all(user_dir.join("custom-db"))
        .map_err(|e| format!("Benutzer-Datenbankverzeichnis konnte nicht erstellt werden: {e}"))?;
    fs::create_dir_all(user_dir.join("profile"))
        .map_err(|e| format!("Benutzer-Profilverzeichnis konnte nicht erstellt werden: {e}"))?;
    Ok(user_dir)
}

fn parse_and_normalize_registry(raw: &str) -> Result<UserRegistry, String> {
    let mut reg: UserRegistry =
        serde_json::from_str(raw).map_err(|e| format!("Benutzer-Registry ist beschädigt: {e}"))?;
    if reg.schema_version == 0 {
        reg.schema_version = REGISTRY_SCHEMA_VERSION;
    }
    if reg.users.is_empty() {
        return Err("Benutzer-Registry enthält keine Benutzerkonten.".into());
    }
    let mut seen_slugs = std::collections::HashSet::new();
    let mut normalized_users = Vec::with_capacity(reg.users.len());
    for mut record in reg.users {
        record.username = record.username.trim().to_string();
        if record.username.is_empty() {
            return Err("Benutzer-Registry enthält einen Eintrag ohne Benutzernamen.".into());
        }
        if record.password_hash.trim().is_empty() {
            return Err(format!(
                "Benutzer-Registry enthält keinen Passwort-Hash für „{}“.",
                record.username
            ));
        }
        let slug = if record.slug.trim().is_empty() {
            record.username.to_ascii_lowercase()
        } else {
            record.slug.trim().to_ascii_lowercase()
        };
        validate_user_slug(&slug)?;
        record.slug = slug.clone();
        if seen_slugs.insert(slug) {
            normalized_users.push(record);
        }
    }
    reg.users = normalized_users;
    Ok(reg)
}

fn read_registry(path: &Path) -> Result<UserRegistry, String> {
    let raw = fs::read_to_string(path)
        .map_err(|e| format!("Benutzer-Registry konnte nicht gelesen werden: {e}"))?;
    parse_and_normalize_registry(&raw)
}

fn write_backup_only(bak_path: &Path, registry: &UserRegistry) -> Result<(), String> {
    let json = serde_json::to_string_pretty(registry)
        .map_err(|e| format!("Benutzer-Registry-Backup konnte nicht serialisiert werden: {e}"))?;
    atomic_write(bak_path, &json)
}

fn write_registry(path: &Path, registry: &UserRegistry) -> Result<(), String> {
    let json = serde_json::to_string_pretty(registry)
        .map_err(|e| format!("Benutzer-Registry konnte nicht serialisiert werden: {e}"))?;
    atomic_write(path, &json)?;
    let bak = backup_path_for(path);
    let _ = atomic_write(&bak, &json);
    Ok(())
}

fn quarantine_corrupt_registry(path: &Path) -> Option<PathBuf> {
    if !path.exists() {
        return None;
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let base = format!("users.json.corrupt-{ts}");
    let mut candidate = path.with_file_name(&base);
    let mut suffix = 2u32;
    while candidate.exists() {
        candidate = path.with_file_name(format!("{base}-{suffix}"));
        suffix += 1;
    }
    fs::copy(path, &candidate).ok().map(|_| candidate)
}

fn move_file_if_missing(src: &Path, dst: &Path) -> Result<(), String> {
    if !src.exists() || dst.exists() {
        return Ok(());
    }
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Zielverzeichnis für Migration fehlgeschlagen: {e}"))?;
    }
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    fs::copy(src, dst).map_err(|e| format!("Datei-Migration fehlgeschlagen: {e}"))?;
    let _ = fs::remove_file(src);
    Ok(())
}

/// Übernimmt eventuell vorhandene un-gescopte Legacy-Daten (Saves, Custom-DB, Achievements)
/// verlustfrei in den Bereich von `admin`. Globale DLCs unter `<root>/dlc` bleiben unberührt.
fn migrate_legacy_data_to_admin(root: &Path, admin_dir: &Path) -> Result<(), String> {
    // 1. Legacy-Spielstände (<root>/saves/*)
    let legacy_saves = root.join("saves");
    if legacy_saves.is_dir() {
        move_file_if_missing(
            &legacy_saves.join("autosave.json"),
            &admin_dir.join("saves").join("autosave.json"),
        )?;
        move_file_if_missing(
            &legacy_saves.join("tournament-autosave.json"),
            &admin_dir.join("saves").join("tournament-autosave.json"),
        )?;
        let legacy_slots = legacy_saves.join("slots");
        if legacy_slots.is_dir() {
            if let Ok(entries) = fs::read_dir(&legacy_slots) {
                for entry in entries.flatten() {
                    let src = entry.path();
                    if src.is_file() {
                        if let Some(name) = src.file_name() {
                            move_file_if_missing(
                                &src,
                                &admin_dir.join("saves").join("slots").join(name),
                            )?;
                        }
                    }
                }
            }
        }
    }

    // 2. Legacy-Custom-Datenbank (<root>/custom-db/squad-overrides.json)
    move_file_if_missing(
        &root.join("custom-db").join("squad-overrides.json"),
        &admin_dir.join("custom-db").join("squad-overrides.json"),
    )?;

    // 3. Legacy-Achievement-Profil (<root>/profile/achievements.json)
    move_file_if_missing(
        &root.join("profile").join("achievements.json"),
        &admin_dir.join("profile").join("achievements.json"),
    )?;

    Ok(())
}

/// Stellt sicher, dass `users.json` existiert. Beim allerersten Start wird automatisch
/// der Standardbenutzer `admin` (Passwort `123`) angelegt und Legacy-Daten werden migriert.
/// Eine bestehende (auch beschädigte) `users.json` wird NIEMALS still auf `admin`/`123` zurückgesetzt:
/// stattdessen wird eine Sicherung (`users.json.corrupt-*`) angelegt und nach Möglichkeit aus
/// `users.json.bak` wiederhergestellt.
pub fn ensure_initialized(root: &Path) -> Result<UserRegistry, String> {
    fs::create_dir_all(root)
        .map_err(|e| format!("App-Datenverzeichnis konnte nicht erstellt werden: {e}"))?;
    let path = registry_path(root);
    let bak = registry_backup_path(root);

    if path.exists() {
        match read_registry(&path) {
            Ok(reg) => {
                if !bak.exists() {
                    let _ = write_backup_only(&bak, &reg);
                }
                return Ok(reg);
            }
            Err(read_err) => {
                let backup_note = quarantine_corrupt_registry(&path)
                    .map(|p| format!(" Sicherungskopie: {}", p.display()))
                    .unwrap_or_default();
                if bak.exists() {
                    if let Ok(recovered) = read_registry(&bak) {
                        write_registry(&path, &recovered)?;
                        return Ok(recovered);
                    }
                }
                return Err(format!(
                    "Bestehende Benutzer-Registry ({}) konnte nicht gelesen werden ({read_err}).{backup_note} Die Datei wurde zum Schutz deiner Konten nicht auf Standardwerte zurückgesetzt.",
                    path.display()
                ));
            }
        }
    }

    if bak.exists() {
        if let Ok(recovered) = read_registry(&bak) {
            write_registry(&path, &recovered)?;
            return Ok(recovered);
        }
    }

    let admin_dir = ensure_user_dirs(root, DEFAULT_ADMIN_USERNAME)?;
    migrate_legacy_data_to_admin(root, &admin_dir)?;

    let admin = UserRecord {
        slug: DEFAULT_ADMIN_USERNAME.to_string(),
        username: DEFAULT_ADMIN_USERNAME.to_string(),
        password_hash: hash_password(DEFAULT_ADMIN_PASSWORD)?,
        created_at: normalize_timestamp(None),
        updated_at: None,
    };
    let registry = UserRegistry {
        schema_version: REGISTRY_SCHEMA_VERSION,
        users: vec![admin],
    };
    write_registry(&path, &registry)?;
    Ok(registry)
}

pub fn login_user(root: &Path, username: &str, password: &str) -> Result<AuthUser, String> {
    let registry = ensure_initialized(root)?;
    let trimmed = username.trim();
    if trimmed.is_empty() || password.is_empty() {
        return Err("Bitte Benutzername und Passwort eingeben.".into());
    }
    let lookup_slug = trimmed.to_ascii_lowercase();
    let Some(record) = registry.users.iter().find(|u| u.slug == lookup_slug) else {
        return Err("Benutzername oder Passwort ist falsch.".into());
    };
    if !verify_password(password, &record.password_hash) {
        return Err("Benutzername oder Passwort ist falsch.".into());
    }
    ensure_user_dirs(root, &record.slug)?;
    Ok(AuthUser {
        slug: record.slug.clone(),
        username: record.username.clone(),
    })
}

pub fn register_user(root: &Path, username: &str, password: &str) -> Result<AuthUser, String> {
    let mut registry = ensure_initialized(root)?;
    let (display_name, slug) = validate_and_normalize_username(username)?;
    validate_password(password)?;
    if registry.users.iter().any(|u| u.slug == slug) {
        return Err(format!(
            "Der Benutzername „{display_name}“ ist bereits vergeben."
        ));
    }

    ensure_user_dirs(root, &slug)?;
    let record = UserRecord {
        slug: slug.clone(),
        username: display_name.clone(),
        password_hash: hash_password(password)?,
        created_at: normalize_timestamp(None),
        updated_at: None,
    };
    registry.users.push(record);
    write_registry(&registry_path(root), &registry)?;

    Ok(AuthUser {
        slug,
        username: display_name,
    })
}

pub fn change_password(
    root: &Path,
    slug: &str,
    current_password: &str,
    new_password: &str,
) -> Result<(), String> {
    let clean_slug = validate_user_slug(slug)?;
    validate_password(current_password)?;
    validate_password(new_password)?;

    let mut registry = ensure_initialized(root)?;
    let Some(record) = registry.users.iter_mut().find(|u| u.slug == clean_slug) else {
        return Err("Benutzerkonto wurde nicht gefunden.".into());
    };
    if !verify_password(current_password, &record.password_hash) {
        return Err("Das aktuelle Passwort ist nicht korrekt.".into());
    }

    record.password_hash = hash_password(new_password)?;
    record.updated_at = Some(normalize_timestamp(None));
    write_registry(&registry_path(root), &registry)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_dir(prefix: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "fussball_saison_auth_{prefix}_{}_{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn username_validation_blocks_path_traversal_and_normalizes_case() {
        assert!(validate_and_normalize_username("../admin").is_err());
        assert!(validate_and_normalize_username("foo\\bar").is_err());
        assert!(validate_and_normalize_username("a").is_err());
        assert!(validate_and_normalize_username("mit leerzeichen").is_err());
        assert!(validate_and_normalize_username("a.b").is_err());

        let (display, slug) = validate_and_normalize_username("  Spieler_2-Test  ").unwrap();
        assert_eq!(display, "Spieler_2-Test");
        assert_eq!(slug, "spieler_2-test");
    }

    #[test]
    fn first_init_creates_hashed_admin_and_login_works() {
        let dir = temp_dir("init");
        let reg = ensure_initialized(&dir).unwrap();
        assert_eq!(reg.users.len(), 1);
        assert_eq!(reg.users[0].slug, "admin");
        assert!(reg.users[0].password_hash.starts_with("pbkdf2-sha256$"));

        // Klartext-Passwort darf nicht auf Platte stehen
        let raw_json = fs::read_to_string(registry_path(&dir)).unwrap();
        assert!(!raw_json.contains("\"123\""));
        assert!(!raw_json.contains("password\": \"123\""));

        // Login mit korrektem & falschem Passwort
        let user = login_user(&dir, "ADMIN", "123").unwrap();
        assert_eq!(user.slug, "admin");
        assert!(login_user(&dir, "admin", "falsch").is_err());
        assert!(login_user(&dir, "unbekannt", "123").is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn change_password_updates_hash_and_rejects_old_or_wrong_current() {
        let dir = temp_dir("pw");
        ensure_initialized(&dir).unwrap();

        // Falsches aktuelles Passwort wird abgelehnt
        assert!(change_password(&dir, "admin", "falsch", "neu456").is_err());
        assert!(login_user(&dir, "admin", "123").is_ok());

        // Erfolgreiche Passwort-Änderung
        change_password(&dir, "admin", "123", "neu456").unwrap();
        assert!(login_user(&dir, "admin", "123").is_err());
        assert!(login_user(&dir, "admin", "neu456").is_ok());

        // Neues Passwort ebenfalls nicht im Klartext auf Platte
        let raw_json = fs::read_to_string(registry_path(&dir)).unwrap();
        assert!(!raw_json.contains("neu456"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn register_rejects_duplicate_case_insensitive_and_creates_isolated_dirs() {
        let dir = temp_dir("reg");
        ensure_initialized(&dir).unwrap();

        assert!(register_user(&dir, "Admin", "secret").is_err());
        let u2 = register_user(&dir, "Spieler2", "geheim").unwrap();
        assert_eq!(u2.slug, "spieler2");
        assert_eq!(u2.username, "Spieler2");
        assert!(dir
            .join("users")
            .join("spieler2")
            .join("saves")
            .join("slots")
            .is_dir());
        assert!(dir
            .join("users")
            .join("spieler2")
            .join("custom-db")
            .is_dir());
        assert!(dir.join("users").join("spieler2").join("profile").is_dir());

        assert!(login_user(&dir, "spieler2", "geheim").is_ok());
        assert!(login_user(&dir, "SPIELER2", "falsch").is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_data_migrates_losslessly_to_admin_without_touching_dlc() {
        let dir = temp_dir("migrate");

        // Legacy-Daten vor Erststart anlegen
        fs::create_dir_all(dir.join("saves").join("slots")).unwrap();
        fs::create_dir_all(dir.join("custom-db")).unwrap();
        fs::create_dir_all(dir.join("profile")).unwrap();
        fs::create_dir_all(dir.join("dlc").join("fm27-player-faces")).unwrap();

        fs::write(dir.join("saves").join("autosave.json"), "{\"auto\":true}").unwrap();
        fs::write(
            dir.join("saves").join("tournament-autosave.json"),
            "{\"tourn\":true}",
        )
        .unwrap();
        fs::write(
            dir.join("saves").join("slots").join("slot1.json"),
            "{\"slot\":1}",
        )
        .unwrap();
        fs::write(
            dir.join("custom-db").join("squad-overrides.json"),
            "{\"db\":true}",
        )
        .unwrap();
        fs::write(
            dir.join("profile").join("achievements.json"),
            "{\"ach\":true}",
        )
        .unwrap();
        fs::write(
            dir.join("dlc")
                .join("fm27-player-faces")
                .join("manifest.json"),
            "{\"dlc\":true}",
        )
        .unwrap();

        ensure_initialized(&dir).unwrap();

        let admin = dir.join("users").join("admin");
        assert_eq!(
            fs::read_to_string(admin.join("saves").join("autosave.json")).unwrap(),
            "{\"auto\":true}"
        );
        assert_eq!(
            fs::read_to_string(admin.join("saves").join("tournament-autosave.json")).unwrap(),
            "{\"tourn\":true}"
        );
        assert_eq!(
            fs::read_to_string(admin.join("saves").join("slots").join("slot1.json")).unwrap(),
            "{\"slot\":1}"
        );
        assert_eq!(
            fs::read_to_string(admin.join("custom-db").join("squad-overrides.json")).unwrap(),
            "{\"db\":true}"
        );
        assert_eq!(
            fs::read_to_string(admin.join("profile").join("achievements.json")).unwrap(),
            "{\"ach\":true}"
        );
        // Globale DLCs bleiben unverändert an ihrem globalen Ort
        assert!(dir
            .join("dlc")
            .join("fm27-player-faces")
            .join("manifest.json")
            .exists());
        assert!(!admin.join("dlc").exists());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn legacy_registry_without_optional_fields_and_with_unknown_fields_preserves_passwords() {
        let dir = temp_dir("legacy_schema");
        let admin_hash = hash_password("meinGeheim99").unwrap();
        let u2_hash = hash_password("passwort2").unwrap();

        // Simuliert eine ältere/fremde users.json ohne schema_version, ohne created_at/updated_at
        // und mit einem unbekannten Zusatzfeld ("avatar"), das nicht zum Parse-Fehler führen darf.
        let legacy_json = serde_json::json!({
            "users": [
                {
                    "username": "admin",
                    "password_hash": admin_hash,
                    "avatar": "data:image/png;base64,AAAA"
                },
                {
                    "slug": "spieler2",
                    "username": "Spieler2",
                    "password_hash": u2_hash
                }
            ]
        });
        fs::write(
            registry_path(&dir),
            serde_json::to_string_pretty(&legacy_json).unwrap(),
        )
        .unwrap();

        let reg = ensure_initialized(&dir).unwrap();
        assert_eq!(reg.schema_version, REGISTRY_SCHEMA_VERSION);
        assert_eq!(reg.users.len(), 2);
        assert!(registry_backup_path(&dir).exists());

        // Admin-Passwort wurde NICHT auf 123 zurückgesetzt
        assert!(login_user(&dir, "admin", "123").is_err());
        assert!(login_user(&dir, "admin", "meinGeheim99").is_ok());
        assert!(login_user(&dir, "spieler2", "passwort2").is_ok());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_registry_recovers_from_backup_without_resetting_to_default_123() {
        let dir = temp_dir("corrupt_recover");
        ensure_initialized(&dir).unwrap();
        change_password(&dir, "admin", "123", "meinGeheim99").unwrap();
        register_user(&dir, "spieler2", "geheim2").unwrap();

        // Beschädige die primäre users.json nach gültigen Schreibvorgängen
        fs::write(registry_path(&dir), "{broken-json").unwrap();

        let recovered = ensure_initialized(&dir).unwrap();
        assert_eq!(recovered.users.len(), 2);
        assert!(login_user(&dir, "admin", "123").is_err());
        assert!(login_user(&dir, "admin", "meinGeheim99").is_ok());
        assert!(login_user(&dir, "spieler2", "geheim2").is_ok());

        // Quarantäne-Kopie der beschädigten Datei wurde angelegt
        let has_corrupt_copy = fs::read_dir(&dir).unwrap().flatten().any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("users.json.corrupt-")
        });
        assert!(has_corrupt_copy);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_registry_without_backup_never_silently_overwrites_with_default_admin() {
        let dir = temp_dir("corrupt_no_bak");
        let corrupt_payload = "{corrupt-without-backup";
        fs::write(registry_path(&dir), corrupt_payload).unwrap();

        let err = ensure_initialized(&dir).unwrap_err();
        assert!(err.contains("nicht auf Standardwerte zurückgesetzt"));

        // Ursprüngliche Datei wurde NICHT still durch admin/123 ersetzt
        assert_eq!(
            fs::read_to_string(registry_path(&dir)).unwrap(),
            corrupt_payload
        );
        let has_corrupt_copy = fs::read_dir(&dir).unwrap().flatten().any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("users.json.corrupt-")
        });
        assert!(has_corrupt_copy);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_primary_registry_recovers_from_backup() {
        let dir = temp_dir("missing_primary");
        ensure_initialized(&dir).unwrap();
        change_password(&dir, "admin", "123", "meinGeheim99").unwrap();
        fs::remove_file(registry_path(&dir)).unwrap();
        assert!(registry_backup_path(&dir).exists());

        ensure_initialized(&dir).unwrap();
        assert!(registry_path(&dir).exists());
        assert!(login_user(&dir, "admin", "123").is_err());
        assert!(login_user(&dir, "admin", "meinGeheim99").is_ok());

        let _ = fs::remove_dir_all(&dir);
    }
}
