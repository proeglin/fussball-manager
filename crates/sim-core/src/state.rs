//! Spielzustand: Ligen, aktueller Spieltag, Ticker-Eingabe, automatische Simulation.
use crate::competition;
use crate::data;
use crate::development::{self, DevelopmentReport};
use crate::finances;
use crate::model::*;
use crate::rng::Rng;
use crate::season::{self, AdvanceSeasonResult, SeasonSummary};
use crate::sim;
use crate::transfer::TransferRecord;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameState {
    pub seed: u64,
    pub leagues: Vec<League>,
    /// Pokal-/Europapokal-Wettbewerbe der gewählten Auswahl.
    #[serde(default)]
    pub competitions: Vec<Competition>,
    /// Teilnehmer der Wettbewerbe ohne Platz in einer gewählten Liga (nicht auf dem Transfermarkt).
    #[serde(default)]
    pub external_clubs: Vec<Club>,
    /// Gewählte Wettbewerbe (Ligen + Pokale).
    #[serde(default)]
    pub selection: Selection,
    /// Chronologischer Saisonkalender; current_matchday zählt dessen Schritte.
    #[serde(default)]
    pub calendar: Vec<Step>,
    /// Aktueller Kalenderschritt (1-basiert); > max_matchday = Saison beendet.
    pub current_matchday: u16,
    /// Startjahr der aktuellen Saison (z. B. 2026 für "2026/27").
    #[serde(default = "crate::season::legacy_default_season_year")]
    pub season_year: u16,
    /// Chronik abgeschlossener Saisons.
    #[serde(default)]
    pub season_history: Vec<SeasonSummary>,
    /// Automatisch erzeugte Postseason-Serien (Relegation & Aufstiegs-Playoffs) nach den regulären Spieltagen.
    #[serde(default)]
    pub postseason: Vec<PostseasonTie>,
    /// Markiert, ob dieser Spielstand mit einer im Editor angepassten Custom-Datenbank gestartet wurde.
    #[serde(default)]
    pub uses_custom_db: bool,
    /// Markiert, ob das Winter-Werteupdate (Winterpause / Jahreswechsel) in der aktuellen Saison bereits ausgelöst wurde.
    #[serde(default)]
    pub winter_update_done: bool,
    /// Fortlaufende Nummer für erzeugte Entwicklungsberichte (Frontend-Benachrichtigung).
    #[serde(default)]
    pub development_report_seq: u32,
    /// Zuletzt erzeugter Entwicklungsbericht (Winterpause oder Saisonabschluss).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_development_report: Option<DevelopmentReport>,
    pub transfers: Vec<TransferRecord>,
    rng: Rng,
}

#[derive(Clone, Copy)]
enum Loc {
    League(usize, usize),
    Comp(usize, usize),
    Postseason(usize, usize),
}

#[derive(Clone, Debug, Serialize)]
pub struct FinishSummary {
    pub finished_matchday: u16,
    pub simulated: usize,
    pub current_matchday: u16,
    pub season_over: bool,
    pub winter_development_triggered: bool,
}

impl GameState {
    /// Neues Spiel aus beliebigen Liga-JSONs (+ optionalen Spielplan-JSONs).
    pub fn new<S: AsRef<str>, P: AsRef<str>>(
        seed: u64,
        sources: &[S],
        schedules: &[P],
    ) -> Result<Self, String> {
        Self::new_with_squads(seed, sources, schedules, &[] as &[&str])
    }

    /// Wie `new`, zusätzlich mit echten Kader-JSONs (Vereine ohne Kader bekommen generierte Spieler).
    pub fn new_with_squads<S: AsRef<str>, P: AsRef<str>, Q: AsRef<str>>(
        seed: u64,
        sources: &[S],
        schedules: &[P],
        squads: &[Q],
    ) -> Result<Self, String> {
        Self::new_full(seed, sources, schedules, squads, &[] as &[&str], None)
    }

    /// Vollständiger Konstruktor: Ligen, Spielpläne, Kader, Wettbewerbe und Auswahl.
    /// Ohne Auswahl (None) sind alle übergebenen Ligen und Wettbewerbe aktiv.
    pub fn new_full<S: AsRef<str>, P: AsRef<str>, Q: AsRef<str>, C: AsRef<str>>(
        seed: u64,
        sources: &[S],
        schedules: &[P],
        squads: &[Q],
        comps: &[C],
        selection: Option<Selection>,
    ) -> Result<Self, String> {
        Self::new_full_with_overrides(seed, sources, schedules, squads, comps, selection, None)
    }

