//! Dünne, transportneutrale API: `dispatch(state, "befehl", json-args) -> json`.
//! Tauri-Commands und ein späteres WASM-Binding rufen beide nur diese Funktion auf.
use crate::achievements::{self, AchievementEvent, AchievementProfile};
use crate::editor::{self, CustomDatabase, EditPlayerInput, NewPlayerInput};
use crate::model::*;
use crate::save;
use crate::sim;
use crate::state::GameState;
use crate::stats;
use crate::table;
use crate::tournaments::{self, TournamentState};
use crate::transfer::{self, MarketFilter};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Serialize)]
struct LineupRatingsView {
    gk: f64,
    def: f64,
    mid: f64,
    att: f64,
    overall: f64,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn ratings_view(r: sim::LineupRatings) -> LineupRatingsView {
    LineupRatingsView {
        gk: round1(r.gk),
        def: round1(r.def),
        mid: round1(r.mid),
        att: round1(r.att),
        overall: round1(r.overall()),
    }
}

fn group_code(g: PositionGroup) -> &'static str {
    match g {
        PositionGroup::Torwart => "TW",
        PositionGroup::Verteidigung => "ABW",
        PositionGroup::Mittelfeld => "MF",
        PositionGroup::Sturm => "ST_GRP",
    }
}

#[derive(Serialize)]
struct FormationSlotView {
    index: usize,
    label: &'static str,
    group: &'static str,
    preferred: Vec<Position>,
    secondary: Vec<Position>,
}

fn formation_slots_view(f: Formation) -> Vec<FormationSlotView> {
    f.slots()
        .iter()
        .enumerate()
        .map(|(index, s)| FormationSlotView {
            index,
            label: s.label,
            group: group_code(s.group),
            preferred: s.preferred.to_vec(),
            secondary: s.secondary.to_vec(),
        })
        .collect()
}

#[derive(Serialize)]
struct SideLineupOptionsView<'a> {
    club_id: ClubId,
    club_name: String,
    is_custom: bool,
    formation: Formation,
    starter_ids: Vec<PlayerId>,
    slots: Vec<FormationSlotView>,
    ratings: LineupRatingsView,
    suggestions: BTreeMap<String, Vec<PlayerId>>,
    formation_slots: BTreeMap<String, Vec<FormationSlotView>>,
    players: &'a [Player],
}

#[derive(Serialize)]
struct MatchLineupOptionsView<'a> {
    match_id: MatchId,
    status: MatchStatus,
    home: SideLineupOptionsView<'a>,
    away: SideLineupOptionsView<'a>,
}

#[derive(Serialize)]
struct MatchReportStarter {
    slot_label: &'static str,
    group: &'static str,
    player_id: PlayerId,
    name: String,
    position: Position,
    overall: u8,
    api_id: Option<String>,
    fit: PositionFit,
}

#[derive(Serialize)]
struct MatchReportLineupView {
    formation: Formation,
    ratings: LineupRatingsView,
    starters: Vec<MatchReportStarter>,
}

#[derive(Serialize)]
struct MatchView<'a> {
    id: MatchId,
    league_id: &'a str,
    /// Liga: Spieltag; Wettbewerb: Rundennummer.
    matchday: u16,
    step: u16,
    round_name: Option<String>,
    knockout: bool,
    home_id: ClubId,
    home_name: String,
    away_id: ClubId,
    away_name: String,
    status: MatchStatus,
    home_goals: u8,
    away_goals: u8,
    winner_id: Option<ClubId>,
    manual: bool,
    date: Option<&'a str>,
    events: &'a [Event],
    stats: Option<&'a MatchStats>,
    #[serde(skip_serializing_if = "Option::is_none")]
    home_lineup: Option<&'a MatchLineup>,
    #[serde(skip_serializing_if = "Option::is_none")]
    away_lineup: Option<&'a MatchLineup>,
    /// Tore aus dem Hinspiel (bei zweibeiniger Relegation, aus Sicht von Heim/Gast im Rückspiel).
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_home_goals: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_away_goals: Option<u8>,
}

#[derive(Serialize)]
struct MatchReportEvent {
    minute: u8,
    club_id: ClubId,
    club_name: String,
    #[serde(flatten)]
    kind: EventKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    scorer_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assist_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    player_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    player_out_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    player_in_name: Option<String>,
}

#[derive(Serialize)]
struct MatchReportView<'a> {
    id: MatchId,
    league_id: &'a str,
    competition_name: String,
    matchday: u16,
    step: u16,
    round_name: Option<String>,
    knockout: bool,
    home_id: ClubId,
    home_name: String,
    away_id: ClubId,
    away_name: String,
    status: MatchStatus,
    home_goals: u8,
    away_goals: u8,
    winner_id: Option<ClubId>,
    manual: bool,
    date: Option<&'a str>,
    stats: Option<&'a MatchStats>,
    #[serde(skip_serializing_if = "Option::is_none")]
    home_lineup: Option<MatchReportLineupView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    away_lineup: Option<MatchReportLineupView>,
    events: Vec<MatchReportEvent>,
}

#[derive(Serialize)]
struct LiveSimMatchView<'a> {
    id: MatchId,
    league_id: &'a str,
    competition_name: String,
    matchday: u16,
    step: u16,
    round_name: Option<String>,
    knockout: bool,
    home_id: ClubId,
    home_name: String,
    away_id: ClubId,
    away_name: String,
    status: MatchStatus,
    home_goals: u8,
    away_goals: u8,
    winner_id: Option<ClubId>,
    manual: bool,
    date: Option<&'a str>,
    stats: Option<&'a MatchStats>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_home_goals: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_away_goals: Option<u8>,
    events: Vec<MatchReportEvent>,
}

#[derive(Serialize)]
struct StepResultsView<'a> {
    step: u16,
    step_label: String,
    date: Option<&'a str>,
    matches: Vec<LiveSimMatchView<'a>>,
}

fn match_view<'a>(s: &GameState, m: &'a Match) -> MatchView<'a> {
    let name = |id| s.club_any(id).map_or_else(String::new, |c| c.name.clone());
    let round = s
        .competition(&m.league_id)
        .and_then(|c| c.rounds.get(m.matchday as usize - 1));
    let postseason_tie = s.postseason_tie(&m.league_id);
    let round_name = round
        .map(|r| r.name.clone())
        .or_else(|| postseason_tie.map(|t| t.round_name(m.matchday).to_string()));
    let knockout = round
        .map(|r| r.phase == RoundPhase::Knockout)
        .or_else(|| {
            postseason_tie.map(|t| match t.kind {
                PostseasonKind::PromotionPlayoffs => true,
                PostseasonKind::RelegationTwoLegged => m.matchday == 2,
            })
        })
        .unwrap_or(false);
    let (prior_home_goals, prior_away_goals) = postseason_tie
        .and_then(|t| t.prior_leg_goals_for(m))
        .map_or((None, None), |(h, a)| (Some(h), Some(a)));
    MatchView {
        id: m.id,
        league_id: &m.league_id,
        matchday: m.matchday,
        step: m.step,
        round_name,
        knockout,
        home_id: m.home,
        home_name: name(m.home),
        away_id: m.away,
        away_name: name(m.away),
        status: m.status,
        home_goals: m.home_goals,
        away_goals: m.away_goals,
        winner_id: m.winner,
        manual: m.manual,
        date: m.date.as_deref(),
        events: &m.events,
        stats: m.stats.as_ref(),
        home_lineup: m.home_lineup.as_ref(),
        away_lineup: m.away_lineup.as_ref(),
        prior_home_goals,
        prior_away_goals,
    }
}

