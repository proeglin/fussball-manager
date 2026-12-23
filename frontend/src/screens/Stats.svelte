<script lang="ts">
  import SquadModal from "../lib/SquadModal.svelte";
  import MatchReportModal from "../lib/MatchReportModal.svelte";
  import Logo from "../lib/Logo.svelte";
  import CompLogo from "../lib/CompLogo.svelte";
  import TrophyLogo from "../lib/TrophyLogo.svelte";
  import PlayerAvatar from "../lib/PlayerAvatar.svelte";
  import {
    api,
    type DevelopmentReport,
    type Overview,
    type PlayerStatRow,
    type SeasonSummary,
    type StatsCenterView,
    type TeamStatRow,
  } from "../lib/api";
  import { suspensionReasonLabel } from "../lib/availability";
  import { sortCups } from "../lib/competitionMeta";
  import { positionBadgeClass, positionLabel } from "../lib/positions";

  let {
    overview,
    onachievements,
    onstatsvisit,
    onopendevelopment,
  }: {
    overview: Overview;
    onachievements?: () => void;
    onstatsvisit?: (tab: string) => void;
    onopendevelopment?: () => void;
  } = $props();

  const reportedTabs = new Set<string>();
  function markTabVisited(tabId: string) {
    if (reportedTabs.has(tabId)) return;
    reportedTabs.add(tabId);
    onstatsvisit?.(tabId);
  }

  type Rubric =
    | "scorers"
    | "goals"
    | "assists"
    | "duels"
    | "cards"
    | "development"
    | "teams"
    | "history";

  type TeamSortKey =
    | "club_name"
    | "matches_played"
    | "goals_for"
    | "avg_chances_for"
    | "conversion_pct"
    | "duel_win_pct"
    | "yellow_cards"
    | "red_cards"
    | "fairplay_points";

  const compOptions = $derived([
    ...overview.leagues.map((l) => ({ id: l.id, name: l.name, cup: false })),
    ...sortCups(
      overview.competitions,
      (c) => c.id,
      (c) => c.name,
    ).map((c) => ({ id: c.id, name: c.name, cup: true })),
  ]);

  let selectedComp = $state<string>("all");
  let rubric = $state<Rubric>("goals");
  let search = $state("");
  let displayLimit = $state(40);
  let teamSortKey = $state<TeamSortKey>("goals_for");
  let teamSortAsc = $state(false);

  let data = $state<StatsCenterView | null>(null);
  let devReport = $state<DevelopmentReport | null>(null);
  let seasonHistory = $state<SeasonSummary[]>([]);
  let loading = $state(false);
  let error = $state("");
  let squadClub = $state<number | null>(null);
  let reportMatchId = $state<number | null>(null);

  $effect(() => {
    if (selectedComp !== "all" && !compOptions.some((o) => o.id === selectedComp)) {
      selectedComp = "all";
    }
  });

  $effect(() => {
    const compId = selectedComp;
    overview.current_matchday;
    overview.season_year;
    loading = true;
    error = "";
    api
      .statsCenter(compId)
      .then((res) => {
        if (selectedComp === compId) {
          data = res;
          onachievements?.();
        }
      })
      .catch((e) => {
        error = String(e);
      })
      .finally(() => {
        if (selectedComp === compId) loading = false;
      });
  });

  $effect(() => {
    overview.last_development_report?.id;
    overview.season_year;
    api
      .developmentReport()
      .then((rep) => {
        devReport = rep;
      })
      .catch(() => {
        devReport = null;
      });
  });

  $effect(() => {
    overview.season_history_count;
    overview.season_year;
    api
      .seasonHistory()
      .then((hist) => {
        seasonHistory = [...hist].reverse();
        if (seasonHistory.length === 0 && rubric === "history") {
          rubric = "goals";
        }
      })
      .catch(() => {
        seasonHistory = [];
      });
  });

  $effect(() => {
    if (!data) return;
    if (rubric !== "development") {
      markTabVisited(rubric);
    }
  });

  const rubricTabs = $derived.by((): [Rubric, string][] => {
    const list: [Rubric, string][] = [
      ["goals", "Tore"],
      ["assists", "Vorlagen"],
      ["scorers", "Scorer"],
      ["duels", "Zweikämpfe"],
      ["cards", "Karten"],
      ["development", "Entwicklung"],
      ["teams", "Teams & Fairplay"],
    ];
    if (seasonHistory.length > 0) {
      list.push(["history", `Chronik (${seasonHistory.length})`]);
    }
    return list;
  });

  const isPlayerRubric = $derived(
    rubric === "scorers" ||
      rubric === "goals" ||
      rubric === "assists" ||
      rubric === "duels" ||
      rubric === "cards",
  );

  const rawPlayers = $derived.by((): PlayerStatRow[] => {
    if (!data) return [];
    switch (rubric) {
      case "scorers":
        return data.scorers;
      case "goals":
        return data.goals;
      case "assists":
        return data.assists;
      case "duels":
        return data.duels;
      case "cards":
        return data.cards;
      default:
        return [];
    }
  });

  const filteredPlayers = $derived.by((): PlayerStatRow[] => {
    const q = search.trim().toLowerCase();
    if (!q) return rawPlayers;
    return rawPlayers.filter(
      (p) => p.player_name.toLowerCase().includes(q) || p.club_name.toLowerCase().includes(q),
    );
  });

  const visiblePlayers = $derived(filteredPlayers.slice(0, displayLimit));

  const devRows = $derived.by(() => {
    if (!devReport) return [];
    const base =
      devReport.entries.length > 0
        ? devReport.entries
        : [...devReport.top_risers, ...devReport.top_fallers];
    const q = search.trim().toLowerCase();
    const filtered = q
      ? base.filter(
          (e) =>
            e.player_name.toLowerCase().includes(q) ||
            e.club_name.toLowerCase().includes(q) ||
            e.league_name.toLowerCase().includes(q),
        )
      : base;
    return filtered.slice(0, 50);
  });

  const sortedTeams = $derived.by((): TeamStatRow[] => {
    if (!data) return [];
    const list = [...data.teams];
    const dir = teamSortAsc ? 1 : -1;
    list.sort((a, b) => {
      let cmp = 0;
      switch (teamSortKey) {
        case "club_name":
          cmp = a.club_name.localeCompare(b.club_name, "de");
          break;
        case "matches_played":
          cmp = a.matches_played - b.matches_played;
          break;
        case "goals_for":
          cmp = a.goals_for - b.goals_for || b.goals_against - a.goals_against;
          break;
        case "avg_chances_for":
          cmp = a.avg_chances_for - b.avg_chances_for || a.chances_for - b.chances_for;
          break;
        case "conversion_pct":
          cmp = a.conversion_pct - b.conversion_pct;
          break;
        case "duel_win_pct":
          cmp = a.duel_win_pct - b.duel_win_pct;
          break;
        case "yellow_cards":
          cmp = a.yellow_cards - b.yellow_cards;
          break;
        case "red_cards":
          cmp = a.red_cards - b.red_cards;
          break;
        case "fairplay_points":
          cmp = a.fairplay_points - b.fairplay_points;
          break;
      }
      return cmp !== 0 ? cmp * dir : a.club_name.localeCompare(b.club_name, "de");
    });
    return list;
  });

  function toggleTeamSort(key: TeamSortKey) {
    if (teamSortKey === key) {
      teamSortAsc = !teamSortAsc;
    } else {
      teamSortKey = key;
      teamSortAsc = key === "club_name" || key === "fairplay_points";
    }
  }

  function fmtDec(v: number, digits = 1): string {
    if (!Number.isFinite(v)) return (0).toFixed(digits).replace(".", ",");
    return v.toFixed(digits).replace(".", ",");
  }

  function playerSuspensionBadge(p: PlayerStatRow): string | null {
    const s = p.suspension;
    if (!s || s.matches_remaining <= 0) return null;
    const reason = suspensionReasonLabel(s.reason, p.league_yellow_cards);
    return `Gesp. ${s.matches_remaining} (${reason})`;
  }
