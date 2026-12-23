export type Position = "TW" | "IV" | "LV" | "RV" | "DM" | "OM" | "LM" | "RM" | "ST" | "LF" | "RF";
export type PositionGroupFilter = "TW" | "ABW" | "MF" | "ST_GRP";
export type PositionFilter = Position | PositionGroupFilter;
export type Formation = "4-3-3" | "4-4-2" | "4-2-3-1";
export type PositionFit = "natural" | "related" | "out_of_position";

export interface MatchLineup {
  formation: Formation;
  starter_ids: number[];
}

export interface LineupRatings {
  gk: number;
  def: number;
  mid: number;
  att: number;
  overall: number;
}

export interface FormationSlotView {
  index: number;
  label: string;
  group: PositionGroupFilter;
  preferred: Position[];
  secondary: Position[];
}

export interface SideLineupOptions {
  club_id: number;
  club_name: string;
  is_custom: boolean;
  formation: Formation;
  starter_ids: number[];
  slots: FormationSlotView[];
  ratings: LineupRatings;
  suggestions: Record<Formation, number[]>;
  formation_slots: Record<Formation, FormationSlotView[]>;
  players: Player[];
}

export interface MatchLineupOptions {
  match_id: number;
  status: "scheduled" | "played";
  home: SideLineupOptions;
  away: SideLineupOptions;
}

export interface MatchReportStarter {
  slot_label: string;
  group: PositionGroupFilter;
  player_id: number;
  name: string;
  position: Position;
  overall: number;
  api_id?: string | null;
  fit: PositionFit;
}

export interface MatchReportLineup {
  formation: Formation;
  ratings: LineupRatings;
  starters: MatchReportStarter[];
}

export interface ClubRef { id: number; name: string; short: string; budget: number; squad_size?: number }
export interface LeagueInfo {
  id: string; name: string; country: string; tier: number; season: string;
  club_count: number; matchday_count: number; clubs: ClubRef[];
}
export interface Selection { leagues: string[]; competitions: string[] }
export interface CatalogEntry { id: string; name: string; kind: "league" | "cup"; country: string }
export interface StepInfo { label: string; date?: string | null; league_day?: number | null }
export interface CompetitionInfo {
  id: string; name: string; country: string; season: string; round_count: number;
  has_league_phase: boolean; champion_id?: number | null; champion_name?: string | null;
}
export interface PostseasonInfo {
  id: string;
  name: string;
  country: string;
  kind: "relegation_two_legged" | "promotion_playoffs";
  upper_league_id: string;
  lower_league_id: string;
  round1_step: number;
  round2_step: number;
}
export type DevelopmentPhase = "winter" | "season_end";

export interface PlayerDevelopmentDelta {
  phase: DevelopmentPhase;
  season_label: string;
  old_overall: number;
  new_overall: number;
  delta: number;
  old_market_value: number;
  new_market_value: number;
  reason: string;
}

export interface DevelopmentEntry {
  player_id: number;
  player_name: string;
  api_id?: string | null;
  club_id: number;
  club_name: string;
  league_id: string;
  league_name: string;
  position: Position;
  age: number;
  old_overall: number;
  new_overall: number;
  delta: number;
  old_market_value: number;
  new_market_value: number;
  reason: string;
}

export interface LeagueDevelopmentSummary {
  league_id: string;
  league_name: string;
  improved_count: number;
  declined_count: number;
  unchanged_count: number;
}

export interface DevelopmentReport {
  id: number;
  phase: DevelopmentPhase;
  phase_label: string;
  season_year: number;
  season_label: string;
  trigger_step: number;
  total_evaluated: number;
  improved_count: number;
  declined_count: number;
  unchanged_count: number;
  top_risers: DevelopmentEntry[];
  top_fallers: DevelopmentEntry[];
  entries: DevelopmentEntry[];
  by_league: LeagueDevelopmentSummary[];
}

export interface DevelopmentReportMeta {
  id: number;
  phase: DevelopmentPhase;
  phase_label: string;
  season_label: string;
  improved_count: number;
  declined_count: number;
  unchanged_count: number;
}

