<script lang="ts">
  import CompLogo from "../lib/CompLogo.svelte";
  import Logo from "../lib/Logo.svelte";
  import TrophyLogo from "../lib/TrophyLogo.svelte";
  import SquadModal from "../lib/SquadModal.svelte";
  import MatchReportModal from "../lib/MatchReportModal.svelte";
  import {
    api,
    type LeagueInfo,
    type Overview,
    type PlayedRoundView,
    type TableRow,
  } from "../lib/api";
  import { metaFor } from "../lib/competitionMeta";
  import { formatDateDMY } from "../lib/format";

  let { overview }: { overview: Overview } = $props();

  let activeLeagueId = $state("");
  let subView = $state<"table" | "results">("table");
  let table = $state<TableRow[]>([]);
  let playedRounds = $state<PlayedRoundView[]>([]);
  let selectedRoundIdx = $state(0);
  let loading = $state(false);
  let error = $state("");
  let squadClub = $state<number | null>(null);
  let reportMatchId = $state<number | null>(null);

  $effect(() => {
    if (
      overview.leagues.length > 0 &&
      !overview.leagues.some((l) => l.id === activeLeagueId)
    ) {
      activeLeagueId = overview.leagues[0].id;
    }
  });

  const activeLeague = $derived<LeagueInfo | null>(
    overview.leagues.find((l) => l.id === activeLeagueId) ?? null,
  );
  const activeRound = $derived(playedRounds[selectedRoundIdx] ?? null);

  $effect(() => {
    const id = activeLeagueId;
    overview.current_matchday;
    overview.season_year;
    if (!id) return;
    loading = true;
    error = "";
    Promise.allSettled([api.table(id), api.playedRounds(id)]).then(
      ([tableRes, roundsRes]) => {
        if (activeLeagueId !== id) return;
        const errs: string[] = [];
        if (tableRes.status === "fulfilled") {
          table = tableRes.value;
        } else {
          errs.push(String(tableRes.reason));
        }
        if (roundsRes.status === "fulfilled") {
          playedRounds = roundsRes.value;
          selectedRoundIdx = Math.max(0, roundsRes.value.length - 1);
        } else {
          playedRounds = [];
          selectedRoundIdx = 0;
        }
        error = errs.join(" · ");
        loading = false;
      },
    );
  });

  const PLAYOFF_SECOND_TIERS = new Set(["championship", "laliga2", "serie-b"]);

  function clSpotCount(id: string): number {
    if (id === "bundesliga" || id === "premier-league" || id === "laliga" || id === "serie-a") return 4;
    if (id === "ligue-1") return 3;
    if (id === "eredivisie" || id === "primeira-liga" || id === "super-lig" || id === "pro-league") return 2;
    return 1;
  }

  function zoneClass(league: LeagueInfo, rank: number, total: number): string {
    if (total < 6) return "";
    if (league.tier === 1) {
      if (rank <= clSpotCount(league.id)) return "zone-cl";
      if (league.id === "bundesliga") {
        if (rank === total - 2) return "zone-rel";
        if (rank >= total - 1) return "zone-dn";
      } else if (rank >= total - 2) {
        return "zone-dn";
      }
      return "";
    }
    if (rank <= 2) return "zone-cl";
    if (league.id === "bundesliga2") {
      if (rank === 3) return "zone-rel";
      if (rank >= total - 1) return "zone-dn";
      return "";
    }
    if (PLAYOFF_SECOND_TIERS.has(league.id)) {
      if (rank >= 3 && rank <= 6) return "zone-rel";
      if (rank >= total - 2) return "zone-dn";
      return "";
    }
    if (rank === 3) return "zone-rel";
    if (rank >= total - 2) return "zone-dn";
    return "";
  }

  function formatDiff(d: number): string {
    return d > 0 ? `+${d}` : String(d);
  }

  function formTitle(res: "W" | "U" | "L"): string {
    if (res === "W") return "Sieg";
    if (res === "U") return "Unentschieden";
    return "Niederlage";
  }
</script>