</script>

{#snippet clubBtn(id: number, name: string)}
  <button
    type="button"
    class="st-club-btn"
    onclick={() => (squadClub = id)}>
    <Logo {name} size={15} />
    <span class="truncate">{name}</span>
  </button>
{/snippet}

{#snippet teamSortTh(key: TeamSortKey, label: string, numeric = true)}
  <th class={numeric ? "r" : ""}>
    <button
      type="button"
      class="st-sort-btn {numeric ? 'is-num' : ''} {teamSortKey === key ? 'is-on' : ''}"
      onclick={() => toggleTeamSort(key)}>
      <span>{label}</span>
      {#if teamSortKey === key}
        <span aria-hidden="true">{teamSortAsc ? "▲" : "▼"}</span>
      {/if}
    </button>
  </th>
{/snippet}

<section class="stat-wrap" data-testid="tab-statistiken" aria-label="Statistiken">
  <!-- OBEN: Kompakte Rubrik-Tabs -->
  <div class="stat-tabs" role="tablist" aria-label="Statistik-Rubriken" data-testid="stats-rubric-tabs">
    {#each rubricTabs as [id, label]}
      <button
        type="button"
        role="tab"
        aria-selected={rubric === id}
        data-stats-rubric={id}
        class="fs27-pill {rubric === id ? 'fs27-pill-active' : ''}"
        onclick={() => {
          rubric = id;
          displayLimit = 40;
        }}>
        {label}
      </button>
    {/each}
  </div>

  <!-- DARUNTER: Zentriertes, kompaktes Flat-Statistikfenster -->
  <div class="fs27-tile fs27-tile-bevel">
    <div class="st-toolbar">
      <div class="min-w-0">
        <div class="fs27-head" style="margin: 0; font-size: 14.5px;">
          <span>
            {#if rubric === "goals"}TORJÄGER
            {:else if rubric === "assists"}VORLAGENGEBER
            {:else if rubric === "scorers"}TOP-SCORER
            {:else if rubric === "duels"}ZWEIKÄMPFE
            {:else if rubric === "cards"}KARTEN &amp; DISZIPLIN
            {:else if rubric === "development"}SPIELERWERT-ENTWICKLUNG
            {:else if rubric === "teams"}TEAM-STATISTIKEN &amp; FAIRPLAY
            {:else}SAISON-CHRONIK{/if}
          </span>
        </div>
        {#if data}
          <div class="st-kpi-line nv-num">
            <span>{data.summary.matches_played} Spiele</span>
            <span>·</span>
            <span class="text-[#76B900]">{data.summary.total_goals} Tore (Ø {fmtDec(data.summary.avg_goals_per_match, 2)})</span>
            <span>·</span>
            <span>{data.summary.total_yellow_cards}G / {data.summary.total_red_cards}R</span>
            {#if data.summary.highest_scoring_match}
              {@const hm = data.summary.highest_scoring_match}
              <span>·</span>
              <button
                type="button"
                class="cursor-pointer border-0 bg-transparent p-0 font-bold text-[#76B900] hover:underline"
                onclick={() => (reportMatchId = hm.match_id)}>
                Top: {hm.home_name} {hm.home_goals}:{hm.away_goals} {hm.away_name}
              </button>
            {/if}
          </div>
        {/if}
      </div>

      <div class="st-controls">
        {#if rubric !== "history" && rubric !== "development"}
          <select
            class="st-select"
            aria-label="Wettbewerb filtern"
            bind:value={selectedComp}
            onchange={() => (displayLimit = 40)}>
            <option value="all">Alle Wettbewerbe</option>
            {#each compOptions as o}
              <option value={o.id}>{o.name}</option>
            {/each}
          </select>
        {/if}

        {#if isPlayerRubric || rubric === "development"}
          <input
            type="search"
            class="st-search"
            placeholder="Spieler / Verein …"
            aria-label="Spieler oder Verein suchen"
            bind:value={search}
            oninput={() => (displayLimit = 40)} />
        {/if}

        {#if rubric === "development" && onopendevelopment && overview.last_development_report}
          <button
            type="button"
            class="fs27-chip fs27-chip-on cursor-pointer"
            data-testid="stats-open-dev-report-btn"
            onclick={onopendevelopment}>
            Vollbericht ▶
          </button>
        {/if}
      </div>
    </div>

    {#if error}
      <p class="mb-2 border border-nv-error bg-nv-error/15 px-3 py-2 text-xs font-bold text-white">{error}</p>
    {/if}

    <div class="st-scroll scroll-y scroll-x">
      {#if rubric === "development"}
        {#if devReport && devRows.length > 0}
          <table class="fs27-ctbl">
            <thead>
              <tr>
                <th>Spieler</th>
                <th>Pos</th>
                <th>Verein</th>
                <th class="r">Alt → Neu</th>
                <th class="r">Delta</th>
              </tr>
            </thead>
            <tbody>
              {#each devRows as e (e.player_id)}
                <tr class={e.delta >= 2 ? "lead" : ""}>
                  <td class="font-bold text-[#F4F6F8]">{e.player_name}</td>
                  <td>
                    <span class="nv-badge px-1.5 py-0.5 text-[10px] {positionBadgeClass(e.position)}">
                      {e.position}
                    </span>
                  </td>
                  <td>{@render clubBtn(e.club_id, e.club_name)}</td>
                  <td class="r">{e.old_overall} → {e.new_overall}</td>
                  <td class="r font-extrabold {e.delta > 0 ? 'text-[#76B900]' : e.delta < 0 ? 'text-[#EF4444]' : 'text-[#9AA4AE]'}">
                    {e.delta > 0 ? `▲ +${e.delta}` : e.delta < 0 ? `▼ ${e.delta}` : "0"}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        {:else}
          <p class="py-8 text-center text-xs text-[#9AA4AE]">
            Noch kein Spielerwert-Entwicklungsbericht vorhanden. Das erste Werte-Update erfolgt automatisch zur Winterpause.
          </p>
        {/if}
      {:else if rubric === "history"}
        <div class="space-y-3">
          {#each seasonHistory as hist (hist.season_year)}
            <div class="border border-[#2B333B] bg-[#12161B] p-3">
              <div class="mb-2 flex items-center justify-between gap-2 border-b border-[#2B333B] pb-1.5">
                <span class="fs27-chip fs27-chip-on">Saison {hist.season_label}</span>
                {#if hist.rollover_report}
                  <span class="nv-num text-[11px] text-[#9AA4AE]">
                    {hist.rollover_report.retired_players} Karriereenden · {hist.rollover_report.youth_players_added} Jugendspieler
                  </span>
                {/if}
              </div>
              <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                {#each hist.leagues as lg (lg.league_id)}
                  <div class="flex items-center justify-between gap-2 border border-[#232A31] bg-[#161B21] px-2.5 py-2 text-xs">
                    <div class="flex min-w-0 items-center gap-2">
                      <CompLogo id={lg.league_id} size={18} framed />
                      <div class="min-w-0">
                        <div class="truncate text-[10px] uppercase text-[#9AA4AE]">{lg.league_name}</div>
                        <div class="truncate font-bold text-[#F4F6F8]">{lg.champion.club_name}</div>
                      </div>
                    </div>
                    <div class="flex shrink-0 items-center gap-1.5">
                      <TrophyLogo id={lg.league_id} size={20} />
                      <span class="nv-num font-extrabold text-[#76B900]">{lg.champion_points} Pkt</span>
                    </div>
                  </div>
                {/each}
              </div>
            </div>
          {/each}
        </div>
      {:else if !data && loading}
        <p class="py-8 text-center text-xs text-[#9AA4AE]">Lade Statistiken …</p>
      {:else if data && data.summary.matches_played === 0}
        <p class="py-8 text-center text-xs text-[#9AA4AE]">
          Noch keine Spiele in {data.competition_name} absolviert. Simuliere den ersten Spieltag im Tab „Spieltag“.
        </p>
      {:else if rubric === "teams"}
        <table class="fs27-ctbl">
          <thead>
            <tr>
              <th class="r">#</th>
              {@render teamSortTh("club_name", "Verein", false)}
              {@render teamSortTh("matches_played", "Sp")}
              {@render teamSortTh("goals_for", "Tore")}
              {@render teamSortTh("avg_chances_for", "Ø Ch.")}
              {@render teamSortTh("conversion_pct", "Verw.")}
              {@render teamSortTh("duel_win_pct", "ZK %")}
              {@render teamSortTh("yellow_cards", "G")}
              {@render teamSortTh("red_cards", "R")}
              {@render teamSortTh("fairplay_points", "FP")}
            </tr>
          </thead>
          <tbody>
            {#each sortedTeams as t, idx (t.club_id)}
              <tr class={idx === 0 ? "lead" : ""}>
                <td class="r text-[#9AA4AE]">{idx + 1}</td>
                <td>{@render clubBtn(t.club_id, t.club_name)}</td>
                <td class="r">{t.matches_played}</td>
                <td class="r font-bold">{t.goals_for}:{t.goals_against}</td>
                <td class="r">{fmtDec(t.avg_chances_for, 1)}</td>
                <td class="r text-[#76B900]">{fmtDec(t.conversion_pct, 1)} %</td>
                <td class="r">{fmtDec(t.duel_win_pct, 1)} %</td>
                <td class="r text-[#F59E0B]">{t.yellow_cards}</td>
                <td class="r {t.red_cards > 0 ? 'font-bold text-[#EF4444]' : 'text-[#9AA4AE]'}">{t.red_cards}</td>
                <td class="r font-extrabold">{t.fairplay_points}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <!-- Spieler-Rubriken -->
        <table class="fs27-ctbl">
          <thead>
            <tr>
              <th class="r">#</th>
              <th>Spieler</th>
              <th>Pos</th>
              <th>Verein</th>
              <th class="r">Sp</th>
              {#if rubric === "goals"}
                <th class="r">Tore</th>
                <th class="r">Elfm.</th>
                <th class="r">Vorl.</th>
              {:else if rubric === "assists"}
                <th class="r">Vorl.</th>
                <th class="r">Tore</th>
                <th class="r">Scorer</th>
              {:else if rubric === "scorers"}
                <th class="r">Tore</th>
                <th class="r">Vorl.</th>
                <th class="r">Scorer</th>
              {:else if rubric === "duels"}
                <th class="r">Gew./Ges.</th>
                <th class="r">Quote</th>
              {:else}
                <th class="r">Gelb</th>
                <th class="r">Rot</th>
                <th class="r">Pkt</th>
              {/if}
            </tr>
          </thead>
          <tbody>
            {#each visiblePlayers as p, idx (p.player_id)}
              {@const susp = playerSuspensionBadge(p)}
              <tr class={idx === 0 ? "lead" : ""}>
                <td class="r text-[#9AA4AE]">{idx + 1}</td>
                <td>
                  <div class="flex items-center gap-2">
                    <PlayerAvatar apiId={p.api_id} name={p.player_name} size={24} />
                    <div class="min-w-0">
                      <span class="block max-w-[160px] truncate font-bold text-[#F4F6F8]">{p.player_name}</span>
                      {#if susp}
                        <span class="text-[9.5px] font-bold text-[#EF4444]">{susp}</span>
                      {/if}
                    </div>
                  </div>
                </td>
                <td>
                  <span
                    class="nv-badge px-1.5 py-0.5 text-[10px] {positionBadgeClass(p.position)}"
                    title={positionLabel(p.position)}>
                    {p.position}
                  </span>
                </td>
                <td>{@render clubBtn(p.club_id, p.club_name)}</td>
                <td class="r text-[#9AA4AE]">{p.appearances}</td>
                {#if rubric === "goals"}
                  <td class="r font-extrabold text-[#76B900]">{p.goals}</td>
                  <td class="r text-[#9AA4AE]">{p.penalties}</td>
                  <td class="r">{p.assists}</td>
                {:else if rubric === "assists"}
                  <td class="r font-extrabold text-[#76B900]">{p.assists}</td>
                  <td class="r">{p.goals}</td>
                  <td class="r font-bold">{p.scorer_points}</td>
                {:else if rubric === "scorers"}
                  <td class="r">{p.goals}</td>
                  <td class="r">{p.assists}</td>
                  <td class="r font-extrabold text-[#76B900]">{p.scorer_points}</td>
                {:else if rubric === "duels"}
                  <td class="r text-[#9AA4AE]">{p.duels_won}/{p.duels_total}</td>
                  <td class="r font-extrabold text-[#76B900]">{fmtDec(p.duel_win_pct, 1)} %</td>
                {:else}
                  <td class="r text-[#F59E0B]">{p.yellow_cards}</td>
                  <td class="r {p.red_cards > 0 ? 'font-bold text-[#EF4444]' : 'text-[#9AA4AE]'}">{p.red_cards}</td>
                  <td class="r font-extrabold text-[#76B900]">{p.card_points}</td>
                {/if}
              </tr>
            {:else}
              <tr>
                <td colspan="8" class="py-6 text-center text-xs text-[#9AA4AE]">
                  Keine passenden Einträge gefunden.
                </td>
              </tr>
            {/each}
          </tbody>
        </table>

        {#if filteredPlayers.length > visiblePlayers.length}
          <div class="mt-2.5 flex items-center justify-between text-xs text-[#9AA4AE]">
            <span class="nv-num">Zeige {visiblePlayers.length} von {filteredPlayers.length}</span>
            <button
              type="button"
              class="fs27-btn-flat min-h-8 px-3 py-1 text-[10.5px]"
              onclick={() => (displayLimit += 40)}>
              Weitere 40 laden
            </button>
          </div>
        {/if}
      {/if}
    </div>
  </div>
</section>

{#if squadClub !== null}
  <SquadModal clubId={squadClub} onclose={() => (squadClub = null)} />
{/if}

{#if reportMatchId !== null}
  <MatchReportModal matchId={reportMatchId} onclose={() => (reportMatchId = null)} />
{/if}

<style>
  .stat-wrap {
    width: 100%;
    max-width: 860px;
    margin: 0 auto;
  }

  .stat-tabs {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 6px;
    margin-bottom: 12px;
  }

  .st-toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding-bottom: 10px;
    margin-bottom: 10px;
    border-bottom: 1px solid #2b333b;
  }

  .st-kpi-line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    margin-top: 3px;
    font-size: 11px;
    color: #9aa4ae;
  }

  .st-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  .st-select,
  .st-search {
    min-height: 34px;
    padding: 4px 8px;
    background: #101418;
    border: 1px solid #2b333b;
    color: #f4f6f8;
    font-size: 11.5px;
  }

  .st-search {
    width: 165px;
  }

  .st-select:focus,
  .st-search:focus {
    border-color: #76b900;
    outline: none;
  }

  .st-scroll {
    max-height: min(390px, calc(100dvh - 300px));
    min-height: 210px;
  }

  .st-club-btn {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 150px;
    background: transparent;
    border: 0;
    padding: 0;
    color: #cfd6dd;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
    text-align: left;
  }

  .st-club-btn:hover {
    color: #76b900;
  }

  .st-sort-btn {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    background: transparent;
    border: 0;
    padding: 0;
    color: #9aa4ae;
    font: inherit;
    cursor: pointer;
  }

  .st-sort-btn.is-num {
    margin-left: auto;
    justify-content: flex-end;
  }

  .st-sort-btn.is-on,
  .st-sort-btn:hover {
    color: #76b900;
  }
</style>
