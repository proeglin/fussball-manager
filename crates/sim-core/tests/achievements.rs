use serde_json::json;
use sim_core::achievements::{
    catalog, overview, record_event_and_evaluate, AchievementCategory, AchievementCondition,
    AchievementDefinition, AchievementEvent, AchievementProfile, CardRarity, CollectibleCardMeta,
    ACHIEVEMENT_SCHEMA_VERSION, EXPECTED_CATALOG_SIZE,
};
use sim_core::editor::CustomDatabase;
use sim_core::model::{Event, EventKind, Formation, MatchStatus};
use sim_core::{api, tournaments::TournamentState, GameState, Selection};
use std::collections::BTreeSet;

fn make_test_def(
    id: &str,
    number: u16,
    hidden: bool,
    category: AchievementCategory,
    rarity: CardRarity,
    condition: AchievementCondition,
    hint: Option<&str>,
) -> AchievementDefinition {
    AchievementDefinition {
        id: id.into(),
        number,
        hidden,
        category,
        rarity,
        title: format!("Titel {id}"),
        description: format!("Geheime Beschreibung für {id}"),
        hint: hint.map(|s| s.to_string()),
        condition,
        card: CollectibleCardMeta {
            card_id: format!("card_{number:02}"),
            card_number: format!("{number:02}/08"),
            title: format!("Karte {id}"),
            subtitle: "Test-Edition".into(),
            artwork_path: Some(format!("cards/card_{number:02}.png")),
            reveal_video_path: Some(format!("cards/card_{number:02}_reveal.mp4")),
            reveal_freeze_at_sec: Some(10.2),
            reveal_zoom_origin: Some([0.498, 0.378]),
            flavor_text: format!("Exklusiver Sammlertext für {id}."),
        },
    }
}

#[test]
fn catalog_has_exact_39_configured_cards_from_sheet() {
    let entries = catalog();
    assert_eq!(entries.len(), EXPECTED_CATALOG_SIZE);

    let mut seen_ids = BTreeSet::new();
    let mut seen_card_ids = BTreeSet::new();

    for (idx, entry) in entries.iter().enumerate() {
        let expected_num = (idx + 1) as u16;
        let expected_id = format!("ach_{expected_num:02}");
        let expected_card_id = format!("card_{expected_num:02}");
        let expected_card_num = format!("{expected_num:02}/39");

        assert_eq!(entry.number, expected_num);
        assert_eq!(entry.id, expected_id);
        assert_eq!(entry.card.card_id, expected_card_id);
        assert_eq!(entry.card.card_number, expected_card_num);
        assert!(entry.hidden, "Slot {} muss versteckt sein", entry.id);
        assert_ne!(
            entry.condition,
            AchievementCondition::Unconfigured,
            "Slot {} darf nicht unconfigured sein",
            entry.id
        );
        assert!(!entry.title.trim().is_empty());
        assert_eq!(entry.title, entry.title.trim());
        assert_eq!(entry.title, entry.card.title);
        assert!(!entry.description.trim().is_empty());
        assert_eq!(entry.description, entry.description.trim());
        assert!(!entry.card.flavor_text.trim().is_empty());
        assert_eq!(entry.card.flavor_text, entry.card.flavor_text.trim());
        assert!(seen_ids.insert(entry.id.clone()));
        assert!(seen_card_ids.insert(entry.card.card_id.clone()));
    }

    // Stichproben auf exakte Diakritika und Korrekturen aus dem Google Sheet
    assert_eq!(entries[0].title, "Der totale Fußball");
    assert!(entries[0].card.flavor_text.contains("Ștefan Kovács"));
    assert_eq!(entries[2].title, "Schande von Gijón");
    assert_eq!(entries[11].title, "Pelés erster Titel");
    assert_eq!(entries[19].title, "Das „Mineiraço“ (7:1)");
    assert!(entries[27].card.flavor_text.starts_with("1989: Am Freitag"));
    assert_eq!(entries[37].title, "„Agüeroooo!“");
    assert!(entries[37].card.flavor_text.contains("Džeko"));
    assert_eq!(entries[38].title, "Das Wunder von Leicester");
    assert_eq!(
        entries[38].condition,
        AchievementCondition::AllOtherUnlocked
    );

    // Alle 16 Gewöhnlich-Karten (01–03, 07–09, 13–14, 18–19, 23–25, 29–30, 34) haben Artwork, aber kein Reveal-Video
    let expected_common_cards = [
        (0usize, "ach_01", "cards/card_01.webp"),
        (1usize, "ach_02", "cards/card_02.webp"),
        (2usize, "ach_03", "cards/card_03.webp"),
        (6usize, "ach_07", "cards/card_07.webp"),
        (7usize, "ach_08", "cards/card_08.webp"),
        (8usize, "ach_09", "cards/card_09.webp"),
        (12usize, "ach_13", "cards/card_13.webp"),
        (13usize, "ach_14", "cards/card_14.webp"),
        (17usize, "ach_18", "cards/card_18.webp"),
        (18usize, "ach_19", "cards/card_19.webp"),
        (22usize, "ach_23", "cards/card_23.webp"),
        (23usize, "ach_24", "cards/card_24.webp"),
        (24usize, "ach_25", "cards/card_25.webp"),
        (28usize, "ach_29", "cards/card_29.webp"),
        (29usize, "ach_30", "cards/card_30.webp"),
        (33usize, "ach_34", "cards/card_34.webp"),
    ];
    for (idx, expected_id, expected_artwork) in expected_common_cards {
        assert_eq!(entries[idx].id, expected_id);
        assert_eq!(entries[idx].rarity, CardRarity::Common);
        assert_eq!(
            entries[idx].card.artwork_path.as_deref(),
            Some(expected_artwork)
        );
        assert_eq!(entries[idx].card.reveal_video_path, None);
    }
    let common_entries: Vec<_> = entries
        .iter()
        .filter(|e| e.rarity == CardRarity::Common)
        .collect();
    assert_eq!(common_entries.len(), 16);
    assert!(
        common_entries
            .iter()
            .all(|e| e.card.artwork_path.is_some() && e.card.reveal_video_path.is_none()),
        "Alle 16 Gewöhnlich-Karten müssen ein Artwork und kein Reveal-Video besitzen"
    );

    // Prototyp-Karte 04/39 ("Die Hand Gottes") hat Artwork + Reveal-Video + Freeze/Zoom-Morph-Metadaten
    assert_eq!(entries[3].id, "ach_04");
    assert_eq!(
        entries[3].card.artwork_path.as_deref(),
        Some("cards/card_04.webp")
    );
    assert_eq!(
        entries[3].card.reveal_video_path.as_deref(),
        Some("cards/card_04_reveal.mp4")
    );
    assert_eq!(entries[3].card.reveal_freeze_at_sec, Some(10.2));
    assert_eq!(entries[3].card.reveal_zoom_origin, Some([0.498, 0.378]));
    assert_eq!(
        entries[3].card.flavor_text,
        "1986: Im Viertelfinale gegen England erzielt Diego Maradona ein irreguläres Tor mit der Hand. Nach dem Spiel erklärt Maradona sein erstes Tor mit „ein bisschen Maradonas Kopf und ein bisschen die Hand Gottes“."
    );
}

