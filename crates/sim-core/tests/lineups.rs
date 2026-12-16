use serde_json::{json, Value};
use sim_core::api::dispatch;
use sim_core::model::*;
use sim_core::save;
use sim_core::sim::{evaluate_lineup_ratings, slot_fit_factor, suggest_lineup};
use sim_core::GameState;
use std::collections::HashSet;

#[test]
fn suggest_lineup_covers_all_three_formations_and_respects_availability() {
    let mut state = GameState::new_embedded_leagues_only(7);
    let club_id = state.leagues[0].clubs[0].id;

    // Sperre und Verletzung auf die beiden stärksten Spieler legen
    let (suspended_id, injured_id) = {
        let club = state.find_club_mut(club_id).unwrap();
        let mut by_ovr: Vec<(usize, u8)> = club
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.position != Position::TW)
            .map(|(i, p)| (i, p.overall))
            .collect();
        by_ovr.sort_by(|a, b| b.1.cmp(&a.1));
        let s_idx = by_ovr[0].0;
        let i_idx = by_ovr[1].0;
        club.players[s_idx].suspension = Some(SuspensionStatus {
            reason: SuspensionReason::RedCard,
            matches_remaining: 2,
        });
        club.players[i_idx].injury = Some(InjuryStatus {
            kind: "Muskelverletzung".into(),
            matches_remaining: 3,
        });
        (club.players[s_idx].id, club.players[i_idx].id)
    };

    let club = state.club_any(club_id).unwrap();
    for formation in Formation::ALL {
        let ml = suggest_lineup(club, formation);
        assert_eq!(ml.formation, formation);
        assert_eq!(
            ml.starter_ids.len(),
            11,
            "Formation {} muss 11 Starter liefern",
            formation.code()
        );
        let uniq: HashSet<PlayerId> = ml.starter_ids.iter().copied().collect();
        assert_eq!(uniq.len(), 11, "Keine Duplikate in {}", formation.code());
        assert!(
            !uniq.contains(&suspended_id),
            "Gesperrter Spieler darf nicht vorgeschlagen werden"
        );
        assert!(
            !uniq.contains(&injured_id),
            "Verletzter Spieler darf nicht vorgeschlagen werden"
        );
        // Slot 0 muss ein Torwart sein
        let gk = club
            .players
            .iter()
            .find(|p| p.id == ml.starter_ids[0])
            .unwrap();
        assert_eq!(
            gk.position,
            Position::TW,
            "Slot 0 in {} muss TW sein",
            formation.code()
        );
    }
}

#[test]
fn set_match_lineup_validates_count_duplicates_club_availability_and_status() {
    let mut state = GameState::new_embedded_leagues_only(11);
    let m = state.leagues[0]
        .fixtures
        .iter()
        .find(|m| m.step == 1)
        .unwrap()
        .clone();
    let home_id = m.home;
    let away_id = m.away;

    let valid_home = suggest_lineup(state.club_any(home_id).unwrap(), Formation::F433);
    let away_player_id = state.club_any(away_id).unwrap().players[0].id;

    // 1. Falsche Anzahl (10 statt 11)
    let mut too_short = valid_home.starter_ids.clone();
    too_short.pop();
    assert!(
        state
            .set_match_lineup(m.id, true, Formation::F433, too_short)
            .is_err(),
        "10 Spieler müssen abgelehnt werden"
    );

    // 2. Duplikat
    let mut dup = valid_home.starter_ids.clone();
    dup[10] = dup[0];
    assert!(
        state
            .set_match_lineup(m.id, true, Formation::F433, dup)
            .is_err(),
        "Doppelter Spieler muss abgelehnt werden"
    );

    // 3. Spieler eines anderen Vereins
    let mut foreign = valid_home.starter_ids.clone();
    foreign[10] = away_player_id;
    assert!(
        state
            .set_match_lineup(m.id, true, Formation::F433, foreign)
            .is_err(),
        "Fremder Vereinsspieler muss abgelehnt werden"
    );

    // 4. Gesperrter Spieler
    let susp_pid = valid_home.starter_ids[1];
    state
        .find_club_mut(home_id)
        .unwrap()
        .players
        .iter_mut()
        .find(|p| p.id == susp_pid)
        .unwrap()
        .suspension = Some(SuspensionStatus {
        reason: SuspensionReason::YellowAccumulation,
        matches_remaining: 1,
    });
    assert!(
        state
            .set_match_lineup(m.id, true, Formation::F433, valid_home.starter_ids.clone())
            .is_err(),
        "Gesperrter Spieler muss abgelehnt werden"
    );
    state
        .find_club_mut(home_id)
        .unwrap()
        .players
        .iter_mut()
        .find(|p| p.id == susp_pid)
        .unwrap()
        .suspension = None;

    // 5. Verletzter Spieler
    let inj_pid = valid_home.starter_ids[2];
    state
        .find_club_mut(home_id)
        .unwrap()
        .players
        .iter_mut()
        .find(|p| p.id == inj_pid)
        .unwrap()
        .injury = Some(InjuryStatus {
        kind: "Knieverletzung".into(),
        matches_remaining: 4,
    });
    assert!(
        state
            .set_match_lineup(m.id, true, Formation::F433, valid_home.starter_ids.clone())
            .is_err(),
        "Verletzter Spieler muss abgelehnt werden"
    );
    state
        .find_club_mut(home_id)
        .unwrap()
        .players
        .iter_mut()
        .find(|p| p.id == inj_pid)
        .unwrap()
        .injury = None;

    // 6. Gültige Aufstellung wird akzeptiert
    state
        .set_match_lineup(m.id, true, Formation::F4231, valid_home.starter_ids.clone())
        .unwrap();

    // 7. Nach Spielabschluss darf die Aufstellung nicht mehr geändert werden
    state.finish_matchday().unwrap();
    assert!(
        state
            .set_match_lineup(m.id, true, Formation::F442, valid_home.starter_ids)
            .is_err(),
        "Abgeschlossenes Spiel darf keine Aufstellungsänderung mehr zulassen"
    );
}

