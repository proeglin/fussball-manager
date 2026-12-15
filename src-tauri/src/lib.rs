use sim_core::{api, GameState};
use std::sync::Mutex;
use tauri::State;

struct Game(Mutex<GameState>);

/// Einziger Command: dünner Durchlauf in `sim_core::api`. Das Frontend kennt nur `call(cmd, args)`.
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(Game(Mutex::new(GameState::new_embedded(1))))
        .invoke_handler(tauri::generate_handler![sim_call])
        .run(tauri::generate_context!())
        .expect("Tauri-App konnte nicht gestartet werden");
}