export interface Overview {
  /** Aktueller Kalenderschritt (Liga-Spieltag oder Pokalrunde(n)). */
  current_matchday: number; max_matchday: number; season_over: boolean;
  season_finished: boolean;
  season_year: number;
  season_label: string;
  next_season_label: string;
  season_history_count: number;
  winter_update_done?: boolean;
  winter_trigger_step?: number | null;
  last_development_report?: DevelopmentReportMeta | null;
  selection: Selection; current_step?: StepInfo | null; calendar: StepInfo[];
  leagues: LeagueInfo[]; competitions: CompetitionInfo[];
  postseason?: PostseasonInfo[];
  /** Wettbewerbsteilnehmer ausserhalb der gewaehlten Ligen (league_id = Herkunftsliga bzw. "extern"). */
  external_clubs: { id: number; name: string; short: string; budget: number; squad_size?: number; league_id: string }[];
}

export interface PlayerStats {
  appearances: number;
  goals: number;
  assists: number;
  yellow_cards: number;
  red_cards: number;
  duels_won: number;
  duels_total: number;
}

export type SuspensionReason = "red_card" | "second_yellow" | "yellow_accumulation";

export interface SuspensionStatus {
  reason: SuspensionReason;
  matches_remaining: number;
}

export interface InjuryStatus {
  kind: string;
  matches_remaining: number;
}

export interface OutfieldMainAttributes {
  pace: number;
  shooting: number;
  passing: number;
  dribbling: number;
  defending: number;
  physicality: number;
}

export type PlayerAttributes =
  | {
      kind: "goalkeeper";
      diving: number;
      handling: number;
      kicking: number;
      positioning: number;
      reflexes: number;
    }
  | ({
      kind: "defender";
      awareness: number;
      standing_tackle: number;
      sliding_tackle: number;
    } & OutfieldMainAttributes)
  | ({
      kind: "midfielder";
      skill_dribbling: number;
      curve: number;
      fk_accuracy: number;
      long_passing: number;
      ball_control: number;
    } & OutfieldMainAttributes)
  | ({
      kind: "forward";
      crossing: number;
      finishing: number;
      heading_accuracy: number;
      short_passing: number;
      volleys: number;
    } & OutfieldMainAttributes);

export interface Player {
  id: number;
  name: string;
  first_name?: string;
  last_name?: string;
  position: Position;
  age: number;
  birth_date?: string | null;
  api_id?: string | null;
  overall: number;
  market_value: number;
  contract_until: number;
  attributes?: PlayerAttributes;
  stats?: PlayerStats;
  suspension?: SuspensionStatus | null;
  injury?: InjuryStatus | null;
  league_yellow_cards?: number;
  last_development?: PlayerDevelopmentDelta | null;
}
export interface MarketEntry extends Player { club_id: number; club_name: string; league_id: string; transfer_fee: number }

export type EventKind =
  | { type: "goal"; scorer: number; assist?: number | null; penalty?: boolean; own_goal?: boolean }
  | { type: "yellow_card"; player: number }
  | { type: "red_card"; player: number }
  | { type: "substitution"; player_out: number; player_in: number }
  | { type: "injury"; player: number; injury_kind?: string | null; matches_out?: number | null }
  | { type: "penalty_missed"; player: number };
export type MatchEvent = { minute: number; club_id: number } & EventKind;

export interface MatchStats {
  home_chances: number;
  away_chances: number;
  home_duels_won: number;
  away_duels_won: number;
  home_yellow_cards: number;
  away_yellow_cards: number;
  home_red_cards: number;
  away_red_cards: number;
}

export interface MatchView {
  id: number; league_id: string; matchday: number; step: number; round_name?: string | null; knockout: boolean;
  home_id: number; home_name: string; away_id: number; away_name: string;
  status: "scheduled" | "played"; home_goals: number; away_goals: number; winner_id?: number | null;
  manual: boolean; date?: string | null; events: MatchEvent[];
  stats?: MatchStats | null;
  home_lineup?: MatchLineup | null;
  away_lineup?: MatchLineup | null;
  prior_home_goals?: number | null;
  prior_away_goals?: number | null;
}

