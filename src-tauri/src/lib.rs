mod storage;

use sim_core::achievements::AchievementProfile;
use sim_core::editor::CustomDatabase;
use sim_core::tournaments::TournamentState;
use sim_core::{api, GameState};
use std::sync::Mutex;
use storage::{LoadedSave, SaveSlotInfo};
use tauri::{AppHandle, Manager, State};

struct Game(Mutex<GameState>);
struct CustomDb(Mutex<CustomDatabase>);
struct Tournament(Mutex<Option<TournamentState>>);
struct Achievements(Mutex<AchievementProfile>);

fn is_tournament_mutation(cmd: &str) -> bool {
    matches!(
        cmd,
        "tournament_start"
            | "tournament_set_result"
            | "tournament_simulate_match"
            | "tournament_simulate_round"
            | "tournament_import_json"
    )
}

fn is_custom_db_mutation(cmd: &str) -> bool {
    matches!(
        cmd,
        "editor_add_player"
            | "editor_remove_player"
            | "editor_reset_club"
            | "editor_reset_all"
            | "import_custom_db"
    )
}

/// Einziger Simulations-Command: dünner Durchlauf in `sim_core::api`.
#[tauri::command]
fn sim_call(
    app: AppHandle,
    game: State<Game>,
    custom_db: State<CustomDb>,
    tournament: State<Tournament>,
    achievements: State<Achievements>,
    cmd: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let payload = if args.is_null() {
        serde_json::json!({})
    } else {
        args
    };
    let now_iso = storage::normalize_timestamp(None);
    if api::is_achievement_cmd(&cmd) {
        let mut ach = achievements.0.lock().map_err(|e| e.to_string())?;
        let result = api::dispatch_achievements(&mut ach, &cmd, payload, &now_iso)?;
        if api::is_achievement_mutation(&cmd) {
            let path = storage::achievements_path(&app)?;
            storage::write_achievements_profile(&path, &ach)?;
        }
        return Ok(result);
    }
    if api::is_tournament_cmd(&cmd) {
        let mut t = tournament.0.lock().map_err(|e| e.to_string())?;
        let prev_played = t
            .as_ref()
            .map(|st| st.matches.iter().filter(|m| m.played).count())
            .unwrap_or(0);
        let prev_finished = t.as_ref().map(|st| st.finished).unwrap_or(false);
        let result = api::dispatch_tournament(&mut t, &cmd, payload)?;
        if is_tournament_mutation(&cmd) {
            if let Some(st) = t.as_ref() {
                let dir = storage::saves_dir(&app)?;
                storage::write_tournament_autosave(&dir, st)?;
            }
        }
        let mut ach = achievements.0.lock().map_err(|e| e.to_string())?;
        if api::record_tournament_command_hook(
            &mut ach,
            prev_played,
            prev_finished,
            t.as_ref(),
            &cmd,
            &now_iso,
        ) {
            let path = storage::achievements_path(&app)?;
            storage::write_achievements_profile(&path, &ach)?;
        }
        return Ok(result);
    }
    let mut state = game.0.lock().map_err(|e| e.to_string())?;
    let mut db = custom_db.0.lock().map_err(|e| e.to_string())?;
    let result = api::dispatch_with_db(&mut state, &mut db, &cmd, payload)?;
    if is_custom_db_mutation(&cmd) {
        let path = storage::custom_db_path(&app)?;
        storage::write_custom_db(&path, &db)?;
    }
    let mut ach = achievements.0.lock().map_err(|e| e.to_string())?;
    if api::record_game_command_hook(&mut ach, &state, &cmd, &result, &now_iso) {
        let path = storage::achievements_path(&app)?;
        storage::write_achievements_profile(&path, &ach)?;
    }
    Ok(result)
}

#[tauri::command]
fn save_tournament_autosave(app: AppHandle, tournament: State<Tournament>) -> Result<bool, String> {
    let t = tournament.0.lock().map_err(|e| e.to_string())?;
    if let Some(st) = t.as_ref() {
        let dir = storage::saves_dir(&app)?;
        storage::write_tournament_autosave(&dir, st)?;
        Ok(true)
    } else {
        Ok(false)
    }
}

