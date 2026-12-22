use serde_json::{json, Value};
use sim_core::api;
use sim_core::development::{self, DevelopmentPhase};
use sim_core::{
    GameState, MatchStatus, PlayerAttributes, PlayerStats, Position, PositionGroup, Selection,
};

fn bundesliga_state(seed: u64) -> GameState {
    let sel = Selection {
        leagues: vec!["bundesliga".into()],
        competitions: Vec::new(),
    };
    GameState::new_embedded_with(seed, Some(sel)).expect("bundesliga state")
}

#[test]
fn winter_update_triggers_exactly_once_at_winter_break() {
    let mut state = bundesliga_state(101);
    let trigger = development::winter_trigger_step(&state).expect("winter trigger step");
    assert!(
        (14..=19).contains(&trigger),
        "Winter-Trigger für Bundesliga sollte um die Winterpause liegen, war {trigger}"
    );
    assert!(!state.winter_update_done);
    assert!(state.last_development_report.is_none());

    let mut triggered_steps = Vec::new();
    while !state.season_over() {
        let sum = state.finish_matchday().expect("finish_matchday");
        if sum.winter_development_triggered {
            triggered_steps.push(sum.finished_matchday);
        }
    }

    assert_eq!(
        triggered_steps,
        vec![trigger],
        "Winter-Update darf exakt 1x am Trigger-Schritt auslösen"
    );
    assert!(state.winter_update_done);

    let report = state
        .last_development_report
        .as_ref()
        .expect("Winter-Report muss vorliegen");
    assert_eq!(report.phase, DevelopmentPhase::Winter);
    assert_eq!(report.phase_label, "Winterpause");
    assert_eq!(report.trigger_step, trigger);
    assert!(report.improved_count > 0, "Es muss reale Aufsteiger geben");
    assert!(report.declined_count > 0, "Es muss reale Absteiger geben");
    assert!(!report.top_risers.is_empty());
    assert!(!report.top_fallers.is_empty());

    for e in report.top_risers.iter().chain(report.top_fallers.iter()) {
        assert!(
            (-2..=3).contains(&e.delta),
            "Winter-Delta außerhalb [-2..+3]: {} ({})",
            e.player_name,
            e.delta
        );
        assert!((40..=99).contains(&e.new_overall));
        assert!(!e.reason.is_empty());
    }

    let report_id = report.id;

    // API-Befehl `development_report` liefert denselben Bericht zurück.
    let api_res = api::dispatch(&mut state, "development_report", json!({})).expect("api");
    assert_eq!(api_res["phase"], "winter");
    assert_eq!(api_res["id"], report_id);
}

#[test]
fn season_end_update_triggers_exactly_once_and_no_double_aging() {
    let mut state = bundesliga_state(202);
    // Alter einiger Spieler vor Saisonende merken (wird genau +1 bei Saisonwechsel).
    let sample_ages: Vec<(u32, u8)> = state.leagues[0].clubs[0]
        .players
        .iter()
        .filter(|p| p.age <= 28)
        .take(5)
        .map(|p| (p.id, p.age))
        .collect();

    while !state.season_over() {
        state.finish_matchday().expect("finish_matchday");
    }
    let winter_seq = state.development_report_seq;
    assert_eq!(winter_seq, 1);

    // Saisonwechsel ausführen -> Saisonabschluss-Update exakt 1x.
    let adv = state
        .advance_to_next_season()
        .expect("advance_to_next_season");
    assert_eq!(state.development_report_seq, 2);
    assert!(
        !state.winter_update_done,
        "Winter-Flag muss für neue Saison zurückgesetzt sein"
    );

    let dev_report = adv
        .development_report
        .as_ref()
        .expect("Saisonabschluss-Report");
    assert_eq!(dev_report.phase, DevelopmentPhase::SeasonEnd);
    assert_eq!(dev_report.phase_label, "Saisonabschluss");
    assert!(dev_report.improved_count > 0);
    assert!(dev_report.declined_count > 0);
    assert_eq!(adv.report.players_improved, dev_report.improved_count);
    assert_eq!(adv.report.players_declined, dev_report.declined_count);

    // Kein doppeltes Altern: jeder nicht zurückgetretene Spieler ist exakt +1 Jahr älter.
    for (pid, old_age) in sample_ages {
        if let Some((_, p)) = state.find_player(pid) {
            assert_eq!(
                p.age,
                old_age + 1,
                "Spieler {} darf nur genau 1 Jahr altern",
                p.name
            );
        }
    }

    // In Saison 2 löst das Winter-Update erneut genau 1x aus.
    let mut s2_winter_triggers = 0;
    while !state.season_over() {
        let sum = state.finish_matchday().expect("finish_matchday s2");
        if sum.winter_development_triggered {
            s2_winter_triggers += 1;
        }
    }
    assert_eq!(s2_winter_triggers, 1);
    assert_eq!(state.development_report_seq, 3);
}