export type MatchReportEvent = MatchEvent & {
  club_name: string;
  scorer_name?: string | null;
  assist_name?: string | null;
  player_name?: string | null;
  player_out_name?: string | null;
  player_in_name?: string | null;
};

export interface MatchReportView {
  id: number;
  league_id: string;
  competition_name: string;
  matchday: number;
  step: number;
  round_name?: string | null;
  knockout: boolean;
  home_id: number;
  home_name: string;
  away_id: number;
  away_name: string;
  status: "scheduled" | "played";
  home_goals: number;
  away_goals: number;
  winner_id?: number | null;
  manual: boolean;
  date?: string | null;
  stats?: MatchStats | null;
  home_lineup?: MatchReportLineup | null;
  away_lineup?: MatchReportLineup | null;
  events: MatchReportEvent[];
}
export type FormResult = "W" | "U" | "L";

export interface TableRow {
  rank: number; club_id: number; club_name: string; played: number; won: number; drawn: number; lost: number;
  goals_for: number; goals_against: number; goal_diff: number; points: number;
  form?: FormResult[];
}
export interface ScorerRow { player_id: number; name: string; club_id: number; club_name: string; goals: number; assists: number }
export interface ClubSeasonFinance {
  match_income: number;
  operating_expenses: number;
  season_bonus: number;
  transfer_net: number;
  operating_balance: number;
  total_balance: number;
}

export interface Squad {
  club: {
    id: number;
    name: string;
    short: string;
    budget: number;
    league_id: string;
    season_finance?: ClubSeasonFinance;
  };
  season_year?: number;
  players: Player[];
}
export interface TransferRecord {
  matchday: number; player_id: number; player_name: string; from_club: number; to_club: number; fee: number;
}
export interface FinishSummary {
  finished_matchday: number; simulated: number; current_matchday: number; season_over: boolean;
  winter_development_triggered?: boolean;
}
export interface LiveSimMatch {
  id: number;
  league_id: string;
  competition_name: string;
  matchday: number;
  step: number;
  round_name?: string | null;
  knockout: boolean;
  home_id: number;
  home_name: string;
  away_id: number;
  away_name: string;
  status: "scheduled" | "played";
  home_goals: number;
  away_goals: number;
  winner_id?: number | null;
  manual: boolean;
  date?: string | null;
  stats?: MatchStats | null;
  prior_home_goals?: number | null;
  prior_away_goals?: number | null;
  events: MatchReportEvent[];
}
export interface StepResultsView {
  step: number;
  step_label: string;
  date?: string | null;
  matches: LiveSimMatch[];
}
export type MarketSortBy =
  | "market_value"
  | "age"
  | "position"
  | "strength"
  | "contract_until"
  | "club"
  | "transfer_fee"
  | "name";
export type SortDir = "asc" | "desc";

export interface MarketFilter {
  league_id?: string; club_id?: number; position?: PositionFilter; min_overall?: number;
  max_value?: number; name?: string; expiring_only?: boolean; limit?: number;
  sort_by?: MarketSortBy; sort_dir?: SortDir;
}

export interface RoundView {
  number: number; name: string; date?: string | null; phase: "league_phase" | "knockout"; step: number;
  generated: boolean; byes: { id: number; name: string }[]; matches: MatchView[];
}
export interface PlayedRoundView {
  step: number;
  matchday: number;
  round_label: string;
  date?: string | null;
  matches: MatchView[];
}
export interface CompetitionView {
  id: string; name: string; country: string; season: string; qualify: number; rounds: RoundView[];
  league_phase_table?: TableRow[] | null; champion_id?: number | null; champion_name?: string | null;
}

export interface SaveMeta {
  name?: string | null;
  season_label: string;
  matchday: number;
  total_steps: number;
  step_label: string;
  competitions_count: number;
  matches_played: number;
  season_over: boolean;
}

export interface SaveSlotInfo {
  id: string;
  name: string;
  saved_at: string;
  meta: SaveMeta;
  size_bytes: number;
}

export interface LoadedSave {
  overview: Overview;
  saved_at: string;
  meta: SaveMeta;
}

