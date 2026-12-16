use serde_json::json;
use sim_core::api;
use sim_core::save;
use sim_core::table;
use sim_core::{Event, EventKind, GameState, PostseasonKind, Selection};
use std::collections::HashSet;

fn simulate_until_step(state: &mut GameState, target_steps: u16) {
    for _ in 0..target_steps {
        state.finish_matchday().expect("finish_matchday");
    }
}

fn simulate_full_season(state: &mut GameState) {
    while !state.season_over() {
        state.finish_matchday().expect("finish_matchday");
    }
}

#[test]
fn bundesliga_relegation_two_legged_and_rollover() {
    let sel = Selection {
        leagues: vec!["bundesliga".into(), "bundesliga2".into()],
        competitions: Vec::new(),
    };
    let mut state = GameState::new_embedded_with(2026, Some(sel)).expect("new_embedded_with");
    let regular_steps = state.max_matchday();
    assert_eq!(regular_steps, 34);

    // Alle 34 regulären Spieltage durchsimulieren.
    simulate_until_step(&mut state, regular_steps);
    assert!(
        !state.season_over(),
        "Nach regulärem Saisonende muss die Bundesliga-Relegation laufen"
    );
    assert_eq!(state.max_matchday(), regular_steps + 2);
    assert_eq!(state.postseason.len(), 1);

    let bl_table = table::compute_table(state.league("bundesliga").unwrap());
    let bl2_table = table::compute_table(state.league("bundesliga2").unwrap());
    let bl_16 = bl_table[15].club_id;
    let bl2_3 = bl2_table[2].club_id;

    let tie = &state.postseason[0];
    assert_eq!(tie.id, "relegation-bundesliga");
    assert_eq!(tie.kind, PostseasonKind::RelegationTwoLegged);
    assert_eq!(tie.participants, vec![bl_16, bl2_3]);
    assert_eq!(tie.fixtures.len(), 1);
    assert_eq!(tie.fixtures[0].home, bl_16);
    assert_eq!(tie.fixtures[0].away, bl2_3);

    // API-Matchday liefert Hinspiel als Nicht-K.o.-Spiel mit sauberem Label.
    let r1_views = api::dispatch(&mut state, "matchday", json!({})).expect("matchday r1");
    let r1_arr = r1_views.as_array().unwrap();
    assert_eq!(r1_arr.len(), 1);
    assert_eq!(r1_arr[0]["round_name"], "Hinspiel");
    assert_eq!(r1_arr[0]["knockout"], false);

    // Hinspiel simulieren -> Rückspiel beim Zweitligisten wird erzeugt.
    state.finish_matchday().expect("finish leg 1");
    assert!(!state.season_over());
    assert_eq!(state.postseason[0].fixtures.len(), 2);
    let leg2 = &state.postseason[0].fixtures[1];
    assert_eq!(leg2.home, bl2_3);
    assert_eq!(leg2.away, bl_16);

    let r2_views = api::dispatch(&mut state, "matchday", json!({})).expect("matchday r2");
    let r2_arr = r2_views.as_array().unwrap();
    assert_eq!(r2_arr.len(), 1);
    assert_eq!(r2_arr[0]["round_name"], "Rückspiel");
    assert_eq!(r2_arr[0]["knockout"], true);
    assert!(r2_arr[0]["prior_home_goals"].is_number());
    assert!(r2_arr[0]["prior_away_goals"].is_number());

    // Rückspiel simulieren -> Saison beendet!
    state.finish_matchday().expect("finish leg 2");
    assert!(state.season_over());

    let leg1 = &state.postseason[0].fixtures[0];
    let leg2 = &state.postseason[0].fixtures[1];
    let rel_winner = leg2.winner.expect("Sieger der Relegation muss feststehen");
    assert!(rel_winner == bl_16 || rel_winner == bl2_3);

    let bl_agg = leg1.home_goals as u16 + leg2.away_goals as u16;
    let bl2_agg = leg1.away_goals as u16 + leg2.home_goals as u16;
    if bl_agg > bl2_agg {
        assert_eq!(rel_winner, bl_16);
    } else if bl2_agg > bl_agg {
        assert_eq!(rel_winner, bl2_3);
    }

    let summary = state.season_summary().expect("season_summary");
    let pr = &summary.promotion_relegation[0];
    assert!(pr
        .playoff_note
        .as_deref()
        .unwrap_or("")
        .contains("Relegation gewonnen"));

    // Saisonwechsel ausführen und exakt 18/18 Vereine sowie korrekte Liga des Relegationssiegers prüfen.
    state
        .advance_to_next_season()
        .expect("advance_to_next_season");
    assert!(state.postseason.is_empty());
    let bl_new = state.league("bundesliga").unwrap();
    let bl2_new = state.league("bundesliga2").unwrap();
    assert_eq!(bl_new.clubs.len(), 18);
    assert_eq!(bl2_new.clubs.len(), 18);

    let bl_ids: HashSet<_> = bl_new.clubs.iter().map(|c| c.id).collect();
    let bl2_ids: HashSet<_> = bl2_new.clubs.iter().map(|c| c.id).collect();
    let rel_loser = if rel_winner == bl_16 { bl2_3 } else { bl_16 };
    assert!(
        bl_ids.contains(&rel_winner),
        "Relegationssieger muss in der Bundesliga spielen"
    );
    assert!(
        bl2_ids.contains(&rel_loser),
        "Relegationsverlierer muss in der 2. Bundesliga spielen"
    );
}