fn build_report_lineup(s: &GameState, club_id: ClubId, ml: &MatchLineup) -> MatchReportLineupView {
    let club = s.club_any(club_id);
    let slots = ml.formation.slots();
    let ratings = club
        .map(|c| ratings_view(sim::evaluate_lineup_ratings(c, ml)))
        .unwrap_or(LineupRatingsView {
            gk: 0.0,
            def: 0.0,
            mid: 0.0,
            att: 0.0,
            overall: 0.0,
        });
    let starters = ml
        .starter_ids
        .iter()
        .enumerate()
        .map(|(idx, &pid)| {
            let slot = slots[idx.min(slots.len() - 1)];
            let p_opt = club
                .and_then(|c| c.players.iter().find(|p| p.id == pid))
                .or_else(|| s.find_player(pid).map(|(_, p)| p));
            match p_opt {
                Some(p) => {
                    let (_, fit) = sim::slot_fit_factor(p.position, slot);
                    MatchReportStarter {
                        slot_label: slot.label,
                        group: group_code(slot.group),
                        player_id: pid,
                        name: p.name.clone(),
                        position: p.position,
                        overall: p.overall,
                        api_id: p.api_id.clone(),
                        fit,
                    }
                }
                None => MatchReportStarter {
                    slot_label: slot.label,
                    group: group_code(slot.group),
                    player_id: pid,
                    name: format!("#{pid}"),
                    position: Position::ST,
                    overall: 0,
                    api_id: None,
                    fit: PositionFit::OutOfPosition,
                },
            }
        })
        .collect();
    MatchReportLineupView {
        formation: ml.formation,
        ratings,
        starters,
    }
}

fn build_side_lineup_options<'a>(
    club: &'a Club,
    saved: Option<&MatchLineup>,
) -> SideLineupOptionsView<'a> {
    let mut suggestions = BTreeMap::new();
    let mut formation_slots = BTreeMap::new();
    for f in Formation::ALL {
        suggestions.insert(
            f.code().to_string(),
            sim::suggest_lineup(club, f).starter_ids,
        );
        formation_slots.insert(f.code().to_string(), formation_slots_view(f));
    }

    let (is_custom, active) = match saved {
        Some(ml) => (true, ml.clone()),
        None => (false, sim::suggest_lineup(club, Formation::F433)),
    };
    let ratings = ratings_view(sim::evaluate_lineup_ratings(club, &active));
    let slots = formation_slots_view(active.formation);

    SideLineupOptionsView {
        club_id: club.id,
        club_name: club.name.clone(),
        is_custom,
        formation: active.formation,
        starter_ids: active.starter_ids,
        slots,
        ratings,
        suggestions,
        formation_slots,
        players: &club.players,
    }
}

fn match_lineup_options_view<'a>(
    s: &'a GameState,
    m: &Match,
) -> Result<MatchLineupOptionsView<'a>, String> {
    let home_club = s.club_any(m.home).ok_or("Heimverein nicht gefunden")?;
    let away_club = s.club_any(m.away).ok_or("Gastverein nicht gefunden")?;
    Ok(MatchLineupOptionsView {
        match_id: m.id,
        status: m.status,
        home: build_side_lineup_options(home_club, m.home_lineup.as_ref()),
        away: build_side_lineup_options(away_club, m.away_lineup.as_ref()),
    })
}

fn build_report_events(s: &GameState, events: &[Event]) -> Vec<MatchReportEvent> {
    let club_name = |id| s.club_any(id).map_or_else(String::new, |c| c.name.clone());
    let player_name = |id| {
        s.find_player(id)
            .map_or_else(|| format!("#{id}"), |(_, p)| p.name.clone())
    };
    events
        .iter()
        .map(|e| {
            let (mut sn, mut an, mut pn, mut out_n, mut in_n) = (None, None, None, None, None);
            match &e.kind {
                EventKind::Goal { scorer, assist, .. } => {
                    sn = Some(player_name(*scorer));
                    an = assist.map(player_name);
                }
                EventKind::YellowCard { player }
                | EventKind::RedCard { player }
                | EventKind::Injury { player, .. }
                | EventKind::PenaltyMissed { player } => {
                    pn = Some(player_name(*player));
                }
                EventKind::Substitution {
                    player_out,
                    player_in,
                } => {
                    out_n = Some(player_name(*player_out));
                    in_n = Some(player_name(*player_in));
                }
            }
            MatchReportEvent {
                minute: e.minute,
                club_id: e.club_id,
                club_name: club_name(e.club_id),
                kind: e.kind.clone(),
                scorer_name: sn,
                assist_name: an,
                player_name: pn,
                player_out_name: out_n,
                player_in_name: in_n,
            }
        })
        .collect()
}

fn live_sim_match_view<'a>(s: &GameState, m: &'a Match) -> LiveSimMatchView<'a> {
    let club_name = |id| s.club_any(id).map_or_else(String::new, |c| c.name.clone());
    let round = s
        .competition(&m.league_id)
        .and_then(|c| c.rounds.get(m.matchday as usize - 1));
    let postseason_tie = s.postseason_tie(&m.league_id);
    let competition_name = s
        .league(&m.league_id)
        .map(|l| l.name.clone())
        .or_else(|| s.competition(&m.league_id).map(|c| c.name.clone()))
        .or_else(|| postseason_tie.map(|t| t.name.clone()))
        .unwrap_or_else(|| m.league_id.clone());
    let round_name = round
        .map(|r| r.name.clone())
        .or_else(|| postseason_tie.map(|t| t.round_name(m.matchday).to_string()));
    let knockout = round
        .map(|r| r.phase == RoundPhase::Knockout)
        .or_else(|| {
            postseason_tie.map(|t| match t.kind {
                PostseasonKind::PromotionPlayoffs => true,
                PostseasonKind::RelegationTwoLegged => m.matchday == 2,
            })
        })
        .unwrap_or(false);
    let (prior_home_goals, prior_away_goals) = postseason_tie
        .and_then(|t| t.prior_leg_goals_for(m))
        .map_or((None, None), |(h, a)| (Some(h), Some(a)));

    LiveSimMatchView {
        id: m.id,
        league_id: &m.league_id,
        competition_name,
        matchday: m.matchday,
        step: m.step,
        round_name,
        knockout,
        home_id: m.home,
        home_name: club_name(m.home),
        away_id: m.away,
        away_name: club_name(m.away),
        status: m.status,
        home_goals: m.home_goals,
        away_goals: m.away_goals,
        winner_id: m.winner,
        manual: m.manual,
        date: m.date.as_deref(),
        stats: m.stats.as_ref(),
        prior_home_goals,
        prior_away_goals,
        events: build_report_events(s, &m.events),
    }
}

fn step_results_view<'a>(s: &'a GameState, step: u16) -> StepResultsView<'a> {
    let step_info = step
        .checked_sub(1)
        .and_then(|idx| s.calendar.get(idx as usize));
    let step_label = step_info
        .map(|st| st.label.clone())
        .unwrap_or_else(|| format!("{step}. Spieltag"));
    let date = step_info.and_then(|st| st.date.as_deref());
    let matches = all_fixtures(s, None)
        .filter(|m| m.step == step)
        .map(|m| live_sim_match_view(s, m))
        .collect();
    StepResultsView {
        step,
        step_label,
        date,
        matches,
    }
}

fn match_report_view<'a>(s: &GameState, m: &'a Match) -> MatchReportView<'a> {
    let club_name = |id| s.club_any(id).map_or_else(String::new, |c| c.name.clone());
    let round = s
        .competition(&m.league_id)
        .and_then(|c| c.rounds.get(m.matchday as usize - 1));
    let postseason_tie = s.postseason_tie(&m.league_id);
    let competition_name = s
        .league(&m.league_id)
        .map(|l| l.name.clone())
        .or_else(|| s.competition(&m.league_id).map(|c| c.name.clone()))
        .or_else(|| postseason_tie.map(|t| t.name.clone()))
        .unwrap_or_else(|| m.league_id.clone());
    let round_name = round
        .map(|r| r.name.clone())
        .or_else(|| postseason_tie.map(|t| t.round_name(m.matchday).to_string()));
    let knockout = round
        .map(|r| r.phase == RoundPhase::Knockout)
        .or_else(|| {
            postseason_tie.map(|t| match t.kind {
                PostseasonKind::PromotionPlayoffs => true,
                PostseasonKind::RelegationTwoLegged => m.matchday == 2,
            })
        })
        .unwrap_or(false);

    let events = build_report_events(s, &m.events);

    MatchReportView {
        id: m.id,
        league_id: &m.league_id,
        competition_name,
        matchday: m.matchday,
        step: m.step,
        round_name,
        knockout,
        home_id: m.home,
        home_name: club_name(m.home),
        away_id: m.away,
        away_name: club_name(m.away),
        status: m.status,
        home_goals: m.home_goals,
        away_goals: m.away_goals,
        winner_id: m.winner,
        manual: m.manual,
        date: m.date.as_deref(),
        stats: m.stats.as_ref(),
        home_lineup: m
            .home_lineup
            .as_ref()
            .map(|ml| build_report_lineup(s, m.home, ml)),
        away_lineup: m
            .away_lineup
            .as_ref()
            .map(|ml| build_report_lineup(s, m.away, ml)),
        events,
    }
}

