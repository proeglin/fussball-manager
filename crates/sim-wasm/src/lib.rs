use sim_core::achievements::AchievementProfile;
use sim_core::editor::CustomDatabase;
use sim_core::tournaments::TournamentState;
use sim_core::{api, GameState};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static STATE: RefCell<GameState> = RefCell::new(GameState::new_embedded(1));
    static CUSTOM_DB: RefCell<CustomDatabase> = RefCell::new(CustomDatabase::default());
    static TOURNAMENT: RefCell<Option<TournamentState>> = const { RefCell::new(None) };
    static ACHIEVEMENTS: RefCell<AchievementProfile> = RefCell::new(AchievementProfile::default());
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(
    inline_js = "export function current_iso_timestamp() { return new Date().toISOString(); }"
)]
extern "C" {
    fn current_iso_timestamp() -> String;
}

#[cfg(not(target_arch = "wasm32"))]
fn current_iso_timestamp() -> String {
    "1970-01-01T00:00:00Z".to_string()
}

/// Setzt den kompletten In-Memory-WASM-Zustand (Saison, Custom-DB, Turnier, Achievements)
/// beim Login, Logout oder Benutzerwechsel sauber zurück.
#[wasm_bindgen]
pub fn reset_session() {
    CUSTOM_DB.with(|db| *db.borrow_mut() = CustomDatabase::default());
    STATE.with(|s| *s.borrow_mut() = GameState::new_embedded(1));
    TOURNAMENT.with(|t| *t.borrow_mut() = None);
    ACHIEVEMENTS.with(|a| *a.borrow_mut() = AchievementProfile::default());
}

/// Hasht ein Passwort per PBKDF2-HMAC-SHA256 mit übergebenem Hex-Salt (funktioniert auch ohne `crypto.subtle`).
#[wasm_bindgen]
pub fn auth_hash_password(
    password: &str,
    salt_hex: &str,
    iterations: u32,
) -> Result<String, JsValue> {
    sim_core::password::hash_password_with_hex_salt(password, salt_hex, iterations)
        .map_err(|e| JsValue::from_str(&e))
}

/// Prüft ein Passwort in konstanter Zeit gegen einen `pbkdf2-sha256$...`-Hash.
#[wasm_bindgen]
pub fn auth_verify_password(password: &str, encoded_hash: &str) -> bool {
    sim_core::password::verify_password(password, encoded_hash)
}

/// Gleiche Schnittstelle wie der Tauri-Command `sim_call`: Befehl + JSON-Argumente -> JSON.
#[wasm_bindgen]
pub fn call(cmd: &str, args_json: &str) -> Result<String, JsValue> {
    let now_iso = current_iso_timestamp();
    if api::is_achievement_cmd(cmd) {
        return ACHIEVEMENTS
            .with(|a| {
                api::dispatch_achievements_json(&mut a.borrow_mut(), cmd, args_json, &now_iso)
            })
            .map_err(|e| JsValue::from_str(&e));
    }
    if api::is_tournament_cmd(cmd) {
        return TOURNAMENT
            .with(|t| {
                let mut t_ref = t.borrow_mut();
                let prev_played = t_ref
                    .as_ref()
                    .map(|st| st.matches.iter().filter(|m| m.played).count())
                    .unwrap_or(0);
                let prev_finished = t_ref.as_ref().map(|st| st.finished).unwrap_or(false);
                let out = api::dispatch_tournament_json(&mut t_ref, cmd, args_json)?;
                ACHIEVEMENTS.with(|a| {
                    api::record_tournament_command_hook(
                        &mut a.borrow_mut(),
                        prev_played,
                        prev_finished,
                        t_ref.as_ref(),
                        cmd,
                        &now_iso,
                    );
                });
                Ok::<String, String>(out)
            })
            .map_err(|e| JsValue::from_str(&e));
    }
    STATE
        .with(|s| {
            CUSTOM_DB.with(|db| {
                ACHIEVEMENTS.with(|ach| {
                    api::dispatch_json_with_db_and_achievements(
                        &mut s.borrow_mut(),
                        &mut db.borrow_mut(),
                        &mut ach.borrow_mut(),
                        cmd,
                        args_json,
                        &now_iso,
                    )
                })
            })
        })
        .map_err(|e| JsValue::from_str(&e))
}