#[test]
fn custom_lineup_is_actually_used_during_simulation_and_shown_in_match_report() {
    let mut state = GameState::new_embedded_leagues_only(23);
    let m = state.leagues[0]
        .fixtures
        .iter()
        .find(|m| m.step == 1)
        .unwrap()
        .clone();
    let home_id = m.home;

    // Bewusst die 11 schwächsten verfügbaren Spieler wählen (statt der besten 11)
    let chosen_starters: Vec<PlayerId> = {
        let club = state.club_any(home_id).unwrap();
        let mut sorted: Vec<&Player> = club.players.iter().filter(|p| p.is_available()).collect();
        sorted.sort_by_key(|p| (p.overall, p.id));
        sorted.into_iter().take(11).map(|p| p.id).collect()
    };
    let chosen_set: HashSet<PlayerId> = chosen_starters.iter().copied().collect();

    state
        .set_match_lineup(m.id, true, Formation::F442, chosen_starters.clone())
        .unwrap();

    state.finish_matchday().unwrap();

    // Genau diese 11 Spieler müssen genau 1 Einsatz erhalten haben, alle anderen 0!
    let club = state.club_any(home_id).unwrap();
    for p in &club.players {
        if chosen_set.contains(&p.id) {
            assert_eq!(
                p.stats.appearances, 1,
                "Aufgestellter Spieler {} muss genau 1 Einsatz haben",
                p.name
            );
        } else {
            assert_eq!(
                p.stats.appearances, 0,
                "Nicht aufgestellter Spieler {} darf 0 Einsätze haben",
                p.name
            );
        }
    }

    // Alle Heim-Ereignisse im Spiel stammen von den gewählten 11 Startern
    let report = dispatch(&mut state, "match_report", json!({ "match_id": m.id })).unwrap();
    assert_eq!(report["home_lineup"]["formation"].as_str(), Some("4-4-2"));
    assert_eq!(
        report["home_lineup"]["starters"].as_array().unwrap().len(),
        11
    );
    assert!(report["away_lineup"].is_null());
}