export interface HighlightMatch {
  match_id: number;
  competition_id: string;
  competition_name: string;
  matchday: number;
  round_name?: string | null;
  home_id: number;
  home_name: string;
  away_id: number;
  away_name: string;
  home_goals: number;
  away_goals: number;
  total_goals: number;
}

export interface StatsSummary {
  matches_played: number;
  total_goals: number;
  avg_goals_per_match: number;
  avg_chances_per_match: number;
  total_yellow_cards: number;
  total_red_cards: number;
  highest_scoring_match?: HighlightMatch | null;
}

export interface PlayerStatRow {
  player_id: number;
  api_id?: string | null;
  player_name: string;
  club_id: number;
  club_name: string;
  position: Position;
  strength: number;
  appearances: number;
  goals: number;
  penalties: number;
  assists: number;
  scorer_points: number;
  yellow_cards: number;
  red_cards: number;
  card_points: number;
  duels_won: number;
  duels_total: number;
  duel_win_pct: number;
  injury?: InjuryStatus | null;
  suspension?: SuspensionStatus | null;
  league_yellow_cards: number;
}

export interface TeamStatRow {
  club_id: number;
  club_name: string;
  matches_played: number;
  goals_for: number;
  goals_against: number;
  chances_for: number;
  chances_against: number;
  avg_chances_for: number;
  conversion_pct: number;
  duels_won: number;
  duels_total: number;
  duel_win_pct: number;
  yellow_cards: number;
  red_cards: number;
  fairplay_points: number;
}

export interface StatsCenterView {
  competition_id: string;
  competition_name: string;
  is_filtered: boolean;
  duel_min_threshold: number;
  summary: StatsSummary;
  scorers: PlayerStatRow[];
  goals: PlayerStatRow[];
  assists: PlayerStatRow[];
  duels: PlayerStatRow[];
  cards: PlayerStatRow[];
  teams: TeamStatRow[];
}

export interface ClubSummary {
  club_id: number;
  club_name: string;
}

export interface TopScorerSummary {
  player_id: number;
  player_name: string;
  club_id: number;
  club_name: string;
  goals: number;
  assists: number;
}

export interface LeagueSeasonSummary {
  league_id: string;
  league_name: string;
  country: string;
  tier: number;
  champion: ClubSummary;
  champion_points: number;
  top_scorer?: TopScorerSummary | null;
  promoted: ClubSummary[];
  relegated: ClubSummary[];
  champion_season_bonus?: number;
  total_tv_payout?: number;
}

export interface CupSeasonSummary {
  competition_id: string;
  competition_name: string;
  country: string;
  winner: ClubSummary;
  runner_up?: ClubSummary | null;
  final_score: string;
  decided_by_penalties: boolean;
}

export interface PromotionRelegationEntry {
  country: string;
  upper_league_id: string;
  upper_league_name: string;
  lower_league_id: string;
  lower_league_name: string;
  promoted: ClubSummary[];
  relegated: ClubSummary[];
  playoff_note?: string | null;
}

export interface SeasonRolloverReport {
  retired_players: number;
  youth_players_added: number;
  players_improved: number;
  players_declined: number;
  clubs_promoted_relegated: number;
  contracts_renewed?: number;
  contracts_expired?: number;
}

export interface SeasonSummary {
  season_year: number;
  season_label: string;
  leagues: LeagueSeasonSummary[];
  cups: CupSeasonSummary[];
  promotion_relegation: PromotionRelegationEntry[];
  rollover_report?: SeasonRolloverReport | null;
}

export interface AdvanceSeasonResult {
  overview: Overview;
  previous_season: string;
  new_season: string;
  new_season_year: number;
  archived_summary: SeasonSummary;
  report: SeasonRolloverReport;
  development_report?: DevelopmentReport | null;
}

export interface EditorClubSummary {
  club_name: string;
  short: string;
  league_id: string;
  league_name: string;
  country: string;
  strength: number;
  player_count: number;
  modified: boolean;
  added_count: number;
  removed_count: number;
  edited_count?: number;
}

export interface EditorPlayerView {
  player_key: string;
  is_custom: boolean;
  is_edited?: boolean;
  name: string;
  first_name: string;
  last_name: string;
  position: Position;
  birth_date?: string | null;
  age: number;
  strength: number;
  market_value: number;
  contract_until: number;
  attributes: PlayerAttributes;
  api_id?: string | null;
}

