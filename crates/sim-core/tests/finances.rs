use serde_json::json;
use sim_core::api;
use sim_core::finances::{
    apply_club_match_finance, compute_club_match_finance, league_tv_bonus, match_result_kinds,
    matchday_operating_cost, MatchFinanceKind, MatchResultKind,
};
use sim_core::model::*;
use sim_core::save;
use sim_core::state::GameState;
use sim_core::table;
use sim_core::transfer;
use std::collections::HashMap;

fn sample_club(id: ClubId, strength: u8, budget: u64, player_mv: u64) -> Club {
    let players = (1..=22)
        .map(|i| Player {
            id: id * 100 + i,
            name: format!("Spieler {i}"),
            first_name: "Spieler".into(),
            last_name: format!("{i}"),
            position: if i <= 2 { Position::TW } else { Position::DM },
            age: 25,
            birth_date: None,
            api_id: None,
            overall: strength,
            market_value: player_mv,
            contract_until: 2029,
            attributes: PlayerAttributes::from_overall(
                if i <= 2 { Position::TW } else { Position::DM },
                strength,
                i as u64,
            ),
            stats: PlayerStats::default(),
            suspension: None,
            injury: None,
            league_yellow_cards: 0,
            last_development: None,
        })
        .collect();
    Club {
        id,
        name: format!("Club {id}"),
        short: format!("C{id}"),
        league_id: "bundesliga".into(),
        strength,
        budget,
        players,
        season_finance: ClubSeasonFinance::default(),
    }
}

#[test]
fn matchday_formula_win_draw_loss_home_away_and_competition_hierarchy() {
    let club = sample_club(1, 80, 90_000_000, 15_000_000);

    let home_win = compute_club_match_finance(
        &club,
        MatchFinanceKind::TopLeagueTier1,
        true,
        false,
        MatchResultKind::Win,
    );
    let away_win = compute_club_match_finance(
        &club,
        MatchFinanceKind::TopLeagueTier1,
        false,
        false,
        MatchResultKind::Win,
    );
    let home_draw = compute_club_match_finance(
        &club,
        MatchFinanceKind::TopLeagueTier1,
        true,
        false,
        MatchResultKind::Draw,
    );
    let away_draw = compute_club_match_finance(
        &club,
        MatchFinanceKind::TopLeagueTier1,
        false,
        false,
        MatchResultKind::Draw,
    );
    let home_loss = compute_club_match_finance(
        &club,
        MatchFinanceKind::TopLeagueTier1,
        true,
        false,
        MatchResultKind::Loss,
    );
    let away_loss = compute_club_match_finance(
        &club,
        MatchFinanceKind::TopLeagueTier1,
        false,
        false,
        MatchResultKind::Loss,
    );

    // Siege sind deutlich positiv (auch auswärts!)
    assert!(home_win.net() > 0, "Heimsieg muss Netto-Plus bringen");
    assert!(away_win.net() > 0, "Auswärtssieg muss Netto-Plus bringen");
    assert!(
        home_win.net() > away_win.net(),
        "Heimsieg muss mehr bringen als Auswärtssieg"
    );

    // Unentschieden: daheim leicht positiv/neutral, auswärts leicht negativ
    assert!(home_draw.net() >= 0, "Heim-Remis sollte >= 0 sein");
    assert!(
        away_draw.net() < 0,
        "Auswärts-Remis sollte leicht negativ sein"
    );

    // Niederlagen: Netto-Minus (auswärts spürbarer als daheim)
    assert_eq!(home_loss.result_bonus, 0);
    assert_eq!(away_loss.result_bonus, 0);
    assert!(
        home_loss.net() < 0,
        "Heimniederlage muss Netto-Minus bringen"
    );
    assert!(
        away_loss.net() < home_loss.net(),
        "Auswärtsniederlage muss stärker im Minus sein als Heimniederlage"
    );

    // Wettbewerbs-Hierarchie: CL > EL > Nationaler Pokal > Top-5-Liga > 2. Liga
    let cl_win = compute_club_match_finance(
        &club,
        MatchFinanceKind::ChampionsLeague,
        true,
        false,
        MatchResultKind::Win,
    );
    let el_win = compute_club_match_finance(
        &club,
        MatchFinanceKind::EuropaLeague,
        true,
        false,
        MatchResultKind::Win,
    );
    let cup_win = compute_club_match_finance(
        &club,
        MatchFinanceKind::NationalCup,
        true,
        false,
        MatchResultKind::Win,
    );
    let tier2_win = compute_club_match_finance(
        &club,
        MatchFinanceKind::LeagueTier2,
        true,
        false,
        MatchResultKind::Win,
    );

    assert!(cl_win.total_income() > el_win.total_income());
    assert!(el_win.total_income() > cup_win.total_income());
    assert!(cup_win.total_income() > home_win.total_income());
    assert!(home_win.total_income() > tier2_win.total_income());

    // Star-Kader verursacht spürbar höhere laufende Kosten als schlanker Kader gleicher Stärke
    let lean_club = sample_club(2, 80, 90_000_000, 3_000_000);
    let star_club = sample_club(3, 80, 90_000_000, 35_000_000);
    assert!(
        matchday_operating_cost(&star_club) > matchday_operating_cost(&lean_club),
        "Star-Kader muss höhere Spieltagskosten haben als schlanker Kader"
    );
}

