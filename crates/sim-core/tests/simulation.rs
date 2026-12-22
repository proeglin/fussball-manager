use serde_json::json;
use sim_core::api::dispatch;
use sim_core::model::*;
use sim_core::rng::Rng;
use sim_core::sim::{select_lineup, simulate_match, simulate_match_with_options, SimOptions};
use sim_core::GameState;
use std::collections::HashMap;

fn make_club(id: ClubId, name: &str, overall: u8) -> Club {
    let mut players = Vec::new();
    let mut pid = id * 100;
    let specs = [
        (Position::TW, 2),
        (Position::IV, 3),
        (Position::LV, 2),
        (Position::RV, 1),
        (Position::DM, 2),
        (Position::OM, 2),
        (Position::LM, 1),
        (Position::RM, 1),
        (Position::ST, 2),
        (Position::LF, 1),
        (Position::RF, 1),
    ];
    for (pos, count) in specs {
        for i in 0..count {
            pid += 1;
            let rating = overall.saturating_sub((i as u8) * 2).max(30);
            let pname = format!("{name} {:?} {}", pos, i + 1);
            let (first_name, last_name) = split_display_name(&pname);
            players.push(Player {
                id: pid,
                name: pname,
                first_name,
                last_name,
                position: pos,
                age: 25,
                birth_date: None,
                api_id: None,
                overall: rating,
                market_value: 1_000_000,
                contract_until: 2029,
                attributes: PlayerAttributes::from_overall(pos, rating, pid as u64),
                stats: PlayerStats::default(),
                suspension: None,
                injury: None,
                league_yellow_cards: 0,
                last_development: None,
            });
        }
    }
    Club {
        id,
        name: name.into(),
        short: name.chars().take(3).collect(),
        league_id: "test".into(),
        strength: overall,
        budget: 50_000_000,
        players,
        season_finance: ClubSeasonFinance::default(),
    }
}

fn assert_event_invariants(outcome: &sim_core::sim::MatchOutcome) {
    assert!(outcome.stats.home_chances >= outcome.home_goals);
    assert!(outcome.stats.away_chances >= outcome.away_goals);

    let total_duels = outcome.stats.home_duels_won + outcome.stats.away_duels_won;
    assert!(
        (90..=125).contains(&total_duels),
        "total_duels out of range: {total_duels}"
    );
    let home_duel_pct = outcome.stats.home_duels_won as f64 / total_duels as f64 * 100.0;
    let away_duel_pct = outcome.stats.away_duels_won as f64 / total_duels as f64 * 100.0;
    assert!((home_duel_pct + away_duel_pct - 100.0).abs() < 1e-6);
    assert!(
        (35.0..=65.0).contains(&home_duel_pct),
        "home_duel_pct out of range: {home_duel_pct:.1}%"
    );

    // Platzverweis- und Verletzungsminuten sammeln (früheste Minute je Spieler)
    let mut red_minute: HashMap<PlayerId, u8> = HashMap::new();
    let mut injury_minute: HashMap<PlayerId, u8> = HashMap::new();
    for e in &outcome.events {
        match &e.kind {
            EventKind::RedCard { player } => {
                red_minute
                    .entry(*player)
                    .and_modify(|m| *m = (*m).min(e.minute))
                    .or_insert(e.minute);
            }
            EventKind::Injury {
                player,
                injury_kind,
                matches_out,
            } => {
                assert!(
                    injury_kind.as_deref().map_or(false, |s| !s.is_empty()),
                    "Simulierte Verletzung braucht eine Bezeichnung"
                );
                assert!(
                    matches_out.map_or(false, |d| (1..=6).contains(&d)),
                    "Simulierte Verletzungsdauer außerhalb 1..=6: {:?}",
                    matches_out
                );
                injury_minute
                    .entry(*player)
                    .and_modify(|m| *m = (*m).min(e.minute))
                    .or_insert(e.minute);
            }
            _ => {}
        }
    }

    for e in &outcome.events {
        match &e.kind {
            EventKind::Goal {
                scorer,
                assist,
                penalty,
                own_goal,
            } => {
                if let Some(a) = assist {
                    assert_ne!(*a, *scorer, "Vorlagengeber darf nicht Torschütze sein");
                    assert!(!penalty, "Keine Vorlage bei Elfmeter");
                    assert!(!own_goal, "Keine Vorlage bei Eigentor");
                    if let Some(&rm) = red_minute.get(a) {
                        assert!(
                            e.minute < rm,
                            "Vorlage in Minute {} nach Roter Karte in Minute {}",
                            e.minute,
                            rm
                        );
                    }
                    if let Some(&im) = injury_minute.get(a) {
                        assert!(
                            e.minute < im,
                            "Vorlage in Minute {} ab Verletzungsminute {}",
                            e.minute,
                            im
                        );
                    }
                }
                if let Some(&rm) = red_minute.get(scorer) {
                    assert!(
                        e.minute < rm,
                        "Tor in Minute {} nach Roter Karte in Minute {}",
                        e.minute,
                        rm
                    );
                }
                if let Some(&im) = injury_minute.get(scorer) {
                    assert!(
                        e.minute < im,
                        "Tor in Minute {} ab Verletzungsminute {}",
                        e.minute,
                        im
                    );
                }
            }
            EventKind::YellowCard { player } => {
                if let Some(&rm) = red_minute.get(player) {
                    // Gelb-Rot hat Gelbe und Rote in derselben Minute; danach darf nichts mehr kommen
                    assert!(
                        e.minute <= rm,
                        "Gelbe Karte in Minute {} nach Roter Karte in Minute {}",
                        e.minute,
                        rm
                    );
                }
                if let Some(&im) = injury_minute.get(player) {
                    assert!(
                        e.minute < im,
                        "Gelbe Karte in Minute {} ab Verletzungsminute {}",
                        e.minute,
                        im
                    );
                }
            }
            EventKind::RedCard { player } => {
                let rm = red_minute[player];
                assert_eq!(e.minute, rm, "Doppelte Rote Karte für Spieler {player}");
                if let Some(&im) = injury_minute.get(player) {
                    assert!(
                        e.minute < im,
                        "Rote Karte in Minute {} ab Verletzungsminute {}",
                        e.minute,
                        im
                    );
                }
            }
            _ => {}
        }
    }
}