export interface EditorClubDetail {
  club_name: string;
  short: string;
  league_id: string;
  league_name: string;
  country: string;
  strength: number;
  player_count: number;
  modified: boolean;
  added_count: number;
  removed_count: number;
  edited_count?: number;
  live_synced?: boolean | null;
  players: EditorPlayerView[];
}

export interface NewPlayerInput {
  name?: string | null;
  first_name?: string | null;
  last_name?: string | null;
  position?: string | null;
  birth_date?: string | null;
  strength?: number | null;
  market_value?: number | null;
  contract_until?: number | null;
  attributes?: PlayerAttributes | Record<string, unknown> | null;
}

export interface EditPlayerInput {
  name?: string | null;
  first_name?: string | null;
  last_name?: string | null;
  position?: string | null;
  birth_date?: string | null;
  market_value?: number | null;
  contract_until?: number | null;
  attributes?: PlayerAttributes | Record<string, unknown> | null;
}

// ─── Historische Turniere (eigenständiger Spielmodus, OpenFootball) ────────────

export type TournamentKind = "world_cup" | "euro";
export type TournamentFormat = "euro16" | "euro24" | "wc32" | "wc48";
export type StageKind =
  | "group"
  | "round_of32"
  | "round_of16"
  | "quarter_final"
  | "semi_final"
  | "third_place"
  | "final";
export type DecisionType = "regular" | "extra_time" | "penalties";

export interface TournamentCatalogEntry {
  id: string;
  kind: TournamentKind;
  year: number;
  name: string;
  host: string;
  format: TournamentFormat;
  format_label: string;
  team_count: number;
  group_count: number;
  source: string;
}

export interface TournamentMatchStats {
  home_chances: number;
  away_chances: number;
  home_duels_pct: number;
  away_duels_pct: number;
  home_yellow: number;
  away_yellow: number;
  home_red: number;
  away_red: number;
}

export type TournamentMatchEventKind =
  | "goal"
  | "yellow_card"
  | "red_card"
  | "substitution"
  | "injury"
  | "penalty_missed";

export interface TournamentMatchEvent {
  minute: number;
  team_code: string;
  kind: TournamentMatchEventKind;
  player_name: string;
  player_key: string;
  image_key?: string | null;
  assist_name?: string | null;
  penalty?: boolean;
  own_goal?: boolean;
  player_in_name?: string | null;
  player_in_key?: string | null;
}

export interface TournamentPlayer {
  player_key: string;
  name: string;
  first_name: string;
  last_name: string;
  position: Position;
  shirt_number: number;
  age: number;
  club: string;
  overall: number;
  attributes: PlayerAttributes;
  image_key?: string | null;
}

export interface TournamentTeamSquad {
  tournament_id: string;
  tournament_name: string;
  year: number;
  team_code: string;
  team_name: string;
  average_overall: number;
  players: TournamentPlayer[];
}

export interface TournamentScorerRow {
  player_key: string;
  player_name: string;
  team_code: string;
  team_name: string;
  position: Position;
  image_key?: string | null;
  goals: number;
  assists: number;
}

export interface TournamentMatch {
  id: number;
  stage: StageKind;
  round_order: number;
  round_label: string;
  group?: string | null;
  bracket_slot?: string | null;
  knockout: boolean;
  home_code: string;
  home_name: string;
  away_code: string;
  away_name: string;
  played: boolean;
  home_goals?: number | null;
  away_goals?: number | null;
  decision?: DecisionType | null;
  penalty_home?: number | null;
  penalty_away?: number | null;
  winner_code?: string | null;
  stats?: TournamentMatchStats | null;
  events?: TournamentMatchEvent[];
  home_lineup?: MatchLineup | null;
  away_lineup?: MatchLineup | null;
}

export interface GroupTableRow {
  rank: number;
  code: string;
  name: string;
  strength: number;
  group: string;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  goals_for: number;
  goals_against: number;
  goal_diff: number;
  points: number;
  qualified: boolean;
  qualification_note?: string | null;
}

