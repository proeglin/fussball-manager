use serde_json::json;
use sim_core::tournaments::{
    self, DecisionType, StageKind, TournamentFormat, TournamentKind, TournamentState,
};
use sim_core::{api, GameState};
use std::collections::HashSet;

#[test]
fn all_embedded_openfootball_tournaments_are_valid() {
    let ds = tournaments::dataset();
    assert_eq!(
        ds.tournaments.len(),
        15,
        "Erwarte 8 WM (1998–2026) + 7 EM (2000–2024)"
    );

    let mut seen_ids = HashSet::new();
    let mut wc_count = 0usize;
    let mut euro_count = 0usize;

    for t in &ds.tournaments {
        assert!(
            seen_ids.insert(t.id.clone()),
            "Doppelte Turnier-ID: {}",
            t.id
        );
        match t.kind {
            TournamentKind::WorldCup => wc_count += 1,
            TournamentKind::Euro => euro_count += 1,
        }
        let (expected_groups, expected_teams) = match t.format {
            TournamentFormat::Euro16 => (4, 16),
            TournamentFormat::Euro24 => (6, 24),
            TournamentFormat::Wc32 => (8, 32),
            TournamentFormat::Wc48 => (12, 48),
        };
        assert_eq!(t.groups.len(), expected_groups, "Gruppenzahl für {}", t.id);

        let mut seen_teams = HashSet::new();
        for g in &t.groups {
            assert_eq!(
                g.teams.len(),
                4,
                "4 Teams in Gruppe {} von {}",
                g.name,
                t.id
            );
            let group_codes: HashSet<&str> = g.teams.iter().map(|tm| tm.code.as_str()).collect();
            for tm in &g.teams {
                assert!(
                    seen_teams.insert(tm.code.clone()),
                    "Doppelter Team-Code {} in {}",
                    tm.code,
                    t.id
                );
                assert!(
                    (55..=95).contains(&tm.strength),
                    "Stärke außerhalb Bereich für {} in {}",
                    tm.code,
                    t.id
                );
            }
            assert_eq!(
                g.fixtures.len(),
                6,
                "6 Gruppenspiele in Gruppe {} von {}",
                g.name,
                t.id
            );
            for md in 1..=3u8 {
                let md_matches: Vec<_> = g.fixtures.iter().filter(|f| f.matchday == md).collect();
                assert_eq!(
                    md_matches.len(),
                    2,
                    "2 Spiele an Spieltag {md} in Gruppe {} von {}",
                    g.name,
                    t.id
                );
                let mut md_teams = HashSet::new();
                for f in md_matches {
                    assert!(group_codes.contains(f.home.as_str()));
                    assert!(group_codes.contains(f.away.as_str()));
                    assert_ne!(f.home, f.away);
                    assert!(md_teams.insert(f.home.as_str()));
                    assert!(md_teams.insert(f.away.as_str()));
                }
                assert_eq!(md_teams.len(), 4);
            }
        }
        assert_eq!(seen_teams.len(), expected_teams, "Teamzahl für {}", t.id);
    }

    assert_eq!(wc_count, 8);
    assert_eq!(euro_count, 7);
}

fn simulate_full_tournament(id: &str, seed: u64) -> TournamentState {
    let mut st = TournamentState::start(id, seed).expect("Turnierstart fehlgeschlagen");
    for _ in 0..12 {
        if st.finished {
            break;
        }
        st.simulate_round(None)
            .expect("Rundensimulation fehlgeschlagen");
    }
    assert!(
        st.finished,
        "Turnier {id} sollte vollständig abgeschlossen sein"
    );
    st
}

#[test]
fn simulate_full_32_team_world_cup_1998_and_2014() {
    for (id, seed) in [("wc_1998", 1998), ("wc_2014", 2014)] {
        let st = simulate_full_tournament(id, seed);
        assert_eq!(
            st.matches.len(),
            64,
            "32-Team-WM hat genau 64 Spiele (48 Gr. + 16 K.o.)"
        );
        assert!(st.matches.iter().all(|m| m.played));
        let champ = st.champion.as_ref().expect("Sieger erwartet");
        let runner = st.runner_up.as_ref().expect("Finalist erwartet");
        let third = st.third_place.as_ref().expect("Platz 3 erwartet");
        assert_ne!(champ, runner);
        assert_ne!(champ, third);
        assert_ne!(runner, third);
    }
}

