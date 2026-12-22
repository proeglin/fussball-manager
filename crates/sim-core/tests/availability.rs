use sim_core::model::*;
use sim_core::rng::Rng;
use sim_core::save::{from_save_json, to_save_json, SAVE_SCHEMA_VERSION};
use sim_core::sim::{select_starting_xi, simulate_match};
use sim_core::GameState;

fn first_bl_match(state: &GameState, step: u16) -> Match {
    state
        .league("bundesliga")
        .unwrap()
        .fixtures
        .iter()
        .find(|m| m.step == step)
        .unwrap()
        .clone()
}

fn club_match_at_step(state: &GameState, club_id: ClubId, step: u16) -> Match {
    state
        .league("bundesliga")
        .unwrap()
        .fixtures
        .iter()
        .find(|m| m.step == step && (m.home == club_id || m.away == club_id))
        .unwrap()
        .clone()
}

#[test]
fn straight_red_card_suspends_2_to_3_matches_and_decays_to_available() {
    let mut state = GameState::new_embedded_leagues_only(101);
    let m1 = first_bl_match(&state, 1);
    let home = state.club_any(m1.home).unwrap().clone();
    let star = home.players.iter().max_by_key(|p| p.overall).unwrap().id;

    state
        .submit_match(
            m1.id,
            vec![Event {
                minute: 62,
                club_id: home.id,
                kind: EventKind::RedCard { player: star },
            }],
        )
        .unwrap();

    // Vor Spieltagsabschluss noch nicht wirksam (Schutz vor Doppelzählung)
    assert!(state.find_player(star).unwrap().1.suspension.is_none());

    state.finish_matchday().unwrap();

    let (_, p_after_1) = state.find_player(star).unwrap();
    let susp = p_after_1
        .suspension
        .as_ref()
        .expect("Nach glatter Roter Karte muss eine Sperre aktiv sein");
    assert_eq!(susp.reason, SuspensionReason::RedCard);
    assert!(
        (2..=3).contains(&susp.matches_remaining),
        "Glatte Rote Karte muss 2–3 Spiele Sperre geben, war {}",
        susp.matches_remaining
    );
    let initial_matches = susp.matches_remaining;

    // Während der Sperre fehlt der Spieler konsequent in der Startelf
    let mut rng = Rng::new(7);
    let club_now = state.club_any(home.id).unwrap();
    let xi = select_starting_xi(club_now, &mut rng);
    assert!(
        !xi.starters.contains(&star),
        "Gesperrter Spieler darf nicht in der Startelf stehen"
    );

    // Nach genau `initial_matches` weiteren Spieltagen ist der Spieler wieder verfügbar
    for remaining in (1..initial_matches).rev() {
        state.finish_matchday().unwrap();
        let (_, p) = state.find_player(star).unwrap();
        assert_eq!(
            p.suspension.as_ref().map(|s| s.matches_remaining),
            Some(remaining)
        );
    }
    state.finish_matchday().unwrap();
    let (_, p_free) = state.find_player(star).unwrap();
    assert!(p_free.suspension.is_none());
    assert!(p_free.is_available());
}

#[test]
fn second_yellow_card_suspends_for_1_match() {
    let mut state = GameState::new_embedded_leagues_only(202);
    let m1 = first_bl_match(&state, 1);
    let home = state.club_any(m1.home).unwrap().clone();
    let pid = home.players[5].id;

    state
        .submit_match(
            m1.id,
            vec![
                Event {
                    minute: 25,
                    club_id: home.id,
                    kind: EventKind::YellowCard { player: pid },
                },
                Event {
                    minute: 71,
                    club_id: home.id,
                    kind: EventKind::YellowCard { player: pid },
                },
                Event {
                    minute: 71,
                    club_id: home.id,
                    kind: EventKind::RedCard { player: pid },
                },
            ],
        )
        .unwrap();
    state.finish_matchday().unwrap();

    let (_, p) = state.find_player(pid).unwrap();
    assert_eq!(
        p.suspension,
        Some(SuspensionStatus {
            reason: SuspensionReason::SecondYellow,
            matches_remaining: 1,
        })
    );
    // Gelb-Rot zählt nicht zur Liga-Gelb-Akkumulation
    assert_eq!(p.league_yellow_cards, 0);

    // Nach 1 weiteren Spieltag wieder frei
    state.finish_matchday().unwrap();
    assert!(state.find_player(pid).unwrap().1.suspension.is_none());
}

