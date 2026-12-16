use serde_json::json;
use sim_core::api::dispatch;
use sim_core::model::*;
use sim_core::save::{from_save_json, parse_save_header, to_save_json, SAVE_SCHEMA_VERSION};
use sim_core::table::{compute_table, top_scorers};
use sim_core::GameState;

#[test]
fn save_roundtrip_preserves_full_state_tables_events_transfers_and_cups() {
    let sel = Selection {
        leagues: vec!["bundesliga".into(), "bundesliga2".into()],
        competitions: vec!["dfb-pokal".into(), "champions-league".into()],
    };
    let mut state = GameState::new_embedded_with(1337, Some(sel)).unwrap();

    // 1. Transfer durchführen (ligaübergreifend)
    let seller = state.league("bundesliga2").unwrap().clubs[0].clone();
    let buyer = state.league("bundesliga").unwrap().clubs[0].clone();
    let transfer_player = seller.players[0].clone();
    let transfer_rec = dispatch(
        &mut state,
        "transfer",
        json!({"player_id": transfer_player.id, "to_club_id": buyer.id}),
    )
    .unwrap();
    assert_eq!(
        transfer_rec["player_id"].as_u64(),
        Some(transfer_player.id as u64)
    );

    // 2. Ersten Schritt: ein Spiel per Live-Ticker eintragen (falls vorhanden), dann abschließen
    let step1_match = state
        .leagues
        .iter()
        .flat_map(|l| l.fixtures.iter())
        .chain(state.competitions.iter().flat_map(|c| c.fixtures.iter()))
        .find(|m| m.step == state.current_matchday && m.status == MatchStatus::Scheduled)
        .unwrap()
        .clone();

    let home_club = state.club_any(step1_match.home).unwrap().clone();
    let away_club = state.club_any(step1_match.away).unwrap().clone();
    let scorer = home_club.players[10].id;
    let assist = home_club.players[9].id;
    let carded = away_club.players[2].id;
    let ticker_events = vec![
        Event {
            minute: 18,
            club_id: home_club.id,
            kind: EventKind::Goal {
                scorer,
                assist: Some(assist),
                penalty: false,
                own_goal: false,
            },
        },
        Event {
            minute: 55,
            club_id: away_club.id,
            kind: EventKind::YellowCard { player: carded },
        },
    ];
    let (hg, ag) = state
        .submit_match_ext(step1_match.id, ticker_events.clone(), Some(home_club.id))
        .unwrap();
    assert_eq!((hg, ag), (1, 0));

    // Mehrere Schritte simulieren, damit Liga-Tabellen und Pokalrunden Fortschritt haben
    for _ in 0..4 {
        state.finish_matchday().unwrap();
    }

    // Vergleichswerte vor dem Export sichern
    let bl_table_before =
        serde_json::to_value(compute_table(state.league("bundesliga").unwrap())).unwrap();
    let bl_scorers_before =
        serde_json::to_value(top_scorers(&state, state.league("bundesliga").unwrap(), 15)).unwrap();
    let dfb_before = dispatch(&mut state, "competition", json!({"id": "dfb-pokal"})).unwrap();
    let cl_before = dispatch(&mut state, "competition", json!({"id": "champions-league"})).unwrap();
    let buyer_budget_before = state.club_any(buyer.id).unwrap().budget;
    let seller_budget_before = state.club_any(seller.id).unwrap().budget;
    let transfers_before = serde_json::to_value(&state.transfers).unwrap();

    // 3. Export via API & Core
    let exported = dispatch(
        &mut state,
        "export_save_json",
        json!({"name": "Teststand BL+Pokal", "saved_at": "2026-12-15T19:00:00Z"}),
    )
    .unwrap();
    let save_json = exported.as_str().unwrap();

    // Header-Inspektion prüfen
    let header = parse_save_header(save_json).unwrap();
    assert_eq!(header.schema_version, SAVE_SCHEMA_VERSION);
    assert_eq!(header.saved_at, "2026-12-15T19:00:00Z");
    assert_eq!(header.meta.name.as_deref(), Some("Teststand BL+Pokal"));
    assert_eq!(header.meta.matchday, state.current_matchday);
    assert_eq!(header.meta.total_steps, state.max_matchday());
    assert_eq!(header.meta.competitions_count, 4);
    assert!(header.meta.matches_played > 0);

    // 4. Import in komplett frischen State via API
    let mut restored = GameState::new_embedded(999);
    let overview_after = dispatch(
        &mut restored,
        "import_save_json",
        json!({"json": save_json}),
    )
    .unwrap();
    assert_eq!(
        overview_after["current_matchday"].as_u64(),
        Some(state.current_matchday as u64)
    );

    // Exakte Gleichheit prüfen
    assert_eq!(restored.seed, state.seed);
    assert_eq!(restored.current_matchday, state.current_matchday);
    assert_eq!(restored.selection, state.selection);
    assert_eq!(restored.calendar.len(), state.calendar.len());

    let bl_table_after =
        serde_json::to_value(compute_table(restored.league("bundesliga").unwrap())).unwrap();
    let bl_scorers_after = serde_json::to_value(top_scorers(
        &restored,
        restored.league("bundesliga").unwrap(),
        15,
    ))
    .unwrap();
    let dfb_after = dispatch(&mut restored, "competition", json!({"id": "dfb-pokal"})).unwrap();
    let cl_after = dispatch(
        &mut restored,
        "competition",
        json!({"id": "champions-league"}),
    )
    .unwrap();

    assert_eq!(bl_table_before, bl_table_after);
    assert_eq!(bl_scorers_before, bl_scorers_after);
    assert_eq!(dfb_before, dfb_after);
    assert_eq!(cl_before, cl_after);
    assert_eq!(
        restored.club_any(buyer.id).unwrap().budget,
        buyer_budget_before
    );
    assert_eq!(
        restored.club_any(seller.id).unwrap().budget,
        seller_budget_before
    );
    assert_eq!(
        serde_json::to_value(&restored.transfers).unwrap(),
        transfers_before
    );
    assert_eq!(
        restored.find_player(transfer_player.id).unwrap().0.id,
        buyer.id
    );

    // Live-Ticker-Spiel & Events prüfen
    let restored_match = restored
        .leagues
        .iter()
        .flat_map(|l| l.fixtures.iter())
        .chain(restored.competitions.iter().flat_map(|c| c.fixtures.iter()))
        .find(|m| m.id == step1_match.id)
        .unwrap();
    assert!(restored_match.manual);
    assert_eq!(
        (restored_match.home_goals, restored_match.away_goals),
        (1, 0)
    );
    assert_eq!(restored_match.events, ticker_events);

    // Determinismus nach Restore prüfen: nächster Spieltag muss exakt gleich laufen
    state.finish_matchday().unwrap();
    restored.finish_matchday().unwrap();
    assert_eq!(
        serde_json::to_string(&state).unwrap(),
        serde_json::to_string(&restored).unwrap()
    );
}

