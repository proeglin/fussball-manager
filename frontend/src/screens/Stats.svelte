<script lang="ts">
  import SquadModal from "../lib/SquadModal.svelte";
  import MatchReportModal from "../lib/MatchReportModal.svelte";
  import Logo from "../lib/Logo.svelte";
  import CompLogo from "../lib/CompLogo.svelte";
  import PlayerAvatar from "../lib/PlayerAvatar.svelte";
  import {
    api,
    type Overview,
    type PlayerStatRow,
    type Position,
    type PositionFilter,
    type PositionGroupFilter,
    type SeasonSummary,
    type StatsCenterView,
    type TeamStatRow,
  } from "../lib/api";
  import { suspensionReasonLabel } from "../lib/availability";
  import {
    ALL_POSITIONS,
    positionBadgeClass,
    positionLabel,
    positionMatchesFilter,
  } from "../lib/positions";

  let { overview }: { overview: Overview } = $props();

  type ViewMode = "players" | "teams" | "history";
  type PlayerCategory = "scorers" | "goals" | "assists" | "duels" | "cards";
  type PosFilter = "ALL" | PositionFilter;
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
    ...overview.leagues.map((l) => ({ id: l.id, name: l.name, sub: l.country, cup: false })),
    ...overview.competitions.map((c) => ({ id: c.id, name: c.name, sub: "Pokal", cup: true })),
  ]);

  let selectedComp = $state<string>("all");
  let viewMode = $state<ViewMode>("players");
  let category = $state<PlayerCategory>("scorers");
  let posFilter = $state<PosFilter>("ALL");
  let search = $state("");
  let displayLimit = $state(50);

  let teamSortKey = $state<TeamSortKey>("goals_for");
  let teamSortAsc = $state(false);

  let data = $state<StatsCenterView | null>(null);
  let seasonHistory = $state<SeasonSummary[]>([]);
  let loading = $state(false);
  let error = $state("");
  let squadClub = $state<number | null>(null);
  let reportMatchId = $state<number | null>(null);

  // Wenn sich die Wettbewerbsauswahl aendert und die gewaehlte ID nicht mehr existiert, auf "all" zurueckfallen.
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
        }
      })
      .catch((e) => {
        error = String(e);
      })
      .finally(() => {
        if (selectedComp === compId) {
          loading = false;
        }
      });
  });

  $effect(() => {
    overview.season_history_count;
    overview.season_year;
    api
      .seasonHistory()
      .then((hist) => {
        seasonHistory = [...hist].reverse();
        if (seasonHistory.length === 0 && viewMode === "history") {
          viewMode = "players";
        }
      })
      .catch(() => {
        seasonHistory = [];
      });
  });

  const categories: [PlayerCategory, string][] = [
    ["scorers", "Top-Scorer"],
    ["goals", "Torjäger"],
    ["assists", "Vorlagen"],
    ["duels", "Zweikämpfe"],
    ["cards", "Karten"],
  ];

  const positionChips: ["ALL" | PositionGroupFilter, string, string][] = [
    ["ALL", "Alle", "Alle Positionen"],
    ["TW", "TW", "Torwart"],
    ["ABW", "ABW", "Verteidigung (IV, LV, RV)"],
    ["MF", "MF", "Mittelfeld (DM, OM, LM, RM)"],
    ["ST_GRP", "ST", "Sturm (ST, LF, RF)"],
  ];

  const detailPositionValue = $derived<Position | "">(
    ALL_POSITIONS.includes(posFilter as Position) ? (posFilter as Position) : "",
  );

  const rawPlayers = $derived.by((): PlayerStatRow[] => {
    if (!data) return [];
    switch (category) {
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
    }
  });

  const filteredPlayers = $derived.by((): PlayerStatRow[] => {
    const q = search.trim().toLowerCase();
    return rawPlayers.filter((p) => {
      if (!positionMatchesFilter(p.position, posFilter)) return false;
      if (q && !p.player_name.toLowerCase().includes(q) && !p.club_name.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  });

  const visiblePlayers = $derived(filteredPlayers.slice(0, displayLimit));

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
      if (cmp !== 0) return cmp * dir;
      return a.club_name.localeCompare(b.club_name, "de");
    });
    return list;
  });

  function selectCategory(cat: PlayerCategory) {
    category = cat;
    displayLimit = 50;
  }

  function toggleTeamSort(key: TeamSortKey) {
    if (teamSortKey === key) {
      teamSortAsc = !teamSortAsc;
    } else {
      teamSortKey = key;
      // Bei Vereinsname und Fairplay-Punkten ist aufsteigend der natuerliche Einstieg (weniger = fairer).
      teamSortAsc = key === "club_name" || key === "fairplay_points";
    }
  }

  function fmtDec(v: number, digits = 1): string {
    if (!Number.isFinite(v)) return (0).toFixed(digits).replace(".", ",");
    return v.toFixed(digits).replace(".", ",");
  }

  function clampPct(v: number): number {
    if (!Number.isFinite(v)) return 0;
    return Math.max(0, Math.min(100, v));
  }

  function sortArrow(key: TeamSortKey): string {
    if (teamSortKey !== key) return "";
    return teamSortAsc ? " ▲" : " ▼";
  }

  function playerSuspensionBadge(p: PlayerStatRow): string | null {
    const s = p.suspension;
    if (!s || s.matches_remaining <= 0) return null;
    const reason = suspensionReasonLabel(s.reason, p.league_yellow_cards);
    return `GESPERRT · ${s.matches_remaining} Sp. (${reason})`;
  }

  function playerInjuryBadge(p: PlayerStatRow): string | null {
    const inj = p.injury;
    if (!inj || inj.matches_remaining <= 0) return null;
    return `VERLETZT · ${inj.matches_remaining} Sp.`;
  }