#[test]
fn evaluation_engine_unlocks_all_condition_types_idempotently() {
    let test_catalog = vec![
        make_test_def(
            "t_unconf",
            1,
            true,
            AchievementCategory::Secret,
            CardRarity::Common,
            AchievementCondition::Unconfigured,
            None,
        ),
        make_test_def(
            "t_matches",
            2,
            true,
            AchievementCategory::Matchday,
            CardRarity::Common,
            AchievementCondition::MatchesSimulated { min: 10 },
            None,
        ),
        make_test_def(
            "t_goals",
            3,
            true,
            AchievementCategory::Statistics,
            CardRarity::Rare,
            AchievementCondition::GoalsInSingleMatch { min: 7 },
            None,
        ),
        make_test_def(
            "t_transfers",
            4,
            true,
            AchievementCategory::TransferMarket,
            CardRarity::Common,
            AchievementCondition::TransfersCompleted { min: 2 },
            None,
        ),
        make_test_def(
            "t_fee",
            5,
            true,
            AchievementCategory::TransferMarket,
            CardRarity::Epic,
            AchievementCondition::SingleTransferFeeAtLeast {
                min_eur: 50_000_000,
            },
            None,
        ),
        make_test_def(
            "t_season",
            6,
            true,
            AchievementCategory::Season,
            CardRarity::Rare,
            AchievementCondition::SeasonsCompleted { min: 1 },
            None,
        ),
        make_test_def(
            "t_tournament",
            7,
            true,
            AchievementCategory::Tournaments,
            CardRarity::Legend,
            AchievementCondition::TournamentCompleted { min: 1 },
            None,
        ),
        make_test_def(
            "t_flag",
            8,
            true,
            AchievementCategory::Secret,
            CardRarity::Legend,
            AchievementCondition::CustomFlag {
                key: "konami_crest".into(),
            },
            Some("Schau im Hauptmenü genau hin."),
        ),
    ];

    let mut profile = AchievementProfile::default();

    let u1 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::MatchesSimulated {
            count: 9,
            max_goals_in_match: 6,
            max_goal_diff_in_match: 3,
            context_note: Some("ST 1".into()),
        },
        &test_catalog,
        "2026-12-18T10:00:00Z",
    );
    assert!(u1.is_empty());

    let u2 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::MatchSubmitted {
            total_goals: 7,
            goal_diff: 1,
            context_note: Some("4:3".into()),
        },
        &test_catalog,
        "2026-12-18T10:05:00Z",
    );
    assert_eq!(u2.len(), 2);
    assert_eq!(u2[0].id, "t_matches");
    assert_eq!(u2[1].id, "t_goals");

    let u2_repeat = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::MatchSubmitted {
            total_goals: 8,
            goal_diff: 2,
            context_note: None,
        },
        &test_catalog,
        "2026-12-18T10:06:00Z",
    );
    assert!(u2_repeat.is_empty());
    assert_eq!(
        profile.unlocked["t_matches"].unlocked_at_iso,
        "2026-12-18T10:05:00Z"
    );

    let u3 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::TransferCompleted {
            fee_eur: 60_000_000,
            player_overall: 85,
            context_note: Some("Star-Transfer".into()),
        },
        &test_catalog,
        "2026-12-18T10:10:00Z",
    );
    assert_eq!(u3.len(), 1);
    assert_eq!(u3[0].id, "t_fee");

    let u4 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::TransferCompleted {
            fee_eur: 5_000_000,
            player_overall: 74,
            context_note: None,
        },
        &test_catalog,
        "2026-12-18T10:11:00Z",
    );
    assert_eq!(u4.len(), 1);
    assert_eq!(u4[0].id, "t_transfers");

    let u5 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::SeasonCompleted {
            season_label: Some("2025/26".into()),
        },
        &test_catalog,
        "2026-12-18T10:12:00Z",
    );
    assert_eq!(u5.len(), 1);
    assert_eq!(u5[0].id, "t_season");

    let u6 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::TournamentMatchPlayed {
            total_goals: 3,
            tournament_finished: true,
            tournament_id: Some("wc_2014".into()),
            tournament_kind: Some("world_cup".into()),
            tournament_name: Some("WM 2014".into()),
        },
        &test_catalog,
        "2026-12-18T10:15:00Z",
    );
    assert_eq!(u6.len(), 1);
    assert_eq!(u6[0].id, "t_tournament");

    let u7 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::CustomFlag {
            key: "konami_crest".into(),
            context_note: Some("Geheimer Klick".into()),
        },
        &test_catalog,
        "2026-12-18T10:20:00Z",
    );
    assert_eq!(u7.len(), 1);
    assert_eq!(u7[0].id, "t_flag");

    assert_eq!(profile.unlocked.len(), 7);
    assert!(!profile.unlocked.contains_key("t_unconf"));
}

