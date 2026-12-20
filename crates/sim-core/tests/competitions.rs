use sim_core::competition::day_number;
use sim_core::model::*;
use sim_core::GameState;
use std::collections::HashSet;

fn sel(leagues: &[&str], comps: &[&str]) -> Selection {
    Selection {
        leagues: leagues.iter().map(|s| s.to_string()).collect(),
        competitions: comps.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn default_selection_contains_all_twenty_six() {
    let s = GameState::new_embedded(1);
    assert_eq!(s.selection.leagues.len(), 20);
    assert_eq!(s.selection.competitions.len(), 6);
    assert_eq!(s.leagues.len(), 20);
    assert_eq!(s.competitions.len(), 6);
}

#[test]
fn selection_filters_everything_out() {
    let s = GameState::new_embedded_with(1, Some(sel(&["bundesliga"], &["dfb-pokal"]))).unwrap();
    assert_eq!(s.leagues.len(), 1);
    assert_eq!(s.competitions.len(), 1);
    assert!(s
        .calendar
        .iter()
        .all(|st| st.rounds.iter().all(|(c, _)| c == "dfb-pokal")));
    // Keine Spiele nicht gewählter Wettbewerbe im Kalender
    let json = serde_json::to_string(&s.calendar).unwrap();
    assert!(!json.contains("champions-league") && !json.contains("fa-cup"));
    // DFB-Pokal-Teilnehmer aus der nicht gewählten 2. Bundesliga sind nur externe Teilnehmer
    assert!(s.external_clubs.iter().all(|c| c.league_id != "bundesliga"));
    assert!(s
        .external_clubs
        .iter()
        .any(|c| c.league_id == "bundesliga2"));
    // Nicht gewählte Liga ist nirgends als Liga vorhanden
    assert!(s.league("premier-league").is_none());
    let none = GameState::new_embedded_with(1, Some(sel(&["serie-a"], &[]))).unwrap();
    assert!(none.competitions.is_empty() && none.external_clubs.is_empty());
    assert_eq!(none.max_matchday(), 38);
    assert!(GameState::new_embedded_with(1, Some(sel(&["nope"], &[]))).is_err());
}

#[test]
fn knockout_rounds_are_ordered_and_shrink() {
    let s = GameState::new_embedded(1);
    for c in &s.competitions {
        let mut prev_date: Option<&str> = None;
        let mut prev_step = 0;
        for (i, r) in c.rounds.iter().enumerate() {
            assert_eq!(r.number as usize, i + 1);
            assert!(
                r.step > prev_step,
                "{}: Runde {} nicht nach Vorrunde",
                c.id,
                r.name
            );
            prev_step = r.step;
            if let (Some(p), Some(d)) = (prev_date, r.date.as_deref()) {
                assert!(d > p, "{}: Datum {} nicht nach {}", c.id, d, p);
            }
            prev_date = r.date.as_deref();
        }
        let ko: Vec<&Round> = c
            .rounds
            .iter()
            .filter(|r| r.phase == RoundPhase::Knockout)
            .collect();
        assert_eq!(ko.last().unwrap().survivors, 1, "{} endet mit Finale", c.id);
        assert!(ko.windows(2).all(|w| w[0].survivors > w[1].survivors));
    }
    for comp_id in ["champions-league", "europa-league"] {
        let euro = s.competition(comp_id).unwrap();
        assert_eq!(
            euro.rounds
                .iter()
                .filter(|r| r.phase == RoundPhase::LeaguePhase)
                .count(),
            8
        );
        assert_eq!(euro.fixtures.len(), 144);
        assert_eq!(euro.participants.len(), 36);
    }
}

#[test]
fn cup_rounds_sit_between_league_days() {
    let s = GameState::new_embedded(1);
    let mut last: i64 = i64::MIN;
    let mut league_days = 0;
    let mut cup_steps = 0;
    for st in &s.calendar {
        let d = day_number(st.date.as_deref().expect("jeder Schritt hat ein Datum")).unwrap();
        assert!(d >= last, "Kalender nicht chronologisch bei '{}'", st.label);
        last = d;
        if st.league_day.is_some() {
            league_days += 1;
            assert!(st.rounds.is_empty());
        } else {
            cup_steps += 1;
            assert!(!st.rounds.is_empty());
        }
    }
    assert_eq!(league_days, 46);
    assert!(cup_steps >= 20);
    // Jedes Pokalspiel gehört zu genau dem Schritt seiner Runde
    for c in &s.competitions {
        for m in &c.fixtures {
            assert!(s.calendar[m.step as usize - 1]
                .rounds
                .contains(&(c.id.clone(), m.matchday)));
        }
    }
}

#[test]
fn full_season_with_all_competitions_has_champions() {
    let mut s = GameState::new_embedded(7);
    let mut guard = 0;
    while !s.season_over() {
        s.finish_matchday().unwrap();
        guard += 1;
        assert!(guard < 500);
    }
    for c in &s.competitions {
        assert!(
            c.rounds.iter().all(|r| r.generated),
            "{} unvollständig",
            c.id
        );
        assert!(c.fixtures.iter().all(|m| m.status == MatchStatus::Played));
        let champ = c
            .champion()
            .unwrap_or_else(|| panic!("{} ohne Sieger", c.id));
        assert!(c.participants.contains(&champ));
        // K.o.-Sieger hat in jedem Spiel gewonnen oder war Beteiligter
        for m in c
            .fixtures
            .iter()
            .filter(|m| c.rounds[m.matchday as usize - 1].phase == RoundPhase::Knockout)
        {
            let w = m.winner.expect("K.o.-Spiel mit Sieger");
            assert!(w == m.home || w == m.away);
            if m.home_goals != m.away_goals {
                assert_eq!(
                    w,
                    if m.home_goals > m.away_goals {
                        m.home
                    } else {
                        m.away
                    }
                );
            }
        }
        let ids: HashSet<_> = c.fixtures.iter().map(|m| m.id).collect();
        assert_eq!(
            ids.len(),
            c.fixtures.len(),
            "doppelte Match-IDs in {}",
            c.id
        );
    }
}

#[test]
fn cup_match_via_ticker_and_state_roundtrip() {
    let mut s = GameState::new_embedded(3);
    // Schritt 1 ist eine Pokalrunde (Coppa Italia 1. Runde im August 2026)
    let step = s.current_step().unwrap().clone();
    assert!(step.league_day.is_none());
    let comp_id = step.rounds[0].0.clone();
    let m = s
        .competition(&comp_id)
        .unwrap()
        .fixtures
        .iter()
        .find(|m| m.step == 1)
        .unwrap()
        .clone();
    s.submit_match(m.id, vec![]).unwrap();
    let played = s
        .competition(&comp_id)
        .unwrap()
        .fixtures
        .iter()
        .find(|x| x.id == m.id)
        .unwrap();
    assert_eq!(played.status, MatchStatus::Played);
    assert!(
        played.winner.is_some(),
        "Remis wird per Entscheidung aufgelöst"
    );
    let json = serde_json::to_string(&s).unwrap();
    let back: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.selection, s.selection);
    assert_eq!(back.calendar.len(), s.calendar.len());
    assert_eq!(back.competitions.len(), 6);
}

#[test]
fn api_catalog_and_new_game_selection() {
    use serde_json::json;
    let mut s = GameState::new_embedded(1);
    let cat = sim_core::api::dispatch(&mut s, "catalog", json!({})).unwrap();
    assert_eq!(cat.as_array().unwrap().len(), 26);
    let ov = sim_core::api::dispatch(
        &mut s,
        "new_game",
        json!({"leagues": ["laliga"], "competitions": ["copa-del-rey"]}),
    )
    .unwrap();
    assert_eq!(ov["leagues"].as_array().unwrap().len(), 1);
    assert_eq!(ov["competitions"].as_array().unwrap().len(), 1);
    let md = sim_core::api::dispatch(&mut s, "matchday", json!({})).unwrap();
    assert!(md
        .as_array()
        .unwrap()
        .iter()
        .all(|m| m["league_id"] == "copa-del-rey" || m["league_id"] == "laliga"));
}

#[test]
fn external_clubs_have_real_complete_squads() {
    let s = GameState::new_embedded(1);
    assert_eq!(s.external_clubs.len(), 11);
    for c in &s.external_clubs {
        assert!(c.players.len() >= 18, "{}: {}", c.name, c.players.len());
        let gks = c
            .players
            .iter()
            .filter(|p| p.position == Position::TW)
            .count();
        assert!(gks >= 2, "{}: {} TW", c.name, gks);
        for grp in [
            PositionGroup::Verteidigung,
            PositionGroup::Mittelfeld,
            PositionGroup::Sturm,
        ] {
            assert!(
                c.players.iter().any(|p| p.position.line() == grp),
                "{} ohne {:?}",
                c.name,
                grp
            );
        }
        assert!(c.budget > 0);
    }
    // Die meisten Spieler tragen eine echte API-ID.
    let ext_with_id = s
        .external_clubs
        .iter()
        .flat_map(|c| &c.players)
        .filter(|p| p.api_id.is_some())
        .count();
    assert!(ext_with_id > 11 * 18);
}

#[test]
fn twenty_leagues_integrity_deduplication_and_season_rollover() {
    let mut s = GameState::new_embedded(42);
    assert_eq!(s.leagues.len(), 20);
    assert_eq!(s.competitions.len(), 6);

    let new_leagues = [
        ("pro-league", 18usize, 34u16),
        ("chance-liga", 16, 30),
        ("super-league-1", 14, 26),
        ("austrian-bundesliga", 12, 22),
        ("scottish-premiership", 12, 22),
        ("ekstraklasa", 18, 34),
    ];
    for (lid, expected_clubs, expected_mds) in new_leagues {
        let lg = s
            .league(lid)
            .unwrap_or_else(|| panic!("Neue Liga '{lid}' fehlt"));
        assert_eq!(lg.clubs.len(), expected_clubs, "{lid} Vereinsanzahl");
        assert_eq!(lg.matchday_count, expected_mds, "{lid} Spieltage");
        assert_eq!(
            lg.fixtures.len(),
            expected_clubs * (expected_clubs - 1),
            "{lid} Spiele gesamt"
        );
    }

    // 0 doppelte Klub-IDs, 0 doppelte Klubnamen, 0 doppelte Spieler-IDs
    let mut club_ids = HashSet::new();
    let mut club_names = HashSet::new();
    let mut player_ids = HashSet::new();
    for c in s
        .leagues
        .iter()
        .flat_map(|l| l.clubs.iter())
        .chain(s.external_clubs.iter())
    {
        assert!(club_ids.insert(c.id), "Doppelte Club-ID: {}", c.id);
        assert!(
            club_names.insert(c.name.clone()),
            "Doppelter Club-Name: {}",
            c.name
        );
        assert!(c.players.len() >= 18, "Zu kleiner Kader: {}", c.name);
        assert!(
            c.players
                .iter()
                .filter(|p| p.position == Position::TW)
                .count()
                >= 2,
            "Zu wenige TW: {}",
            c.name
        );
        for p in &c.players {
            assert!(player_ids.insert(p.id), "Doppelte Player-ID: {}", p.id);
            assert!((1..=99).contains(&p.overall), "Ungültiges OVR: {}", p.name);
            assert!(
                p.attributes.matches_position(p.position) && p.attributes.all_in_range(),
                "Ungültige Attribute: {} ({})",
                p.name,
                c.name
            );
            assert!(
                p.contract_until >= 2027,
                "Ungültiger Vertrag: {} ({})",
                p.name,
                p.contract_until
            );
            assert!(p.market_value > 0, "Marktwert 0: {}", p.name);
        }
    }

    // Fallback: Wenn eine neue Liga (z. B. Belgien) nicht aktiviert ist, bleibt Club Brugge in der CL als Externer spielbar
    let no_bel =
        GameState::new_embedded_with(42, Some(sel(&["bundesliga"], &["champions-league"])))
            .unwrap();
    assert!(no_bel.league("pro-league").is_none());
    assert!(no_bel
        .external_clubs
        .iter()
        .any(|c| c.name == "Club Brugge"));

    // Komplette Saison simulieren, SaveFile-Roundtrip & Saisonübergang in 2027/28 testen
    while !s.season_over() {
        s.finish_matchday().unwrap();
    }
    let save_json = serde_json::to_string(&s).unwrap();
    let mut restored: GameState = serde_json::from_str(&save_json).unwrap();
    let adv = sim_core::season::advance_to_next_season(&mut restored).unwrap();
    assert_eq!(adv.new_season_year, 2027);
    assert_eq!(restored.leagues.len(), 20);
    assert_eq!(restored.competitions.len(), 6);
    assert_eq!(
        restored
            .competition("champions-league")
            .unwrap()
            .participants
            .len(),
        36
    );
    assert_eq!(
        restored
            .competition("europa-league")
            .unwrap()
            .participants
            .len(),
        36
    );
}

#[test]
fn transfer_between_external_and_league_club_works_both_ways() {
    use sim_core::transfer::{search_market, transfer, MarketFilter};
    let mut s = GameState::new_embedded(1);
    let ext = s.external_clubs[0].clone();
    let lg = s.leagues[0].clubs[0].clone();
    s.find_club_mut(lg.id).unwrap().budget = 1_000_000_000;
    s.find_club_mut(ext.id).unwrap().budget = 1_000_000_000;

    let market = search_market(
        &s,
        &MarketFilter {
            league_id: Some("extern".into()),
            limit: Some(5000),
            ..Default::default()
        },
    );
    assert!(market.iter().any(|m| m.club_id == ext.id));

    let p_ext = ext.players[0].id;
    transfer(&mut s, p_ext, lg.id, None).unwrap();
    assert!(s.find_player(p_ext).unwrap().0.id == lg.id);

    let p_lg = lg.players.iter().find(|p| p.id != p_ext).unwrap().id;
    transfer(&mut s, p_lg, ext.id, None).unwrap();
    assert!(s.find_player(p_lg).unwrap().0.id == ext.id);
}
