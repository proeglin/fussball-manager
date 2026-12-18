use serde_json::json;
use sim_core::api;
use sim_core::editor::{self, CustomDatabase, NewPlayerInput};
use sim_core::model::Selection;
use sim_core::save;
use sim_core::transfer::{
    new_contract_until, position_sort_rank, search_market, transfer, MarketFilter, MarketSortBy,
    SortDir,
};
use sim_core::GameState;

fn bundesliga_state(seed: u64) -> GameState {
    let sel = Selection {
        leagues: vec!["bundesliga".into()],
        competitions: vec![],
    };
    GameState::new_embedded_with(seed, Some(sel)).expect("Bundesliga-State muss laden")
}

#[test]
fn transfer_market_sorts_all_fields_asc_and_desc_across_full_pool() {
    let state = bundesliga_state(42);
    let full = search_market(
        &state,
        &MarketFilter {
            limit: Some(10_000),
            ..Default::default()
        },
    );
    assert!(
        full.len() > 100,
        "Bundesliga-Pool muss > 100 Spieler enthalten, erhalten: {}",
        full.len()
    );

    let limit = 25;

    // Default (ohne sort_by/sort_dir) entspricht market_value desc
    let default_top = search_market(
        &state,
        &MarketFilter {
            limit: Some(limit),
            ..Default::default()
        },
    );
    assert_eq!(default_top.len(), limit);
    for w in default_top.windows(2) {
        assert!(w[0].player.market_value >= w[1].player.market_value);
    }

    // 1. market_value asc / desc
    let min_mv = full.iter().map(|e| e.player.market_value).min().unwrap();
    let max_mv = full.iter().map(|e| e.player.market_value).max().unwrap();
    let mv_asc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::MarketValue),
            sort_dir: Some(SortDir::Asc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    let mv_desc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::MarketValue),
            sort_dir: Some(SortDir::Desc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    assert_eq!(mv_asc[0].player.market_value, min_mv);
    assert_eq!(mv_desc[0].player.market_value, max_mv);
    assert!(mv_asc
        .windows(2)
        .all(|w| w[0].player.market_value <= w[1].player.market_value));
    assert!(mv_desc
        .windows(2)
        .all(|w| w[0].player.market_value >= w[1].player.market_value));

    // 2. transfer_fee asc / desc
    let min_fee = full.iter().map(|e| e.transfer_fee).min().unwrap();
    let max_fee = full.iter().map(|e| e.transfer_fee).max().unwrap();
    let fee_asc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::TransferFee),
            sort_dir: Some(SortDir::Asc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    let fee_desc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::TransferFee),
            sort_dir: Some(SortDir::Desc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    assert_eq!(fee_asc[0].transfer_fee, min_fee);
    assert_eq!(fee_desc[0].transfer_fee, max_fee);
    assert!(fee_asc
        .windows(2)
        .all(|w| w[0].transfer_fee <= w[1].transfer_fee));
    assert!(fee_desc
        .windows(2)
        .all(|w| w[0].transfer_fee >= w[1].transfer_fee));

    // 3. age asc / desc (jüngste / älteste aus gesamtem Pool, nicht nur Top-50!)
    let min_age = full.iter().map(|e| e.player.age).min().unwrap();
    let max_age = full.iter().map(|e| e.player.age).max().unwrap();
    let age_asc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::Age),
            sort_dir: Some(SortDir::Asc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    let age_desc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::Age),
            sort_dir: Some(SortDir::Desc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    assert_eq!(age_asc[0].player.age, min_age);
    assert_eq!(age_desc[0].player.age, max_age);
    assert!(age_asc
        .windows(2)
        .all(|w| w[0].player.age <= w[1].player.age));
    assert!(age_desc
        .windows(2)
        .all(|w| w[0].player.age >= w[1].player.age));

    // 4. strength (overall) asc / desc
    let min_str = full.iter().map(|e| e.player.overall).min().unwrap();
    let max_str = full.iter().map(|e| e.player.overall).max().unwrap();
    let str_asc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::Strength),
            sort_dir: Some(SortDir::Asc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    let str_desc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::Strength),
            sort_dir: Some(SortDir::Desc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    assert_eq!(str_asc[0].player.overall, min_str);
    assert_eq!(str_desc[0].player.overall, max_str);
    assert!(str_asc
        .windows(2)
        .all(|w| w[0].player.overall <= w[1].player.overall));
    assert!(str_desc
        .windows(2)
        .all(|w| w[0].player.overall >= w[1].player.overall));

    // 5. contract_until asc / desc
    let min_contract = full.iter().map(|e| e.player.contract_until).min().unwrap();
    let max_contract = full.iter().map(|e| e.player.contract_until).max().unwrap();
    let con_asc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::ContractUntil),
            sort_dir: Some(SortDir::Asc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    let con_desc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::ContractUntil),
            sort_dir: Some(SortDir::Desc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    assert_eq!(con_asc[0].player.contract_until, min_contract);
    assert_eq!(con_desc[0].player.contract_until, max_contract);
    assert!(con_asc
        .windows(2)
        .all(|w| w[0].player.contract_until <= w[1].player.contract_until));
    assert!(con_desc
        .windows(2)
        .all(|w| w[0].player.contract_until >= w[1].player.contract_until));

    // 6. position asc (TW zuerst) / desc (RF zuerst)
    let min_pos_rank = full
        .iter()
        .map(|e| position_sort_rank(e.player.position))
        .min()
        .unwrap();
    let max_pos_rank = full
        .iter()
        .map(|e| position_sort_rank(e.player.position))
        .max()
        .unwrap();
    let pos_asc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::Position),
            sort_dir: Some(SortDir::Asc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    let pos_desc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::Position),
            sort_dir: Some(SortDir::Desc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    assert_eq!(position_sort_rank(pos_asc[0].player.position), min_pos_rank);
    assert_eq!(
        position_sort_rank(pos_desc[0].player.position),
        max_pos_rank
    );
    assert!(pos_asc
        .windows(2)
        .all(|w| position_sort_rank(w[0].player.position)
            <= position_sort_rank(w[1].player.position)));
    assert!(pos_desc
        .windows(2)
        .all(|w| position_sort_rank(w[0].player.position)
            >= position_sort_rank(w[1].player.position)));

    // 7. club asc / desc (case-insensitive)
    let min_club = full
        .iter()
        .map(|e| e.club_name.to_lowercase())
        .min()
        .unwrap();
    let max_club = full
        .iter()
        .map(|e| e.club_name.to_lowercase())
        .max()
        .unwrap();
    let club_asc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::Club),
            sort_dir: Some(SortDir::Asc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    let club_desc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::Club),
            sort_dir: Some(SortDir::Desc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    assert_eq!(club_asc[0].club_name.to_lowercase(), min_club);
    assert_eq!(club_desc[0].club_name.to_lowercase(), max_club);
    assert!(club_asc
        .windows(2)
        .all(|w| w[0].club_name.to_lowercase() <= w[1].club_name.to_lowercase()));
    assert!(club_desc
        .windows(2)
        .all(|w| w[0].club_name.to_lowercase() >= w[1].club_name.to_lowercase()));

    // 8. name asc / desc (case-insensitive)
    let min_name = full
        .iter()
        .map(|e| e.player.name.to_lowercase())
        .min()
        .unwrap();
    let max_name = full
        .iter()
        .map(|e| e.player.name.to_lowercase())
        .max()
        .unwrap();
    let name_asc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::Name),
            sort_dir: Some(SortDir::Asc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    let name_desc = search_market(
        &state,
        &MarketFilter {
            sort_by: Some(MarketSortBy::Name),
            sort_dir: Some(SortDir::Desc),
            limit: Some(limit),
            ..Default::default()
        },
    );
    assert_eq!(name_asc[0].player.name.to_lowercase(), min_name);
    assert_eq!(name_desc[0].player.name.to_lowercase(), max_name);
    assert!(name_asc
        .windows(2)
        .all(|w| w[0].player.name.to_lowercase() <= w[1].player.name.to_lowercase()));
    assert!(name_desc
        .windows(2)
        .all(|w| w[0].player.name.to_lowercase() >= w[1].player.name.to_lowercase()));

    // JSON-API-Dispatch prüft snake_case-Deserialisierung & Abwärtskompatibilität
    let mut state_mut = state;
    let via_api = api::dispatch(
        &mut state_mut,
        "market_search",
        json!({ "sort_by": "age", "sort_dir": "asc", "limit": 10 }),
    )
    .expect("market_search via API muss funktionieren");
    let arr = via_api.as_array().expect("Array erwartet");
    assert_eq!(arr.len(), 10);
    assert_eq!(arr[0]["age"].as_u64().unwrap() as u8, min_age);
}

