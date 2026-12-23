use serde_json::json;
use sim_core::api;
use sim_core::editor::{self, CustomDatabase, EditPlayerInput, NewPlayerInput};
use sim_core::{GameState, PlayerAttributes, Position, Selection};

fn valid_forward_attrs() -> serde_json::Value {
    json!({
        "kind": "forward",
        "pace": 84,
        "shooting": 82,
        "passing": 73,
        "dribbling": 80,
        "defending": 40,
        "physicality": 76,
        "crossing": 70,
        "finishing": 85,
        "heading_accuracy": 79,
        "short_passing": 75,
        "volleys": 78
    })
}

fn valid_input() -> NewPlayerInput {
    NewPlayerInput {
        name: Some("Lukas Testspieler".into()),
        first_name: None,
        last_name: None,
        position: Some("ST".into()),
        birth_date: Some("2004-02-29".into()), // gültiges Schaltjahr-Datum -> 22 Jahre am 01.08.2026
        strength: Some(81),
        market_value: Some(18_500_000),
        contract_until: Some(2030),
        attributes: Some(valid_forward_attrs()),
    }
}

#[test]
fn lists_all_363_clubs_with_search_and_league_filter() {
    let db = CustomDatabase::default();
    let all = editor::list_clubs(&db, None, None).unwrap();
    assert_eq!(
        all.len(),
        363,
        "20 Ligen (352) + 11 CL/EL-Externe = 363 Vereine"
    );

    let bayern = editor::list_clubs(&db, Some("bayern"), None).unwrap();
    assert_eq!(bayern.len(), 1);
    assert_eq!(bayern[0].club_name, "FC Bayern München");
    assert_eq!(bayern[0].league_id, "bundesliga");
    assert!(!bayern[0].modified);

    let externals = editor::list_clubs(&db, None, Some("extern")).unwrap();
    assert_eq!(externals.len(), 11);
    assert!(externals.iter().all(|c| c.league_id == "extern"));
}

#[test]
fn validation_rejects_incomplete_or_invalid_player_inputs() {
    let mut db = CustomDatabase::default();
    let club = "FC Bayern München";

    // Komplett leer -> abgelehnt
    let err = editor::add_player(&mut db, club, &NewPlayerInput::default()).unwrap_err();
    assert!(err.contains("Spielernamen"), "err={err}");
    assert!(err.contains("Position"), "err={err}");
    assert!(err.contains("Geburtsdatum"), "err={err}");
    assert!(err.contains("Marktwert"), "err={err}");
    assert!(err.contains("Vertragsende"), "err={err}");

    // Zu kurzer Name (1 Zeichen)
    let mut inp = valid_input();
    inp.name = Some("A".into());
    assert!(editor::add_player(&mut db, club, &inp)
        .unwrap_err()
        .contains("mindestens 2 Zeichen"));

    // Zu langer Name (> 80 Zeichen)
    let mut inp = valid_input();
    inp.name = Some("X".repeat(81));
    assert!(editor::add_player(&mut db, club, &inp)
        .unwrap_err()
        .contains("höchstens 80 Zeichen"));

    // Ungültige Position (auch englische Aliase wie GK werden im Editor strikt abgelehnt)
    for bad_pos in ["", "GK", "XX", "MITTELFELD"] {
        let mut inp = valid_input();
        inp.position = Some(bad_pos.into());
        assert!(
            editor::add_player(&mut db, club, &inp).is_err(),
            "Position '{bad_pos}' muss abgelehnt werden"
        );
    }

    // Ungültiges Geburtsdatum: Nicht-Schaltjahr 2025-02-29, ungültiger Monat, zu jung, zu alt
    for bad_date in [
        "",
        "2025-02-29",
        "2000-13-01",
        "2000-04-31",
        "2015-01-01", // 11 Jahre -> zu jung
        "1970-01-01", // 56 Jahre -> zu alt
        "01.01.2000",
    ] {
        let mut inp = valid_input();
        inp.birth_date = Some(bad_date.into());
        assert!(
            editor::add_player(&mut db, club, &inp).is_err(),
            "Datum '{bad_date}' muss abgelehnt werden"
        );
    }

    // Marktwert <= 0 oder außerhalb 100_000..=500_000_000
    for bad_mv in [0, -100_000, 50_000, 600_000_000] {
        let mut inp = valid_input();
        inp.market_value = Some(bad_mv);
        assert!(editor::add_player(&mut db, club, &inp).is_err());
    }

    // Vertragsende außerhalb 2027..=2036 oder fehlend
    for bad_cu in [None, Some(2025), Some(2026), Some(2037)] {
        let mut inp = valid_input();
        inp.contract_until = bad_cu;
        assert!(
            editor::add_player(&mut db, club, &inp).is_err(),
            "contract_until {:?} muss abgelehnt werden",
            bad_cu
        );
    }

    // Gültiger Spieler wird akzeptiert
    let (detail, entry) = editor::add_player(&mut db, club, &valid_input()).unwrap();
    assert!(detail.modified);
    assert_eq!(detail.added_count, 1);
    assert_eq!(entry.position, Position::ST);

    // Duplikat (case-insensitive Name + gleiches Geburtsdatum) im selben Verein wird abgelehnt
    let mut dup = valid_input();
    dup.name = Some("lukas testspieler".into());
    let dup_err = editor::add_player(&mut db, club, &dup).unwrap_err();
    assert!(
        dup_err.contains("existiert in diesem Verein bereits"),
        "err={dup_err}"
    );
}

