use serde_json::{json, Value};
use sim_core::api::dispatch;
use sim_core::model::{Position, Selection};
use sim_core::save::{from_save_json, to_save_json};
use sim_core::transfer::{new_contract_until, search_market, transfer, transfer_fee, MarketFilter};
use sim_core::GameState;

#[test]
fn all_10480_players_have_valid_contracts_and_calibrated_market_values() {
    let state = GameState::new_embedded(1);
    let mut total_players = 0usize;
    let mut expiring_2027 = 0usize;
    let mut max_mv = 0u64;
    let mut min_mv = u64::MAX;

    let all_clubs = state
        .leagues
        .iter()
        .flat_map(|l| l.clubs.iter())
        .chain(state.external_clubs.iter());

    let mut club_count = 0usize;
    for club in all_clubs {
        club_count += 1;
        for p in &club.players {
            total_players += 1;
            assert!(
                p.contract_until >= 2027 && p.contract_until <= 2031,
                "{} ({}) hat ungültige Vertragslaufzeit {}",
                p.name,
                club.name,
                p.contract_until
            );
            if p.contract_until == 2027 {
                expiring_2027 += 1;
            }
            assert!(
                (100_000..=180_000_000).contains(&p.market_value),
                "{} ({}) hat unkalibrierten Marktwert {}",
                p.name,
                club.name,
                p.market_value
            );
            max_mv = max_mv.max(p.market_value);
            min_mv = min_mv.min(p.market_value);
        }
    }

    assert_eq!(club_count, 363, "363 Vereine erwartet");
    assert!(
        total_players >= 10_480,
        "Mindestens 10.480 Spieler erwartet, gefunden: {total_players}"
    );
    let expiring_pct = (expiring_2027 as f64 / total_players as f64) * 100.0;
    assert!(
        (12.0..=18.0).contains(&expiring_pct),
        "Anteil auslaufender Verträge (2027) sollte zwischen 12 % und 18 % liegen, ist {expiring_pct:.2} % ({expiring_2027}/{total_players})"
    );
    assert!(
        (150_000_000..=180_000_000).contains(&max_mv),
        "Spitzen-Marktwert sollte zwischen 150 Mio. € und 180 Mio. € liegen, ist {max_mv}"
    );
    assert!(
        min_mv <= 500_000,
        "Unterer Marktwert sollte realistisch niedrig sein, ist {min_mv}"
    );
}

#[test]
fn transfer_fee_scales_with_contract_remaining_and_free_agents_cost_zero() {
    // 1. Reine Gebühren-Staffelung prüfen
    let mv = 20_000_000;
    assert_eq!(transfer_fee(mv, 2026, 2026), 0, "Vertragslos -> 0 €");
    assert_eq!(transfer_fee(mv, 2025, 2026), 0, "Abgelaufen -> 0 €");
    assert_eq!(
        transfer_fee(mv, 2027, 2026),
        11_000_000,
        "Auslaufend (1 Jahr) -> ~55 % Rabatt"
    );
    assert_eq!(
        transfer_fee(mv, 2028, 2026),
        20_000_000,
        "Normal (2 Jahre) -> 100 %"
    );
    assert_eq!(
        transfer_fee(mv, 2029, 2026),
        20_000_000,
        "Normal (3 Jahre) -> 100 %"
    );
    assert_eq!(
        transfer_fee(mv, 2030, 2026),
        23_000_000,
        "Lang (4 Jahre) -> ~115 %"
    );
    assert_eq!(
        transfer_fee(mv, 2031, 2026),
        23_000_000,
        "Lang (5 Jahre) -> ~115 %"
    );

    // 2. Marktfilter `expiring_only` prüfen
    let mut state = GameState::new_embedded_leagues_only(7);
    let expiring = search_market(
        &state,
        &MarketFilter {
            expiring_only: true,
            limit: Some(50),
            ..Default::default()
        },
    );
    assert!(!expiring.is_empty());
    for entry in &expiring {
        assert!(entry.player.contract_until <= state.season_year + 1);
        assert_eq!(
            entry.transfer_fee,
            transfer_fee(
                entry.player.market_value,
                entry.player.contract_until,
                state.season_year
            )
        );
        assert!(entry.transfer_fee < entry.player.market_value);
    }

    // 3. Ablösefreier Transfer (`contract_until == season_year`) kostet 0 € und vergibt neuen Vertrag
    let buyer_id = state.leagues[0].clubs[0].id;
    let seller_club_id = state.leagues[1].clubs[0].id;
    let target_pid = state.leagues[1].clubs[0].players[0].id;
    let target_age = state.leagues[1].clubs[0].players[0].age;
    state.find_club_mut(seller_club_id).unwrap().players[0].contract_until = state.season_year;

    let buyer_budget_before = state.club_any(buyer_id).unwrap().budget;
    let rec = transfer(&mut state, target_pid, buyer_id, None).unwrap();
    assert_eq!(rec.fee, 0, "Ablösefreier Spieler muss 0 € kosten");
    assert_eq!(
        state.club_any(buyer_id).unwrap().budget,
        buyer_budget_before
    );

    let (new_club, moved) = state.find_player(target_pid).unwrap();
    assert_eq!(new_club.id, buyer_id);
    assert_eq!(
        moved.contract_until,
        new_contract_until(target_age, state.season_year)
    );
    assert!(
        (state.season_year + 3..=state.season_year + 5).contains(&moved.contract_until),
        "Neuer Vertrag muss 3–5 Jahre laufen"
    );
}