#[test]
fn knockout_penalty_winner_gets_win_bonus_and_zero_budget_never_underflows() {
    let mut m = Match {
        id: 1,
        league_id: "dfb-pokal".into(),
        matchday: 1,
        home: 10,
        away: 20,
        status: MatchStatus::Played,
        home_goals: 1,
        away_goals: 1,
        events: Vec::new(),
        manual: false,
        date: None,
        step: 1,
        winner: Some(20),
        stats: None,
        home_lineup: None,
        away_lineup: None,
        finance_settled: false,
    };
    assert_eq!(
        match_result_kinds(&m),
        (MatchResultKind::Loss, MatchResultKind::Win)
    );
    m.winner = Some(10);
    assert_eq!(
        match_result_kinds(&m),
        (MatchResultKind::Win, MatchResultKind::Loss)
    );

    // Budget == 0 darf bei Niederlage nicht underflowen
    let mut broke = sample_club(99, 65, 0, 1_000_000);
    let loss = compute_club_match_finance(
        &broke,
        MatchFinanceKind::LeagueTier2,
        false,
        false,
        MatchResultKind::Loss,
    );
    apply_club_match_finance(&mut broke, loss);
    assert_eq!(broke.budget, 0);
    assert_eq!(broke.season_finance.match_income, 0);
    assert_eq!(broke.season_finance.operating_expenses, loss.operating_cost);
    assert!(broke.season_finance.operating_balance() < 0);
}