#[test]
fn monte_carlo_calibration_balanced_and_favorite_vs_underdog() {
    let mut rng = Rng::new(202526);

    // 1. 600 ausgeglichene Duelle (75 vs 75)
    let team_a = make_club(1, "Alpha FC", 75);
    let team_b = make_club(2, "Beta SC", 75);

    let n_balanced = 600usize;
    let mut total_goals = 0u64;
    let mut total_chances = 0u64;
    let mut total_yellows = 0u64;
    let mut total_reds = 0u64;
    let mut home_wins = 0u64;
    let mut away_wins = 0u64;

    for _ in 0..n_balanced {
        let out = simulate_match(&team_a, &team_b, &mut rng);
        assert_event_invariants(&out);
        total_goals += (out.home_goals + out.away_goals) as u64;
        total_chances += (out.stats.home_chances + out.stats.away_chances) as u64;
        total_yellows += (out.stats.home_yellow_cards + out.stats.away_yellow_cards) as u64;
        total_reds += (out.stats.home_red_cards + out.stats.away_red_cards) as u64;
        if out.home_goals > out.away_goals {
            home_wins += 1;
        } else if out.away_goals > out.home_goals {
            away_wins += 1;
        }
    }

    let avg_goals = total_goals as f64 / n_balanced as f64;
    let avg_chances_per_team = total_chances as f64 / (2 * n_balanced) as f64;
    let avg_yellows_per_team = total_yellows as f64 / (2 * n_balanced) as f64;
    let avg_reds_per_team = total_reds as f64 / (2 * n_balanced) as f64;

    // 2. 600 Favorit-vs-Underdog-Duelle (~15 Stärke-Differenz, neutraler Ort)
    let favorite = make_club(3, "FC Favorit", 83);
    let underdog = make_club(4, "SC Underdog", 68);
    let n_mismatch = 600usize;
    let mut fav_wins = 0u64;
    let mut dog_wins = 0u64;
    let mut draws = 0u64;

    for _ in 0..n_mismatch {
        let out = simulate_match_with_options(
            &favorite,
            &underdog,
            SimOptions {
                neutral_venue: true,
            },
            &mut rng,
        );
        assert_event_invariants(&out);
        if out.home_goals > out.away_goals {
            fav_wins += 1;
        } else if out.away_goals > out.home_goals {
            dog_wins += 1;
        } else {
            draws += 1;
        }
    }

    let fav_win_rate = fav_wins as f64 / n_mismatch as f64;
    let upset_rate = dog_wins as f64 / n_mismatch as f64;

    println!(
        "Calibration (600 balanced + 600 mismatch): avg_goals={avg_goals:.2}, avg_chances/team={avg_chances_per_team:.2}, avg_yellows/team={avg_yellows_per_team:.2}, avg_reds/team={avg_reds_per_team:.3}, home_wins={home_wins}, away_wins={away_wins}, fav_win_rate={:.1}%, draw_rate={:.1}%, upset_rate={:.1}%",
        fav_win_rate * 100.0,
        (draws as f64 / n_mismatch as f64) * 100.0,
        upset_rate * 100.0
    );

    assert!(
        (2.2..=3.3).contains(&avg_goals),
        "avg_goals {avg_goals:.2} außerhalb [2.2, 3.3]"
    );
    assert!(
        (6.0..=16.0).contains(&avg_chances_per_team),
        "avg_chances/team {avg_chances_per_team:.2} außerhalb [6.0, 16.0]"
    );
    assert!(
        (1.0..=3.0).contains(&avg_yellows_per_team),
        "avg_yellows/team {avg_yellows_per_team:.2} außerhalb [1.0, 3.0]"
    );
    assert!(
        avg_reds_per_team < 0.25,
        "avg_reds/team {avg_reds_per_team:.3} zu hoch (>= 0.25)"
    );
    assert!(
        home_wins > away_wins,
        "Heimvorteil nicht erkennbar ({home_wins} vs {away_wins})"
    );
    assert!(
        fav_win_rate > 0.50 && fav_wins > dog_wins * 2,
        "Favorit gewinnt nicht klar genug ({:.1}% vs {:.1}%)",
        fav_win_rate * 100.0,
        upset_rate * 100.0
    );
    assert!(
        upset_rate > 0.05 && upset_rate < 0.35,
        "Upset-Quote {:.1}% außerhalb (5%, 35%)",
        upset_rate * 100.0
    );
}

