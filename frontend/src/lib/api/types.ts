export type Position = "GK" | "DF" | "MF" | "FW";

export interface ClubRef { id: number; name: string; short: string; budget: number }
export interface LeagueInfo {
  id: string; name: string; country: string; tier: number; season: string;
  club_count: number; matchday_count: number; clubs: ClubRef[];
}
export interface Overview {
  current_matchday: number; max_matchday: number; season_over: boolean; leagues: LeagueInfo[];
}

export interface Player {
  id: number; name: string; position: Position; age: number; birth_date?: string | null; api_id?: string | null; overall: number; market_value: number;
}
export interface MarketEntry extends Player { club_id: number; club_name: string; league_id: string }

export type EventKind =
  | { type: "goal"; scorer: number; assist?: number | null; penalty?: boolean; own_goal?: boolean }
  | { type: "yellow_card"; player: number }
  | { type: "red_card"; player: number }
  | { type: "substitution"; player_out: number; player_in: number }
  | { type: "injury"; player: number }
  | { type: "penalty_missed"; player: number };
export type MatchEvent = { minute: number; club_id: number } & EventKind;

export interface MatchView {
  id: number; league_id: string; matchday: number;
  home_id: number; home_name: string; away_id: number; away_name: string;
  status: "scheduled" | "played"; home_goals: number; away_goals: number;
  manual: boolean; date?: string | null; events: MatchEvent[];
}
export interface TableRow {
  rank: number; club_id: number; club_name: string; played: number; won: number; drawn: number; lost: number;
  goals_for: number; goals_against: number; goal_diff: number; points: number;
}
export interface ScorerRow { player_id: number; name: string; club_id: number; club_name: string; goals: number; assists: number }
export interface Squad {
  club: { id: number; name: string; short: string; budget: number; league_id: string };
  players: Player[];
}
export interface TransferRecord {
  matchday: number; player_id: number; player_name: string; from_club: number; to_club: number; fee: number;
}
export interface FinishSummary {
  finished_matchday: number; simulated: number; current_matchday: number; season_over: boolean;
}
export interface MarketFilter {
  league_id?: string; club_id?: number; position?: Position; min_overall?: number;
  max_value?: number; name?: string; limit?: number;
}
