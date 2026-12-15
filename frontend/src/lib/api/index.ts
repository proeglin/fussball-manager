import { transport } from "./transport";
import type * as T from "./types";

export * from "./types";
export { backendName } from "./transport";

const call = <R>(cmd: string, args: Record<string, unknown> = {}) => transport(cmd, args) as Promise<R>;

/** Einzige Schnittstelle des Frontends zum Rust-Kern. */
export const api = {
  overview: () => call<T.Overview>("overview"),
  catalog: () => call<T.CatalogEntry[]>("catalog"),
  newGame: (seed?: number, selection?: T.Selection) =>
    call<T.Overview>("new_game", { seed, leagues: selection?.leagues, competitions: selection?.competitions }),
  competition: (id: string) => call<T.CompetitionView>("competition", { id }),
  lastResults: (id: string) => call<T.MatchView[]>("last_results", { id }),
  table: (league_id: string) => call<T.TableRow[]>("table", { league_id }),
  scorers: (league_id: string, limit = 10) => call<T.ScorerRow[]>("scorers", { league_id, limit }),
  matchday: (league_id?: string, matchday?: number) => call<T.MatchView[]>("matchday", { league_id, matchday }),
  squad: (club_id: number) => call<T.Squad>("squad", { club_id }),
  submitMatch: (match_id: number, events: T.MatchEvent[], winner_id?: number) =>
    call<{ home_goals: number; away_goals: number }>("submit_match", { match_id, events, winner_id }),
  finishMatchday: () => call<T.FinishSummary>("finish_matchday"),
  marketSearch: (filter: T.MarketFilter) => call<T.MarketEntry[]>("market_search", { ...filter }),
  transfer: (player_id: number, to_club_id: number, fee?: number) =>
    call<T.TransferRecord>("transfer", { player_id, to_club_id, fee }),
  transfers: () => call<T.TransferRecord[]>("transfers"),
  exportState: () => call<string>("export_state"),
  importState: (json: string) => call<T.Overview>("import_state", { json }),
};