#[test]
fn fifth_league_yellow_card_triggers_1_match_suspension() {
    let mut state = GameState::new_embedded_leagues_only(303);
    let club_id = state.league("bundesliga").unwrap().clubs[0].id;
    let pid = state.club_any(club_id).unwrap().players[4].id;

    // 4 Liga-Gelbe über 4 Spieltage -> noch keine Sperre
    for step in 1..=4 {
        let m = club_match_at_step(&state, club_id, step);
        state
            .submit_match(
                m.id,
                vec![Event {
                    minute: 40,
                    club_id,
                    kind: EventKind::YellowCard { player: pid },
                }],
            )
            .unwrap();
        state.finish_matchday().unwrap();
        let (_, p) = state.find_player(pid).unwrap();
        assert_eq!(p.league_yellow_cards, step);
        assert!(p.suspension.is_none());
    }

    // 5. Liga-Gelbe am 5. Spieltag -> 1 Spiel Sperre (YellowAccumulation)
    let m5 = club_match_at_step(&state, club_id, 5);
    state
        .submit_match(
            m5.id,
            vec![Event {
                minute: 55,
                club_id,
                kind: EventKind::YellowCard { player: pid },
            }],
        )
        .unwrap();
    state.finish_matchday().unwrap();

    let (_, p5) = state.find_player(pid).unwrap();
    assert_eq!(p5.league_yellow_cards, 5);
    assert_eq!(
        p5.suspension,
        Some(SuspensionStatus {
            reason: SuspensionReason::YellowAccumulation,
            matches_remaining: 1,
        })
    );

    // Nach Spieltag 6 wieder frei
    state.finish_matchday().unwrap();
    assert!(state.find_player(pid).unwrap().1.suspension.is_none());
}

#[test]
fn live_ticker_injury_with_fixed_duration_blocks_exact_matches_and_heals() {
    let mut state = GameState::new_embedded_leagues_only(404);
    let m1 = first_bl_match(&state, 1);
    let home = state.club_any(m1.home).unwrap().clone();
    let pid = home.players[8].id;

    state
        .submit_match(
            m1.id,
            vec![Event {
                minute: 38,
                club_id: home.id,
                kind: EventKind::Injury {
                    player: pid,
                    injury_kind: None,
                    matches_out: Some(4),
                },
            }],
        )
        .unwrap();

    // Event hat bereits eine plausible Bezeichnung und Dauer aufgelöst
    let saved_m1 = state
        .league("bundesliga")
        .unwrap()
        .fixtures
        .iter()
        .find(|m| m.id == m1.id)
        .unwrap();
    match &saved_m1.events[0].kind {
        EventKind::Injury {
            injury_kind,
            matches_out,
            ..
        } => {
            assert!(injury_kind.as_deref().map_or(false, |s| !s.is_empty()));
            assert_eq!(*matches_out, Some(4));
        }
        other => panic!("Unerwartetes Event: {other:?}"),
    }

    state.finish_matchday().unwrap();
    let (_, p) = state.find_player(pid).unwrap();
    let inj = p.injury.as_ref().expect("Verletzung muss aktiv sein");
    assert_eq!(inj.matches_remaining, 4);
    assert!(!inj.kind.is_empty());

    // Fehlt exakt 4 Spiele, heilt danach sauber ab
    for expected in [3u8, 2, 1] {
        let mut rng = Rng::new(expected as u64);
        let xi = select_starting_xi(state.club_any(home.id).unwrap(), &mut rng);
        assert!(!xi.starters.contains(&pid));
        state.finish_matchday().unwrap();
        assert_eq!(
            state
                .find_player(pid)
                .unwrap()
                .1
                .injury
                .as_ref()
                .map(|i| i.matches_remaining),
            Some(expected)
        );
    }
    state.finish_matchday().unwrap();
    assert!(state.find_player(pid).unwrap().1.injury.is_none());
    assert!(state.find_player(pid).unwrap().1.is_available());
}