#[test]
fn thin_squad_without_goalkeeper_simulates_cleanly() {
    let mut rng = Rng::new(99);
    let mut thin = make_club(10, "Dünner Kader", 62);
    thin.players.retain(|p| p.position != Position::TW);
    thin.players.truncate(12);
    let normal = make_club(11, "Normal FC", 70);

    let lineup = select_lineup(&thin, &mut rng);
    assert_eq!(lineup.starters.len(), 11);
    assert!(lineup.ratings.gk >= 30.0);

    let out = simulate_match(&thin, &normal, &mut rng);
    assert_event_invariants(&out);
}

#[test]
fn player_season_stats_accumulate_and_manual_matches_stay_untouched() {
    let mut state = GameState::new_embedded_leagues_only(42);
    let manual_match = state.leagues[0]
        .fixtures
        .iter()
        .find(|m| m.step == 1)
        .unwrap()
        .clone();
    let home = state.club_any(manual_match.home).unwrap().clone();
    let scorer = home
        .players
        .iter()
        .find(|p| p.position.line() == PositionGroup::Sturm)
        .unwrap()
        .id;
    let assist = home
        .players
        .iter()
        .find(|p| p.position.line() == PositionGroup::Mittelfeld)
        .unwrap()
        .id;
    let events = vec![Event {
        minute: 33,
        club_id: home.id,
        kind: EventKind::Goal {
            scorer,
            assist: Some(assist),
            penalty: false,
            own_goal: false,
        },
    }];
    state.submit_match(manual_match.id, events.clone()).unwrap();
    state.finish_matchday().unwrap();

    // Manuell getickertes Spiel bleibt unverändert
    let after_manual = state.leagues[0]
        .fixtures
        .iter()
        .find(|m| m.id == manual_match.id)
        .unwrap();
    assert!(after_manual.manual);
    assert_eq!((after_manual.home_goals, after_manual.away_goals), (1, 0));
    assert_eq!(after_manual.events, events);
    assert!(after_manual.stats.is_none());

    // Alle übrigen Spiele von Spieltag 1 haben MatchStats
    let sim_matches: Vec<&Match> = state.leagues[0]
        .fixtures
        .iter()
        .filter(|m| m.step == 1 && !m.manual)
        .collect();
    assert!(!sim_matches.is_empty());
    let first_sim_id = sim_matches[0].id;
    for m in &sim_matches {
        assert_eq!(m.status, MatchStatus::Played);
        let st = m.stats.expect("Simuliertes Spiel braucht MatchStats");
        assert!(st.home_chances >= m.home_goals);
        assert!(st.away_chances >= m.away_goals);
        assert!((90..=125).contains(&(st.home_duels_won + st.away_duels_won)));
    }

    // Spielerstatistiken wurden akkumuliert
    let (_, scorer_p) = state.find_player(scorer).unwrap();
    assert_eq!(scorer_p.stats.goals, 1);
    assert_eq!(scorer_p.stats.appearances, 1);
    let (_, assist_p) = state.find_player(assist).unwrap();
    assert_eq!(assist_p.stats.assists, 1);

    let bl = state.league("bundesliga").unwrap();
    let total_apps: u32 = bl
        .clubs
        .iter()
        .flat_map(|c| c.players.iter())
        .map(|p| p.stats.appearances as u32)
        .sum();
    assert!(total_apps > 100);
    for c in &bl.clubs {
        for p in &c.players {
            assert!(p.stats.duels_won <= p.stats.duels_total);
        }
    }

    // match_report API liefert aufgelöste Spielernamen + stats
    let report = dispatch(
        &mut state,
        "match_report",
        json!({"match_id": first_sim_id}),
    )
    .unwrap();
    assert_eq!(report["id"].as_u64(), Some(first_sim_id as u64));
    assert!(report["stats"].is_object());
    assert!(report["competition_name"].as_str().is_some());
}