/// Alle Spiele (Ligen, Wettbewerbe und Postseason), optional auf eine ID eingeschränkt.
fn all_fixtures<'a>(s: &'a GameState, id: Option<&'a str>) -> impl Iterator<Item = &'a Match> {
    s.leagues
        .iter()
        .flat_map(|l| l.fixtures.iter())
        .chain(s.competitions.iter().flat_map(|c| c.fixtures.iter()))
        .chain(s.postseason.iter().flat_map(|t| t.fixtures.iter()))
        .filter(move |m| id.map_or(true, |i| m.league_id == i))
}
#[derive(Deserialize)]
struct LeagueArgs {
    league_id: LeagueId,
    limit: Option<usize>,
    #[serde(default)]
    max_matchday: Option<u16>,
}
#[derive(Deserialize)]
struct MatchdayArgs {
    league_id: Option<String>,
    matchday: Option<u16>,
}
#[derive(Deserialize)]
struct ClubArgs {
    club_id: ClubId,
}
#[derive(Deserialize)]
struct MatchReportArgs {
    match_id: MatchId,
}
#[derive(Deserialize)]
struct StepResultsArgs {
    step: Option<u16>,
}
#[derive(Deserialize)]
struct SetLineupArgs {
    match_id: MatchId,
    side: String,
    formation: Formation,
    starter_ids: Vec<PlayerId>,
}
#[derive(Deserialize)]
struct ClearLineupArgs {
    match_id: MatchId,
    side: String,
}

fn parse_side_is_home(side: &str) -> Result<bool, String> {
    match side.trim().to_ascii_lowercase().as_str() {
        "home" | "heim" => Ok(true),
        "away" | "gast" => Ok(false),
        other => Err(format!(
            "Ungültige Seite '{other}' (erwartet 'home' oder 'away')"
        )),
    }
}
#[derive(Deserialize)]
struct StatsCenterArgs {
    #[serde(default)]
    competition_id: Option<String>,
}
#[derive(Deserialize)]
struct SubmitArgs {
    match_id: MatchId,
    events: Vec<Event>,
    /// Sieger bei K.o.-Remis (optional, sonst automatisch).
    winner_id: Option<ClubId>,
}
#[derive(Deserialize)]
struct IdArgs {
    id: String,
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
    /// Gewählte Ligen/Wettbewerbe; ohne Angabe sind alle aktiv.
    leagues: Option<Vec<String>>,
    competitions: Option<Vec<String>>,
}
#[derive(Deserialize)]
struct ImportArgs {
    json: String,
}
#[derive(Deserialize)]
struct ExportSaveArgs {
    name: Option<String>,
    saved_at: Option<String>,
}
#[derive(Deserialize)]
struct EditorListClubsArgs {
    #[serde(default)]
    query: Option<String>,
    #[serde(default)]
    league: Option<String>,
}
#[derive(Deserialize)]
struct EditorClubArgs {
    club_name: String,
}
#[derive(Deserialize)]
struct EditorAddPlayerArgs {
    club_name: String,
    #[serde(flatten)]
    input: NewPlayerInput,
}
#[derive(Deserialize)]
struct EditorEditPlayerArgs {
    club_name: String,
    player_key: String,
    #[serde(flatten)]
    input: EditPlayerInput,
}
#[derive(Deserialize)]
struct EditorRemovePlayerArgs {
    club_name: String,
    player_key: String,
}

fn args<T: for<'de> Deserialize<'de>>(v: Value) -> Result<T, String> {
    serde_json::from_value(v).map_err(|e| format!("Ungültige Argumente: {e}"))
}

