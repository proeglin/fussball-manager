//! sim-core: reiner Simulationskern ohne Tauri-/Filesystem-/Thread-Abhängigkeit (WASM-tauglich).
pub mod achievements;
pub mod api;
pub mod competition;
pub mod data;
pub mod development;
pub mod editor;
pub mod finances;
pub mod model;
pub mod password;
pub mod rng;
pub mod save;
pub mod schedule;
pub mod season;
pub mod sim;
pub mod state;
pub mod stats;
pub mod table;
pub mod tournaments;
pub mod transfer;

pub use model::*;
pub use state::GameState;