    /// Vollständiger Konstruktor mit optionaler Custom-Database-Overlay-Schicht.
    pub fn new_full_with_overrides<S: AsRef<str>, P: AsRef<str>, Q: AsRef<str>, C: AsRef<str>>(
        seed: u64,
        sources: &[S],
        schedules: &[P],
        squads: &[Q],
        comps: &[C],
        selection: Option<Selection>,
        overrides: Option<&crate::editor::CustomDatabase>,
    ) -> Result<Self, String> {
        let mut rng = Rng::new(seed);
        let mut leagues =
            data::build_leagues_with_overrides(sources, schedules, squads, overrides, &mut rng)?;
        let mut ids = data::Ids::default();
        for l in &leagues {
            ids.matches = ids
                .matches
                .max(l.fixtures.iter().map(|m| m.id).max().unwrap_or(0));
            for c in &l.clubs {
                ids.club = ids.club.max(c.id);
                ids.player = ids
                    .player
                    .max(c.players.iter().map(|p| p.id).max().unwrap_or(0));
            }
        }
        let (mut competitions, generated) = {
            let all: Vec<&Club> = leagues.iter().flat_map(|l| l.clubs.iter()).collect();
            let squad_files = data::parse_squads(squads)?;
            competition::build_competitions(
                comps,
                &all,
                &squad_files,
                overrides,
                &mut ids,
                &mut rng,
            )?
        };
        let selection = match selection {
            Some(s) => {
                for id in &s.leagues {
                    if !leagues.iter().any(|l| &l.id == id) {
                        return Err(format!("Unbekannte Liga '{id}'"));
                    }
                }
                for id in &s.competitions {
                    if !competitions.iter().any(|c| &c.id == id) {
                        return Err(format!("Unbekannter Wettbewerb '{id}'"));
                    }
                }
                s
            }
            None => Selection {
                leagues: leagues.iter().map(|l| l.id.clone()).collect(),
                competitions: competitions.iter().map(|c| c.id.clone()).collect(),
            },
        };
        competitions.retain(|c| selection.competitions.contains(&c.id));
        let (kept, dropped): (Vec<League>, Vec<League>) = leagues
            .drain(..)
            .partition(|l| selection.leagues.contains(&l.id));
        leagues = kept;
        let needed: std::collections::HashSet<ClubId> = competitions
            .iter()
            .flat_map(|c| c.participants.iter().copied())
            .collect();
        let external_clubs: Vec<Club> = dropped
            .into_iter()
            .flat_map(|l| l.clubs)
            .chain(generated)
            .filter(|c| needed.contains(&c.id))
            .collect();
        let calendar = competition::build_calendar(&mut leagues, &mut competitions);
        let season_year = leagues
            .first()
            .and_then(|l| season::parse_season_year(&l.season))
            .or_else(|| {
                competitions
                    .first()
                    .and_then(|c| season::parse_season_year(&c.season))
            })
            .unwrap_or(season::DEFAULT_SEASON_YEAR);
        let uses_custom_db = overrides.is_some_and(|db| !db.is_empty());
        let mut s = Self {
            seed,
            leagues,
            competitions,
            external_clubs,
            selection,
            calendar,
            current_matchday: 1,
            season_year,
            season_history: Vec::new(),
            postseason: Vec::new(),
            uses_custom_db,
            winter_update_done: false,
            development_report_seq: 0,
            last_development_report: None,
            transfers: Vec::new(),
            rng,
        };
        s.advance_competitions();
        Ok(s)
    }

    /// Neues Spiel mit den eingebetteten Ligen und Wettbewerben; ohne Auswahl ist alles aktiv.
    pub fn new_embedded_with(seed: u64, selection: Option<Selection>) -> Result<Self, String> {
        Self::new_full(
            seed,
            &data::embedded_sources(),
            &data::embedded_schedules(),
            &data::embedded_squads(),
            &data::embedded_competitions(),
            selection,
        )
    }

    /// Neues Spiel mit den eingebetteten Daten sowie der dauerhaften Custom-Database-Overlay-Schicht.
    pub fn new_with_overrides(
        seed: u64,
        selection: Option<Selection>,
        overrides: &crate::editor::CustomDatabase,
    ) -> Result<Self, String> {
        Self::new_full_with_overrides(
            seed,
            &data::embedded_sources(),
            &data::embedded_schedules(),
            &data::embedded_squads(),
            &data::embedded_competitions(),
            selection,
            Some(overrides),
        )
    }

    /// Neues Spiel mit den eingebetteten Ligen.
    pub fn new_embedded(seed: u64) -> Self {
        Self::new_embedded_with(seed, None).expect("eingebettete Daten sind gültig")
    }

    /// Nur die Ligen, ohne Pokale (Spieltag n = Kalenderschritt n).
    pub fn new_embedded_leagues_only(seed: u64) -> Self {
        let sel = Selection {
            leagues: data::embedded_league_ids(),
            competitions: Vec::new(),
        };
        Self::new_embedded_with(seed, Some(sel)).expect("eingebettete Daten sind gültig")
    }

    pub(crate) fn rng_mut(&mut self) -> &mut Rng {
        &mut self.rng
    }

    pub(crate) fn advance_competitions(&mut self) {
        let names: HashMap<ClubId, String> = self
            .leagues
            .iter()
            .flat_map(|l| l.clubs.iter())
            .chain(self.external_clubs.iter())
            .map(|c| (c.id, c.name.clone()))
            .collect();
        let mut next = self.max_match_id();
        for c in &mut self.competitions {
            competition::advance(c, &names, &mut next, &mut self.rng);
        }
    }

    pub(crate) fn max_match_id(&self) -> MatchId {
        self.leagues
            .iter()
            .flat_map(|l| l.fixtures.iter())
            .chain(self.competitions.iter().flat_map(|c| c.fixtures.iter()))
            .chain(self.postseason.iter().flat_map(|t| t.fixtures.iter()))
            .map(|m| m.id)
            .max()
            .unwrap_or(0)
    }

    pub fn postseason_tie(&self, id: &str) -> Option<&PostseasonTie> {
        self.postseason.iter().find(|t| t.id == id)
    }