{#if overview.leagues.length === 0}
  <div class="fs27-tile fs27-tile-bevel mx-auto max-w-md text-center" data-testid="tab-tabellen">
    <div class="fs27-kicker">Tabellen</div>
    <div class="fs27-head justify-center">KEINE LIGEN AKTIV</div>
    <p class="fs27-sub">In dieser Saison wurden ausschließlich Pokalwettbewerbe gewählt.</p>
  </div>
{:else}
  <section class="sf-track-scroll" data-testid="tab-tabellen" aria-label="Ligatabellen">
    <div class="sf-track" data-testid="tabellen-accordion">
      {#each overview.leagues as lg (lg.id)}
        {@const isActive = lg.id === activeLeagueId}
        {@const meta = metaFor(lg.id, "league")}
        <div
          class="sf-slide {isActive ? 'sf-active' : ''}"
          style="--accent: {meta.accent};"
          data-accordion-league={lg.id}
          data-expanded={isActive ? "true" : "false"}>
          {#if !isActive}
            <button
              type="button"
              class="sf-spine"
              aria-label={`${lg.name} aufklappen`}
              aria-expanded="false"
              data-testid={`league-spine-${lg.id}`}
              onclick={() => {
                activeLeagueId = lg.id;
                subView = "table";
              }}>
              <span class="sf-spine-top">
                <span class="sf-spine-stripe" aria-hidden="true"></span>
                <span class="sf-spine-logo" data-testid={`league-spine-logo-${lg.id}`}>
                  <CompLogo id={lg.id} size={24} framed />
                </span>
              </span>
              <span class="sf-spine-title">{lg.name}</span>
              <span class="sf-spine-code">{meta.code}</span>
            </button>
          {:else}
            <div class="sf-body">
              <div class="sf-body-hdr">
                <div class="flex min-w-0 items-center gap-2.5">
                  <CompLogo id={lg.id} size={30} framed />
                  <div class="min-w-0">
                    <div class="fs27-kicker">
                      {lg.country} · Saison {lg.season}
                    </div>
                    <div class="fs27-head truncate" style="margin: 0;">
                      <span class="truncate">{lg.name}</span>
                    </div>
                  </div>
                </div>

                <div class="flex shrink-0 items-center gap-1.5" data-testid="tabellen-header-actions">
                  <TrophyLogo id={lg.id} size={24} title={`${lg.name} Trophäe`} />
                  {#if playedRounds.length > 0}
                    {#if subView === "results"}
                      <button
                        type="button"
                        class="fs27-chip cursor-pointer"
                        onclick={() => (subView = "table")}>
                        ◀ Zur Tabelle
                      </button>
                    {:else}
                      <button
                        type="button"
                        class="fs27-chip cursor-pointer"
                        onclick={() => (subView = "results")}>
                        Ergebnisse
                      </button>
                    {/if}
                  {/if}
                </div>
              </div>

              {#if error}
                <p class="mb-2 border border-nv-error bg-nv-error/15 px-3 py-2 text-xs font-bold text-nv-on-dark">
                  {error}
                </p>
              {/if}

              <div class="sf-scroll">
                {#if subView === "results" && activeRound}
                  <div class="mb-2.5 flex items-center justify-between gap-2">
                    <button
                      type="button"
                      class="fs27-btn-flat min-h-8 px-2.5 py-1 text-[11px]"
                      disabled={selectedRoundIdx <= 0}
                      onclick={() => (selectedRoundIdx = Math.max(0, selectedRoundIdx - 1))}>
                      ◀
                    </button>
                    <span class="fs27-chip fs27-chip-on nv-num">
                      {activeRound.round_label}{#if activeRound.date} · {formatDateDMY(activeRound.date)}{/if}
                    </span>
                    <button
                      type="button"
                      class="fs27-btn-flat min-h-8 px-2.5 py-1 text-[11px]"
                      disabled={selectedRoundIdx >= playedRounds.length - 1}
                      onclick={() =>
                        (selectedRoundIdx = Math.min(playedRounds.length - 1, selectedRoundIdx + 1))}>
                      ▶
                    </button>
                  </div>

                  <div class="results-list">
                    {#each activeRound.matches as m (m.id)}
                      <div class="result-row">
                        <button
                          type="button"
                          class="club-inline justify-end text-right"
                          onclick={() => (squadClub = m.home_id)}>
                          <span class="truncate">{m.home_name}</span>
                          <Logo name={m.home_name} size={16} />
                        </button>
                        <button
                          type="button"
                          class="score-pill nv-num"
                          title="Spielbericht öffnen"
                          onclick={() => (reportMatchId = m.id)}>
                          {m.home_goals}:{m.away_goals}
                        </button>
                        <button
                          type="button"
                          class="club-inline justify-start text-left"
                          onclick={() => (squadClub = m.away_id)}>
                          <Logo name={m.away_name} size={16} />
                          <span class="truncate">{m.away_name}</span>
                        </button>
                      </div>
                    {/each}
                  </div>
                {:else if loading && table.length === 0}
                  <p class="py-6 text-center text-xs text-[#9AA4AE]">Lade Tabelle …</p>
                {:else}
                  <table class="fs27-ctbl tabellen-tbl">
                    <thead>
                      <tr>
                        <th class="r">#</th>
                        <th>Verein</th>
                        <th class="r">Sp</th>
                        <th class="r">S</th>
                        <th class="r">U</th>
                        <th class="r">N</th>
                        <th class="r hidden lg:table-cell">Tore</th>
                        <th class="r">TD</th>
                        <th class="r">Pkt</th>
                        <th class="form-col" data-testid="tabellen-form-header">Form</th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each table as r (r.club_id)}
                        {@const formList = (r.form ?? []).slice(-5)}
                        <tr class="{r.rank === 1 ? 'lead' : ''} {activeLeague ? zoneClass(activeLeague, r.rank, table.length) : ''}">
                          <td class="r text-[#9AA4AE]">{r.rank}</td>
                          <td>
                            <button
                              type="button"
                              class="club-btn"
                              onclick={() => (squadClub = r.club_id)}>
                              <Logo name={r.club_name} size={16} />
                              <span class="truncate">{r.club_name}</span>
                            </button>
                          </td>
                          <td class="r">{r.played}</td>
                          <td class="r">{r.won}</td>
                          <td class="r">{r.drawn}</td>
                          <td class="r">{r.lost}</td>
                          <td class="r hidden lg:table-cell">{r.goals_for}:{r.goals_against}</td>
                          <td class="r {r.goal_diff > 0 ? 'text-[#76B900]' : r.goal_diff < 0 ? 'text-[#9AA4AE]' : ''}">
                            {formatDiff(r.goal_diff)}
                          </td>
                          <td class="r font-extrabold text-[#F4F6F8]">{r.points}</td>
                          <td class="form-col" data-testid="tabellen-form-cell">
                            {#if formList.length === 0}
                              <span class="form-empty" aria-label="Noch keine Spiele">–</span>
                            {:else}
                              <span class="form-strip" aria-label={`Form: ${formList.join(" ")}`}>
                                {#each formList as res, idx (idx)}
                                  <span
                                    class="form-badge form-{res.toLowerCase()}"
                                    data-form={res}
                                    title={formTitle(res)}>
                                    {res}
                                  </span>
                                {/each}
                              </span>
                            {/if}
                          </td>
                        </tr>
                      {/each}
                    </tbody>
                  </table>
                {/if}
              </div>

              {#if subView === "table" && activeLeague}
                <div class="zone-legend">
                  <span><i class="zdot bg-[#76B900]"></i>{activeLeague.tier === 1 ? "CL / Top" : "Aufstieg"}</span>
                  <span><i class="zdot bg-[#D97706]"></i>Relegation / Playoff</span>
                  <span><i class="zdot bg-[#DC2626]"></i>Abstieg</span>
                  <span class="ml-auto hidden sm:inline text-[#8B96A2]">Verein anklicken → Kader</span>
                </div>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    </div>
  </section>
{/if}

{#if squadClub !== null}
  <SquadModal clubId={squadClub} onclose={() => (squadClub = null)} />
{/if}

{#if reportMatchId !== null}
  <MatchReportModal matchId={reportMatchId} onclose={() => (reportMatchId = null)} />
{/if}

<style>
  .club-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    max-width: 190px;
    background: transparent;
    border: 0;
    padding: 2px 0;
    color: inherit;
    font: inherit;
    font-weight: 700;
    cursor: pointer;
    text-align: left;
  }

  .club-btn:hover {
    color: #76b900;
  }

  .tabellen-tbl th.form-col,
  .tabellen-tbl td.form-col {
    text-align: right;
    padding-left: 8px;
    white-space: nowrap;
  }

  .form-strip {
    display: inline-flex;
    align-items: center;
    justify-content: flex-end;
    gap: 2px;
    vertical-align: middle;
  }

  .form-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 17px;
    height: 17px;
    border-radius: 2px;
    font-size: 9.5px;
    font-weight: 900;
    line-height: 1;
    letter-spacing: 0;
    user-select: none;
  }

  .form-w {
    background: #76b900;
    color: #0b0d0f;
  }

  .form-u {
    background: #6b7280;
    color: #f4f6f8;
  }

  .form-l {
    background: #ef4444;
    color: #ffffff;
  }

  .form-empty {
    color: #6b7280;
    font-weight: 700;
  }

  @media (max-width: 900px) {
    .club-btn {
      max-width: 138px;
    }
    .tabellen-tbl thead th,
    .tabellen-tbl tbody td {
      padding-left: 4px;
      padding-right: 4px;
    }
    .form-badge {
      width: 16px;
      height: 16px;
      font-size: 9px;
    }
  }

  .zone-legend {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 12px;
    padding-top: 7px;
    margin-top: 6px;
    border-top: 1px solid #2b333b;
    font-size: 10px;
    color: #9aa4ae;
    flex-shrink: 0;
  }

  .zone-legend span {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .zdot {
    display: inline-block;
    width: 8px;
    height: 8px;
  }

  .results-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .result-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 54px minmax(0, 1fr);
    align-items: center;
    gap: 8px;
    padding: 5px 8px;
    background: #12161b;
    border: 1px solid #2b333b;
    font-size: 11.5px;
  }

  .club-inline {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    background: transparent;
    border: 0;
    color: #e3e8ee;
    font-weight: 700;
    cursor: pointer;
  }

  .club-inline:hover {
    color: #76b900;
  }

  .score-pill {
    padding: 3px 6px;
    background: #1c2127;
    border: 1px solid #76b900;
    color: #76b900;
    font-weight: 800;
    font-size: 11.5px;
    cursor: pointer;
  }
</style>
