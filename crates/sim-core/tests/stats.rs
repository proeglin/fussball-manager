use serde_json::json;
use sim_core::{api, stats, Event, EventKind, GameState, MatchStatus};

#[test]
fn stats_center_empty_state_has_no_nan_and_no_panic() {
    let mut state = GameState::new_embedded(42);

    for filter in [None, Some("all"), Some("bundesliga"), Some("dfb-pokal")] {
        let view = stats::stats_center(&state, filter).expect("empty stats_center must succeed");
        assert_eq!(view.summary.matches_played, 0);
        assert_eq!(view.summary.total_goals, 0);
        assert_eq!(view.summary.avg_goals_per_match, 0.0);
        assert_eq!(view.summary.avg_chances_per_match, 0.0);
        assert!(view.summary.avg_goals_per_match.is_finite());
        assert!(view.summary.avg_chances_per_match.is_finite());
        assert_eq!(view.summary.total_yellow_cards, 0);
        assert_eq!(view.summary.total_red_cards, 0);
        assert!(view.summary.highest_scoring_match.is_none());
        assert!(view.scorers.is_empty());
        assert!(view.goals.is_empty());
        assert!(view.assists.is_empty());
        assert!(view.duels.is_empty());
        assert!(view.cards.is_empty());
        assert!(view.teams.is_empty());
        assert_eq!(view.duel_min_threshold, 0);
    }

    assert!(stats::stats_center(&state, Some("unbekannt")).is_err());

    let api_val = api::dispatch(&mut state, "stats_center", json!({})).expect("api dispatch ok");
    assert_eq!(api_val["competition_id"], "all");
    assert_eq!(api_val["summary"]["matches_played"], 0);
}

#[test]
fn stats_center_aggregates_all_league_and_cup_with_valid_formulas() {
    let mut state = GameState::new_embedded(7);
    for _ in 0..8 {
        state.finish_matchday().expect("finish matchday");
    }

    let all = stats::stats_center(&state, Some("all")).expect("all stats");
    let bl = stats::stats_center(&state, Some("bundesliga")).expect("bundesliga stats");
    let cup = stats::stats_center(&state, Some("dfb-pokal")).expect("dfb-pokal stats");

    assert!(!all.is_filtered);
    assert!(bl.is_filtered);
    assert!(cup.is_filtered);

    assert!(all.summary.matches_played > bl.summary.matches_played);
    assert!(bl.summary.matches_played > 0);
    assert!(cup.summary.matches_played > 0);

    // Exakte Prüfung gegen die tatsächlich gespielten Bundesliga-Spiele
    let bl_league = state.league("bundesliga").expect("bundesliga exists");
    let bl_played: Vec<_> = bl_league
        .fixtures
        .iter()
        .filter(|m| m.status == MatchStatus::Played)
        .collect();
    let expected_bl_goals: u32 = bl_played
        .iter()
        .map(|m| m.home_goals as u32 + m.away_goals as u32)
        .sum();
    assert_eq!(bl.summary.matches_played, bl_played.len() as u32);
    assert_eq!(bl.summary.total_goals, expected_bl_goals);

    // Highlight-Spiel prüfen
    let best = bl
        .summary
        .highest_scoring_match
        .as_ref()
        .expect("highest scoring match present");
    let max_goals = bl_played
        .iter()
        .map(|m| m.home_goals as u16 + m.away_goals as u16)
        .max()
        .unwrap();
    assert_eq!(best.total_goals, max_goals);
    assert_eq!(
        best.total_goals,
        best.home_goals as u16 + best.away_goals as u16
    );
    assert_eq!(best.competition_id, "bundesliga");

    // Formeln & Sortierungen für alle Spieler- und Team-Listen prüfen
    for view in [&all, &bl, &cup] {
        assert!(view.summary.avg_goals_per_match.is_finite());
        assert!(view.summary.avg_chances_per_match.is_finite());
        assert!(view.summary.avg_chances_per_match > 0.0);

        for list in [
            &view.scorers,
            &view.goals,
            &view.assists,
            &view.duels,
            &view.cards,
        ] {
            for p in list {
                assert_eq!(p.scorer_points, p.goals + p.assists);
                assert_eq!(p.card_points, p.yellow_cards + 3 * p.red_cards);
                assert!(p.duel_win_pct.is_finite());
                assert!((0.0..=100.0).contains(&p.duel_win_pct));
                assert!(p.duels_won <= p.duels_total);
            }
        }

        // Scorer-Sortierung
        for w in view.scorers.windows(2) {
            assert!(
                (w[0].scorer_points, w[0].goals, w[0].assists)
                    >= (w[1].scorer_points, w[1].goals, w[1].assists)
            );
        }
        // Mindestens ein Spieler in den Ranglisten besitzt eine TheSportsDB-api_id (für Player-Cartoons)
        assert!(
            view.scorers.iter().any(|p| p.api_id.is_some()),
            "stats_center sollte api_id für echte Spieler mitliefern"
        );
        // Zweikampf-Mindestschwelle & Sortierung
        assert!(view.duel_min_threshold >= 5);
        for p in &view.duels {
            assert!(p.duels_total >= view.duel_min_threshold);
        }
        for w in view.duels.windows(2) {
            assert!(w[0].duel_win_pct >= w[1].duel_win_pct);
        }
        // Karten-Sortierung
        for w in view.cards.windows(2) {
            assert!(
                (w[0].card_points, w[0].red_cards, w[0].yellow_cards)
                    >= (w[1].card_points, w[1].red_cards, w[1].yellow_cards)
            );
        }

        // Team-Formeln
        assert!(!view.teams.is_empty());
        for t in &view.teams {
            assert!(t.matches_played > 0);
            assert!(t.avg_chances_for.is_finite() && t.avg_chances_for >= 0.0);
            assert!(t.conversion_pct.is_finite());
            assert!(
                (0.0..=100.0).contains(&t.conversion_pct),
                "conversion_pct out of range: {}",
                t.conversion_pct
            );
            assert!(t.duel_win_pct.is_finite());
            assert!((0.0..=100.0).contains(&t.duel_win_pct));
            assert_eq!(t.fairplay_points, t.yellow_cards + 3 * t.red_cards);
        }
    }

    // API-Dispatch mit Filter prüfen
    let api_bl = api::dispatch(
        &mut state,
        "stats_center",
        json!({ "competition_id": "bundesliga" }),
    )
    .expect("api bundesliga stats");
    assert_eq!(api_bl["competition_id"], "bundesliga");
    assert_eq!(
        api_bl["summary"]["matches_played"],
        bl.summary.matches_played
    );
}

