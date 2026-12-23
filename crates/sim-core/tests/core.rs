use serde_json::json;
use sim_core::api::dispatch;
use sim_core::model::*;
use sim_core::schedule::round_robin;
use sim_core::sim::score_from_events;
use sim_core::table::compute_table;
use sim_core::GameState;

#[test]
fn loads_all_twenty_leagues() {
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
            "serie-b",
            "ligue-1",
            "eredivisie",
            "superliga",
            "eliteserien",
            "primeira-liga",
            "super-lig",
            "pro-league",
            "chance-liga",
            "super-league-1",
            "austrian-bundesliga",
            "scottish-premiership",
            "ekstraklasa",
        ]
    );
    for l in &s.leagues {
        assert_eq!(l.matchday_count as usize, 2 * (l.clubs.len() - 1));
        assert_eq!(l.fixtures.len(), l.clubs.len() * (l.clubs.len() - 1));
        for c in &l.clubs {
            assert!(
                c.players.len() >= 18,
                "{} hat nur {} Spieler",
                c.name,
                c.players.len()
            );
            let gks = c
                .players
                .iter()
                .filter(|p| p.position == Position::TW)
                .count();
            assert!(gks >= 2, "{} hat nur {gks} Torhüter", c.name);
            let real_count = c
                .players
                .iter()
                .filter(|p| p.api_id.is_some() || p.birth_date.is_some())
                .count();
            assert!(
                real_count >= 11,
                "{}: zu wenige reale Kader-Spieler ({}/{})",
                c.name,
                real_count,
                c.players.len()
            );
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
    let expected_fee =
        sim_core::transfer::transfer_fee(p.market_value, p.contract_until, s.season_year);
    let r = dispatch(
        &mut s,
        "transfer",
        json!({"player_id": p.id, "to_club_id": buyer.id}),
    )
    .unwrap();
    assert_eq!(r["fee"].as_u64().unwrap(), expected_fee);
    let (new_club, moved) = s.find_player(p.id).unwrap();
    assert_eq!(new_club.id, buyer.id);
    assert!(
        (s.season_year + 3..=s.season_year + 5).contains(&moved.contract_until),
        "Neuer Vertrag nach Transfer erwartet in {}..={}, bekam {}",
        s.season_year + 3,
        s.season_year + 5,
        moved.contract_until
    );
    assert_eq!(
        s.find_club(buyer.id).unwrap().1.budget,
        buyer.budget - expected_fee
    );
    assert_eq!(
        s.find_club(seller.id).unwrap().1.budget,
        seller.budget + expected_fee
    );
    // zu niedriges Angebot / kein Budget
    let q = s.leagues[0].clubs[0]
        .players
        .iter()
        .max_by_key(|pl| pl.market_value)
        .unwrap()
        .clone();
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
    let custom = r#"{"id":"x","name":"X","country":"Y","tier":1,"season":"2026/27",
        "clubs":[{"name":"A","strength":50},{"name":"B","strength":60},{"name":"C","strength":55}]}"#;
    let mut s = GameState::new(1, &[custom], &[] as &[&str]).unwrap();
    assert_eq!(s.leagues[0].matchday_count, 6); // 3 Teams -> Spielfrei, 2 * 3 Runden
    let exported = dispatch(&mut s, "export_state", json!({})).unwrap();
    dispatch(&mut s, "import_state", json!({"json": exported})).unwrap();
}

#[test]
fn embedded_real_schedules_2026_27() {
    let s = GameState::new_embedded_leagues_only(1);
    assert_eq!(s.season_year, 2026);
    assert_eq!(s.season_label(), "2026/27");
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
            ("serie-b", 38),
            ("ligue-1", 34),
            ("eredivisie", 34),
            ("superliga", 22),
            ("eliteserien", 30),
            ("primeira-liga", 34),
            ("super-lig", 34),
            ("pro-league", 34),
            ("chance-liga", 30),
            ("super-league-1", 26),
            ("austrian-bundesliga", 22),
            ("scottish-premiership", 22),
            ("ekstraklasa", 34),
        ]
    );
    let bl = &s.leagues[0];
    let opener = bl
        .fixtures
        .iter()
        .find(|m| m.matchday == 1 && bl.club(m.home).unwrap().name == "FC Bayern München")
        .unwrap();
    assert_eq!(bl.club(opener.away).unwrap().name, "VfB Stuttgart");
    assert_eq!(opener.date.as_deref(), Some("2026-08-28"));
    assert_eq!(s.max_matchday(), 46);
}

