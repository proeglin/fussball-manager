use serde_json::json;
use sim_core::api::dispatch;
use sim_core::model::*;
use sim_core::schedule::round_robin;
use sim_core::sim::score_from_events;
use sim_core::table::compute_table;
use sim_core::GameState;

#[test]
fn loads_all_eight_leagues() {
    let s = GameState::new_embedded_leagues_only(1);
    let ids: Vec<_> = s.leagues.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "bundesliga",
            "bundesliga2",
            "premier-league",
            "championship",
            "laliga",
            "laliga2",
            "serie-a",
            "serie-b"
        ]
    );
    for l in &s.leagues {
        assert_eq!(l.matchday_count as usize, 2 * (l.clubs.len() - 1));
        assert_eq!(l.fixtures.len(), l.clubs.len() * (l.clubs.len() - 1));
        for c in &l.clubs {
            // Echte TheSportsDB-Kader: API-ID und Geburtsdatum bleiben erhalten.
            assert!(
                c.players.len() >= 16,
                "{} hat nur {} Spieler",
                c.name,
                c.players.len()
            );
            assert!(c
                .players
                .iter()
                .all(|p| p.api_id.is_some() && p.birth_date.is_some()));
        }
    }
}

#[test]
fn schedule_is_balanced() {
    let ids: Vec<u32> = (1..=18).collect();
    let days = round_robin(&ids);
    assert_eq!(days.len(), 34);
    for d in &days {
        let mut seen: Vec<u32> = d.iter().flat_map(|&(h, a)| [h, a]).collect();
        seen.sort();
        assert_eq!(seen, ids);
    }
}

#[test]
fn full_season_simulation_and_table() {
    let mut s = GameState::new_embedded_leagues_only(42);
    while !s.season_over() {
        s.finish_matchday().unwrap();
    }
    for l in &s.leagues {
        let t = compute_table(l);
        let n = l.clubs.len() as u16;
        assert!(t.iter().all(|r| r.played == 2 * (n - 1)));
        let gf: u16 = t.iter().map(|r| r.goals_for).sum();
        let ga: u16 = t.iter().map(|r| r.goals_against).sum();
        assert_eq!(gf, ga);
        assert!(t.windows(2).all(|w| w[0].points >= w[1].points));
    }
    // Stärkster Verein sollte im Schnitt vorn landen (Seed fest -> deterministisch).
    let bl = compute_table(s.league("bundesliga").unwrap());
    assert!(
        bl.iter()
            .position(|r| r.club_name == "FC Bayern München")
            .unwrap()
            < 5
    );
}

#[test]
fn simulation_is_deterministic() {
    let run = |seed| {
        let mut s = GameState::new_embedded_leagues_only(seed);
        s.finish_matchday().unwrap();
        s.leagues[0]
            .fixtures
            .iter()
            .filter(|m| m.matchday == 1)
            .map(|m| (m.home_goals, m.away_goals))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(7), run(7));
}

#[test]
fn ticker_input_sets_score_and_rest_is_simulated() {
    let mut s = GameState::new_embedded_leagues_only(3);
    let m = s.leagues[0]
        .fixtures
        .iter()
        .find(|m| m.matchday == 1)
        .unwrap()
        .clone();
    let l = &s.leagues[0];
    let scorer = l.club(m.home).unwrap().players[10].id;
    let og = l.club(m.away).unwrap().players[3].id;
    let events = vec![
        Event {
            minute: 12,
            club_id: m.home,
            kind: EventKind::Goal {
                scorer,
                assist: None,
                penalty: false,
                own_goal: false,
            },
        },
        Event {
            minute: 70,
            club_id: m.away,
            kind: EventKind::Goal {
                scorer: og,
                assist: None,
                penalty: false,
                own_goal: true,
            },
        },
        Event {
            minute: 80,
            club_id: m.away,
            kind: EventKind::YellowCard { player: og },
        },
    ];
    assert_eq!(score_from_events(m.home, m.away, &events), (2, 0));
    s.submit_match(m.id, events.clone()).unwrap();
    assert!(s.submit_match(m.id, events).is_err());

    let sum = s.finish_matchday().unwrap();
    assert_eq!(
        sum.simulated,
        s.leagues
            .iter()
            .map(|l| l.fixtures.iter().filter(|m| m.matchday == 1).count())
            .sum::<usize>()
            - 1
    );
    let played = s.leagues[0].fixtures.iter().find(|x| x.id == m.id).unwrap();
    assert!(played.manual && (played.home_goals, played.away_goals) == (2, 0));
}