    /// Erzeugt nach Abschluss aller regulären Kalenderschritte automatisch Relegation & Aufstiegs-Playoffs
    /// für alle aktiven 1./2.-Liga-Paare (Deutschland, England, Spanien, Italien).
    fn maybe_generate_postseason(&mut self) {
        if !self.postseason.is_empty() || self.current_matchday <= self.calendar.len() as u16 {
            return;
        }

        let specs = season::collect_postseason_specs(&self.leagues);
        if specs.is_empty() {
            return;
        }

        let last_day = self
            .calendar
            .iter()
            .rev()
            .find_map(|s| s.date.as_deref().and_then(competition::day_number))
            .unwrap_or_else(|| competition::days_from_civil(self.season_year as i64 + 1, 5, 22));
        let r1_date = Some(competition::civil_from_days(last_day + 4));
        let r2_date = Some(competition::civil_from_days(last_day + 8));

        let round1_step = self.calendar.len() as u16 + 1;
        let round2_step = round1_step + 1;

        let has_rel = specs
            .iter()
            .any(|s| s.kind == PostseasonKind::RelegationTwoLegged);
        let has_po = specs
            .iter()
            .any(|s| s.kind == PostseasonKind::PromotionPlayoffs);

        let r1_label = match (has_rel, has_po) {
            (true, true) => "Relegation & Playoffs – Runde 1: Hinspiel / Halbfinale",
            (true, false) => "Relegation – Hinspiel",
            (false, true) => "Aufstiegs-Playoffs – Halbfinale",
            (false, false) => return,
        };
        let r2_label = match (has_rel, has_po) {
            (true, true) => "Relegation & Playoffs – Runde 2: Rückspiel / Finale",
            (true, false) => "Relegation – Rückspiel",
            (false, true) => "Aufstiegs-Playoffs – Finale",
            (false, false) => return,
        };

        let r1_rounds: Vec<(String, u16)> = specs.iter().map(|s| (s.id.clone(), 1)).collect();
        let r2_rounds: Vec<(String, u16)> = specs.iter().map(|s| (s.id.clone(), 2)).collect();

        self.calendar.push(Step {
            label: r1_label.into(),
            date: r1_date.clone(),
            league_day: None,
            rounds: r1_rounds,
        });
        self.calendar.push(Step {
            label: r2_label.into(),
            date: r2_date.clone(),
            league_day: None,
            rounds: r2_rounds,
        });

        let mut next_id = self.max_match_id();
        for spec in specs {
            let mut fixtures = Vec::new();
            match spec.kind {
                PostseasonKind::RelegationTwoLegged => {
                    next_id += 1;
                    let mut leg1 = data::new_match(
                        next_id,
                        &spec.id,
                        1,
                        spec.participants[0],
                        spec.participants[1],
                        r1_date.clone(),
                    );
                    leg1.step = round1_step;
                    fixtures.push(leg1);
                }
                PostseasonKind::PromotionPlayoffs => {
                    // Halbfinale 1: 3. vs. 6.
                    next_id += 1;
                    let mut sf1 = data::new_match(
                        next_id,
                        &spec.id,
                        1,
                        spec.participants[0],
                        spec.participants[3],
                        r1_date.clone(),
                    );
                    sf1.step = round1_step;
                    fixtures.push(sf1);

                    // Halbfinale 2: 4. vs. 5.
                    next_id += 1;
                    let mut sf2 = data::new_match(
                        next_id,
                        &spec.id,
                        1,
                        spec.participants[1],
                        spec.participants[2],
                        r1_date.clone(),
                    );
                    sf2.step = round1_step;
                    fixtures.push(sf2);
                }
            }
            self.postseason.push(PostseasonTie {
                id: spec.id,
                name: spec.name,
                country: spec.country,
                upper_league_id: spec.upper_league_id,
                lower_league_id: spec.lower_league_id,
                kind: spec.kind,
                participants: spec.participants,
                fixtures,
                round1_step,
                round2_step,
                round2_generated: false,
            });
        }
    }

    /// Erzeugt Runde 2 der Postseason (Rückspiel der Relegation bzw. Playoff-Finale), sobald Runde 1 abgeschlossen ist.
    fn advance_postseason(&mut self) {
        if self.postseason.is_empty() {
            return;
        }
        let mut next_id = self.max_match_id();
        let calendar = &self.calendar;
        for tie in &mut self.postseason {
            if tie.round2_generated {
                continue;
            }
            let r1_matches: Vec<&Match> = tie.fixtures.iter().filter(|m| m.matchday == 1).collect();
            if r1_matches.is_empty() || r1_matches.iter().any(|m| m.status != MatchStatus::Played) {
                continue;
            }
            let r2_date = calendar
                .get((tie.round2_step as usize).saturating_sub(1))
                .and_then(|s| s.date.clone());
            match tie.kind {
                PostseasonKind::RelegationTwoLegged => {
                    // Rückspiel beim Zweitligisten (participants[1] Heim vs. participants[0] Gast).
                    next_id += 1;
                    let mut leg2 = data::new_match(
                        next_id,
                        &tie.id,
                        2,
                        tie.participants[1],
                        tie.participants[0],
                        r2_date,
                    );
                    leg2.step = tie.round2_step;
                    tie.fixtures.push(leg2);
                    tie.round2_generated = true;
                }
                PostseasonKind::PromotionPlayoffs => {
                    if r1_matches.len() < 2 {
                        continue;
                    }
                    let w1 = r1_matches[0].winner.unwrap_or_else(|| {
                        if r1_matches[0].home_goals >= r1_matches[0].away_goals {
                            r1_matches[0].home
                        } else {
                            r1_matches[0].away
                        }
                    });
                    let w2 = r1_matches[1].winner.unwrap_or_else(|| {
                        if r1_matches[1].home_goals >= r1_matches[1].away_goals {
                            r1_matches[1].home
                        } else {
                            r1_matches[1].away
                        }
                    });
                    next_id += 1;
                    let mut fin = data::new_match(next_id, &tie.id, 2, w1, w2, r2_date);
                    fin.step = tie.round2_step;
                    tie.fixtures.push(fin);
                    tie.round2_generated = true;
                }
            }
        }
    }

