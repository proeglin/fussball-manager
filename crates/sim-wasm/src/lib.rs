use sim_core::{api, GameState};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static STATE: RefCell<GameState> = RefCell::new(GameState::new_embedded(1));
}

/// Gleiche Schnittstelle wie der Tauri-Command `sim_call`: Befehl + JSON-Argumente -> JSON.
#[wasm_bindgen]
pub fn call(cmd: &str, args_json: &str) -> Result<String, JsValue> {
    STATE
        .with(|s| api::dispatch_json(&mut s.borrow_mut(), cmd, args_json))
        .map_err(|e| JsValue::from_str(&e))
}
