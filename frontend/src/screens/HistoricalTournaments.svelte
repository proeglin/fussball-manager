<script lang="ts">
  import {
    api,
    type DecisionType,
    type MatchLineupOptions,
    type MatchView,
    type RoundSummary,
    type Squad,
    type TournamentCatalogEntry,
    type TournamentKind,
    type TournamentMatch,
    type TournamentMatchEvent,
    type TournamentView,
  } from "../lib/api";
  import LineupModal from "../lib/LineupModal.svelte";
  import ManualMatchModal from "../lib/ManualMatchModal.svelte";
  import NationLogo from "../lib/NationLogo.svelte";
  import PlayerAvatar from "../lib/PlayerAvatar.svelte";
  import { positionBadgeClass, positionLabel } from "../lib/positions";
  import { tournamentStorage } from "../lib/storage";
  import TournamentSquadModal from "../lib/TournamentSquadModal.svelte";
  import TrophyLogo from "../lib/TrophyLogo.svelte";
  import { unlockAudio } from "../lib/matchAudio";

  const TOURNAMENT_HOME_CLUB_ID = 1;
  const TOURNAMENT_AWAY_CLUB_ID = 2;

  let {
    onachievements,
  }: {
    onachievements?: () => void;
  } = $props();

  type FilterKind = "all" | TournamentKind;
  type ActiveTab = "groups" | "schedule" | "knockout" | "scorers";

  let catalog = $state<TournamentCatalogEntry[]>([]);
  let active = $state<TournamentView | null>(null);
  let viewMode = $state<"select" | "active">("select");
  let filter = $state<FilterKind>("all");
  let tab = $state<ActiveTab>("groups");
  let selectedRound = $state<number>(1);
  let loading = $state(true);
  let busy = $state(false);
  let error = $state("");
  let squadModalTeam = $state<{ code: string; name: string } | null>(null);
  let expandedMatchIds = $state<Record<number, boolean>>({});

  // FS27-konsistente Selbst-Simulation pro Spieltag (Gruppenphase UND K.o.-Runden)
  let markedSelfIds = $state<Set<number>>(new Set());
  let selfSimRound = $state<number | null>(null);
  let selfSimQueue = $state<TournamentMatch[]>([]);
  let queueTotal = $state(0);
  let activeSelfMatch = $state<TournamentMatch | null>(null);
  let preMatchOpen = $state(false);
  let lineupOpen = $state(false);
  let manualLiveOpen = $state(false);
  let loadingSelfSetup = $state(false);
  let activeLineupOptions = $state<MatchLineupOptions | null>(null);
  let selfSquads = $state<Record<number, Squad>>({});
  let latestSubmittedView = $state<TournamentView | null>(null);

  function openSquad(code: string, name: string) {
    squadModalTeam = { code, name };
  }

  function toggleMatchReport(matchId: number) {
    expandedMatchIds = { ...expandedMatchIds, [matchId]: !expandedMatchIds[matchId] };
  }

  function goalEvents(m: TournamentMatch): TournamentMatchEvent[] {
    return (m.events ?? []).filter((e) => e.kind === "goal");
  }

  function cardEvents(m: TournamentMatch): TournamentMatchEvent[] {
    return (m.events ?? []).filter((e) => e.kind === "yellow_card" || e.kind === "red_card");
  }

  // Manuelle Ergebniseingabe je Spiel-ID: { home, away, penWinner }
  let drafts = $state<Record<number, { home: string; away: string; penWinner: string }>>({});

  async function init() {
    loading = true;
    error = "";
    try {
      const list = await api.tournamentList();
      catalog = list;
      onachievements?.();
      let existing = await api.tournamentState();
      if (!existing) {
        existing = await tournamentStorage.loadIntoCore().catch(() => null);
      }
      active = existing;
      if (existing) {
        const grpRounds = existing.rounds.filter((r) => r.stage === "group");
        const maxGrp = grpRounds.length > 0 ? grpRounds[grpRounds.length - 1].round_order : 1;
        selectedRound = Math.min(existing.current_round, maxGrp);
        tab = existing.group_stage_complete ? "knockout" : "groups";
      }
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  init();

  const filteredCatalog = $derived(
    filter === "all" ? catalog : catalog.filter((t) => t.kind === filter),
  );

  const groupRounds = $derived.by(() => {
    if (!active) return [];
    return active.rounds.filter((r) => r.stage === "group");
  });

  const lastGroupRoundOrder = $derived(
    groupRounds.length > 0 ? groupRounds[groupRounds.length - 1].round_order : 1,
  );

  const selectedRoundMatches = $derived.by(() => {
    if (!active) return [];
    return active.matches.filter((m) => m.round_order === selectedRound);
  });

  const selectedRoundOpenMatches = $derived(selectedRoundMatches.filter((m) => !m.played));
  const selectedRoundPlayedMatches = $derived(selectedRoundMatches.filter((m) => m.played));

  function roundButtonLabel(r: RoundSummary): string {
    return r.stage === "group" ? `Spieltag ${r.round_order}` : r.label;
  }

  function isRoundLocked(roundOrder: number): boolean {
    if (!active) return true;
    if (active.finished || active.group_stage_complete) return false;
    return roundOrder > active.current_round;
  }

  function markedCountForRound(roundOrder: number): number {
    if (!active) return 0;
    return active.matches.filter(
      (m) => m.round_order === roundOrder && !m.played && markedSelfIds.has(m.id),
    ).length;
  }

  const markedInCurrentRound = $derived(active ? markedCountForRound(active.current_round) : 0);

  const activeSelfMatchView = $derived.by<MatchView | null>(() => {
    if (!active || !activeSelfMatch) return null;
    const m = activeSelfMatch;
    const roundParts = [m.round_label];
    if (m.group) roundParts.push(`Gruppe ${m.group}`);
    else if (m.bracket_slot) roundParts.push(m.bracket_slot);
    return {
      id: m.id,
      league_id: active.id,
      matchday: m.round_order,
      step: m.round_order,
      round_name: roundParts.join(" · "),
      knockout: m.knockout,
      home_id: TOURNAMENT_HOME_CLUB_ID,
      home_name: m.home_name,
      away_id: TOURNAMENT_AWAY_CLUB_ID,
      away_name: m.away_name,
      status: m.played ? "played" : "scheduled",
      home_goals: m.home_goals ?? 0,
      away_goals: m.away_goals ?? 0,
      winner_id: null,
      manual: true,
      date: null,
      events: [],
      stats: null,
      home_lineup: activeLineupOptions?.home.is_custom
        ? {
            formation: activeLineupOptions.home.formation,
            starter_ids: activeLineupOptions.home.starter_ids,
          }
        : (m.home_lineup ?? null),
      away_lineup: activeLineupOptions?.away.is_custom
        ? {
            formation: activeLineupOptions.away.formation,
            starter_ids: activeLineupOptions.away.starter_ids,
          }
        : (m.away_lineup ?? null),
    };
  });

  const knockoutRounds = $derived.by(() => {
    if (!active) return [];
    return active.rounds.filter((r) => r.stage !== "group");
  });

  const finalMatch = $derived.by(() => {
    if (!active) return null;
    return active.matches.find((m) => m.stage === "final") ?? null;
  });

  function ensureDraft(m: TournamentMatch) {
    if (!drafts[m.id]) {
      drafts[m.id] = {
        home: m.home_goals != null ? String(m.home_goals) : "",
        away: m.away_goals != null ? String(m.away_goals) : "",
        penWinner: m.winner_code ?? m.home_code,
      };
    }
    return drafts[m.id];
  }

  function syncDrafts(view: TournamentView) {
    const next: Record<number, { home: string; away: string; penWinner: string }> = {};
    for (const m of view.matches) {
      next[m.id] = {
        home: m.home_goals != null ? String(m.home_goals) : "",
        away: m.away_goals != null ? String(m.away_goals) : "",
        penWinner: m.winner_code ?? m.home_code,
      };
    }
    drafts = next;
  }

  async function persistAfterChange(view: TournamentView) {
    const wasGroupComplete = active?.group_stage_complete ?? false;
    active = view;
    syncDrafts(view);
    const grpRounds = view.rounds.filter((r) => r.stage === "group");
    const maxGrp = grpRounds.length > 0 ? grpRounds[grpRounds.length - 1].round_order : 1;
    // Wenn sich der aktuelle Gruppenspieltag weitergeschaltet hat, folgen wir ihm automatisch
    if (!view.group_stage_complete && selectedRound < view.current_round) {
      selectedRound = Math.min(view.current_round, maxGrp);
    } else if (view.group_stage_complete && selectedRound > maxGrp) {
      selectedRound = maxGrp;
    }
    if (!wasGroupComplete && view.group_stage_complete) {
      tab = "knockout";
    } else if (!view.group_stage_complete && tab === "knockout") {
      tab = "groups";
    }
    try {
      await tournamentStorage.persistFromCore();
    } catch {
      // Auto-Save im Browser kann z. B. im privaten Modus ohne IndexedDB fehlschlagen
    }
    onachievements?.();
  }

  function resetSelfSimState() {
    markedSelfIds = new Set();
    selfSimRound = null;
    selfSimQueue = [];
    queueTotal = 0;
    activeSelfMatch = null;
    preMatchOpen = false;
    lineupOpen = false;
    manualLiveOpen = false;
    loadingSelfSetup = false;
    activeLineupOptions = null;
    selfSquads = {};
    latestSubmittedView = null;
  }

  function toggleMatchSelection(m: TournamentMatch) {
    if (m.played) return;
    const next = new Set(markedSelfIds);
    if (next.has(m.id)) {
      next.delete(m.id);
    } else {
      next.add(m.id);
    }
    markedSelfIds = next;
  }

  async function openTournamentPreMatch(m: TournamentMatch) {
    if (!active) return;
    activeSelfMatch = m;
    preMatchOpen = true;
    lineupOpen = false;
    manualLiveOpen = false;
    loadingSelfSetup = true;
    activeLineupOptions = null;
    latestSubmittedView = null;
    error = "";
    try {
      const opts = await api.tournamentMatchLineupOptions(m.id);
      activeLineupOptions = opts;
      selfSquads = {
        [TOURNAMENT_HOME_CLUB_ID]: {
          club: {
            id: TOURNAMENT_HOME_CLUB_ID,
            name: m.home_name,
            short: m.home_code,
            budget: 0,
            league_id: active.id,
          },
          players: opts.home.players,
        },
        [TOURNAMENT_AWAY_CLUB_ID]: {
          club: {
            id: TOURNAMENT_AWAY_CLUB_ID,
            name: m.away_name,
            short: m.away_code,
            budget: 0,
            league_id: active.id,
          },
          players: opts.away.players,
        },
      };
    } catch (e) {
      error = String(e);
    } finally {
      loadingSelfSetup = false;
    }
  }

  async function startRound(roundOrder: number) {
    if (!active || busy || active.finished) return;
    unlockAudio();
    error = "";
    const queue = active.matches.filter(
      (m) => m.round_order === roundOrder && !m.played && markedSelfIds.has(m.id),
    );
    if (queue.length > 0) {
      selfSimRound = roundOrder;
      selfSimQueue = queue.slice(1);
      queueTotal = queue.length;
      await openTournamentPreMatch(queue[0]);
      return;
    }
    await simulateSelectedRound(roundOrder);
  }

  function startTournamentKickoff() {
    if (!activeSelfMatch || loadingSelfSetup) return;
    unlockAudio();
    preMatchOpen = false;
    lineupOpen = false;
    manualLiveOpen = true;
  }

  async function handleTournamentLineupSaved(updated: MatchLineupOptions) {
    activeLineupOptions = updated;
    try {
      const refreshed = await api.tournamentState();
      if (refreshed) {
        active = refreshed;
        if (activeSelfMatch) {
          const fresh = refreshed.matches.find((x) => x.id === activeSelfMatch!.id);
          if (fresh) activeSelfMatch = fresh;
        }
      }
      await tournamentStorage.persistFromCore();
    } catch {
      // Auto-Save im Browser kann z. B. im privaten Modus fehlschlagen
    }
    onachievements?.();
  }

  async function handleTournamentManualFinished() {
    manualLiveOpen = false;
    const finishedId = activeSelfMatch?.id ?? null;
    if (finishedId !== null) {
      const nextMarked = new Set(markedSelfIds);
      nextMarked.delete(finishedId);
      markedSelfIds = nextMarked;
    }
    const targetRound = selfSimRound;
    activeSelfMatch = null;
    if (latestSubmittedView) {
      await persistAfterChange(latestSubmittedView);
      latestSubmittedView = null;
    }

    if (selfSimQueue.length > 0 && active) {
      const [nextMatch, ...rest] = selfSimQueue;
      selfSimQueue = rest;
      const fresh = active.matches.find((x) => x.id === nextMatch.id) ?? nextMatch;
      await openTournamentPreMatch(fresh);
      return;
    }

    selfSimRound = null;
    if (
      targetRound !== null &&
      active &&
      !active.finished &&
      active.matches.some((m) => m.round_order === targetRound && !m.played)
    ) {
      await simulateSelectedRound(targetRound);
    }
  }

  function cancelTournamentPreMatch() {
    preMatchOpen = false;
    lineupOpen = false;
    activeSelfMatch = null;
    selfSimQueue = [];
    selfSimRound = null;
  }

  async function startTournament(id: string) {
    busy = true;
    error = "";
    resetSelfSimState();
    try {
      const seed = Math.floor(Math.random() * 1e9) + 1;
      const view = await api.tournamentStart(id, seed);
      selectedRound = 1;
      tab = "groups";
      viewMode = "active";
      await persistAfterChange(view);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function openActiveTournament() {
    if (!active) return;
    syncDrafts(active);
    selectedRound = Math.min(active.current_round, lastGroupRoundOrder);
    tab = active.group_stage_complete ? "knockout" : "groups";
    viewMode = "active";
  }

  async function simulateSelectedRound(round?: number) {
    busy = true;
    error = "";
    try {
      const view = await api.tournamentSimulateRound(round);
      await persistAfterChange(view);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function saveManualResult(m: TournamentMatch) {
    const d = ensureDraft(m);
    const hg = Number.parseInt(d.home, 10);
    const ag = Number.parseInt(d.away, 10);
    if (Number.isNaN(hg) || Number.isNaN(ag) || hg < 0 || ag < 0 || hg > 20 || ag > 20) {
      error = "Bitte gültige Torzahlen zwischen 0 und 20 eingeben.";
      return;
    }
    const needsPenalty = m.knockout && hg === ag;
    busy = true;
    error = "";
    try {
      const view = await api.tournamentSetResult(
        m.id,
        hg,
        ag,
        needsPenalty ? d.penWinner || m.home_code : null,
      );
      await persistAfterChange(view);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  function decisionBadge(d?: DecisionType | null, m?: TournamentMatch): string {
    if (!d || d === "regular") return "";
    if (d === "extra_time") return "n. V.";
    if (d === "penalties") {
      if (m?.penalty_home != null && m?.penalty_away != null) {
        return `n. E. (${m.penalty_home}:${m.penalty_away})`;
      }
      return "n. E.";
    }
    return "";
  }

  function canEditMatch(m: TournamentMatch): boolean {
    if (!active) return false;
    if (!m.knockout) return !active.group_stage_complete;
    return m.round_order >= active.current_round;
  }

  function matchesForRound(roundOrder: number): TournamentMatch[] {
    if (!active) return [];
    return active.matches.filter((m) => m.round_order === roundOrder);
  }
</script>

<section class="space-y-4 pb-12 {viewMode === 'select' ? 'mx-auto w-full max-w-[1024px]' : ''}">
  <!-- Kompakte Modus-Kopfzeile -->
  <div
    class="hist-header relative flex flex-col justify-between gap-x-4 gap-y-2 px-4 py-2.5 sm:flex-row sm:items-center md:px-5 md:py-3"
    data-testid="historical-tournaments-header">
    <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
    <div class="flex min-w-0 flex-1 items-center gap-3">
      {#if viewMode === "active" && active}
        <TrophyLogo
          id={active.kind}
          size={36}
          framed
          title={active.kind === "world_cup" ? "FIFA WM-Pokal" : "UEFA EM-Pokal"} />
      {/if}
      <div class="min-w-0">
        <h2 class="text-lg font-bold leading-tight tracking-tight text-nv-on-dark md:text-xl">
          {#if viewMode === "active" && active}
            {active.name} · {active.host}
          {:else}
            Historische Turniere – WM &amp; EM
          {/if}
        </h2>
        <p class="mt-0.5 text-xs leading-snug text-nv-on-dark-mute md:text-[13px]">
          {#if viewMode === "active" && active}
            {active.format_label} · <strong class="text-nv-on-dark">{active.current_round_label}</strong>
          {:else}
            Originalteams und Originalgruppen aller Welt- und Europameisterschaften ab 1998.
          {/if}
        </p>
      </div>
    </div>

    {#if viewMode === "active"}
      <div class="flex shrink-0 flex-wrap items-center gap-2">
        <button
          type="button"
          class="fs27-btn-flat hist-header-btn"
          data-testid="hist-choose-tournament-btn"
          onclick={() => (viewMode = "select")}>
          Turnier wählen
        </button>
      </div>
    {/if}
  </div>

  {#if error}
    <div class="flex flex-wrap items-center justify-between gap-3 rounded-[2px] border border-nv-error bg-nv-error/15 px-4 py-3 text-sm font-bold text-nv-on-dark">
      <span>{error}</span>
      <button type="button" class="nv-btn-neutral min-h-9 px-3 py-1 text-xs" onclick={() => (error = "")}>
        Schließen
      </button>
    </div>
  {/if}

  {#if loading}
    <p class="text-nv-ash">Lade historische Turniere …</p>
  {:else if viewMode === "select"}
    <!-- Filter-Chips -->
    <div class="flex flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-center gap-1.5" role="tablist" aria-label="Turnier-Filter">
        {#each [
          ["all", `Alle (${catalog.length})`],
          ["world_cup", `Weltmeisterschaften (${catalog.filter((c) => c.kind === "world_cup").length})`],
          ["euro", `Europameisterschaften (${catalog.filter((c) => c.kind === "euro").length})`],
        ] as [key, label]}
          {@const selected = filter === key}
          <button
            type="button"
            role="tab"
            aria-selected={selected}
            class="fs27-pill {selected ? 'fs27-pill-active' : ''}"
            onclick={() => (filter = key as FilterKind)}>
            {label}
          </button>
        {/each}
      </div>
      <span class="text-xs text-nv-ash">
        Originalgruppen ab 1998 · Turnier wählen zum Starten
      </span>
    </div>

    <!-- Quadratische Turnier-Kacheln (4 nebeneinander auf Desktop) -->
    <div class="tourney-grid" data-testid="tourney-grid">
      {#each filteredCatalog as item (item.id)}
        {@const isRunning = active?.id === item.id}
        <article
          class="tourney-card {isRunning ? 'is-running' : ''} {item.kind === 'world_cup' ? 'is-wc' : 'is-euro'}"
          data-testid="tourney-card"
          data-tournament-id={item.id}>
          <div class="tourney-card-top">
            <div class="flex min-w-0 items-center gap-2">
              <TrophyLogo
                id={item.kind}
                size={28}
                title={item.kind === "world_cup" ? "WM-Pokal" : "EM-Pokal"} />
              <span
                class="tourney-kind-badge {item.kind === 'world_cup' ? 'is-wc' : 'is-euro'}">
                {item.kind === "world_cup" ? "WM" : "EM"}
              </span>
            </div>
            <span class="tourney-year nv-num">{item.year}</span>
          </div>

          <div class="tourney-card-body">
            <div class="flex items-center justify-between gap-1.5">
              <h3 class="tourney-title">{item.name}</h3>
              {#if isRunning}
                <span class="tourney-status-badge">
                  {active?.finished ? "Beendet" : "Aktiv"}
                </span>
              {/if}
            </div>
            <p class="tourney-host">{item.host}</p>
            <div class="tourney-meta nv-num">
              <span class="tourney-meta-chip">{item.team_count} Teams</span>
              <span class="tourney-meta-chip">{item.group_count} Gruppen</span>
            </div>
          </div>

          <div class="tourney-card-actions">
            {#if isRunning}
              <button
                type="button"
                class="tourney-btn tourney-btn-primary flex-1"
                onclick={openActiveTournament}>
                Fortsetzen
              </button>
              <button
                type="button"
                class="tourney-btn tourney-btn-neutral"
                disabled={busy}
                onclick={() => startTournament(item.id)}>
                Neu
              </button>
            {:else}
              <button
                type="button"
                class="tourney-btn tourney-btn-primary w-full"
                disabled={busy}
                onclick={() => startTournament(item.id)}>
                Turnier starten
              </button>
            {/if}
          </div>
        </article>
      {/each}
    </div>

    <p class="text-xs text-nv-ash">
      Datenquelle: OpenFootball (<code class="text-nv-on-dark-mute">openfootball/world-cup</code> &amp;
      <code class="text-nv-on-dark-mute">openfootball/euro</code>). Auto-Save erfolgt getrennt von der
      Saison-Simulation.
    </p>
  {:else if active}
    <!-- Sieger-Banner bei abgeschlossenem Turnier -->
    {#if active.finished && active.champion}
      <div class="relative rounded-[2px] border-2 border-nv-primary bg-[#121a08] p-5 md:p-6">
        <span class="absolute top-0 left-0 size-4 bg-nv-primary" aria-hidden="true"></span>
        <div class="flex flex-wrap items-center justify-between gap-4">
          <div class="flex min-w-0 items-center gap-4">
            <TrophyLogo
              id={active.kind}
              size={52}
              framed
              title={active.kind === "world_cup" ? "FIFA WM-Pokal" : "UEFA EM-Pokal"} />
            <div class="min-w-0 space-y-1.5">
              <span class="nv-badge border border-nv-primary bg-nv-primary text-nv-on-primary">
                Turniersieger · {active.name}
              </span>
              <h3 class="flex flex-wrap items-center gap-2.5 text-3xl font-bold tracking-tight text-nv-on-dark">
                <NationLogo code={active.champion.code} name={active.champion.name} size={34} />
                <span>{active.champion.name}</span>
                <span class="text-lg font-bold text-nv-primary">({active.champion.code})</span>
              </h3>
              <div class="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-nv-on-dark-mute nv-num">
                {#if finalMatch}
                  <span>
                    Finale: <strong class="text-nv-on-dark">{finalMatch.home_name} {finalMatch.home_goals}:{finalMatch.away_goals} {finalMatch.away_name}</strong>
                    {#if decisionBadge(finalMatch.decision, finalMatch)}
                      <span class="ml-1 text-nv-primary">{decisionBadge(finalMatch.decision, finalMatch)}</span>
                    {/if}
                  </span>
                {/if}
                {#if active.runner_up}
                  <span>Finalist: <strong class="text-nv-on-dark">{active.runner_up.name}</strong></span>
                {/if}
                {#if active.third_place}
                  <span>Platz 3: <strong class="text-nv-on-dark">{active.third_place.name}</strong></span>
                {/if}
              </div>
            </div>
          </div>
          <div class="flex flex-wrap gap-2">
            <button
              type="button"
              class="nv-btn-primary px-4 text-sm"
              disabled={busy}
              onclick={() => startTournament(active!.id)}>
              {active.name} neu starten
            </button>
          </div>
        </div>
      </div>
    {/if}

    <!-- Obere Leiste: exakt 4 Tabs (Gruppen · Spieltag · KO-Runde · Torschützen) + genau 1 grüner Button "Spieltag starten" -->
    <div
      class="flex flex-wrap items-center justify-between gap-3 border-b border-white/12 pb-3"
      data-testid="hist-active-toolbar">
      <div class="flex flex-wrap items-center gap-2" role="tablist" aria-label="Turnieransicht">
        <button
          type="button"
          role="tab"
          aria-selected={tab === "groups"}
          class="touch rounded-[2px] border px-4 text-sm font-bold transition-colors {tab === 'groups'
            ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
            : 'border-white/15 bg-nv-surface-elevated text-nv-on-dark hover:border-nv-primary/60'}"
          data-testid="hist-tab-groups"
          onclick={() => (tab = "groups")}>
          Gruppen
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "schedule"}
          class="touch rounded-[2px] border px-4 text-sm font-bold transition-colors {tab === 'schedule'
            ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
            : 'border-white/15 bg-nv-surface-elevated text-nv-on-dark hover:border-nv-primary/60'}"
          data-testid="hist-tab-schedule"
          onclick={() => {
            const maxAllowed = active!.group_stage_complete
              ? lastGroupRoundOrder
              : Math.min(active!.current_round, lastGroupRoundOrder);
            if (selectedRound > maxAllowed) {
              selectedRound = maxAllowed;
            }
            tab = "schedule";
          }}>
          Spieltag
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "knockout"}
          disabled={!active.group_stage_complete}
          aria-disabled={!active.group_stage_complete}
          title={active.group_stage_complete ? "K.o.-Runde anzeigen" : "Erst nach Abschluss der Gruppenphase verfügbar"}
          class="touch rounded-[2px] border px-4 text-sm font-bold transition-colors {!active.group_stage_complete
            ? 'cursor-not-allowed border-white/8 bg-[#121519] text-nv-ash/45 opacity-55'
            : tab === 'knockout'
              ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
              : 'border-white/15 bg-nv-surface-elevated text-nv-on-dark hover:border-nv-primary/60'}"
          data-testid="hist-tab-knockout"
          onclick={() => {
            if (active!.group_stage_complete) {
              tab = "knockout";
            }
          }}>
          KO-Runde
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "scorers"}
          class="touch rounded-[2px] border px-4 text-sm font-bold transition-colors {tab === 'scorers'
            ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
            : 'border-white/15 bg-nv-surface-elevated text-nv-on-dark hover:border-nv-primary/60'}"
          data-testid="hist-tab-scorers"
          onclick={() => (tab = "scorers")}>
          Torschützen
        </button>
      </div>

      {#if !active.finished}
        <button
          type="button"
          class="nv-btn-primary px-4 text-sm"
          disabled={busy}
          title="{active.current_round_label} starten"
          data-testid="hist-start-current-round-btn"
          onclick={() => startRound(active!.current_round)}>
          {#if busy}
            Simuliere …
          {:else if markedInCurrentRound > 0}
            Spieltag starten ({markedInCurrentRound} selbst)
          {:else}
            Spieltag starten
          {/if}
        </button>
      {/if}
    </div>

    {#if tab === "groups"}
      <!-- Gruppen-Grid -->
      <div class="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-4">
        {#each active.groups as g (g.group)}
          <div class="nv-panel overflow-hidden">
            <div class="flex items-center justify-between border-b border-white/12 bg-[#121212] px-3 py-2">
              <h3 class="text-sm font-bold uppercase tracking-wider text-nv-on-dark">
                Gruppe {g.group}
              </h3>
              <span class="text-[11px] font-bold text-nv-primary">
                Top 2 {active.best_thirds.length > 0 ? "+ beste 3." : "weiter"}
              </span>
            </div>
            <div class="overflow-x-auto">
            <table class="w-full text-left text-xs nv-num">
              <thead>
                <tr class="border-b border-white/10 text-[11px] uppercase text-nv-ash">
                  <th class="w-6 px-2 py-1.5">#</th>
                  <th class="px-1 py-1.5">Team</th>
                  <th class="w-7 px-1 py-1.5 text-right">Sp</th>
                  <th class="w-10 px-1 py-1.5 text-right">Tore</th>
                  <th class="w-8 px-1 py-1.5 text-right">Diff</th>
                  <th class="w-8 px-2 py-1.5 text-right">Pkt</th>
                </tr>
              </thead>
              <tbody>
                {#each g.rows as row (row.code)}
                  <tr
                    class="border-b border-white/8 last:border-b-0 {row.qualified
                      ? 'bg-nv-primary/10'
                      : ''}">
                    <td
                      class="px-2 py-1.5 font-bold {row.qualified
                        ? 'border-l-2 border-nv-primary text-nv-primary'
                        : 'text-nv-ash'}">
                      {row.rank}
                    </td>
                    <td class="max-w-0 px-1 py-0.5">
                      <button
                        type="button"
                        class="group flex min-h-9 w-full min-w-0 items-center gap-1.5 py-1.5 text-left transition-colors hover:text-nv-primary"
                        title="Kader von {row.name} ({row.code}) anzeigen"
                        onclick={() => openSquad(row.code, row.name)}>
                        <NationLogo code={row.code} name={row.name} size={18} />
                        <span class="truncate font-bold text-nv-on-dark underline-offset-2 group-hover:text-nv-primary group-hover:underline">
                          {row.name}
                        </span>
                      </button>
                    </td>
                    <td class="px-1 py-1.5 text-right text-nv-on-dark-mute">{row.played}</td>
                    <td class="px-1 py-1.5 text-right text-nv-on-dark-mute">
                      {row.goals_for}:{row.goals_against}
                    </td>
                    <td class="px-1 py-1.5 text-right text-nv-on-dark-mute">
                      {row.goal_diff > 0 ? `+${row.goal_diff}` : row.goal_diff}
                    </td>
                    <td class="px-2 py-1.5 text-right font-bold text-nv-on-dark">{row.points}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
            </div>
          </div>
        {/each}
      </div>

      {#if active.best_thirds.length > 0}
        <div class="nv-panel overflow-hidden">
          <div class="flex items-center justify-between border-b border-white/12 bg-[#121212] px-4 py-2.5">
            <h3 class="text-sm font-bold uppercase tracking-wider text-nv-on-dark">
              Wertung der Gruppendritten
            </h3>
            <span class="text-xs font-bold text-nv-primary">
              Top {active.format === "euro24" ? 4 : 8} qualifizieren sich
            </span>
          </div>
          <div class="overflow-x-auto">
            <table class="w-full text-left text-xs nv-num">
              <thead>
                <tr class="border-b border-white/10 text-[11px] uppercase text-nv-ash">
                  <th class="px-3 py-2">#</th>
                  <th class="px-2 py-2">Gr.</th>
                  <th class="px-2 py-2">Team</th>
                  <th class="px-2 py-2 text-right">Sp</th>
                  <th class="px-2 py-2 text-right">S</th>
                  <th class="px-2 py-2 text-right">U</th>
                  <th class="px-2 py-2 text-right">N</th>
                  <th class="px-2 py-2 text-right">Tore</th>
                  <th class="px-2 py-2 text-right">Diff</th>
                  <th class="px-3 py-2 text-right">Pkt</th>
                </tr>
              </thead>
              <tbody>
                {#each active.best_thirds as row (row.code)}
                  <tr class="border-b border-white/8 last:border-b-0 {row.qualified ? 'bg-nv-primary/10' : ''}">
                    <td class="px-3 py-1.5 font-bold {row.qualified ? 'border-l-2 border-nv-primary text-nv-primary' : 'text-nv-ash'}">
                      {row.rank}
                    </td>
                    <td class="px-2 py-1.5 font-bold text-nv-ash">{row.group}</td>
                    <td class="px-2 py-0.5">
                      <button
                        type="button"
                        class="inline-flex min-h-9 items-center gap-1.5 py-1.5 font-bold text-nv-on-dark underline-offset-2 hover:text-nv-primary hover:underline"
                        title="Kader von {row.name} anzeigen"
                        onclick={() => openSquad(row.code, row.name)}>
                        <NationLogo code={row.code} name={row.name} size={20} />
                        <span>{row.name}</span>
                        <span class="text-[10px] font-normal text-nv-ash">{row.code}</span>
                      </button>
                    </td>
                    <td class="px-2 py-1.5 text-right">{row.played}</td>
                    <td class="px-2 py-1.5 text-right">{row.won}</td>
                    <td class="px-2 py-1.5 text-right">{row.drawn}</td>
                    <td class="px-2 py-1.5 text-right">{row.lost}</td>
                    <td class="px-2 py-1.5 text-right">{row.goals_for}:{row.goals_against}</td>
                    <td class="px-2 py-1.5 text-right">{row.goal_diff > 0 ? `+${row.goal_diff}` : row.goal_diff}</td>
                    <td class="px-3 py-1.5 text-right font-bold text-nv-on-dark">{row.points}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        </div>
      {/if}
    {:else if tab === "schedule"}
      <!-- Spieltag-Auswahl (zukünftige Spieltage ausgegraut/disabled) -->
      <div class="flex flex-wrap items-center gap-2" data-testid="hist-round-pills">
        {#each groupRounds as r (r.round_order)}
          {@const isSelected = selectedRound === r.round_order}
          {@const isLocked = isRoundLocked(r.round_order)}
          {@const rMarked = markedCountForRound(r.round_order)}
          <button
            type="button"
            disabled={isLocked}
            aria-disabled={isLocked}
            aria-pressed={isSelected}
            class="touch rounded-[2px] border px-3 text-xs font-bold transition-colors nv-num {isLocked
              ? 'cursor-not-allowed border-white/8 bg-[#121519] text-nv-ash/45 opacity-50'
              : isSelected
                ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                : 'border-white/15 bg-nv-surface-elevated text-nv-on-dark hover:border-nv-primary/60'}"
            data-testid="hist-round-btn"
            data-round-order={r.round_order}
            onclick={() => {
              if (!isLocked) selectedRound = r.round_order;
            }}>
            {roundButtonLabel(r)}
            {#if r.complete}
              <span class="ml-1 opacity-80" aria-hidden="true">✓</span>
            {/if}
            {#if rMarked > 0}
              <span
                class="ml-1.5 inline-block rounded-[2px] px-1 text-[10px] font-black {isSelected
                  ? 'bg-black/25 text-black'
                  : 'bg-[#76B900] text-[#0B0D0F]'}">
                ● {rMarked}
              </span>
            {/if}
          </button>
        {/each}
      </div>

      <!-- Offene Spiele der gewählten Runde: FS27-Kachel-Auswahl (KI-SIM ↔ ● SELBST) -->
      {#if selectedRoundOpenMatches.length > 0}
        <div class="space-y-3">
          <div class="text-xs text-[#c7cfd7]">
            {#if markedInCurrentRound > 0}
              <strong class="text-[#76B900]">{markedInCurrentRound}</strong>
              {markedInCurrentRound === 1 ? "Partie" : "Partien"} zum Selbst-Simulieren markiert · übrige per KI
            {:else}
              Spiele anklicken zum Selbst-Simulieren (KI-SIM ↔ ● SELBST)
            {/if}
          </div>

          <div class="hist-md-grid" data-testid="hist-matchday-grid">
            {#each selectedRoundOpenMatches as m (m.id)}
              {@const isSelf = markedSelfIds.has(m.id)}
              <button
                type="button"
                class="hist-md-tile {isSelf ? 'is-self' : ''}"
                data-testid="hist-match-tile-open"
                data-match-id={m.id}
                data-mode={isSelf ? "self" : "ai"}
                aria-pressed={isSelf}
                onclick={() => toggleMatchSelection(m)}>
                <div class="hist-md-top">
                  <span class="truncate">
                    {#if m.group}
                      Gruppe {m.group}
                    {:else}
                      {m.bracket_slot ?? m.round_label}
                    {/if}
                  </span>
                  <span class="hist-md-badge">{isSelf ? "● SELBST" : "KI-SIM"}</span>
                </div>
                <div class="hist-md-teams">
                  <span class="hist-md-team">
                    <NationLogo code={m.home_code} name={m.home_name} size={18} />
                    <span class="truncate">{m.home_name}</span>
                  </span>
                  <span class="vs">vs</span>
                  <span class="hist-md-team">
                    <NationLogo code={m.away_code} name={m.away_name} size={18} />
                    <span class="truncate">{m.away_name}</span>
                  </span>
                </div>
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <!-- Gespielte Partien der gewählten Runde (Ergebnisse, Torschützen & Spielberichte) -->
      {#if selectedRoundPlayedMatches.length > 0}
        <div class="grid grid-cols-1 gap-3 lg:grid-cols-2" data-testid="hist-played-matches">
          {#each selectedRoundPlayedMatches as m (m.id)}
            {@const draft = drafts[m.id] ?? { home: m.home_goals != null ? String(m.home_goals) : "", away: m.away_goals != null ? String(m.away_goals) : "", penWinner: m.winner_code ?? m.home_code }}
            {@const editable = canEditMatch(m)}
            {@const draftDraw = m.knockout && draft.home !== "" && draft.away !== "" && Number.parseInt(draft.home, 10) === Number.parseInt(draft.away, 10)}
            <div class="nv-panel flex flex-col gap-3 p-4" data-testid="hist-match-card-played" data-match-id={m.id}>
              <div class="flex items-center justify-between gap-2 text-xs">
                <span class="nv-badge border border-white/15 bg-[#121212] text-nv-ash">
                  {#if m.group}
                    Gruppe {m.group}
                  {:else}
                    {m.bracket_slot ?? m.round_label}
                  {/if}
                </span>
                <span class="nv-badge border border-nv-primary/40 bg-nv-primary/15 text-nv-primary">
                  Beendet {decisionBadge(m.decision, m)}
                </span>
              </div>

              <div class="grid grid-cols-[1fr_auto_1fr] items-center gap-3">
                <div class="text-right">
                  <button
                    type="button"
                    class="inline-flex min-h-9 items-center justify-end gap-2 py-1 text-right text-sm font-bold underline-offset-2 hover:text-nv-primary hover:underline {m.winner_code === m.home_code ? 'text-nv-primary' : 'text-nv-on-dark'}"
                    title="Kader von {m.home_name} anzeigen"
                    onclick={() => openSquad(m.home_code, m.home_name)}>
                    <span>{m.home_name}</span>
                    <NationLogo code={m.home_code} name={m.home_name} size={22} />
                  </button>
                  <div class="text-[11px] text-nv-ash">{m.home_code}</div>
                </div>

                <div
                  class="nv-num min-w-20 rounded-[2px] border border-white/15 bg-[#101010] px-3 py-1.5 text-center text-lg font-bold text-nv-on-dark"
                  data-testid="hist-match-score">
                  {m.home_goals} : {m.away_goals}
                </div>

                <div class="text-left">
                  <button
                    type="button"
                    class="inline-flex min-h-9 items-center justify-start gap-2 py-1 text-left text-sm font-bold underline-offset-2 hover:text-nv-primary hover:underline {m.winner_code === m.away_code ? 'text-nv-primary' : 'text-nv-on-dark'}"
                    title="Kader von {m.away_name} anzeigen"
                    onclick={() => openSquad(m.away_code, m.away_name)}>
                    <NationLogo code={m.away_code} name={m.away_name} size={22} />
                    <span>{m.away_name}</span>
                  </button>
                  <div class="text-[11px] text-nv-ash">{m.away_code}</div>
                </div>
              </div>

              {#if (m.events?.length ?? 0) > 0}
                {@const goals = goalEvents(m)}
                {@const cards = cardEvents(m)}
                {@const isExpanded = Boolean(expandedMatchIds[m.id])}
                <div class="space-y-2 border-t border-white/10 pt-2">
                  {#if goals.length > 0}
                    <div class="grid grid-cols-2 gap-2 text-xs">
                      <div class="space-y-1 text-right">
                        {#each goals.filter((e) => (e.team_code === m.home_code) !== Boolean(e.own_goal)) as ev, idx (idx)}
                          <div class="flex items-center justify-end gap-1.5">
                            <span class="truncate font-semibold text-nv-on-dark">
                              {ev.player_name}{#if ev.own_goal} (ET){:else if ev.penalty} (E){/if}
                            </span>
                            <span class="nv-num shrink-0 text-[11px] font-bold text-nv-primary">{ev.minute}'</span>
                          </div>
                        {/each}
                      </div>
                      <div class="space-y-1 text-left">
                        {#each goals.filter((e) => (e.team_code === m.away_code) !== Boolean(e.own_goal)) as ev, idx (idx)}
                          <div class="flex items-center justify-start gap-1.5">
                            <span class="nv-num shrink-0 text-[11px] font-bold text-nv-primary">{ev.minute}'</span>
                            <span class="truncate font-semibold text-nv-on-dark">
                              {ev.player_name}{#if ev.own_goal} (ET){:else if ev.penalty} (E){/if}
                            </span>
                          </div>
                        {/each}
                      </div>
                    </div>
                  {/if}

                  <div class="flex items-center justify-between gap-2">
                    <button
                      type="button"
                      class="inline-flex min-h-9 items-center py-1.5 text-xs font-bold text-nv-primary underline-offset-2 hover:underline"
                      aria-expanded={isExpanded}
                      onclick={() => toggleMatchReport(m.id)}>
                      {isExpanded ? "▾ Spielbericht ausblenden" : "▸ Spielbericht & Ereignisse"}
                    </button>
                    <span class="text-[11px] text-nv-ash nv-num">
                      {goals.length} {goals.length === 1 ? "Tor" : "Tore"} · {cards.length} {cards.length === 1 ? "Karte" : "Karten"}
                    </span>
                  </div>

                  {#if isExpanded}
                    <div class="space-y-1.5 rounded-[2px] border border-white/10 bg-[#0d0d0d] p-2.5 text-xs">
                      {#each m.events ?? [] as ev, idx (idx)}
                        <div class="flex items-center justify-between gap-2 border-b border-white/5 pb-1 last:border-b-0 last:pb-0">
                          <div class="flex min-w-0 items-center gap-2">
                            <span class="nv-num w-8 shrink-0 font-bold text-nv-primary">{ev.minute}'</span>
                            <PlayerAvatar imageKey={ev.image_key} name={ev.player_name} size={22} />
                            <div class="min-w-0">
                              <span class="font-bold text-nv-on-dark">{ev.player_name}</span>
                              {#if ev.kind === "goal"}
                                <span class="ml-1 text-nv-primary">
                                  Tor{#if ev.own_goal} (Eigentor){:else if ev.penalty} (Elfmeter){/if}
                                </span>
                                {#if ev.assist_name}
                                  <span class="ml-1 text-nv-ash">· Vorlage: {ev.assist_name}</span>
                                {/if}
                              {:else if ev.kind === "yellow_card"}
                                <span class="ml-1 font-bold text-nv-warning-bright">Gelbe Karte</span>
                              {:else if ev.kind === "red_card"}
                                <span class="ml-1 font-bold text-nv-error">Rote Karte</span>
                              {:else if ev.kind === "substitution"}
                                <span class="ml-1 text-nv-on-dark-mute">
                                  Wechsel → <strong class="text-nv-on-dark">{ev.player_in_name ?? ""}</strong>
                                </span>
                              {:else if ev.kind === "injury"}
                                <span class="ml-1 font-bold text-nv-warning-bright">Verletzung</span>
                              {:else}
                                <span class="ml-1 text-nv-ash">Elfmeter verschossen</span>
                              {/if}
                            </div>
                          </div>
                          <span class="nv-badge shrink-0 border border-white/12 bg-[#141414] text-[10px] text-nv-ash">
                            {ev.team_code}
                          </span>
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>
              {/if}

              {#if m.stats}
                <div class="flex flex-wrap items-center justify-between gap-2 border-t border-white/10 pt-2 text-[11px] text-nv-ash nv-num">
                  <span>Chancen: {m.stats.home_chances}:{m.stats.away_chances}</span>
                  <span>Zweikämpfe: {m.stats.home_duels_pct}% : {m.stats.away_duels_pct}%</span>
                  <span>Gelb: {m.stats.home_yellow}:{m.stats.away_yellow}{#if m.stats.home_red + m.stats.away_red > 0} · Rot: {m.stats.home_red}:{m.stats.away_red}{/if}</span>
                </div>
              {/if}

              {#if editable}
                <div class="flex flex-wrap items-center justify-between gap-2 border-t border-white/10 pt-2.5">
                  <div class="flex flex-wrap items-center gap-1.5">
                    <input
                      type="number"
                      min="0"
                      max="20"
                      aria-label="Tore {m.home_name}"
                      placeholder="0"
                      class="touch nv-num w-14 rounded-[2px] border border-white/20 bg-[#0d0d0d] px-2 text-center text-sm font-bold text-nv-on-dark"
                      value={draft.home}
                      oninput={(e) => {
                        const cur = ensureDraft(m);
                        cur.home = (e.currentTarget as HTMLInputElement).value;
                      }}
                    />
                    <span class="font-bold text-nv-ash">:</span>
                    <input
                      type="number"
                      min="0"
                      max="20"
                      aria-label="Tore {m.away_name}"
                      placeholder="0"
                      class="touch nv-num w-14 rounded-[2px] border border-white/20 bg-[#0d0d0d] px-2 text-center text-sm font-bold text-nv-on-dark"
                      value={draft.away}
                      oninput={(e) => {
                        const cur = ensureDraft(m);
                        cur.away = (e.currentTarget as HTMLInputElement).value;
                      }}
                    />
                    {#if draftDraw}
                      <select
                        aria-label="Sieger Elfmeterschießen"
                        class="touch rounded-[2px] border border-nv-primary bg-[#0d0d0d] px-2 text-xs font-bold text-nv-on-dark"
                        value={draft.penWinner}
                        onchange={(e) => {
                          const cur = ensureDraft(m);
                          cur.penWinner = (e.currentTarget as HTMLSelectElement).value;
                        }}>
                        <option value={m.home_code}>n. E. {m.home_code}</option>
                        <option value={m.away_code}>n. E. {m.away_code}</option>
                      </select>
                    {/if}
                    <button
                      type="button"
                      class="nv-btn-neutral px-3 text-xs"
                      disabled={busy}
                      onclick={() => saveManualResult(m)}>
                      Korrigieren
                    </button>
                  </div>
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    {:else if tab === "knockout"}
      <!-- K.o.-Runden-Ansicht -->
      {#if active.group_stage_complete}
        <div class="space-y-3">
          {#if !active.finished}
            <div class="text-xs text-[#c7cfd7]">
              {#if markedInCurrentRound > 0}
                <strong class="text-[#76B900]">{markedInCurrentRound}</strong>
                {markedInCurrentRound === 1 ? "Partie" : "Partien"} zum Selbst-Simulieren markiert · übrige per KI
              {:else}
                KI-SIM anklicken zum Selbst-Simulieren (KI-SIM ↔ ● SELBST)
              {/if}
            </div>
          {/if}

          <div class="grid grid-cols-1 gap-4 lg:grid-cols-2 xl:grid-cols-4">
            {#each knockoutRounds as r (r.round_order)}
              <div class="space-y-3">
                <div class="flex items-center justify-between border-b border-nv-primary/50 pb-2">
                  <h3 class="text-sm font-bold uppercase tracking-wider text-nv-on-dark">{r.label}</h3>
                  <span class="nv-badge nv-num border border-white/15 bg-[#121212] text-nv-ash">
                    {r.played_matches}/{r.total_matches}
                  </span>
                </div>

                {#each matchesForRound(r.round_order) as m (m.id)}
                  {@const isFinal = m.stage === "final"}
                  {@const isSelf = !m.played && markedSelfIds.has(m.id)}
                  <div
                    class="nv-panel space-y-2 p-3 {isSelf
                      ? 'hist-ko-self'
                      : isFinal
                        ? 'border-nv-primary bg-[#121a08]'
                        : ''}"
                    data-match-id={m.id}>
                    <div class="flex items-center justify-between gap-2 text-[11px]">
                      <span class="font-bold uppercase tracking-wider text-nv-ash">
                        {m.bracket_slot ?? r.label}
                      </span>
                      {#if m.played && decisionBadge(m.decision, m)}
                        <span class="font-bold text-nv-primary">{decisionBadge(m.decision, m)}</span>
                      {:else if !m.played}
                        <button
                          type="button"
                          class="hist-md-badge hist-ko-badge {isSelf ? 'is-self' : ''}"
                          data-testid="hist-ko-match-toggle"
                          data-match-id={m.id}
                          data-mode={isSelf ? "self" : "ai"}
                          aria-pressed={isSelf}
                          onclick={() => toggleMatchSelection(m)}>
                          {isSelf ? "● SELBST" : "KI-SIM"}
                        </button>
                      {/if}
                    </div>

                    <div class="space-y-1 text-sm nv-num">
                      <div
                        class="flex items-center justify-between rounded-[2px] px-2 py-1 {m.winner_code === m.home_code
                          ? 'bg-nv-primary/15 font-bold text-nv-on-dark'
                          : 'bg-[#101010] text-nv-on-dark-mute'}">
                        <button
                          type="button"
                          class="inline-flex min-h-9 min-w-0 items-center gap-1.5 py-1 text-left underline-offset-2 hover:text-nv-primary hover:underline"
                          title="Kader von {m.home_name} anzeigen"
                          onclick={() => openSquad(m.home_code, m.home_name)}>
                          <NationLogo code={m.home_code} name={m.home_name} size={18} />
                          <span class="truncate">{m.home_name}</span>
                        </button>
                        <span class="ml-2 font-bold text-nv-on-dark">
                          {m.played ? m.home_goals : "–"}
                        </span>
                      </div>
                      <div
                        class="flex items-center justify-between rounded-[2px] px-2 py-1 {m.winner_code === m.away_code
                          ? 'bg-nv-primary/15 font-bold text-nv-on-dark'
                          : 'bg-[#101010] text-nv-on-dark-mute'}">
                        <button
                          type="button"
                          class="inline-flex min-h-9 min-w-0 items-center gap-1.5 py-1 text-left underline-offset-2 hover:text-nv-primary hover:underline"
                          title="Kader von {m.away_name} anzeigen"
                          onclick={() => openSquad(m.away_code, m.away_name)}>
                          <NationLogo code={m.away_code} name={m.away_name} size={18} />
                          <span class="truncate">{m.away_name}</span>
                        </button>
                        <span class="ml-2 font-bold text-nv-on-dark">
                          {m.played ? m.away_goals : "–"}
                        </span>
                      </div>
                    </div>

                    {#if m.played && goalEvents(m).length > 0}
                      <div class="space-y-0.5 border-t border-white/10 pt-1.5 text-[11px] text-nv-on-dark-mute">
                        {#each goalEvents(m) as ev, idx (idx)}
                          <div class="flex items-center justify-between gap-1.5">
                            <span class="truncate">
                              <span class="nv-num font-bold text-nv-primary">{ev.minute}'</span>
                              {ev.player_name}{#if ev.penalty} (E){/if}
                            </span>
                            <span class="shrink-0 text-[10px] text-nv-ash">{ev.team_code}</span>
                          </div>
                        {/each}
                      </div>
                    {/if}
                  </div>
                {/each}
              </div>
            {/each}
          </div>
        </div>
      {/if}
    {:else if tab === "scorers"}
      <!-- Turnier-Torschützenliste -->
      <div class="nv-panel overflow-hidden">
        <div class="flex items-center justify-between border-b border-white/12 bg-[#121212] px-4 py-2.5">
          <h3 class="text-sm font-bold uppercase tracking-wider text-nv-on-dark">
            Torschützenliste
          </h3>
          <span class="text-xs text-nv-ash">
            Echte Nationalspieler aus den Turnierkadern
          </span>
        </div>
        {#if (active.top_scorers?.length ?? 0) === 0}
          <p class="p-6 text-center text-sm text-nv-ash">
            Noch keine Tore gefallen – simuliere die erste Runde, um die Torschützenliste zu füllen.
          </p>
        {:else}
          <div class="scroll-x">
            <table class="data-table">
              <thead>
                <tr>
                  <th class="num w-10">#</th>
                  <th>Spieler</th>
                  <th>Pos</th>
                  <th>Nationalteam</th>
                  <th class="num">Tore</th>
                  <th class="num">Vorlagen</th>
                </tr>
              </thead>
              <tbody>
                {#each active.top_scorers ?? [] as row, idx (row.team_code + "_" + row.player_key)}
                  <tr>
                    <td class="num font-bold {idx === 0 ? 'text-nv-primary' : 'text-nv-ash'}">{idx + 1}</td>
                    <td>
                      <div class="flex items-center gap-2">
                        <PlayerAvatar imageKey={row.image_key} name={row.player_name} size={26} />
                        <span class="font-bold text-nv-on-dark">{row.player_name}</span>
                      </div>
                    </td>
                    <td>
                      <span class="nv-badge {positionBadgeClass(row.position)}" title={positionLabel(row.position)}>
                        {row.position}
                      </span>
                    </td>
                    <td>
                      <button
                        type="button"
                        class="inline-flex min-h-9 items-center gap-2 py-1 font-bold text-nv-on-dark underline-offset-2 hover:text-nv-primary hover:underline"
                        title="Kader von {row.team_name} anzeigen"
                        onclick={() => openSquad(row.team_code, row.team_name)}>
                        <NationLogo code={row.team_code} name={row.team_name} size={20} />
                        <span>{row.team_name}</span>
                        <span class="text-[11px] font-normal text-nv-ash">{row.team_code}</span>
                      </button>
                    </td>
                    <td class="num font-bold text-nv-primary">{row.goals}</td>
                    <td class="num text-nv-on-dark-mute">{row.assists}</td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {/if}
      </div>
    {/if}
  {/if}

  {#if active && squadModalTeam}
    <TournamentSquadModal
      tournamentId={active.id}
      teamCode={squadModalTeam.code}
      teamName={squadModalTeam.name}
      onloaded={() => onachievements?.()}
      onclose={() => (squadModalTeam = null)} />
  {/if}

  <!-- Pre-Match-Anpfiff-Dialog für selbst simulierte Turnierspiele -->
  {#if preMatchOpen && active && activeSelfMatch}
    {@const idxInQueue = queueTotal - selfSimQueue.length}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/82 p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="hist-prematch-title"
      data-testid="pre-match-modal">
      <div class="relative w-full max-w-lg border border-[#76B900] bg-[#14181D] p-5 text-[#F4F6F8]">
        <span class="absolute top-0 left-0 size-3 bg-[#76B900]" aria-hidden="true"></span>
        <div class="mb-3 flex items-center justify-between gap-2">
          <div>
            <div class="fs27-kicker">
              Selbst-Simulation · Partie {idxInQueue} von {queueTotal}
            </div>
            <h3 id="hist-prematch-title" class="fs27-head" style="margin: 0; font-size: 16px;">
              {active.name} · {activeSelfMatch.group
                ? `Gruppe ${activeSelfMatch.group}`
                : (activeSelfMatch.bracket_slot ?? activeSelfMatch.round_label)}
            </h3>
          </div>
          <button
            type="button"
            class="fs27-btn-flat min-h-8 px-2.5 py-1 text-[11px]"
            aria-label="Abbrechen"
            onclick={cancelTournamentPreMatch}>
            ✕
          </button>
        </div>

        <div class="mb-3 flex flex-wrap items-center justify-center gap-3 border border-[#2B333B] bg-[#0D1014] p-4">
          <div class="flex items-center gap-2 font-bold">
            <NationLogo code={activeSelfMatch.home_code} name={activeSelfMatch.home_name} size={28} />
            <span>{activeSelfMatch.home_name}</span>
          </div>
          <span class="bg-[#76B900] px-3 py-1 text-base font-black text-[#0B0D0F]">VS</span>
          <div class="flex items-center gap-2 font-bold">
            <span>{activeSelfMatch.away_name}</span>
            <NationLogo code={activeSelfMatch.away_code} name={activeSelfMatch.away_name} size={28} />
          </div>
        </div>

        <div class="mb-3 flex flex-wrap items-center justify-between gap-2 border border-[#2B333B] bg-[#101418] px-3 py-2 text-xs">
          <span class="text-[#9AA4AE]">
            {#if activeLineupOptions?.home.is_custom || activeLineupOptions?.away.is_custom}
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

        <div class="flex justify-end pt-1">
          <button
            type="button"
            class="fs27-cta"
            disabled={loadingSelfSetup}
            data-testid="kickoff-btn"
            onclick={startTournamentKickoff}>
            {loadingSelfSetup ? "Kader wird geladen …" : "Anpfiff ▶"}
          </button>
        </div>
      </div>
    </div>
  {/if}

  {#if lineupOpen && activeSelfMatch}
    <LineupModal
      matchId={activeSelfMatch.id}
      initialSide="home"
      tournamentMode={true}
      homeCode={activeSelfMatch.home_code}
      awayCode={activeSelfMatch.away_code}
      onclose={() => (lineupOpen = false)}
      onsaved={handleTournamentLineupSaved} />
  {/if}

  {#if manualLiveOpen && activeSelfMatch && activeSelfMatchView}
    <ManualMatchModal
      match={activeSelfMatchView}
      squads={selfSquads}
      logoKind="nation"
      homeCode={activeSelfMatch.home_code}
      awayCode={activeSelfMatch.away_code}
      defaultHomeStarterIds={activeLineupOptions?.home.starter_ids ?? []}
      defaultAwayStarterIds={activeLineupOptions?.away.starter_ids ?? []}
      onopenlineup={() => (lineupOpen = true)}
      onsubmit={async (evs, winId) => {
        const updatedView = await api.tournamentSubmitMatch(activeSelfMatch!.id, evs, winId);
        latestSubmittedView = updatedView;
        const um = updatedView.matches.find((x) => x.id === activeSelfMatch!.id);
        return {
          home_goals: um?.home_goals ?? 0,
          away_goals: um?.away_goals ?? 0,
        };
      }}
      onfinished={handleTournamentManualFinished} />
  {/if}
</section>

<style>
  .hist-md-grid {
    width: 100%;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }

  .hist-md-tile {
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
    transition:
      border-color 140ms ease,
      background-color 140ms ease;
  }

  .hist-md-tile:hover {
    border-color: #76b900;
  }

  .hist-md-tile.is-self {
    background: rgba(118, 185, 0, 0.19);
    border-color: #76b900;
    box-shadow: inset 3px 0 0 #76b900;
  }

  .hist-md-top {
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

  .hist-md-badge {
    padding: 2px 6px;
    font-size: 9.5px;
    font-weight: 800;
    background: #232a31;
    color: #9aa4ae;
    flex-shrink: 0;
    border: 0;
    cursor: pointer;
  }

  .hist-ko-badge {
    min-height: 26px;
    padding: 3px 9px;
    border: 1px solid #39434d;
    border-radius: 2px;
    color: #cfd6de;
    transition:
      border-color 140ms ease,
      background-color 140ms ease,
      color 140ms ease;
  }

  .hist-ko-badge:hover {
    border-color: #76b900;
    color: #f4f6f8;
  }

  .hist-md-tile.is-self .hist-md-badge,
  .hist-md-badge.is-self {
    background: #76b900;
    border-color: #76b900;
    color: #0b0d0f;
  }

  .hist-ko-self {
    border-color: #76b900 !important;
    background: rgba(118, 185, 0, 0.14) !important;
    box-shadow: inset 3px 0 0 #76b900;
  }

  .hist-md-teams {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 5px;
    font-size: 12px;
    font-weight: 700;
    color: #f4f6f8;
    min-width: 0;
  }

  .hist-md-team {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    min-width: 0;
    flex: 1;
  }

  .hist-md-teams .vs {
    color: #76b900;
    font-size: 10px;
    font-weight: 800;
    flex-shrink: 0;
  }

  @media (max-width: 900px) {
    .hist-md-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }

  @media (max-width: 520px) {
    .hist-md-grid {
      grid-template-columns: 1fr;
    }
  }

  .hist-header {
    background: rgba(20, 24, 29, 0.94);
    border: 1px solid #2b333b;
    border-radius: 2px;
  }

  .hist-header-btn {
    min-height: 34px;
    padding: 5px 12px;
    font-size: 11px;
  }

  .tourney-grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 12px;
  }

  .tourney-card {
    position: relative;
    aspect-ratio: 1 / 1;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 10px;
    padding: 14px;
    background: rgba(20, 24, 29, 0.94);
    border: 1px solid #2b333b;
    border-top: 2px solid #3a4552;
    border-radius: 2px;
    transition:
      border-color 140ms ease,
      background-color 140ms ease,
      transform 140ms ease;
  }

  .tourney-card.is-wc {
    border-top-color: #76b900;
  }

  .tourney-card.is-running {
    border-color: #76b900;
    border-top-color: #76b900;
    background: rgba(22, 30, 18, 0.95);
  }

  .tourney-card:hover {
    border-color: #76b900;
    border-top-color: #8ee000;
    background: rgba(25, 31, 38, 0.98);
    transform: translateY(-2px);
  }

  .tourney-card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-shrink: 0;
  }

  .tourney-kind-badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 2px 7px;
    border-radius: 2px;
    font-size: 10.5px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: #12161b;
    color: #d6dce2;
  }

  .tourney-kind-badge.is-wc {
    border-color: rgba(118, 185, 0, 0.55);
    background: rgba(118, 185, 0, 0.16);
    color: #9be214;
  }

  .tourney-year {
    font-size: 16px;
    font-weight: 900;
    letter-spacing: 0.02em;
    color: #f4f6f8;
  }

  .tourney-card-body {
    flex: 1 1 auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 6px;
  }

  .tourney-title {
    margin: 0;
    font-size: 19px;
    font-weight: 900;
    line-height: 1.15;
    letter-spacing: -0.01em;
    color: #f4f6f8;
  }

  .tourney-status-badge {
    display: inline-flex;
    align-items: center;
    padding: 2px 6px;
    border-radius: 2px;
    background: #76b900;
    color: #0b0d0f;
    font-size: 10px;
    font-weight: 900;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .tourney-host {
    margin: 0;
    font-size: 12.5px;
    font-weight: 600;
    line-height: 1.3;
    color: #9aa4ae;
    word-break: break-word;
  }

  .tourney-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
    margin-top: 2px;
  }

  .tourney-meta-chip {
    display: inline-flex;
    align-items: center;
    padding: 2px 7px;
    border-radius: 2px;
    border: 1px solid #2b333b;
    background: #101419;
    font-size: 11px;
    font-weight: 700;
    color: #b8c2cc;
    white-space: nowrap;
  }

  .tourney-card-actions {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
  }

  .tourney-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-height: 36px;
    padding: 6px 10px;
    border-radius: 2px;
    font-size: 12px;
    font-weight: 800;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    cursor: pointer;
    white-space: nowrap;
    transition:
      background-color 140ms ease,
      border-color 140ms ease,
      color 140ms ease;
  }

  .tourney-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .tourney-btn-primary {
    background: #76b900;
    border: 1px solid #76b900;
    color: #0b0d0f;
  }

  .tourney-btn-primary:hover:not(:disabled) {
    background: #87cf00;
    border-color: #87cf00;
  }

  .tourney-btn-neutral {
    background: #1c2127;
    border: 1px solid #2e3740;
    color: #e3e8ee;
  }

  .tourney-btn-neutral:hover:not(:disabled) {
    border-color: #76b900;
    color: #f4f6f8;
  }

  @media (max-width: 960px) {
    .tourney-grid {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 10px;
    }

    .tourney-card {
      padding: 12px;
      gap: 8px;
    }

    .tourney-title {
      font-size: 17px;
    }

    .tourney-host {
      font-size: 12px;
    }
  }

  @media (max-width: 580px) {
    .tourney-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 8px;
    }

    .tourney-card {
      padding: 10px;
      gap: 6px;
    }

    .tourney-title {
      font-size: 15px;
    }

    .tourney-year {
      font-size: 14px;
    }

    .tourney-host {
      font-size: 11px;
    }

    .tourney-meta-chip {
      font-size: 10px;
      padding: 1px 5px;
    }

    .tourney-btn {
      min-height: 32px;
      padding: 4px 8px;
      font-size: 11px;
    }
  }
</style>