#[test]
fn overview_masks_spoilers_before_unlock_and_reveals_after_unlock() {
    let test_catalog = vec![make_test_def(
        "secret_01",
        1,
        true,
        AchievementCategory::Secret,
        CardRarity::Legend,
        AchievementCondition::CustomFlag {
            key: "secret_key".into(),
        },
        Some("Ein kleiner Hinweis."),
    )];

    let mut profile = AchievementProfile::default();
    let locked_view = overview(&profile, &test_catalog);
    assert_eq!(locked_view.unlocked_count, 0);
    assert_eq!(locked_view.total_count, 1);
    let locked_item = &locked_view.entries[0];
    assert!(!locked_item.unlocked);
    assert_eq!(locked_item.title, "Verstecktes Achievement");
    assert_eq!(locked_item.description, None);
    assert_eq!(locked_item.rarity_label, "Legendär");
    assert_eq!(locked_item.hint.as_deref(), Some("Ein kleiner Hinweis."));
    assert_eq!(locked_item.card.title, "???");
    assert_eq!(locked_item.card.artwork_path, None);
    assert_eq!(locked_item.card.reveal_video_path, None);
    assert_eq!(locked_item.card.reveal_freeze_at_sec, None);
    assert_eq!(locked_item.card.reveal_zoom_origin, None);
    assert!(locked_item.card.flavor_text.is_empty());

    record_event_and_evaluate(
        &mut profile,
        AchievementEvent::CustomFlag {
            key: "secret_key".into(),
            context_note: Some("Entdeckt".into()),
        },
        &test_catalog,
        "2026-12-18T11:30:00Z",
    );

    let unlocked_view = overview(&profile, &test_catalog);
    assert_eq!(unlocked_view.unlocked_count, 1);
    let unlocked_item = &unlocked_view.entries[0];
    assert!(unlocked_item.unlocked);
    assert_eq!(unlocked_item.title, "Titel secret_01");
    assert_eq!(
        unlocked_item.description.as_deref(),
        Some("Geheime Beschreibung für secret_01")
    );
    assert_eq!(unlocked_item.card.title, "Karte secret_01");
    assert_eq!(
        unlocked_item.card.artwork_path.as_deref(),
        Some("cards/card_01.png")
    );
    assert_eq!(
        unlocked_item.card.reveal_video_path.as_deref(),
        Some("cards/card_01_reveal.mp4")
    );
    assert_eq!(unlocked_item.card.reveal_freeze_at_sec, Some(10.2));
    assert_eq!(unlocked_item.card.reveal_zoom_origin, Some([0.498, 0.378]));
    assert_eq!(
        unlocked_item.unlocked_at_iso.as_deref(),
        Some("2026-12-18T11:30:00Z")
    );
}