#[test]
fn overperforming_young_striker_improves_overall_attributes_and_market_value() {
    let mut state = bundesliga_state(303);
    // 15 Spieltage simulieren, damit Team-Kontext vorhanden ist (vor Winter-Trigger? Oder danach testen).
    // Wir simulieren 10 Spieltage und setzen dem jungen Stürmer gezielt starke Hinrunden-Stats.
    for _ in 0..10 {
        state.finish_matchday().expect("finish_matchday");
    }

    let club = &mut state.leagues[0].clubs[0];
    let striker = club
        .players
        .iter_mut()
        .find(|p| p.position == Position::ST)
        .expect("ST im Kader");
    striker.age = 20;
    striker.overall = 72;
    striker.attributes = PlayerAttributes::from_overall(Position::ST, 72, 999);
    striker.market_value = sim_core::data::market_value_for_club(72, 20, 1, club.strength);
    striker.stats = PlayerStats {
        appearances: 10,
        goals: 12,
        assists: 4,
        yellow_cards: 1,
        red_cards: 0,
        duels_won: 45,
        duels_total: 80,
    };

    let pid = striker.id;
    let old_ovr = striker.overall;
    let old_mv = striker.market_value;
    let (old_shooting, old_finishing) = match striker.attributes {
        PlayerAttributes::Forward {
            main, finishing, ..
        } => (main.shooting, finishing),
        _ => panic!("ST muss Forward-Attribute haben"),
    };

    development::apply_winter_development(&mut state, 15);

    let (_, updated) = state.find_player(pid).expect("Spieler gefunden");
    assert!(
        updated.overall > old_ovr,
        "Überperformender 20j-Stürmer (72 OVR, 12 Tore) muss steigen: {} -> {}",
        old_ovr,
        updated.overall
    );
    assert!(
        updated.market_value > old_mv,
        "Marktwert muss nach Aufwertung steigen: {} -> {}",
        old_mv,
        updated.market_value
    );
    match updated.attributes {
        PlayerAttributes::Forward {
            main, finishing, ..
        } => {
            assert!(
                main.shooting >= old_shooting && finishing >= old_finishing,
                "Angriffsattribute müssen konsistent mitsteigen"
            );
        }
        _ => panic!("ST muss Forward-Attribute behalten"),
    }
    let delta = updated
        .last_development
        .as_ref()
        .expect("last_development gesetzt");
    assert!(delta.delta > 0);
    assert!(!delta.reason.is_empty());
}

#[test]
fn underperforming_older_player_declines_realistically() {
    let mut state = bundesliga_state(404);
    for _ in 0..12 {
        state.finish_matchday().expect("finish_matchday");
    }

    let club = &mut state.leagues[0].clubs[0];
    let veteran = club
        .players
        .iter_mut()
        .find(|p| p.position == Position::ST)
        .expect("ST im Kader");
    veteran.age = 35;
    veteran.overall = 86;
    veteran.attributes = PlayerAttributes::from_overall(Position::ST, 86, 777);
    veteran.market_value = sim_core::data::market_value_for_club(86, 35, 1, club.strength);
    veteran.stats = PlayerStats {
        appearances: 12,
        goals: 1,
        assists: 0,
        yellow_cards: 4,
        red_cards: 1,
        duels_won: 20,
        duels_total: 70,
    };

    let pid = veteran.id;
    let old_ovr = veteran.overall;
    let old_pace = match veteran.attributes {
        PlayerAttributes::Forward { main, .. } => main.pace,
        _ => panic!("Forward"),
    };

    development::apply_winter_development(&mut state, 15);

    let (_, updated) = state.find_player(pid).expect("Spieler gefunden");
    assert!(
        updated.overall < old_ovr,
        "Unterperformender 35j-Stürmer (86 OVR, 1 Tor) muss abgewertet werden: {} -> {}",
        old_ovr,
        updated.overall
    );
    match updated.attributes {
        PlayerAttributes::Forward { main, .. } => {
            assert!(
                main.pace <= old_pace,
                "Tempo eines 35j-Spielers sollte bei Abwertung sinken: {} -> {}",
                old_pace,
                main.pace
            );
        }
        _ => panic!("Forward"),
    }
    let delta = updated
        .last_development
        .as_ref()
        .expect("last_development gesetzt");
    assert!(delta.delta < 0);
}

