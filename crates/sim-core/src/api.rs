//! Dünne, transportneutrale API: `dispatch(state, "befehl", json-args) -> json`.
//! Tauri-Commands und ein späteres WASM-Binding rufen beide nur diese Funktion auf.
use crate::model::*;
use crate::state::GameState;
use crate::table;
use crate::transfer::{self, MarketFilter};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize)]
struct MatchView<'a> {
    id: MatchId,
    league_id: &'a str,
    matchday: u16,
    home_id: ClubId,
    home_name: &'a str,
    away_id: ClubId,
    away_name: &'a str,
    status: MatchStatus,
    home_goals: u8,
    away_goals: u8,
    manual: bool,
    date: Option<&'a str>,
    events: &'a [Event],
}

fn match_view<'a>(l: &'a League, m: &'a Match) -> MatchView<'a> {
    MatchView {
        id: m.id,
        league_id: &m.league_id,
        matchday: m.matchday,
        home_id: m.home,
        home_name: &l.club(m.home).unwrap().name,
        away_id: m.away,
        away_name: &l.club(m.away).unwrap().name,
        status: m.status,
        home_goals: m.home_goals,
        away_goals: m.away_goals,
        manual: m.manual,
        date: m.date.as_deref(),
        events: &m.events,
    }
}

#[derive(Deserialize)]
struct LeagueArgs {
    league_id: LeagueId,
    limit: Option<usize>,
}
#[derive(Deserialize)]
struct MatchdayArgs {
    league_id: Option<LeagueId>,
    matchday: Option<u16>,
}
#[derive(Deserialize)]
struct ClubArgs {
    club_id: ClubId,
}
#[derive(Deserialize)]
struct SubmitArgs {
    match_id: MatchId,
    events: Vec<Event>,
}
#[derive(Deserialize)]
struct TransferArgs {
    player_id: PlayerId,
    to_club_id: ClubId,
    fee: Option<u64>,
}
#[derive(Deserialize)]
struct NewGameArgs {
    seed: Option<u64>,
}
#[derive(Deserialize)]
struct ImportArgs {
    json: String,
}

fn args<T: for<'de> Deserialize<'de>>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("Ungültige Argumente: {e}"))
}

fn to_json<T: Serialize>(v: &T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

fn overview(s: &GameState) -> Value {
    json!({
        "current_matchday": s.current_matchday,
        "max_matchday": s.max_matchday(),
        "season_over": s.season_over(),
        "leagues": s.leagues.iter().map(|l| json!({
            "id": l.id, "name": l.name, "country": l.country, "tier": l.tier, "season": l.season,
            "club_count": l.clubs.len(), "matchday_count": l.matchday_count,
            "clubs": l.clubs.iter().map(|c| json!({"id": c.id, "name": c.name, "short": c.short, "budget": c.budget})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

pub fn dispatch(state: &mut GameState, cmd: &str, a: Value) -> Result<Value, String> {
    match cmd {
        "overview" => Ok(overview(state)),
        "new_game" => {
            let NewGameArgs { seed } = args(a)?;
            *state = GameState::new_embedded(seed.unwrap_or(state.seed));
            Ok(overview(state))
        }
        "export_state" => Ok(json!(
            serde_json::to_string(state).map_err(|e| e.to_string())?
        )),
        "import_state" => {
            let ImportArgs { json } = args(a)?;
            *state =
                serde_json::from_str(&json).map_err(|e| format!("Spielstand ungültig: {e}"))?;
            Ok(overview(state))
        }
        "table" => {
            let LeagueArgs { league_id, .. } = args(a)?;
            let l = state.league(&league_id).ok_or("Liga nicht gefunden")?;
            to_json(&table::compute_table(l))
        }
        "scorers" => {
            let LeagueArgs { league_id, limit } = args(a)?;
            let l = state.league(&league_id).ok_or("Liga nicht gefunden")?;
            to_json(&table::top_scorers(state, l, limit.unwrap_or(10)))
        }
        "matchday" => {
            let MatchdayArgs {
                league_id,
                matchday,
            } = args(a)?;
            let day = matchday.unwrap_or(state.current_matchday);
            let views: Vec<_> = state
                .leagues
                .iter()
                .filter(|l| league_id.as_ref().map_or(true, |id| &l.id == id))
                .flat_map(|l| {
                    l.fixtures
                        .iter()
                        .filter(|m| m.matchday == day)
                        .map(move |m| match_view(l, m))
                })
                .collect();
            to_json(&views)
        }
        "squad" => {
            let ClubArgs { club_id } = args(a)?;
            let (l, c) = state.find_club(club_id).ok_or("Verein nicht gefunden")?;
            Ok(
                json!({"club": {"id": c.id, "name": c.name, "short": c.short, "budget": c.budget, "league_id": l.id}, "players": c.players}),
            )
        }
        "submit_match" => {
            let SubmitArgs { match_id, events } = args(a)?;
            let (h, g) = state.submit_match(match_id, events)?;
            Ok(json!({"home_goals": h, "away_goals": g}))
        }
        "finish_matchday" => to_json(&state.finish_matchday()?),
        "market_search" => {
            let f: MarketFilter = args(a)?;
            to_json(&transfer::search_market(state, &f))
        }
        "transfer" => {
            let TransferArgs {
                player_id,
                to_club_id,
                fee,
            } = args(a)?;
            to_json(&transfer::transfer(state, player_id, to_club_id, fee)?)
        }
        "transfers" => to_json(&state.transfers),
        other => Err(format!("Unbekannter Befehl '{other}'")),
    }
}

/// Convenience für String-Transporte (WASM, Tauri): JSON rein, JSON raus.
pub fn dispatch_json(state: &mut GameState, cmd: &str, args_json: &str) -> Result<String, String> {
    let a: Value = if args_json.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(args_json).map_err(|e| e.to_string())?
    };
    let a = if a.is_null() { json!({}) } else { a };
    dispatch(state, cmd, a).map(|v| v.to_string())
}
