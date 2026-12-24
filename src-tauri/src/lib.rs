mod auth;
mod dlc;
mod storage;

use auth::{AuthStatus, AuthUser};
use dlc::DlcPackStatus;
use sim_core::achievements::AchievementProfile;
use sim_core::editor::CustomDatabase;
use sim_core::tournaments::TournamentState;
use sim_core::{api, GameState};
use std::path::Path;
use std::sync::Mutex;
use storage::{LoadedSave, SaveSlotInfo};
use tauri::{AppHandle, Manager, State};

/// Vollständiger In-Memory-Sitzungszustand für den aktuell angemeldeten Benutzer.
/// Bei jedem Login, Logout oder Benutzerwechsel werden alle Felder atomar neu geladen
/// bzw. vollständig zurückgesetzt, sodass keinerlei State-Leak zwischen Benutzern möglich ist.
struct BackendSession {
    active_user: Option<AuthUser>,
    game: GameState,
    custom_db: CustomDatabase,
    tournament: Option<TournamentState>,
    achievements: AchievementProfile,
}

impl BackendSession {
    fn new_unauthenticated() -> Self {
        Self {
            active_user: None,
            game: GameState::new_embedded(1),
            custom_db: CustomDatabase::default(),
            tournament: None,
            achievements: AchievementProfile::default(),
        }
    }

    fn require_user(&self) -> Result<&AuthUser, String> {
        self.active_user
            .as_ref()
            .ok_or_else(|| "Nicht angemeldet. Bitte zuerst einloggen.".to_string())
    }

    fn reset_in_memory(&mut self) {
        self.active_user = None;
        self.custom_db = CustomDatabase::default();
        self.game = GameState::new_embedded(1);
        self.tournament = None;
        self.achievements = AchievementProfile::default();
    }

    fn load_for_user(&mut self, root: &Path, user: AuthUser) -> Result<(), String> {
        let db_path = storage::custom_db_path_for_user(root, &user.slug)?;
        let db = storage::read_custom_db(&db_path)?;
        let game = GameState::new_with_overrides(1, None, &db)
            .unwrap_or_else(|_| GameState::new_embedded(1));
        let saves_dir = storage::saves_dir_for_user(root, &user.slug)?;
        let tournament = storage::read_tournament_autosave(&saves_dir)?;
        let ach_path = storage::achievements_path_for_user(root, &user.slug)?;
        let achievements = storage::read_achievements_profile(&ach_path)?;

        self.active_user = Some(user);
        self.custom_db = db;
        self.game = game;
        self.tournament = tournament;
        self.achievements = achievements;
        Ok(())
    }

    fn auth_status(&self, root: &Path) -> Result<AuthStatus, String> {
        let reg = auth::ensure_initialized(root)?;
        Ok(AuthStatus {
            authenticated: self.active_user.is_some(),
            user: self.active_user.clone(),
            has_users: !reg.users.is_empty(),
        })
    }

    fn login(&mut self, root: &Path, username: &str, password: &str) -> Result<AuthUser, String> {
        let user = auth::login_user(root, username, password)?;
        self.load_for_user(root, user.clone())?;
        Ok(user)
    }

    fn register(
        &mut self,
        root: &Path,
        username: &str,
        password: &str,
    ) -> Result<AuthUser, String> {
        let user = auth::register_user(root, username, password)?;
        self.load_for_user(root, user.clone())?;
        Ok(user)
    }

    fn change_password(
        &self,
        root: &Path,
        current_password: &str,
        new_password: &str,
    ) -> Result<(), String> {
        let user = self.require_user()?;
        auth::change_password(root, &user.slug, current_password, new_password)
    }

    fn logout(&mut self) {
        self.reset_in_memory();
    }

