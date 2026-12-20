use serde_json::json;
use sim_core::api;
use sim_core::save;
use sim_core::table;
use sim_core::transfer;
use sim_core::{GameState, Position, Selection};
use std::collections::{HashMap, HashSet};

fn simulate_full_season(state: &mut GameState) {
    while !state.season_over() {
        state.finish_matchday().expect("finish_matchday");
    }
}

#[test]
fn full_season_rollover_promotes_relegates_preserves_transfers_and_builds_valid_schedule() {
    let sel = Selection {
        leagues: vec!["bundesliga".into(), "bundesliga2".into()],
        competitions: vec!["dfb-pokal".into(), "champions-league".into()],
    };
    let mut state = GameState::new_embedded_with(42, Some(sel)).expect("new_embedded_with");
    assert_eq!(state.season_label(), "2026/27");
    assert!(state.season_summary().is_err());

    // Transfer in Saison 1 durchführen: jungen Spieler aus 2. BL zu einem Bundesliga-Topklub holen.
    let buyer_id = state.league("bundesliga").unwrap().clubs[0].id;
    let seller_club = &state.league("bundesliga2").unwrap().clubs[0];
    let transfer_player = seller_club
        .players
        .iter()
        .find(|p| p.age <= 25)
        .expect("junger Spieler für Transfer")
        .clone();
    let transfer_pid = transfer_player.id;
    let transfer_age_s1 = transfer_player.age;
    // Budget des Käufers sicher ausreichend setzen.
    state.find_club_mut(buyer_id).unwrap().budget += transfer_player.market_value + 5_000_000;
    transfer::transfer(&mut state, transfer_pid, buyer_id, None).expect("Transfer in Saison 1");

    // Komplette Saison 1 durchsimulieren.
    simulate_full_season(&mut state);
    assert!(state.season_over());

    // Saison-Zusammenfassung prüfen.
    let summary = state.season_summary().expect("season_summary");
    assert_eq!(summary.season_label, "2026/27");
    assert_eq!(summary.leagues.len(), 2);
    assert_eq!(summary.cups.len(), 2);
    assert_eq!(summary.promotion_relegation.len(), 1);

    let bl = state.league("bundesliga").unwrap();
    let bl2 = state.league("bundesliga2").unwrap();
    let bl_table = table::compute_table(bl);
    let bl2_table = table::compute_table(bl2);

    let bl_sum = summary
        .leagues
        .iter()
        .find(|l| l.league_id == "bundesliga")
        .unwrap();
    assert_eq!(bl_sum.champion.club_id, bl_table[0].club_id);
    assert_eq!(bl_sum.champion_points, bl_table[0].points);
    let top_sc = table::top_scorers(&state, bl, 1);
    assert_eq!(
        bl_sum.top_scorer.as_ref().map(|s| s.player_id),
        top_sc.first().map(|s| s.player_id)
    );

    let dfb_comp = state.competition("dfb-pokal").unwrap();
    let dfb_sum = summary
        .cups
        .iter()
        .find(|c| c.competition_id == "dfb-pokal")
        .unwrap();
    assert_eq!(Some(dfb_sum.winner.club_id), dfb_comp.champion());

    let de_pr = &summary.promotion_relegation[0];
    assert_eq!(de_pr.country, "Deutschland");
    // 2 direkte Auf-/Absteiger, plus optional Platz 16 vs. Platz 3 bei Relegationssieg des Zweitligisten (3).
    assert!(
        de_pr.relegated.len() == 2 || de_pr.relegated.len() == 3,
        "Erwartet 2 oder 3 Absteiger (inkl. Relegation), erhalten: {}",
        de_pr.relegated.len()
    );
    assert_eq!(de_pr.relegated.len(), de_pr.promoted.len());
    assert!(
        de_pr.playoff_note.is_some(),
        "Bundesliga-Relegationsentscheidung muss dokumentiert sein"
    );
    let direct_relegated: HashSet<_> = bl_table[bl_table.len() - 2..]
        .iter()
        .map(|r| r.club_id)
        .collect();
    let direct_promoted: HashSet<_> = bl2_table[..2].iter().map(|r| r.club_id).collect();
    let actual_relegated: HashSet<_> = de_pr.relegated.iter().map(|c| c.club_id).collect();
    let actual_promoted: HashSet<_> = de_pr.promoted.iter().map(|c| c.club_id).collect();
    assert!(direct_relegated.is_subset(&actual_relegated));
    assert!(direct_promoted.is_subset(&actual_promoted));
    let expected_relegated = actual_relegated;
    let expected_promoted = actual_promoted;

    // Top 4 Bundesliga für CL-Qualifikations-Check merken.
    let bl_top4: Vec<_> = bl_table.iter().take(4).map(|r| r.club_id).collect();

    // Saisonwechsel ausführen.
    let res = state
        .advance_to_next_season()
        .expect("advance_to_next_season");
    assert_eq!(res.previous_season, "2026/27");
    assert_eq!(res.new_season, "2027/28");
    assert_eq!(state.season_label(), "2027/28");
    assert_eq!(state.current_matchday, 1);
    assert!(!state.season_over());
    assert_eq!(state.season_history.len(), 1);
    assert_eq!(state.season_history[0].season_label, "2026/27");

    // Liga-Größen und Auf-/Abstieg prüfen.
    let bl_new = state.league("bundesliga").unwrap();
    let bl2_new = state.league("bundesliga2").unwrap();
    assert_eq!(bl_new.season, "2027/28");
    assert_eq!(bl2_new.season, "2027/28");
    assert_eq!(bl_new.clubs.len(), 18);
    assert_eq!(bl2_new.clubs.len(), 18);

    let bl_new_ids: HashSet<_> = bl_new.clubs.iter().map(|c| c.id).collect();
    let bl2_new_ids: HashSet<_> = bl2_new.clubs.iter().map(|c| c.id).collect();
    for cid in &expected_promoted {
        assert!(
            bl_new_ids.contains(cid),
            "Aufsteiger {cid} muss in Bundesliga sein"
        );
        assert_eq!(state.club_any(*cid).unwrap().league_id, "bundesliga");
    }
    for cid in &expected_relegated {
        assert!(
            bl2_new_ids.contains(cid),
            "Absteiger {cid} muss in 2. Bundesliga sein"
        );
        assert_eq!(state.club_any(*cid).unwrap().league_id, "bundesliga2");
    }

    // Transfer aus Saison 1 muss in Saison 2 beim Käufer-Verein erhalten sein und +1 Jahr gealtert sein.
    let (club_after, player_after) = state
        .find_player(transfer_pid)
        .expect("Transferierter Spieler muss noch existieren");
    assert_eq!(club_after.id, buyer_id);
    assert_eq!(player_after.age, transfer_age_s1 + 1);
    assert!(player_after.stats.is_empty());
    assert_eq!(player_after.league_yellow_cards, 0);
    assert!(player_after.suspension.is_none());
    assert!(player_after.injury.is_none());

    // Kader-Integrität (min 2 TW, min 18 Spieler, Stats/Sperren/Verletzungen zurückgesetzt, Stärke 35..=99).
    for club in state
        .leagues
        .iter()
        .flat_map(|l| l.clubs.iter())
        .chain(state.external_clubs.iter())
    {
        let gks = club
            .players
            .iter()
            .filter(|p| p.position == Position::TW)
            .count();
        assert!(gks >= 2, "Verein {} hat nur {gks} Torhüter", club.name);
        assert!(
            club.players.len() >= 18,
            "Verein {} hat nur {} Spieler",
            club.name,
            club.players.len()
        );
        for p in &club.players {
            assert!(
                (35..=99).contains(&p.overall),
                "Overall außerhalb 35..=99: {}",
                p.overall
            );
            assert!(
                p.stats.is_empty(),
                "Stats nicht zurückgesetzt bei {}",
                p.name
            );
            assert_eq!(p.league_yellow_cards, 0);
            assert!(p.suspension.is_none());
            assert!(p.injury.is_none());
        }
    }

    // Spielplan-Integrität (Berger / Kreismethode): 2*(N-1) Spieltage, jeder gegen jeden 1x Heim & 1x Auswärts,
    // kein Team doppelt pro Spieltag, Daten in 2026/2027.
    for league in &state.leagues {
        let n = league.clubs.len();
        assert_eq!(league.matchday_count as usize, 2 * (n - 1));
        assert_eq!(league.fixtures.len(), n * (n - 1));
        let mut pairs: HashSet<(u32, u32)> = HashSet::new();
        let mut by_day: HashMap<u16, HashSet<u32>> = HashMap::new();
        for m in &league.fixtures {
            assert_ne!(m.home, m.away);
            assert!(
                pairs.insert((m.home, m.away)),
                "Doppelte Paarung ({}, {})",
                m.home,
                m.away
            );
            let day_set = by_day.entry(m.matchday).or_default();
            assert!(
                day_set.insert(m.home),
                "Team {} doppelt an Spieltag {}",
                m.home,
                m.matchday
            );
            assert!(
                day_set.insert(m.away),
                "Team {} doppelt an Spieltag {}",
                m.away,
                m.matchday
            );
            let d = m.date.as_deref().expect("Datum gesetzt");
            assert!(
                d.starts_with("2027-") || d.starts_with("2028-"),
                "Unerwartetes Datum {d}"
            );
        }
        assert_eq!(pairs.len(), n * (n - 1));
    }

    // CL-Qualifikation: Top 4 der Vorsaison aus der Bundesliga müssen dabei sein.
    let cl_new = state.competition("champions-league").unwrap();
    assert_eq!(cl_new.season, "2027/28");
    for cid in &bl_top4 {
        assert!(
            cl_new.participants.contains(cid),
            "Bundesliga-Top-4-Klub {cid} muss für CL qualifiziert sein"
        );
    }

    // Zweite volle Saison komplett durchsimulieren und erneut wechseln.
    simulate_full_season(&mut state);
    assert!(state.season_over());
    let res2 = state.advance_to_next_season().expect("2. Saisonwechsel");
    assert_eq!(res2.previous_season, "2027/28");
    assert_eq!(res2.new_season, "2028/29");
    assert_eq!(state.season_history.len(), 2);
    assert_eq!(state.season_history[0].season_label, "2026/27");
    assert_eq!(state.season_history[1].season_label, "2027/28");
}