#[test]
fn position_appropriate_updates_and_valid_bounds_across_all_groups() {
    let mut state = bundesliga_state(505);
    while !state.season_over() {
        state.finish_matchday().expect("finish_matchday");
    }

    let mut groups_changed = [false; 4];
    for club in &state.leagues[0].clubs {
        for p in &club.players {
            assert!(
                p.attributes.matches_position(p.position),
                "Attribut-Typ passt nicht zu Position {:?} bei {}",
                p.position,
                p.name
            );
            assert!(
                p.attributes.all_in_range(),
                "Attribute außerhalb 1..=99 bei {}",
                p.name
            );
            assert!(
                (100_000..=180_000_000).contains(&p.market_value),
                "Ungültiger Marktwert {} bei {}",
                p.market_value,
                p.name
            );
            if let Some(dev) = &p.last_development {
                assert!(
                    (40..=99).contains(&p.overall),
                    "Geändertes OVR {} außerhalb 40..=99 bei {}",
                    p.overall,
                    p.name
                );
                assert_eq!(dev.new_overall, p.overall);
                let idx = match p.position.line() {
                    PositionGroup::Torwart => 0,
                    PositionGroup::Verteidigung => 1,
                    PositionGroup::Mittelfeld => 2,
                    PositionGroup::Sturm => 3,
                };
                groups_changed[idx] = true;
            }
        }
    }

    assert!(
        groups_changed.iter().all(|&x| x),
        "Alle 4 Positionsgruppen (TW, ABW, MF, ST) müssen im Winter-Update erfasst werden: {:?}",
        groups_changed
    );

    // Auch nach Saisonabschluss-Rollover müssen alle Werte und Grenzen valide bleiben.
    let _ = state.advance_to_next_season().expect("advance_season");
    for club in &state.leagues[0].clubs {
        for p in &club.players {
            assert!(p.attributes.matches_position(p.position));
            assert!(p.attributes.all_in_range());
            assert!((40..=99).contains(&p.overall));
            assert!((100_000..=180_000_000).contains(&p.market_value));
        }
    }
}

#[test]
fn legacy_savegame_json_without_development_fields_deserializes_cleanly() {
    let mut state = bundesliga_state(606);
    // 2 Spieltage spielen, damit echter Save-Zustand vorliegt.
    state.finish_matchday().expect("md1");
    state.finish_matchday().expect("md2");

    let mut val: Value = serde_json::to_value(&state).expect("to_value");
    let obj = val.as_object_mut().expect("root object");
    obj.remove("winter_update_done");
    obj.remove("development_report_seq");
    obj.remove("last_development_report");

    if let Some(leagues) = obj.get_mut("leagues").and_then(|v| v.as_array_mut()) {
        for lg in leagues {
            if let Some(clubs) = lg.get_mut("clubs").and_then(|v| v.as_array_mut()) {
                for c in clubs {
                    if let Some(players) = c.get_mut("players").and_then(|v| v.as_array_mut()) {
                        for p in players {
                            if let Some(po) = p.as_object_mut() {
                                po.remove("last_development");
                            }
                        }
                    }
                }
            }
        }
    }

    let raw = serde_json::to_string(&val).expect("to_string");
    let restored: GameState = serde_json::from_str(&raw).expect("Legacy-Save muss laden");
    assert!(!restored.winter_update_done);
    assert_eq!(restored.development_report_seq, 0);
    assert!(restored.last_development_report.is_none());
    assert!(restored.leagues[0]
        .fixtures
        .iter()
        .any(|m| m.status == MatchStatus::Played));
    assert!(restored.leagues[0].clubs[0]
        .players
        .iter()
        .all(|p| p.last_development.is_none()));
}