    fn sim_call(
        &mut self,
        root: &Path,
        cmd: &str,
        args: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        let slug = self.require_user()?.slug.clone();
        let payload = if args.is_null() {
            serde_json::json!({})
        } else {
            args
        };
        let now_iso = storage::normalize_timestamp(None);

        if api::is_achievement_cmd(cmd) {
            let result =
                api::dispatch_achievements(&mut self.achievements, cmd, payload, &now_iso)?;
            if api::is_achievement_mutation(cmd) {
                let path = storage::achievements_path_for_user(root, &slug)?;
                storage::write_achievements_profile(&path, &self.achievements)?;
            }
            return Ok(result);
        }

        if api::is_tournament_cmd(cmd) {
            let prev_played = self
                .tournament
                .as_ref()
                .map(|st| st.matches.iter().filter(|m| m.played).count())
                .unwrap_or(0);
            let prev_finished = self
                .tournament
                .as_ref()
                .map(|st| st.finished)
                .unwrap_or(false);
            let result = api::dispatch_tournament(&mut self.tournament, cmd, payload)?;
            if is_tournament_mutation(cmd) {
                if let Some(st) = self.tournament.as_ref() {
                    let dir = storage::saves_dir_for_user(root, &slug)?;
                    storage::write_tournament_autosave(&dir, st)?;
                }
            }
            if api::record_tournament_command_hook(
                &mut self.achievements,
                prev_played,
                prev_finished,
                self.tournament.as_ref(),
                cmd,
                &now_iso,
            ) {
                let path = storage::achievements_path_for_user(root, &slug)?;
                storage::write_achievements_profile(&path, &self.achievements)?;
            }
            return Ok(result);
        }

        let result = api::dispatch_with_db(&mut self.game, &mut self.custom_db, cmd, payload)?;
        if is_custom_db_mutation(cmd) {
            let path = storage::custom_db_path_for_user(root, &slug)?;
            storage::write_custom_db(&path, &self.custom_db)?;
        }
        if api::record_game_command_hook(&mut self.achievements, &self.game, cmd, &result, &now_iso)
        {
            let path = storage::achievements_path_for_user(root, &slug)?;
            storage::write_achievements_profile(&path, &self.achievements)?;
        }
        Ok(result)
    }

    fn save_autosave(&self, root: &Path, saved_at: Option<String>) -> Result<SaveSlotInfo, String> {
        let slug = self.require_user()?.slug.clone();
        let dir = storage::saves_dir_for_user(root, &slug)?;
        storage::write_autosave(&dir, &self.game, saved_at)
    }

    fn get_autosave_info(&self, root: &Path) -> Result<Option<SaveSlotInfo>, String> {
        let slug = self.require_user()?.slug.clone();
        let dir = storage::saves_dir_for_user(root, &slug)?;
        storage::read_autosave_info(&dir)
    }

    fn load_autosave(&mut self, root: &Path) -> Result<Option<LoadedSave>, String> {
        let slug = self.require_user()?.slug.clone();
        let dir = storage::saves_dir_for_user(root, &slug)?;
        let Some(save) = storage::read_autosave_file(&dir)? else {
            return Ok(None);
        };
        self.game = save.state;
        let overview = api::dispatch(&mut self.game, "overview", serde_json::json!({}))?;
        Ok(Some(LoadedSave {
            overview,
            saved_at: save.saved_at,
            meta: save.meta,
        }))
    }

    fn list_save_slots(&self, root: &Path) -> Result<Vec<SaveSlotInfo>, String> {
        let slug = self.require_user()?.slug.clone();
        let dir = storage::saves_dir_for_user(root, &slug)?;
        storage::list_slots_in_dir(&dir)
    }

    fn save_slot(
        &self,
        root: &Path,
        name: String,
        saved_at: Option<String>,
    ) -> Result<SaveSlotInfo, String> {
        let slug = self.require_user()?.slug.clone();
        let dir = storage::saves_dir_for_user(root, &slug)?;
        storage::write_slot_in_dir(&dir, &self.game, name, saved_at)
    }

    fn load_slot(&mut self, root: &Path, id: &str) -> Result<LoadedSave, String> {
        let slug = self.require_user()?.slug.clone();
        let dir = storage::saves_dir_for_user(root, &slug)?;
        let save = storage::read_slot_in_dir(&dir, id)?;
        self.game = save.state;
        let overview = api::dispatch(&mut self.game, "overview", serde_json::json!({}))?;
        Ok(Some(LoadedSave {
            overview,
            saved_at: save.saved_at,
            meta: save.meta,
        })
        .unwrap())
    }

    fn delete_slot(&self, root: &Path, id: &str) -> Result<(), String> {
        let slug = self.require_user()?.slug.clone();
        let dir = storage::saves_dir_for_user(root, &slug)?;
        storage::delete_slot_in_dir(&dir, id)
    }