#[tauri::command]
fn load_tournament_autosave(
    app: AppHandle,
    tournament: State<Tournament>,
) -> Result<Option<serde_json::Value>, String> {
    let dir = storage::saves_dir(&app)?;
    let Some(st) = storage::read_tournament_autosave(&dir)? else {
        return Ok(None);
    };
    let view = serde_json::to_value(st.view()).map_err(|e| e.to_string())?;
    let mut t = tournament.0.lock().map_err(|e| e.to_string())?;
    *t = Some(st);
    Ok(Some(view))
}

#[tauri::command]
fn clear_tournament_autosave(app: AppHandle, tournament: State<Tournament>) -> Result<(), String> {
    let dir = storage::saves_dir(&app)?;
    storage::delete_tournament_autosave(&dir)?;
    let mut t = tournament.0.lock().map_err(|e| e.to_string())?;
    *t = None;
    Ok(())
}

#[tauri::command]
fn save_autosave(
    app: AppHandle,
    game: State<Game>,
    saved_at: Option<String>,
) -> Result<SaveSlotInfo, String> {
    let dir = storage::saves_dir(&app)?;
    let state = game.0.lock().map_err(|e| e.to_string())?;
    storage::write_autosave(&dir, &state, saved_at)
}

#[tauri::command]
fn get_autosave_info(app: AppHandle) -> Result<Option<SaveSlotInfo>, String> {
    let dir = storage::saves_dir(&app)?;
    storage::read_autosave_info(&dir)
}

#[tauri::command]
fn load_autosave(app: AppHandle, game: State<Game>) -> Result<Option<LoadedSave>, String> {
    let dir = storage::saves_dir(&app)?;
    let Some(save) = storage::read_autosave_file(&dir)? else {
        return Ok(None);
    };
    let mut state = game.0.lock().map_err(|e| e.to_string())?;
    *state = save.state;
    let overview = api::dispatch(&mut state, "overview", serde_json::json!({}))?;
    Ok(Some(LoadedSave {
        overview,
        saved_at: save.saved_at,
        meta: save.meta,
    }))
}

#[tauri::command]
fn list_save_slots(app: AppHandle) -> Result<Vec<SaveSlotInfo>, String> {
    let dir = storage::saves_dir(&app)?;
    storage::list_slots_in_dir(&dir)
}

#[tauri::command]
fn save_slot(
    app: AppHandle,
    game: State<Game>,
    name: String,
    saved_at: Option<String>,
) -> Result<SaveSlotInfo, String> {
    let dir = storage::saves_dir(&app)?;
    let state = game.0.lock().map_err(|e| e.to_string())?;
    storage::write_slot_in_dir(&dir, &state, name, saved_at)
}

#[tauri::command]
fn load_slot(app: AppHandle, game: State<Game>, id: String) -> Result<LoadedSave, String> {
    let dir = storage::saves_dir(&app)?;
    let save = storage::read_slot_in_dir(&dir, &id)?;
    let mut state = game.0.lock().map_err(|e| e.to_string())?;
    *state = save.state;
    let overview = api::dispatch(&mut state, "overview", serde_json::json!({}))?;
    Ok(LoadedSave {
        overview,
        saved_at: save.saved_at,
        meta: save.meta,
    })
}

#[tauri::command]
fn delete_slot(app: AppHandle, id: String) -> Result<(), String> {
    let dir = storage::saves_dir(&app)?;
    storage::delete_slot_in_dir(&dir, &id)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let db = storage::custom_db_path(app.handle())
                .and_then(|p| storage::read_custom_db(&p))
                .unwrap_or_default();
            let initial_state = GameState::new_with_overrides(1, None, &db)
                .unwrap_or_else(|_| GameState::new_embedded(1));
            let initial_tournament = storage::saves_dir(app.handle())
                .and_then(|d| storage::read_tournament_autosave(&d))
                .unwrap_or(None);
            let initial_achievements = storage::achievements_path(app.handle())
                .and_then(|p| storage::read_achievements_profile(&p))
                .unwrap_or_default();
            app.manage(Game(Mutex::new(initial_state)));
            app.manage(CustomDb(Mutex::new(db)));
            app.manage(Tournament(Mutex::new(initial_tournament)));
            app.manage(Achievements(Mutex::new(initial_achievements)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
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
            clear_tournament_autosave
        ])
        .run(tauri::generate_context!())
        .expect("Tauri-App konnte nicht gestartet werden");
}
