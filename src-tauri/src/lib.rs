mod storage;

use sim_core::{api, GameState};
use std::sync::Mutex;
use storage::{LoadedSave, SaveSlotInfo};
use tauri::{AppHandle, State};

struct Game(Mutex<GameState>);

/// Einziger Simulations-Command: dünner Durchlauf in `sim_core::api`.
#[tauri::command]
fn sim_call(
    game: State<Game>,
    cmd: String,
    args: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let mut state = game.0.lock().map_err(|e| e.to_string())?;
    api::dispatch(
        &mut state,
        &cmd,
        if args.is_null() {
            serde_json::json!({})
        } else {
            args
        },
    )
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
        .manage(Game(Mutex::new(GameState::new_embedded(1))))
        .invoke_handler(tauri::generate_handler![
            sim_call,
            save_autosave,
            get_autosave_info,
            load_autosave,
            list_save_slots,
            save_slot,
            load_slot,
            delete_slot
        ])
        .run(tauri::generate_context!())
        .expect("Tauri-App konnte nicht gestartet werden");
}