    fn save_tournament_autosave(&self, root: &Path) -> Result<bool, String> {
        let slug = self.require_user()?.slug.clone();
        if let Some(st) = self.tournament.as_ref() {
            let dir = storage::saves_dir_for_user(root, &slug)?;
            storage::write_tournament_autosave(&dir, st)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    fn load_tournament_autosave(
        &mut self,
        root: &Path,
    ) -> Result<Option<serde_json::Value>, String> {
        let slug = self.require_user()?.slug.clone();
        let dir = storage::saves_dir_for_user(root, &slug)?;
        let Some(st) = storage::read_tournament_autosave(&dir)? else {
            return Ok(None);
        };
        let view = serde_json::to_value(st.view()).map_err(|e| e.to_string())?;
        self.tournament = Some(st);
        Ok(Some(view))
    }

    fn clear_tournament_autosave(&mut self, root: &Path) -> Result<(), String> {
        let slug = self.require_user()?.slug.clone();
        let dir = storage::saves_dir_for_user(root, &slug)?;
        storage::delete_tournament_autosave(&dir)?;
        self.tournament = None;
        Ok(())
    }

    fn get_user_avatar(&self, root: &Path) -> Result<Option<String>, String> {
        let slug = self.require_user()?.slug.clone();
        let path = storage::avatar_path_for_user(root, &slug)?;
        storage::read_user_avatar(&path)
    }

    fn set_user_avatar(&self, root: &Path, data_url: &str) -> Result<(), String> {
        let slug = self.require_user()?.slug.clone();
        let path = storage::avatar_path_for_user(root, &slug)?;
        storage::write_user_avatar(&path, data_url)
    }

    fn delete_user_avatar(&self, root: &Path) -> Result<(), String> {
        let slug = self.require_user()?.slug.clone();
        let path = storage::avatar_path_for_user(root, &slug)?;
        storage::delete_user_avatar(&path)
    }
}

struct SessionState(Mutex<BackendSession>);

fn is_tournament_mutation(cmd: &str) -> bool {
    matches!(
        cmd,
        "tournament_start"
            | "tournament_set_result"
            | "tournament_submit_match"
            | "tournament_set_lineup"
            | "tournament_clear_lineup"
            | "tournament_simulate_match"
            | "tournament_simulate_round"
            | "tournament_import_json"
    )
}

fn is_custom_db_mutation(cmd: &str) -> bool {
    matches!(
        cmd,
        "editor_add_player"
            | "editor_edit_player"
            | "editor_remove_player"
            | "editor_reset_club"
            | "editor_reset_all"
            | "import_custom_db"
    )
}

#[tauri::command]
fn auth_status(app: AppHandle, session: State<SessionState>) -> Result<AuthStatus, String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.auth_status(&root)
}

#[tauri::command]
fn auth_login(
    app: AppHandle,
    session: State<SessionState>,
    username: String,
    password: String,
) -> Result<AuthUser, String> {
    let root = storage::app_data_root(&app)?;
    let mut s = session.0.lock().map_err(|e| e.to_string())?;
    s.login(&root, &username, &password)
}

#[tauri::command]
fn auth_register(
    app: AppHandle,
    session: State<SessionState>,
    username: String,
    password: String,
) -> Result<AuthUser, String> {
    let root = storage::app_data_root(&app)?;
    let mut s = session.0.lock().map_err(|e| e.to_string())?;
    s.register(&root, &username, &password)
}

#[tauri::command]
fn auth_change_password(
    app: AppHandle,
    session: State<SessionState>,
    current_password: String,
    new_password: String,
) -> Result<(), String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.change_password(&root, &current_password, &new_password)
}

#[tauri::command]
fn auth_logout(session: State<SessionState>) -> Result<(), String> {
    let mut s = session.0.lock().map_err(|e| e.to_string())?;
    s.logout();
    Ok(())
}

#[tauri::command]
fn user_get_avatar(app: AppHandle, session: State<SessionState>) -> Result<Option<String>, String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.get_user_avatar(&root)
}

#[tauri::command]
fn user_set_avatar(
    app: AppHandle,
    session: State<SessionState>,
    data_url: String,
) -> Result<(), String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.set_user_avatar(&root, &data_url)
}