#[test]
fn live_ticker_and_finish_matchday_do_not_double_book_and_api_exposes_finances() {
    let sel = Selection {
        leagues: vec!["bundesliga".into()],
        competitions: Vec::new(),
    };
    let mut state = GameState::new_embedded_with(7, Some(sel)).unwrap();

    // Erstes Spiel am 1. Spieltag manuell per Live-Ticker eintragen (1:0 Heimsieg)
    let (match_id, home_id, away_id, scorer_id) = {
        let l = state.league("bundesliga").unwrap();
        let m = l.fixtures.iter().find(|f| f.step == 1).unwrap();
        let home = state.club_any(m.home).unwrap();
        (m.id, m.home, m.away, home.players[0].id)
    };
    let home_budget_start = state.club_any(home_id).unwrap().budget;
    let away_budget_start = state.club_any(away_id).unwrap().budget;

    state
        .submit_match(
            match_id,
            vec![Event {
                minute: 23,
                club_id: home_id,
                kind: EventKind::Goal {
                    scorer: scorer_id,
                    assist: None,
                    penalty: false,
                    own_goal: false,
                },
            }],
        )
        .unwrap();

    let home_after_submit = state.club_any(home_id).unwrap().clone();
    let away_after_submit = state.club_any(away_id).unwrap().clone();
    assert!(home_after_submit.budget > home_budget_start);
    assert!(away_after_submit.budget < away_budget_start);
    assert!(home_after_submit.season_finance.operating_balance() > 0);
    assert!(away_after_submit.season_finance.operating_balance() < 0);

    // Spieltag abschließen -> das bereits eingetragene Spiel darf NICHT doppelt verbucht werden!
    state.finish_matchday().unwrap();
    let home_after_finish = state.club_any(home_id).unwrap().clone();
    let away_after_finish = state.club_any(away_id).unwrap().clone();
    assert_eq!(home_after_finish.budget, home_after_submit.budget);
    assert_eq!(
        home_after_finish.season_finance,
        home_after_submit.season_finance
    );
    assert_eq!(away_after_finish.budget, away_after_submit.budget);
    assert_eq!(
        away_after_finish.season_finance,
        away_after_submit.season_finance
    );

    // Transfer aktualisiert `transfer_net` für Käufer und Verkäufer
    let (buyer_id, seller_id, player_id) = {
        let l = state.league("bundesliga").unwrap();
        let buyer = &l.clubs[0];
        let seller = &l.clubs[1];
        let p = seller
            .players
            .iter()
            .find(|p| p.market_value * 2 < buyer.budget)
            .unwrap();
        (buyer.id, seller.id, p.id)
    };
    let rec = transfer::transfer(&mut state, player_id, buyer_id, None).unwrap();
    assert_eq!(
        state
            .club_any(buyer_id)
            .unwrap()
            .season_finance
            .transfer_net,
        -(rec.fee as i64)
    );
    assert_eq!(
        state
            .club_any(seller_id)
            .unwrap()
            .season_finance
            .transfer_net,
        rec.fee as i64
    );

    // API `squad` liefert `season_finance` sauber ans Frontend
    let sq = api::dispatch(&mut state, "squad", json!({ "club_id": home_id })).unwrap();
    let sf = &sq["club"]["season_finance"];
    assert_eq!(
        sf["match_income"].as_u64(),
        Some(home_after_finish.season_finance.match_income)
    );
    assert_eq!(
        sf["operating_expenses"].as_u64(),
        Some(home_after_finish.season_finance.operating_expenses)
    );
    assert_eq!(
        sf["operating_balance"].as_i64(),
        Some(home_after_finish.season_finance.operating_balance())
    );
}

#[test]
fn legacy_save_without_season_finance_deserializes_with_defaults() {
    let sel = Selection {
        leagues: vec!["bundesliga".into()],
        competitions: Vec::new(),
    };
    let state = GameState::new_embedded_with(11, Some(sel)).unwrap();
    let raw = save::to_save_json(&state, Some("v0.4.0 Legacy".into()), None).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&raw).unwrap();

    // Entferne `season_finance` & `finance_settled` explizit (simuliert v0.4.0-Spielstand)
    if let Some(leagues) = v["state"]["leagues"].as_array_mut() {
        for l in leagues {
            if let Some(clubs) = l["clubs"].as_array_mut() {
                for c in clubs {
                    if let Some(obj) = c.as_object_mut() {
                        obj.remove("season_finance");
                    }
                }
            }
            if let Some(fixtures) = l["fixtures"].as_array_mut() {
                for m in fixtures {
                    if let Some(obj) = m.as_object_mut() {
                        obj.remove("finance_settled");
                    }
                }
            }
        }
    }

    let legacy_json = serde_json::to_string(&v).unwrap();
    let loaded = save::from_save_json(&legacy_json).expect("v0.4.0 Save muss laden");
    for club in &loaded.state.leagues[0].clubs {
        assert_eq!(club.season_finance, ClubSeasonFinance::default());
    }
    for m in &loaded.state.leagues[0].fixtures {
        assert!(!m.finance_settled);
    }
}

#[test]
fn tv_bonus_scales_monotonically_with_table_rank() {
    let first = league_tv_bonus(78, "bundesliga", 1, 1, 18);
    let mid = league_tv_bonus(78, "bundesliga", 1, 9, 18);
    let last = league_tv_bonus(78, "bundesliga", 1, 18, 18);
    assert!(first > mid);
    assert!(mid > last);
    assert!(first >= last * 2);
}