#[test]
fn full_20_competitions_save_json_size_check() {
    let mut state = GameState::new_embedded(1);
    state.finish_matchday().unwrap();
    let json_md1 = to_save_json(
        &state,
        Some("Volle Saison ST1".into()),
        Some("2026-12-15T19:00:00Z".into()),
    )
    .unwrap();
    println!(
        "Full 13-competition SaveFile JSON size (step 1): {} bytes ({:.2} KB / {:.2} MB)",
        json_md1.len(),
        json_md1.len() as f64 / 1024.0,
        json_md1.len() as f64 / (1024.0 * 1024.0)
    );
    let parsed = from_save_json(&json_md1).unwrap();
    assert_eq!(parsed.meta.competitions_count, 20);
    assert_eq!(parsed.state.current_matchday, 2);

    // Halbe Saison (37 Schritte) und volle Saison (74 Schritte) messen
    while state.current_matchday <= 37 && !state.season_over() {
        state.finish_matchday().unwrap();
    }
    let json_half = to_save_json(&state, Some("Halbsaison".into()), None).unwrap();
    println!(
        "Full 13-competition SaveFile JSON size (half season): {} bytes ({:.2} KB / {:.2} MB)",
        json_half.len(),
        json_half.len() as f64 / 1024.0,
        json_half.len() as f64 / (1024.0 * 1024.0)
    );

    while !state.season_over() {
        state.finish_matchday().unwrap();
    }
    let json_full = to_save_json(&state, Some("Vollsaison".into()), None).unwrap();
    println!(
        "Full 13-competition SaveFile JSON size (full season): {} bytes ({:.2} KB / {:.2} MB)",
        json_full.len(),
        json_full.len() as f64 / 1024.0,
        json_full.len() as f64 / (1024.0 * 1024.0)
    );
    // Bleibt schlank unter 12 MB (iPad/PWA-Budget inkl. FC-27-Detailattributen für 8.418 Spieler & 20 Wettbewerbe)
    assert!(
        json_full.len() < 12 * 1024 * 1024,
        "Vollsaison-Save zu groß: {} bytes",
        json_full.len()
    );
    let parsed_full = from_save_json(&json_full).unwrap();
    assert!(parsed_full.meta.season_over);
}

#[test]
fn backwards_compatible_with_legacy_v1_save_without_stats() {
    let mut state = GameState::new_embedded_leagues_only(7);
    state.finish_matchday().unwrap();
    let json_str = to_save_json(&state, Some("Alt".into()), None).unwrap();
    let mut raw: serde_json::Value = serde_json::from_str(&json_str).unwrap();

    // Entferne alle neuen `stats`-Felder von Matches und Players (simuliert alten v1-Save)
    if let Some(leagues) = raw["state"]["leagues"].as_array_mut() {
        for l in leagues {
            if let Some(fixtures) = l["fixtures"].as_array_mut() {
                for m in fixtures {
                    if let Some(obj) = m.as_object_mut() {
                        obj.remove("stats");
                    }
                }
            }
            if let Some(clubs) = l["clubs"].as_array_mut() {
                for c in clubs {
                    if let Some(players) = c["players"].as_array_mut() {
                        for p in players {
                            if let Some(obj) = p.as_object_mut() {
                                obj.remove("stats");
                            }
                        }
                    }
                }
            }
        }
    }

    let legacy_json = serde_json::to_string(&raw).unwrap();
    let loaded = from_save_json(&legacy_json).unwrap();
    assert_eq!(loaded.schema_version, SAVE_SCHEMA_VERSION);
    assert!(loaded.state.leagues[0]
        .fixtures
        .iter()
        .all(|m| m.stats.is_none()));
    assert!(loaded.state.leagues[0].clubs[0]
        .players
        .iter()
        .all(|p| p.stats == PlayerStats::default()));
}