#[tauri::command]
fn user_delete_avatar(app: AppHandle, session: State<SessionState>) -> Result<(), String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.delete_user_avatar(&root)
}

/// Einziger Simulations-Command: dünner Durchlauf in `sim_core::api` (nur mit aktivem Login).
#[tauri::command]
fn sim_call(
    app: AppHandle,
    session: State<SessionState>,
    cmd: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let root = storage::app_data_root(&app)?;
    let mut s = session.0.lock().map_err(|e| e.to_string())?;
    s.sim_call(&root, &cmd, args)
}

#[tauri::command]
fn save_tournament_autosave(app: AppHandle, session: State<SessionState>) -> Result<bool, String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.save_tournament_autosave(&root)
}

#[tauri::command]
fn load_tournament_autosave(
    app: AppHandle,
    session: State<SessionState>,
) -> Result<Option<serde_json::Value>, String> {
    let root = storage::app_data_root(&app)?;
    let mut s = session.0.lock().map_err(|e| e.to_string())?;
    s.load_tournament_autosave(&root)
}

#[tauri::command]
fn clear_tournament_autosave(app: AppHandle, session: State<SessionState>) -> Result<(), String> {
    let root = storage::app_data_root(&app)?;
    let mut s = session.0.lock().map_err(|e| e.to_string())?;
    s.clear_tournament_autosave(&root)
}

#[tauri::command]
fn save_autosave(
    app: AppHandle,
    session: State<SessionState>,
    saved_at: Option<String>,
) -> Result<SaveSlotInfo, String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.save_autosave(&root, saved_at)
}

#[tauri::command]
fn get_autosave_info(
    app: AppHandle,
    session: State<SessionState>,
) -> Result<Option<SaveSlotInfo>, String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.get_autosave_info(&root)
}

#[tauri::command]
fn load_autosave(
    app: AppHandle,
    session: State<SessionState>,
) -> Result<Option<LoadedSave>, String> {
    let root = storage::app_data_root(&app)?;
    let mut s = session.0.lock().map_err(|e| e.to_string())?;
    s.load_autosave(&root)
}

#[tauri::command]
fn list_save_slots(
    app: AppHandle,
    session: State<SessionState>,
) -> Result<Vec<SaveSlotInfo>, String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.list_save_slots(&root)
}

#[tauri::command]
fn save_slot(
    app: AppHandle,
    session: State<SessionState>,
    name: String,
    saved_at: Option<String>,
) -> Result<SaveSlotInfo, String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.save_slot(&root, name, saved_at)
}

#[tauri::command]
fn load_slot(
    app: AppHandle,
    session: State<SessionState>,
    id: String,
) -> Result<LoadedSave, String> {
    let root = storage::app_data_root(&app)?;
    let mut s = session.0.lock().map_err(|e| e.to_string())?;
    s.load_slot(&root, &id)
}

#[tauri::command]
fn delete_slot(app: AppHandle, session: State<SessionState>, id: String) -> Result<(), String> {
    let root = storage::app_data_root(&app)?;
    let s = session.0.lock().map_err(|e| e.to_string())?;
    s.delete_slot(&root, &id)
}

#[tauri::command]
fn dlc_status(app: AppHandle) -> Result<Vec<DlcPackStatus>, String> {
    let root = dlc::dlc_root_dir(&app)?;
    Ok(dlc::list_dlc_status(&root))
}

#[tauri::command]
async fn dlc_import_zip(
    app: AppHandle,
    zip_path: String,
    release_tag: Option<String>,
) -> Result<DlcPackStatus, String> {
    let root = dlc::dlc_root_dir(&app)?;
    let path = std::path::PathBuf::from(zip_path);
    tauri::async_runtime::spawn_blocking(move || {
        dlc::import_dlc_zip_into_root_with_meta(&root, &path, None, release_tag)
    })
    .await
    .map_err(|e| format!("DLC-Import-Task fehlgeschlagen: {e}"))?
}

