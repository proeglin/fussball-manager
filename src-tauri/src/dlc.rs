//! Optionales DLC-System (Grafik- & Stadion-Audio-Pakete) für die Tauri-Desktop-App.
//!
//! Ablageort: `<app_data_dir>/dlc/<pack_id>/` (z. B. `player-faces/players/<fm_uid>.png`,
//! `club-anthems/anthems/<fm_uid>/hymne.m4a`, `club-chants/chants/<fm_uid>/01.m4a` plus
//! `manifest.json`). Optional über `FUSSBALL_SAISON_DLC_DIR` für isolierte Tests überschreibbar.
//!
//! Auslieferung an die WebView erfolgt über das Custom-URI-Scheme `dlc://` (Windows WebView2:
//! `http://dlc.localhost/<pack_id>/<rel_path>`, macOS/Linux: `dlc://localhost/<pack_id>/<rel_path>`)
//! mit striktem Path-Traversal-Schutz (`..` verboten, nur `[a-z0-9_-]` + `.png`/`.m4a`/`.mp3`)
//! sowie HTTP-`Range`-Unterstützung (`206 Partial Content`) für Audio-Streaming & Web Audio.

use flate2::read::DeflateDecoder;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};

use crate::storage;

pub const PACK_PLAYER_FACES: &str = "player-faces";
pub const PACK_CLUB_KITS: &str = "club-kits";
pub const PACK_CLUB_ANTHEMS: &str = "club-anthems";
pub const PACK_CLUB_CHANTS: &str = "club-chants";

const KNOWN_PACKS: &[(&str, &str)] = &[
    (PACK_PLAYER_FACES, "FM27 HD-Spielerbilder"),
    (PACK_CLUB_KITS, "FM27 HD-Trikots"),
    (PACK_CLUB_ANTHEMS, "Stadion-Hymnen & SFX"),
    (PACK_CLUB_CHANTS, "Stadion-Fangesänge"),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DlcManifest {
    pub pack_id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub release_tag: Option<String>,
    pub file_count: usize,
    pub total_bytes: u64,
    #[serde(default)]
    pub installed_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DlcPackStatus {
    pub pack_id: String,
    pub name: String,
    pub installed: bool,
    pub version: Option<String>,
    #[serde(default)]
    pub release_tag: Option<String>,
    pub file_count: usize,
    pub total_bytes: u64,
    pub installed_at: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct DlcDownloadProgressEvent {
    pub pack_id: String,
    pub phase: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub percent: Option<u8>,
}

/// Liefert das Basisverzeichnis für DLC-Pakete (`<app_data_dir>/dlc`).
/// Optional über `FUSSBALL_SAISON_DLC_DIR` für isolierte Tests überschreibbar.
pub fn dlc_root_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    if let Ok(override_dir) = std::env::var("FUSSBALL_SAISON_DLC_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            fs::create_dir_all(&p)
                .map_err(|e| format!("DLC-Verzeichnis konnte nicht erstellt werden: {e}"))?;
            return Ok(p);
        }
    }
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("App-Data-Verzeichnis nicht verfügbar: {e}"))?
        .join("dlc");
    fs::create_dir_all(&dir)
        .map_err(|e| format!("DLC-Verzeichnis konnte nicht erstellt werden: {e}"))?;
    Ok(dir)
}

fn is_valid_ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Validiert eine Pack-ID (`[a-z0-9_-]`, kein Traversal).
pub fn validate_pack_id(pack_id: &str) -> Result<(), String> {
    if !is_valid_ident(pack_id) {
        return Err(format!("Ungültige DLC-Pack-ID: '{pack_id}'"));
    }
    Ok(())
}

const ALLOWED_ASSET_EXTS: &[&str] = &[".png", ".m4a", ".mp3"];

fn strip_allowed_asset_ext(filename: &str) -> Option<&str> {
    for ext in ALLOWED_ASSET_EXTS {
        if let Some(stem) = filename.strip_suffix(ext) {
            return Some(stem);
        }
    }
    None
}

/// Liefert den MIME-Typ für ein validiertes DLC-Asset.
pub fn content_type_for_asset_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("m4a") => "audio/mp4",
        Some("mp3") => "audio/mpeg",
        _ => "application/octet-stream",
    }
}

/// Validiert einen relativen Asset-Pfad innerhalb eines DLC-Pakets (z. B. `players/29179241.png`,
/// `anthems/915/hymne.m4a`, `default/whistle_match_start.m4a`).
/// Verhindert Path-Traversal (`..`, absolute Pfade, Backslashes, unerlaubte Zeichen/Endungen).
pub fn validate_relative_asset_path(rel_path: &str) -> Result<PathBuf, String> {
    if rel_path.is_empty() || rel_path.starts_with('/') || rel_path.contains('\\') {
        return Err(format!("Ungültiger DLC-Asset-Pfad: '{rel_path}'"));
    }
    let segments: Vec<&str> = rel_path.split('/').collect();
    if segments.is_empty() || segments.len() > 4 {
        return Err(format!("Ungültige Pfadtiefe im DLC-Asset: '{rel_path}'"));
    }
    let mut out = PathBuf::new();
    for (idx, seg) in segments.iter().enumerate() {
        if seg.is_empty() || *seg == "." || *seg == ".." {
            return Err(format!("Path-Traversal im DLC-Asset erkannt: '{rel_path}'"));
        }
        let is_last = idx + 1 == segments.len();
        if is_last {
            let Some(stem) = strip_allowed_asset_ext(seg) else {
                return Err(format!(
                    "Nur .png-, .m4a- und .mp3-Dateien erlaubt im DLC-Asset: '{rel_path}'"
                ));
            };
            if !is_valid_ident(stem) {
                return Err(format!("Ungültiger Dateiname im DLC-Asset: '{rel_path}'"));
            }
        } else if !is_valid_ident(seg) {
            return Err(format!(
                "Ungültiger Verzeichnisname im DLC-Asset: '{rel_path}'"
            ));
        }
        out.push(seg);
    }
    Ok(out)
}

/// Löst einen sicheren Dateisystempfad für `dlc://localhost/<pack_id>/<rel_path>` auf.
pub fn resolve_dlc_asset_path(dlc_root: &Path, uri_path: &str) -> Result<PathBuf, String> {
    let trimmed = uri_path.trim_start_matches('/');
    let Some((pack_id, rel_path)) = trimmed.split_once('/') else {
        return Err(format!("Ungültige DLC-URI: '{uri_path}'"));
    };
    validate_pack_id(pack_id)?;
    let safe_rel = validate_relative_asset_path(rel_path)?;
    Ok(dlc_root.join(pack_id).join(safe_rel))
}

fn default_pack_name(pack_id: &str) -> String {
    KNOWN_PACKS
        .iter()
        .find(|(id, _)| *id == pack_id)
        .map(|(_, name)| (*name).to_string())
        .unwrap_or_else(|| pack_id.to_string())
}

pub fn read_pack_status(dlc_root: &Path, pack_id: &str) -> DlcPackStatus {
    let pack_dir = dlc_root.join(pack_id);
    let manifest_path = pack_dir.join("manifest.json");
    if let Ok(raw) = fs::read_to_string(&manifest_path) {
        if let Ok(manifest) = serde_json::from_str::<DlcManifest>(&raw) {
            if manifest.pack_id == pack_id {
                return DlcPackStatus {
                    pack_id: pack_id.to_string(),
                    name: if manifest.name.is_empty() {
                        default_pack_name(pack_id)
                    } else {
                        manifest.name
                    },
                    installed: true,
                    version: Some(manifest.version),
                    release_tag: manifest.release_tag,
                    file_count: manifest.file_count,
                    total_bytes: manifest.total_bytes,
                    installed_at: manifest.installed_at,
                };
            }
        }
    }
    DlcPackStatus {
        pack_id: pack_id.to_string(),
        name: default_pack_name(pack_id),
        installed: false,
        version: None,
        release_tag: None,
        file_count: 0,
        total_bytes: 0,
        installed_at: None,
    }
}

