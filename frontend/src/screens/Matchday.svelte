<script lang="ts">
  import { onDestroy } from "svelte";
  import Logo from "../lib/Logo.svelte";
  import LineupModal from "../lib/LineupModal.svelte";
  import ManualMatchModal from "../lib/ManualMatchModal.svelte";
  import MatchdayLiveModal from "../lib/MatchdayLiveModal.svelte";
  import MatchReportModal from "../lib/MatchReportModal.svelte";
  import {
    api,
    type MatchLineupOptions,
    type MatchView,
    type Overview,
    type Player,
    type Squad,
    type StepResultsView,
  } from "../lib/api";
  import {
    injuryBadgeText,
    isUnavailable,
    suspensionBadgeText,
  } from "../lib/availability";
  import { sortCompetitionsWithCupsLast } from "../lib/competitionMeta";
  import { formatDateDMY } from "../lib/format";
  import { clubAnthemsInstalled, hasClubAnthem } from "../lib/dlc";
  import {
    preMatchAnthemPlaying,
    stopPreMatchAnthem,
    togglePreMatchAnthem,
    unlockAudio,
  } from "../lib/matchAudio";

  let {
    overview,
    onchange,
    onautosave,
    onachievements,
    onopenseasonend,
    onfinishcomplete,
  }: {
    overview: Overview;
    onchange: () => void;
    onautosave?: () => void;
    onachievements?: () => void;
    onopenseasonend?: () => void;
    onfinishcomplete?: (seasonOver: boolean) => void;
  } = $props();

  let allMatches = $state<MatchView[]>([]);
  let leagueFilter = $state("");
  let markedSelfIds = $state<Set<number>>(new Set());

  // Queue für markierte Selbst-Simulationen beim Klick auf "Spieltag beginnen"
  let selfSimQueue = $state<MatchView[]>([]);
  let queueTotal = $state(0);
  let activeSelfMatch = $state<MatchView | null>(null);
  let preMatchOpen = $state(false);
  let lineupOpen = $state(false);
  let manualLiveOpen = $state(false);
  let loadingSquads = $state(false);
  let squads = $state<Record<number, Squad>>({});
  let activeLineupOptions = $state<MatchLineupOptions | null>(null);

  let reportMatchId = $state<number | null>(null);
  let finishing = $state(false);
  let liveModalData = $state<{
    stepResults: StepResultsView;
    simulatedMatchIds: Set<number>;
    initialLeagueId: string;
    seasonOver: boolean;
  } | null>(null);
  let error = $state("");

  const compName = (id: string) =>
    overview.leagues.find((l) => l.id === id)?.name ??
    overview.competitions.find((c) => c.id === id)?.name ??
    overview.postseason?.find((p) => p.id === id)?.name ??
    id;

  const isSeasonOver = $derived(overview.season_finished || overview.season_over);

  const stepCompetitions = $derived.by(() => {
    const ids = Array.from(new Set(allMatches.map((m) => m.league_id)));
    return sortCompetitionsWithCupsLast(
      ids.map((id) => ({ id, name: compName(id) })),
      (c) => c.id,
      (c) => c.name,
    );
  });

  const visibleMatches = $derived(
    leagueFilter ? allMatches.filter((m) => m.league_id === leagueFilter) : allMatches,
  );

  const markedCount = $derived(
    allMatches.filter((m) => m.status === "scheduled" && markedSelfIds.has(m.id)).length,
  );

  const homeAbsences = $derived<Player[]>(
    activeSelfMatch
      ? (squads[activeSelfMatch.home_id]?.players ?? []).filter(isUnavailable)
      : [],
  );
  const awayAbsences = $derived<Player[]>(
    activeSelfMatch
      ? (squads[activeSelfMatch.away_id]?.players ?? []).filter(isUnavailable)
      : [],
  );
  const canPlayHomeAnthem = $derived(
    Boolean(
      activeSelfMatch && $clubAnthemsInstalled && hasClubAnthem(activeSelfMatch.home_name),
    ),
  );

  onDestroy(() => {
    stopPreMatchAnthem(0.3);
  });

  async function loadMatches() {
    try {
      allMatches = await api.matchday(undefined);
    } catch (e) {
      error = String(e);
    }
  }

  $effect(() => {
    overview.current_matchday;
    overview.season_year;
    stopPreMatchAnthem(0.4);
    leagueFilter = "";
    markedSelfIds = new Set();
    selfSimQueue = [];
    activeSelfMatch = null;
    preMatchOpen = false;
    lineupOpen = false;
    manualLiveOpen = false;
    squads = {};
    activeLineupOptions = null;
    error = "";
    loadMatches();
  });

  function toggleMatchSelection(m: MatchView) {
    if (m.status === "played") {
      reportMatchId = m.id;
      return;
    }
    const next = new Set(markedSelfIds);
    if (next.has(m.id)) {
      next.delete(m.id);
    } else {
      next.add(m.id);
    }
    markedSelfIds = next;
  }

  async function openPreMatch(m: MatchView) {
    stopPreMatchAnthem(0.3);
    activeSelfMatch = m;
    preMatchOpen = true;
    lineupOpen = false;
    manualLiveOpen = false;
    loadingSquads = true;
    activeLineupOptions = null;
    error = "";
    try {
      const nextSquads: Record<number, Squad> = { ...squads };
      for (const id of [m.home_id, m.away_id]) {
        nextSquads[id] = await api.squad(id);
      }
      squads = nextSquads;
      activeLineupOptions = await api.matchLineupOptions(m.id);
    } catch (e) {
      error = String(e);
    } finally {
      loadingSquads = false;
    }
  }

  async function startMatchday() {
    if (finishing || isSeasonOver) return;
    unlockAudio();
    error = "";
    const queue = allMatches.filter(
      (m) => m.status === "scheduled" && markedSelfIds.has(m.id),
    );
    if (queue.length > 0) {
      selfSimQueue = queue.slice(1);
      queueTotal = queue.length;
      await openPreMatch(queue[0]);
      return;
    }
    await finishRemainingMatches();
  }

  async function startKickoff() {
    if (!activeSelfMatch || loadingSquads) return;
    unlockAudio();
    stopPreMatchAnthem(0.7);
    preMatchOpen = false;
    lineupOpen = false;
    manualLiveOpen = true;
  }

  async function handleLineupSaved(updated: MatchLineupOptions) {
    activeLineupOptions = updated;
    await loadMatches();
    if (activeSelfMatch && activeSelfMatch.id === updated.match_id) {
      const fresh = allMatches.find((m) => m.id === updated.match_id);
      if (fresh) activeSelfMatch = fresh;
    }
    onautosave?.();
    onachievements?.();
  }

  async function handleManualFinished() {
    manualLiveOpen = false;
    const finishedId = activeSelfMatch?.id ?? null;
    if (finishedId !== null) {
      const nextMarked = new Set(markedSelfIds);
      nextMarked.delete(finishedId);
      markedSelfIds = nextMarked;
    }
    activeSelfMatch = null;
    onautosave?.();
    onachievements?.();
    await loadMatches();

    if (selfSimQueue.length > 0) {
      const [nextMatch, ...rest] = selfSimQueue;
      selfSimQueue = rest;
      const fresh = allMatches.find((m) => m.id === nextMatch.id) ?? nextMatch;
      await openPreMatch(fresh);
      return;
    }

    // Alle markierten Partien gespielt -> Rest per KI simulieren und Spieltag abschließen
    await finishRemainingMatches();
  }

  async function finishRemainingMatches() {
    if (finishing) return;
    finishing = true;
    error = "";
    try {
      const currentStepMatches = await api.matchday(undefined, overview.current_matchday);
      const openIds = new Set(
        currentStepMatches.filter((m) => m.status === "scheduled").map((m) => m.id),
      );
      const s = await api.finishMatchday();
      const stepResults = await api.stepResults(s.finished_matchday);
      onautosave?.();
      liveModalData = {
        stepResults,
        simulatedMatchIds: openIds,
        initialLeagueId: leagueFilter,
        seasonOver: s.season_over,
      };
    } catch (e) {
      error = String(e);
    } finally {
      finishing = false;
    }
  }

  function handleLiveComplete() {
    const seasonOver = liveModalData?.seasonOver ?? false;
    liveModalData = null;
    if (onfinishcomplete) {
      onfinishcomplete(seasonOver);
    } else {
      onchange();
    }
  }

  function cancelPreMatchQueue() {
    stopPreMatchAnthem(0.3);
    preMatchOpen = false;
    activeSelfMatch = null;
    selfSimQueue = [];
  }