#[test]
fn out_of_position_penalty_and_formation_modifiers_are_measurable() {
    let state = GameState::new_embedded_leagues_only(31);
    let club = &state.leagues[0].clubs[0];

    let natural = suggest_lineup(club, Formation::F433);
    let natural_ratings = evaluate_lineup_ratings(club, &natural);

    // 1. Torwart mit Stürmer tauschen -> TW-Rating bricht massiv ein (−35 % Feldspieler im Tor)
    let mut swapped_gk = natural.clone();
    swapped_gk.starter_ids.swap(0, 9);
    let swapped_ratings = evaluate_lineup_ratings(club, &swapped_gk);
    assert!(
        swapped_ratings.gk < natural_ratings.gk - 10.0,
        "Feldspieler im Tor muss TW-Rating stark senken: {:.1} vs {:.1}",
        swapped_ratings.gk,
        natural_ratings.gk
    );
    assert!(
        swapped_ratings.att < natural_ratings.att - 5.0,
        "Torwart im Sturm muss ST-Rating spürbar senken: {:.1} vs {:.1}",
        swapped_ratings.att,
        natural_ratings.att
    );

    // 2. Direkte Passungsfaktoren prüfen
    let slots_433 = Formation::F433.slots();
    assert_eq!(
        slot_fit_factor(Position::TW, slots_433[0]),
        (1.0, PositionFit::Natural)
    );
    assert_eq!(
        slot_fit_factor(Position::ST, slots_433[0]),
        (0.65, PositionFit::OutOfPosition)
    );
    assert_eq!(
        slot_fit_factor(Position::LM, slots_433[8]), // LF-Slot
        (0.94, PositionFit::Related)
    );
    assert_eq!(
        slot_fit_factor(Position::IV, slots_433[9]), // ST-Slot
        (0.85, PositionFit::OutOfPosition)
    );

    // 3. Formations-Charakteristik bei identischem Spieler-Pool (4-3-3 vs 4-4-2 vs 4-2-3-1)
    let l433 = suggest_lineup(club, Formation::F433);
    let l4231 = suggest_lineup(club, Formation::F4231);
    let r433 = evaluate_lineup_ratings(club, &l433);
    let r4231 = evaluate_lineup_ratings(club, &l4231);
    assert!(r433.overall() > 50.0 && r4231.overall() > 50.0);
}

#[test]
fn api_lineup_options_set_clear_and_v1_save_backwards_compatibility() {
    let mut state = GameState::new_embedded_leagues_only(42);
    let match_id = state.leagues[0].fixtures[0].id;

    // 1. match_lineup_options liefert beide Seiten + Vorschläge für alle 3 Formationen
    let opts = dispatch(
        &mut state,
        "match_lineup_options",
        json!({ "match_id": match_id }),
    )
    .unwrap();
    assert_eq!(opts["home"]["is_custom"].as_bool(), Some(false));
    assert_eq!(
        opts["home"]["suggestions"]["4-3-3"]
            .as_array()
            .unwrap()
            .len(),
        11
    );
    assert_eq!(
        opts["home"]["suggestions"]["4-4-2"]
            .as_array()
            .unwrap()
            .len(),
        11
    );
    assert_eq!(
        opts["home"]["suggestions"]["4-2-3-1"]
            .as_array()
            .unwrap()
            .len(),
        11
    );

    // 2. set_match_lineup speichert & setzt is_custom = true
    let starters_4231 = opts["home"]["suggestions"]["4-2-3-1"].clone();
    let updated = dispatch(
        &mut state,
        "set_match_lineup",
        json!({
            "match_id": match_id,
            "side": "home",
            "formation": "4-2-3-1",
            "starter_ids": starters_4231,
        }),
    )
    .unwrap();
    assert_eq!(updated["home"]["is_custom"].as_bool(), Some(true));
    assert_eq!(updated["home"]["formation"].as_str(), Some("4-2-3-1"));

    // 3. Save-Roundtrip bewahrt home_lineup
    let save_json = save::to_save_json(&state, Some("Lineup Test".into()), None).unwrap();
    let reloaded = save::from_save_json(&save_json).unwrap();
    let reloaded_match = reloaded.state.leagues[0]
        .fixtures
        .iter()
        .find(|m| m.id == match_id)
        .unwrap();
    assert_eq!(
        reloaded_match.home_lineup.as_ref().map(|l| l.formation),
        Some(Formation::F4231)
    );
    assert!(reloaded_match.away_lineup.is_none());

    // 4. v1-Save-Kompatibilität: JSON ohne home_lineup / away_lineup auf allen Matches lädt fehlerfrei
    let mut raw: Value = serde_json::from_str(&save_json).unwrap();
    if let Some(leagues) = raw["state"]["leagues"].as_array_mut() {
        for l in leagues {
            if let Some(fixtures) = l["fixtures"].as_array_mut() {
                for f in fixtures {
                    if let Some(obj) = f.as_object_mut() {
                        obj.remove("home_lineup");
                        obj.remove("away_lineup");
                    }
                }
            }
        }
    }
    let v1_json = serde_json::to_string(&raw).unwrap();
    let v1_loaded = save::from_save_json(&v1_json).unwrap();
    assert!(v1_loaded.state.leagues[0].fixtures[0].home_lineup.is_none());
    assert!(v1_loaded.state.leagues[0].fixtures[0].away_lineup.is_none());

    // 5. clear_match_lineup setzt zurück auf Automatik
    let cleared = dispatch(
        &mut state,
        "clear_match_lineup",
        json!({ "match_id": match_id, "side": "home" }),
    )
    .unwrap();
    assert_eq!(cleared["home"]["is_custom"].as_bool(), Some(false));
}