#[test]
fn add_and_remove_persist_across_json_roundtrip_and_new_season() {
    let mut db = CustomDatabase::default();
    let club = "FC Schalke 04";
    let before = editor::get_club(&db, club).unwrap();
    let base_count = before.player_count;

    // Einen Basis-Feldspieler entfernen
    let to_remove = before
        .players
        .iter()
        .find(|p| p.position != Position::TW)
        .unwrap()
        .clone();
    let (after_remove, _) = editor::remove_player(&mut db, club, &to_remove.player_key).unwrap();
    assert_eq!(after_remove.player_count, base_count - 1);
    assert_eq!(after_remove.removed_count, 1);

    // Einen neuen Spieler hinzufügen
    let (after_add, added) = editor::add_player(&mut db, club, &valid_input()).unwrap();
    assert_eq!(after_add.player_count, base_count);
    assert_eq!(after_add.added_count, 1);
    assert_eq!(after_add.removed_count, 1);

    // JSON-Roundtrip der CustomDatabase
    let json_str = db.to_json().unwrap();
    let restored = CustomDatabase::from_json(&json_str).unwrap();
    assert_eq!(restored, db);

    // Neue Saison mit Overrides starten
    let sel = Selection {
        leagues: vec![before.league_id.clone()],
        competitions: vec![],
    };
    let state = GameState::new_with_overrides(42, Some(sel), &restored).unwrap();
    let s04 = state.leagues[0]
        .clubs
        .iter()
        .find(|c| c.name == club)
        .unwrap();

    // Entfernter Basis-Spieler fehlt dauerhaft
    assert!(
        !s04.players
            .iter()
            .any(|p| p.name == to_remove.name && p.birth_date == to_remove.birth_date),
        "Entfernter Spieler darf in neuer Saison nicht mehr vorhanden sein"
    );

    // Hinzugefügter Spieler ist exakt vorhanden (mit dynamisch aus Attributen berechnetem OVR)
    let found = s04
        .players
        .iter()
        .find(|p| p.name == added.name)
        .expect("Neuer Spieler muss in neuer Saison vorhanden sein");
    assert_eq!(found.position, Position::ST);
    assert_eq!(found.age, 22);
    assert_eq!(found.birth_date.as_deref(), Some("2004-02-29"));
    assert_eq!(
        found.overall,
        found.attributes.compute_overall(Position::ST)
    );
    assert_eq!(found.overall, added.strength);
    assert_eq!(found.market_value, 18_500_000);

    // Eigenen Spieler wieder entfernen -> verschwindet aus added_players
    let mut db2 = restored;
    let (after_rm_custom, _) = editor::remove_player(&mut db2, club, &added.id).unwrap();
    assert_eq!(after_rm_custom.added_count, 0);
    assert_eq!(after_rm_custom.removed_count, 1);
}