#[test]
fn transfer_updates_club_budget_contract_history_and_enforces_guards() {
    let mut state = bundesliga_state(7);
    let buyer_id = state.leagues[0].clubs[0].id;
    let seller_id = state.leagues[0].clubs[1].id;

    // Wähle einen bezahlbaren Spieler des Verkäufers
    let (player_id, player_age, player_name) = {
        let seller = state.club_any(seller_id).unwrap();
        let buyer_budget = state.club_any(buyer_id).unwrap().budget;
        let p = seller
            .players
            .iter()
            .find(|p| p.market_value > 0 && p.market_value * 2 <= buyer_budget)
            .expect("Bezahlbarer Spieler muss existieren");
        (p.id, p.age, p.name.clone())
    };

    // Selbstkauf muss fehlschlagen
    let self_err = transfer(&mut state, player_id, seller_id, None)
        .expect_err("Selbstkauf muss abgelehnt werden");
    assert!(self_err.contains("gehört bereits"));

    // Budget-Überschreitung muss fehlschlagen
    let orig_buyer_budget = state.club_any(buyer_id).unwrap().budget;
    state.find_club_mut(buyer_id).unwrap().budget = 1;
    let budget_err = transfer(&mut state, player_id, buyer_id, None)
        .expect_err("Kauf ohne ausreichendes Budget muss abgelehnt werden");
    assert!(budget_err.contains("Budget"));

    // Budget wiederherstellen und regulären Transfer ausführen
    state.find_club_mut(buyer_id).unwrap().budget = orig_buyer_budget;
    let seller_budget_before = state.club_any(seller_id).unwrap().budget;
    let expected_contract = new_contract_until(player_age, state.season_year);

    let record = transfer(&mut state, player_id, buyer_id, None).expect("Transfer muss gelingen");
    assert_eq!(record.player_id, player_id);
    assert_eq!(record.player_name, player_name);
    assert_eq!(record.from_club, seller_id);
    assert_eq!(record.to_club, buyer_id);
    assert_eq!(state.transfers.len(), 1);

    let (new_club, moved_player) = state
        .find_player(player_id)
        .expect("Spieler muss weiter existieren");
    assert_eq!(new_club.id, buyer_id);
    assert_eq!(moved_player.contract_until, expected_contract);
    assert_eq!(
        state.club_any(buyer_id).unwrap().budget,
        orig_buyer_budget - record.fee
    );
    assert_eq!(
        state.club_any(seller_id).unwrap().budget,
        seller_budget_before + record.fee
    );
}