#[test]
fn single_league_season_advances_cleanly_without_promotion_relegation() {
    let sel = Selection {
        leagues: vec!["bundesliga".into()],
        competitions: Vec::new(),
    };
    let mut state = GameState::new_embedded_with(7, Some(sel)).expect("new_embedded_with");
    let initial_clubs: HashSet<_> = state
        .league("bundesliga")
        .unwrap()
        .clubs
        .iter()
        .map(|c| c.id)
        .collect();

    simulate_full_season(&mut state);
    let summary = state.season_summary().expect("summary");
    assert!(summary.promotion_relegation.is_empty());
    assert!(summary.leagues[0].relegated.is_empty());
    assert!(summary.leagues[0].promoted.is_empty());

    let res = state.advance_to_next_season().expect("advance");
    assert_eq!(res.new_season, "2027/28");
    assert_eq!(res.report.clubs_promoted_relegated, 0);

    let new_clubs: HashSet<_> = state
        .league("bundesliga")
        .unwrap()
        .clubs
        .iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(initial_clubs, new_clubs);
}

#[test]
fn england_swaps_three_clubs_on_rollover() {
    let sel = Selection {
        leagues: vec!["premier-league".into(), "championship".into()],
        competitions: Vec::new(),
    };
    let mut state = GameState::new_embedded_with(13, Some(sel)).expect("new_embedded_with");
    simulate_full_season(&mut state);
    let summary = state.season_summary().expect("summary");
    assert_eq!(summary.promotion_relegation.len(), 1);
    assert_eq!(summary.promotion_relegation[0].promoted.len(), 3);
    assert_eq!(summary.promotion_relegation[0].relegated.len(), 3);

    let res = state.advance_to_next_season().expect("advance");
    assert_eq!(res.report.clubs_promoted_relegated, 6);
    assert_eq!(state.league("premier-league").unwrap().clubs.len(), 20);
    assert_eq!(state.league("championship").unwrap().clubs.len(), 24);
}