#[test]
fn removal_protects_minimum_squad_size_and_last_goalkeeper() {
    let mut db = CustomDatabase::default();
    let club = "FC Bayern München";
    let detail = editor::get_club(&db, club).unwrap();

    // Alle Torhüter bis auf den letzten entfernen -> letzter TW muss geschützt sein
    let gks: Vec<_> = detail
        .players
        .iter()
        .filter(|p| p.position == Position::TW)
        .cloned()
        .collect();
    assert!(gks.len() >= 2);
    for gk in &gks[..gks.len() - 1] {
        editor::remove_player(&mut db, club, &gk.player_key).unwrap();
    }
    let last_gk = gks.last().unwrap();
    let gk_err = editor::remove_player(&mut db, club, &last_gk.player_key).unwrap_err();
    assert!(
        gk_err.contains("Mindestens ein Torwart"),
        "Erwarteter TW-Schutz, bekam: {gk_err}"
    );

    // Feldspieler bis genau 11 Gesamtspieler entfernen -> weiterer Versuch wird geblockt
    loop {
        let cur = editor::get_club(&db, club).unwrap();
        if cur.player_count <= 11 {
            break;
        }
        let field = cur
            .players
            .iter()
            .find(|p| p.position != Position::TW)
            .unwrap()
            .clone();
        editor::remove_player(&mut db, club, &field.player_key).unwrap();
    }
    let cur = editor::get_club(&db, club).unwrap();
    assert_eq!(cur.player_count, 11);
    let any_field = cur
        .players
        .iter()
        .find(|p| p.position != Position::TW)
        .unwrap()
        .clone();
    let min_err = editor::remove_player(&mut db, club, &any_field.player_key).unwrap_err();
    assert!(
        min_err.contains("Mindestkader"),
        "Erwarteter Mindestkader-Schutz, bekam: {min_err}"
    );

    // Reset stellt Original-Kader komplett wieder her
    let reset = editor::reset_club(&mut db, club).unwrap();
    assert!(!reset.modified);
    assert_eq!(reset.player_count, detail.player_count);
    assert!(db.is_empty());
}

#[test]
fn api_dispatch_with_db_applies_overrides_to_new_game_and_live_state() {
    let mut state = GameState::new_embedded(1);
    let mut db = CustomDatabase::default();

    // Spieler per API hinzufügen -> wird auch im laufenden State übernommen
    let added = api::dispatch_with_db(
        &mut state,
        &mut db,
        "editor_add_player",
        json!({
            "club_name": "FC Bayern München",
            "name": "API Neuzugang",
            "position": "OM",
            "birth_date": "2002-05-10",
            "strength": 84,
            "market_value": 25_000_000,
            "contract_until": 2030,
            "attributes": {
                "kind": "midfielder",
                "pace": 82,
                "shooting": 80,
                "passing": 86,
                "dribbling": 87,
                "defending": 58,
                "physicality": 71,
                "skill_dribbling": 88,
                "curve": 83,
                "fk_accuracy": 79,
                "long_passing": 84,
                "ball_control": 87
            }
        }),
    )
    .unwrap();
    assert_eq!(added["live_synced"], json!(true));
    assert!(state.leagues[0]
        .clubs
        .iter()
        .find(|c| c.name == "FC Bayern München")
        .unwrap()
        .players
        .iter()
        .any(|p| p.name == "API Neuzugang"));

    // Neue Saison per API starten -> Spieler bleibt automatisch enthalten
    api::dispatch_with_db(
        &mut state,
        &mut db,
        "new_game",
        json!({ "seed": 99, "leagues": ["bundesliga"], "competitions": [] }),
    )
    .unwrap();
    assert!(state.leagues[0]
        .clubs
        .iter()
        .find(|c| c.name == "FC Bayern München")
        .unwrap()
        .players
        .iter()
        .any(|p| p.name == "API Neuzugang" && p.position == Position::OM));

    // Reset all per API
    api::dispatch_with_db(&mut state, &mut db, "editor_reset_all", json!({})).unwrap();
    assert!(db.is_empty());
}

