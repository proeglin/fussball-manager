use serde_json::json;
use sim_core::achievements::{
    catalog, overview, record_event_and_evaluate, AchievementCategory, AchievementCondition,
    AchievementDefinition, AchievementEvent, AchievementProfile, CardRarity, CollectibleCardMeta,
    ACHIEVEMENT_SCHEMA_VERSION, EXPECTED_CATALOG_SIZE,
};
use sim_core::{api, editor::CustomDatabase, tournaments::TournamentState, GameState, Selection};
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
            flavor_text: format!("Exklusiver Sammlertext für {id}."),
        },
    }
}

#[test]
fn catalog_has_exact_39_valid_hidden_unconfigured_slots() {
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
        assert!(
            entry.hidden,
            "Slot {} muss standardmäßig versteckt sein",
            entry.id
        );
        assert_eq!(
            entry.condition,
            AchievementCondition::Unconfigured,
            "Slot {} muss zunächst Unconfigured sein",
            entry.id
        );
        assert!(seen_ids.insert(entry.id.clone()));
        assert!(seen_card_ids.insert(entry.card.card_id.clone()));
    }

    // Im normalen Spielbetrieb darf kein Platzhalter versehentlich freischalten,
    // aber die kumulativen Stats müssen sauber hochgezählt werden.
    let mut profile = AchievementProfile::default();
    let events = vec![
        AchievementEvent::MatchesSimulated {
            count: 50,
            max_goals_in_match: 9,
            context_note: Some("Spieltag 1".into()),
        },
        AchievementEvent::TransferCompleted {
            fee_eur: 120_000_000,
            context_note: Some("Rekordtransfer".into()),
        },
        AchievementEvent::SeasonCompleted {
            season_label: Some("2025/26".into()),
        },
        AchievementEvent::TournamentMatchPlayed {
            total_goals: 6,
            tournament_finished: true,
            tournament_name: Some("WM 2014".into()),
        },
        AchievementEvent::CustomFlag {
            key: "easter_egg".into(),
            context_note: None,
        },
    ];
    for ev in events {
        let unlocked = record_event_and_evaluate(&mut profile, ev, entries, "2026-12-18T12:00:00Z");
        assert!(unlocked.is_empty());
    }
    assert!(profile.unlocked.is_empty());
    assert_eq!(profile.stats.matches_simulated, 51);
    assert_eq!(profile.stats.transfers_completed, 1);
    assert_eq!(profile.stats.seasons_completed, 1);
    assert_eq!(profile.stats.tournaments_completed, 1);
    assert_eq!(profile.stats.max_goals_in_match, 9);
    assert_eq!(profile.stats.max_transfer_fee_eur, 120_000_000);
    assert!(profile.stats.custom_flags.contains("easter_egg"));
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

    // Unter Schwellenwert -> kein Unlock
    let u1 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::MatchesSimulated {
            count: 9,
            max_goals_in_match: 6,
            context_note: Some("ST 1".into()),
        },
        &test_catalog,
        "2026-12-18T10:00:00Z",
    );
    assert!(u1.is_empty());

    // Schwellenwert erreicht: MatchesSimulated (>= 10) & GoalsInSingleMatch (>= 7)
    let u2 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::MatchSubmitted {
            total_goals: 7,
            context_note: Some("4:3".into()),
        },
        &test_catalog,
        "2026-12-18T10:05:00Z",
    );
    assert_eq!(u2.len(), 2);
    assert_eq!(u2[0].id, "t_matches");
    assert_eq!(u2[1].id, "t_goals");

    // Idempotenz: erneutes Event darf bereits freigeschaltete Achievements nicht erneut melden
    let u2_repeat = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::MatchSubmitted {
            total_goals: 8,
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

    // Transfers: erst 1 Transfer mit hoher Ablöse -> schaltet nur t_fee frei
    let u3 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::TransferCompleted {
            fee_eur: 60_000_000,
            context_note: Some("Star-Transfer".into()),
        },
        &test_catalog,
        "2026-12-18T10:10:00Z",
    );
    assert_eq!(u3.len(), 1);
    assert_eq!(u3[0].id, "t_fee");

    // Zweiter Transfer -> schaltet t_transfers frei
    let u4 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::TransferCompleted {
            fee_eur: 5_000_000,
            context_note: None,
        },
        &test_catalog,
        "2026-12-18T10:11:00Z",
    );
    assert_eq!(u4.len(), 1);
    assert_eq!(u4[0].id, "t_transfers");

    // Saison beendet -> t_season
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

    // Turnier beendet -> t_tournament
    let u6 = record_event_and_evaluate(
        &mut profile,
        AchievementEvent::TournamentMatchPlayed {
            total_goals: 3,
            tournament_finished: true,
            tournament_name: Some("WM 2014".into()),
        },
        &test_catalog,
        "2026-12-18T10:15:00Z",
    );
    assert_eq!(u6.len(), 1);
    assert_eq!(u6[0].id, "t_tournament");

    // CustomFlag -> t_flag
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

    // Unconfigured bleibt gesperrt -> genau 7 von 8 freigeschaltet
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
    assert_eq!(locked_item.hint.as_deref(), Some("Ein kleiner Hinweis."));
    assert_eq!(locked_item.card.title, "???");
    assert_eq!(locked_item.card.artwork_path, None);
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
        unlocked_item.unlocked_at_iso.as_deref(),
        Some("2026-12-18T11:30:00Z")
    );
}

#[test]
fn profile_json_roundtrip_and_cross_save_independence() {
    let mut profile = AchievementProfile::default();
    assert_eq!(profile.schema_version, ACHIEVEMENT_SCHEMA_VERSION);
    profile.stats.matches_simulated = 42;
    profile.stats.custom_flags.insert("flag_a".into());

    let raw = profile.to_json().unwrap();
    let restored = AchievementProfile::from_json(&raw).unwrap();
    assert_eq!(restored, profile);

    // Unbekannte künftige Schema-Version wird sauber abgewiesen
    let future_json = r#"{"schema_version": 99, "unlocked": {}, "stats": {}}"#;
    assert!(AchievementProfile::from_json(future_json).is_err());

    // Spielstand-Neustart (`new_game`) verändert das Profil niemals
    let mut state = GameState::new_embedded_with(
        1,
        Some(Selection {
            leagues: vec!["bundesliga".into()],
            competitions: vec![],
        }),
    )
    .unwrap();
    let mut db = CustomDatabase::default();
    let res = api::dispatch_with_db(&mut state, &mut db, "new_game", json!({"seed": 99})).unwrap();
    let mutated = api::record_game_command_hook(
        &mut profile,
        &state,
        "new_game",
        &res,
        "2026-12-18T12:00:00Z",
    );
    assert!(!mutated);
    assert_eq!(profile.stats.matches_simulated, 42);
    assert!(profile.stats.custom_flags.contains("flag_a"));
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
    assert_eq!(ov["unlocked_count"], 0);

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