#[test]
fn simulated_injuries_have_realistic_frequency_and_no_subsequent_events() {
    let state = GameState::new_embedded_leagues_only(505);
    let home = &state.leagues[0].clubs[0];
    let away = &state.leagues[0].clubs[1];
    let mut rng = Rng::new(9090);

    let n = 400usize;
    let mut total_injuries = 0usize;
    for _ in 0..n {
        let out = simulate_match(home, away, &mut rng);
        for e in &out.events {
            if let EventKind::Injury {
                player,
                injury_kind,
                matches_out,
            } = &e.kind
            {
                total_injuries += 1;
                assert!(injury_kind.as_deref().map_or(false, |s| !s.is_empty()));
                assert!((1..=6).contains(&matches_out.unwrap()));
                // Kein weiteres Ereignis für denselben Spieler ab Verletzungsminute
                for other in &out.events {
                    if std::ptr::eq(e, other) {
                        continue;
                    }
                    let involves = match &other.kind {
                        EventKind::Goal { scorer, assist, .. } => {
                            scorer == player || assist.as_ref() == Some(player)
                        }
                        EventKind::YellowCard { player: p }
                        | EventKind::RedCard { player: p }
                        | EventKind::PenaltyMissed { player: p } => p == player,
                        _ => false,
                    };
                    if involves {
                        assert!(
                            other.minute < e.minute,
                            "Ereignis in Minute {} für verletzten Spieler {} (verletzt ab {})",
                            other.minute,
                            player,
                            e.minute
                        );
                    }
                }
            }
        }
    }

    let rate_per_team_match = total_injuries as f64 / (2 * n) as f64;
    assert!(
        (0.08..=0.22).contains(&rate_per_team_match),
        "Verletzungsrate {rate_per_team_match:.3}/Team/Spiel außerhalb des realistischen Bereichs"
    );
}

#[test]
fn absence_of_star_player_lowers_team_rating_and_thin_squad_fallback_is_safe() {
    let mut club = Club {
        id: 1,
        name: "Test FC".into(),
        short: "TFC".into(),
        league_id: "test".into(),
        strength: 80,
        budget: 10_000_000,
        players: Vec::new(),
        season_finance: ClubSeasonFinance::default(),
    };
    let mut pid = 1u32;
    // 1 Weltklasse-TW (95) + 1 schwacher Ersatz-TW (60)
    for (pos, overalls) in [
        (Position::TW, vec![95u8, 60]),
        (Position::IV, vec![80, 79, 78, 77, 65]),
        (Position::DM, vec![82, 80, 79, 78, 64]),
        (Position::ST, vec![94, 80, 62]),
    ] {
        for ov in overalls {
            club.players.push(Player {
                id: pid,
                name: format!("P{pid}"),
                first_name: String::new(),
                last_name: format!("P{pid}"),
                position: pos,
                age: 25,
                birth_date: None,
                api_id: None,
                overall: ov,
                market_value: 1_000_000,
                contract_until: 2029,
                attributes: PlayerAttributes::from_overall(pos, ov, pid as u64),
                stats: PlayerStats::default(),
                suspension: None,
                injury: None,
                league_yellow_cards: 0,
                last_development: None,
            });
            pid += 1;
        }
    }

    let mut r1 = Rng::new(42);
    let full = select_starting_xi(&club, &mut r1);

    // Weltklasse-TW (id 1) sperren & Star-Stürmer (overall 94) verletzen
    club.players[0].suspension = Some(SuspensionStatus {
        reason: SuspensionReason::RedCard,
        matches_remaining: 2,
    });
    let star_fw_id = club
        .players
        .iter()
        .find(|p| p.position == Position::ST && p.overall == 94)
        .unwrap()
        .id;
    club.players
        .iter_mut()
        .find(|p| p.id == star_fw_id)
        .unwrap()
        .injury = Some(InjuryStatus {
        kind: "Knieverletzung".into(),
        matches_remaining: 5,
    });

    let mut r2 = Rng::new(42);
    let depleted = select_starting_xi(&club, &mut r2);
    assert!(!depleted.starters.contains(&1));
    assert!(!depleted.starters.contains(&star_fw_id));
    assert!(
        depleted.ratings.gk < full.ratings.gk - 20.0,
        "TW-Rating muss spürbar sinken: {} vs {}",
        depleted.ratings.gk,
        full.ratings.gk
    );
    assert!(
        depleted.ratings.att < full.ratings.att - 5.0,
        "ATT-Rating muss spürbar sinken: {} vs {}",
        depleted.ratings.att,
        full.ratings.att
    );

    // Extremfall: nur 6 verfügbare Spieler (< 11) -> kein Panic, keine Endlosschleife
    for p in club.players.iter_mut().skip(6) {
        p.injury = Some(InjuryStatus {
            kind: "Muskelverletzung".into(),
            matches_remaining: 2,
        });
    }
    let mut r3 = Rng::new(77);
    let thin = select_starting_xi(&club, &mut r3);
    assert!(thin.starters.len() <= 6);
    assert!(thin.starters.iter().all(|id| {
        club.players
            .iter()
            .find(|p| p.id == *id)
            .unwrap()
            .is_available()
    }));
}