#[test]
fn editor_validates_position_attributes_and_stage_names_and_loads_legacy_overrides() {
    let mut db = CustomDatabase::default();
    let club = "FC Bayern München";

    // 1. Fehlende Detailwerte -> abgelehnt
    let mut missing = valid_input();
    missing.attributes = None;
    let err = editor::add_player(&mut db, club, &missing).unwrap_err();
    assert!(err.contains("Detailwerte"), "err={err}");

    // 2. Falscher Attribut-Typ für Position (TW-Werte für ST) -> abgelehnt
    let mut wrong_kind = valid_input();
    wrong_kind.attributes = Some(json!({
        "kind": "goalkeeper",
        "diving": 80,
        "handling": 80,
        "kicking": 80,
        "positioning": 80,
        "reflexes": 80
    }));
    let err = editor::add_player(&mut db, club, &wrong_kind).unwrap_err();
    assert!(err.contains("passen nicht zur Position"), "err={err}");

    // 3. Wert außerhalb 1..=99 -> abgelehnt
    let mut bad_val = valid_input();
    bad_val.attributes = Some(json!({
        "kind": "forward",
        "pace": 100,
        "shooting": 80,
        "passing": 70,
        "dribbling": 80,
        "defending": 40,
        "physicality": 75,
        "crossing": 70,
        "finishing": 85,
        "heading_accuracy": 75,
        "short_passing": 72,
        "volleys": 77
    }));
    let err = editor::add_player(&mut db, club, &bad_val).unwrap_err();
    assert!(err.contains("Tempo"), "err={err}");

    // 4. Künstlername (leerer Vorname erlaubt!) + gültige Torwartwerte
    let stage_name_gk = NewPlayerInput {
        name: None,
        first_name: Some("".into()),
        last_name: Some("Dida".into()),
        position: Some("TW".into()),
        birth_date: Some("2000-07-07".into()),
        strength: Some(84),
        market_value: Some(18_000_000),
        contract_until: Some(2029),
        attributes: Some(json!({
            "kind": "goalkeeper",
            "diving": 86,
            "handling": 83,
            "kicking": 79,
            "positioning": 84,
            "reflexes": 87
        })),
    };
    let (_, entry) = editor::add_player(&mut db, club, &stage_name_gk).unwrap();
    assert_eq!(entry.name, "Dida");
    assert_eq!(entry.first_name, "");
    assert_eq!(entry.last_name, "Dida");
    assert!(entry.effective_attributes().matches_position(Position::TW));

    // 5. Abwärtskompatibilität: alter Custom-Override ohne attributes / first_name / last_name lädt sauber
    let legacy_json = r#"{
        "schema_version": 1,
        "clubs": {
            "FC Bayern München": {
                "added_players": [
                    {
                        "id": "custom:legacy01",
                        "name": "Max Altbestand",
                        "position": "IV",
                        "birth_date": "1999-04-12",
                        "strength": 79,
                        "market_value": 10000000
                    }
                ],
                "removed_player_keys": []
            }
        }
    }"#;
    let legacy_db = CustomDatabase::from_json(legacy_json).unwrap();
    let detail = editor::get_club(&legacy_db, club).unwrap();
    let legacy_p = detail
        .players
        .iter()
        .find(|p| p.name == "Max Altbestand")
        .expect("Legacy-Custom-Spieler geladen");
    assert_eq!(legacy_p.first_name, "Max");
    assert_eq!(legacy_p.last_name, "Altbestand");
    assert_eq!(legacy_p.contract_until, 2029);
    assert!(legacy_p.attributes.matches_position(Position::IV));
    assert!(legacy_p.attributes.all_in_range());
}