#[test]
fn data_integrity_2026_27_clubs_squads_schedules_and_logos() {
    use std::collections::{HashMap, HashSet};
    let s = GameState::new_embedded(1);
    assert_eq!(s.season_year, 2026);
    assert_eq!(s.season_label(), "2026/27");

    let frontend_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../frontend");
    let club_logos_raw = std::fs::read_to_string(frontend_dir.join("src/lib/clubLogos.json"))
        .expect("clubLogos.json lesbar");
    let club_logos: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&club_logos_raw).expect("clubLogos.json gültiges JSON");
    let trophy_logos_raw = std::fs::read_to_string(frontend_dir.join("src/lib/trophyLogos.json"))
        .expect("trophyLogos.json lesbar");
    let trophy_logos: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&trophy_logos_raw).expect("trophyLogos.json gültiges JSON");

    for l in &s.leagues {
        let comp_png = frontend_dir.join(format!("public/logos/competitions/{}.png", l.id));
        assert!(
            comp_png.is_file(),
            "Fehlendes Wettbewerbs-Logo für Liga '{}' unter {}",
            l.id,
            comp_png.display()
        );
        let trophy_file = trophy_logos
            .get(&l.id)
            .and_then(|v| v.as_str())
            .unwrap_or("");
        assert!(
            !trophy_file.is_empty()
                && frontend_dir
                    .join(format!("public/logos/trophies/{trophy_file}"))
                    .is_file(),
            "Fehlende Trophäe für Liga '{}' in trophyLogos.json",
            l.id
        );
    }
    for c in &s.competitions {
        let comp_png = frontend_dir.join(format!("public/logos/competitions/{}.png", c.id));
        assert!(
            comp_png.is_file(),
            "Fehlendes Wettbewerbs-Logo für Pokal '{}' unter {}",
            c.id,
            comp_png.display()
        );
    }

    let mut all_club_ids = HashSet::new();
    let mut all_club_names = HashSet::new();
    for c in s
        .leagues
        .iter()
        .flat_map(|l| l.clubs.iter())
        .chain(s.external_clubs.iter())
    {
        assert!(all_club_ids.insert(c.id), "doppelte Club-ID {}", c.id);
        assert!(
            all_club_names.insert(c.name.clone()),
            "doppelter Vereinsname '{}'",
            c.name
        );
        let gks = c
            .players
            .iter()
            .filter(|p| p.position == Position::TW)
            .count();
        assert!(gks >= 2, "{} hat nur {gks} Torhüter", c.name);
        assert!(
            c.players.len() >= 18,
            "{} hat nur {} Spieler",
            c.name,
            c.players.len()
        );
        let logo_file = club_logos
            .get(&c.name)
            .and_then(|v| v.as_str())
            .unwrap_or("");
        assert!(
            logo_file.ends_with(".png")
                && frontend_dir
                    .join(format!("public/logos/clubs/{logo_file}"))
                    .is_file(),
            "Fehlendes HD-Logo für '{}' in clubLogos.json",
            c.name
        );
    }
    assert_eq!(all_club_ids.len(), 363);
    assert_eq!(all_club_names.len(), 363);

    // Ligen: keine doppelten Paarungen, kein Team doppelt pro Spieltag, alle Teams existent.
    for l in &s.leagues {
        assert_eq!(l.season, "2026/27");
        let mut pairs: HashSet<(u32, u32)> = HashSet::new();
        let mut by_md: HashMap<u16, HashSet<u32>> = HashMap::new();
        for m in &l.fixtures {
            assert_ne!(m.home, m.away);
            assert!(all_club_ids.contains(&m.home) && all_club_ids.contains(&m.away));
            assert!(
                pairs.insert((m.home, m.away)),
                "{}: doppelte Paarung ({}, {})",
                l.id,
                m.home,
                m.away
            );
            let seen = by_md.entry(m.matchday).or_default();
            assert!(
                seen.insert(m.home) && seen.insert(m.away),
                "{} Spieltag {}: Verein doppelt eingeteilt",
                l.id,
                m.matchday
            );
        }
    }

    // Pokale & CL: alle Teilnehmer & Paarungen verweisen auf existierende Vereine; CL-Ligaphase kollisionsfrei.
    for c in &s.competitions {
        assert_eq!(c.season, "2026/27");
        for cid in &c.participants {
            assert!(
                all_club_ids.contains(cid),
                "{}: unbekannter Teilnehmer {cid}",
                c.id
            );
        }
        let mut by_round: HashMap<u16, HashSet<u32>> = HashMap::new();
        for m in &c.fixtures {
            assert_ne!(m.home, m.away);
            assert!(all_club_ids.contains(&m.home) && all_club_ids.contains(&m.away));
            let seen = by_round.entry(m.matchday).or_default();
            assert!(
                seen.insert(m.home) && seen.insert(m.away),
                "{} Runde {}: Verein doppelt eingeteilt",
                c.id,
                m.matchday
            );
        }
    }
}