</script>

<section class="md-wrap" data-testid="tab-spieltag" aria-label="Spieltag">
  {#if isSeasonOver}
    <div class="fs27-tile fs27-tile-bevel w-full max-w-md text-center">
      <div class="fs27-kicker">Saisonende erreicht</div>
      <div class="fs27-head justify-center">SAISON {overview.season_label} ABGESCHLOSSEN</div>
      <p class="fs27-sub mb-4">
        Alle Spieltage und Pokalrunden wurden absolviert. Öffne den Saisonabschluss für den Übergang in {overview.next_season_label}.
      </p>
      {#if onopenseasonend}
        <button type="button" class="fs27-cta" onclick={onopenseasonend}>
          Saisonabschluss öffnen ▶
        </button>
      {/if}
    </div>
  {:else}
    <!-- Kompakter Spieltag-Kopf -->
    <div class="md-hdr">
      <span class="fs27-chip fs27-chip-on nv-num">
        {overview.current_step?.label ?? `${overview.current_matchday}. Spieltag`}
        {#if overview.current_step?.date}· {formatDateDMY(overview.current_step.date)}{/if}
      </span>

      {#if stepCompetitions.length > 1}
        <select
          class="md-select"
          aria-label="Wettbewerb filtern"
          bind:value={leagueFilter}>
          <option value="">Alle Wettbewerbe ({allMatches.length})</option>
          {#each stepCompetitions as c}
            <option value={c.id}>{c.name}</option>
          {/each}
        </select>
      {/if}

      <span class="md-hint">
        {#if markedCount > 0}
          <strong class="text-[#76B900]">{markedCount}</strong> zum Selbst-Simulieren markiert
        {:else}
          Spiele anklicken zum Selbst-Simulieren
        {/if}
      </span>
    </div>

    {#if error}
      <p class="w-full border border-nv-error bg-nv-error/15 px-3 py-2 text-xs font-bold text-white">
        {error}
      </p>
    {/if}

    <!-- Kompaktes 3-spaltiges Kachel-Grid (intern scrollbar bei > 9 Spielen) -->
    <div class="md-grid-scroll scroll-y">
      <div class="md-grid" data-testid="matchday-grid">
        {#each visibleMatches as m (m.id)}
          {@const isOpen = m.status === "scheduled"}
          {@const isSelf = isOpen && markedSelfIds.has(m.id)}
          <button
            type="button"
            class="md-tile {isSelf ? 'is-self' : ''} {!isOpen ? 'is-played' : ''}"
            data-testid={isOpen ? "match-tile-open" : "match-tile-played"}
            data-match-id={m.id}
            data-mode={isOpen ? (isSelf ? "self" : "ai") : "played"}
            aria-pressed={isOpen ? isSelf : undefined}
            onclick={() => toggleMatchSelection(m)}>
            <div class="md-top">
              <span class="truncate">
                {compName(m.league_id)}{m.round_name ? ` · ${m.round_name}` : ""}
              </span>
              {#if isOpen}
                <span class="md-badge">{isSelf ? "● SELBST" : "KI-SIM"}</span>
              {:else}
                <span class="md-badge is-score nv-num">{m.home_goals}:{m.away_goals}</span>
              {/if}
            </div>
            <div class="md-teams">
              <span class="md-team">
                <Logo name={m.home_name} size={15} />
                <span class="truncate">{m.home_name}</span>
              </span>
              <span class="vs">vs</span>
              <span class="md-team">
                <Logo name={m.away_name} size={15} />
                <span class="truncate">{m.away_name}</span>
              </span>
            </div>
          </button>
        {:else}
          <div class="fs27-tile col-span-full text-center text-xs text-[#9AA4AE]">
            Keine Spiele in diesem Wettbewerb an diesem Spieltag.
          </div>
        {/each}
      </div>
    </div>

    <!-- Genau EIN zentrierter Primär-Button -->
    <button
      type="button"
      class="fs27-cta"
      data-testid="start-matchday-btn"
      disabled={finishing}
      onclick={startMatchday}>
      {finishing ? "Simuliere Spieltag …" : "Spieltag beginnen ▶"}
    </button>
  {/if}
</section>

<!-- Kompakter Pre-Match-Anpfiff-Dialog für markierte Selbst-Simulationen (erhält Aufstellung & Hymne) -->
{#if preMatchOpen && activeSelfMatch}
  {@const idxInQueue = queueTotal - selfSimQueue.length}
  <div
    class="fixed inset-0 z-50 flex items-center justify-center bg-black/82 p-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="prematch-title"
    data-testid="pre-match-modal">
    <div class="relative w-full max-w-lg border border-[#76B900] bg-[#14181D] p-5 text-[#F4F6F8]">
      <span class="absolute top-0 left-0 size-3 bg-[#76B900]" aria-hidden="true"></span>
      <div class="mb-3 flex items-center justify-between gap-2">
        <div>
          <div class="fs27-kicker">
            Selbst-Simulation · Partie {idxInQueue} von {queueTotal}
          </div>
          <h3 id="prematch-title" class="fs27-head" style="margin: 0; font-size: 16px;">
            {compName(activeSelfMatch.league_id)}{activeSelfMatch.round_name ? ` · ${activeSelfMatch.round_name}` : ""}
          </h3>
        </div>
        <button type="button" class="fs27-btn-flat min-h-8 px-2.5 py-1 text-[11px]" onclick={cancelPreMatchQueue}>
          ✕
        </button>
      </div>

      <div class="mb-3 flex flex-wrap items-center justify-center gap-3 border border-[#2B333B] bg-[#0D1014] p-4">
        <div class="flex items-center gap-2 font-bold">
          <Logo name={activeSelfMatch.home_name} size={28} />
          <span>{activeSelfMatch.home_name}</span>
        </div>
        <span class="bg-[#76B900] px-3 py-1 text-base font-black text-[#0B0D0F]">VS</span>
        <div class="flex items-center gap-2 font-bold">
          <span>{activeSelfMatch.away_name}</span>
          <Logo name={activeSelfMatch.away_name} size={28} />
        </div>
      </div>

      <div class="mb-3 flex flex-wrap items-center justify-between gap-2 border border-[#2B333B] bg-[#101418] px-3 py-2 text-xs">
        <span class="text-[#9AA4AE]">
          {#if activeSelfMatch.home_lineup || activeSelfMatch.away_lineup}
            <strong class="text-[#76B900]">Eigene Startaufstellung aktiv</strong>
          {:else}
            Startelf: Automatik (optional vor Anpfiff anpassen)
          {/if}
        </span>
        <button
          type="button"
          class="fs27-btn-flat min-h-8 px-3 py-1 text-[11px]"
          data-testid="prematch-lineup-btn"
          onclick={() => (lineupOpen = true)}>
          Aufstellung
        </button>
      </div>

      {#if homeAbsences.length > 0 || awayAbsences.length > 0}
        <div class="mb-3 border border-[#2B333B] bg-[#101418] px-3 py-2 text-[11px]">
          <div class="mb-1 font-bold uppercase tracking-wider text-[#9AA4AE]">
            Ausfälle ({homeAbsences.length + awayAbsences.length})
          </div>
          <div class="flex flex-wrap gap-1">
            {#each [...homeAbsences, ...awayAbsences] as p (p.id)}
              {@const susp = suspensionBadgeText(p)}
              {@const inj = injuryBadgeText(p)}
              {#if susp}
                <span class="nv-badge border border-nv-error bg-nv-error/20 text-[10px] text-white">
                  {p.name} · {susp}
                </span>
              {/if}
              {#if inj}
                <span class="nv-badge border border-nv-warning-bright bg-nv-warning-bright/15 text-[10px] text-nv-warning-bright">
                  {p.name} · {inj}
                </span>
              {/if}
            {/each}
          </div>
        </div>
      {/if}

      <div class="flex flex-wrap items-center justify-between gap-2 pt-1">
        {#if canPlayHomeAnthem}
          <button
            type="button"
            class="fs27-btn-flat"
            onclick={() => activeSelfMatch && void togglePreMatchAnthem(activeSelfMatch.home_name)}>
            {$preMatchAnthemPlaying ? "■ Hymne stoppen" : "▶ Vereinshymne"}
          </button>
        {:else}
          <span></span>
        {/if}

        <button
          type="button"
          class="fs27-cta"
          disabled={loadingSquads}
          data-testid="kickoff-btn"
          onclick={startKickoff}>
          {loadingSquads ? "Kader wird geladen …" : "Anpfiff ▶"}
        </button>
      </div>
    </div>
  </div>
{/if}

{#if lineupOpen && activeSelfMatch}
  <LineupModal
    matchId={activeSelfMatch.id}
    initialSide="home"
    onclose={() => (lineupOpen = false)}
    onsaved={handleLineupSaved} />
{/if}

{#if manualLiveOpen && activeSelfMatch}
  <ManualMatchModal
    match={activeSelfMatch}
    {squads}
    defaultHomeStarterIds={activeLineupOptions?.home.starter_ids ?? []}
    defaultAwayStarterIds={activeLineupOptions?.away.starter_ids ?? []}
    onopenlineup={() => (lineupOpen = true)}
    onfinished={handleManualFinished} />
{/if}

{#if reportMatchId !== null}
  <MatchReportModal matchId={reportMatchId} onclose={() => (reportMatchId = null)} />
{/if}

{#if liveModalData}
  <MatchdayLiveModal
    stepResults={liveModalData.stepResults}
    simulatedMatchIds={liveModalData.simulatedMatchIds}
    initialLeagueId={liveModalData.initialLeagueId}
    seasonOver={liveModalData.seasonOver}
    onfulltime={() => onachievements?.()}
    oncomplete={handleLiveComplete} />
{/if}

<style>
  .md-wrap {
    width: 100%;
    max-width: 840px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 14px;
  }

  .md-hdr {
    width: 100%;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 10px;
    font-size: 12px;
    color: #c7cfd7;
  }

  .md-select {
    min-height: 32px;
    padding: 4px 10px;
    background: rgba(20, 24, 29, 0.94);
    border: 1px solid #2b333b;
    color: #f4f6f8;
    font-size: 11.5px;
    font-weight: 700;
  }

  .md-select:focus {
    border-color: #76b900;
    outline: none;
  }

  .md-hint {
    font-size: 12px;
    color: #c7cfd7;
  }

  .md-grid-scroll {
    width: 100%;
    max-height: min(360px, calc(100dvh - 290px));
    padding-right: 4px;
  }

  .md-grid {
    width: 100%;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }

  .md-tile {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px 11px;
    background: rgba(20, 24, 29, 0.93);
    border: 1px solid #2b333b;
    color: #f4f6f8;
    text-align: left;
    cursor: pointer;
    user-select: none;
    transition: border-color 140ms ease, background-color 140ms ease;
  }

  .md-tile:hover {
    border-color: #76b900;
  }

  .md-tile.is-self {
    background: rgba(118, 185, 0, 0.19);
    border-color: #76b900;
    box-shadow: inset 3px 0 0 #76b900;
  }

  .md-tile.is-played {
    opacity: 0.85;
  }

  .md-top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 6px;
    font-size: 9.5px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #8a95a1;
  }

  .md-badge {
    padding: 2px 6px;
    font-size: 9.5px;
    font-weight: 800;
    background: #232a31;
    color: #9aa4ae;
    flex-shrink: 0;
  }

  .md-tile.is-self .md-badge {
    background: #76b900;
    color: #0b0d0f;
  }

  .md-badge.is-score {
    border: 1px solid #76b900;
    color: #76b900;
  }

  .md-teams {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 5px;
    font-size: 11.5px;
    font-weight: 700;
    color: #f4f6f8;
    min-width: 0;
  }

  .md-team {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    flex: 1;
  }

  .md-teams .vs {
    color: #76b900;
    font-size: 10px;
    font-weight: 800;
    flex-shrink: 0;
  }

  @media (max-width: 720px) {
    .md-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @media (max-width: 480px) {
    .md-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