#[test]
fn transfers_are_bound_to_savefile_and_never_leak_into_new_season_or_custom_db() {
    let mut custom_db = CustomDatabase::default();
    let sel = Selection {
        leagues: vec!["bundesliga".into()],
        competitions: vec![],
    };
    let base_state = GameState::new_with_overrides(99, Some(sel.clone()), &custom_db).unwrap();
    let buyer_name = base_state.leagues[0].clubs[0].name.clone();
    let seller_name = base_state.leagues[0].clubs[1].name.clone();

    // Permanente Editor-Änderung in CustomDatabase anlegen
    let _ = editor::add_player(
        &mut custom_db,
        &buyer_name,
        &NewPlayerInput {
            name: Some("Editor Testspieler".into()),
            first_name: None,
            last_name: None,
            position: Some("ST".into()),
            birth_date: Some("2003-05-14".into()),
            strength: Some(82),
            market_value: Some(12_000_000),
            contract_until: Some(2030),
            attributes: Some(json!({
                "kind": "forward",
                "pace": 84,
                "shooting": 83,
                "passing": 74,
                "dribbling": 80,
                "defending": 42,
                "physicality": 77,
                "crossing": 71,
                "finishing": 85,
                "heading_accuracy": 79,
                "short_passing": 75,
                "volleys": 78
            })),
        },
    )
    .expect("Editor-Spieler muss anlegbar sein");

    let custom_db_snapshot_before = custom_db.to_json().unwrap();

    // Spielstand 1 starten (enthält Editor-Spieler)
    let mut state = GameState::new_with_overrides(99, Some(sel.clone()), &custom_db).unwrap();
    let buyer_id = state.leagues[0]
        .clubs
        .iter()
        .find(|c| c.name == buyer_name)
        .unwrap()
        .id;
    let seller_id = state.leagues[0]
        .clubs
        .iter()
        .find(|c| c.name == seller_name)
        .unwrap()
        .id;
    let player_to_buy = {
        let buyer_budget = state.club_any(buyer_id).unwrap().budget;
        let seller = state.club_any(seller_id).unwrap();
        seller
            .players
            .iter()
            .find(|p| p.market_value > 0 && p.market_value * 2 <= buyer_budget)
            .unwrap()
            .clone()
    };

    // Transfer über API-Dispatch mit CustomDatabase ausführen
    let _ = api::dispatch_with_db(
        &mut state,
        &mut custom_db,
        "transfer",
        json!({ "player_id": player_to_buy.id, "to_club_id": buyer_id }),
    )
    .expect("Transfer via dispatch_with_db muss gelingen");

    // CustomDatabase darf durch Transfers NIEMALS verändert werden
    assert_eq!(custom_db.to_json().unwrap(), custom_db_snapshot_before);

    // Save/Reload-Roundtrip bewahrt den Transfer im Spielstand
    let saved_json = save::to_save_json(&state, Some("Transfer-Test".into()), None).unwrap();
    let reloaded = save::from_save_json(&saved_json).unwrap();
    let (reloaded_club, _) = reloaded
        .state
        .find_player(player_to_buy.id)
        .expect("Transferierter Spieler muss im geladenen Spielstand existieren");
    assert_eq!(reloaded_club.id, buyer_id);
    assert_eq!(reloaded.state.transfers.len(), 1);
    assert_eq!(reloaded.state.transfers[0].player_name, player_to_buy.name);

    // Neue Saison (mit CustomDatabase): enthält den Editor-Spieler, aber NICHT den Spielstand-Transfer
    let fresh = GameState::new_with_overrides(99, Some(sel), &custom_db).unwrap();
    assert!(fresh.transfers.is_empty());
    let fresh_buyer = fresh.leagues[0]
        .clubs
        .iter()
        .find(|c| c.name == buyer_name)
        .unwrap();
    let fresh_seller = fresh.leagues[0]
        .clubs
        .iter()
        .find(|c| c.name == seller_name)
        .unwrap();
    assert!(
        fresh_buyer
            .players
            .iter()
            .any(|p| p.name == "Editor Testspieler"),
        "Editor-Spieler muss in neuer Saison enthalten sein"
    );
    assert!(
        !fresh_buyer
            .players
            .iter()
            .any(|p| p.name == player_to_buy.name),
        "Spielstand-Transfer darf NICHT in neuer Saison beim Käufer sein"
    );
    assert!(
        fresh_seller
            .players
            .iter()
            .any(|p| p.name == player_to_buy.name),
        "Spielstand-Transfer muss in neuer Saison wieder beim Ursprungsverein sein"
    );
}