#[test]
fn save_roundtrip_with_season_history_and_legacy_v1_compat() {
    let sel = Selection {
        leagues: vec!["bundesliga".into(), "bundesliga2".into()],
        competitions: vec!["dfb-pokal".into()],
    };
    let mut state = GameState::new_embedded_with(99, Some(sel)).expect("new_embedded_with");
    simulate_full_season(&mut state);

    // API-Dispatch testen: season_summary, advance_season, season_history.
    let api_summary =
        api::dispatch(&mut state, "season_summary", json!({})).expect("api season_summary");
    assert_eq!(api_summary["season_label"], "2026/27");

    let api_adv =
        api::dispatch(&mut state, "advance_season", json!({})).expect("api advance_season");
    assert_eq!(api_adv["new_season"], "2027/28");
    assert_eq!(api_adv["overview"]["season_label"], "2027/28");
    assert_eq!(api_adv["overview"]["season_history_count"], 1);

    let api_hist =
        api::dispatch(&mut state, "season_history", json!({})).expect("api season_history");
    assert_eq!(api_hist.as_array().unwrap().len(), 1);

    // Save/Load-Roundtrip inkl. season_history.
    let saved_json =
        save::to_save_json(&state, Some("Rollover Test".into()), None).expect("to_save_json");
    let loaded = save::from_save_json(&saved_json).expect("from_save_json");
    assert_eq!(loaded.meta.season_label, "2027/28");
    assert_eq!(loaded.state.season_year, 2027);
    assert_eq!(loaded.state.season_history.len(), 1);
    assert_eq!(loaded.state.season_history[0].season_label, "2026/27");

    // Rückwärtskompatibilität: v1-Save ohne `season_year` und `season_history` sowie v1-Save mit `season_year = 2025`.
    let mut raw: serde_json::Value = serde_json::from_str(&saved_json).unwrap();
    let st_obj = raw.get_mut("state").unwrap().as_object_mut().unwrap();
    st_obj.remove("season_year");
    st_obj.remove("season_history");
    let legacy_json = serde_json::to_string(&raw).unwrap();
    let legacy_loaded = save::from_save_json(&legacy_json).expect("legacy v1 load");
    assert_eq!(legacy_loaded.state.season_year, 2025);
    assert!(legacy_loaded.state.season_history.is_empty());

    let mut raw_2025: serde_json::Value = serde_json::from_str(&saved_json).unwrap();
    raw_2025["state"]["season_year"] = json!(2025);
    let legacy_2025 = save::from_save_json(&serde_json::to_string(&raw_2025).unwrap())
        .expect("v1 save with season_year=2025");
    assert_eq!(legacy_2025.state.season_year, 2025);
    assert_eq!(legacy_2025.state.season_label(), "2025/26");
}