fn to_json<T: Serialize>(v: &T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

fn overview(s: &GameState) -> Value {
    let mut ordered_competitions: Vec<_> = s.competitions.iter().collect();
    ordered_competitions.sort_by(|a, b| {
        crate::competition::cup_order_index(&a.id)
            .cmp(&crate::competition::cup_order_index(&b.id))
            .then_with(|| a.name.cmp(&b.name))
    });
    json!({
        "current_matchday": s.current_matchday,
        "max_matchday": s.max_matchday(),
        "season_over": s.season_over(),
        "season_finished": s.season_over(),
        "season_year": s.season_year,
        "season_label": s.season_label(),
        "next_season_label": s.next_season_label(),
        "season_history_count": s.season_history.len(),
        "winter_update_done": s.winter_update_done,
        "winter_trigger_step": crate::development::winter_trigger_step(s),
        "last_development_report": s.last_development_report.as_ref().map(|r| json!({
            "id": r.id,
            "phase": r.phase,
            "phase_label": r.phase_label,
            "season_label": r.season_label,
            "improved_count": r.improved_count,
            "declined_count": r.declined_count,
            "unchanged_count": r.unchanged_count,
        })),
        "selection": s.selection,
        "current_step": s.current_step().map(|st| json!({"label": st.label, "date": st.date, "league_day": st.league_day})),
        "calendar": s.calendar.iter().map(|st| json!({"label": st.label, "date": st.date, "league_day": st.league_day})).collect::<Vec<_>>(),
        "leagues": s.leagues.iter().map(|l| json!({
            "id": l.id, "name": l.name, "country": l.country, "tier": l.tier, "season": l.season,
            "club_count": l.clubs.len(), "matchday_count": l.matchday_count,
            "clubs": l.clubs.iter().map(|c| json!({"id": c.id, "name": c.name, "short": c.short, "budget": c.budget, "squad_size": c.players.len()})).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "external_clubs": s.external_clubs.iter().map(|c| json!({"id": c.id, "name": c.name, "short": c.short, "budget": c.budget, "squad_size": c.players.len(), "league_id": c.league_id})).collect::<Vec<_>>(),
        "competitions": ordered_competitions.into_iter().map(|c| json!({
            "id": c.id, "name": c.name, "country": c.country, "season": c.season,
            "round_count": c.rounds.len(), "has_league_phase": c.qualify > 0,
            "champion_id": c.champion(),
            "champion_name": c.champion().and_then(|id| s.club_any(id)).map(|c| c.name.clone()),
        })).collect::<Vec<_>>(),
        "postseason": s.postseason.iter().map(|t| json!({
            "id": t.id, "name": t.name, "country": t.country, "kind": t.kind,
            "upper_league_id": t.upper_league_id, "lower_league_id": t.lower_league_id,
            "round1_step": t.round1_step, "round2_step": t.round2_step,
        })).collect::<Vec<_>>(),
    })
}

fn club_names(s: &GameState) -> std::collections::HashMap<ClubId, String> {
    s.leagues
        .iter()
        .flat_map(|l| l.clubs.iter())
        .chain(s.external_clubs.iter())
        .map(|c| (c.id, c.name.clone()))
        .collect()
}

fn competition_view(s: &GameState, c: &Competition) -> Result<Value, String> {
    let rounds: Vec<Value> = c
        .rounds
        .iter()
        .map(|r| {
            let matches: Vec<_> = c
                .fixtures
                .iter()
                .filter(|m| m.matchday == r.number)
                .map(|m| match_view(s, m))
                .collect();
            json!({
                "number": r.number, "name": r.name, "date": r.date, "phase": r.phase,
                "step": r.step, "generated": r.generated,
                "byes": r.byes.iter().filter_map(|id| s.club_any(*id)).map(|c| json!({"id": c.id, "name": c.name})).collect::<Vec<_>>(),
                "matches": matches,
            })
        })
        .collect();
    let table = if c.qualify > 0 {
        to_json(&c.league_phase_table(&club_names(s)))?
    } else {
        Value::Null
    };
    Ok(json!({
        "id": c.id, "name": c.name, "country": c.country, "season": c.season,
        "qualify": c.qualify, "rounds": rounds, "league_phase_table": table,
        "champion_id": c.champion(),
        "champion_name": c.champion().and_then(|id| s.club_any(id)).map(|c| c.name.clone()),
    }))
}
pub fn dispatch(state: &mut GameState, cmd: &str, a: Value) -> Result<Value, String> {
    let mut empty_db = CustomDatabase::default();
    dispatch_with_db(state, &mut empty_db, cmd, a)
}

pub fn dispatch_with_db(
    state: &mut GameState,
    db: &mut CustomDatabase,
    cmd: &str,
    a: Value,
) -> Result<Value, String> {
    match cmd {
        "overview" => Ok(overview(state)),
        "new_game" => {
            let NewGameArgs {
                seed,
                leagues,
                competitions,
            } = args(a)?;
            let selection = match (leagues, competitions) {
                (None, None) => None,
                (l, c) => Some(Selection {
                    leagues: l.unwrap_or_default(),
                    competitions: c.unwrap_or_default(),
                }),
            };
            *state = GameState::new_with_overrides(seed.unwrap_or(state.seed), selection, db)?;
            Ok(overview(state))
        }
        "catalog" => to_json(&crate::competition::catalog(
            &crate::data::embedded_sources(),
            &crate::data::embedded_competitions(),
        )?),
        "competition" => {
            let IdArgs { id } = args(a)?;
            let c = state.competition(&id).ok_or("Wettbewerb nicht gefunden")?;
            competition_view(state, c)
        }
        "last_results" => {
            let IdArgs { id } = args(a)?;
            let last = all_fixtures(state, Some(&id))
                .filter(|m| m.status == MatchStatus::Played)
                .map(|m| m.step)
                .max();
            let views: Vec<_> = all_fixtures(state, Some(&id))
                .filter(|m| Some(m.step) == last && m.status == MatchStatus::Played)
                .map(|m| match_view(state, m))
                .collect();
            to_json(&views)
        }
        "played_rounds" => {
            let IdArgs { id } = args(a)?;
            let mut by_round: BTreeMap<(u16, u16), Vec<&Match>> = BTreeMap::new();
            for m in all_fixtures(state, Some(&id)).filter(|m| m.status == MatchStatus::Played) {
                by_round.entry((m.step, m.matchday)).or_default().push(m);
            }
            let rounds: Vec<Value> = by_round
                .into_iter()
                .map(|((step, matchday), fixtures)| {
                    let matches: Vec<_> =
                        fixtures.into_iter().map(|m| match_view(state, m)).collect();
                    let round_label = matches
                        .first()
                        .and_then(|m| m.round_name.clone())
                        .unwrap_or_else(|| format!("{matchday}. Spieltag"));
                    let date = matches.first().and_then(|m| m.date);
                    json!({
                        "step": step,
                        "matchday": matchday,
                        "round_label": round_label,
                        "date": date,
                        "matches": matches,
                    })
                })
                .collect();
            Ok(Value::Array(rounds))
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
        "export_save_json" => {
            let ExportSaveArgs { name, saved_at } = args(a)?;
            Ok(json!(save::to_save_json(state, name, saved_at)?))
        }
        "import_save_json" => {
            let ImportArgs { json } = args(a)?;
            let loaded = save::from_save_json(&json)?;
            *state = loaded.state;
            Ok(overview(state))
        }
        "save_meta" => to_json(&save::build_meta(state, None)),
        "table" => {
            let LeagueArgs {
                league_id,
                max_matchday,
                ..
            } = args(a)?;
            let l = state.league(&league_id).ok_or("Liga nicht gefunden")?;
            let rows = match max_matchday {
                Some(md) => table::compute_table_up_to_matchday(l, md),
                None => table::compute_table(l),
            };
            to_json(&rows)
        }
        "scorers" => {
            let LeagueArgs {
                league_id, limit, ..
            } = args(a)?;
            let l = state.league(&league_id).ok_or("Liga nicht gefunden")?;
            to_json(&table::top_scorers(state, l, limit.unwrap_or(10)))
        }
        "stats_center" => {
            let StatsCenterArgs { competition_id } = args(a)?;
            to_json(&stats::stats_center(state, competition_id.as_deref())?)
        }
        "matchday" => {
            let MatchdayArgs {
                league_id,
                matchday,
            } = args(a)?;
            let day = matchday.unwrap_or(state.current_matchday);
            let views: Vec<_> = all_fixtures(state, league_id.as_deref())
                .filter(|m| m.step == day)
                .map(|m| match_view(state, m))
                .collect();
            to_json(&views)
        }
        "squad" => {
            let ClubArgs { club_id } = args(a)?;
            let c = state.club_any(club_id).ok_or("Verein nicht gefunden")?;
            let sf = &c.season_finance;
            Ok(json!({
                "club": {
                    "id": c.id,
                    "name": c.name,
                    "short": c.short,
                    "budget": c.budget,
                    "league_id": c.league_id,
                    "season_finance": {
                        "match_income": sf.match_income,
                        "operating_expenses": sf.operating_expenses,
                        "season_bonus": sf.season_bonus,
                        "transfer_net": sf.transfer_net,
                        "operating_balance": sf.operating_balance(),
                        "total_balance": sf.total_balance(),
                    }
                },
                "season_year": state.season_year,
                "players": c.players
            }))
        }
        "match_report" => {
            let MatchReportArgs { match_id } = args(a)?;
            let m = all_fixtures(state, None)
                .find(|m| m.id == match_id)
                .ok_or("Spiel nicht gefunden")?;
            to_json(&match_report_view(state, m))
        }
        "match_lineup_options" => {
            let MatchReportArgs { match_id } = args(a)?;
            let m = all_fixtures(state, None)
                .find(|m| m.id == match_id)
                .ok_or("Spiel nicht gefunden")?;
            to_json(&match_lineup_options_view(state, m)?)
        }
        "set_match_lineup" => {
            let SetLineupArgs {
                match_id,
                side,
                formation,
                starter_ids,
            } = args(a)?;
            let is_home = parse_side_is_home(&side)?;
            state.set_match_lineup(match_id, is_home, formation, starter_ids)?;
            let m = all_fixtures(state, None)
                .find(|m| m.id == match_id)
                .ok_or("Spiel nicht gefunden")?;
            to_json(&match_lineup_options_view(state, m)?)
        }
        "clear_match_lineup" => {
            let ClearLineupArgs { match_id, side } = args(a)?;
            let is_home = parse_side_is_home(&side)?;
            state.clear_match_lineup(match_id, is_home)?;
            let m = all_fixtures(state, None)
                .find(|m| m.id == match_id)
                .ok_or("Spiel nicht gefunden")?;
            to_json(&match_lineup_options_view(state, m)?)
        }
        "submit_match" => {
            let SubmitArgs {
                match_id,
                events,
                winner_id,
            } = args(a)?;
            let (h, g) = state.submit_match_ext(match_id, events, winner_id)?;
            Ok(json!({"match_id": match_id, "home_goals": h, "away_goals": g}))
        }
        "finish_matchday" => to_json(&state.finish_matchday()?),
        "step_results" => {
            let StepResultsArgs { step } = args(a)?;
            let resolved_step =
                step.unwrap_or_else(|| state.current_matchday.saturating_sub(1).max(1));
            to_json(&step_results_view(state, resolved_step))
        }
        "season_summary" => to_json(&state.season_summary()?),
        "season_history" => to_json(&state.season_history),
        "development_report" => to_json(&state.last_development_report),
        "advance_season" => {
            let res = state.advance_to_next_season()?;
            Ok(json!({
                "overview": overview(state),
                "previous_season": res.previous_season,
                "new_season": res.new_season,
                "new_season_year": res.new_season_year,
                "archived_summary": res.archived_summary,
                "report": res.report,
                "development_report": res.development_report,
            }))
        }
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
        "editor_list_clubs" => {
            let EditorListClubsArgs { query, league } = args(a)?;
            to_json(&editor::list_clubs(
                db,
                query.as_deref(),
                league.as_deref(),
            )?)
        }
        "editor_get_club" => {
            let EditorClubArgs { club_name } = args(a)?;
            to_json(&editor::get_club(db, &club_name)?)
        }
        "editor_add_player" => {
            let EditorAddPlayerArgs { club_name, input } = args(a)?;
            let (mut detail, entry) = editor::add_player(db, &club_name, &input)?;
            let synced = editor::sync_add_to_state(state, &club_name, &entry);
            detail.live_synced = Some(synced);
            to_json(&detail)
        }
        "editor_edit_player" => {
            let EditorEditPlayerArgs {
                club_name,
                player_key,
                input,
            } = args(a)?;
            let (mut detail, before, after) =
                editor::edit_player(db, &club_name, &player_key, &input)?;
            let synced = editor::sync_edit_to_state(state, &club_name, &before, &after);
            detail.live_synced = Some(synced);
            to_json(&detail)
        }
        "editor_remove_player" => {
            let EditorRemovePlayerArgs {
                club_name,
                player_key,
            } = args(a)?;
            let (mut detail, removed) = editor::remove_player(db, &club_name, &player_key)?;
            let synced = editor::sync_remove_from_state(state, &club_name, &removed);
            detail.live_synced = Some(synced);
            to_json(&detail)
        }
        "editor_reset_club" => {
            let EditorClubArgs { club_name } = args(a)?;
            to_json(&editor::reset_club(db, &club_name)?)
        }
        "editor_reset_all" => {
            editor::reset_all(db);
            Ok(json!({ "ok": true }))
        }
        "export_custom_db" => Ok(json!(db.to_json()?)),
        "import_custom_db" => {
            let ImportArgs { json } = args(a)?;
            *db = CustomDatabase::from_json(&json)?;
            Ok(json!({ "ok": true, "modified_clubs": db.clubs.len() }))
        }
        other => Err(format!("Unbekannter Befehl '{other}'")),
    }
}

/// Convenience für String-Transporte (WASM, Tauri): JSON rein, JSON raus.
pub fn dispatch_json(state: &mut GameState, cmd: &str, args_json: &str) -> Result<String, String> {
    let mut empty_db = CustomDatabase::default();
    dispatch_json_with_db(state, &mut empty_db, cmd, args_json)
}

pub fn dispatch_json_with_db(
    state: &mut GameState,
    db: &mut CustomDatabase,
    cmd: &str,
    args_json: &str,
) -> Result<String, String> {
    let a: Value = if args_json.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(args_json).map_err(|e| e.to_string())?
    };
    let a = if a.is_null() { json!({}) } else { a };
    dispatch_with_db(state, db, cmd, a).map(|v| v.to_string())
}

pub fn dispatch_json_with_db_and_achievements(
    state: &mut GameState,
    db: &mut CustomDatabase,
    profile: &mut AchievementProfile,
    cmd: &str,
    args_json: &str,
    now_iso: &str,
) -> Result<String, String> {
    let a: Value = if args_json.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(args_json).map_err(|e| e.to_string())?
    };
    let a = if a.is_null() { json!({}) } else { a };
    let res = dispatch_with_db(state, db, cmd, a)?;
    record_game_command_hook(profile, state, cmd, &res, now_iso);
    Ok(res.to_string())
}

#[derive(Deserialize)]
struct TournamentStartArgs {
    id: String,
    seed: Option<u64>,
}

#[derive(Deserialize)]
struct TournamentSetResultArgs {
    match_id: u32,
    home_goals: u8,
    away_goals: u8,
    penalty_winner: Option<String>,
}

#[derive(Deserialize)]
struct TournamentMatchArgs {
    match_id: u32,
}

#[derive(Deserialize)]
struct TournamentRoundArgs {
    round: Option<u8>,
}

#[derive(Deserialize)]
struct TournamentTeamSquadArgs {
    tournament_id: Option<String>,
    team_code: Option<String>,
    team_name: Option<String>,
}

/// Prüft, ob ein API-Befehl zur eigenständigen Turnier-Engine gehört (berührt `GameState` niemals).
pub fn is_tournament_cmd(cmd: &str) -> bool {
    matches!(
        cmd,
        "tournament_list"
            | "tournament_start"
            | "tournament_state"
            | "tournament_set_result"
            | "tournament_submit_match"
            | "tournament_match_lineup_options"
            | "tournament_set_lineup"
            | "tournament_clear_lineup"
            | "tournament_simulate_match"
            | "tournament_simulate_round"
            | "tournament_export_json"
            | "tournament_import_json"
            | "tournament_team_squad"
    )
}

fn tournament_lineup_options_json(st: &TournamentState, match_id: u32) -> Result<Value, String> {
    let (m, home_club, away_club) = st.match_clubs(match_id)?;
    let view = MatchLineupOptionsView {
        match_id: m.id,
        status: if m.played {
            MatchStatus::Played
        } else {
            MatchStatus::Scheduled
        },
        home: build_side_lineup_options(&home_club, m.home_lineup.as_ref()),
        away: build_side_lineup_options(&away_club, m.away_lineup.as_ref()),
    };
    to_json(&view)
}

/// Eigenständiger Dispatcher für Historische Turniere – strikt isoliert von `GameState`.
pub fn dispatch_tournament(
    tournament: &mut Option<TournamentState>,
    cmd: &str,
    a: Value,
) -> Result<Value, String> {
    match cmd {
        "tournament_list" => to_json(&tournaments::catalog()),
        "tournament_start" => {
            let TournamentStartArgs { id, seed } = args(a)?;
            let st = TournamentState::start(&id, seed.unwrap_or(1))?;
            let view = st.view();
            *tournament = Some(st);
            to_json(&view)
        }
        "tournament_state" => match tournament {
            Some(st) => to_json(&Some(st.view())),
            None => Ok(Value::Null),
        },
        "tournament_set_result" => {
            let TournamentSetResultArgs {
                match_id,
                home_goals,
                away_goals,
                penalty_winner,
            } = args(a)?;
            let st = tournament
                .as_mut()
                .ok_or_else(|| "Kein aktives historisches Turnier gestartet.".to_string())?;
            st.set_match_result(match_id, home_goals, away_goals, penalty_winner.as_deref())?;
            to_json(&st.view())
        }
        "tournament_submit_match" => {
            let SubmitArgs {
                match_id,
                events,
                winner_id,
            } = args(a)?;
            let st = tournament
                .as_mut()
                .ok_or_else(|| "Kein aktives historisches Turnier gestartet.".to_string())?;
            st.submit_manual_match(match_id, events, winner_id)?;
            to_json(&st.view())
        }
        "tournament_match_lineup_options" => {
            let TournamentMatchArgs { match_id } = args(a)?;
            let st = tournament
                .as_ref()
                .ok_or_else(|| "Kein aktives historisches Turnier gestartet.".to_string())?;
            tournament_lineup_options_json(st, match_id)
        }
        "tournament_set_lineup" => {
            let SetLineupArgs {
                match_id,
                side,
                formation,
                starter_ids,
            } = args(a)?;
            let is_home = parse_side_is_home(&side)?;
            let st = tournament
                .as_mut()
                .ok_or_else(|| "Kein aktives historisches Turnier gestartet.".to_string())?;
            st.set_match_lineup(match_id, is_home, formation, starter_ids)?;
            tournament_lineup_options_json(st, match_id)
        }
        "tournament_clear_lineup" => {
            let ClearLineupArgs { match_id, side } = args(a)?;
            let is_home = parse_side_is_home(&side)?;
            let st = tournament
                .as_mut()
                .ok_or_else(|| "Kein aktives historisches Turnier gestartet.".to_string())?;
            st.clear_match_lineup(match_id, is_home)?;
            tournament_lineup_options_json(st, match_id)
        }
        "tournament_simulate_match" => {
            let TournamentMatchArgs { match_id } = args(a)?;
            let st = tournament
                .as_mut()
                .ok_or_else(|| "Kein aktives historisches Turnier gestartet.".to_string())?;
            st.simulate_match(match_id)?;
            to_json(&st.view())
        }
        "tournament_simulate_round" => {
            let TournamentRoundArgs { round } = args(a)?;
            let st = tournament
                .as_mut()
                .ok_or_else(|| "Kein aktives historisches Turnier gestartet.".to_string())?;
            st.simulate_round(round)?;
            to_json(&st.view())
        }
        "tournament_export_json" => {
            let st = tournament.as_ref().ok_or_else(|| {
                "Kein aktives historisches Turnier zum Speichern vorhanden.".to_string()
            })?;
            Ok(json!(st.to_json()?))
        }
        "tournament_import_json" => {
            let ImportArgs { json } = args(a)?;
            let st = TournamentState::from_json(&json)?;
            let view = st.view();
            *tournament = Some(st);
            to_json(&view)
        }
        "tournament_team_squad" => {
            let TournamentTeamSquadArgs {
                tournament_id,
                team_code,
                team_name,
            } = args(a)?;
            let tid = tournament_id
                .or_else(|| tournament.as_ref().map(|st| st.id.clone()))
                .ok_or_else(|| {
                    "Bitte `tournament_id` angeben oder zuerst ein historisches Turnier starten."
                        .to_string()
                })?;
            let sq = tournaments::team_squad(&tid, team_code.as_deref(), team_name.as_deref())?;
            to_json(&sq)
        }
        other => Err(format!("Unbekannter Turnier-Befehl '{other}'")),
    }
}

pub fn dispatch_tournament_json(
    tournament: &mut Option<TournamentState>,
    cmd: &str,
    args_json: &str,
) -> Result<String, String> {
    let a: Value = if args_json.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(args_json).map_err(|e| e.to_string())?
    };
    let a = if a.is_null() { json!({}) } else { a };
    dispatch_tournament(tournament, cmd, a).map(|v| v.to_string())
}

#[derive(Deserialize)]
struct AchievementRecordArgs {
    event: AchievementEvent,
    now_iso: Option<String>,
}

/// Prüft, ob ein API-Befehl zum spielstandübergreifenden Achievement- & Sammelkarten-System gehört.
pub fn is_achievement_cmd(cmd: &str) -> bool {
    matches!(
        cmd,
        "achievements_overview"
            | "achievements_state"
            | "achievements_record_event"
            | "achievements_trigger_event"
            | "achievements_consume_notices"
            | "achievements_reset"
            | "achievements_export_profile"
            | "achievements_import_profile"
    )
}

/// Prüft, ob ein Achievement-API-Befehl das Profil verändert und persistiert werden muss.
pub fn is_achievement_mutation(cmd: &str) -> bool {
    matches!(
        cmd,
        "achievements_record_event"
            | "achievements_trigger_event"
            | "achievements_reset"
            | "achievements_import_profile"
    )
}

/// Eigenständiger Dispatcher für Achievements & Sammelkarten (Profil-Ebene, spielstandübergreifend).
pub fn dispatch_achievements(
    profile: &mut AchievementProfile,
    cmd: &str,
    a: Value,
    now_iso: &str,
) -> Result<Value, String> {
    let catalog = achievements::catalog();
    match cmd {
        "achievements_overview" | "achievements_state" => {
            to_json(&achievements::overview(profile, catalog))
        }
        "achievements_record_event" | "achievements_trigger_event" => {
            let (event, ts) = if a.get("event").is_some() {
                let parsed: AchievementRecordArgs = args(a)?;
                let resolved_ts = parsed
                    .now_iso
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| now_iso.to_string());
                (parsed.event, resolved_ts)
            } else {
                let resolved_ts = a
                    .get("now_iso")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or(now_iso)
                    .to_string();
                let ev: AchievementEvent = serde_json::from_value(a)
                    .map_err(|e| format!("Ungültiges Achievement-Event: {e}"))?;
                (ev, resolved_ts)
            };
            let newly_unlocked =
                achievements::record_event_and_evaluate(profile, event, catalog, &ts);
            // Direkt ausgelieferte Notices aus der Queue entfernen, damit sie nicht doppelt erscheinen.
            profile.pending_notices.clear();
            let ov = achievements::overview(profile, catalog);
            Ok(json!({
                "newly_unlocked": newly_unlocked,
                "overview": ov,
            }))
        }
        "achievements_consume_notices" => to_json(&profile.drain_pending_notices()),
        "achievements_reset" => {
            profile.reset();
            Ok(json!({
                "ok": true,
                "overview": achievements::overview(profile, catalog),
            }))
        }
        "achievements_export_profile" => Ok(json!(profile.to_json()?)),
        "achievements_import_profile" => {
            let ImportArgs { json } = args(a)?;
            *profile = AchievementProfile::from_json(&json)?;
            to_json(&achievements::overview(profile, catalog))
        }
        other => Err(format!("Unbekannter Achievement-Befehl '{other}'")),
    }
}

pub fn dispatch_achievements_json(
    profile: &mut AchievementProfile,
    cmd: &str,
    args_json: &str,
    now_iso: &str,
) -> Result<String, String> {
    let a: Value = if args_json.trim().is_empty() {
        Value::Null
    } else {
        serde_json::from_str(args_json).map_err(|e| e.to_string())?
    };
    let a = if a.is_null() { json!({}) } else { a };
    dispatch_achievements(profile, cmd, a, now_iso).map(|v| v.to_string())
}

fn is_match_knockout(state: &GameState, m: &Match) -> bool {
    if let Some(round) = state
        .competition(&m.league_id)
        .and_then(|c| c.rounds.get(m.matchday.saturating_sub(1) as usize))
    {
        return round.phase == RoundPhase::Knockout;
    }
    if let Some(tie) = state.postseason_tie(&m.league_id) {
        return match tie.kind {
            PostseasonKind::PromotionPlayoffs => true,
            PostseasonKind::RelegationTwoLegged => m.matchday == 2,
        };
    }
    false
}

fn evaluate_manual_match_secrets(
    profile: &mut AchievementProfile,
    state: &GameState,
    m: &Match,
    catalog: &[achievements::AchievementDefinition],
    now_iso: &str,
) {
    let score_note = Some(format!("{}:{}", m.home_goals, m.away_goals));

    // #34: Spiel mit eigener Aufstellung selbst angepfiffen, mind. 1 Tor eingetragen und gewonnen
    let home_won = m.home_goals > m.away_goals || m.winner == Some(m.home);
    let away_won = m.away_goals > m.home_goals || m.winner == Some(m.away);
    let custom_lineup_win = (m.home_lineup.is_some() && home_won && m.home_goals >= 1)
        || (m.away_lineup.is_some() && away_won && m.away_goals >= 1);
    if custom_lineup_win {
        achievements::record_event_and_evaluate(
            profile,
            AchievementEvent::CustomFlag {
                key: "secret_custom_lineup_win".to_string(),
                context_note: score_note.clone(),
            },
            catalog,
            now_iso,
        );
    }

    // #35: K.-o.-Spiel (Pokal/CL/EL/Postseason) selbst simuliert, erst im Elfmeterschießen entschieden
    if is_match_knockout(state, m) && m.winner.is_some() {
        let (eff_h, eff_a) = state
            .postseason_tie(&m.league_id)
            .and_then(|t| t.prior_leg_goals_for(m))
            .map_or((m.home_goals as u16, m.away_goals as u16), |(ph, pa)| {
                (
                    ph as u16 + m.home_goals as u16,
                    pa as u16 + m.away_goals as u16,
                )
            });
        if eff_h == eff_a {
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "secret_ko_penalties".to_string(),
                    context_note: score_note.clone(),
                },
                catalog,
                now_iso,
            );
        }
    }

    // #36: Mindestens 2 Rote Karten (inkl. Gelb-Rot) ODER mindestens 6 Karten gesamt
    let mut total_cards: u32 = 0;
    let mut yellows_by_player: BTreeMap<(ClubId, PlayerId), u8> = BTreeMap::new();
    let mut direct_reds_by_player: BTreeMap<(ClubId, PlayerId), u8> = BTreeMap::new();
    for e in &m.events {
        match &e.kind {
            EventKind::YellowCard { player } => {
                total_cards += 1;
                *yellows_by_player.entry((e.club_id, *player)).or_insert(0) += 1;
            }
            EventKind::RedCard { player } => {
                total_cards += 1;
                *direct_reds_by_player
                    .entry((e.club_id, *player))
                    .or_insert(0) += 1;
            }
            _ => {}
        }
    }
    let mut red_cards: u32 = 0;
    let mut carded_players = std::collections::BTreeSet::new();
    carded_players.extend(yellows_by_player.keys().copied());
    carded_players.extend(direct_reds_by_player.keys().copied());
    for key in carded_players {
        let y = yellows_by_player.get(&key).copied().unwrap_or(0);
        let r = direct_reds_by_player.get(&key).copied().unwrap_or(0);
        if r > 0 {
            red_cards += r as u32;
        } else if y >= 2 {
            red_cards += 1;
        }
    }
    if red_cards >= 2 || total_cards >= 6 {
        achievements::record_event_and_evaluate(
            profile,
            AchievementEvent::CustomFlag {
                key: "secret_card_festival".to_string(),
                context_note: score_note.clone(),
            },
            catalog,
            now_iso,
        );
    }

    // #37 (3-Tore-Rückstand aufgeholt/gedreht) & #38 (entscheidendes Siegtor in 90.+ Minute)
    let mut sorted_goals: Vec<(u8, bool)> = m
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Goal { own_goal, .. } => {
                let for_home = (e.club_id == m.home) != *own_goal;
                Some((e.minute, for_home))
            }
            _ => None,
        })
        .collect();
    sorted_goals.sort_by_key(|(min, _)| *min);

    let mut h: i32 = 0;
    let mut a: i32 = 0;
    let mut max_home_deficit: i32 = 0;
    let mut max_away_deficit: i32 = 0;
    let final_home_wins = m.home_goals > m.away_goals;
    let final_away_wins = m.away_goals > m.home_goals;
    let mut decisive_win_minute: Option<u8> = None;

    for (min, for_home) in sorted_goals {
        let prev_home_ahead = h > a;
        let prev_away_ahead = a > h;
        if for_home {
            h += 1;
        } else {
            a += 1;
        }
        max_home_deficit = max_home_deficit.max(a - h);
        max_away_deficit = max_away_deficit.max(h - a);

        if final_home_wins && !prev_home_ahead && h > a {
            decisive_win_minute = Some(min);
        } else if final_away_wins && !prev_away_ahead && a > h {
            decisive_win_minute = Some(min);
        }
    }

    if (max_home_deficit >= 3 && h >= a) || (max_away_deficit >= 3 && a >= h) {
        achievements::record_event_and_evaluate(
            profile,
            AchievementEvent::CustomFlag {
                key: "secret_three_goal_comeback".to_string(),
                context_note: score_note.clone(),
            },
            catalog,
            now_iso,
        );
    }

    if decisive_win_minute.is_some_and(|min| min >= 90) {
        achievements::record_event_and_evaluate(
            profile,
            AchievementEvent::CustomFlag {
                key: "secret_aguero_moment".to_string(),
                context_note: score_note,
            },
            catalog,
            now_iso,
        );
    }
}