#[test]
fn simulate_full_16_team_euro_2000() {
    let st = simulate_full_tournament("euro_2000", 2000);
    assert_eq!(
        st.matches.len(),
        31,
        "16-Team-EM hat genau 31 Spiele (24 Gr. + 7 K.o.)"
    );
    assert!(st.champion.is_some());
    assert!(st.runner_up.is_some());
    assert!(st.third_place.is_none(), "EM hat kein Spiel um Platz 3");
}

#[test]
fn simulate_full_24_team_euro_2024_with_best_thirds() {
    let st = simulate_full_tournament("euro_2024", 2024);
    assert_eq!(
        st.matches.len(),
        51,
        "24-Team-EM hat genau 51 Spiele (36 Gr. + 15 K.o.)"
    );
    let view = st.view();
    assert_eq!(view.best_thirds.len(), 6);
    assert_eq!(view.best_thirds.iter().filter(|r| r.qualified).count(), 4);
    assert!(st.champion.is_some());
    assert!(st.runner_up.is_some());
    assert!(st.third_place.is_none());
}

#[test]
fn simulate_full_48_team_world_cup_2026_with_round_of_32() {
    let st = simulate_full_tournament("wc_2026", 2026);
    assert_eq!(
        st.matches.len(),
        104,
        "48-Team-WM hat genau 104 Spiele (72 Gr. + 32 K.o.)"
    );
    let view = st.view();
    assert_eq!(view.best_thirds.len(), 12);
    assert_eq!(view.best_thirds.iter().filter(|r| r.qualified).count(), 8);
    assert!(st.champion.is_some());
    assert!(st.runner_up.is_some());
    assert!(st.third_place.is_some());
}

#[test]
fn manual_result_entry_and_knockout_penalties() {
    let mut st = TournamentState::start("euro_2000", 42).unwrap();
    // Erstes Gruppenspiel manuell eintragen
    let first_id = st.matches[0].id;
    st.set_match_result(first_id, 3, 1, None).unwrap();
    assert_eq!(st.matches[0].home_goals, Some(3));
    assert_eq!(st.matches[0].away_goals, Some(1));
    assert!(st.matches[0].stats.is_some());

    // Restliche Gruppenphase simulieren (Spieltage 1..=3)
    for _ in 0..3 {
        st.simulate_round(None).unwrap();
    }
    assert!(st.group_stage_complete());
    assert_eq!(st.current_round, 4);

    // Viertelfinale: Remis ohne Elfmeter-Sieger muss abgelehnt werden
    let qf_match = st
        .matches
        .iter()
        .find(|m| m.stage == StageKind::QuarterFinal)
        .unwrap()
        .clone();
    assert!(st.set_match_result(qf_match.id, 1, 1, None).is_err());

    // Remis mit gültigem Elfmeter-Sieger funktioniert sauber
    st.set_match_result(qf_match.id, 1, 1, Some(&qf_match.away_code))
        .unwrap();
    let updated = st.matches.iter().find(|m| m.id == qf_match.id).unwrap();
    assert_eq!(updated.decision, Some(DecisionType::Penalties));
    assert_eq!(
        updated.winner_code.as_deref(),
        Some(qf_match.away_code.as_str())
    );
    assert!(updated.penalty_away.unwrap() > updated.penalty_home.unwrap());
}