pub fn list_dlc_status(dlc_root: &Path) -> Vec<DlcPackStatus> {
    KNOWN_PACKS
        .iter()
        .map(|(pack_id, _)| read_pack_status(dlc_root, pack_id))
        .collect()
}

pub fn remove_dlc_pack(dlc_root: &Path, pack_id: &str) -> Result<Vec<DlcPackStatus>, String> {
    validate_pack_id(pack_id)?;
    let pack_dir = dlc_root.join(pack_id);
    if pack_dir.exists() {
        fs::remove_dir_all(&pack_dir)
            .map_err(|e| format!("DLC-Paket '{pack_id}' konnte nicht entfernt werden: {e}"))?;
    }
    Ok(list_dlc_status(dlc_root))
}

// ---------------------------------------------------------------------------
// Minimaler, sicherer Pure-Rust ZIP-Reader (ZIP_STORED = 0 & DEFLATE = 8)
// ---------------------------------------------------------------------------

struct ZipCentralEntry {
    name: String,
    compression_method: u16,
    compressed_size: u64,
    uncompressed_size: u64,
    local_header_offset: u64,
}

fn read_u16_le(buf: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([buf[off], buf[off + 1]])
}

fn read_u32_le(buf: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn read_zip_central_directory(file: &mut File) -> Result<Vec<ZipCentralEntry>, String> {
    let file_len = file
        .seek(SeekFrom::End(0))
        .map_err(|e| format!("ZIP-Größe nicht lesbar: {e}"))?;
    if file_len < 22 {
        return Err("Ungültiges ZIP-Archiv (Datei zu klein)".to_string());
    }

    let search_len = file_len.min(65557) as usize;
    let search_start = file_len - search_len as u64;
    file.seek(SeekFrom::Start(search_start))
        .map_err(|e| format!("ZIP-Seek fehlgeschlagen: {e}"))?;
    let mut tail = vec![0u8; search_len];
    file.read_exact(&mut tail)
        .map_err(|e| format!("ZIP-Ende nicht lesbar: {e}"))?;

    // EOCD-Signatur: 0x06054b50 rückwärts suchen
    let mut eocd_pos: Option<usize> = None;
    for i in (0..=tail.len().saturating_sub(22)).rev() {
        if tail[i..i + 4] == [0x50, 0x4b, 0x05, 0x06] {
            let comment_len = read_u16_le(&tail, i + 20) as usize;
            if i + 22 + comment_len == tail.len() {
                eocd_pos = Some(i);
                break;
            }
        }
    }
    let eocd_idx =
        eocd_pos.ok_or_else(|| "ZIP End-of-Central-Directory nicht gefunden".to_string())?;
    let total_entries = read_u16_le(&tail, eocd_idx + 10) as usize;
    let cd_size = read_u32_le(&tail, eocd_idx + 12) as u64;
    let cd_offset = read_u32_le(&tail, eocd_idx + 16) as u64;

    if cd_offset + cd_size > file_len {
        return Err("ZIP Central Directory außerhalb der Dateigrenzen".to_string());
    }

    file.seek(SeekFrom::Start(cd_offset))
        .map_err(|e| format!("ZIP Central Directory Seek fehlgeschlagen: {e}"))?;
    let mut cd_buf = vec![0u8; cd_size as usize];
    file.read_exact(&mut cd_buf)
        .map_err(|e| format!("ZIP Central Directory nicht lesbar: {e}"))?;

    let mut entries = Vec::with_capacity(total_entries);
    let mut pos = 0usize;
    while pos + 46 <= cd_buf.len() {
        if cd_buf[pos..pos + 4] != [0x50, 0x4b, 0x01, 0x02] {
            break;
        }
        let compression_method = read_u16_le(&cd_buf, pos + 10);
        let compressed_size = read_u32_le(&cd_buf, pos + 20) as u64;
        let uncompressed_size = read_u32_le(&cd_buf, pos + 24) as u64;
        let name_len = read_u16_le(&cd_buf, pos + 28) as usize;
        let extra_len = read_u16_le(&cd_buf, pos + 30) as usize;
        let comment_len = read_u16_le(&cd_buf, pos + 32) as usize;
        let local_header_offset = read_u32_le(&cd_buf, pos + 42) as u64;

        let name_start = pos + 46;
        let name_end = name_start + name_len;
        if name_end + extra_len + comment_len > cd_buf.len() {
            return Err("Beschädigter ZIP Central Directory Eintrag".to_string());
        }
        let name = String::from_utf8(cd_buf[name_start..name_end].to_vec())
            .map_err(|_| "Ungültiger UTF-8-Dateiname im ZIP-Archiv".to_string())?;
        entries.push(ZipCentralEntry {
            name,
            compression_method,
            compressed_size,
            uncompressed_size,
            local_header_offset,
        });
        pos = name_end + extra_len + comment_len;
    }

    Ok(entries)
}

fn read_zip_entry_bytes(file: &mut File, entry: &ZipCentralEntry) -> Result<Vec<u8>, String> {
    file.seek(SeekFrom::Start(entry.local_header_offset))
        .map_err(|e| format!("ZIP Local Header Seek fehlgeschlagen: {e}"))?;
    let mut lh = [0u8; 30];
    file.read_exact(&mut lh)
        .map_err(|e| format!("ZIP Local Header nicht lesbar: {e}"))?;
    if lh[0..4] != [0x50, 0x4b, 0x03, 0x04] {
        return Err(format!("Ungültiger Local Header für '{}'", entry.name));
    }
    let name_len = read_u16_le(&lh, 26) as u64;
    let extra_len = read_u16_le(&lh, 28) as u64;
    file.seek(SeekFrom::Start(
        entry.local_header_offset + 30 + name_len + extra_len,
    ))
    .map_err(|e| format!("ZIP-Daten-Seek fehlgeschlagen: {e}"))?;

    let mut raw = vec![0u8; entry.compressed_size as usize];
    file.read_exact(&mut raw)
        .map_err(|e| format!("ZIP-Daten für '{}' nicht lesbar: {e}", entry.name))?;

    match entry.compression_method {
        0 => Ok(raw), // ZIP_STORED
        8 => {
            // DEFLATE
            let mut decoder = DeflateDecoder::new(&raw[..]);
            let mut out = Vec::with_capacity(entry.uncompressed_size as usize);
            decoder
                .read_to_end(&mut out)
                .map_err(|e| format!("DEFLATE-Fehler für '{}': {e}", entry.name))?;
            Ok(out)
        }
        other => Err(format!(
            "Nicht unterstützte ZIP-Kompression {other} für '{}'",
            entry.name
        )),
    }
}

fn swap_staging_into_pack(
    dlc_root: &Path,
    pack_id: &str,
    staging_dir: &Path,
) -> Result<(), String> {
    let target_dir = dlc_root.join(pack_id);
    let backup_dir = dlc_root.join(format!(".backup-{pack_id}"));
    if backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    let had_existing = target_dir.exists();
    if had_existing {
        fs::rename(&target_dir, &backup_dir).map_err(|e| {
            format!("Vorhandenes DLC-Verzeichnis konnte nicht gesichert werden: {e}")
        })?;
    }
    if let Err(e) = fs::rename(staging_dir, &target_dir) {
        if had_existing {
            let _ = fs::rename(&backup_dir, &target_dir);
        }
        return Err(format!(
            "DLC-Verzeichnis konnte nicht aktiviert werden: {e}"
        ));
    }
    if backup_dir.exists() {
        let _ = fs::remove_dir_all(&backup_dir);
    }
    Ok(())
}

/// Importiert ein DLC-ZIP-Archiv (`manifest.json` + `.png`-Assets) atomar nach `<dlc_root>/<pack_id>/`.
#[allow(dead_code)]
pub fn import_dlc_zip_into_root(dlc_root: &Path, zip_path: &Path) -> Result<DlcPackStatus, String> {
    import_dlc_zip_into_root_with_meta(dlc_root, zip_path, None, None)
}

/// Importiert ein DLC-ZIP-Archiv mit optionaler Pack-ID-Prüfung und Release-Tag-Speicherung.
pub fn import_dlc_zip_into_root_with_meta(
    dlc_root: &Path,
    zip_path: &Path,
    expected_pack_id: Option<&str>,
    release_tag: Option<String>,
) -> Result<DlcPackStatus, String> {
    if !zip_path.is_file() {
        return Err(format!(
            "DLC-ZIP-Datei nicht gefunden: {}",
            zip_path.display()
        ));
    }
    let mut file =
        File::open(zip_path).map_err(|e| format!("DLC-ZIP konnte nicht geöffnet werden: {e}"))?;
    let entries = read_zip_central_directory(&mut file)?;

    let manifest_entry = entries
        .iter()
        .find(|e| e.name == "manifest.json")
        .ok_or_else(|| "DLC-ZIP enthält keine manifest.json".to_string())?;
    let manifest_bytes = read_zip_entry_bytes(&mut file, manifest_entry)?;
    let mut manifest: DlcManifest = serde_json::from_slice(&manifest_bytes)
        .map_err(|e| format!("manifest.json im DLC-ZIP ist ungültig: {e}"))?;
    validate_pack_id(&manifest.pack_id)?;
    if let Some(expected) = expected_pack_id {
        validate_pack_id(expected)?;
        if manifest.pack_id != expected {
            return Err(format!(
                "DLC-ZIP gehört zu '{}', erwartet wurde '{}'",
                manifest.pack_id, expected
            ));
        }
    }
    if let Some(tag) = release_tag
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        manifest.release_tag = Some(tag);
    }

    fs::create_dir_all(dlc_root)
        .map_err(|e| format!("DLC-Basisverzeichnis nicht erstellbar: {e}"))?;
    let staging_dir = dlc_root.join(format!(
        ".staging-{}-{}",
        manifest.pack_id,
        std::process::id()
    ));
    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    fs::create_dir_all(&staging_dir)
        .map_err(|e| format!("Staging-Verzeichnis nicht erstellbar: {e}"))?;

    let mut file_count = 0usize;
    let mut total_bytes = 0u64;

    let extract_result: Result<(), String> = (|| {
        for entry in &entries {
            if entry.name == "manifest.json" || entry.name.ends_with('/') {
                continue;
            }
            let safe_rel = validate_relative_asset_path(&entry.name)?;
            let data = read_zip_entry_bytes(&mut file, entry)?;
            let dest = staging_dir.join(&safe_rel);
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Unterverzeichnis nicht erstellbar: {e}"))?;
            }
            fs::write(&dest, &data).map_err(|e| {
                format!(
                    "Asset '{}' konnte nicht geschrieben werden: {e}",
                    entry.name
                )
            })?;
            file_count += 1;
            total_bytes += data.len() as u64;
        }
        if file_count == 0 {
            return Err("DLC-ZIP enthält keine gültigen DLC-Assets".to_string());
        }
        manifest.file_count = file_count;
        manifest.total_bytes = total_bytes;
        manifest.installed_at = Some(storage::normalize_timestamp(None));
        let manifest_json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("manifest.json konnte nicht serialisiert werden: {e}"))?;
        fs::write(staging_dir.join("manifest.json"), manifest_json)
            .map_err(|e| format!("manifest.json konnte nicht gespeichert werden: {e}"))?;
        Ok(())
    })();

    if let Err(err) = extract_result {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(err);
    }

    swap_staging_into_pack(dlc_root, &manifest.pack_id, &staging_dir)?;
    Ok(read_pack_status(dlc_root, &manifest.pack_id))
}