    /// Verein aus einer gewählten Liga oder ein externer Wettbewerbsteilnehmer.
    pub fn club_any(&self, id: ClubId) -> Option<&Club> {
        self.leagues
            .iter()
            .find_map(|l| l.club(id))
            .or_else(|| self.external_clubs.iter().find(|c| c.id == id))
    }

    pub fn competition(&self, id: &str) -> Option<&Competition> {
        self.competitions.iter().find(|c| c.id == id)
    }

    /// Aktueller Kalenderschritt.
    pub fn current_step(&self) -> Option<&Step> {
        self.calendar
            .get((self.current_matchday as usize).checked_sub(1)?)
    }

    pub fn max_matchday(&self) -> u16 {
        self.calendar.len() as u16
    }

    pub fn season_over(&self) -> bool {
        self.current_matchday > self.max_matchday()
    }

    pub fn season_label(&self) -> String {
        season::format_season_label(self.season_year)
    }

    pub fn next_season_label(&self) -> String {
        season::format_season_label(self.season_year + 1)
    }

    pub fn season_summary(&self) -> Result<SeasonSummary, String> {
        season::build_season_summary(self)
    }

    pub fn advance_to_next_season(&mut self) -> Result<AdvanceSeasonResult, String> {
        season::advance_to_next_season(self)
    }

    pub fn league(&self, id: &str) -> Option<&League> {
        self.leagues.iter().find(|l| l.id == id)
    }

    pub fn find_club(&self, id: ClubId) -> Option<(&League, &Club)> {
        self.leagues.iter().find_map(|l| l.club(id).map(|c| (l, c)))
    }

    /// Verein aus einer gewählten Liga oder ein externer Wettbewerbsteilnehmer (veränderbar).
    pub fn find_club_mut(&mut self, id: ClubId) -> Option<&mut Club> {
        self.leagues
            .iter_mut()
            .flat_map(|l| l.clubs.iter_mut())
            .chain(self.external_clubs.iter_mut())
            .find(|c| c.id == id)
    }

    /// Spieler samt Verein, auch bei externen Wettbewerbsteilnehmern.
    pub fn find_player(&self, id: PlayerId) -> Option<(&Club, &Player)> {
        self.leagues
            .iter()
            .flat_map(|l| l.clubs.iter())
            .chain(self.external_clubs.iter())
            .find_map(|c| c.players.iter().find(|p| p.id == id).map(|p| (c, p)))
    }
    fn locate_match(&self, id: MatchId) -> Option<Loc> {
        self.leagues
            .iter()
            .enumerate()
            .find_map(|(li, l)| {
                l.fixtures
                    .iter()
                    .position(|m| m.id == id)
                    .map(|mi| Loc::League(li, mi))
            })
            .or_else(|| {
                self.competitions.iter().enumerate().find_map(|(ci, c)| {
                    c.fixtures
                        .iter()
                        .position(|m| m.id == id)
                        .map(|mi| Loc::Comp(ci, mi))
                })
            })
            .or_else(|| {
                self.postseason.iter().enumerate().find_map(|(ti, t)| {
                    t.fixtures
                        .iter()
                        .position(|m| m.id == id)
                        .map(|mi| Loc::Postseason(ti, mi))
                })
            })
    }

    fn fixture(&self, loc: Loc) -> &Match {
        match loc {
            Loc::League(l, m) => &self.leagues[l].fixtures[m],
            Loc::Comp(c, m) => &self.competitions[c].fixtures[m],
            Loc::Postseason(t, m) => &self.postseason[t].fixtures[m],
        }
    }

    fn fixture_mut(&mut self, loc: Loc) -> &mut Match {
        match loc {
            Loc::League(l, m) => &mut self.leagues[l].fixtures[m],
            Loc::Comp(c, m) => &mut self.competitions[c].fixtures[m],
            Loc::Postseason(t, m) => &mut self.postseason[t].fixtures[m],
        }
    }

    fn is_knockout(&self, loc: Loc) -> bool {
        match loc {
            Loc::League(..) => false,
            Loc::Comp(c, m) => {
                let comp = &self.competitions[c];
                comp.rounds[comp.fixtures[m].matchday as usize - 1].phase == RoundPhase::Knockout
            }
            Loc::Postseason(t, m) => {
                let tie = &self.postseason[t];
                match tie.kind {
                    PostseasonKind::PromotionPlayoffs => true,
                    PostseasonKind::RelegationTwoLegged => tie.fixtures[m].matchday == 2,
                }
            }
        }
    }