#[test]
fn tournament_is_isolated_from_league_state_and_roundtrips_json() {
    let league_before = GameState::new_embedded(77);
    let league_json_before = serde_json::to_string(&league_before).unwrap();

    let mut tournament: Option<TournamentState> = None;
    let list = api::dispatch_tournament(&mut tournament, "tournament_list", json!({})).unwrap();
    assert_eq!(list.as_array().unwrap().len(), 15);

    api::dispatch_tournament(
        &mut tournament,
        "tournament_start",
        json!({ "id": "wc_2014", "seed": 99 }),
    )
    .unwrap();
    api::dispatch_tournament(&mut tournament, "tournament_simulate_round", json!({})).unwrap();

    let exported = api::dispatch_tournament(&mut tournament, "tournament_export_json", json!({}))
        .unwrap()
        .as_str()
        .unwrap()
        .to_string();

    let mut restored: Option<TournamentState> = None;
    api::dispatch_tournament(
        &mut restored,
        "tournament_import_json",
        json!({ "json": exported }),
    )
    .unwrap();
    assert_eq!(tournament, restored);

    // Liga-Zustand wurde nie angefasst
    let league_json_after = serde_json::to_string(&league_before).unwrap();
    assert_eq!(league_json_before, league_json_after);
}

#[test]
fn all_408_national_team_squads_across_15_tournaments_are_complete_and_valid() {
    let ds = tournaments::dataset();
    assert_eq!(ds.tournaments.len(), 15);

    let mut total_teams = 0usize;
    let mut total_players = 0usize;

    for t in &ds.tournaments {
        for g in &t.groups {
            for tm in &g.teams {
                total_teams += 1;
                let sq = tournaments::team_squad(&t.id, Some(&tm.code), None)
                    .unwrap_or_else(|e| panic!("Kader fehlt für {} {}: {e}", t.id, tm.code));
                assert!(
                    sq.players.len() >= 20,
                    "Kader zu klein für {} {}: {}",
                    t.id,
                    tm.code,
                    sq.players.len()
                );
                let gk_count = sq
                    .players
                    .iter()
                    .filter(|p| p.position == sim_core::model::Position::TW)
                    .count();
                assert!(
                    gk_count >= 2,
                    "Zu wenige Torhüter für {} {}: {gk_count}",
                    t.id,
                    tm.code
                );
                for p in &sq.players {
                    assert!(
                        !p.name.trim().is_empty(),
                        "Leerer Spielername in {} {}",
                        t.id,
                        tm.code
                    );
                    assert!(
                        (45..=99).contains(&p.overall),
                        "Gesamtstärke außerhalb 45..=99 für {} in {} {}: {}",
                        p.name,
                        t.id,
                        tm.code,
                        p.overall
                    );
                    assert!(
                        p.attributes.matches_position(p.position),
                        "Attribut-Typ passt nicht zur Position {:?} für {} in {} {}",
                        p.position,
                        p.name,
                        t.id,
                        tm.code
                    );
                    assert!(
                        p.attributes.all_in_range(),
                        "Attributwerte außerhalb 1..=99 für {} in {} {}",
                        p.name,
                        t.id,
                        tm.code
                    );
                    total_players += 1;
                }
                let xi = tournaments::select_starting_eleven(&sq.players);
                assert_eq!(
                    xi.len(),
                    11,
                    "Startelf muss 11 Spieler für {} {} haben",
                    t.id,
                    tm.code
                );
            }
        }
    }

    assert_eq!(total_teams, 408, "Alle 408 Nationalteam-Kader geprüft");
    assert!(
        total_players >= 9000,
        "Mindestens 9.000 Spieler-Einträge erwartet, gefunden: {total_players}"
    );
}

