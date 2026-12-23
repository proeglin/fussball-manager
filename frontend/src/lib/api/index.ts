import { transport } from "./transport";
import type * as T from "./types";

export * from "./types";
export { backendName, isTauri } from "./transport";
export { authApi } from "../auth";

const call = <R>(cmd: string, args: Record<string, unknown> = {}) => transport(cmd, args) as Promise<R>;

/** Einzige Schnittstelle des Frontends zum Rust-Kern. */
export const api = {
  overview: () => call<T.Overview>("overview"),
  catalog: () => call<T.CatalogEntry[]>("catalog"),
  newGame: (seed?: number, selection?: T.Selection) =>
    call<T.Overview>("new_game", { seed, leagues: selection?.leagues, competitions: selection?.competitions }),
  competition: (id: string) => call<T.CompetitionView>("competition", { id }),
  lastResults: (id: string) => call<T.MatchView[]>("last_results", { id }),
  playedRounds: (id: string) => call<T.PlayedRoundView[]>("played_rounds", { id }),
  table: (league_id: string, max_matchday?: number) =>
    call<T.TableRow[]>("table", { league_id, max_matchday }),
  scorers: (league_id: string, limit = 10) => call<T.ScorerRow[]>("scorers", { league_id, limit }),
  statsCenter: (competition_id?: string) => call<T.StatsCenterView>("stats_center", { competition_id }),
  matchday: (league_id?: string, matchday?: number) => call<T.MatchView[]>("matchday", { league_id, matchday }),
  squad: (club_id: number) => call<T.Squad>("squad", { club_id }),
  matchReport: (match_id: number) => call<T.MatchReportView>("match_report", { match_id }),
  matchLineupOptions: (match_id: number) => call<T.MatchLineupOptions>("match_lineup_options", { match_id }),
  setMatchLineup: (match_id: number, side: "home" | "away", formation: T.Formation, starter_ids: number[]) =>
    call<T.MatchLineupOptions>("set_match_lineup", { match_id, side, formation, starter_ids }),
  clearMatchLineup: (match_id: number, side: "home" | "away") =>
    call<T.MatchLineupOptions>("clear_match_lineup", { match_id, side }),
  submitMatch: (match_id: number, events: T.MatchEvent[], winner_id?: number) =>
    call<{ home_goals: number; away_goals: number }>("submit_match", { match_id, events, winner_id }),
  finishMatchday: () => call<T.FinishSummary>("finish_matchday"),
  stepResults: (step?: number) => call<T.StepResultsView>("step_results", { step }),
  seasonSummary: () => call<T.SeasonSummary>("season_summary"),
  seasonHistory: () => call<T.SeasonSummary[]>("season_history"),
  developmentReport: () => call<T.DevelopmentReport | null>("development_report"),
  advanceSeason: () => call<T.AdvanceSeasonResult>("advance_season"),
  marketSearch: (filter: T.MarketFilter) => call<T.MarketEntry[]>("market_search", { ...filter }),
  transfer: (player_id: number, to_club_id: number, fee?: number) =>
    call<T.TransferRecord>("transfer", { player_id, to_club_id, fee }),
  transfers: () => call<T.TransferRecord[]>("transfers"),
  exportState: () => call<string>("export_state"),
  importState: (json: string) => call<T.Overview>("import_state", { json }),
  exportSaveJson: (name?: string, saved_at?: string) =>
    call<string>("export_save_json", { name, saved_at: saved_at ?? new Date().toISOString() }),
  importSaveJson: (json: string) => call<T.Overview>("import_save_json", { json }),
  saveMeta: () => call<T.SaveMeta>("save_meta"),
  editorListClubs: (query?: string, league?: string) =>
    call<T.EditorClubSummary[]>("editor_list_clubs", { query, league }),
  editorGetClub: (club_name: string) => call<T.EditorClubDetail>("editor_get_club", { club_name }),
  editorAddPlayer: (club_name: string, input: T.NewPlayerInput) =>
    call<T.EditorClubDetail>("editor_add_player", { club_name, ...input }),
  editorEditPlayer: (club_name: string, player_key: string, input: T.EditPlayerInput) =>
    call<T.EditorClubDetail>("editor_edit_player", { club_name, player_key, ...input }),
  editorRemovePlayer: (club_name: string, player_key: string) =>
    call<T.EditorClubDetail>("editor_remove_player", { club_name, player_key }),
  editorResetClub: (club_name: string) => call<T.EditorClubDetail>("editor_reset_club", { club_name }),
  editorResetAll: () => call<{ ok: boolean }>("editor_reset_all"),
  exportCustomDb: () => call<string>("export_custom_db"),
  importCustomDb: (json: string) => call<{ ok: boolean; modified_clubs: number }>("import_custom_db", { json }),
  tournamentList: () => call<T.TournamentCatalogEntry[]>("tournament_list"),
  tournamentStart: (id: string, seed?: number) => call<T.TournamentView>("tournament_start", { id, seed }),
  tournamentState: () => call<T.TournamentView | null>("tournament_state"),
  tournamentSetResult: (
    match_id: number,
    home_goals: number,
    away_goals: number,
    penalty_winner?: string | null,
  ) =>
    call<T.TournamentView>("tournament_set_result", {
      match_id,
      home_goals,
      away_goals,
      penalty_winner: penalty_winner ?? undefined,
    }),
  tournamentSubmitMatch: (match_id: number, events: T.MatchEvent[], winner_id?: number) =>
    call<T.TournamentView>("tournament_submit_match", { match_id, events, winner_id }),
  tournamentMatchLineupOptions: (match_id: number) =>
    call<T.MatchLineupOptions>("tournament_match_lineup_options", { match_id }),
  tournamentSetLineup: (
    match_id: number,
    side: "home" | "away",
    formation: T.Formation,
    starter_ids: number[],
  ) => call<T.MatchLineupOptions>("tournament_set_lineup", { match_id, side, formation, starter_ids }),
  tournamentClearLineup: (match_id: number, side: "home" | "away") =>
    call<T.MatchLineupOptions>("tournament_clear_lineup", { match_id, side }),
  tournamentSimulateMatch: (match_id: number) => call<T.TournamentView>("tournament_simulate_match", { match_id }),
  tournamentSimulateRound: (round?: number) => call<T.TournamentView>("tournament_simulate_round", { round }),
  tournamentExportJson: () => call<string>("tournament_export_json"),
  tournamentImportJson: (json: string) => call<T.TournamentView>("tournament_import_json", { json }),
  tournamentTeamSquad: (tournament_id: string, team_code?: string, team_name?: string) =>
    call<T.TournamentTeamSquad>("tournament_team_squad", { tournament_id, team_code, team_name }),
  achievementsOverview: () => call<T.AchievementsOverview>("achievements_overview"),
  achievementsRecordEvent: (event: T.AchievementEvent, now_iso?: string) =>
    call<T.AchievementRecordResult>("achievements_record_event", {
      event,
      now_iso: now_iso ?? new Date().toISOString(),
    }),
  achievementsConsumeNotices: () => call<T.UnlockedAchievementNotice[]>("achievements_consume_notices"),
  achievementsReset: () => call<{ ok: boolean; overview: T.AchievementsOverview }>("achievements_reset"),
  achievementsExportProfile: () => call<string>("achievements_export_profile"),
  achievementsImportProfile: (json: string) =>
    call<T.AchievementsOverview>("achievements_import_profile", { json }),
};
