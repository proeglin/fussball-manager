use serde_json::json;
use sim_core::api;
use sim_core::editor::{self, CustomDatabase, NewPlayerInput};
use sim_core::{GameState, Position, Selection};

fn valid_input() -> NewPlayerInput {
    NewPlayerInput {
        name: Some("Lukas Testspieler".into()),
        position: Some("ST".into()),
        birth_date: Some("2004-02-29".into()), // gültiges Schaltjahr-Datum -> 22 Jahre am 01.08.2026
        strength: Some(81),
        market_value: Some(18_500_000),
    }
}

#[test]
fn lists_all_180_clubs_with_search_and_league_filter() {
    let db = CustomDatabase::default();
    let all = editor::list_clubs(&db, None, None).unwrap();
    assert_eq!(all.len(), 180, "8 Ligen + 18 CL-Externe = 180 Vereine");

    let bayern = editor::list_clubs(&db, Some("bayern"), None).unwrap();
    assert_eq!(bayern.len(), 1);
    assert_eq!(bayern[0].club_name, "FC Bayern München");
    assert_eq!(bayern[0].league_id, "bundesliga");
    assert!(!bayern[0].modified);

    let externals = editor::list_clubs(&db, None, Some("extern")).unwrap();
    assert_eq!(externals.len(), 18);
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
    assert!(err.contains("Stärke"), "err={err}");
    assert!(err.contains("Marktwert"), "err={err}");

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

    // Stärke außerhalb 35..=99
    for bad_str in [0, 34, 100, -5] {
        let mut inp = valid_input();
        inp.strength = Some(bad_str);
        assert!(editor::add_player(&mut db, club, &inp).is_err());
    }

    // Marktwert <= 0 oder außerhalb 100_000..=500_000_000
    for bad_mv in [0, -100_000, 50_000, 600_000_000] {
        let mut inp = valid_input();
        inp.market_value = Some(bad_mv);
        assert!(editor::add_player(&mut db, club, &inp).is_err());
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

    // Hinzugefügter Spieler ist exakt vorhanden
    let found = s04
        .players
        .iter()
        .find(|p| p.name == added.name)
        .expect("Neuer Spieler muss in neuer Saison vorhanden sein");
    assert_eq!(found.position, Position::ST);
    assert_eq!(found.age, 22);
    assert_eq!(found.birth_date.as_deref(), Some("2004-02-29"));
    assert_eq!(found.overall, 81);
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
            "market_value": 25_000_000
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