#[test]
fn invalid_saves_return_clear_german_errors_without_panicking() {
    // Leere Eingabe
    let err = from_save_json("   ").unwrap_err();
    assert!(err.contains("leer"), "unexpected error: {err}");

    // Kaputtes JSON
    let err = from_save_json("{nicht-valide").unwrap_err();
    assert!(
        err.contains("Ungültige JSON-Datei"),
        "unexpected error: {err}"
    );

    // Kein Objekt
    let err = from_save_json("[1,2,3]").unwrap_err();
    assert!(err.contains("JSON-Objekt"), "unexpected error: {err}");

    // Fehlende schema_version
    let err = from_save_json(r#"{"meta":{},"state":{}}"#).unwrap_err();
    assert!(err.contains("schema_version"), "unexpected error: {err}");

    // Nicht unterstützte schema_version
    let err = from_save_json(r#"{"schema_version":99,"meta":{},"state":{}}"#).unwrap_err();
    assert!(
        err.contains("Nicht unterstützte Spielstand-Version 99"),
        "unexpected error: {err}"
    );

    // Fehlendes state-Feld
    let err = from_save_json(r#"{"schema_version":1,"meta":{}}"#).unwrap_err();
    assert!(err.contains("state"), "unexpected error: {err}");

    // Ungültige Struktur
    let err = from_save_json(
        r#"{"schema_version":1,"saved_at":"","meta":{"season_label":"2025/26","matchday":1,"total_steps":1,"competitions_count":1,"matches_played":0},"state":{"seed":1}}"#,
    )
    .unwrap_err();
    assert!(err.contains("ungültig"), "unexpected error: {err}");
}

#[test]
fn backwards_compatible_with_legacy_v1_save_positions() {
    let state = GameState::new_embedded_leagues_only(11);
    let json_str = to_save_json(&state, Some("LegacyPos".into()), None).unwrap();
    let mut raw: serde_json::Value = serde_json::from_str(&json_str).unwrap();

    // Ersetze die Positionen der ersten 4 Spieler des ersten Vereins durch alte v1-Kürzel GK/DF/MF/FW
    let players = raw["state"]["leagues"][0]["clubs"][0]["players"]
        .as_array_mut()
        .unwrap();
    players[0]["position"] = serde_json::json!("GK");
    players[1]["position"] = serde_json::json!("DF");
    players[2]["position"] = serde_json::json!("MF");
    players[3]["position"] = serde_json::json!("FW");

    let legacy_json = serde_json::to_string(&raw).unwrap();
    let loaded = from_save_json(&legacy_json).unwrap();
    let loaded_players = &loaded.state.leagues[0].clubs[0].players;
    assert_eq!(loaded_players[0].position, Position::TW);
    assert_eq!(loaded_players[1].position, Position::IV);
    assert_eq!(loaded_players[2].position, Position::DM);
    assert_eq!(loaded_players[3].position, Position::ST);
}

#[test]
fn backwards_compatible_with_legacy_v1_save_without_attributes_or_split_names() {
    let state = GameState::new_embedded_leagues_only(19);
    let json_str = to_save_json(&state, Some("LegacyNoAttrs".into()), None).unwrap();
    let mut raw: serde_json::Value = serde_json::from_str(&json_str).unwrap();

    if let Some(leagues) = raw["state"]["leagues"].as_array_mut() {
        for l in leagues {
            if let Some(clubs) = l["clubs"].as_array_mut() {
                for c in clubs {
                    if let Some(players) = c["players"].as_array_mut() {
                        for p in players {
                            if let Some(obj) = p.as_object_mut() {
                                obj.remove("attributes");
                                obj.remove("first_name");
                                obj.remove("last_name");
                            }
                        }
                    }
                }
            }
        }
    }

    let legacy_json = serde_json::to_string(&raw).unwrap();
    let loaded = from_save_json(&legacy_json).unwrap();
    for l in &loaded.state.leagues {
        for c in &l.clubs {
            for p in &c.players {
                assert!(
                    p.attributes.matches_position(p.position),
                    "Legacy-Fallback-Attribute passen nicht zu {:?} bei {}",
                    p.position,
                    p.name
                );
                assert!(p.attributes.all_in_range());
                assert!(!p.last_name.is_empty());
            }
        }
    }
}