#[test]
fn ticker_rejects_foreign_players() {
    let mut s = GameState::new_embedded_leagues_only(3);
    let m = s.leagues[0].fixtures[0].clone();
    let foreign = s.leagues[1].clubs[0].players[0].id;
    let ev = Event {
        minute: 5,
        club_id: m.home,
        kind: EventKind::YellowCard { player: foreign },
    };
    assert!(s.submit_match(m.id, vec![ev]).is_err());
}

#[test]
fn transfer_moves_player_and_money() {
    let mut s = GameState::new_embedded_leagues_only(5);
    let seller = s.leagues[1].clubs[0].clone(); // 2. Bundesliga
    let buyer = s.leagues[0].clubs[0].clone(); // FC Bayern, ligaübergreifend
    let p = seller.players[0].clone();
    let r = dispatch(
        &mut s,
        "transfer",
        json!({"player_id": p.id, "to_club_id": buyer.id}),
    )
    .unwrap();
    assert_eq!(r["fee"].as_u64().unwrap(), p.market_value);
    let (_, new_club, _) = s.find_player(p.id).unwrap();
    assert_eq!(new_club.id, buyer.id);
    assert_eq!(
        s.find_club(buyer.id).unwrap().1.budget,
        buyer.budget - p.market_value
    );
    assert_eq!(
        s.find_club(seller.id).unwrap().1.budget,
        seller.budget + p.market_value
    );
    // zu niedriges Angebot / kein Budget
    let q = s.leagues[0].clubs[1].players[0].clone();
    assert!(dispatch(
        &mut s,
        "transfer",
        json!({"player_id": q.id, "to_club_id": seller.id, "fee": 1})
    )
    .is_err());
    assert!(dispatch(
        &mut s,
        "transfer",
        json!({"player_id": q.id, "to_club_id": seller.id})
    )
    .is_err());
}

#[test]
fn state_roundtrip_and_custom_league() {
    let custom = r#"{"id":"x","name":"X","country":"Y","tier":1,"season":"2025/26",
        "clubs":[{"name":"A","strength":50},{"name":"B","strength":60},{"name":"C","strength":55}]}"#;
    let mut s = GameState::new(1, &[custom], &[] as &[&str]).unwrap();
    assert_eq!(s.leagues[0].matchday_count, 6); // 3 Teams -> Spielfrei, 2 * 3 Runden
    let exported = dispatch(&mut s, "export_state", json!({})).unwrap();
    dispatch(&mut s, "import_state", json!({"json": exported})).unwrap();
}

#[test]
fn embedded_real_schedules_2025_26() {
    let s = GameState::new_embedded_leagues_only(1);
    let days: Vec<_> = s
        .leagues
        .iter()
        .map(|l| (l.id.as_str(), l.matchday_count))
        .collect();
    assert_eq!(
        days,
        [
            ("bundesliga", 34),
            ("bundesliga2", 34),
            ("premier-league", 38),
            ("championship", 46),
            ("laliga", 38),
            ("laliga2", 42),
            ("serie-a", 38),
            ("serie-b", 38)
        ]
    );
    let bl = &s.leagues[0];
    let opener = bl
        .fixtures
        .iter()
        .find(|m| m.matchday == 1 && bl.club(m.home).unwrap().name == "FC Bayern München")
        .unwrap();
    assert_eq!(bl.club(opener.away).unwrap().name, "RB Leipzig");
    assert_eq!(opener.date.as_deref(), Some("2025-08-22"));
    assert_eq!(s.max_matchday(), 46);
}