#[test]
fn embedded_squads_use_all_eleven_german_positions() {
    let squad_files = sim_core::data::parse_squads(&sim_core::data::embedded_squads()).unwrap();
    let mut counts: std::collections::HashMap<Position, usize> = std::collections::HashMap::new();
    let mut total = 0usize;
    for file in &squad_files {
        for club in &file.clubs {
            for p in &club.players {
                *counts.entry(p.position).or_insert(0) += 1;
                total += 1;
            }
        }
    }
    assert_eq!(
        total, 10_480,
        "Erwartete 10.480 Spieler in den 21 Kaderdateien, gefunden: {total}"
    );
    for pos in Position::ALL {
        let n = counts.get(&pos).copied().unwrap_or(0);
        assert!(
            n >= 10,
            "Position {:?} ({}) kommt zu selten vor: {n}",
            pos,
            pos.label_de()
        );
    }
}

#[test]
fn market_search_supports_exact_positions_and_position_groups() {
    let mut s = GameState::new_embedded(1);

    // Exakte Detail-Positionen
    for pos in Position::ALL {
        let res = dispatch(
            &mut s,
            "market_search",
            json!({ "position": pos.code(), "limit": 200 }),
        )
        .unwrap();
        let arr = res.as_array().unwrap();
        assert!(!arr.is_empty(), "Keine Treffer für Detail-Position {pos:?}");
        assert!(
            arr.iter().all(|e| e["position"] == pos.code()),
            "Unerwartete Position bei Filter {:?}",
            pos
        );
    }

    // Positionsgruppen (ABW/Verteidigung, MF/Mittelfeld, ST_GRP/Sturm, TW/Torwart)
    let group_cases: &[(&str, PositionGroup)] = &[
        ("TW", PositionGroup::Torwart),
        ("Torwart", PositionGroup::Torwart),
        ("ABW", PositionGroup::Verteidigung),
        ("Verteidigung", PositionGroup::Verteidigung),
        ("MF", PositionGroup::Mittelfeld),
        ("Mittelfeld", PositionGroup::Mittelfeld),
        ("ST_GRP", PositionGroup::Sturm),
        ("Sturm", PositionGroup::Sturm),
    ];
    for &(filter_str, expected_group) in group_cases {
        let res = dispatch(
            &mut s,
            "market_search",
            json!({ "position": filter_str, "limit": 200 }),
        )
        .unwrap();
        let arr = res.as_array().unwrap();
        assert!(
            !arr.is_empty(),
            "Keine Treffer für Positionsgruppe '{filter_str}'"
        );
        for entry in arr {
            let p: Position = serde_json::from_value(entry["position"].clone()).unwrap();
            assert_eq!(
                p.line(),
                expected_group,
                "Filter '{filter_str}' lieferte unerwartete Position {p:?}"
            );
        }
    }

    // Gruppen-Filter "ABW" liefert tatsächlich gemischte Verteidiger (nicht nur IV)
    let abw = dispatch(
        &mut s,
        "market_search",
        json!({ "position": "ABW", "limit": 500 }),
    )
    .unwrap();
    let abw_positions: std::collections::HashSet<String> = abw
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["position"].as_str().unwrap().to_string())
        .collect();
    assert!(abw_positions.contains("IV"));
    assert!(abw_positions.contains("LV"));
    assert!(abw_positions.contains("RV"));
}