fn evaluate_season_end_achievements(
    profile: &mut AchievementProfile,
    state: &GameState,
    catalog: &[achievements::AchievementDefinition],
    now_iso: &str,
) {
    let season_label = state.season_label();
    achievements::record_event_and_evaluate(
        profile,
        AchievementEvent::SeasonCompleted {
            season_label: Some(season_label.clone()),
        },
        catalog,
        now_iso,
    );

    // #06: Alle 26 Wettbewerbe (20 Ligen + 6 Pokale/Europapokale) gleichzeitig bis zum Saisonende
    if state.leagues.len() + state.competitions.len() >= 26 {
        achievements::record_event_and_evaluate(
            profile,
            AchievementEvent::CustomFlag {
                key: "all_26_competitions_season_completed".to_string(),
                context_note: Some(season_label.clone()),
            },
            catalog,
            now_iso,
        );
    }

    // #38 (Alternative): Liga-Meisterschaft punktgleich über Tordifferenz entschieden
    let decided_by_gd = state.leagues.iter().any(|l| {
        let tbl = table::compute_table(l);
        tbl.len() >= 2 && tbl[0].points == tbl[1].points
    });
    if decided_by_gd {
        achievements::record_event_and_evaluate(
            profile,
            AchievementEvent::CustomFlag {
                key: "secret_aguero_moment".to_string(),
                context_note: Some(format!("Meisterschaft nach Tordifferenz ({season_label})")),
            },
            catalog,
            now_iso,
        );
    }

    if let Ok(summary) = state.season_summary() {
        // #21: Double oder Triple (Liga + mind. ein Pokal/Europapokal)
        let league_champions: std::collections::HashSet<ClubId> =
            summary.leagues.iter().map(|l| l.champion.club_id).collect();
        let double_winner = summary
            .cups
            .iter()
            .find(|c| league_champions.contains(&c.winner.club_id))
            .map(|c| c.winner.club_name.clone());
        if let Some(club_name) = double_winner {
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "double_or_triple_won".to_string(),
                    context_note: Some(format!("{club_name} ({season_label})")),
                },
                catalog,
                now_iso,
            );
        }

        // #22: Spieler erzielt >= 35 Ligatore ODER ein Aufsteiger wird direkt Meister
        let has_35_goal_scorer = summary
            .leagues
            .iter()
            .any(|l| l.top_scorer.as_ref().is_some_and(|ts| ts.goals >= 35));
        let promoted_last_season: std::collections::HashSet<(&str, ClubId)> = state
            .season_history
            .last()
            .into_iter()
            .flat_map(|prev| prev.promotion_relegation.iter())
            .flat_map(|pr| {
                pr.promoted
                    .iter()
                    .map(move |c| (pr.upper_league_id.as_str(), c.club_id))
            })
            .collect();
        let promoted_became_champion = summary
            .leagues
            .iter()
            .any(|l| promoted_last_season.contains(&(l.league_id.as_str(), l.champion.club_id)));

        if has_35_goal_scorer || promoted_became_champion {
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "scorer_35_or_promoted_champion".to_string(),
                    context_note: Some(season_label),
                },
                catalog,
                now_iso,
            );
        }
    }
}