#[test]
fn edit_existing_base_and_custom_player_recomputes_ovr_and_persists() {
    let mut db = CustomDatabase::default();
    let club = "FC Bayern München";
    let detail = editor::get_club(&db, club).unwrap();
    let base_gk = detail
        .players
        .iter()
        .find(|p| p.position == Position::TW)
        .unwrap()
        .clone();

    // Basis-Torwart bearbeiten -> OVR wird dynamisch aus den neuen 5 GK-Attributen berechnet
    let edit_input = EditPlayerInput {
        name: None,
        first_name: Some(base_gk.first_name.clone()),
        last_name: Some(base_gk.last_name.clone()),
        position: Some("TW".into()),
        birth_date: base_gk.birth_date.clone(),
        market_value: Some(base_gk.market_value as i64),
        contract_until: Some(2031),
        attributes: Some(json!({
            "kind": "goalkeeper",
            "diving": 95,
            "handling": 94,
            "kicking": 90,
            "positioning": 93,
            "reflexes": 96
        })),
    };
    let expected_ovr = PlayerAttributes::Goalkeeper {
        diving: 95,
        handling: 94,
        kicking: 90,
        positioning: 93,
        reflexes: 96,
    }
    .compute_overall(Position::TW);
    assert_eq!(expected_ovr, 94);

    let (updated, _before, after) =
        editor::edit_player(&mut db, club, &base_gk.player_key, &edit_input).unwrap();
    assert!(updated.modified);
    assert_eq!(updated.edited_count, 1);
    assert!(after.is_edited);
    assert_eq!(after.strength, expected_ovr);
    assert_eq!(after.contract_until, 2031);

    // JSON-Roundtrip + neue Saison übernimmt geänderte Detailwerte & dynamischen OVR
    let restored = CustomDatabase::from_json(&db.to_json().unwrap()).unwrap();
    let state = GameState::new_with_overrides(
        7,
        Some(Selection {
            leagues: vec!["bundesliga".into()],
            competitions: vec![],
        }),
        &restored,
    )
    .unwrap();
    let fcb = state.leagues[0]
        .clubs
        .iter()
        .find(|c| c.name == club)
        .unwrap();
    let live_gk = fcb.players.iter().find(|p| p.name == base_gk.name).unwrap();
    assert_eq!(live_gk.overall, expected_ovr);
    assert_eq!(live_gk.contract_until, 2031);
    assert_eq!(
        live_gk.attributes,
        PlayerAttributes::Goalkeeper {
            diving: 95,
            handling: 94,
            kicking: 90,
            positioning: 93,
            reflexes: 96,
        }
    );

    // Auch Custom-Spieler lässt sich über API bearbeiten & live synchronisieren
    let mut live_state = GameState::new_embedded(1);
    let mut api_db = CustomDatabase::default();
    api::dispatch_with_db(
        &mut live_state,
        &mut api_db,
        "editor_edit_player",
        json!({
            "club_name": club,
            "player_key": base_gk.player_key,
            "first_name": base_gk.first_name,
            "last_name": base_gk.last_name,
            "position": "TW",
            "birth_date": base_gk.birth_date,
            "market_value": 55_000_000,
            "contract_until": 2032,
            "attributes": {
                "kind": "goalkeeper",
                "diving": 92,
                "handling": 91,
                "kicking": 88,
                "positioning": 90,
                "reflexes": 93
            }
        }),
    )
    .unwrap();
    let synced_gk = live_state.leagues[0]
        .clubs
        .iter()
        .find(|c| c.name == club)
        .unwrap()
        .players
        .iter()
        .find(|p| p.name == base_gk.name)
        .unwrap();
    assert_eq!(synced_gk.overall, 91);
    assert_eq!(synced_gk.market_value, 55_000_000);
}