export interface GroupTableView {
  group: string;
  rows: GroupTableRow[];
}

export interface RoundSummary {
  round_order: number;
  label: string;
  stage: StageKind;
  total_matches: number;
  played_matches: number;
  complete: boolean;
}

export interface TournamentTeamRef {
  code: string;
  name: string;
}

export interface TournamentView {
  id: string;
  kind: TournamentKind;
  year: number;
  name: string;
  host: string;
  format: TournamentFormat;
  format_label: string;
  source: string;
  current_round: number;
  current_round_label: string;
  group_stage_complete: boolean;
  finished: boolean;
  champion?: TournamentTeamRef | null;
  runner_up?: TournamentTeamRef | null;
  third_place?: TournamentTeamRef | null;
  groups: GroupTableView[];
  best_thirds: GroupTableRow[];
  rounds: RoundSummary[];
  matches: TournamentMatch[];
  top_scorers?: TournamentScorerRow[];
}

export type AchievementCategory =
  | "season"
  | "matchday"
  | "transfer_market"
  | "statistics"
  | "tournaments"
  | "editor"
  | "secret";

export type CardRarity = "common" | "rare" | "epic" | "legend";

export interface AchievementCardView {
  card_id: string;
  card_number: string;
  title: string;
  subtitle: string;
  artwork_path?: string | null;
  reveal_video_path?: string | null;
  reveal_freeze_at_sec?: number | null;
  reveal_zoom_origin?: [number, number] | null;
  flavor_text: string;
}

export interface AchievementStats {
  matches_simulated: number;
  manual_matches_played?: number;
  transfers_completed: number;
  total_transfer_volume_eur?: number;
  seasons_started?: number;
  seasons_completed: number;
  tournaments_completed: number;
  max_goals_in_match: number;
  max_goal_diff_in_match?: number;
  max_transfer_fee_eur: number;
  max_transfer_player_overall?: number;
  editor_actions: number;
  stats_tabs_visited?: string[];
  historical_tournaments_played?: string[];
  historical_wc_completed?: boolean;
  historical_euro_completed?: boolean;
  custom_flags: string[];
}

export interface AchievementOverviewEntry {
  id: string;
  number: number;
  hidden: boolean;
  unlocked: boolean;
  category: AchievementCategory;
  category_label: string;
  rarity: CardRarity;
  rarity_label: string;
  title: string;
  description?: string | null;
  hint?: string | null;
  unlocked_at_iso?: string | null;
  context_note?: string | null;
  card: AchievementCardView;
}

export interface AchievementsOverview {
  schema_version: number;
  unlocked_count: number;
  total_count: number;
  stats: AchievementStats;
  entries: AchievementOverviewEntry[];
}

export interface UnlockedAchievementNotice {
  id: string;
  number: number;
  title: string;
  description: string;
  category: AchievementCategory;
  rarity: CardRarity;
  unlocked_at_iso: string;
  context_note?: string | null;
  card: AchievementCardView;
}

export type AchievementEvent =
  | { type: "season_started"; context_note?: string | null }
  | {
      type: "matches_simulated";
      count: number;
      max_goals_in_match?: number;
      max_goal_diff_in_match?: number;
      context_note?: string | null;
    }
  | { type: "match_submitted"; total_goals: number; goal_diff?: number; context_note?: string | null }
  | { type: "transfer_completed"; fee_eur: number; player_overall?: number; context_note?: string | null }
  | { type: "season_completed"; season_label?: string | null }
  | {
      type: "tournament_match_played";
      total_goals: number;
      tournament_finished?: boolean;
      tournament_id?: string | null;
      tournament_kind?: string | null;
      tournament_name?: string | null;
    }
  | { type: "stats_tab_visited"; tab: string }
  | { type: "editor_action"; action: string }
  | { type: "custom_flag"; key: string; context_note?: string | null };

export interface AchievementRecordResult {
  newly_unlocked: UnlockedAchievementNotice[];
  overview: AchievementsOverview;
}

export interface AuthUser {
  slug: string;
  username: string;
}

export interface AuthStatus {
  authenticated: boolean;
  user: AuthUser | null;
  has_users: boolean;
}