/// Automatischer Backend-Hook für zentrale Liga-, Transfer-, Saison- und Editor-Aktionen.
/// Gibt `true` zurück, falls `profile` aktualisiert wurde und persistiert werden sollte.
pub fn record_game_command_hook(
    profile: &mut AchievementProfile,
    state: &GameState,
    cmd: &str,
    result: &Value,
    now_iso: &str,
) -> bool {
    let catalog = achievements::catalog();
    match cmd {
        "new_game" => {
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::SeasonStarted {
                    context_note: Some(state.season_label()),
                },
                catalog,
                now_iso,
            );
            true
        }
        "set_match_lineup" => {
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "lineup_saved".to_string(),
                    context_note: None,
                },
                catalog,
                now_iso,
            );
            true
        }
        "stats_center" => {
            if profile.stats.custom_flags.contains("stats_center_opened") {
                return false;
            }
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "stats_center_opened".to_string(),
                    context_note: None,
                },
                catalog,
                now_iso,
            );
            true
        }
        "editor_list_clubs" => {
            if profile.stats.custom_flags.contains("editor_opened") {
                return false;
            }
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "editor_opened".to_string(),
                    context_note: None,
                },
                catalog,
                now_iso,
            );
            true
        }
        "finish_matchday" => {
            let simulated = result
                .get("simulated")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u32;
            let finished_step = result
                .get("finished_matchday")
                .and_then(|v| v.as_u64())
                .map(|v| v as u16)
                .unwrap_or_else(|| state.current_matchday.saturating_sub(1));
            let mut max_goals: u8 = 0;
            let mut max_goal_diff: u8 = 0;
            for m in all_fixtures(state, None)
                .filter(|m| m.step == finished_step && m.status == MatchStatus::Played)
            {
                max_goals = max_goals.max(m.home_goals.saturating_add(m.away_goals));
                max_goal_diff = max_goal_diff.max(m.home_goals.abs_diff(m.away_goals));
            }
            let season_over = result
                .get("season_over")
                .and_then(|v| v.as_bool())
                .unwrap_or_else(|| state.season_over());

            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::MatchesSimulated {
                    count: simulated,
                    max_goals_in_match: max_goals,
                    max_goal_diff_in_match: max_goal_diff,
                    context_note: Some(format!("Spieltag {finished_step}")),
                },
                catalog,
                now_iso,
            );

            // #01: Zum ersten Mal einen Spieltag einer neuen Saison abgeschlossen
            if finished_step >= 1 {
                achievements::record_event_and_evaluate(
                    profile,
                    AchievementEvent::CustomFlag {
                        key: "first_matchday_completed".to_string(),
                        context_note: Some(format!("Spieltag {finished_step}")),
                    },
                    catalog,
                    now_iso,
                );
            }

            // #03: Komplette Hinrunde abgeschlossen (Hälfte aller Spieltage)
            let max_steps = state.max_matchday();
            if max_steps > 0 && finished_step.saturating_mul(2) >= max_steps {
                achievements::record_event_and_evaluate(
                    profile,
                    AchievementEvent::CustomFlag {
                        key: "hinrunde_completed".to_string(),
                        context_note: Some(format!("Spieltag {finished_step}/{max_steps}")),
                    },
                    catalog,
                    now_iso,
                );
            }

            // #33: Saison mit eigener, im Editor angepasster Datenbank und mind. 1 Spieltag gespielt
            if state.uses_custom_db && finished_step >= 1 {
                achievements::record_event_and_evaluate(
                    profile,
                    AchievementEvent::CustomFlag {
                        key: "custom_db_season_matchday_played".to_string(),
                        context_note: Some(state.season_label()),
                    },
                    catalog,
                    now_iso,
                );
            }

            if season_over {
                evaluate_season_end_achievements(profile, state, catalog, now_iso);
            }
            true
        }
        "submit_match" => {
            let h = result
                .get("home_goals")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u8;
            let g = result
                .get("away_goals")
                .and_then(|v| v.as_u64())
                .unwrap_or(0) as u8;
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::MatchSubmitted {
                    total_goals: h.saturating_add(g),
                    goal_diff: h.abs_diff(g),
                    context_note: Some(format!("{h}:{g}")),
                },
                catalog,
                now_iso,
            );
            if let Some(match_id) = result.get("match_id").and_then(|v| v.as_u64()) {
                if let Some(m) = all_fixtures(state, None).find(|m| m.id == match_id as MatchId) {
                    evaluate_manual_match_secrets(profile, state, m, catalog, now_iso);
                }
            }
            true
        }
        "transfer" => {
            let fee = result.get("fee").and_then(|v| v.as_u64()).unwrap_or(0);
            let player_id = result
                .get("player_id")
                .and_then(|v| v.as_u64())
                .map(|v| v as PlayerId);
            let player_overall = player_id
                .and_then(|pid| state.find_player(pid))
                .map(|(_, p)| p.overall)
                .unwrap_or(0);
            let player_name = result
                .get("player_name")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::TransferCompleted {
                    fee_eur: fee,
                    player_overall,
                    context_note: player_name.clone(),
                },
                catalog,
                now_iso,
            );

            // #16: Direkt von einem Konkurrenten aus derselben Liga (Ablöse >= 30 Mio. €)
            if fee >= 30_000_000 {
                let from_id = result
                    .get("from_club")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as ClubId);
                let to_id = result
                    .get("to_club")
                    .and_then(|v| v.as_u64())
                    .map(|v| v as ClubId);
                if let (Some(fid), Some(tid)) = (from_id, to_id) {
                    if let (Some(from_club), Some(to_club)) =
                        (state.club_any(fid), state.club_any(tid))
                    {
                        if !from_club.league_id.is_empty()
                            && from_club.league_id != "extern"
                            && from_club.league_id == to_club.league_id
                        {
                            achievements::record_event_and_evaluate(
                                profile,
                                AchievementEvent::CustomFlag {
                                    key: "rival_same_league_transfer_30m".to_string(),
                                    context_note: player_name,
                                },
                                catalog,
                                now_iso,
                            );
                        }
                    }
                }
            }
            true
        }
        "editor_add_player" => {
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::EditorAction {
                    action: cmd.to_string(),
                },
                catalog,
                now_iso,
            );
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "editor_player_saved".to_string(),
                    context_note: Some("editor_add_player".to_string()),
                },
                catalog,
                now_iso,
            );
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "editor_player_created".to_string(),
                    context_note: Some("editor_add_player".to_string()),
                },
                catalog,
                now_iso,
            );
            true
        }
        "editor_edit_player" | "editor_remove_player" => {
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::EditorAction {
                    action: cmd.to_string(),
                },
                catalog,
                now_iso,
            );
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "editor_player_saved".to_string(),
                    context_note: Some(cmd.to_string()),
                },
                catalog,
                now_iso,
            );
            true
        }
        "editor_reset_club" | "editor_reset_all" => {
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::EditorAction {
                    action: cmd.to_string(),
                },
                catalog,
                now_iso,
            );
            true
        }
        _ => false,
    }
}