    fn is_neutral_final(&self, loc: Loc) -> bool {
        match loc {
            Loc::League(..) => false,
            Loc::Comp(c, m) => {
                let comp = &self.competitions[c];
                let round = &comp.rounds[comp.fixtures[m].matchday as usize - 1];
                round.phase == RoundPhase::Knockout && round.survivors == 1
            }
            Loc::Postseason(t, m) => {
                let tie = &self.postseason[t];
                tie.kind == PostseasonKind::PromotionPlayoffs && tie.fixtures[m].matchday == 2
            }
        }
    }

    fn match_finance_kind(&self, loc: Loc) -> finances::MatchFinanceKind {
        match loc {
            Loc::League(li, _) => {
                let l = &self.leagues[li];
                finances::MatchFinanceKind::from_league(&l.id, l.tier)
            }
            Loc::Comp(ci, _) => {
                let c = &self.competitions[ci];
                finances::MatchFinanceKind::from_competition(&c.id)
            }
            Loc::Postseason(..) => finances::MatchFinanceKind::Postseason,
        }
    }

    /// Verbucht Spieltags-Einnahmen & laufende Kosten genau einmal pro gewertetem Spiel.
    fn settle_match_finances(&mut self, loc: Loc) {
        let (hid, aid, home_res, away_res) = {
            let m = self.fixture(loc);
            if m.status != MatchStatus::Played || m.finance_settled {
                return;
            }
            let (hr, ar) = finances::match_result_kinds(m);
            (m.home, m.away, hr, ar)
        };
        let kind = self.match_finance_kind(loc);
        let neutral_venue = self.is_neutral_final(loc);
        let home_fin = self
            .club_any(hid)
            .map(|c| finances::compute_club_match_finance(c, kind, true, neutral_venue, home_res));
        let away_fin = self
            .club_any(aid)
            .map(|c| finances::compute_club_match_finance(c, kind, false, neutral_venue, away_res));

        self.fixture_mut(loc).finance_settled = true;

        if let (Some(hf), Some(club)) = (home_fin, self.find_club_mut(hid)) {
            finances::apply_club_match_finance(club, hf);
        }
        if let (Some(af), Some(club)) = (away_fin, self.find_club_mut(aid)) {
            finances::apply_club_match_finance(club, af);
        }
    }

    fn apply_player_deltas(&mut self, deltas: &[(ClubId, PlayerId, PlayerStats)]) {
        for (cid, pid, delta) in deltas {
            if let Some(club) = self.find_club_mut(*cid) {
                if let Some(player) = club.players.iter_mut().find(|p| p.id == *pid) {
                    player.stats.add_assign(delta);
                }
            }
        }
    }

    /// Baut bestehende Sperren und Verletzungen eines Vereins nach einem absolvierten Spiel um 1 ab.
    fn decay_club_absences(&mut self, club_id: ClubId) {
        if let Some(club) = self.find_club_mut(club_id) {
            for p in &mut club.players {
                if let Some(s) = &mut p.suspension {
                    s.matches_remaining = s.matches_remaining.saturating_sub(1);
                    if s.matches_remaining == 0 {
                        p.suspension = None;
                    }
                }
                if let Some(inj) = &mut p.injury {
                    inj.matches_remaining = inj.matches_remaining.saturating_sub(1);
                    if inj.matches_remaining == 0 {
                        p.injury = None;
                    }
                }
            }
        }
    }