#[test]
fn legacy_profile_json_backward_compatibility() {
    // Altes Profil ohne neue Zähler/Sets muss fehlerfrei geladen werden.
    let legacy_json = r#"{
        "schema_version": 1,
        "unlocked": {
            "ach_01": {
                "id": "ach_01",
                "unlocked_at_iso": "2026-11-01T10:00:00Z"
            }
        },
        "stats": {
            "matches_simulated": 12,
            "transfers_completed": 3,
            "seasons_completed": 1,
            "tournaments_completed": 0,
            "max_goals_in_match": 5,
            "max_transfer_fee_eur": 40000000,
            "editor_actions": 2,
            "custom_flags": ["legacy_flag"]
        }
    }"#;

    let restored = AchievementProfile::from_json(legacy_json).unwrap();
    assert_eq!(restored.schema_version, ACHIEVEMENT_SCHEMA_VERSION);
    assert!(restored.unlocked.contains_key("ach_01"));
    assert_eq!(restored.stats.matches_simulated, 12);
    assert_eq!(restored.stats.manual_matches_played, 0);
    assert_eq!(restored.stats.total_transfer_volume_eur, 0);
    assert!(restored.stats.historical_tournaments_played.is_empty());
    assert!(restored.stats.stats_tabs_visited.is_empty());
    assert!(restored.stats.custom_flags.contains("legacy_flag"));

    // Unbekannte künftige Schema-Version wird sauber abgewiesen
    let future_json = r#"{"schema_version": 99, "unlocked": {}, "stats": {}}"#;
    assert!(AchievementProfile::from_json(future_json).is_err());
}

#[test]
fn triggers_season_start_lineup_manual_matches_and_transfers() {
    let entries = catalog();
    let mut profile = AchievementProfile::default();
    let mut state = GameState::new_embedded_with(
        7,
        Some(Selection {
            leagues: vec!["bundesliga".into()],
            competitions: vec![],
        }),
    )
    .unwrap();
    let mut db = CustomDatabase::default();

    // Saisonstart über new_game schaltet #01 NICHT frei (behält bestehende Flags bei!)
    profile.stats.custom_flags.insert("existing_flag".into());
    let new_res = api::dispatch_with_db(
        &mut state,
        &mut db,
        "new_game",
        json!({"seed": 7, "leagues": ["bundesliga"], "competitions": []}),
    )
    .unwrap();
    assert!(api::record_game_command_hook(
        &mut profile,
        &state,
        "new_game",
        &new_res,
        "2026-12-20T10:00:00Z",
    ));
    assert!(
        !profile.unlocked.contains_key("ach_01"),
        "ach_01 darf beim bloßen Saisonstart noch nicht freigeschaltet werden"
    );
    assert!(profile.stats.custom_flags.contains("existing_flag"));

    // #02: Aufstellung manuell gespeichert
    let first_match = state.leagues[0].fixtures[0].clone();
    let home_club = state.club_any(first_match.home).unwrap().clone();
    let starters: Vec<u32> = home_club.players.iter().take(11).map(|p| p.id).collect();
    let lineup_res = api::dispatch_with_db(
        &mut state,
        &mut db,
        "set_match_lineup",
        json!({
            "match_id": first_match.id,
            "side": "home",
            "formation": "4-3-3",
            "starter_ids": starters,
        }),
    )
    .unwrap();
    assert!(api::record_game_command_hook(
        &mut profile,
        &state,
        "set_match_lineup",
        &lineup_res,
        "2026-12-20T10:01:00Z",
    ));
    assert!(profile.unlocked.contains_key("ach_02"));

    // #01: Ersten Spieltag einer neuen Saison abschließen -> schaltet ach_01 frei
    let md1_res = api::dispatch_with_db(&mut state, &mut db, "finish_matchday", json!({})).unwrap();
    assert!(api::record_game_command_hook(
        &mut profile,
        &state,
        "finish_matchday",
        &md1_res,
        "2026-12-20T10:01:30Z",
    ));
    assert!(profile.unlocked.contains_key("ach_01"));

    // #07..#12: 1, 5, 10, 25, 50, 100 manuell simulierte Spiele
    for i in 1..=100u32 {
        record_event_and_evaluate(
            &mut profile,
            AchievementEvent::MatchSubmitted {
                total_goals: 2,
                goal_diff: 2,
                context_note: Some(format!("Match {i}")),
            },
            entries,
            "2026-12-20T10:02:00Z",
        );
    }
    for id in ["ach_07", "ach_08", "ach_09", "ach_10", "ach_11", "ach_12"] {
        assert!(
            profile.unlocked.contains_key(id),
            "{id} muss freigeschaltet sein"
        );
    }

    // #13..#17: Transfers
    record_event_and_evaluate(
        &mut profile,
        AchievementEvent::TransferCompleted {
            fee_eur: 10_000_000,
            player_overall: 78,
            context_note: None,
        },
        entries,
        "2026-12-20T10:03:00Z",
    );
    assert!(profile.unlocked.contains_key("ach_13"));
    assert!(!profile.unlocked.contains_key("ach_14"));
    assert!(!profile.unlocked.contains_key("ach_15"));

    // Top-Spieler Stärke >= 88 schaltet #15 frei
    record_event_and_evaluate(
        &mut profile,
        AchievementEvent::TransferCompleted {
            fee_eur: 45_000_000,
            player_overall: 89,
            context_note: None,
        },
        entries,
        "2026-12-20T10:04:00Z",
    );
    assert!(profile.unlocked.contains_key("ach_15"));

    // 3 weitere Transfers -> 5 gesamt -> #14; und Volumen >= 500 Mio. € -> #17
    for _ in 0..3 {
        record_event_and_evaluate(
            &mut profile,
            AchievementEvent::TransferCompleted {
                fee_eur: 160_000_000,
                player_overall: 84,
                context_note: None,
            },
            entries,
            "2026-12-20T10:05:00Z",
        );
    }
    assert!(profile.unlocked.contains_key("ach_14"));
    assert!(profile.unlocked.contains_key("ach_17"));

    // #16: Direkter Transfer vom Konkurrenten derselben Liga (>= 30 Mio. €)
    let club_a_id = state.leagues[0].clubs[0].id;
    let club_b_id = state.leagues[0].clubs[1].id;
    state.find_club_mut(club_b_id).unwrap().budget = 500_000_000;
    let exp_player_id = state.leagues[0].clubs[0]
        .players
        .iter()
        .max_by_key(|p| p.market_value)
        .unwrap()
        .id;
    let tr_res = api::dispatch_with_db(
        &mut state,
        &mut db,
        "transfer",
        json!({
            "player_id": exp_player_id,
            "to_club_id": club_b_id,
        }),
    )
    .unwrap();
    assert!(api::record_game_command_hook(
        &mut profile,
        &state,
        "transfer",
        &tr_res,
        "2026-12-20T10:06:00Z",
    ));
    assert!(profile.unlocked.contains_key("ach_16"));
    let _ = club_a_id;
}