fn collect_audio_dir_files(
    base: &Path,
    current: &Path,
    out: &mut Vec<(String, PathBuf)>,
) -> Result<(), String> {
    let entries = fs::read_dir(current)
        .map_err(|e| format!("Ordner {} nicht lesbar: {e}", current.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Ordnereintrag nicht lesbar: {e}"))?;
        let path = entry.path();
        if path.is_dir() {
            collect_audio_dir_files(base, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .map_err(|e| format!("Relativer Pfad nicht bestimmbar: {e}"))?;
            let rel_posix = rel.to_string_lossy().replace('\\', "/");
            if rel_posix == "manifest.json" {
                continue;
            }
            if (rel_posix.ends_with(".m4a") || rel_posix.ends_with(".mp3"))
                && validate_relative_asset_path(&rel_posix).is_ok()
            {
                out.push((rel_posix, path));
            }
        }
    }
    Ok(())
}

/// Importiert benötigte Assets direkt aus einem lokalen Quellordner (z. B. `K:\Football_Data\Player`,
/// `K:\Football_Data\Kits` oder einem entpackten Grafik-/Audio-DLC-Ordner) 1:1 verlustfrei nach
/// `<dlc_root>/<pack_id>/...`.
pub fn import_dlc_local_dir_into_root(
    dlc_root: &Path,
    pack_id: &str,
    source_dir: &Path,
    expected_ids: &[String],
) -> Result<DlcPackStatus, String> {
    validate_pack_id(pack_id)?;
    if !source_dir.is_dir() {
        return Err(format!(
            "Quellordner existiert nicht: {}",
            source_dir.display()
        ));
    }

    if pack_id == PACK_CLUB_ANTHEMS || pack_id == PACK_CLUB_CHANTS {
        fs::create_dir_all(dlc_root)
            .map_err(|e| format!("DLC-Basisverzeichnis nicht erstellbar: {e}"))?;
        let staging_dir = dlc_root.join(format!(".staging-{pack_id}-{}", std::process::id()));
        if staging_dir.exists() {
            let _ = fs::remove_dir_all(&staging_dir);
        }
        fs::create_dir_all(&staging_dir)
            .map_err(|e| format!("Staging-Verzeichnis nicht erstellbar: {e}"))?;

        let mut file_count = 0usize;
        let mut total_bytes = 0u64;
        let copy_res: Result<(), String> = (|| {
            let mut found = Vec::new();
            collect_audio_dir_files(source_dir, source_dir, &mut found)?;
            for (rel_posix, src) in found {
                let safe_rel = validate_relative_asset_path(&rel_posix)?;
                let dest = staging_dir.join(&safe_rel);
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| format!("Unterverzeichnis nicht erstellbar: {e}"))?;
                }
                let copied = fs::copy(&src, &dest).map_err(|e| {
                    format!("Audio-Asset '{rel_posix}' konnte nicht kopiert werden: {e}")
                })?;
                file_count += 1;
                total_bytes += copied;
            }
            if file_count == 0 {
                return Err(format!(
                    "Keine gültigen Audio-DLC-Dateien (.m4a/.mp3) in {} gefunden",
                    source_dir.display()
                ));
            }
            let manifest = DlcManifest {
                pack_id: pack_id.to_string(),
                name: default_pack_name(pack_id),
                version: "1.0.0-local".to_string(),
                release_tag: None,
                file_count,
                total_bytes,
                installed_at: Some(storage::normalize_timestamp(None)),
            };
            let manifest_json = serde_json::to_string_pretty(&manifest)
                .map_err(|e| format!("manifest.json konnte nicht serialisiert werden: {e}"))?;
            fs::write(staging_dir.join("manifest.json"), manifest_json)
                .map_err(|e| format!("manifest.json konnte nicht gespeichert werden: {e}"))?;
            Ok(())
        })();

        if let Err(err) = copy_res {
            let _ = fs::remove_dir_all(&staging_dir);
            return Err(err);
        }
        swap_staging_into_pack(dlc_root, pack_id, &staging_dir)?;
        return Ok(read_pack_status(dlc_root, pack_id));
    }

    let is_kits = pack_id == PACK_CLUB_KITS;
    let sub_name = if is_kits { "kits" } else { "players" };

    // Falls der Ordner das passende Unterverzeichnis (`players/` bzw. `kits/`) hat, ebenfalls prüfen
    let search_dir = if source_dir.join(sub_name).is_dir() {
        source_dir.join(sub_name)
    } else {
        source_dir.to_path_buf()
    };

    let unique_ids: HashSet<&str> = expected_ids
        .iter()
        .map(|s| s.trim())
        .filter(|s| is_valid_ident(s))
        .collect();
    if unique_ids.is_empty() {
        return Err("Keine gültigen erwarteten Asset-IDs angegeben".to_string());
    }

    fs::create_dir_all(dlc_root)
        .map_err(|e| format!("DLC-Basisverzeichnis nicht erstellbar: {e}"))?;
    let staging_dir = dlc_root.join(format!(".staging-{pack_id}-{}", std::process::id()));
    if staging_dir.exists() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    let assets_dest = staging_dir.join(sub_name);
    fs::create_dir_all(&assets_dest)
        .map_err(|e| format!("Staging-Verzeichnis nicht erstellbar: {e}"))?;

    let mut file_count = 0usize;
    let mut total_bytes = 0u64;

    let copy_result: Result<(), String> = (|| {
        if is_kits {
            for fm_id in unique_ids {
                for variant in ["home", "away"] {
                    let filename = format!("{fm_id}_{variant}.png");
                    let src = search_dir.join(&filename);
                    if !src.is_file() {
                        continue;
                    }
                    let dest = assets_dest.join(&filename);
                    let copied = fs::copy(&src, &dest).map_err(|e| {
                        format!("PNG '{filename}' konnte nicht kopiert werden: {e}")
                    })?;
                    file_count += 1;
                    total_bytes += copied;
                }
            }
            if file_count == 0 {
                return Err(format!(
                    "Keine passenden Trikot-PNGs (<FM_ID>_home.png oder <FM_ID>_away.png) in {} gefunden",
                    search_dir.display()
                ));
            }
        } else {
            for uid in unique_ids {
                let face_src = search_dir.join(format!("face_{uid}.png"));
                let plain_src = search_dir.join(format!("{uid}.png"));
                let src = if face_src.is_file() {
                    face_src
                } else if plain_src.is_file() {
                    plain_src
                } else {
                    continue;
                };
                let dest = assets_dest.join(format!("{uid}.png"));
                let copied = fs::copy(&src, &dest)
                    .map_err(|e| format!("PNG '{uid}.png' konnte nicht kopiert werden: {e}"))?;
                file_count += 1;
                total_bytes += copied;
            }
            if file_count == 0 {
                return Err(format!(
                    "Keine passenden Spielerbilder (face_<UID>.png oder <UID>.png) in {} gefunden",
                    search_dir.display()
                ));
            }
        }
        let manifest = DlcManifest {
            pack_id: pack_id.to_string(),
            name: default_pack_name(pack_id),
            version: "1.0.0-local".to_string(),
            release_tag: None,
            file_count,
            total_bytes,
            installed_at: Some(storage::normalize_timestamp(None)),
        };
        let manifest_json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("manifest.json konnte nicht serialisiert werden: {e}"))?;
        fs::write(staging_dir.join("manifest.json"), manifest_json)
            .map_err(|e| format!("manifest.json konnte nicht gespeichert werden: {e}"))?;
        Ok(())
    })();

    if let Err(err) = copy_result {
        let _ = fs::remove_dir_all(&staging_dir);
        return Err(err);
    }

    swap_staging_into_pack(dlc_root, pack_id, &staging_dir)?;
    Ok(read_pack_status(dlc_root, pack_id))
}