#[test]
fn bundesliga_relegation_live_ticker_aggregate_tie_no_away_goals_penalties() {
    let sel = Selection {
        leagues: vec!["bundesliga".into(), "bundesliga2".into()],
        competitions: Vec::new(),
    };
    let mut state = GameState::new_embedded_with(77, Some(sel)).expect("new_embedded_with");
    let regular_steps = state.max_matchday();
    simulate_until_step(&mut state, regular_steps);

    let bl_16 = state.postseason[0].participants[0];
    let bl2_3 = state.postseason[0].participants[1];
    let bl_scorer = state.club_any(bl_16).unwrap().players[0].id;
    let bl2_scorer = state.club_any(bl2_3).unwrap().players[0].id;

    // Hinspiel beim Bundesligisten: 2:1 (Auswärtstor für bl2_3).
    let leg1_id = state.postseason[0].fixtures[0].id;
    let leg1_events = vec![
        Event {
            minute: 12,
            club_id: bl_16,
            kind: EventKind::Goal {
                scorer: bl_scorer,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
        Event {
            minute: 40,
            club_id: bl_16,
            kind: EventKind::Goal {
                scorer: bl_scorer,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
        Event {
            minute: 75,
            club_id: bl2_3,
            kind: EventKind::Goal {
                scorer: bl2_scorer,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
    ];
    state
        .submit_match_ext(leg1_id, leg1_events, None)
        .expect("submit leg 1");
    assert!(state.postseason[0].fixtures[0].winner.is_none());
    state.finish_matchday().expect("advance to leg 2");

    // Rückspiel beim Zweitligisten: 1:0 -> Gesamt 2:2 (trotz weniger Auswärtstoren KEINE Auswärtstorregel, sondern Elfmeterschießen!).
    let leg2_id = state.postseason[0].fixtures[1].id;
    let leg2_events = vec![Event {
        minute: 63,
        club_id: bl2_3,
        kind: EventKind::Goal {
            scorer: bl2_scorer,
            assist: None,
            penalty: false,
            own_goal: false,
        },
    }];
    state
        .submit_match_ext(leg2_id, leg2_events, Some(bl2_3))
        .expect("submit leg 2 with penalty winner");
    assert_eq!(state.postseason[0].fixtures[1].winner, Some(bl2_3));
    state.finish_matchday().expect("finish leg 2");
    assert!(state.season_over());

    let summary = state.season_summary().expect("summary");
    let pr = &summary.promotion_relegation[0];
    assert_eq!(pr.promoted.len(), 3);
    assert_eq!(pr.relegated.len(), 3);
    assert!(
        pr.playoff_note
            .as_deref()
            .unwrap_or("")
            .contains("2:2 ges. n. E."),
        "Erwartet Elfmeterschießen-Vermerk bei 2:2 ges., erhalten: {:?}",
        pr.playoff_note
    );

    state.advance_to_next_season().expect("advance");
    assert!(state
        .league("bundesliga")
        .unwrap()
        .clubs
        .iter()
        .any(|c| c.id == bl2_3));
    assert!(state
        .league("bundesliga2")
        .unwrap()
        .clubs
        .iter()
        .any(|c| c.id == bl_16));
}

#[test]
fn championship_laliga2_serieb_playoffs_determine_third_promoted_club() {
    let cases = [
        (
            "premier-league",
            "championship",
            20usize,
            24usize,
            "playoffs-championship",
        ),
        ("laliga", "laliga2", 20usize, 22usize, "playoffs-laliga2"),
        ("serie-a", "serie-b", 20usize, 20usize, "playoffs-serie-b"),
    ];

    for (upper_id, lower_id, upper_len, lower_len, expected_tie_id) in cases {
        let sel = Selection {
            leagues: vec![upper_id.into(), lower_id.into()],
            competitions: Vec::new(),
        };
        let mut state = GameState::new_embedded_with(123, Some(sel)).expect("new_embedded_with");
        let regular_steps = state.max_matchday();
        simulate_until_step(&mut state, regular_steps);

        assert!(
            !state.season_over(),
            "{lower_id} braucht Aufstiegs-Playoffs"
        );
        assert_eq!(state.max_matchday(), regular_steps + 2);
        assert_eq!(state.postseason.len(), 1);

        let lower_table = table::compute_table(state.league(lower_id).unwrap());
        let upper_table = table::compute_table(state.league(upper_id).unwrap());
        let expected_participants: Vec<_> = lower_table[2..6].iter().map(|r| r.club_id).collect();
        let tie = &state.postseason[0];
        assert_eq!(tie.id, expected_tie_id);
        assert_eq!(tie.kind, PostseasonKind::PromotionPlayoffs);
        assert_eq!(tie.participants, expected_participants);
        assert_eq!(tie.fixtures.len(), 2);
        // HF1: 3. vs. 6., HF2: 4. vs. 5.
        assert_eq!(tie.fixtures[0].home, expected_participants[0]);
        assert_eq!(tie.fixtures[0].away, expected_participants[3]);
        assert_eq!(tie.fixtures[1].home, expected_participants[1]);
        assert_eq!(tie.fixtures[1].away, expected_participants[2]);

        // Halbfinale spielen -> Finale wird erzeugt.
        state.finish_matchday().expect("finish semifinals");
        assert!(!state.season_over());
        assert_eq!(state.postseason[0].fixtures.len(), 3);
        let sf1_w = state.postseason[0].fixtures[0].winner.expect("HF1-Sieger");
        let sf2_w = state.postseason[0].fixtures[1].winner.expect("HF2-Sieger");
        let fin = &state.postseason[0].fixtures[2];
        assert_eq!(fin.home, sf1_w);
        assert_eq!(fin.away, sf2_w);

        // Finale spielen -> Saison beendet.
        state.finish_matchday().expect("finish final");
        assert!(state.season_over());
        let po_winner = state.postseason[0].fixtures[2]
            .winner
            .expect("Playoff-Final-Sieger");
        assert!(expected_participants.contains(&po_winner));

        let summary = state.season_summary().expect("season_summary");
        let pr = &summary.promotion_relegation[0];
        assert_eq!(pr.promoted.len(), 3);
        assert_eq!(pr.relegated.len(), 3);
        assert!(pr
            .playoff_note
            .as_deref()
            .unwrap_or("")
            .starts_with("Playoff-Sieger:"));

        let expected_promoted: HashSet<_> =
            [lower_table[0].club_id, lower_table[1].club_id, po_winner]
                .into_iter()
                .collect();
        let actual_promoted: HashSet<_> = pr.promoted.iter().map(|c| c.club_id).collect();
        assert_eq!(actual_promoted, expected_promoted);

        let expected_relegated: HashSet<_> = upper_table[upper_table.len() - 3..]
            .iter()
            .map(|r| r.club_id)
            .collect();
        let actual_relegated: HashSet<_> = pr.relegated.iter().map(|c| c.club_id).collect();
        assert_eq!(actual_relegated, expected_relegated);

        state.advance_to_next_season().expect("advance");
        assert_eq!(state.league(upper_id).unwrap().clubs.len(), upper_len);
        assert_eq!(state.league(lower_id).unwrap().clubs.len(), lower_len);
        assert!(
            state
                .league(upper_id)
                .unwrap()
                .clubs
                .iter()
                .any(|c| c.id == po_winner),
            "Playoff-Sieger muss in {upper_id} aufgestiegen sein"
        );
    }
}

#[test]
fn single_leagues_without_second_tier_skip_postseason() {
    let sel = Selection {
        leagues: vec!["ligue-1".into(), "eredivisie".into()],
        competitions: Vec::new(),
    };
    let mut state = GameState::new_embedded_with(55, Some(sel)).expect("new_embedded_with");
    let regular_steps = state.max_matchday();
    simulate_until_step(&mut state, regular_steps);

    assert!(state.season_over());
    assert!(state.postseason.is_empty());
    let summary = state.season_summary().expect("summary");
    assert!(summary.promotion_relegation.is_empty());
    let res = state.advance_to_next_season().expect("advance");
    assert_eq!(res.report.clubs_promoted_relegated, 0);
}

#[test]
fn v1_save_without_postseason_loads_cleanly() {
    let sel = Selection {
        leagues: vec!["bundesliga".into(), "bundesliga2".into()],
        competitions: Vec::new(),
    };
    let mut state = GameState::new_embedded_with(9, Some(sel)).expect("new_embedded_with");
    simulate_full_season(&mut state);
    state.advance_to_next_season().expect("advance");

    let saved = save::to_save_json(&state, Some("M5 Save".into()), None).expect("save");
    let mut raw: serde_json::Value = serde_json::from_str(&saved).unwrap();
    raw["state"].as_object_mut().unwrap().remove("postseason");
    if let Some(arr) = raw["state"]["season_history"].as_array_mut() {
        for hist in arr {
            if let Some(prs) = hist["promotion_relegation"].as_array_mut() {
                for pr in prs {
                    pr.as_object_mut().unwrap().remove("playoff_note");
                }
            }
        }
    }
    let loaded = save::from_save_json(&serde_json::to_string(&raw).unwrap())
        .expect("v1 save without postseason must load cleanly");
    assert!(loaded.state.postseason.is_empty());
    assert_eq!(loaded.state.season_history.len(), 1);
    assert!(loaded.state.season_history[0].promotion_relegation[0]
        .playoff_note
        .is_none());
}