</script>

{#snippet clubBtn(id: number, name: string)}
  <button
    type="button"
    class="touch inline-flex max-w-full items-center gap-2 overflow-hidden text-left font-semibold text-nv-on-dark transition-colors hover:text-nv-primary"
    onclick={() => (squadClub = id)}>
    <Logo {name} size={20} />
    <span class="truncate">{name}</span>
  </button>
{/snippet}

{#snippet sortHeader(key: TeamSortKey, label: string, numeric = true, title = "")}
  <th
    class={numeric ? "num" : ""}
    aria-sort={teamSortKey === key ? (teamSortAsc ? "ascending" : "descending") : "none"}>
    <button
      type="button"
      {title}
      class="inline-flex min-h-9 cursor-pointer items-center gap-1 font-bold uppercase tracking-wider transition-colors {numeric
        ? 'ml-auto justify-end'
        : 'justify-start'} {teamSortKey === key ? 'text-nv-primary' : 'text-nv-ash hover:text-nv-on-dark'}"
      onclick={() => toggleTeamSort(key)}>
      <span>{label}</span>
      {#if sortArrow(key)}
        <span class="text-[10px] text-nv-primary" aria-hidden="true">{sortArrow(key)}</span>
      {/if}
    </button>
  </th>
{/snippet}

<!-- Wettbewerbs-Filterleiste -->
<div class="scroll-x -mx-4 mb-5 px-4 md:-mx-6 md:px-6" role="tablist" aria-label="Wettbewerbsfilter">
  <div class="flex w-max gap-2 pb-1">
    <button
      type="button"
      role="tab"
      aria-selected={selectedComp === "all"}
      class="touch inline-flex items-center gap-2 rounded-[2px] border px-3.5 py-2 text-sm font-bold transition-colors {selectedComp ===
      'all'
        ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
        : 'border-white/15 bg-nv-surface-elevated text-nv-on-dark hover:border-nv-hairline-strong'}"
      onclick={() => {
        selectedComp = "all";
        displayLimit = 50;
      }}>
      <svg
        viewBox="0 0 18 18"
        class="size-4 shrink-0"
        fill="none"
        stroke="currentColor"
        stroke-width="1.8"
        aria-hidden="true">
        <rect x="2" y="2" width="5.5" height="5.5" />
        <rect x="10.5" y="2" width="5.5" height="5.5" />
        <rect x="2" y="10.5" width="5.5" height="5.5" />
        <rect x="10.5" y="10.5" width="5.5" height="5.5" />
      </svg>
      <span>Alle Wettbewerbe</span>
    </button>

    {#each compOptions as o}
      {@const active = selectedComp === o.id}
      <button
        type="button"
        role="tab"
        aria-selected={active}
        class="touch inline-flex items-center gap-2 rounded-[2px] border px-3.5 py-2 text-sm font-bold transition-colors {active
          ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
          : 'border-white/15 bg-nv-surface-elevated text-nv-on-dark hover:border-nv-hairline-strong'}"
        onclick={() => {
          selectedComp = o.id;
          displayLimit = 50;
        }}>
        <CompLogo id={o.id} size={18} framed />
        <span>{o.name}</span>
        {#if o.cup}
          <span
            class="nv-badge uppercase tracking-wider {active
              ? 'bg-black/20 text-nv-on-primary'
              : 'bg-nv-warning-bright text-nv-ink'}">
            Pokal
          </span>
        {:else}
          <span class="text-xs font-normal {active ? 'text-black/75' : 'text-nv-ash'}">({o.sub})</span>
        {/if}
      </button>
    {/each}
  </div>
</div>

{#if error}
  <p class="mb-4 rounded-[2px] border border-nv-error bg-nv-error/15 p-4 font-bold text-nv-on-dark">{error}</p>
{/if}

{#if data}
  {@const s = data.summary}
  <!-- KPI-Uebersichtsleiste -->
  <section class="mb-5 grid grid-cols-2 gap-3 md:grid-cols-3 xl:grid-cols-5" aria-label="Wettbewerbs-Kennzahlen">
    <div class="nv-panel relative p-3.5 md:p-4">
      <span class="absolute top-0 left-0 size-2 bg-nv-primary" aria-hidden="true"></span>
      <p class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">Spiele</p>
      <p class="nv-num mt-1 text-2xl font-bold text-nv-on-dark md:text-3xl">{s.matches_played}</p>
      <p class="mt-0.5 truncate text-xs text-nv-ash">{data.competition_name}</p>
    </div>

    <div class="nv-panel p-3.5 md:p-4">
      <p class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">Tore</p>
      <p class="nv-num mt-1 text-2xl font-bold text-nv-primary md:text-3xl">{s.total_goals}</p>
      <p class="nv-num mt-0.5 text-xs text-nv-ash">Ø {fmtDec(s.avg_goals_per_match, 2)} pro Spiel</p>
    </div>

    <div class="nv-panel p-3.5 md:p-4">
      <p class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">Ø Torchancen</p>
      <p class="nv-num mt-1 text-2xl font-bold text-nv-on-dark md:text-3xl">{fmtDec(s.avg_chances_per_match, 1)}</p>
      <p class="mt-0.5 text-xs text-nv-ash">pro Spiel (beide Teams)</p>
    </div>

    <div class="nv-panel p-3.5 md:p-4">
      <p class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">Karten (Gelb / Rot)</p>
      <div class="nv-num mt-1 flex items-center gap-3 text-2xl font-bold md:text-3xl">
        <span class="inline-flex items-center gap-1.5 text-nv-on-dark">
          <svg viewBox="0 0 12 16" class="h-4 w-3 shrink-0" aria-hidden="true">
            <rect x="1" y="1" width="10" height="14" rx="1" fill="#ef9100" />
          </svg>
          {s.total_yellow_cards}
        </span>
        <span class="text-white/25">/</span>
        <span class="inline-flex items-center gap-1.5 text-nv-error">
          <svg viewBox="0 0 12 16" class="h-4 w-3 shrink-0" aria-hidden="true">
            <rect x="1" y="1" width="10" height="14" rx="1" fill="#e52020" />
          </svg>
          {s.total_red_cards}
        </span>
      </div>
      <p class="nv-num mt-0.5 text-xs text-nv-ash">
        {s.matches_played > 0
          ? `Ø ${fmtDec((s.total_yellow_cards + s.total_red_cards) / s.matches_played, 2)} / Spiel`
          : "Keine Karten"}
      </p>
    </div>

    {#if s.highest_scoring_match}
      {@const hm = s.highest_scoring_match}
      <button
        type="button"
        class="nv-panel touch group col-span-2 flex cursor-pointer flex-col justify-between p-3.5 text-left transition-colors hover:border-nv-primary md:col-span-2 md:p-4 xl:col-span-1"
        title="Spielbericht öffnen"
        onclick={() => (reportMatchId = hm.match_id)}>
        <div class="flex items-center justify-between gap-2">
          <span class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">Torreichstes Spiel</span>
          <span class="nv-badge bg-nv-primary text-nv-on-primary">{hm.home_goals}:{hm.away_goals}</span>
        </div>
        <p class="mt-1.5 truncate text-sm font-bold text-nv-on-dark group-hover:text-nv-primary">
          {hm.home_name} – {hm.away_name}
        </p>
        <p class="nv-num mt-0.5 flex items-center justify-between gap-2 text-xs text-nv-ash">
          <span class="truncate">{hm.competition_name} · {hm.round_name ?? `${hm.matchday}. Sp.`}</span>
          <span class="shrink-0 font-bold text-nv-primary">Bericht →</span>
        </p>
      </button>
    {:else}
      <div class="nv-panel col-span-2 p-3.5 md:col-span-2 md:p-4 xl:col-span-1">
        <p class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">Torreichstes Spiel</p>
        <p class="nv-num mt-1 text-2xl font-bold text-nv-ash md:text-3xl">–</p>
        <p class="mt-0.5 text-xs text-nv-ash">Noch keine Spiele absolviert</p>
      </div>
    {/if}
  </section>

  {#if s.matches_played === 0 && seasonHistory.length === 0}
    <section class="nv-panel relative p-6 text-center md:p-10">
      <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
      <h2 class="text-lg font-bold text-nv-on-dark">Noch keine Statistiken für {data.competition_name}</h2>
      <p class="mx-auto mt-2 max-w-md text-sm text-nv-ash">
        Sobald erste Spiele im gewählten Wettbewerb gespielt oder simuliert wurden, erscheinen hier Top-Scorer,
        Vorlagengeber, Zweikampf-Quoten, Fairplay-Werte und Team-Statistiken.
      </p>
    </section>
  {:else}
    <!-- Ansichts-Umschalter: Spieler-Statistiken vs. Team-Statistiken vs. Saison-Chronik -->
    <section class="nv-panel relative p-4 md:p-5">
      <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>

      <div class="mb-4 flex flex-wrap items-center justify-between gap-3 border-b border-white/12 pb-3.5">
        <div class="inline-flex flex-wrap rounded-[2px] border border-white/15 bg-black p-1" role="tablist" aria-label="Statistik-Ansicht">
          <button
            type="button"
            role="tab"
            aria-selected={viewMode === "players"}
            class="touch cursor-pointer rounded-[2px] px-4 text-sm font-bold transition-colors {viewMode === 'players'
              ? 'bg-nv-primary text-nv-on-primary'
              : 'text-nv-ash hover:text-nv-on-dark'}"
            onclick={() => (viewMode = "players")}>
            Spieler-Statistiken
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={viewMode === "teams"}
            class="touch cursor-pointer rounded-[2px] px-4 text-sm font-bold transition-colors {viewMode === 'teams'
              ? 'bg-nv-primary text-nv-on-primary'
              : 'text-nv-ash hover:text-nv-on-dark'}"
            onclick={() => (viewMode = "teams")}>
            Team-Statistiken
          </button>
          {#if seasonHistory.length > 0}
            <button
              type="button"
              role="tab"
              aria-selected={viewMode === "history"}
              class="touch inline-flex cursor-pointer items-center gap-1.5 rounded-[2px] px-4 text-sm font-bold transition-colors {viewMode === 'history'
                ? 'bg-nv-primary text-nv-on-primary'
                : 'text-nv-ash hover:text-nv-on-dark'}"
              onclick={() => (viewMode = "history")}>
              <span>Chronik</span>
              <span
                class="nv-badge nv-num px-1.5 py-0 text-[10px] {viewMode === 'history'
                  ? 'bg-black/20 text-nv-on-primary'
                  : 'border border-white/15 bg-[#141414] text-nv-ash'}">
                {seasonHistory.length}
              </span>
            </button>
          {/if}
        </div>

        <div class="nv-num text-xs font-bold uppercase tracking-wider text-nv-ash">
          {#if viewMode === "players"}
            {filteredPlayers.length} {filteredPlayers.length === 1 ? "Spieler" : "Spieler"}
          {:else if viewMode === "teams"}
            {sortedTeams.length} {sortedTeams.length === 1 ? "Verein" : "Vereine"}
          {:else}
            {seasonHistory.length} {seasonHistory.length === 1 ? "abgeschlossene Saison" : "abgeschlossene Saisons"}
          {/if}
        </div>
      </div>

      {#if viewMode === "history"}
        <div class="space-y-5">
          {#each seasonHistory as hist (hist.season_year)}
            <article class="nv-subpanel space-y-4 p-4">
              <div class="flex flex-wrap items-center justify-between gap-2 border-b border-white/12 pb-2.5">
                <div class="flex items-center gap-2.5">
                  <span class="nv-badge nv-num bg-nv-primary px-2.5 py-1 text-sm text-nv-on-primary">
                    Saison {hist.season_label}
                  </span>
                  <h3 class="text-base font-bold text-nv-on-dark">Saison-Chronik</h3>
                </div>
                {#if hist.rollover_report}
                  <span class="nv-num text-xs text-nv-ash">
                    {hist.rollover_report.retired_players} Karriereenden · {hist.rollover_report.youth_players_added} Nachwuchsspieler
                  </span>
                {/if}
              </div>

              {#if hist.leagues.length > 0}
                <div class="grid gap-3 md:grid-cols-2">
                  {#each hist.leagues as lg (lg.league_id)}
                    <div class="rounded-[2px] border border-white/10 bg-[#161616] p-3">
                      <div class="mb-2 flex items-center justify-between gap-2">
                        <div class="flex min-w-0 items-center gap-2">
                          <CompLogo id={lg.league_id} size={18} framed />
                          <span class="truncate text-xs font-bold uppercase tracking-wider text-nv-ash">{lg.league_name}</span>
                        </div>
                        <span class="nv-badge nv-num border border-nv-primary/40 bg-nv-primary/15 text-nv-primary">
                          {lg.champion_points} Pkt
                        </span>
                      </div>
                      <div class="flex items-center gap-2">
                        <Logo name={lg.champion.club_name} size={22} />
                        <span class="truncate text-sm font-bold text-nv-on-dark">{lg.champion.club_name}</span>
                      </div>
                      {#if lg.top_scorer}
                        <p class="nv-num mt-1.5 text-xs text-nv-ash">
                          Torjäger: <span class="font-semibold text-nv-on-dark">{lg.top_scorer.player_name}</span>
                          ({lg.top_scorer.club_name}) · <span class="font-bold text-nv-primary">{lg.top_scorer.goals} Tore</span>
                        </p>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}

              {#if hist.cups.length > 0}
                <div class="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
                  {#each hist.cups as cup (cup.competition_id)}
                    <div class="flex items-center justify-between gap-2 rounded-[2px] border border-white/10 bg-[#161616] p-2.5">
                      <div class="flex min-w-0 items-center gap-2">
                        <CompLogo id={cup.competition_id} size={18} framed />
                        <div class="min-w-0">
                          <p class="truncate text-[11px] font-bold uppercase tracking-wider text-nv-ash">{cup.competition_name}</p>
                          <p class="truncate text-xs font-bold text-nv-on-dark">{cup.winner.club_name}</p>
                        </div>
                      </div>
                      <span class="nv-badge nv-num bg-nv-primary text-nv-on-primary">{cup.final_score}</span>
                    </div>
                  {/each}
                </div>
              {/if}

              {#if hist.promotion_relegation.length > 0}
                <div class="grid gap-2.5 md:grid-cols-2">
                  {#each hist.promotion_relegation as pr (pr.country)}
                    <div class="rounded-[2px] border border-white/10 bg-[#161616] p-3 text-xs">
                      <p class="mb-2 font-bold text-nv-on-dark">{pr.country}: {pr.upper_league_name} ↔ {pr.lower_league_name}</p>
                      <div class="flex flex-wrap gap-1.5">
                        {#each pr.promoted as c (c.club_id)}
                          <span class="nv-badge bg-nv-primary text-nv-on-primary">↑ {c.club_name}</span>
                        {/each}
                        {#each pr.relegated as c (c.club_id)}
                          <span class="nv-badge bg-nv-error text-nv-on-dark">↓ {c.club_name}</span>
                        {/each}
                      </div>
                      {#if pr.playoff_note}
                        <p class="nv-num mt-2 border-t border-white/10 pt-1.5 text-[11px] font-semibold text-nv-warning-bright">
                          {pr.playoff_note}
                        </p>
                      {/if}
                    </div>
                  {/each}
                </div>
              {/if}
            </article>
          {/each}
        </div>
      {:else if s.matches_played === 0}
        <div class="py-8 text-center">
          <p class="text-sm font-bold text-nv-on-dark">Noch keine Spiele in der aktuellen Saison {overview.season_label}.</p>
          <p class="mt-1 text-xs text-nv-ash">
            Wechsle oben auf „Chronik“, um abgeschlossene Saisons anzusehen, oder simuliere erste Spieltage.
          </p>
        </div>
      {:else if viewMode === "players"}
        <!-- Kategorie-Chips, Positionsfilter & Suche -->
        <div class="mb-4 flex flex-col gap-3">
          <div class="flex flex-wrap items-center gap-2" role="tablist" aria-label="Spieler-Kategorien">
            {#each categories as [id, label]}
              {@const active = category === id}
              <button
                type="button"
                role="tab"
                aria-selected={active}
                class="touch cursor-pointer rounded-[2px] border px-3.5 text-sm font-bold transition-colors {active
                  ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                  : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
                onclick={() => selectCategory(id)}>
                {label}
              </button>
            {/each}
          </div>

          <div class="flex flex-wrap items-center gap-2.5">
            <div class="inline-flex flex-wrap items-center gap-1" role="group" aria-label="Positionsfilter">
              {#each positionChips as [pos, label, title]}
                {@const active = posFilter === pos}
                <button
                  type="button"
                  {title}
                  aria-pressed={active}
                  class="touch cursor-pointer rounded-[2px] border px-3 text-xs font-bold uppercase tracking-wider transition-colors {active
                    ? 'border-nv-primary bg-nv-primary/20 text-nv-primary'
                    : 'border-white/15 bg-[#111111] text-nv-ash hover:text-nv-on-dark'}"
                  onclick={() => {
                    posFilter = pos;
                    displayLimit = 50;
                  }}>
                  {label}
                </button>
              {/each}
            </div>

            <select
              class="nv-field w-auto min-w-[165px] py-1.5 text-sm"
              aria-label="Detail-Position"
              value={detailPositionValue}
              onchange={(e) => {
                const v = (e.currentTarget as HTMLSelectElement).value as Position | "";
                posFilter = v ? v : "ALL";
                displayLimit = 50;
              }}>
              <option value="">Detail-Position …</option>
              {#each ALL_POSITIONS as pos}
                <option value={pos}>{pos} – {positionLabel(pos)}</option>
              {/each}
            </select>

            <div class="relative min-w-[200px] flex-1 sm:max-w-xs sm:ml-auto">
              <input
                type="search"
                class="nv-field w-full pr-9 text-sm"
                placeholder="Spieler oder Verein suchen …"
                aria-label="Spieler oder Verein suchen"
                bind:value={search}
                oninput={() => (displayLimit = 50)}
              />
              {#if search}
                <button
                  type="button"
                  class="absolute top-1/2 right-2 flex size-8 -translate-y-1/2 cursor-pointer items-center justify-center text-nv-ash hover:text-nv-on-dark"
                  aria-label="Suche leeren"
                  onclick={() => {
                    search = "";
                    displayLimit = 50;
                  }}>
                  ✕
                </button>
              {/if}
            </div>
          </div>

          {#if category === "duels" || data.is_filtered}
            <div class="flex flex-wrap items-center gap-2 text-xs text-nv-ash">
              {#if category === "duels" && data.duel_min_threshold > 0}
                <span class="nv-badge border border-nv-primary/40 bg-nv-primary/10 text-nv-primary">
                  Mind. {data.duel_min_threshold} Zweikämpfe
                </span>
              {/if}
              {#if category === "cards"}
                <span class="nv-badge border border-white/15 bg-[#111111] text-nv-ash">
                  Kartenpunkte: Gelb = 1 · Rot = 3
                </span>
              {/if}
              {#if data.is_filtered}
                <span>
                  Tore, Vorlagen &amp; Karten exakt für {data.competition_name} · Einsätze &amp; Zweikämpfe saisonübergreifend.
                </span>
              {/if}
            </div>
          {:else if category === "cards"}
            <div class="flex flex-wrap items-center gap-2 text-xs text-nv-ash">
              <span class="nv-badge border border-white/15 bg-[#111111] text-nv-ash">
                Kartenpunkte: Gelb = 1 · Rot = 3
              </span>
            </div>
          {/if}
        </div>

        <!-- Spieler-Tabelle -->
        <div class="scroll-x rounded-[2px] border border-white/12">
          <table class="data-table">
            <thead>
              <tr>
                <th class="num">#</th>
                <th>Spieler</th>
                <th>Pos</th>
                <th class="num">Stärke</th>
                <th>Verein</th>
                <th class="num hidden lg:table-cell">Sp</th>
                {#if category === "scorers"}
                  <th class="num">Tore</th>
                  <th class="num">Vorl.</th>
                  <th class="num"><span class="text-nv-primary">Scorer</span></th>
                {:else if category === "goals"}
                  <th class="num"><span class="text-nv-primary">Tore</span></th>
                  <th class="num hidden sm:table-cell">Elfm.</th>
                  <th class="num">Vorl.</th>
                {:else if category === "assists"}
                  <th class="num"><span class="text-nv-primary">Vorl.</span></th>
                  <th class="num">Tore</th>
                  <th class="num hidden sm:table-cell">Scorer</th>
                {:else if category === "duels"}
                  <th class="num hidden lg:table-cell">Gew. / Ges.</th>
                  <th class="num"><span class="text-nv-primary">Zweikampf %</span></th>
                {:else}
                  <th class="num">Gelb</th>
                  <th class="num">Rot</th>
                  <th class="num"><span class="text-nv-primary">Pkt</span></th>
                {/if}
              </tr>
            </thead>
            <tbody>
              {#each visiblePlayers as p, idx (p.player_id)}
                {@const susp = playerSuspensionBadge(p)}
                {@const inj = playerInjuryBadge(p)}
                <tr>
                  <td class="num"><span class="text-nv-ash">{idx + 1}</span></td>
                  <td>
                    <div class="flex items-center gap-2.5">
                      <PlayerAvatar apiId={p.api_id} name={p.player_name} size={40} />
                      <div class="flex min-w-0 max-w-[140px] flex-col gap-0.5 lg:max-w-none">
                        <span class="truncate font-bold text-nv-on-dark">{p.player_name}</span>
                        {#if susp || inj}
                          <div class="flex flex-wrap gap-1 whitespace-normal">
                            {#if susp}
                              <span class="nv-badge border border-nv-error bg-nv-error/20 text-[10px] text-nv-on-dark">
                                {susp}
                              </span>
                            {/if}
                            {#if inj}
                              <span class="nv-badge border border-nv-warning-bright bg-nv-warning-bright/15 text-[10px] text-nv-warning-bright">
                                {inj}
                              </span>
                            {/if}
                          </div>
                        {/if}
                      </div>
                    </div>
                  </td>
                  <td>
                    <span
                      class="nv-badge {positionBadgeClass(p.position)}"
                      title={positionLabel(p.position)}>
                      {p.position}
                    </span>
                  </td>
                  <td class="num">
                    <span class="nv-badge bg-nv-primary text-nv-on-primary">{p.strength}</span>
                  </td>
                  <td>
                    <div class="max-w-[140px] lg:max-w-none">
                      {@render clubBtn(p.club_id, p.club_name)}
                    </div>
                  </td>
                  <td class="num hidden lg:table-cell"><span class="text-nv-on-dark-mute">{p.appearances}</span></td>

                  {#if category === "scorers"}
                    <td class="num font-semibold">{p.goals}</td>
                    <td class="num"><span class="text-nv-on-dark-mute">{p.assists}</span></td>
                    <td class="num"><span class="font-bold text-nv-primary">{p.scorer_points}</span></td>
                  {:else if category === "goals"}
                    <td class="num"><span class="font-bold text-nv-primary">{p.goals}</span></td>
                    <td class="num hidden sm:table-cell"><span class="text-nv-on-dark-mute">{p.penalties}</span></td>
                    <td class="num"><span class="text-nv-on-dark-mute">{p.assists}</span></td>
                  {:else if category === "assists"}
                    <td class="num"><span class="font-bold text-nv-primary">{p.assists}</span></td>
                    <td class="num"><span class="text-nv-on-dark-mute">{p.goals}</span></td>
                    <td class="num hidden sm:table-cell font-semibold">{p.scorer_points}</td>
                  {:else if category === "duels"}
                    <td class="num hidden lg:table-cell"><span class="text-nv-on-dark-mute">{p.duels_won} / {p.duels_total}</span></td>
                    <td class="num">
                      <div class="inline-flex items-center justify-end gap-2">
                        <div class="h-2 w-12 overflow-hidden rounded-[1px] bg-black lg:w-20" aria-hidden="true">
                          <div
                            class="h-full bg-nv-primary"
                            style="width: {clampPct(p.duel_win_pct)}%">
                          </div>
                        </div>
                        <span class="w-14 text-right font-bold text-nv-primary">{fmtDec(p.duel_win_pct, 1)} %</span>
                      </div>
                    </td>
                  {:else}
                    <td class="num"><span class="font-semibold text-nv-warning-bright">{p.yellow_cards}</span></td>
                    <td class="num"><span class="font-semibold {p.red_cards > 0 ? 'text-nv-error' : 'text-nv-ash'}">{p.red_cards}</span></td>
                    <td class="num"><span class="font-bold text-nv-primary">{p.card_points}</span></td>
                  {/if}
                </tr>
              {:else}
                <tr>
                  <td colspan="9" class="py-6 text-center text-sm text-nv-ash">
                    Keine passenden Spieler für die aktuelle Filterauswahl.
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>

        {#if filteredPlayers.length > visiblePlayers.length}
          <div class="mt-4 flex flex-wrap items-center justify-between gap-2">
            <span class="nv-num text-xs text-nv-ash">
              Zeige {visiblePlayers.length} von {filteredPlayers.length} Spielern
            </span>
            <button
              type="button"
              class="nv-btn-neutral text-xs"
              onclick={() => (displayLimit += 50)}>
              Weitere 50 anzeigen
            </button>
          </div>
        {/if}
      {:else}
        <!-- Team-Statistiken -->
        <div class="mb-3 flex flex-wrap items-center justify-between gap-2 text-xs text-nv-ash">
          <span>Klick auf Spaltenkopf sortiert die Tabelle · Klick auf Verein öffnet den Kader.</span>
          <span class="nv-badge border border-white/15 bg-[#111111] text-nv-ash">
            Fairplay: Gelb = 1 · Rot = 3 (weniger = fairer)
          </span>
        </div>

        <div class="scroll-x rounded-[2px] border border-white/12">
          <table class="data-table">
            <thead>
              <tr>
                <th class="num">#</th>
                {@render sortHeader("club_name", "Verein", false)}
                {@render sortHeader("matches_played", "Sp")}
                {@render sortHeader("goals_for", "Tore")}
                {@render sortHeader("avg_chances_for", "Ø Chancen", true, "Durchschnittliche Torchancen pro Spiel")}
                {@render sortHeader("conversion_pct", "Verw. %", true, "Chancenverwertung in Prozent")}
                {@render sortHeader("duel_win_pct", "Zweikampf %", true, "Gewonnene Zweikämpfe in Prozent")}
                {@render sortHeader("yellow_cards", "Gelb")}
                {@render sortHeader("red_cards", "Rot")}
                {@render sortHeader("fairplay_points", "Fairplay", true, "Fairplay-Punkte: Gelb = 1, Rot = 3 (niedriger = fairer)")}
              </tr>
            </thead>
            <tbody>
              {#each sortedTeams as t, idx (t.club_id)}
                <tr>
                  <td class="num"><span class="text-nv-ash">{idx + 1}</span></td>
                  <td>{@render clubBtn(t.club_id, t.club_name)}</td>
                  <td class="num"><span class="text-nv-on-dark-mute">{t.matches_played}</span></td>
                  <td class="num font-bold text-nv-on-dark">{t.goals_for}:{t.goals_against}</td>
                  <td class="num" title="Gesamt: {t.chances_for} Chancen (Gegner: {t.chances_against})">
                    {fmtDec(t.avg_chances_for, 1)}
                  </td>
                  <td class="num">
                    <span class="font-semibold {t.conversion_pct >= 15 ? 'text-nv-primary' : 'text-nv-on-dark'}">
                      {fmtDec(t.conversion_pct, 1)} %
                    </span>
                  </td>
                  <td class="num">
                    <div class="inline-flex items-center justify-end gap-2">
                      <div class="hidden h-2 w-16 overflow-hidden rounded-[1px] bg-black sm:block" aria-hidden="true">
                        <div class="h-full bg-nv-primary" style="width: {clampPct(t.duel_win_pct)}%"></div>
                      </div>
                      <span class="w-12 text-right font-semibold">{fmtDec(t.duel_win_pct, 1)} %</span>
                    </div>
                  </td>
                  <td class="num"><span class="font-semibold text-nv-warning-bright">{t.yellow_cards}</span></td>
                  <td class="num">
                    <span class={t.red_cards > 0 ? "font-bold text-nv-error" : "text-nv-ash"}>{t.red_cards}</span>
                  </td>
                  <td class="num font-bold text-nv-on-dark">{t.fairplay_points}</td>
                </tr>
              {:else}
                <tr>
                  <td colspan="10" class="py-6 text-center text-sm text-nv-ash">
                    Noch keine Team-Statistiken vorhanden.
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      {/if}
    </section>
  {/if}
{:else if loading}
  <p class="text-sm text-nv-ash">Lade Statistiken …</p>
{/if}

{#if squadClub !== null}
  <SquadModal clubId={squadClub} onclose={() => (squadClub = null)} />
{/if}

{#if reportMatchId !== null}
  <MatchReportModal matchId={reportMatchId} onclose={() => (reportMatchId = null)} />
{/if}