#[tauri::command]
async fn dlc_download_latest(
    app: AppHandle,
    pack_id: String,
    download_url: String,
    release_tag: Option<String>,
) -> Result<DlcPackStatus, String> {
    let root = dlc::dlc_root_dir(&app)?;
    let app_for_task = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        dlc::download_and_install_dlc(&app_for_task, &root, &pack_id, &download_url, release_tag)
    })
    .await
    .map_err(|e| format!("DLC-Download-Task fehlgeschlagen: {e}"))?
}

#[tauri::command]
fn open_external_url(url: String) -> Result<(), String> {
    dlc::open_external_url_native(&url)
}

#[tauri::command]
async fn dlc_import_local_dir(
    app: AppHandle,
    pack_id: String,
    source_dir: String,
    expected_ids: Vec<String>,
) -> Result<DlcPackStatus, String> {
    let root = dlc::dlc_root_dir(&app)?;
    let src = std::path::PathBuf::from(source_dir);
    tauri::async_runtime::spawn_blocking(move || {
        dlc::import_dlc_local_dir_into_root(&root, &pack_id, &src, &expected_ids)
    })
    .await
    .map_err(|e| format!("DLC-Ordner-Import-Task fehlgeschlagen: {e}"))?
}

#[tauri::command]
fn dlc_remove(app: AppHandle, pack_id: String) -> Result<Vec<DlcPackStatus>, String> {
    let root = dlc::dlc_root_dir(&app)?;
    dlc::remove_dlc_pack(&root, &pack_id)
}

#[tauri::command]
async fn dlc_pick_zip_file() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(dlc::pick_zip_file_native)
        .await
        .map_err(|e| format!("Dateidialog-Task fehlgeschlagen: {e}"))?
}

#[tauri::command]
async fn dlc_pick_folder() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(dlc::pick_folder_native)
        .await
        .map_err(|e| format!("Ordnerdialog-Task fehlgeschlagen: {e}"))?
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .register_uri_scheme_protocol("dlc", |ctx, request| {
            let range_header = request.headers().get("range").and_then(|v| v.to_str().ok());
            match dlc::dlc_root_dir(ctx.app_handle()) {
                Ok(root) => dlc::handle_dlc_protocol_request_with_range(
                    &root,
                    request.uri().path(),
                    range_header,
                ),
                Err(msg) => tauri::http::Response::builder()
                    .status(500)
                    .header("Content-Type", "text/plain; charset=utf-8")
                    .body(msg.into_bytes())
                    .unwrap(),
            }
        })
        .setup(|app| {
            // Benutzer-Registry & Legacy-Migration beim App-Start initialisieren;
            // KEIN automatisches Einloggen — Session startet immer unauthentifiziert.
            if let Ok(root) = storage::app_data_root(app.handle()) {
                let _ = auth::ensure_initialized(&root);
            }
            app.manage(SessionState(Mutex::new(
                BackendSession::new_unauthenticated(),
            )));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            auth_status,
            auth_login,
            auth_register,
            auth_change_password,
            auth_logout,
            user_get_avatar,
            user_set_avatar,
            user_delete_avatar,
            sim_call,
            save_autosave,
            get_autosave_info,
            load_autosave,
            list_save_slots,
            save_slot,
            load_slot,
            delete_slot,
            save_tournament_autosave,
            load_tournament_autosave,
            clear_tournament_autosave,
            dlc_status,
            dlc_import_zip,
            dlc_download_latest,
            dlc_import_local_dir,
            dlc_remove,
            dlc_pick_zip_file,
            dlc_pick_folder,
            open_external_url
        ])
        .run(tauri::generate_context!())
        .expect("Tauri-App konnte nicht gestartet werden");
}

#[cfg(test)]
mod session_tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn temp_root(prefix: &str) -> PathBuf {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "fussball_saison_session_{prefix}_{}_{n}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn unauthenticated_session_blocks_protected_operations() {
        let root = temp_root("unauth");
        let mut session = BackendSession::new_unauthenticated();
        let status = session.auth_status(&root).unwrap();
        assert!(!status.authenticated);
        assert!(status.user.is_none());
        assert!(status.has_users);