#[test]
fn five_season_balancing_across_all_20_leagues() {
    let mut state = GameState::new_embedded(42);
    assert_eq!(state.leagues.len(), 20);

    let mut initial_budgets: HashMap<ClubId, u64> = HashMap::new();
    let mut club_names: HashMap<ClubId, String> = HashMap::new();
    for l in &state.leagues {
        for c in &l.clubs {
            initial_budgets.insert(c.id, c.budget);
            club_names.insert(c.id, format!("{} ({})", c.name, l.id));
        }
    }

    let mut s1_snapshots: HashMap<ClubId, (u64, i64, u64)> = HashMap::new();
    let mut s1_bu_ranks: Vec<(usize, ClubId)> = Vec::new();
    let mut s5_snapshots: HashMap<ClubId, (u64, i64, u64)> = HashMap::new();

    for season_idx in 1..=5 {
        while !state.season_over() {
            state.finish_matchday().unwrap();
        }

        // Vor Saisonwechsel: operative Saison-Salden und Bundesliga-Tabelle erfassen
        let mut op_by_club: HashMap<ClubId, i64> = HashMap::new();
        for l in &state.leagues {
            for c in &l.clubs {
                op_by_club.insert(c.id, c.season_finance.operating_balance());
            }
        }
        if season_idx == 1 {
            let bl = state.league("bundesliga").unwrap();
            let tbl = table::compute_table(bl);
            s1_bu_ranks = tbl
                .iter()
                .enumerate()
                .map(|(i, r)| (i + 1, r.club_id))
                .collect();
        }

        // Saisonwechsel -> schüttet TV-/Meister-/Pokalprämien aus und resettet laufende Zähler
        let res = state.advance_to_next_season().unwrap();
        assert_eq!(res.new_season_year, 2026 + season_idx as u16);

        for l in &state.leagues {
            for c in &l.clubs {
                assert_eq!(c.season_finance.match_income, 0);
                assert_eq!(c.season_finance.operating_expenses, 0);
                assert_eq!(c.season_finance.transfer_net, 0);
                assert!(c.season_finance.season_bonus > 0);
                let op = op_by_club.get(&c.id).copied().unwrap_or(0);
                if season_idx == 1 {
                    s1_snapshots.insert(c.id, (c.budget, op, c.season_finance.season_bonus));
                } else if season_idx == 5 {
                    s5_snapshots.insert(c.id, (c.budget, op, c.season_finance.season_bonus));
                }
            }
        }
    }

    // Auswertung über alle Ligen-Klubs nach 5 Saisons
    let mut all_ratios: Vec<(ClubId, f64)> = Vec::new();
    let mut zero_budget_clubs = 0usize;
    let mut grown_clubs = 0usize;
    let mut shrunk_clubs = 0usize;

    for (&cid, &start) in &initial_budgets {
        if let Some(&(end_b, _, _)) = s5_snapshots.get(&cid) {
            let ratio = end_b as f64 / start.max(1) as f64;
            all_ratios.push((cid, ratio));
            if end_b == 0 {
                zero_budget_clubs += 1;
            }
            if end_b > start {
                grown_clubs += 1;
            } else if end_b < start {
                shrunk_clubs += 1;
            }
        }
    }
    all_ratios.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());

    let total_clubs = all_ratios.len();
    let max_ratio = all_ratios.first().map(|x| x.1).unwrap_or(0.0);

    // Ausgabe für den Balancing-Nachweis im Abschlussbericht (sichtbar mit `--nocapture`)
    println!("=== 5-SAISONS-BALANCING (20 Ligen, {total_clubs} Klubs) ===");
    println!("Gewachsen: {grown_clubs}, Geschrumpft: {shrunk_clubs}, Bei 0 EUR: {zero_budget_clubs}, Max-Faktor: {max_ratio:.2}x");
    println!("-- Top 3 Gewinner nach 5 Saisons (alle 20 Ligen) --");
    for &(cid, ratio) in all_ratios.iter().take(3) {
        let start = initial_budgets[&cid];
        let (b1, op1, tv1) = s1_snapshots[&cid];
        let (b5, op5, tv5) = s5_snapshots[&cid];
        println!(
            "  {:36} | Start: {:6.1}M | S1: {:6.1}M (Op {:+5.1}M, TV {:4.1}M) | S5: {:6.1}M (Op {:+5.1}M, TV {:4.1}M, {:4.2}x)",
            club_names[&cid], start as f64 / 1e6, b1 as f64 / 1e6, op1 as f64 / 1e6, tv1 as f64 / 1e6,
            b5 as f64 / 1e6, op5 as f64 / 1e6, tv5 as f64 / 1e6, ratio
        );
    }
    println!("-- Bottom 3 Verlierer nach 5 Saisons (alle 20 Ligen) --");
    for &(cid, ratio) in all_ratios.iter().rev().take(3) {
        let start = initial_budgets[&cid];
        let (b1, op1, tv1) = s1_snapshots[&cid];
        let (b5, op5, tv5) = s5_snapshots[&cid];
        println!(
            "  {:36} | Start: {:6.1}M | S1: {:6.1}M (Op {:+5.1}M, TV {:4.1}M) | S5: {:6.1}M (Op {:+5.1}M, TV {:4.1}M, {:4.2}x)",
            club_names[&cid], start as f64 / 1e6, b1 as f64 / 1e6, op1 as f64 / 1e6, tv1 as f64 / 1e6,
            b5 as f64 / 1e6, op5 as f64 / 1e6, tv5 as f64 / 1e6, ratio
        );
    }
    println!("-- Bundesliga-Stichprobe (nach S1-Tabelle: Top 3 / Mitte 3 / Keller 3) --");
    let sample_indices = [0usize, 1, 2, 7, 8, 9, 15, 16, 17];
    for &idx in &sample_indices {
        if let Some(&(rank, cid)) = s1_bu_ranks.get(idx) {
            let start = initial_budgets[&cid];
            let (b1, op1, tv1) = s1_snapshots[&cid];
            let (b5, op5, tv5) = s5_snapshots[&cid];
            println!(
                "S1-Rang {:2} | {:32} | Start: {:6.1}M | S1: {:6.1}M (Op {:+5.1}M, TV {:4.1}M) | S5: {:6.1}M (Op {:+5.1}M, TV {:4.1}M, {:4.2}x)",
                rank,
                club_names[&cid],
                start as f64 / 1e6,
                b1 as f64 / 1e6,
                op1 as f64 / 1e6,
                tv1 as f64 / 1e6,
                b5 as f64 / 1e6,
                op5 as f64 / 1e6,
                tv5 as f64 / 1e6,
                b5 as f64 / start as f64
            );
        }
    }

    // Balancing-Invarianten:
    // 1. Es gibt spürbare Gewinner UND spürbare Verlierer über 5 Saisons.
    assert!(
        grown_clubs >= total_clubs / 4,
        "Zu wenige Klubs konnten Budget aufbauen ({grown_clubs}/{total_clubs})"
    );
    assert!(
        shrunk_clubs >= total_clubs / 10,
        "Zu wenige Krisenklubs haben Budget verloren ({shrunk_clubs}/{total_clubs})"
    );
    // 2. Keine absurde Explosion (99 % der Klubs < 4.0x, Max < 8.0x nach 5 Saisons inkl. Talententwicklung)
    //    und kein komplettes Austrocknen auf 0 EUR (< 5 % der Klubs).
    let p99_idx = total_clubs / 100;
    let p99_ratio = all_ratios.get(p99_idx).map(|x| x.1).unwrap_or(0.0);
    assert!(
        p99_ratio < 4.0 && max_ratio < 8.0,
        "Budget-Explosion entdeckt: p99={p99_ratio:.2}x, max={max_ratio:.2}x"
    );
    assert!(
        zero_budget_clubs * 20 <= total_clubs,
        "Zu viele Klubs komplett auf 0 EUR ausgetrocknet: {zero_budget_clubs}/{total_clubs}"
    );
    // 3. Top-3 der Bundesliga bauen nach Saison 1 im Schnitt mehr auf als die Bottom-3.
    let top3_avg_op: f64 = s1_bu_ranks[0..3]
        .iter()
        .map(|&(_, cid)| s1_snapshots[&cid].1 as f64)
        .sum::<f64>()
        / 3.0;
    let bot3_avg_op: f64 = s1_bu_ranks[15..18]
        .iter()
        .map(|&(_, cid)| s1_snapshots[&cid].1 as f64)
        .sum::<f64>()
        / 3.0;
    assert!(
        top3_avg_op > 0.0 && bot3_avg_op < 0.0,
        "Top-3 müssen im Schnitt operativ im Plus ({top3_avg_op:.0}), Bottom-3 im Minus ({bot3_avg_op:.0}) sein"
    );
}
