//! Spielzustand: Ligen, aktueller Spieltag, Ticker-Eingabe, automatische Simulation.
use crate::data;
use crate::model::*;
use crate::rng::Rng;
use crate::sim;
use crate::transfer::TransferRecord;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameState {
    pub seed: u64,
    pub leagues: Vec<League>,
    /// Aktueller Spieltag (1-basiert); > max_matchday = Saison beendet.
    pub current_matchday: u16,
    pub transfers: Vec<TransferRecord>,
    rng: Rng,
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
        let mut rng = Rng::new(seed);
        let leagues = data::build_leagues(sources, schedules, squads, &mut rng)?;
        Ok(Self {
            seed,
            leagues,
            current_matchday: 1,
            transfers: Vec::new(),
            rng,
        })
    }

    /// Neues Spiel mit den eingebetteten Ligen.
    pub fn new_embedded(seed: u64) -> Self {
        Self::new_with_squads(
            seed,
            &data::embedded_sources(),
            &data::embedded_schedules(),
            &data::embedded_squads(),
        )
        .expect("eingebettete Ligadaten sind gültig")
    }

    pub fn max_matchday(&self) -> u16 {
        self.leagues
            .iter()
            .map(|l| l.matchday_count)
            .max()
            .unwrap_or(0)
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

    pub fn find_club_mut(&mut self, id: ClubId) -> Option<&mut Club> {
        self.leagues
            .iter_mut()
            .flat_map(|l| l.clubs.iter_mut())
            .find(|c| c.id == id)
    }

    pub fn find_player(&self, id: PlayerId) -> Option<(&League, &Club, &Player)> {
        self.leagues.iter().find_map(|l| {
            l.clubs
                .iter()
                .find_map(|c| c.players.iter().find(|p| p.id == id).map(|p| (l, c, p)))
        })
    }

    fn locate_match(&self, id: MatchId) -> Option<(usize, usize)> {
        self.leagues.iter().enumerate().find_map(|(li, l)| {
            l.fixtures
                .iter()
                .position(|m| m.id == id)
                .map(|mi| (li, mi))
        })
    }

    /// Ergebnis eines gewählten Spiels per Live-Ticker setzen; der Spielstand folgt aus den Tor-Ereignissen.
    pub fn submit_match(
        &mut self,
        match_id: MatchId,
        mut events: Vec<Event>,
    ) -> Result<(u8, u8), String> {
        let (li, mi) = self.locate_match(match_id).ok_or("Spiel nicht gefunden")?;
        let league = &self.leagues[li];
        let m = &league.fixtures[mi];
        if m.status == MatchStatus::Played {
            return Err("Spiel wurde bereits gespielt".into());
        }
        if m.matchday != self.current_matchday {
            return Err("Nur Spiele des aktuellen Spieltags können eingegeben werden".into());
        }
        let (home, away) = (league.club(m.home).unwrap(), league.club(m.away).unwrap());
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
        let m = &mut self.leagues[li].fixtures[mi];
        m.events = events;
        m.home_goals = hg;
        m.away_goals = ag;
        m.status = MatchStatus::Played;
        m.manual = true;
        Ok((hg, ag))
    }

    /// Simuliert alle offenen Spiele des aktuellen Spieltags und rückt zum nächsten vor.
    pub fn finish_matchday(&mut self) -> Result<FinishSummary, String> {
        if self.season_over() {
            return Err("Saison ist beendet".into());
        }
        let day = self.current_matchday;
        let mut simulated = 0;
        for li in 0..self.leagues.len() {
            let pending: Vec<usize> = self.leagues[li]
                .fixtures
                .iter()
                .enumerate()
                .filter(|(_, m)| m.matchday == day && m.status == MatchStatus::Scheduled)
                .map(|(i, _)| i)
                .collect();
            for mi in pending {
                let outcome = {
                    let l = &self.leagues[li];
                    let m = &l.fixtures[mi];
                    sim::simulate_match(
                        l.club(m.home).unwrap(),
                        l.club(m.away).unwrap(),
                        &mut self.rng,
                    )
                };
                let m = &mut self.leagues[li].fixtures[mi];
                m.home_goals = outcome.home_goals;
                m.away_goals = outcome.away_goals;
                m.events = outcome.events;
                m.status = MatchStatus::Played;
                m.manual = false;
                simulated += 1;
            }
        }
        self.current_matchday += 1;
        Ok(FinishSummary {
            finished_matchday: day,
            simulated,
            current_matchday: self.current_matchday,
            season_over: self.season_over(),
        })
    }
}