#[test]
fn triggers_stats_blowout_double_and_historical_tournaments() {
    let entries = catalog();
    let mut profile = AchievementProfile::default();

    // #18 & #19: Statistik-Center & Tabs
    record_event_and_evaluate(
        &mut profile,
        AchievementEvent::CustomFlag {
            key: "stats_center_opened".into(),
            context_note: None,
        },
        entries,
        "2026-12-20T11:00:00Z",
    );
    assert!(profile.unlocked.contains_key("ach_18"));
    for tab in ["goals", "assists", "cards"] {
        record_event_and_evaluate(
            &mut profile,
            AchievementEvent::StatsTabVisited { tab: tab.into() },
            entries,
            "2026-12-20T11:01:00Z",
        );
    }
    assert!(!profile.unlocked.contains_key("ach_19"));
    record_event_and_evaluate(
        &mut profile,
        AchievementEvent::StatsTabVisited {
            tab: "teams".into(),
        },
        entries,
        "2026-12-20T11:02:00Z",
    );
    assert!(profile.unlocked.contains_key("ach_19"));

    // #20: Kantersieg >= 6 Tore Differenz
    record_event_and_evaluate(
        &mut profile,
        AchievementEvent::MatchesSimulated {
            count: 1,
            max_goals_in_match: 8,
            max_goal_diff_in_match: 6,
            context_note: Some("7:1".into()),
        },
        entries,
        "2026-12-20T11:03:00Z",
    );
    assert!(profile.unlocked.contains_key("ach_20"));

    // #23..#28: Historische Turniere
    assert!(api::record_tournament_command_hook(
        &mut profile,
        0,
        false,
        None,
        "tournament_list",
        "2026-12-20T11:04:00Z",
    ));
    assert!(profile.unlocked.contains_key("ach_23"));

    assert!(api::record_tournament_command_hook(
        &mut profile,
        0,
        false,
        None,
        "tournament_team_squad",
        "2026-12-20T11:05:00Z",
    ));
    assert!(profile.unlocked.contains_key("ach_24"));

    let all_15 = [
        ("wc_1998", "world_cup"),
        ("wc_2002", "world_cup"),
        ("wc_2006", "world_cup"),
        ("wc_2010", "world_cup"),
        ("wc_2014", "world_cup"),
        ("euro_2000", "euro"),
        ("euro_2004", "euro"),
        ("euro_2008", "euro"),
        ("euro_2012", "euro"),
        ("euro_2016", "euro"),
        ("wc_2018", "world_cup"),
        ("euro_2020", "euro"),
        ("wc_2022", "world_cup"),
        ("euro_2024", "euro"),
        ("wc_2026", "world_cup"),
    ];
    for (idx, (tid, kind)) in all_15.iter().enumerate() {
        record_event_and_evaluate(
            &mut profile,
            AchievementEvent::TournamentMatchPlayed {
                total_goals: 3,
                tournament_finished: true,
                tournament_id: Some((*tid).into()),
                tournament_kind: Some((*kind).into()),
                tournament_name: Some((*tid).into()),
            },
            entries,
            "2026-12-20T11:06:00Z",
        );
        if idx == 0 {
            assert!(profile.unlocked.contains_key("ach_25"));
        }
        if idx == 4 {
            // 5 WMs, aber noch keine EM -> #26 noch gesperrt!
            assert!(!profile.unlocked.contains_key("ach_26"));
        }
        if idx == 5 {
            // Jetzt WM + EM und >= 5 gesamt -> #26 frei!
            assert!(profile.unlocked.contains_key("ach_26"));
        }
        if idx == 9 {
            assert!(profile.unlocked.contains_key("ach_27"));
        }
    }
    assert!(profile.unlocked.contains_key("ach_28"));
}