/// Parst einen einzelnen HTTP-`Range`-Header (`bytes=start-end`, `bytes=start-`, `bytes=-suffix`).
/// Liefert `Ok(Some((start, end_inclusive)))`, `Ok(None)` wenn kein gültiges `bytes=`-Schema vorliegt,
/// oder `Err(())` wenn der Bereich außerhalb von `total_len` liegt (`416 Range Not Satisfiable`).
pub fn parse_byte_range(
    range_header: &str,
    total_len: usize,
) -> Result<Option<(usize, usize)>, ()> {
    let trimmed = range_header.trim();
    let Some(spec) = trimmed
        .strip_prefix("bytes=")
        .or_else(|| trimmed.strip_prefix("BYTES="))
    else {
        return Ok(None);
    };
    // Mehrfach-Ranges nicht unterstützt -> erste Range auswerten
    let first = spec.split(',').next().unwrap_or("").trim();
    let Some((start_str, end_str)) = first.split_once('-') else {
        return Ok(None);
    };
    if total_len == 0 {
        return Err(());
    }
    let start_str = start_str.trim();
    let end_str = end_str.trim();

    if start_str.is_empty() {
        // Suffix-Range: `bytes=-N` (letzte N Bytes)
        let suffix: usize = end_str.parse().map_err(|_| ())?;
        if suffix == 0 {
            return Err(());
        }
        let start = total_len.saturating_sub(suffix);
        return Ok(Some((start, total_len - 1)));
    }

    let start: usize = start_str.parse().map_err(|_| ())?;
    if start >= total_len {
        return Err(());
    }
    let end = if end_str.is_empty() {
        total_len - 1
    } else {
        let parsed_end: usize = end_str.parse().map_err(|_| ())?;
        if parsed_end < start {
            return Err(());
        }
        parsed_end.min(total_len - 1)
    };
    Ok(Some((start, end)))
}

/// Baut eine HTTP-Antwort für das Custom-Protokoll `dlc://` inkl. `Accept-Ranges` & `206 Partial Content`.
pub fn handle_dlc_protocol_request_with_range(
    dlc_root: &Path,
    uri_path: &str,
    range_header: Option<&str>,
) -> tauri::http::Response<Vec<u8>> {
    let resolved = match resolve_dlc_asset_path(dlc_root, uri_path) {
        Ok(p) => p,
        Err(msg) => {
            return tauri::http::Response::builder()
                .status(400)
                .header("Content-Type", "text/plain; charset=utf-8")
                .header("Access-Control-Allow-Origin", "*")
                .body(msg.into_bytes())
                .unwrap();
        }
    };
    let content_type = content_type_for_asset_path(&resolved);
    let bytes = match fs::read(&resolved) {
        Ok(b) => b,
        Err(_) => {
            return tauri::http::Response::builder()
                .status(404)
                .header("Content-Type", "text/plain; charset=utf-8")
                .header("Access-Control-Allow-Origin", "*")
                .body(b"DLC asset not found".to_vec())
                .unwrap();
        }
    };

    let total_len = bytes.len();
    if let Some(range_raw) = range_header {
        match parse_byte_range(range_raw, total_len) {
            Ok(Some((start, end))) => {
                let slice = bytes[start..=end].to_vec();
                return tauri::http::Response::builder()
                    .status(206)
                    .header("Content-Type", content_type)
                    .header("Accept-Ranges", "bytes")
                    .header("Content-Range", format!("bytes {start}-{end}/{total_len}"))
                    .header("Content-Length", slice.len().to_string())
                    .header("Access-Control-Allow-Origin", "*")
                    .header(
                        "Access-Control-Expose-Headers",
                        "Content-Range, Accept-Ranges, Content-Length",
                    )
                    .header("Cache-Control", "public, max-age=31536000, immutable")
                    .body(slice)
                    .unwrap();
            }
            Err(()) => {
                return tauri::http::Response::builder()
                    .status(416)
                    .header("Content-Type", "text/plain; charset=utf-8")
                    .header("Accept-Ranges", "bytes")
                    .header("Content-Range", format!("bytes */{total_len}"))
                    .header("Access-Control-Allow-Origin", "*")
                    .body(b"Range Not Satisfiable".to_vec())
                    .unwrap();
            }
            Ok(None) => {}
        }
    }

    tauri::http::Response::builder()
        .status(200)
        .header("Content-Type", content_type)
        .header("Accept-Ranges", "bytes")
        .header("Content-Length", total_len.to_string())
        .header("Access-Control-Allow-Origin", "*")
        .header(
            "Access-Control-Expose-Headers",
            "Content-Range, Accept-Ranges, Content-Length",
        )
        .header("Cache-Control", "public, max-age=31536000, immutable")
        .body(bytes)
        .unwrap()
}