        assert!(session
            .sim_call(&root, "overview", serde_json::json!({}))
            .is_err());
        assert!(session.list_save_slots(&root).is_err());
        assert!(session.load_autosave(&root).is_err());
        assert!(session.change_password(&root, "123", "456").is_err());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn two_users_have_strictly_isolated_db_achievements_and_saves() {
        let root = temp_root("isolation");
        let mut session = BackendSession::new_unauthenticated();

        // 1. Login als admin / 123
        let admin = session.login(&root, "admin", "123").unwrap();
        assert_eq!(admin.slug, "admin");

        // 1a. Datenbank/Editor-Änderung unter admin
        session
            .sim_call(
                &root,
                "editor_add_player",
                serde_json::json!({
                    "club_name": "FC Bayern München",
                    "name": "Admin Starspieler",
                    "position": "OM",
                    "birth_date": "2001-03-14",
                    "strength": 88,
                    "market_value": 40000000,
                    "contract_until": 2030,
                    "attributes": {
                        "kind": "midfielder",
                        "pace": 85,
                        "shooting": 84,
                        "passing": 88,
                        "dribbling": 89,
                        "defending": 60,
                        "physicality": 76,
                        "skill_dribbling": 88,
                        "curve": 84,
                        "fk_accuracy": 80,
                        "long_passing": 86,
                        "ball_control": 89
                    }
                }),
            )
            .unwrap();

        // 1b. Achievement-Fortschritt unter admin
        let admin_ach = session
            .sim_call(&root, "achievements_overview", serde_json::json!({}))
            .unwrap();
        let admin_unlocked = admin_ach["unlocked_count"].as_u64().unwrap();
        assert!(
            admin_unlocked > 0,
            "Editor-Änderung sollte mindestens ein Achievement unter admin auslösen"
        );

        // 1c. Saison starten, Spieltag spielen & Spielstand + Autosave speichern unter admin
        session
            .sim_call(
                &root,
                "new_game",
                serde_json::json!({
                    "seed": 42,
                    "leagues": ["bundesliga"],
                    "competitions": []
                }),
            )
            .unwrap();
        session
            .sim_call(&root, "finish_matchday", serde_json::json!({}))
            .unwrap();
        let admin_slot = session
            .save_slot(
                &root,
                "Admin Saison".into(),
                Some("2026-12-22T20:00:00Z".into()),
            )
            .unwrap();
        session
            .save_autosave(&root, Some("2026-12-22T20:01:00Z".into()))
            .unwrap();
        assert_eq!(session.list_save_slots(&root).unwrap().len(), 1);
        let admin_unlocked_final = session
            .sim_call(&root, "achievements_overview", serde_json::json!({}))
            .unwrap()["unlocked_count"]
            .as_u64()
            .unwrap();
        assert!(admin_unlocked_final >= admin_unlocked);

        // 2. Abmelden & zweiten Benutzer spieler2 anlegen
        session.logout();
        assert!(session.list_save_slots(&root).is_err());

        let u2 = session.register(&root, "spieler2", "geheim2").unwrap();
        assert_eq!(u2.slug, "spieler2");

        // 2a. spieler2 sieht KEINE Editor-Änderungen von admin
        let u2_club = session
            .sim_call(
                &root,
                "editor_get_club",
                serde_json::json!({ "club_name": "FC Bayern München" }),
            )
            .unwrap();
        let u2_club_json = serde_json::to_string(&u2_club).unwrap();
        assert!(!u2_club_json.contains("Admin Starspieler"));

        // 2b. spieler2 hat 0 Achievements
        let u2_ach = session
            .sim_call(&root, "achievements_overview", serde_json::json!({}))
            .unwrap();
        assert_eq!(u2_ach["unlocked_count"].as_u64().unwrap(), 0);

        // 2c. spieler2 hat 0 Speicherstände & keinen Auto-Save
        assert!(session.list_save_slots(&root).unwrap().is_empty());
        assert!(session.get_autosave_info(&root).unwrap().is_none());
        assert!(session.load_slot(&root, &admin_slot.id).is_err());

        // 3. Zurück zu admin wechseln -> alle Daten von admin sind wieder vollständig da!
        session.logout();
        session.login(&root, "admin", "123").unwrap();

        let admin_club_again = session
            .sim_call(
                &root,
                "editor_get_club",
                serde_json::json!({ "club_name": "FC Bayern München" }),
            )
            .unwrap();
        assert!(serde_json::to_string(&admin_club_again)
            .unwrap()
            .contains("Admin Starspieler"));

        let admin_ach_again = session
            .sim_call(&root, "achievements_overview", serde_json::json!({}))
            .unwrap();
        assert_eq!(
            admin_ach_again["unlocked_count"].as_u64().unwrap(),
            admin_unlocked_final
        );

        let admin_slots_again = session.list_save_slots(&root).unwrap();
        assert_eq!(admin_slots_again.len(), 1);
        assert_eq!(admin_slots_again[0].name, "Admin Saison");
        let loaded = session.load_autosave(&root).unwrap().unwrap();
        assert_eq!(loaded.meta.matchday, 2);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn change_password_through_session_persists_across_relogin() {
        let root = temp_root("pw_session");
        let mut session = BackendSession::new_unauthenticated();
        session.login(&root, "admin", "123").unwrap();

        assert!(session.change_password(&root, "falsch", "neu456").is_err());
        session.change_password(&root, "123", "neu456").unwrap();

        session.logout();
        assert!(session.login(&root, "admin", "123").is_err());
        let user = session.login(&root, "admin", "neu456").unwrap();
        assert_eq!(user.slug, "admin");

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn user_avatars_are_isolated_and_persist_across_relogin() {
        let root = temp_root("avatar_session");
        let mut session = BackendSession::new_unauthenticated();
        assert!(session.get_user_avatar(&root).is_err());

        session.login(&root, "admin", "123").unwrap();
        assert_eq!(session.get_user_avatar(&root).unwrap(), None);

        let sample = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+X2dIAAAAASUVORK5CYII=";
        session.set_user_avatar(&root, sample).unwrap();
        assert_eq!(
            session.get_user_avatar(&root).unwrap().as_deref(),
            Some(sample)
        );

        session.logout();
        session.register(&root, "spieler2", "geheim2").unwrap();
        assert_eq!(session.get_user_avatar(&root).unwrap(), None);

        session.logout();
        session.login(&root, "admin", "123").unwrap();
        assert_eq!(
            session.get_user_avatar(&root).unwrap().as_deref(),
            Some(sample)
        );

        session.delete_user_avatar(&root).unwrap();
        assert_eq!(session.get_user_avatar(&root).unwrap(), None);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn changed_admin_password_and_new_user_survive_fresh_session_and_simulated_version_upgrade() {
        let root = temp_root("cross_version_persist");
        let sample_avatar = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+X2dIAAAAASUVORK5CYII=";

        // Version A: admin ändert Passwort (123 -> meinGeheim99), setzt Avatar und legt spieler2 an
        {
            let mut session = BackendSession::new_unauthenticated();
            session.login(&root, "admin", "123").unwrap();
            session
                .change_password(&root, "123", "meinGeheim99")
                .unwrap();
            session.set_user_avatar(&root, sample_avatar).unwrap();
            session.logout();

            let u2 = session
                .register(&root, "spieler2", "spielerPass42")
                .unwrap();
            assert_eq!(u2.slug, "spieler2");
            session.logout();
        }

        // Simulierter App-Neustart / Versionswechsel auf demselben Gerät (gleiches app_data_dir)
        let reg_after_upgrade = auth::ensure_initialized(&root).unwrap();
        assert_eq!(reg_after_upgrade.users.len(), 2);

        let mut next_version_session = BackendSession::new_unauthenticated();
        let st = next_version_session.auth_status(&root).unwrap();
        assert!(!st.authenticated);
        assert!(st.has_users);

        // Standardpasswort 123 darf NICHT mehr funktionieren!
        assert!(next_version_session.login(&root, "admin", "123").is_err());

        // Geändertes Admin-Passwort + Avatar bleiben erhalten
        let admin = next_version_session
            .login(&root, "admin", "meinGeheim99")
            .unwrap();
        assert_eq!(admin.slug, "admin");
        assert_eq!(
            next_version_session
                .get_user_avatar(&root)
                .unwrap()
                .as_deref(),
            Some(sample_avatar)
        );
        next_version_session.logout();

        // Neu angelegter Benutzer spieler2 bleibt ebenfalls erhalten
        let u2 = next_version_session
            .login(&root, "spieler2", "spielerPass42")
            .unwrap();
        assert_eq!(u2.slug, "spieler2");

        let _ = fs::remove_dir_all(&root);
    }
}