#[test]
fn triggers_editor_and_custom_db_season() {
    let mut profile = AchievementProfile::default();
    let mut state = GameState::new_embedded_with(
        11,
        Some(Selection {
            leagues: vec!["bundesliga".into()],
            competitions: vec![],
        }),
    )
    .unwrap();
    let mut db = CustomDatabase::default();

    let list_res =
        api::dispatch_with_db(&mut state, &mut db, "editor_list_clubs", json!({})).unwrap();
    assert!(api::record_game_command_hook(
        &mut profile,
        &state,
        "editor_list_clubs",
        &list_res,
        "2026-12-20T12:00:00Z",
    ));
    assert!(profile.unlocked.contains_key("ach_29"));

    let club_name = state.leagues[0].clubs[0].name.clone();
    let sample_st_attrs = state.leagues[0].clubs[0]
        .players
        .iter()
        .find(|p| p.position == sim_core::Position::ST)
        .unwrap()
        .attributes
        .clone();
    for i in 1..=10 {
        let add_res = api::dispatch_with_db(
            &mut state,
            &mut db,
            "editor_add_player",
            json!({
                "club_name": club_name,
                "name": format!("Talent {i}"),
                "first_name": "Talent",
                "last_name": format!("Nr{i}"),
                "position": "ST",
                "birth_date": "2004-05-12",
                "strength": 75,
                "market_value": 5_000_000,
                "contract_until": 2030,
                "attributes": sample_st_attrs,
            }),
        )
        .unwrap();
        assert!(api::record_game_command_hook(
            &mut profile,
            &state,
            "editor_add_player",
            &add_res,
            "2026-12-20T12:01:00Z",
        ));
    }
    assert!(profile.unlocked.contains_key("ach_30"));
    assert!(profile.unlocked.contains_key("ach_31"));
    assert!(profile.unlocked.contains_key("ach_32"));

    // Neue Saison mit Custom-DB starten & 1 Spieltag spielen -> #33
    let new_res = api::dispatch_with_db(
        &mut state,
        &mut db,
        "new_game",
        json!({"seed": 12, "leagues": ["bundesliga"], "competitions": []}),
    )
    .unwrap();
    api::record_game_command_hook(
        &mut profile,
        &state,
        "new_game",
        &new_res,
        "2026-12-20T12:02:00Z",
    );
    assert!(state.uses_custom_db);

    let fin_res = api::dispatch_with_db(&mut state, &mut db, "finish_matchday", json!({})).unwrap();
    api::record_game_command_hook(
        &mut profile,
        &state,
        "finish_matchday",
        &fin_res,
        "2026-12-20T12:03:00Z",
    );
    assert!(profile.unlocked.contains_key("ach_33"));
}