#[test]
fn fc27_attributes_and_stage_names_data_integrity() {
    let squad_files = sim_core::data::parse_squads(&sim_core::data::embedded_squads()).unwrap();
    let mut total = 0usize;
    let mut common_names = 0usize;
    for file in &squad_files {
        for club in &file.clubs {
            for p in &club.players {
                total += 1;
                assert!(
                    !p.name.trim().is_empty(),
                    "Leerer Anzeigename bei Verein {}",
                    club.club
                );
                let attrs = p.attributes.expect("Jeder Spieler braucht FC-27-Attribute");
                assert!(
                    attrs.matches_position(p.position),
                    "Attribut-Variante passt nicht zu Position {:?} bei {}",
                    p.position,
                    p.name
                );
                assert!(
                    attrs.all_in_range(),
                    "Attribut außerhalb 1..=99 bei {}",
                    p.name
                );
                if p.first_name.as_deref() == Some("") {
                    common_names += 1;
                    assert_eq!(
                        p.last_name.as_deref(),
                        Some(p.name.as_str()),
                        "Künstlername inkonsistent bei {}",
                        p.name
                    );
                }
            }
        }
    }
    assert_eq!(total, 10_480);
    assert!(
        common_names >= 1200,
        "Erwartete mindestens 1200 Künstlernamen, gefunden: {common_names}"
    );

    // Stichproben im geladenen GameState
    let state = GameState::new_embedded(1);
    let find = |needle: &str| {
        state
            .leagues
            .iter()
            .flat_map(|l| l.clubs.iter())
            .chain(state.external_clubs.iter())
            .flat_map(|c| c.players.iter())
            .find(|p| p.name == needle)
            .cloned()
    };

    let kane = find("Harry Kane").expect("Harry Kane vorhanden");
    assert_eq!(kane.overall, 90);
    assert_eq!(kane.first_name, "Harry");
    assert_eq!(kane.last_name, "Kane");
    assert!(matches!(
        kane.attributes,
        PlayerAttributes::Forward { finishing: 96, .. }
    ));

    let neuer = find("Manuel Neuer").expect("Manuel Neuer vorhanden");
    assert_eq!(neuer.overall, 81);
    assert!(matches!(
        neuer.attributes,
        PlayerAttributes::Goalkeeper { kicking: 87, .. }
    ));

    let rodri = find("Rodri").expect("Rodri vorhanden");
    assert_eq!(rodri.overall, 90);
    assert_eq!(rodri.first_name, "");
    assert_eq!(rodri.last_name, "Rodri");
    assert!(matches!(
        rodri.attributes,
        PlayerAttributes::Midfielder {
            long_passing: 91,
            ..
        }
    ));

    let vini = find("Vini Jr.").expect("Vini Jr. vorhanden");
    assert_eq!(vini.overall, 89);
    assert_eq!(vini.first_name, "");
    assert_eq!(vini.last_name, "Vini Jr.");
    assert!(matches!(
        vini.attributes,
        PlayerAttributes::Forward { finishing: 87, .. }
    ));
}