#[test]
fn full_season_rollover_with_all_20_leagues_and_europa_league() {
    let mut state = GameState::new_embedded(17);
    assert_eq!(state.leagues.len(), 20);
    assert_eq!(state.competitions.len(), 6);

    simulate_full_season(&mut state);
    assert!(state.season_over());

    let res = state
        .advance_to_next_season()
        .expect("advance_to_next_season mit allen 20 Ligen + 6 Pokalen");
    assert_eq!(res.new_season, "2027/28");
    assert_eq!(state.leagues.len(), 20);
    assert_eq!(state.competitions.len(), 6);

    // Alle 20 Ligen (inkl. der 12 Einzel-Ligen ohne 2. Liga) haben einen vollständigen Berger-Spielplan.
    for league in &state.leagues {
        assert_eq!(league.season, "2027/28");
        let n = league.clubs.len();
        assert_eq!(league.matchday_count as usize, 2 * (n - 1));
        assert_eq!(league.fixtures.len(), n * (n - 1));
    }

    // CL und Europa League haben jeweils 36 Teilnehmer, 144 Ligaphase-Spiele und sind disjunkt.
    let cl = state.competition("champions-league").unwrap();
    let el = state.competition("europa-league").unwrap();
    assert_eq!(cl.participants.len(), 36);
    assert_eq!(el.participants.len(), 36);
    assert_eq!(cl.fixtures.len(), 144);
    assert_eq!(el.fixtures.len(), 144);

    let cl_set: HashSet<_> = cl.participants.iter().copied().collect();
    let el_set: HashSet<_> = el.participants.iter().copied().collect();
    assert!(
        cl_set.is_disjoint(&el_set),
        "CL und Europa League dürfen bei 20 aktiven Ligen keine Überschneidung haben"
    );

    // Auch die 2. Saison (2027/28) lässt sich komplett bis zum Ende durchsimulieren.
    simulate_full_season(&mut state);
    assert!(state.season_over());
    assert!(state
        .competition("europa-league")
        .unwrap()
        .champion()
        .is_some());
}
