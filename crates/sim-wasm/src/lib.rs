use sim_core::editor::CustomDatabase;
use sim_core::{api, GameState};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static STATE: RefCell<GameState> = RefCell::new(GameState::new_embedded(1));
    static CUSTOM_DB: RefCell<CustomDatabase> = RefCell::new(CustomDatabase::default());
}

/// Gleiche Schnittstelle wie der Tauri-Command `sim_call`: Befehl + JSON-Argumente -> JSON.
#[wasm_bindgen]
pub fn call(cmd: &str, args_json: &str) -> Result<String, JsValue> {
    STATE
        .with(|s| {
            CUSTOM_DB.with(|db| {
                api::dispatch_json_with_db(
                    &mut s.borrow_mut(),
                    &mut db.borrow_mut(),
                    cmd,
                    args_json,
                )
            })
        })
        .map_err(|e| JsValue::from_str(&e))
}