#[test]
fn simulated_matches_produce_real_squad_goalscorers_and_top_scorers() {
    let st = simulate_full_tournament("wc_2014", 20140713);
    let mut verified_goals = 0usize;

    for m in &st.matches {
        assert!(m.played);
        let hg = m.home_goals.unwrap_or(0) as usize;
        let ag = m.away_goals.unwrap_or(0) as usize;

        let home_sq = tournaments::team_squad("wc_2014", Some(&m.home_code), None).unwrap();
        let away_sq = tournaments::team_squad("wc_2014", Some(&m.away_code), None).unwrap();
        let home_names: HashSet<&str> = home_sq.players.iter().map(|p| p.name.as_str()).collect();
        let away_names: HashSet<&str> = away_sq.players.iter().map(|p| p.name.as_str()).collect();

        let home_goal_events: Vec<_> = m
            .events
            .iter()
            .filter(|e| {
                e.kind == tournaments::TournamentMatchEventKind::Goal && e.team_code == m.home_code
            })
            .collect();
        let away_goal_events: Vec<_> = m
            .events
            .iter()
            .filter(|e| {
                e.kind == tournaments::TournamentMatchEventKind::Goal && e.team_code == m.away_code
            })
            .collect();

        assert_eq!(
            home_goal_events.len(),
            hg,
            "Heim-Tore vs Events in Spiel #{}",
            m.id
        );
        assert_eq!(
            away_goal_events.len(),
            ag,
            "Auswärts-Tore vs Events in Spiel #{}",
            m.id
        );

        for ev in home_goal_events {
            assert!(
                home_names.contains(ev.player_name.as_str()),
                "Torschütze '{}' nicht im Kader von {}",
                ev.player_name,
                m.home_code
            );
            verified_goals += 1;
        }
        for ev in away_goal_events {
            assert!(
                away_names.contains(ev.player_name.as_str()),
                "Torschütze '{}' nicht im Kader von {}",
                ev.player_name,
                m.away_code
            );
            verified_goals += 1;
        }
    }

    assert!(
        verified_goals > 80,
        "Mindestens 80 echte Turniertore erwartet, gefunden: {verified_goals}"
    );

    let view = st.view();
    assert!(
        !view.top_scorers.is_empty(),
        "Torschützenliste darf nach WM nicht leer sein"
    );
    assert!(view.top_scorers[0].goals >= 3);
}

#[test]
fn api_tournament_team_squad_works_across_eras() {
    let mut tournament: Option<TournamentState> = None;
    for (tid, code, expected_name) in [
        ("wc_1998", "BRA", "Brasilien"),
        ("euro_2012", "ESP", "Spanien"),
        ("wc_2014", "GER", "Deutschland"),
        ("euro_2024", "GER", "Deutschland"),
        ("wc_2026", "FRA", "Frankreich"),
    ] {
        let val = api::dispatch_tournament(
            &mut tournament,
            "tournament_team_squad",
            json!({ "tournament_id": tid, "team_code": code }),
        )
        .unwrap_or_else(|e| panic!("tournament_team_squad fehlgeschlagen für {tid} {code}: {e}"));
        assert_eq!(val["tournament_id"].as_str(), Some(tid));
        assert_eq!(val["team_code"].as_str(), Some(code));
        assert_eq!(val["team_name"].as_str(), Some(expected_name));
        let players = val["players"].as_array().unwrap();
        assert!(
            players.len() >= 22,
            "Erwarte >= 22 Spieler für {tid} {code}"
        );
        assert!(players[0]["attributes"]["kind"].is_string());
    }
}