#[test]
fn triggers_secret_cards_34_to_38_and_platinum_39() {
    let entries = catalog();
    let mut profile = AchievementProfile::default();
    let mut state = GameState::new_embedded_with(
        21,
        Some(Selection {
            leagues: vec!["bundesliga".into()],
            competitions: vec!["dfb-pokal".into()],
        }),
    )
    .unwrap();
    let mut db = CustomDatabase::default();

    // #35: K.-o.-Spiel (DFB-Pokal) bis zum Elfmeterschießen selbst simuliert
    while !state.competitions[0]
        .fixtures
        .iter()
        .any(|m| m.step == state.current_matchday && m.status == MatchStatus::Scheduled)
    {
        state.finish_matchday().unwrap();
    }
    let ko_match = state.competitions[0]
        .fixtures
        .iter()
        .find(|m| m.step == state.current_matchday && m.status == MatchStatus::Scheduled)
        .unwrap()
        .clone();
    let ko_res = api::dispatch_with_db(
        &mut state,
        &mut db,
        "submit_match",
        json!({
            "match_id": ko_match.id,
            "events": [],
            "winner_id": ko_match.home,
        }),
    )
    .unwrap();
    assert!(api::record_game_command_hook(
        &mut profile,
        &state,
        "submit_match",
        &ko_res,
        "2026-12-20T12:55:00Z",
    ));
    assert!(
        profile.unlocked.contains_key("ach_35"),
        "#35 K.-o.-Elfmeterschießen"
    );

    // Finde das erste Liga-Spiel für #34, #36, #37, #38
    while !state.leagues[0]
        .fixtures
        .iter()
        .any(|m| m.step == state.current_matchday && m.status == MatchStatus::Scheduled)
    {
        state.finish_matchday().unwrap();
    }
    let m1 = state.leagues[0]
        .fixtures
        .iter()
        .find(|m| m.step == state.current_matchday && m.status == MatchStatus::Scheduled)
        .unwrap()
        .clone();
    let h_club = state.club_any(m1.home).unwrap().clone();
    let a_club = state.club_any(m1.away).unwrap().clone();

    // Aufstellung für Heim speichern -> #34 vorbereiten
    let h_starters: Vec<u32> = h_club.players.iter().take(11).map(|p| p.id).collect();
    state
        .set_match_lineup(m1.id, true, Formation::F433, h_starters)
        .unwrap();

    let hp1 = h_club.players[0].id;
    let hp2 = h_club.players[1].id;
    let ap1 = a_club.players[0].id;
    let ap2 = a_club.players[1].id;

    // 0:3 Rückstand -> 4:3 gedreht mit Siegtor in Minute 92 + 2 Rote Karten (1 glatt Rot + 1 Gelb-Rot)
    let events = vec![
        Event {
            minute: 10,
            club_id: m1.away,
            kind: EventKind::Goal {
                scorer: ap1,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
        Event {
            minute: 20,
            club_id: m1.away,
            kind: EventKind::Goal {
                scorer: ap1,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
        Event {
            minute: 30,
            club_id: m1.away,
            kind: EventKind::Goal {
                scorer: ap1,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
        Event {
            minute: 40,
            club_id: m1.away,
            kind: EventKind::RedCard { player: ap2 },
        },
        Event {
            minute: 45,
            club_id: m1.home,
            kind: EventKind::YellowCard { player: hp2 },
        },
        Event {
            minute: 50,
            club_id: m1.home,
            kind: EventKind::YellowCard { player: hp2 },
        },
        Event {
            minute: 55,
            club_id: m1.home,
            kind: EventKind::Goal {
                scorer: hp1,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
        Event {
            minute: 65,
            club_id: m1.home,
            kind: EventKind::Goal {
                scorer: hp1,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
        Event {
            minute: 80,
            club_id: m1.home,
            kind: EventKind::Goal {
                scorer: hp1,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
        Event {
            minute: 92,
            club_id: m1.home,
            kind: EventKind::Goal {
                scorer: hp1,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
    ];
    let sub_res = api::dispatch_with_db(
        &mut state,
        &mut db,
        "submit_match",
        json!({
            "match_id": m1.id,
            "events": events,
        }),
    )
    .unwrap();
    assert!(api::record_game_command_hook(
        &mut profile,
        &state,
        "submit_match",
        &sub_res,
        "2026-12-20T13:00:00Z",
    ));
    assert!(
        profile.unlocked.contains_key("ach_34"),
        "#34 Eigene Aufstellung + Sieg"
    );
    assert!(
        profile.unlocked.contains_key("ach_36"),
        "#36 2 Rote Karten (inkl. Gelb-Rot)"
    );
    assert!(
        profile.unlocked.contains_key("ach_37"),
        "#37 0:3 -> 4:3 Comeback"
    );
    assert!(profile.unlocked.contains_key("ach_38"), "#38 90.+ Siegtor");

    // #39 (Platin-Karte): Alle anderen 38 Karten freischalten -> #39 schaltet automatisch frei!
    let mut plat_profile = AchievementProfile::default();
    for i in 1..=37u16 {
        let id = format!("ach_{i:02}");
        plat_profile.unlocked.insert(
            id.clone(),
            sim_core::achievements::UnlockedAchievement {
                id,
                unlocked_at_iso: "2026-12-20T14:00:00Z".into(),
                context_note: None,
            },
        );
    }
    assert_eq!(plat_profile.unlocked.len(), 37);
    assert!(!plat_profile.unlocked.contains_key("ach_39"));

    // Jetzt 38. Karte (ach_38) auslösen -> ach_38 UND automatisch ach_39 müssen freischalten!
    let unlocked = record_event_and_evaluate(
        &mut plat_profile,
        AchievementEvent::CustomFlag {
            key: "secret_aguero_moment".into(),
            context_note: Some("93:20".into()),
        },
        entries,
        "2026-12-20T14:01:00Z",
    );
    assert_eq!(unlocked.len(), 2);
    assert_eq!(unlocked[0].id, "ach_38");
    assert_eq!(unlocked[1].id, "ach_39");
    assert_eq!(plat_profile.unlocked.len(), 39);
}

#[test]
fn api_dispatch_and_hooks_track_stats_across_game_and_tournament() {
    let mut profile = AchievementProfile::default();
    let mut state = GameState::new_embedded_with(
        4,
        Some(Selection {
            leagues: vec!["bundesliga".into()],
            competitions: vec![],
        }),
    )
    .unwrap();
    let mut db = CustomDatabase::default();

    let finish_res =
        api::dispatch_with_db(&mut state, &mut db, "finish_matchday", json!({})).unwrap();
    assert!(api::record_game_command_hook(
        &mut profile,
        &state,
        "finish_matchday",
        &finish_res,
        "2026-12-18T12:01:00Z",
    ));
    assert!(profile.stats.matches_simulated >= 9);

    let mut tournament = Some(TournamentState::start("wc_2014", 2014).unwrap());
    let prev_played = tournament
        .as_ref()
        .unwrap()
        .matches
        .iter()
        .filter(|m| m.played)
        .count();
    let prev_finished = tournament.as_ref().unwrap().finished;
    api::dispatch_tournament(&mut tournament, "tournament_simulate_round", json!({})).unwrap();
    assert!(api::record_tournament_command_hook(
        &mut profile,
        prev_played,
        prev_finished,
        tournament.as_ref(),
        "tournament_simulate_round",
        "2026-12-18T12:02:00Z",
    ));

    let ov = api::dispatch_achievements(
        &mut profile,
        "achievements_overview",
        json!({}),
        "2026-12-18T12:03:00Z",
    )
    .unwrap();
    assert_eq!(ov["total_count"], 39);

    let exported = api::dispatch_achievements(
        &mut profile,
        "achievements_export_profile",
        json!({}),
        "2026-12-18T12:03:00Z",
    )
    .unwrap();
    let exported_str = exported.as_str().unwrap().to_string();

    api::dispatch_achievements(
        &mut profile,
        "achievements_reset",
        json!({}),
        "2026-12-18T12:04:00Z",
    )
    .unwrap();
    assert_eq!(profile.stats.matches_simulated, 0);

    api::dispatch_achievements(
        &mut profile,
        "achievements_import_profile",
        json!({ "json": exported_str }),
        "2026-12-18T12:05:00Z",
    )
    .unwrap();
    assert!(profile.stats.matches_simulated >= 9);
}

#[test]
fn ach_01_unlocks_on_first_finished_matchday_not_season_start() {
    let mut profile = AchievementProfile::default();
    let mut state = GameState::new_embedded_with(
        11,
        Some(Selection {
            leagues: vec!["bundesliga".into()],
            competitions: vec![],
        }),
    )
    .unwrap();
    let mut db = CustomDatabase::default();

    // 1. Neue Saison starten -> darf ach_01 NICHT freischalten
    let new_res = api::dispatch_with_db(
        &mut state,
        &mut db,
        "new_game",
        json!({"seed": 11, "leagues": ["bundesliga"], "competitions": []}),
    )
    .unwrap();
    assert!(api::record_game_command_hook(
        &mut profile,
        &state,
        "new_game",
        &new_res,
        "2026-12-22T01:00:00Z",
    ));
    assert!(!profile.unlocked.contains_key("ach_01"));
    assert!(profile.drain_pending_notices().is_empty());

    // 2. Ersten Spieltag abschließen -> schaltet ach_01 ("01/39 · Der totale Fußball") frei
    let finish_res =
        api::dispatch_with_db(&mut state, &mut db, "finish_matchday", json!({})).unwrap();
    assert!(api::record_game_command_hook(
        &mut profile,
        &state,
        "finish_matchday",
        &finish_res,
        "2026-12-22T01:05:00Z",
    ));
    assert!(profile.unlocked.contains_key("ach_01"));

    let notices = profile.drain_pending_notices();
    let notice = notices
        .iter()
        .find(|n| n.id == "ach_01")
        .expect("ach_01 muss als pending notice erscheinen");
    assert_eq!(notice.card.card_number, "01/39");
    assert_eq!(notice.card.title, "Der totale Fußball");
    assert_eq!(notice.rarity, CardRarity::Common);
    assert_eq!(
        notice.description,
        "Du hast zum ersten Mal einen Spieltag einer neuen Saison abgeschlossen"
    );
    assert_eq!(
        notice.card.artwork_path.as_deref(),
        Some("cards/card_01.webp")
    );
    assert_eq!(notice.card.reveal_video_path, None);
}