#[test]
fn step_results_returns_complete_events_and_stats_for_finished_step() {
    let mut state = GameState::new_embedded_with(
        7,
        Some(Selection {
            leagues: vec!["bundesliga".into()],
            competitions: vec![],
        }),
    )
    .unwrap();

    // 1 Spiel manuell per Live-Ticker erfassen
    let manual_match = state.leagues[0]
        .fixtures
        .iter()
        .find(|m| m.step == 1)
        .unwrap()
        .clone();
    let home = state.club_any(manual_match.home).unwrap().clone();
    let scorer = home
        .players
        .iter()
        .find(|p| p.position.line() == PositionGroup::Sturm)
        .unwrap()
        .clone();
    let assist = home
        .players
        .iter()
        .find(|p| p.id != scorer.id && p.position.line() == PositionGroup::Mittelfeld)
        .unwrap()
        .clone();
    state
        .submit_match(
            manual_match.id,
            vec![Event {
                minute: 24,
                club_id: home.id,
                kind: EventKind::Goal {
                    scorer: scorer.id,
                    assist: Some(assist.id),
                    penalty: false,
                    own_goal: false,
                },
            }],
        )
        .unwrap();

    let summary = dispatch(&mut state, "finish_matchday", json!({})).unwrap();
    assert_eq!(summary["finished_matchday"].as_u64(), Some(1));
    assert_eq!(summary["simulated"].as_u64(), Some(8));

    let res = dispatch(&mut state, "step_results", json!({ "step": 1 })).unwrap();
    assert_eq!(res["step"].as_u64(), Some(1));
    assert!(!res["step_label"].as_str().unwrap_or("").is_empty());

    let matches = res["matches"].as_array().expect("matches array");
    assert_eq!(matches.len(), 9, "Bundesliga Spieltag 1 hat 9 Partien");

    let mut manual_count = 0usize;
    let mut sim_count = 0usize;
    for m in matches {
        assert_eq!(m["competition_name"].as_str(), Some("Bundesliga"));
        assert_eq!(m["status"].as_str(), Some("played"));
        let home_id = m["home_id"].as_u64().unwrap();
        let home_goals = m["home_goals"].as_u64().unwrap();
        let away_goals = m["away_goals"].as_u64().unwrap();
        let events = m["events"].as_array().expect("events array");

        // Chronologische Sortierung + Tor-Konsistenz + aufgelöste Namen
        let mut prev_min = 0u64;
        let mut calc_h = 0u64;
        let mut calc_a = 0u64;
        for ev in events {
            let min = ev["minute"].as_u64().unwrap();
            assert!(min >= prev_min, "Events müssen chronologisch sortiert sein");
            prev_min = min;
            assert!(!ev["club_name"].as_str().unwrap_or("").is_empty());
            match ev["type"].as_str().unwrap() {
                "goal" => {
                    assert!(!ev["scorer_name"].as_str().unwrap_or("").is_empty());
                    if ev["assist"].is_number() {
                        assert!(!ev["assist_name"].as_str().unwrap_or("").is_empty());
                    }
                    let club_id = ev["club_id"].as_u64().unwrap();
                    let own_goal = ev["own_goal"].as_bool().unwrap_or(false);
                    let for_home = (club_id == home_id) != own_goal;
                    if for_home {
                        calc_h += 1;
                    } else {
                        calc_a += 1;
                    }
                }
                "yellow_card" | "red_card" | "injury" | "penalty_missed" => {
                    assert!(!ev["player_name"].as_str().unwrap_or("").is_empty());
                }
                _ => {}
            }
        }
        assert_eq!((calc_h, calc_a), (home_goals, away_goals));

        if m["manual"].as_bool().unwrap() {
            manual_count += 1;
            assert_eq!(m["id"].as_u64(), Some(manual_match.id as u64));
            assert!(m["stats"].is_null());
            assert_eq!(events.len(), 1);
            assert_eq!(
                events[0]["scorer_name"].as_str(),
                Some(scorer.name.as_str())
            );
            assert_eq!(
                events[0]["assist_name"].as_str(),
                Some(assist.name.as_str())
            );
        } else {
            sim_count += 1;
            assert!(m["stats"].is_object());
        }
    }
    assert_eq!(manual_count, 1);
    assert_eq!(sim_count, 8);

    // Default ohne step-Parameter liefert denselben zuletzt abgeschlossenen Schritt
    let default_res = dispatch(&mut state, "step_results", json!({})).unwrap();
    assert_eq!(default_res["step"].as_u64(), Some(1));
    assert_eq!(default_res["matches"].as_array().unwrap().len(), 9);
}
