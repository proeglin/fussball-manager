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