/// Abwärtskompatibler Helfer ohne `Range`-Header.
#[allow(dead_code)]
pub fn handle_dlc_protocol_request(
    dlc_root: &Path,
    uri_path: &str,
) -> tauri::http::Response<Vec<u8>> {
    handle_dlc_protocol_request_with_range(dlc_root, uri_path, None)
}

/// Öffnet unter Windows einen nativen Dateiauswahldialog für `.zip`-DLC-Archive.
#[cfg(target_os = "windows")]
pub fn pick_zip_file_native() -> Result<Option<String>, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.OpenFileDialog
$dlg.Title = 'DLC ZIP-Archiv auswählen'
$dlg.Filter = 'DLC-ZIP-Archive (*.zip)|*.zip|Alle Dateien (*.*)|*.*'
$dlg.CheckFileExists = $true
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
    Write-Output $dlg.FileName
}
"#;
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Dateidialog konnte nicht gestartet werden: {e}"))?;
    if !out.status.success() {
        return Err("Dateidialog wurde mit Fehler beendet".to_string());
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        Ok(None)
    } else {
        Ok(Some(path))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn pick_zip_file_native() -> Result<Option<String>, String> {
    Err("Nativer Dateidialog wird auf dieser Plattform nicht unterstützt".to_string())
}

/// Öffnet unter Windows einen nativen Ordnerauswahldialog für lokale Grafikordner.
#[cfg(target_os = "windows")]
pub fn pick_folder_native() -> Result<Option<String>, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    let script = r#"
Add-Type -AssemblyName System.Windows.Forms
$dlg = New-Object System.Windows.Forms.FolderBrowserDialog
$dlg.Description = 'Lokalen Grafik- oder Audio-DLC-Ordner auswählen (z. B. K:\Football_Data\Player, Kits oder entpackter Audio-DLC)'
$dlg.ShowNewFolderButton = $false
if ($dlg.ShowDialog() -eq [System.Windows.Forms.DialogResult]::OK) {
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8
    Write-Output $dlg.SelectedPath
}
"#;
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-STA", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Ordnerdialog konnte nicht gestartet werden: {e}"))?;
    if !out.status.success() {
        return Err("Ordnerdialog wurde mit Fehler beendet".to_string());
    }
    let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if path.is_empty() {
        Ok(None)
    } else {
        Ok(Some(path))
    }
}

#[cfg(not(target_os = "windows"))]
pub fn pick_folder_native() -> Result<Option<String>, String> {
    Err("Nativer Ordnerdialog wird auf dieser Plattform nicht unterstützt".to_string())
}

/// Validiert eine HTTPS-Download-URL für GitHub-Releases.
pub fn validate_github_download_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    let allowed = trimmed.starts_with("https://github.com/proeglin/fussball-manager/")
        || trimmed.starts_with("https://objects.githubusercontent.com/")
        || trimmed.starts_with("https://release-assets.githubusercontent.com/");
    if !allowed {
        return Err(format!(
            "Nicht erlaubte Download-URL (nur GitHub-Releases dieses Repos): '{trimmed}'"
        ));
    }
    Ok(())
}

/// Validiert eine externe HTTPS-URL zum Öffnen im System-Browser.
pub fn validate_external_https_url(url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://") || trimmed.chars().any(|c| c.is_whitespace()) {
        return Err("Nur gültige https://-URLs können im Browser geöffnet werden".to_string());
    }
    Ok(())
}

/// Öffnet eine HTTPS-URL im System-Browser (ohne Shell-Injection-Risiko).
#[cfg(target_os = "windows")]
pub fn open_external_url_native(url: &str) -> Result<(), String> {
    validate_external_https_url(url)?;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x08000000;
    std::process::Command::new("rundll32")
        .args(["url.dll,FileProtocolHandler", url.trim()])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("Browser konnte nicht geöffnet werden: {e}"))?;
    Ok(())
}

#[cfg(not(target_os = "windows"))]
pub fn open_external_url_native(url: &str) -> Result<(), String> {
    validate_external_https_url(url)?;
    #[cfg(target_os = "macos")]
    let cmd = "open";
    #[cfg(not(target_os = "macos"))]
    let cmd = "xdg-open";
    std::process::Command::new(cmd)
        .arg(url.trim())
        .spawn()
        .map_err(|e| format!("Browser konnte nicht geöffnet werden: {e}"))?;
    Ok(())
}