#[test]
fn tournament_self_sim_lineups_events_and_knockout_progression() {
    let mut tournament: Option<TournamentState> = None;
    let started = api::dispatch_tournament(
        &mut tournament,
        "tournament_start",
        json!({ "id": "euro_2024", "seed": 2024 }),
    )
    .unwrap();
    let first_match_id = started["matches"][0]["id"].as_u64().unwrap() as u32;

    // 1. Aufstellungs-Optionen laden & eigene Formation setzen
    let opts = api::dispatch_tournament(
        &mut tournament,
        "tournament_match_lineup_options",
        json!({ "match_id": first_match_id }),
    )
    .unwrap();
    let home_442: Vec<u32> = opts["home"]["suggestions"]["4-4-2"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as u32)
        .collect();
    assert_eq!(home_442.len(), 11);
    let away_starters: Vec<u32> = opts["away"]["starter_ids"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as u32)
        .collect();
    assert_eq!(away_starters.len(), 11);

    let updated_opts = api::dispatch_tournament(
        &mut tournament,
        "tournament_set_lineup",
        json!({
            "match_id": first_match_id,
            "side": "home",
            "formation": "4-4-2",
            "starter_ids": home_442,
        }),
    )
    .unwrap();
    assert_eq!(updated_opts["home"]["is_custom"].as_bool(), Some(true));
    assert_eq!(updated_opts["home"]["formation"].as_str(), Some("4-4-2"));

    // Bankspieler für Auswechslung ermitteln
    let home_all: Vec<u32> = opts["home"]["players"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_u64().unwrap() as u32)
        .collect();
    let bench_player = *home_all
        .iter()
        .find(|pid| !home_442.contains(pid))
        .expect("Bankspieler erwartet");

    // 2. Spiel selbst simulieren inkl. Tor, Vorlage, Eigentor, Wechsel & Rote Karte
    let view = api::dispatch_tournament(
        &mut tournament,
        "tournament_submit_match",
        json!({
            "match_id": first_match_id,
            "events": [
                {
                    "minute": 18,
                    "club_id": tournaments::TOURNAMENT_HOME_CLUB_ID,
                    "type": "goal",
                    "scorer": home_442[10],
                    "assist": home_442[9],
                    "penalty": false,
                    "own_goal": false
                },
                {
                    "minute": 41,
                    "club_id": tournaments::TOURNAMENT_AWAY_CLUB_ID,
                    "type": "red_card",
                    "player": away_starters[3]
                },
                {
                    "minute": 62,
                    "club_id": tournaments::TOURNAMENT_HOME_CLUB_ID,
                    "type": "substitution",
                    "player_out": home_442[8],
                    "player_in": bench_player
                },
                {
                    "minute": 75,
                    "club_id": tournaments::TOURNAMENT_HOME_CLUB_ID,
                    "type": "goal",
                    "scorer": bench_player,
                    "assist": null,
                    "penalty": true,
                    "own_goal": false
                },
                {
                    "minute": 84,
                    "club_id": tournaments::TOURNAMENT_HOME_CLUB_ID,
                    "type": "goal",
                    "scorer": home_442[2],
                    "assist": null,
                    "penalty": false,
                    "own_goal": true
                }
            ]
        }),
    )
    .unwrap();

    let m0 = &view["matches"][0];
    assert_eq!(m0["played"].as_bool(), Some(true));
    assert_eq!(m0["home_goals"].as_u64(), Some(2));
    assert_eq!(m0["away_goals"].as_u64(), Some(1));
    assert_eq!(m0["stats"]["away_red"].as_u64(), Some(1));
    assert_eq!(m0["events"].as_array().unwrap().len(), 5);
    // Torschützenliste darf nur die 2 regulären Tore enthalten (kein Eigentor)
    let total_scorer_goals: u64 = view["top_scorers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["goals"].as_u64().unwrap())
        .sum();
    assert_eq!(total_scorer_goals, 2);

    // 3. Restliche Gruppenphase simulieren -> Achtelfinale per Selbst-Sim inkl. Elfmeterschießen
    for _ in 0..3 {
        api::dispatch_tournament(&mut tournament, "tournament_simulate_round", json!({})).unwrap();
    }
    let state_after_groups =
        api::dispatch_tournament(&mut tournament, "tournament_state", json!({})).unwrap();
    assert_eq!(
        state_after_groups["group_stage_complete"].as_bool(),
        Some(true)
    );
    let ko_match = state_after_groups["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["knockout"].as_bool() == Some(true))
        .expect("K.o.-Spiel erwartet");
    let ko_id = ko_match["id"].as_u64().unwrap() as u32;
    let away_code = ko_match["away_code"].as_str().unwrap().to_string();

    // 0:0 in K.o.-Runde -> Gast gewinnt Elfmeterschießen
    let after_ko = api::dispatch_tournament(
        &mut tournament,
        "tournament_submit_match",
        json!({
            "match_id": ko_id,
            "events": [],
            "winner_id": tournaments::TOURNAMENT_AWAY_CLUB_ID
        }),
    )
    .unwrap();
    let updated_ko = after_ko["matches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"].as_u64() == Some(ko_id as u64))
        .unwrap();
    assert_eq!(updated_ko["decision"].as_str(), Some("penalties"));
    assert_eq!(updated_ko["winner_code"].as_str(), Some(away_code.as_str()));
}