#[test]
fn live_ticker_removed_event_leaves_no_ghost_absence_and_submitted_counts_once() {
    let mut state = GameState::new_embedded_leagues_only(606);
    let m1 = first_bl_match(&state, 1);
    let home = state.club_any(m1.home).unwrap().clone();
    let p_removed = home.players[2].id;
    let p_kept = home.players[3].id;

    // Live-Ticker-Liste: Ereignis hinzufügen, dann vor dem Speichern wieder entfernen
    let mut draft_events = vec![
        Event {
            minute: 20,
            club_id: home.id,
            kind: EventKind::RedCard { player: p_removed },
        },
        Event {
            minute: 45,
            club_id: home.id,
            kind: EventKind::Injury {
                player: p_kept,
                injury_kind: Some("Bänderdehnung".into()),
                matches_out: Some(3),
            },
        },
    ];
    draft_events.remove(0);

    state.submit_match(m1.id, draft_events).unwrap();
    state.finish_matchday().unwrap();

    // Entferntes Ereignis hinterlässt keinen Geister-Ausfall
    let (_, pr) = state.find_player(p_removed).unwrap();
    assert!(pr.suspension.is_none());
    assert!(pr.injury.is_none());

    // Behaltenes Ereignis ist genau einmal mit exakt 3 Spielen verbucht (kein doppelter Abzug/Zählung)
    let (_, pk) = state.find_player(p_kept).unwrap();
    assert_eq!(
        pk.injury,
        Some(InjuryStatus {
            kind: "Bänderdehnung".into(),
            matches_remaining: 3,
        })
    );
}

#[test]
fn save_roundtrip_preserves_suspensions_and_injuries_and_loads_legacy_v1() {
    let mut state = GameState::new_embedded_leagues_only(707);
    let m1 = first_bl_match(&state, 1);
    let home = state.club_any(m1.home).unwrap().clone();
    let red_p = home.players[1].id;
    let inj_p = home.players[2].id;

    state
        .submit_match(
            m1.id,
            vec![
                Event {
                    minute: 50,
                    club_id: home.id,
                    kind: EventKind::RedCard { player: red_p },
                },
                Event {
                    minute: 60,
                    club_id: home.id,
                    kind: EventKind::Injury {
                        player: inj_p,
                        injury_kind: Some("Muskelverletzung".into()),
                        matches_out: Some(4),
                    },
                },
            ],
        )
        .unwrap();
    state.finish_matchday().unwrap();

    let saved = to_save_json(&state, Some("Ausfälle-Test".into()), None).unwrap();
    let loaded = from_save_json(&saved).unwrap();
    assert_eq!(loaded.schema_version, SAVE_SCHEMA_VERSION);
    assert_eq!(
        loaded.state.find_player(red_p).unwrap().1.suspension,
        state.find_player(red_p).unwrap().1.suspension
    );
    assert_eq!(
        loaded.state.find_player(inj_p).unwrap().1.injury,
        Some(InjuryStatus {
            kind: "Muskelverletzung".into(),
            matches_remaining: 4,
        })
    );

    // Rückwärtskompatibilität: alle neuen Felder aus v1-Save entfernen + altes Injury-Event ohne optionale Felder
    let mut raw: serde_json::Value = serde_json::from_str(&saved).unwrap();
    if let Some(leagues) = raw["state"]["leagues"].as_array_mut() {
        for l in leagues {
            if let Some(clubs) = l["clubs"].as_array_mut() {
                for c in clubs {
                    if let Some(players) = c["players"].as_array_mut() {
                        for p in players {
                            if let Some(obj) = p.as_object_mut() {
                                obj.remove("suspension");
                                obj.remove("injury");
                                obj.remove("league_yellow_cards");
                            }
                        }
                    }
                }
            }
            if let Some(fixtures) = l["fixtures"].as_array_mut() {
                for m in fixtures {
                    if let Some(events) = m["events"].as_array_mut() {
                        for ev in events {
                            if let Some(obj) = ev.as_object_mut() {
                                if obj.get("type").and_then(|v| v.as_str()) == Some("injury") {
                                    obj.remove("injury_kind");
                                    obj.remove("matches_out");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let legacy = serde_json::to_string(&raw).unwrap();
    let restored = from_save_json(&legacy).unwrap();
    let (_, legacy_p) = restored.state.find_player(red_p).unwrap();
    assert!(legacy_p.suspension.is_none());
    assert!(legacy_p.injury.is_none());
    assert_eq!(legacy_p.league_yellow_cards, 0);
}