#[test]
fn played_rounds_returns_chronological_history_and_matches_last_results() {
    let mut s = GameState::new_embedded_leagues_only(42);
    dispatch(
        &mut s,
        "new_game",
        json!({ "seed": 42, "leagues": ["bundesliga"], "competitions": [] }),
    )
    .unwrap();

    // Vor dem ersten Spieltag ist die Historie leer.
    let initial = dispatch(&mut s, "played_rounds", json!({ "id": "bundesliga" })).unwrap();
    assert_eq!(initial.as_array().unwrap().len(), 0);

    // 3 Spieltage simulieren.
    for _ in 0..3 {
        dispatch(&mut s, "finish_matchday", json!({})).unwrap();
    }

    let rounds = dispatch(&mut s, "played_rounds", json!({ "id": "bundesliga" })).unwrap();
    let arr = rounds.as_array().unwrap();
    assert_eq!(arr.len(), 3, "Erwartete 3 gespielte Bundesliga-Spieltage");

    for (idx, round) in arr.iter().enumerate() {
        let md = (idx + 1) as u64;
        assert_eq!(round["matchday"].as_u64(), Some(md));
        assert_eq!(
            round["round_label"].as_str(),
            Some(format!("{md}. Spieltag").as_str())
        );
        let matches = round["matches"].as_array().unwrap();
        assert_eq!(matches.len(), 9, "Bundesliga hat 9 Partien pro Spieltag");
        for m in matches {
            assert_eq!(m["status"].as_str(), Some("played"));
            assert_eq!(m["matchday"].as_u64(), Some(md));
            // Spielbericht jeder historischen Partie bleibt abrufbar.
            let mid = m["id"].as_u64().unwrap();
            let report = dispatch(&mut s, "match_report", json!({ "match_id": mid })).unwrap();
            assert_eq!(report["id"].as_u64(), Some(mid));
        }
    }

    // Abwärtskompatibilität: letzte Runde stimmt mit `last_results` überein.
    let last = dispatch(&mut s, "last_results", json!({ "id": "bundesliga" })).unwrap();
    assert_eq!(arr.last().unwrap()["matches"], last);

    // Auch der exakte WASM-Einstiegspunkt (`dispatch_json_with_db_and_achievements`) kennt `played_rounds`.
    let mut db = sim_core::editor::CustomDatabase::default();
    let mut profile = sim_core::achievements::AchievementProfile::default();
    let wasm_json = sim_core::api::dispatch_json_with_db_and_achievements(
        &mut s,
        &mut db,
        &mut profile,
        "played_rounds",
        r#"{"id":"bundesliga"}"#,
        "2026-09-15T12:00:00Z",
    )
    .unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&wasm_json).unwrap();
    assert_eq!(parsed.as_array().unwrap().len(), 3);
}

#[test]
fn historical_table_up_to_matchday_and_form_column() {
    let mut s = GameState::new_embedded(42);
    dispatch(
        &mut s,
        "new_game",
        json!({ "seed": 42, "leagues": ["bundesliga"], "competitions": [] }),
    )
    .unwrap();

    // 0 Spiele -> Form ist leer
    let t0 = dispatch(&mut s, "table", json!({ "league_id": "bundesliga" })).unwrap();
    for row in t0.as_array().unwrap() {
        assert_eq!(row["played"].as_u64(), Some(0));
        assert_eq!(row["form"].as_array().unwrap().len(), 0);
    }

    // 6 Spieltage simulieren -> Form enthält maximal 5 Einträge (W/U/L)
    for _ in 0..6 {
        dispatch(&mut s, "finish_matchday", json!({})).unwrap();
    }

    let t_now = dispatch(&mut s, "table", json!({ "league_id": "bundesliga" })).unwrap();
    for row in t_now.as_array().unwrap() {
        assert_eq!(row["played"].as_u64(), Some(6));
        let form = row["form"].as_array().unwrap();
        assert_eq!(form.len(), 5, "Form-Spalte darf maximal 5 Spiele zeigen");
        for f in form {
            let ch = f.as_str().unwrap();
            assert!(
                matches!(ch, "W" | "U" | "L"),
                "Ungültiges Form-Zeichen: {ch}"
            );
        }
    }

    // Historische Tabelle nach Spieltag 1: jedes Team hat exakt Sp = 1 und len(form) == 1
    let t1 = dispatch(
        &mut s,
        "table",
        json!({ "league_id": "bundesliga", "max_matchday": 1 }),
    )
    .unwrap();
    for row in t1.as_array().unwrap() {
        assert_eq!(row["played"].as_u64(), Some(1));
        assert_eq!(row["form"].as_array().unwrap().len(), 1);
    }

    // Historische Tabelle nach Spieltag 3: jedes Team hat exakt Sp = 3 und len(form) == 3
    let t3 = dispatch(
        &mut s,
        "table",
        json!({ "league_id": "bundesliga", "max_matchday": 3 }),
    )
    .unwrap();
    for row in t3.as_array().unwrap() {
        assert_eq!(row["played"].as_u64(), Some(3));
        assert_eq!(row["form"].as_array().unwrap().len(), 3);
    }
}
