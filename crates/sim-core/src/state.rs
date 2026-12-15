//! Spielzustand: Ligen, aktueller Spieltag, Ticker-Eingabe, automatische Simulation.
use crate::competition;
use crate::data;
use crate::model::*;
use crate::rng::Rng;
use crate::sim;
use crate::transfer::TransferRecord;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
    pub transfers: Vec<TransferRecord>,
    rng: Rng,
}

#[derive(Clone, Copy)]
enum Loc {
    League(usize, usize),
    Comp(usize, usize),
}

#[derive(Clone, Debug, Serialize)]
pub struct FinishSummary {
    pub finished_matchday: u16,
    pub simulated: usize,
    pub current_matchday: u16,
    pub season_over: bool,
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
        let mut rng = Rng::new(seed);
        let mut leagues = data::build_leagues(sources, schedules, squads, &mut rng)?;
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
            competition::build_competitions(comps, &all, &squad_files, &mut ids, &mut rng)?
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
        let mut s = Self {
            seed,
            leagues,
            competitions,
            external_clubs,
            selection,
            calendar,
            current_matchday: 1,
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

    fn advance_competitions(&mut self) {
        let names: HashMap<ClubId, String> = self
            .leagues
            .iter()
            .flat_map(|l| l.clubs.iter())
            .chain(self.external_clubs.iter())
            .map(|c| (c.id, c.name.clone()))
            .collect();
        let mut next = self
            .leagues
            .iter()
            .flat_map(|l| l.fixtures.iter())
            .chain(self.competitions.iter().flat_map(|c| c.fixtures.iter()))
            .map(|m| m.id)
            .max()
            .unwrap_or(0);
        for c in &mut self.competitions {
            competition::advance(c, &names, &mut next, &mut self.rng);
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
    }

    fn fixture(&self, loc: Loc) -> &Match {
        match loc {
            Loc::League(l, m) => &self.leagues[l].fixtures[m],
            Loc::Comp(c, m) => &self.competitions[c].fixtures[m],
        }
    }

    fn fixture_mut(&mut self, loc: Loc) -> &mut Match {
        match loc {
            Loc::League(l, m) => &mut self.leagues[l].fixtures[m],
            Loc::Comp(c, m) => &mut self.competitions[c].fixtures[m],
        }
    }

    fn is_knockout(&self, loc: Loc) -> bool {
        match loc {
            Loc::League(..) => false,
            Loc::Comp(c, m) => {
                let comp = &self.competitions[c];
                comp.rounds[comp.fixtures[m].matchday as usize - 1].phase == RoundPhase::Knockout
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

    /// Sieger eines K.o.-Spiels; bei Remis entscheidet der Zufall gewichtet nach Vereinsstärke
    /// (Verlängerung/Elfmeterschießen), außer `forced` ist angegeben.
    fn decide_winner(
        &mut self,
        home: ClubId,
        away: ClubId,
        hg: u8,
        ag: u8,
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
                | EventKind::Injury { player }
                | EventKind::PenaltyMissed { player } => on_club(player),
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
        let w = if self.is_knockout(loc) {
            Some(self.decide_winner(hid, aid, hg, ag, winner)?)
        } else {
            None
        };
        let mut manual_deltas: HashMap<(ClubId, PlayerId), PlayerStats> = HashMap::new();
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
                | EventKind::Injury { player }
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

        let m = self.fixture_mut(loc);
        m.events = events;
        m.home_goals = hg;
        m.away_goals = ag;
        m.status = MatchStatus::Played;
        m.manual = true;
        m.winner = w;
        m.stats = None;
        self.apply_player_deltas(&delta_list);
        Ok((hg, ag))
    }

    /// Simuliert alle offenen Spiele des aktuellen Spieltags und rückt zum nächsten vor.
    pub fn finish_matchday(&mut self) -> Result<FinishSummary, String> {
        if self.season_over() {
            return Err("Saison ist beendet".into());
        }
        let day = self.current_matchday;
        let mut pending: Vec<Loc> = Vec::new();
        for (li, l) in self.leagues.iter().enumerate() {
            for (mi, m) in l.fixtures.iter().enumerate() {
                if m.step == day && m.status == MatchStatus::Scheduled {
                    pending.push(Loc::League(li, mi));
                }
            }
        }
        for (ci, c) in self.competitions.iter().enumerate() {
            for (mi, m) in c.fixtures.iter().enumerate() {
                if m.step == day && m.status == MatchStatus::Scheduled {
                    pending.push(Loc::Comp(ci, mi));
                }
            }
        }
        let simulated = pending.len();
        for loc in pending {
            let (hid, aid) = {
                let m = self.fixture(loc);
                (m.home, m.away)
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
                sim::simulate_match_with_options(
                    h,
                    a,
                    sim::SimOptions { neutral_venue },
                    &mut self.rng,
                )
            };
            let w = if self.is_knockout(loc) {
                Some(self.decide_winner(hid, aid, outcome.home_goals, outcome.away_goals, None)?)
            } else {
                None
            };
            let m = self.fixture_mut(loc);
            m.home_goals = outcome.home_goals;
            m.away_goals = outcome.away_goals;
            m.events = outcome.events;
            m.status = MatchStatus::Played;
            m.manual = false;
            m.winner = w;
            m.stats = Some(outcome.stats);
            self.apply_player_deltas(&outcome.player_deltas);
        }
        self.current_matchday += 1;
        self.advance_competitions();
        Ok(FinishSummary {
            finished_matchday: day,
            simulated,
            current_matchday: self.current_matchday,
            season_over: self.season_over(),
        })
    }
}