#[test]
fn stats_center_duel_threshold_filters_out_one_of_one_outliers() {
    let mut state = GameState::new_embedded_leagues_only(11);
    for _ in 0..3 {
        state.finish_matchday().expect("finish matchday");
    }

    // Finde einen ungenutzten Spieler und gib ihm 1/1 Zweikämpfe (100 %).
    let outlier_id = {
        let club = &mut state.leagues[0].clubs[0];
        let p = club
            .players
            .iter_mut()
            .find(|p| p.stats.duels_total == 0)
            .expect("at least one unused bench player");
        p.stats.appearances = 1;
        p.stats.duels_won = 1;
        p.stats.duels_total = 1;
        p.id
    };

    let view = stats::stats_center(&state, Some("bundesliga")).expect("stats");
    assert!(view.duel_min_threshold >= 5);
    assert!(
        !view.duels.iter().any(|r| r.player_id == outlier_id),
        "1/1 = 100% outlier must be excluded by duel_min_threshold"
    );
}

#[test]
fn stats_center_manual_match_without_match_stats_has_zero_conversion_not_nan() {
    let mut state = GameState::new_embedded_leagues_only(3);
    let m = state.leagues[0]
        .fixtures
        .iter()
        .find(|m| m.step == state.current_matchday)
        .expect("first match")
        .clone();
    let home = state.club_any(m.home).unwrap();
    let scorer = home.players[home.players.len() - 1].id;
    let assister = home.players[home.players.len() - 2].id;

    state
        .submit_match(
            m.id,
            vec![
                Event {
                    minute: 23,
                    club_id: m.home,
                    kind: EventKind::Goal {
                        scorer,
                        assist: Some(assister),
                        penalty: false,
                        own_goal: false,
                    },
                },
                Event {
                    minute: 70,
                    club_id: m.home,
                    kind: EventKind::Goal {
                        scorer,
                        assist: None,
                        penalty: true,
                        own_goal: false,
                    },
                },
                Event {
                    minute: 80,
                    club_id: m.home,
                    kind: EventKind::YellowCard { player: assister },
                },
            ],
        )
        .expect("submit manual match");

    let view = stats::stats_center(&state, Some("bundesliga")).expect("stats");
    assert_eq!(view.summary.matches_played, 1);
    assert_eq!(view.summary.total_goals, 2);
    assert_eq!(view.summary.avg_chances_per_match, 0.0);
    assert_eq!(view.summary.total_yellow_cards, 1);

    let top = &view.goals[0];
    assert_eq!(top.player_id, scorer);
    assert_eq!(top.goals, 2);
    assert_eq!(top.penalties, 1);
    assert_eq!(top.scorer_points, 2);

    let home_team = view
        .teams
        .iter()
        .find(|t| t.club_id == m.home)
        .expect("home team in stats");
    assert_eq!(home_team.conversion_pct, 0.0);
    assert!(home_team.conversion_pct.is_finite());
    assert_eq!(home_team.fairplay_points, 1);
}