#[test]
fn season_rollover_renews_and_expires_contracts_without_breaking_min_squad() {
    let sel = Selection {
        leagues: vec!["bundesliga".into(), "bundesliga2".into()],
        competitions: vec![],
    };
    let mut state = GameState::new_embedded_with(42, Some(sel)).unwrap();
    while !state.season_over() {
        state.finish_matchday().unwrap();
    }

    let res = state.advance_to_next_season().unwrap();
    assert_eq!(res.new_season_year, 2027);
    assert!(
        res.report.contracts_renewed > 0,
        "Großteil auslaufender Verträge muss automatisch verlängert werden"
    );
    assert!(
        res.report.contracts_expired > 0,
        "Vereinzelte Verträge müssen ablösefrei auslaufen"
    );

    let mut free_agents = 0usize;
    for l in &state.leagues {
        for c in &l.clubs {
            assert!(
                c.players.len() >= 18,
                "{} hat nach Saisonwechsel nur {} Spieler",
                c.name,
                c.players.len()
            );
            let gks = c
                .players
                .iter()
                .filter(|p| p.position == Position::TW)
                .count();
            assert!(gks >= 2, "{} hat nach Saisonwechsel nur {gks} TW", c.name);
            for p in &c.players {
                assert!(
                    p.contract_until >= 2027,
                    "{} hat ungültigen Vertrag {} in Saison 2027/28",
                    p.name,
                    p.contract_until
                );
                if p.contract_until == 2027 {
                    free_agents += 1;
                }
                if p.api_id.is_none() && p.age <= 19 {
                    assert!(
                        (2031..=2032).contains(&p.contract_until),
                        "Nachwuchs-Regen {} braucht 4-5-Jahres-Vertrag (2031..=2032), bekam {}",
                        p.name,
                        p.contract_until
                    );
                }
            }
        }
    }
    assert_eq!(free_agents, res.report.contracts_expired);
}

#[test]
fn v1_save_without_contract_until_loads_with_default() {
    let sel = Selection {
        leagues: vec!["bundesliga".into()],
        competitions: vec![],
    };
    let state = GameState::new_embedded_with(11, Some(sel)).unwrap();
    let json_str = to_save_json(&state, Some("v1-Legacy".into()), None).unwrap();

    // Entferne `contract_until` aus allen Spielern, um einen alten v1-Save zu simulieren.
    let mut val: Value = serde_json::from_str(&json_str).unwrap();
    if let Some(leagues) = val["state"]["leagues"].as_array_mut() {
        for l in leagues {
            if let Some(clubs) = l["clubs"].as_array_mut() {
                for c in clubs {
                    if let Some(players) = c["players"].as_array_mut() {
                        for p in players {
                            if let Some(obj) = p.as_object_mut() {
                                obj.remove("contract_until");
                            }
                        }
                    }
                }
            }
        }
    }
    let stripped = serde_json::to_string(&val).unwrap();
    let loaded = from_save_json(&stripped).unwrap();

    for l in &loaded.state.leagues {
        for c in &l.clubs {
            for p in &c.players {
                assert_eq!(
                    p.contract_until, 2029,
                    "v1-Save ohne contract_until muss Default 2029 laden"
                );
            }
        }
    }

    // Auch `squad`-API liefert `season_year` und `contract_until` mit.
    let mut s = loaded.state;
    let first_club = s.leagues[0].clubs[0].id;
    let sq = dispatch(&mut s, "squad", json!({"club_id": first_club})).unwrap();
    assert_eq!(sq["season_year"].as_u64(), Some(2026));
    assert_eq!(sq["players"][0]["contract_until"].as_u64(), Some(2029));
}