    /// Verarbeitet Karten und Verletzungen eines abgeschlossenen Spiels genau einmal:
    /// zuerst werden bestehende Ausfälle beider Vereine um 1 Spiel abgebaut, danach die neuen
    /// Sperren und Verletzungen aus diesem Spiel gesetzt.
    fn apply_match_consequences(
        &mut self,
        home: ClubId,
        away: ClubId,
        is_league: bool,
        events: &[Event],
    ) {
        self.decay_club_absences(home);
        self.decay_club_absences(away);

        let mut yellows: BTreeMap<(ClubId, PlayerId), u8> = BTreeMap::new();
        let mut reds: BTreeMap<(ClubId, PlayerId), u8> = BTreeMap::new();
        let mut carded: BTreeSet<(ClubId, PlayerId)> = BTreeSet::new();
        let mut injuries: Vec<(ClubId, PlayerId, Option<String>, Option<u8>)> = Vec::new();

        for e in events {
            match &e.kind {
                EventKind::YellowCard { player } => {
                    *yellows.entry((e.club_id, *player)).or_insert(0) += 1;
                    carded.insert((e.club_id, *player));
                }
                EventKind::RedCard { player } => {
                    *reds.entry((e.club_id, *player)).or_insert(0) += 1;
                    carded.insert((e.club_id, *player));
                }
                EventKind::Injury {
                    player,
                    injury_kind,
                    matches_out,
                } => {
                    injuries.push((e.club_id, *player, injury_kind.clone(), *matches_out));
                }
                _ => {}
            }
        }

        for (cid, pid) in carded {
            let y = yellows.get(&(cid, pid)).copied().unwrap_or(0);
            let r = reds.get(&(cid, pid)).copied().unwrap_or(0);
            let red_duration = if y < 2 && r >= 1 {
                Some(sim::roll_red_card_duration(&mut self.rng))
            } else {
                None
            };

            if let Some(club) = self.find_club_mut(cid) {
                if let Some(player) = club.players.iter_mut().find(|p| p.id == pid) {
                    let new_susp = if y >= 2 {
                        // Gelb-Rot: 1 Spiel Sperre, zählt nicht zur Liga-Gelb-Akkumulation.
                        Some(SuspensionStatus {
                            reason: SuspensionReason::SecondYellow,
                            matches_remaining: 1,
                        })
                    } else if let Some(dur) = red_duration {
                        // Glatte Rote Karte: 2–3 Spiele Sperre; eine einzelne Gelbe davor zählt in der Liga mit.
                        if y == 1 && is_league {
                            player.league_yellow_cards =
                                player.league_yellow_cards.saturating_add(1);
                        }
                        Some(SuspensionStatus {
                            reason: SuspensionReason::RedCard,
                            matches_remaining: dur,
                        })
                    } else if y == 1 && is_league {
                        player.league_yellow_cards = player.league_yellow_cards.saturating_add(1);
                        if player.league_yellow_cards % 5 == 0 {
                            Some(SuspensionStatus {
                                reason: SuspensionReason::YellowAccumulation,
                                matches_remaining: 1,
                            })
                        } else {
                            None
                        }
                    } else {
                        None
                    };

                    if let Some(susp) = new_susp {
                        let replace = player
                            .suspension
                            .as_ref()
                            .map_or(true, |cur| susp.matches_remaining >= cur.matches_remaining);
                        if replace {
                            player.suspension = Some(susp);
                        }
                    }
                }
            }
        }

        for (cid, pid, injury_kind, matches_out) in injuries {
            let duration = matches_out
                .unwrap_or_else(|| sim::roll_injury_duration(&mut self.rng))
                .clamp(1, 20);
            let kind = injury_kind
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| sim::pick_injury_kind(duration, &mut self.rng).to_string());
            if let Some(club) = self.find_club_mut(cid) {
                if let Some(player) = club.players.iter_mut().find(|p| p.id == pid) {
                    let replace = player
                        .injury
                        .as_ref()
                        .map_or(true, |cur| duration >= cur.matches_remaining);
                    if replace {
                        player.injury = Some(InjuryStatus {
                            kind,
                            matches_remaining: duration,
                        });
                    }
                }
            }
        }
    }

    /// Sieger eines K.o.-Spiels (oder einer zweibeinigen Relegation nach Gesamt-Toren);
    /// bei Gleichstand entscheidet der Zufall gewichtet nach Vereinsstärke (Elfmeterschießen), außer `forced` ist angegeben.
    fn decide_winner(
        &mut self,
        home: ClubId,
        away: ClubId,
        hg: u16,
        ag: u16,
        forced: Option<ClubId>,
    ) -> Result<ClubId, String> {
        if hg != ag {
            return Ok(if hg > ag { home } else { away });
        }
        match forced {
            Some(w) if w == home || w == away => Ok(w),
            Some(_) => Err("Sieger gehört nicht zum Spiel".into()),
            None => {
                let s = |id| self.club_any(id).map_or(50.0, |c| c.strength as f64);
                let p_home = s(home) / (s(home) + s(away));
                Ok(if self.rng.chance(p_home) { home } else { away })
            }
        }
    }

    /// Entscheidet den Sieger für `loc` (inkl. Gesamt-Tordifferenz ohne Auswärtstorregel beim Relegations-Rückspiel).
    fn resolve_match_winner(
        &mut self,
        loc: Loc,
        home: ClubId,
        away: ClubId,
        hg: u8,
        ag: u8,
        forced: Option<ClubId>,
    ) -> Result<Option<ClubId>, String> {
        if !self.is_knockout(loc) {
            return Ok(None);
        }
        let (eff_h, eff_a) = match loc {
            Loc::Postseason(ti, mi) => {
                let tie = &self.postseason[ti];
                if let Some((ph, pa)) = tie.prior_leg_goals_for(&tie.fixtures[mi]) {
                    (ph as u16 + hg as u16, pa as u16 + ag as u16)
                } else {
                    (hg as u16, ag as u16)
                }
            }
            _ => (hg as u16, ag as u16),
        };
        Ok(Some(self.decide_winner(home, away, eff_h, eff_a, forced)?))
    }

    /// Speichert eine benutzerdefinierte Startaufstellung (Formation + exakt 11 verfügbare Spieler)
    /// für ein noch nicht abgeschlossenes Spiel.
    pub fn set_match_lineup(
        &mut self,
        match_id: MatchId,
        is_home: bool,
        formation: Formation,
        starter_ids: Vec<PlayerId>,
    ) -> Result<MatchLineup, String> {
        let loc = self.locate_match(match_id).ok_or("Spiel nicht gefunden")?;
        let (status, club_id) = {
            let m = self.fixture(loc);
            (m.status, if is_home { m.home } else { m.away })
        };
        if status == MatchStatus::Played {
            return Err("Aufstellung kann nach Spielende nicht mehr geändert werden".into());
        }
        if starter_ids.len() != 11 {
            return Err(format!(
                "Eine Startaufstellung muss genau 11 Spieler enthalten (erhalten: {})",
                starter_ids.len()
            ));
        }
        let club = self.club_any(club_id).ok_or("Verein nicht gefunden")?;
        let mut seen = BTreeSet::new();
        for &pid in &starter_ids {
            if !seen.insert(pid) {
                return Err(format!(
                    "Doppelter Spieler (#{pid}) in der Startaufstellung"
                ));
            }
            let player = club
                .players
                .iter()
                .find(|p| p.id == pid)
                .ok_or_else(|| format!("Spieler #{pid} gehört nicht zu {}", club.name))?;
            if player.is_suspended() {
                return Err(format!(
                    "{} ist gesperrt und kann nicht aufgestellt werden",
                    player.name
                ));
            }
            if player.is_injured() {
                return Err(format!(
                    "{} ist verletzt und kann nicht aufgestellt werden",
                    player.name
                ));
            }
        }
        let lineup = MatchLineup {
            formation,
            starter_ids,
        };
        let m = self.fixture_mut(loc);
        if is_home {
            m.home_lineup = Some(lineup.clone());
        } else {
            m.away_lineup = Some(lineup.clone());
        }
        Ok(lineup)
    }

    /// Entfernt eine benutzerdefinierte Startaufstellung eines noch offenen Spiels (zurück auf Auto).
    pub fn clear_match_lineup(&mut self, match_id: MatchId, is_home: bool) -> Result<(), String> {
        let loc = self.locate_match(match_id).ok_or("Spiel nicht gefunden")?;
        if self.fixture(loc).status == MatchStatus::Played {
            return Err("Aufstellung kann nach Spielende nicht mehr geändert werden".into());
        }
        let m = self.fixture_mut(loc);
        if is_home {
            m.home_lineup = None;
        } else {
            m.away_lineup = None;
        }
        Ok(())
    }

    /// Ergebnis eines gewählten Spiels per Live-Ticker setzen; der Spielstand folgt aus den Tor-Ereignissen.
    pub fn submit_match(
        &mut self,
        match_id: MatchId,
        events: Vec<Event>,
    ) -> Result<(u8, u8), String> {
        self.submit_match_ext(match_id, events, None)
    }

    /// Wie `submit_match`; `winner` entscheidet ein K.o.-Spiel nach Remis (sonst automatisch).
    pub fn submit_match_ext(
        &mut self,
        match_id: MatchId,
        mut events: Vec<Event>,
        winner: Option<ClubId>,
    ) -> Result<(u8, u8), String> {
        let loc = self.locate_match(match_id).ok_or("Spiel nicht gefunden")?;
        let m = self.fixture(loc);
        if m.status == MatchStatus::Played {
            return Err("Spiel wurde bereits gespielt".into());
        }
        if m.step != self.current_matchday {
            return Err("Nur Spiele des aktuellen Spieltags können eingegeben werden".into());
        }
        let (hid, aid) = (m.home, m.away);
        let home = self.club_any(hid).ok_or("Verein nicht gefunden")?;
        let away = self.club_any(aid).ok_or("Verein nicht gefunden")?;
        for e in &events {
            if e.minute > 130 {
                return Err(format!("Ungültige Minute {}", e.minute));
            }
            let club = if e.club_id == home.id {
                home
            } else if e.club_id == away.id {
                away
            } else {
                return Err("Ereignis gehört zu keinem der beiden Vereine".into());
            };
            let on_club = |p: &PlayerId| club.players.iter().any(|x| x.id == *p);
            let ok = match &e.kind {
                EventKind::Goal {
                    scorer,
                    assist,
                    own_goal,
                    ..
                } => {
                    on_club(scorer)
                        && assist.map_or(true, |a| !own_goal && a != *scorer && on_club(&a))
                }
                EventKind::YellowCard { player }
                | EventKind::RedCard { player }
                | EventKind::PenaltyMissed { player } => on_club(player),
                EventKind::Injury {
                    player,
                    matches_out,
                    ..
                } => on_club(player) && matches_out.map_or(true, |m| (1..=20).contains(&m)),
                EventKind::Substitution {
                    player_out,
                    player_in,
                } => player_out != player_in && on_club(player_out) && on_club(player_in),
            };
            if !ok {
                return Err(format!(
                    "Ungültiger Spieler im Ereignis in Minute {}",
                    e.minute
                ));
            }
        }
        events.sort_by_key(|e| e.minute);
        let (hg, ag) = sim::score_from_events(home.id, away.id, &events);
        let w = self.resolve_match_winner(loc, hid, aid, hg, ag, winner)?;
        let mut manual_deltas: HashMap<(ClubId, PlayerId), PlayerStats> = HashMap::new();
        {
            let m = self.fixture(loc);
            if let Some(hl) = &m.home_lineup {
                for &pid in &hl.starter_ids {
                    manual_deltas.entry((hid, pid)).or_default().appearances = 1;
                }
            }
            if let Some(al) = &m.away_lineup {
                for &pid in &al.starter_ids {
                    manual_deltas.entry((aid, pid)).or_default().appearances = 1;
                }
            }
        }
        sim::accumulate_event_stats(&events, &mut manual_deltas);
        for e in &events {
            let pids: Vec<PlayerId> = match &e.kind {
                EventKind::Goal { scorer, assist, .. } => {
                    let mut v = vec![*scorer];
                    if let Some(a) = assist {
                        v.push(*a);
                    }
                    v
                }
                EventKind::YellowCard { player }
                | EventKind::RedCard { player }
                | EventKind::Injury { player, .. }
                | EventKind::PenaltyMissed { player } => vec![*player],
                EventKind::Substitution {
                    player_out,
                    player_in,
                } => vec![*player_out, *player_in],
            };
            for pid in pids {
                manual_deltas
                    .entry((e.club_id, pid))
                    .or_default()
                    .appearances = 1;
            }
        }
        let mut delta_list: Vec<(ClubId, PlayerId, PlayerStats)> = manual_deltas
            .into_iter()
            .map(|((cid, pid), st)| (cid, pid, st))
            .collect();
        delta_list.sort_by_key(|(cid, pid, _)| (*cid, *pid));

        // Fehlende Verletzungsdauer/-art bei Live-Ticker-Verletzungen deterministisch auflösen,
        // damit Spielbericht und Spieltagsabschluss konsistent sind.
        for e in &mut events {
            if let EventKind::Injury {
                injury_kind,
                matches_out,
                ..
            } = &mut e.kind
            {
                let duration = matches_out
                    .unwrap_or_else(|| sim::roll_injury_duration(&mut self.rng))
                    .clamp(1, 20);
                *matches_out = Some(duration);
                if injury_kind.as_deref().map_or(true, |s| s.trim().is_empty()) {
                    *injury_kind = Some(sim::pick_injury_kind(duration, &mut self.rng).to_string());
                }
            }
        }

        let m = self.fixture_mut(loc);
        m.events = events;
        m.home_goals = hg;
        m.away_goals = ag;
        m.status = MatchStatus::Played;
        m.manual = true;
        m.winner = w;
        m.stats = None;
        self.apply_player_deltas(&delta_list);
        self.settle_match_finances(loc);
        Ok((hg, ag))
    }

    /// Simuliert alle offenen Spiele des aktuellen Spieltags und rückt zum nächsten vor.
    pub fn finish_matchday(&mut self) -> Result<FinishSummary, String> {
        if self.season_over() {
            return Err("Saison ist beendet".into());
        }
        let day = self.current_matchday;
        let mut all_day_locs: Vec<Loc> = Vec::new();
        let mut pending: Vec<Loc> = Vec::new();
        for (li, l) in self.leagues.iter().enumerate() {
            for (mi, m) in l.fixtures.iter().enumerate() {
                if m.step == day {
                    let loc = Loc::League(li, mi);
                    all_day_locs.push(loc);
                    if m.status == MatchStatus::Scheduled {
                        pending.push(loc);
                    }
                }
            }
        }
        for (ci, c) in self.competitions.iter().enumerate() {
            for (mi, m) in c.fixtures.iter().enumerate() {
                if m.step == day {
                    let loc = Loc::Comp(ci, mi);
                    all_day_locs.push(loc);
                    if m.status == MatchStatus::Scheduled {
                        pending.push(loc);
                    }
                }
            }
        }
        for (ti, t) in self.postseason.iter().enumerate() {
            for (mi, m) in t.fixtures.iter().enumerate() {
                if m.step == day {
                    let loc = Loc::Postseason(ti, mi);
                    all_day_locs.push(loc);
                    if m.status == MatchStatus::Scheduled {
                        pending.push(loc);
                    }
                }
            }
        }
        let simulated = pending.len();
        for loc in pending {
            let (hid, aid, home_lineup, away_lineup) = {
                let m = self.fixture(loc);
                (m.home, m.away, m.home_lineup.clone(), m.away_lineup.clone())
            };
            let neutral_venue = self.is_neutral_final(loc);
            let outcome = {
                let (leagues, ext) = (&self.leagues, &self.external_clubs);
                let find = |id| {
                    leagues
                        .iter()
                        .find_map(|l| l.club(id))
                        .or_else(|| ext.iter().find(|c| c.id == id))
                        .ok_or("Verein nicht gefunden")
                };
                let (h, a) = (find(hid)?, find(aid)?);
                sim::simulate_match_with_lineups(
                    h,
                    a,
                    sim::SimOptions { neutral_venue },
                    home_lineup.as_ref(),
                    away_lineup.as_ref(),
                    &mut self.rng,
                )
            };
            let w = self.resolve_match_winner(
                loc,
                hid,
                aid,
                outcome.home_goals,
                outcome.away_goals,
                None,
            )?;
            let m = self.fixture_mut(loc);
            m.home_goals = outcome.home_goals;
            m.away_goals = outcome.away_goals;
            m.events = outcome.events;
            m.status = MatchStatus::Played;
            m.manual = false;
            m.winner = w;
            m.stats = Some(outcome.stats);
            self.apply_player_deltas(&outcome.player_deltas);
            self.settle_match_finances(loc);
        }

        // Sperren & Verletzungen für alle Spiele des abgeschlossenen Spieltags (simuliert + Live-Ticker)
        // genau einmal abbauen und neu verbuchen.
        for loc in all_day_locs {
            let is_league = matches!(loc, Loc::League(..));
            let (hid, aid, events, played) = {
                let m = self.fixture(loc);
                (
                    m.home,
                    m.away,
                    m.events.clone(),
                    m.status == MatchStatus::Played,
                )
            };
            if played {
                self.apply_match_consequences(hid, aid, is_league, &events);
            }
        }

        self.current_matchday += 1;
        self.advance_competitions();
        self.advance_postseason();
        self.maybe_generate_postseason();

        // Winterpause / Jahreswechsel: genau 1× pro Saison am deterministischen Trigger-Schritt.
        let mut winter_development_triggered = false;
        if !self.winter_update_done
            && !self.season_over()
            && Some(day) == development::winter_trigger_step(self)
        {
            development::apply_winter_development(self, day);
            winter_development_triggered = true;
        }

        Ok(FinishSummary {
            finished_matchday: day,
            simulated,
            current_matchday: self.current_matchday,
            season_over: self.season_over(),
            winter_development_triggered,
        })
    }
}