/// Lädt ein DLC-ZIP direkt von GitHub herunter (mit Fortschritts-Events), installiert es
/// verlustfrei über die bestehende Import-Logik und löscht die temporäre Datei wieder.
pub fn download_and_install_dlc(
    app: &tauri::AppHandle,
    dlc_root: &Path,
    pack_id: &str,
    download_url: &str,
    release_tag: Option<String>,
) -> Result<DlcPackStatus, String> {
    validate_pack_id(pack_id)?;
    validate_github_download_url(download_url)?;

    fs::create_dir_all(dlc_root)
        .map_err(|e| format!("DLC-Basisverzeichnis nicht erstellbar: {e}"))?;

    let temp_zip = dlc_root.join(format!(".download-{pack_id}-{}.zip", std::process::id()));
    if temp_zip.exists() {
        let _ = fs::remove_file(&temp_zip);
    }

    let emit_progress = |phase: &str, downloaded: u64, total: Option<u64>| {
        let percent = total
            .filter(|t| *t > 0)
            .map(|t| ((downloaded.saturating_mul(100)) / t).min(100) as u8);
        let _ = app.emit(
            "dlc-download-progress",
            DlcDownloadProgressEvent {
                pack_id: pack_id.to_string(),
                phase: phase.to_string(),
                downloaded_bytes: downloaded,
                total_bytes: total,
                percent,
            },
        );
    };

    emit_progress("downloading", 0, None);

    let agent = ureq::AgentBuilder::new()
        .redirects(10)
        .timeout_connect(Duration::from_secs(30))
        .timeout_read(Duration::from_secs(120))
        .build();

    let download_res: Result<u64, String> = (|| {
        let response = agent
            .get(download_url.trim())
            .set(
                "User-Agent",
                concat!("fussball-saison/", env!("CARGO_PKG_VERSION")),
            )
            .call()
            .map_err(|e| format!("DLC-Download fehlgeschlagen: {e}"))?;

        let total_bytes = response
            .header("Content-Length")
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|v| *v > 0);

        emit_progress("downloading", 0, total_bytes);

        let mut reader = response.into_reader();
        let mut out_file = File::create(&temp_zip)
            .map_err(|e| format!("Temporäre DLC-Datei konnte nicht angelegt werden: {e}"))?;
        let mut buf = [0u8; 65536];
        let mut downloaded: u64 = 0;
        let mut last_emit = Instant::now();

        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("Fehler beim Lesen des DLC-Downloads: {e}"))?;
            if n == 0 {
                break;
            }
            out_file
                .write_all(&buf[..n])
                .map_err(|e| format!("Fehler beim Schreiben der temporären DLC-Datei: {e}"))?;
            downloaded += n as u64;
            if last_emit.elapsed() >= Duration::from_millis(150) {
                emit_progress("downloading", downloaded, total_bytes);
                last_emit = Instant::now();
            }
        }
        out_file
            .flush()
            .map_err(|e| format!("Temporäre DLC-Datei konnte nicht geflusht werden: {e}"))?;
        emit_progress("downloading", downloaded, total_bytes.or(Some(downloaded)));
        Ok(downloaded)
    })();

    if let Err(err) = download_res {
        let _ = fs::remove_file(&temp_zip);
        return Err(err);
    }

    let final_size = download_res.unwrap_or(0);
    emit_progress("extracting", final_size, Some(final_size));

    let install_res =
        import_dlc_zip_into_root_with_meta(dlc_root, &temp_zip, Some(pack_id), release_tag);
    let _ = fs::remove_file(&temp_zip);
    install_res
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::write::DeflateEncoder;
    use flate2::Compression;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn make_temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "fussball-saison-dlc-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Baut ein minimales gültiges ZIP-Archiv (method 0 = STORED oder method 8 = DEFLATE).
    fn build_test_zip(entries: &[(&str, &[u8], u16)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();

        for (name, data, method) in entries {
            let local_off = out.len() as u32;
            let payload: Vec<u8> = if *method == 8 {
                let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
                enc.write_all(data).unwrap();
                enc.finish().unwrap()
            } else {
                data.to_vec()
            };
            let name_bytes = name.as_bytes();
            let comp_len = payload.len() as u32;
            let uncomp_len = data.len() as u32;

            // Local file header
            out.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
            out.extend_from_slice(&20u16.to_le_bytes()); // version
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // mod time
            out.extend_from_slice(&0u16.to_le_bytes()); // mod date
            out.extend_from_slice(&0u32.to_le_bytes()); // crc32 (unused by reader)
            out.extend_from_slice(&comp_len.to_le_bytes());
            out.extend_from_slice(&uncomp_len.to_le_bytes());
            out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(name_bytes);
            out.extend_from_slice(&payload);

            // Central directory header
            central.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&method.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&comp_len.to_le_bytes());
            central.extend_from_slice(&uncomp_len.to_le_bytes());
            central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes());
            central.extend_from_slice(&0u32.to_le_bytes());
            central.extend_from_slice(&local_off.to_le_bytes());
            central.extend_from_slice(name_bytes);
        }

        let cd_offset = out.len() as u32;
        let cd_size = central.len() as u32;
        out.extend_from_slice(&central);

        // EOCD
        out.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    #[test]
    fn path_traversal_and_invalid_names_are_rejected() {
        let root = Path::new("/tmp/dlc");
        assert!(resolve_dlc_asset_path(root, "/player-faces/players/29179241.png").is_ok());
        assert!(resolve_dlc_asset_path(root, "/player-faces/../secret.png").is_err());
        assert!(resolve_dlc_asset_path(root, "/../etc/passwd.png").is_err());
        assert!(resolve_dlc_asset_path(root, "/player-faces/players/29179241.jpg").is_err());
        assert!(resolve_dlc_asset_path(root, "/player-faces/players/29179241 (1).png").is_err());
        assert!(resolve_dlc_asset_path(root, "/player-faces/players\\29179241.png").is_err());
        assert!(resolve_dlc_asset_path(root, "/UpperCase/players/1.png").is_err());
    }

    #[test]
    fn zip_stored_and_deflate_import_status_protocol_and_remove() {
        let tmp = make_temp_dir("zip-roundtrip");
        let dlc_root = tmp.join("dlc");
        let zip_path = tmp.join("test-faces.zip");

        let fake_png_1: &[u8] = b"\x89PNG\r\n\x1a\nFAKEPNG1";
        let fake_png_2: &[u8] = b"\x89PNG\r\n\x1a\nFAKEPNG2_LONGER_PAYLOAD";
        let manifest = serde_json::json!({
            "pack_id": "player-faces",
            "name": "FM27 HD-Spielerbilder",
            "version": "1.0.0",
            "file_count": 2,
            "total_bytes": fake_png_1.len() + fake_png_2.len()
        })
        .to_string();

        let zip_bytes = build_test_zip(&[
            ("manifest.json", manifest.as_bytes(), 0),
            ("players/29179241.png", fake_png_1, 0),
            ("players/85139014.png", fake_png_2, 8),
        ]);
        fs::write(&zip_path, zip_bytes).unwrap();

        // Anfangs nicht installiert
        let initial = list_dlc_status(&dlc_root);
        assert!(!initial[0].installed);

        // Importieren
        let status = import_dlc_zip_into_root(&dlc_root, &zip_path).unwrap();
        assert!(status.installed);
        assert_eq!(status.pack_id, "player-faces");
        assert_eq!(status.file_count, 2);
        assert_eq!(
            status.total_bytes,
            (fake_png_1.len() + fake_png_2.len()) as u64
        );

        // Custom-Protocol-Response prüfen
        let resp_ok = handle_dlc_protocol_request(&dlc_root, "/player-faces/players/29179241.png");
        assert_eq!(resp_ok.status(), 200);
        assert_eq!(resp_ok.body(), fake_png_1);

        let resp_ok2 = handle_dlc_protocol_request(&dlc_root, "/player-faces/players/85139014.png");
        assert_eq!(resp_ok2.status(), 200);
        assert_eq!(resp_ok2.body(), fake_png_2);

        let resp_404 = handle_dlc_protocol_request(&dlc_root, "/player-faces/players/999999.png");
        assert_eq!(resp_404.status(), 404);

        let resp_400 = handle_dlc_protocol_request(&dlc_root, "/player-faces/../manifest.json");
        assert_eq!(resp_400.status(), 400);

        // Entfernen
        let after_rm = remove_dlc_pack(&dlc_root, "player-faces").unwrap();
        assert!(!after_rm[0].installed);
        assert!(!dlc_root.join("player-faces").exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn zip_with_path_traversal_is_rejected_without_leaving_files() {
        let tmp = make_temp_dir("zip-traversal");
        let dlc_root = tmp.join("dlc");
        let zip_path = tmp.join("evil.zip");

        let manifest = r#"{"pack_id":"player-faces","name":"Evil","version":"1.0.0","file_count":1,"total_bytes":4}"#;
        let zip_bytes = build_test_zip(&[
            ("manifest.json", manifest.as_bytes(), 0),
            ("../escape.png", b"EVIL", 0),
        ]);
        fs::write(&zip_path, zip_bytes).unwrap();

        let res = import_dlc_zip_into_root(&dlc_root, &zip_path);
        assert!(res.is_err());
        assert!(!dlc_root.join("player-faces").exists());
        assert!(!dlc_root.join("escape.png").exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn local_dir_import_copies_face_prefixed_and_plain_pngs() {
        let tmp = make_temp_dir("local-dir");
        let dlc_root = tmp.join("dlc");
        let src_dir = tmp.join("src");
        fs::create_dir_all(&src_dir).unwrap();
        fs::write(src_dir.join("face_29179241.png"), b"HAALAND").unwrap();
        fs::write(src_dir.join("85139014.png"), b"MBAPPE").unwrap();
        fs::write(src_dir.join("face_99999999.png"), b"IGNORED").unwrap();

        let status = import_dlc_local_dir_into_root(
            &dlc_root,
            "player-faces",
            &src_dir,
            &[
                "29179241".to_string(),
                "85139014".to_string(),
                "12345".to_string(),
            ],
        )
        .unwrap();
        assert!(status.installed);
        assert_eq!(status.file_count, 2);
        assert_eq!(
            fs::read(dlc_root.join("player-faces/players/29179241.png")).unwrap(),
            b"HAALAND"
        );
        assert_eq!(
            fs::read(dlc_root.join("player-faces/players/85139014.png")).unwrap(),
            b"MBAPPE"
        );
        assert!(!dlc_root.join("player-faces/players/99999999.png").exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn club_kits_zip_import_protocol_and_remove() {
        let tmp = make_temp_dir("kits-zip-roundtrip");
        let dlc_root = tmp.join("dlc");
        let zip_path = tmp.join("test-kits.zip");

        let home_png: &[u8] = b"\x89PNG\r\n\x1a\nHOMEKIT1736";
        let away_png: &[u8] = b"\x89PNG\r\n\x1a\nAWAYKIT1736";
        let manifest = serde_json::json!({
            "pack_id": "club-kits",
            "name": "FM27 HD-Trikots",
            "version": "1.0.0",
            "file_count": 2,
            "total_bytes": home_png.len() + away_png.len()
        })
        .to_string();

        let zip_bytes = build_test_zip(&[
            ("manifest.json", manifest.as_bytes(), 0),
            ("kits/1736_home.png", home_png, 0),
            ("kits/1736_away.png", away_png, 0),
        ]);
        fs::write(&zip_path, zip_bytes).unwrap();

        let initial = list_dlc_status(&dlc_root);
        let kits_init = initial
            .iter()
            .find(|p| p.pack_id == PACK_CLUB_KITS)
            .unwrap();
        assert!(!kits_init.installed);

        let status = import_dlc_zip_into_root(&dlc_root, &zip_path).unwrap();
        assert!(status.installed);
        assert_eq!(status.pack_id, PACK_CLUB_KITS);
        assert_eq!(status.file_count, 2);
        assert_eq!(status.total_bytes, (home_png.len() + away_png.len()) as u64);

        let resp_home = handle_dlc_protocol_request(&dlc_root, "/club-kits/kits/1736_home.png");
        assert_eq!(resp_home.status(), 200);
        assert_eq!(resp_home.body(), home_png);

        let resp_away = handle_dlc_protocol_request(&dlc_root, "/club-kits/kits/1736_away.png");
        assert_eq!(resp_away.status(), 200);
        assert_eq!(resp_away.body(), away_png);

        let resp_404 = handle_dlc_protocol_request(&dlc_root, "/club-kits/kits/999_home.png");
        assert_eq!(resp_404.status(), 404);

        let after_rm = remove_dlc_pack(&dlc_root, PACK_CLUB_KITS).unwrap();
        let kits_after = after_rm
            .iter()
            .find(|p| p.pack_id == PACK_CLUB_KITS)
            .unwrap();
        assert!(!kits_after.installed);
        assert!(!dlc_root.join(PACK_CLUB_KITS).exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn local_dir_import_copies_club_kits_home_and_away() {
        let tmp = make_temp_dir("local-kits-dir");
        let dlc_root = tmp.join("dlc");
        let src_dir = tmp.join("Kits");
        fs::create_dir_all(&src_dir).unwrap();
        fs::write(src_dir.join("1736_home.png"), b"REAL_HOME").unwrap();
        fs::write(src_dir.join("1736_away.png"), b"REAL_AWAY").unwrap();
        fs::write(src_dir.join("1736_third.png"), b"REAL_THIRD_IGNORED").unwrap();
        fs::write(src_dir.join("1708_home.png"), b"BARCA_HOME").unwrap();
        fs::write(src_dir.join("999999_home.png"), b"OTHER_IGNORED").unwrap();

        let status = import_dlc_local_dir_into_root(
            &dlc_root,
            PACK_CLUB_KITS,
            &src_dir,
            &["1736".to_string(), "1708".to_string(), "915".to_string()],
        )
        .unwrap();
        assert!(status.installed);
        assert_eq!(status.pack_id, PACK_CLUB_KITS);
        assert_eq!(status.file_count, 3);
        assert_eq!(
            fs::read(dlc_root.join("club-kits/kits/1736_home.png")).unwrap(),
            b"REAL_HOME"
        );
        assert_eq!(
            fs::read(dlc_root.join("club-kits/kits/1736_away.png")).unwrap(),
            b"REAL_AWAY"
        );
        assert_eq!(
            fs::read(dlc_root.join("club-kits/kits/1708_home.png")).unwrap(),
            b"BARCA_HOME"
        );
        assert!(!dlc_root.join("club-kits/kits/1736_third.png").exists());
        assert!(!dlc_root.join("club-kits/kits/999999_home.png").exists());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn release_tag_persists_and_legacy_v030_manifest_remains_compatible() {
        let tmp = make_temp_dir("release-tag");
        let dlc_root = tmp.join("dlc");
        let zip_path = tmp.join("tagged.zip");

        let fake_png: &[u8] = b"\x89PNG\r\n\x1a\nTAGTEST";
        let legacy_manifest = serde_json::json!({
            "pack_id": "club-kits",
            "name": "FM27 HD-Trikots",
            "version": "1.0.0",
            "file_count": 1,
            "total_bytes": fake_png.len()
        })
        .to_string();

        // v0.3.0-Manifest ohne release_tag bleibt voll lesbar
        let parsed: DlcManifest = serde_json::from_str(&legacy_manifest).unwrap();
        assert_eq!(parsed.release_tag, None);

        let zip_bytes = build_test_zip(&[
            ("manifest.json", legacy_manifest.as_bytes(), 0),
            ("kits/1736_home.png", fake_png, 0),
        ]);
        fs::write(&zip_path, zip_bytes).unwrap();

        let status = import_dlc_zip_into_root_with_meta(
            &dlc_root,
            &zip_path,
            Some(PACK_CLUB_KITS),
            Some("v0.4.0".to_string()),
        )
        .unwrap();
        assert!(status.installed);
        assert_eq!(status.release_tag.as_deref(), Some("v0.4.0"));

        // Erneutes Auslesen aus manifest.json behält den release_tag
        let reread = read_pack_status(&dlc_root, PACK_CLUB_KITS);
        assert_eq!(reread.release_tag.as_deref(), Some("v0.4.0"));

        // Falsche Pack-ID wird sauber abgewiesen
        let mismatch = import_dlc_zip_into_root_with_meta(
            &dlc_root,
            &zip_path,
            Some(PACK_PLAYER_FACES),
            Some("v0.4.0".to_string()),
        );
        assert!(mismatch.is_err());

        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn github_download_url_validation_allows_only_expected_hosts() {
        assert!(validate_github_download_url(
            "https://github.com/proeglin/fussball-manager/releases/latest/download/fussball-saison-club-kits-dlc.zip"
        )
        .is_ok());
        assert!(validate_github_download_url(
            "https://objects.githubusercontent.com/github-production-release-asset/123"
        )
        .is_ok());
        assert!(
            validate_github_download_url("http://github.com/proeglin/fussball-manager/x.zip")
                .is_err()
        );
        assert!(validate_github_download_url("https://evil.example.com/dlc.zip").is_err());
        assert!(validate_external_https_url(
            "https://github.com/proeglin/fussball-manager/releases"
        )
        .is_ok());
        assert!(validate_external_https_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn audio_asset_paths_and_traversal_validation() {
        let root = Path::new("/tmp/dlc");
        assert!(resolve_dlc_asset_path(root, "/club-anthems/anthems/915/hymne.m4a").is_ok());
        assert!(
            resolve_dlc_asset_path(root, "/club-anthems/default/whistle_match_start.m4a").is_ok()
        );
        assert!(resolve_dlc_asset_path(root, "/club-chants/chants/915/01.mp3").is_ok());

        // Traversal & disallowed extensions
        assert!(resolve_dlc_asset_path(root, "/club-anthems/anthems/915/hymne.wav").is_err());
        assert!(resolve_dlc_asset_path(root, "/club-anthems/anthems/915/hymne.exe").is_err());
        assert!(resolve_dlc_asset_path(root, "/club-anthems/../secret.m4a").is_err());
        assert!(resolve_dlc_asset_path(root, "/club-chants/chants/915\\01.m4a").is_err());
        assert!(resolve_dlc_asset_path(root, "/club-chants/chants/915/Bad Name.m4a").is_err());
        assert!(resolve_dlc_asset_path(root, "/club-chants/a/b/c/d/e.m4a").is_err());
    }

    #[test]
    fn byte_range_parser_handles_standard_suffix_and_invalid_ranges() {
        assert_eq!(parse_byte_range("bytes=0-9", 100), Ok(Some((0, 9))));
        assert_eq!(parse_byte_range("bytes=50-", 100), Ok(Some((50, 99))));
        assert_eq!(parse_byte_range("bytes=-10", 100), Ok(Some((90, 99))));
        assert_eq!(parse_byte_range("bytes=90-500", 100), Ok(Some((90, 99))));
        assert_eq!(parse_byte_range("bytes=-500", 100), Ok(Some((0, 99))));
        assert_eq!(parse_byte_range("items=0-5", 100), Ok(None));

        // Unsatisfiable ranges
        assert_eq!(parse_byte_range("bytes=100-110", 100), Err(()));
        assert_eq!(parse_byte_range("bytes=20-10", 100), Err(()));
        assert_eq!(parse_byte_range("bytes=-0", 100), Err(()));
        assert_eq!(parse_byte_range("bytes=0-0", 0), Err(()));
    }

    #[test]
    fn audio_dlc_zip_import_200_and_206_range_responses_and_remove() {
        let tmp = make_temp_dir("audio-dlc-roundtrip");
        let dlc_root = tmp.join("dlc");
        let anthems_zip = tmp.join("club-anthems.zip");
        let chants_zip = tmp.join("club-chants.zip");

        let fake_m4a: Vec<u8> = (0u8..=255u8).cycle().take(2048).collect();
        let fake_mp3: &[u8] = b"ID3FAKE_MP3_PAYLOAD_DATA";

        let anthems_manifest = serde_json::json!({
            "pack_id": PACK_CLUB_ANTHEMS,
            "name": "Stadion-Hymnen & SFX",
            "version": "1.0.0",
            "file_count": 2,
            "total_bytes": fake_m4a.len() + fake_mp3.len()
        })
        .to_string();
        let anthems_bytes = build_test_zip(&[
            ("manifest.json", anthems_manifest.as_bytes(), 0),
            ("anthems/915/hymne.m4a", &fake_m4a, 0),
            ("default/whistle_match_start.mp3", fake_mp3, 0),
        ]);
        fs::write(&anthems_zip, anthems_bytes).unwrap();

        let chants_manifest = serde_json::json!({
            "pack_id": PACK_CLUB_CHANTS,
            "name": "Stadion-Fangesänge",
            "version": "1.0.0",
            "file_count": 1,
            "total_bytes": fake_m4a.len()
        })
        .to_string();
        let chants_bytes = build_test_zip(&[
            ("manifest.json", chants_manifest.as_bytes(), 0),
            ("chants/915/01.m4a", &fake_m4a, 0),
        ]);
        fs::write(&chants_zip, chants_bytes).unwrap();

        // All 4 packs are listed
        let initial = list_dlc_status(&dlc_root);
        assert_eq!(initial.len(), 4);
        assert!(initial
            .iter()
            .any(|p| p.pack_id == PACK_CLUB_ANTHEMS && !p.installed));
        assert!(initial
            .iter()
            .any(|p| p.pack_id == PACK_CLUB_CHANTS && !p.installed));

        // Import both audio DLCs
        let st_a = import_dlc_zip_into_root(&dlc_root, &anthems_zip).unwrap();
        assert!(st_a.installed);
        assert_eq!(st_a.pack_id, PACK_CLUB_ANTHEMS);
        assert_eq!(st_a.file_count, 2);

        let st_c = import_dlc_zip_into_root(&dlc_root, &chants_zip).unwrap();
        assert!(st_c.installed);
        assert_eq!(st_c.pack_id, PACK_CLUB_CHANTS);
        assert_eq!(st_c.file_count, 1);

        // Full 200 OK response with audio/mp4 + Accept-Ranges
        let r200 = handle_dlc_protocol_request_with_range(
            &dlc_root,
            "/club-anthems/anthems/915/hymne.m4a",
            None,
        );
        assert_eq!(r200.status(), 200);
        assert_eq!(r200.headers().get("Content-Type").unwrap(), "audio/mp4");
        assert_eq!(r200.headers().get("Accept-Ranges").unwrap(), "bytes");
        assert_eq!(r200.headers().get("Content-Length").unwrap(), "2048");
        assert_eq!(r200.body(), &fake_m4a);

        // 206 Partial Content response
        let r206 = handle_dlc_protocol_request_with_range(
            &dlc_root,
            "/club-anthems/anthems/915/hymne.m4a",
            Some("bytes=0-1023"),
        );
        assert_eq!(r206.status(), 206);
        assert_eq!(r206.headers().get("Content-Type").unwrap(), "audio/mp4");
        assert_eq!(
            r206.headers().get("Content-Range").unwrap(),
            "bytes 0-1023/2048"
        );
        assert_eq!(r206.headers().get("Content-Length").unwrap(), "1024");
        assert_eq!(r206.body(), &fake_m4a[0..1024]);

        // 416 Range Not Satisfiable
        let r416 = handle_dlc_protocol_request_with_range(
            &dlc_root,
            "/club-anthems/anthems/915/hymne.m4a",
            Some("bytes=5000-6000"),
        );
        assert_eq!(r416.status(), 416);
        assert_eq!(r416.headers().get("Content-Range").unwrap(), "bytes */2048");

        // audio/mpeg MIME type
        let r_mp3 = handle_dlc_protocol_request_with_range(
            &dlc_root,
            "/club-anthems/default/whistle_match_start.mp3",
            None,
        );
        assert_eq!(r_mp3.status(), 200);
        assert_eq!(r_mp3.headers().get("Content-Type").unwrap(), "audio/mpeg");
        assert_eq!(r_mp3.body(), fake_mp3);

        // Remove both
        let after_a = remove_dlc_pack(&dlc_root, PACK_CLUB_ANTHEMS).unwrap();
        assert!(after_a
            .iter()
            .any(|p| p.pack_id == PACK_CLUB_ANTHEMS && !p.installed));
        let after_c = remove_dlc_pack(&dlc_root, PACK_CLUB_CHANTS).unwrap();
        assert!(after_c
            .iter()
            .any(|p| p.pack_id == PACK_CLUB_CHANTS && !p.installed));

        let _ = fs::remove_dir_all(&tmp);
    }
}