/// Automatischer Backend-Hook für Historische Turniere.
pub fn record_tournament_command_hook(
    profile: &mut AchievementProfile,
    prev_played_count: usize,
    prev_finished: bool,
    tournament: Option<&TournamentState>,
    cmd: &str,
    now_iso: &str,
) -> bool {
    let catalog = achievements::catalog();
    match cmd {
        "tournament_list" => {
            if profile.stats.custom_flags.contains("tournaments_opened") {
                return false;
            }
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "tournaments_opened".to_string(),
                    context_note: None,
                },
                catalog,
                now_iso,
            );
            return true;
        }
        "tournament_team_squad" => {
            if profile
                .stats
                .custom_flags
                .contains("tournament_squad_opened")
            {
                return false;
            }
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "tournament_squad_opened".to_string(),
                    context_note: None,
                },
                catalog,
                now_iso,
            );
            return true;
        }
        "tournament_set_lineup" => {
            achievements::record_event_and_evaluate(
                profile,
                AchievementEvent::CustomFlag {
                    key: "lineup_saved".to_string(),
                    context_note: None,
                },
                catalog,
                now_iso,
            );
            return true;
        }
        "tournament_set_result"
        | "tournament_submit_match"
        | "tournament_simulate_match"
        | "tournament_simulate_round" => {}
        _ => return false,
    }
    let Some(st) = tournament else {
        return false;
    };
    let played_matches: Vec<_> = st.matches.iter().filter(|m| m.played).collect();
    let newly_played = played_matches.len().saturating_sub(prev_played_count);
    let max_goals = played_matches
        .iter()
        .map(|m| {
            m.home_goals
                .unwrap_or(0)
                .saturating_add(m.away_goals.unwrap_or(0))
        })
        .max()
        .unwrap_or(0);
    let just_finished = !prev_finished && st.finished;
    if newly_played == 0 && !just_finished {
        return false;
    }
    let tournament_kind = match st.kind {
        tournaments::TournamentKind::WorldCup => "world_cup",
        tournaments::TournamentKind::Euro => "euro",
    };
    // Bei Runden-Simulation können mehrere Partien gleichzeitig gespielt worden sein:
    if newly_played > 1 {
        achievements::record_event_and_evaluate(
            profile,
            AchievementEvent::MatchesSimulated {
                count: (newly_played - 1) as u32,
                max_goals_in_match: max_goals,
                max_goal_diff_in_match: 0,
                context_note: Some(st.name.clone()),
            },
            catalog,
            now_iso,
        );
    }
    achievements::record_event_and_evaluate(
        profile,
        AchievementEvent::TournamentMatchPlayed {
            total_goals: max_goals,
            tournament_finished: just_finished,
            tournament_id: Some(st.id.clone()),
            tournament_kind: Some(tournament_kind.to_string()),
            tournament_name: Some(st.name.clone()),
        },
        catalog,
        now_iso,
    );
    true
}
