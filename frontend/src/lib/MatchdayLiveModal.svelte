<script lang="ts">
  import { onDestroy, untrack } from "svelte";
  import { flip } from "svelte/animate";
  import Logo from "./Logo.svelte";
  import MatchReportModal from "./MatchReportModal.svelte";
  import type { LiveSimMatch, MatchReportEvent, StepResultsView } from "./api";
  import { sortCompetitionsWithCupsLast } from "./competitionMeta";
  import { formatDateDMY } from "./format";
  import {
    formatHalfDuration,
    getSimHalfDurationSeconds,
    getSimMoveEventMatchesToTop,
  } from "./settings";

  type Phase = "first_half" | "halftime" | "second_half" | "fulltime";

  let {
    stepResults,
    simulatedMatchIds,
    initialLeagueId = "",
    seasonOver = false,
    onfulltime,
    oncomplete,
  }: {
    stepResults: StepResultsView;
    simulatedMatchIds: Set<number>;
    initialLeagueId?: string;
    seasonOver?: boolean;
    onfulltime?: () => void;
    oncomplete: () => void;
  } = $props();

  const halfDurationSeconds = getSimHalfDurationSeconds();
  const halfDurationMs = halfDurationSeconds * 1000;
  const moveEventMatchesToTop = getSimMoveEventMatchesToTop();
  const FLASH_DURATION_MS = 2500;

  function isSimulatedMatch(m: LiveSimMatch): boolean {
    if (simulatedMatchIds.size > 0) {
      return simulatedMatchIds.has(m.id);
    }
    return !m.manual;
  }

  const allMatches = $derived(stepResults.matches);
  const simulatedMatches = $derived(allMatches.filter(isSimulatedMatch));
  const manualMatches = $derived(allMatches.filter((m) => !isSimulatedMatch(m)));

  const initialHasSim = untrack(() => stepResults.matches.some(isSimulatedMatch));
  const initialActiveComp = untrack(() =>
    initialLeagueId &&
    stepResults.matches.some((m) => m.league_id === initialLeagueId)
      ? initialLeagueId
      : "",
  );

  const prefersReducedMotion =
    typeof window !== "undefined" &&
    typeof window.matchMedia === "function" &&
    window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  // Falls alle Partien bereits manuell getickert wurden, direkt Gesamtübersicht zeigen.
  let phase = $state<Phase>(initialHasSim ? "first_half" : "fulltime");
  let fulltimeNotified = false;

  $effect(() => {
    if (phase === "fulltime" && !fulltimeNotified) {
      fulltimeNotified = true;
      onfulltime?.();
    }
  });

  let currentMinute = $state(initialHasSim ? 0 : 90);
  let halfElapsedMs = $state(initialHasSim ? 0 : halfDurationMs);
  let paused = $state(initialHasSim && prefersReducedMotion);
  let expandedMatchId = $state<number | null>(null);
  let reportMatchId = $state<number | null>(null);

  // Filter: übernimmt initialen Wettbewerb aus Matchday, falls in diesem Schritt aktiv
  let activeCompId = $state(initialActiveComp);

  // Flash-Animationen & dynamische Move-to-Top-Sortierung bei jedem neuen Live-Ereignis
  let eventFlashUntil = $state<Record<number, number>>({});
  let goalFlashUntil = $state<Record<number, number>>({});
  let redFlashUntil = $state<Record<number, number>>({});
  let lastEventSeq = $state<Record<number, number>>({});
  let lastEventKind = $state<Record<number, MatchReportEvent["type"]>>({});
  let nowTs = $state(Date.now());

  let eventSeqCounter = 0;
  let prevRevealedMinute = -1;
  let lastTickPerf = 0;
  let timerId: ReturnType<typeof setInterval> | null = null;

  function clearTimer() {
    if (timerId !== null) {
      clearInterval(timerId);
      timerId = null;
    }
  }

  function clearFlashes() {
    eventFlashUntil = {};
    goalFlashUntil = {};
    redFlashUntil = {};
  }

  function triggerEventFlashes(fromExclusive: number, toInclusive: number) {
    if (toInclusive <= fromExclusive) return;
    const newlyRevealed: Array<{
      matchId: number;
      minute: number;
      type: MatchReportEvent["type"];
      orderIdx: number;
    }> = [];

    let orderIdx = 0;
    for (const m of simulatedMatches) {
      for (const e of m.events) {
        if (e.minute > fromExclusive && e.minute <= toInclusive) {
          newlyRevealed.push({
            matchId: m.id,
            minute: e.minute,
            type: e.type,
            orderIdx: orderIdx++,
          });
        }
      }
    }

    if (newlyRevealed.length === 0) return;

    newlyRevealed.sort((a, b) => a.minute - b.minute || a.orderIdx - b.orderIdx);

    const now = Date.now();
    const nextEventFlash = { ...eventFlashUntil };
    const nextEventSeq = { ...lastEventSeq };
    const nextEventKind = { ...lastEventKind };
    const nextGoals = { ...goalFlashUntil };
    const nextReds = { ...redFlashUntil };
    let updatedGoals = false;
    let updatedReds = false;

    for (const ev of newlyRevealed) {
      eventSeqCounter += 1;
      nextEventSeq[ev.matchId] = eventSeqCounter;
      nextEventFlash[ev.matchId] = now + FLASH_DURATION_MS;
      nextEventKind[ev.matchId] = ev.type;
      if (ev.type === "goal") {
        nextGoals[ev.matchId] = now + FLASH_DURATION_MS;
        updatedGoals = true;
      } else if (ev.type === "red_card") {
        nextReds[ev.matchId] = now + FLASH_DURATION_MS;
        updatedReds = true;
      }
    }

    eventFlashUntil = nextEventFlash;
    lastEventSeq = nextEventSeq;
    lastEventKind = nextEventKind;
    if (updatedGoals) goalFlashUntil = nextGoals;
    if (updatedReds) redFlashUntil = nextReds;
    nowTs = now;
  }

  $effect(() => {
    const running = (phase === "first_half" || phase === "second_half") && !paused;
    clearTimer();
    if (!running) return;

    lastTickPerf = performance.now();
    if (phase === "first_half" && prevRevealedMinute < 0) {
      prevRevealedMinute = 0;
      triggerEventFlashes(-1, 0);
    }

    timerId = setInterval(() => {
      const perfNow = performance.now();
      const dt = Math.max(0, perfNow - lastTickPerf);
      lastTickPerf = perfNow;
      nowTs = Date.now();

      halfElapsedMs = Math.min(halfDurationMs, halfElapsedMs + dt);
      const progress = halfDurationMs > 0 ? halfElapsedMs / halfDurationMs : 1;

      if (phase === "first_half") {
        const nextMin = Math.min(45, Math.floor(progress * 45));
        if (nextMin > prevRevealedMinute) {
          triggerEventFlashes(prevRevealedMinute, nextMin);
          prevRevealedMinute = nextMin;
        }
        currentMinute = nextMin;
        if (halfElapsedMs >= halfDurationMs) {
          if (prevRevealedMinute < 45) {
            triggerEventFlashes(prevRevealedMinute, 45);
            prevRevealedMinute = 45;
          }
          currentMinute = 45;
          phase = "halftime";
          paused = false;
        }
      } else if (phase === "second_half") {
        const nextMin = Math.min(90, 46 + Math.floor(progress * 44));
        if (nextMin > prevRevealedMinute) {
          triggerEventFlashes(prevRevealedMinute, nextMin);
          prevRevealedMinute = nextMin;
        }
        currentMinute = nextMin;
        if (halfElapsedMs >= halfDurationMs) {
          if (prevRevealedMinute < 90) {
            triggerEventFlashes(prevRevealedMinute, 90);
            prevRevealedMinute = 90;
          }
          currentMinute = 90;
          phase = "fulltime";
          paused = false;
          expandedMatchId = null;
        }
      }
    }, 50);

    return () => clearTimer();
  });

  onDestroy(() => {
    clearTimer();
  });

  function togglePause() {
    if (phase !== "first_half" && phase !== "second_half") return;
    paused = !paused;
  }

  function skipCurrentHalf() {
    clearFlashes();
    paused = false;
    if (phase === "first_half") {
      halfElapsedMs = halfDurationMs;
      currentMinute = 45;
      prevRevealedMinute = 45;
      phase = "halftime";
    } else if (phase === "second_half") {
      halfElapsedMs = halfDurationMs;
      currentMinute = 90;
      prevRevealedMinute = 90;
      phase = "fulltime";
      expandedMatchId = null;
    }
  }

  function skipToFulltime() {
    clearFlashes();
    paused = false;
    halfElapsedMs = halfDurationMs;
    currentMinute = 90;
    prevRevealedMinute = 90;
    phase = "fulltime";
    expandedMatchId = null;
  }

  function startSecondHalf() {
    if (phase !== "halftime") return;
    expandedMatchId = null;
    clearFlashes();
    halfElapsedMs = 0;
    currentMinute = 46;
    prevRevealedMinute = 45;
    paused = prefersReducedMotion;
    phase = "second_half";
    triggerEventFlashes(45, 46);
    prevRevealedMinute = 46;
  }

  // Aktive Spiele-Liste je Phase:
  // In HZ 1 / HZ / HZ 2 werden genau die zu simulierenden Partien animiert;
  // bei Abpfiff zeigt die Gesamtübersicht alle Spiele des Spieltags (inkl. manuell getickerter).
  const phaseMatches = $derived(phase === "fulltime" ? allMatches : simulatedMatches);

  const competitions = $derived.by(() => {
    const map = new Map<string, { id: string; name: string; count: number }>();
    for (const m of phaseMatches) {
      const existing = map.get(m.league_id);
      if (existing) {
        existing.count += 1;
      } else {
        map.set(m.league_id, {
          id: m.league_id,
          name: m.competition_name,
          count: 1,
        });
      }
    }
    return sortCompetitionsWithCupsLast(
      [...map.values()],
      (c) => c.id,
      (c) => c.name,
    );
  });

  const filteredMatches = $derived(
    activeCompId
      ? phaseMatches.filter((m) => m.league_id === activeCompId)
      : phaseMatches,
  );

  // Optionale dynamische Sortierung (Einstellungen → Funktionen):
  // Standardmäßig (AUS) behalten alle Spiele ihre stabile Ausgangsreihenfolge;
  // wenn EIN, wandert das neueste Ereignis nach oben auf Position 1.
  const orderedMatches = $derived.by(() => {
    if (!moveEventMatchesToTop) {
      return filteredMatches;
    }
    const indexed = filteredMatches.map((m, idx) => ({
      match: m,
      idx,
      seq: lastEventSeq[m.id] ?? 0,
    }));
    indexed.sort((a, b) => {
      if (b.seq !== a.seq) return b.seq - a.seq;
      return a.idx - b.idx;
    });
    return indexed.map((entry) => entry.match);
  });

  // Falls Filter im aktuellen Modus keine Spiele hat (z. B. nur manuelles Spiel in einer Liga), zurück auf Alle
  $effect(() => {
    if (activeCompId && !phaseMatches.some((m) => m.league_id === activeCompId)) {
      activeCompId = "";
    }
  });

  // Strikt spoilerfreie Ereignis-Filterung
  function visibleEvents(m: LiveSimMatch): MatchReportEvent[] {
    if (phase === "fulltime" || !isSimulatedMatch(m)) {
      return m.events;
    }
    if (phase === "halftime") {
      return m.events.filter((e) => e.minute <= 45);
    }
    // In HZ 1 & HZ 2 nur Ereignisse bis einschließlich aktueller Minute (Nachspielzeit >90' erscheint bei Abpfiff)
    return m.events.filter((e) => e.minute <= currentMinute);
  }

  function liveScore(m: LiveSimMatch): [number, number] {
    if (phase === "fulltime" || !isSimulatedMatch(m)) {
      return [m.home_goals, m.away_goals];
    }
    let h = 0;
    let a = 0;
    for (const e of visibleEvents(m)) {
      if (e.type !== "goal") continue;
      const forHome = (e.club_id === m.home_id) !== Boolean(e.own_goal);
      if (forHome) h++;
      else a++;
    }
    return [h, a];
  }

  function redCardCount(m: LiveSimMatch, clubId: number): number {
    return visibleEvents(m).filter(
      (e) => e.type === "red_card" && e.club_id === clubId,
    ).length;
  }

  function isEventFlashing(matchId: number): boolean {
    if (phase !== "first_half" && phase !== "second_half") return false;
    return (eventFlashUntil[matchId] ?? 0) > nowTs;
  }

  function isGoalFlashing(matchId: number): boolean {
    if (phase !== "first_half" && phase !== "second_half") return false;
    return (goalFlashUntil[matchId] ?? 0) > nowTs;
  }

  function isRedFlashing(matchId: number): boolean {
    if (phase !== "first_half" && phase !== "second_half") return false;
    return (redFlashUntil[matchId] ?? 0) > nowTs;
  }

  function flashBadgeLabel(matchId: number): string {
    const kind = lastEventKind[matchId];
    switch (kind) {
      case "goal":
        return "TOR!";
      case "red_card":
        return "ROT!";
      case "yellow_card":
        return "GELB";
      case "injury":
        return "VERLETZT";
      case "penalty_missed":
        return "11M ✕";
      case "substitution":
        return "WECHSEL";
      default:
        return "LIVE";
    }
  }

  function isPenaltyDecided(m: LiveSimMatch): boolean {
    if (phase !== "fulltime" || !m.knockout || !m.winner_id) return false;
    const effHome = m.home_goals + (m.prior_home_goals ?? 0);
    const effAway = m.away_goals + (m.prior_away_goals ?? 0);
    return effHome === effAway;
  }

  function winnerName(m: LiveSimMatch): string | null {
    if (!m.winner_id) return null;
    return m.winner_id === m.home_id ? m.home_name : m.away_name;
  }

  function eventSummaryLine(e: MatchReportEvent): string {
    switch (e.type) {
      case "goal": {
        const tag = e.own_goal ? " (ET)" : e.penalty ? " (11m)" : "";
        const assist = e.assist_name ? ` · ${e.assist_name}` : "";
        return `${e.scorer_name ?? `#${e.scorer}`}${tag}${assist}`;
      }
      case "yellow_card":
        return `Gelb · ${e.player_name ?? `#${e.player}`}`;
      case "red_card":
        return `Rot · ${e.player_name ?? `#${e.player}`}`;
      case "injury": {
        const extra = e.injury_kind
          ? ` (${e.injury_kind}${e.matches_out ? `, ${e.matches_out} Sp.` : ""})`
          : "";
        return `Verletzt · ${e.player_name ?? `#${e.player}`}${extra}`;
      }
      case "substitution":
        return `${e.player_out_name ?? `#${e.player_out}`} → ${e.player_in_name ?? `#${e.player_in}`}`;
      case "penalty_missed":
        return `11m verschossen · ${e.player_name ?? `#${e.player}`}`;
    }
  }

  const halfProgressPct = $derived(
    phase === "halftime" || phase === "fulltime"
      ? 100
      : Math.min(100, Math.max(0, Math.round((halfElapsedMs / halfDurationMs) * 100))),
  );

  const clockLabel = $derived(
    phase === "halftime"
      ? "HZ"
      : phase === "fulltime"
        ? "ENDE"
        : `${currentMinute}'`,
  );

  const canInspectEvents = $derived(
    phase === "halftime" || phase === "fulltime" || paused,
  );

  function toggleExpand(matchId: number) {
    if (!canInspectEvents) return;
    expandedMatchId = expandedMatchId === matchId ? null : matchId;
  }

  // Gesamt-Tore in der aktuellen Ansicht (Header-KPI)
  const visibleGoalsTotal = $derived(
    filteredMatches.reduce((acc, m) => {
      const [h, a] = liveScore(m);
      return acc + h + a;
    }, 0),
  );
</script>

{#snippet eventIcon(kind: MatchReportEvent["type"])}
  {#if kind === "goal"}
    <svg viewBox="0 0 20 20" class="size-3.5 shrink-0 text-nv-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <circle cx="10" cy="10" r="7.5" />
      <polygon points="10,6 13.5,8.5 12.2,12.5 7.8,12.5 6.5,8.5" fill="currentColor" stroke="none" />
    </svg>
  {:else if kind === "yellow_card"}
    <svg viewBox="0 0 20 20" class="size-3.5 shrink-0" aria-hidden="true">
      <rect x="5" y="2.5" width="10" height="15" rx="1" fill="#ef9100" />
    </svg>
  {:else if kind === "red_card"}
    <svg viewBox="0 0 20 20" class="size-3.5 shrink-0" aria-hidden="true">
      <rect x="5" y="2.5" width="10" height="15" rx="1" fill="#e52020" />
    </svg>
  {:else if kind === "substitution"}
    <svg viewBox="0 0 20 20" class="size-3.5 shrink-0 text-nv-ash" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <path d="M4 7h11m0 0l-3-3m3 3l-3 3M16 13H5m0 0l3-3m-3 3l3 3" stroke-linecap="square" />
    </svg>
  {:else if kind === "injury"}
    <svg viewBox="0 0 20 20" class="size-3.5 shrink-0 text-nv-warning-bright" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <path d="M10 4v12M4 10h12" stroke-linecap="square" />
    </svg>
  {:else}
    <svg viewBox="0 0 20 20" class="size-3.5 shrink-0 text-nv-ash" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <rect x="3" y="3" width="14" height="14" rx="1" />
      <path d="M7 7l6 6M13 7l-6 6" stroke-linecap="square" />
    </svg>
  {/if}
{/snippet}

<!-- Zentrales Live-Konferenz-Overlay (kein Backdrop-Close während Simulation) -->
<div
  class="fixed inset-0 z-40 flex items-center justify-center bg-black/85 p-2 md:p-3"
  role="dialog"
  aria-modal="true"
  aria-label="Live-Konferenz Spieltags-Simulation">
  <div
    class="relative flex max-h-[95dvh] w-full max-w-6xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark">
    <span class="absolute top-0 left-0 z-10 size-2.5 bg-nv-primary" aria-hidden="true"></span>

    <!-- Kompakte Kopfzeile: Minutenzähler OBEN LINKS, Spieltag-Info mittig, Controls OBEN RECHTS -->
    <header class="border-b border-white/15 bg-[#111111]">
      <div class="flex flex-wrap items-center justify-between gap-2.5 px-3.5 py-2 md:px-4">
        <div class="flex min-w-0 items-center gap-3">
          <div
            class="flex min-w-[4.75rem] items-center justify-center gap-1.5 rounded-[2px] border px-2.5 py-1.5 {phase === 'halftime'
              ? 'border-nv-warning-bright bg-nv-warning-bright/10'
              : phase === 'fulltime'
                ? 'border-nv-primary bg-nv-primary/15'
                : 'border-white/20 bg-black'}"
            data-testid="live-clock">
            {#if phase === "first_half" || phase === "second_half"}
              <span
                class="inline-block size-2 shrink-0 rounded-full {paused
                  ? 'bg-nv-stone'
                  : 'animate-pulse bg-nv-primary'}"
                aria-hidden="true"></span>
            {/if}
            <span
              class="nv-num text-xl font-bold leading-none tracking-tight md:text-2xl {phase === 'halftime'
                ? 'text-nv-warning-bright'
                : phase === 'fulltime'
                  ? 'text-nv-primary'
                  : 'text-nv-on-dark'}"
              data-testid="live-minute">
              {clockLabel}
            </span>
          </div>

          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-1.5">
              {#if phase === "first_half"}
                <span class="nv-badge bg-nv-primary px-2 py-0.5 text-[10px] text-nv-on-primary">1. HALBZEIT</span>
              {:else if phase === "halftime"}
                <span
                  class="nv-badge border border-nv-warning-bright bg-nv-warning-bright/15 px-2 py-0.5 text-[10px] text-nv-warning-bright"
                  data-testid="phase-badge">
                  HALBZEIT · 45'
                </span>
              {:else if phase === "second_half"}
                <span class="nv-badge bg-nv-primary px-2 py-0.5 text-[10px] text-nv-on-primary">2. HALBZEIT</span>
              {:else}
                <span
                  class="nv-badge bg-nv-primary px-2 py-0.5 text-[10px] text-nv-on-primary"
                  data-testid="phase-badge">
                  ABPFIFF · 90'
                </span>
              {/if}

              {#if paused && (phase === "first_half" || phase === "second_half")}
                <span class="nv-badge border border-nv-warning-bright/70 bg-nv-warning-bright/15 px-2 py-0.5 text-[10px] text-nv-warning-bright">
                  PAUSIERT
                </span>
              {/if}

              <span class="nv-badge nv-num border border-white/15 bg-black px-2 py-0.5 text-[10px] text-nv-ash">
                {visibleGoalsTotal} {visibleGoalsTotal === 1 ? "Tor" : "Tore"}
              </span>
            </div>

            <h2 class="mt-0.5 truncate text-sm font-bold text-nv-on-dark md:text-base">
              {stepResults.step_label}
              {#if stepResults.date}
                <span class="nv-num font-normal text-nv-ash">· {formatDateDMY(stepResults.date)}</span>
              {/if}
            </h2>
          </div>
        </div>

        <!-- Komfort-Controls oben rechts -->
        <div class="flex items-center gap-1.5">
          {#if phase === "first_half" || phase === "second_half"}
            <button
              type="button"
              class="nv-btn-neutral min-h-9 px-3 py-1.5 text-xs"
              onclick={togglePause}
              data-testid="live-pause-btn">
              {#if paused}
                <svg viewBox="0 0 16 16" class="size-3 text-nv-primary" fill="currentColor" aria-hidden="true">
                  <polygon points="3,2 14,8 3,14" />
                </svg>
                <span>{currentMinute === 0 || currentMinute === 46 ? "Starten" : "Weiter"}</span>
              {:else}
                <svg viewBox="0 0 16 16" class="size-3" fill="currentColor" aria-hidden="true">
                  <rect x="3" y="2" width="3.5" height="12" />
                  <rect x="9.5" y="2" width="3.5" height="12" />
                </svg>
                <span>Pause</span>
              {/if}
            </button>
            <button
              type="button"
              class="nv-btn-neutral min-h-9 px-3 py-1.5 text-xs"
              onclick={skipCurrentHalf}
              data-testid="live-skip-btn">
              <span>Überspringen</span>
              <svg viewBox="0 0 16 16" class="size-3 text-nv-ash" fill="currentColor" aria-hidden="true">
                <polygon points="2,3 9,8 2,13" />
                <polygon points="8,3 14,8 8,13" />
              </svg>
            </button>
            {#if prefersReducedMotion}
              <button
                type="button"
                class="nv-btn-primary min-h-9 px-3 py-1.5 text-xs"
                onclick={skipToFulltime}
                data-testid="live-instant-btn">
                Sofort auswerten
              </button>
            {/if}
          {:else if phase === "halftime"}
            <span class="hidden text-xs font-bold text-nv-ash sm:inline">
              Partie anklicken für 1.-HZ-Ereignisse
            </span>
          {:else}
            <span class="hidden text-xs font-bold text-nv-ash sm:inline">
              Gesamtübersicht · {allMatches.length} {allMatches.length === 1 ? "Partie" : "Partien"}
            </span>
          {/if}
        </div>
      </div>

      <!-- Dünner Halbzeit-Fortschrittsbalken -->
      <div class="h-1 w-full bg-black">
        <div
          class="h-full transition-[width] duration-100 ease-linear {phase === 'halftime'
            ? 'bg-nv-warning-bright'
            : 'bg-nv-primary'}"
          style="width: {halfProgressPct}%">
        </div>
      </div>
    </header>

    <!-- Kompakte Wettbewerbs-Filterleiste (kanonische Pokalreihenfolge) -->
    {#if competitions.length > 0}
      <div class="border-b border-white/10 bg-[#0d0d0d] px-3.5 py-1.5 md:px-4">
        <div class="scroll-x">
          <div class="flex w-max items-center gap-1.5">
            <button
              type="button"
              class="nv-num min-h-8 cursor-pointer rounded-[2px] border px-2.5 py-1 text-xs font-bold transition-colors {activeCompId === ''
                ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                : 'border-white/15 bg-[#161616] text-nv-on-dark hover:border-nv-hairline-strong'}"
              onclick={() => (activeCompId = "")}>
              Alle ({phaseMatches.length})
            </button>
            {#each competitions as comp (comp.id)}
              <button
                type="button"
                class="nv-num min-h-8 cursor-pointer rounded-[2px] border px-2.5 py-1 text-xs font-bold transition-colors {activeCompId === comp.id
                  ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                  : 'border-white/15 bg-[#161616] text-nv-on-dark hover:border-nv-hairline-strong'}"
                onclick={() => (activeCompId = comp.id)}>
                {comp.name} ({comp.count})
              </button>
            {/each}
          </div>
        </div>
      </div>
    {/if}

    <!-- Kompakter Hinweisbanner bei Halbzeit / Abpfiff -->
    {#if phase === "halftime"}
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-nv-warning-bright/30 bg-nv-warning-bright/10 px-3.5 py-1.5 text-[11px] text-nv-on-dark md:px-4">
        <span class="font-semibold">
          <strong class="text-nv-warning-bright">Halbzeitpause:</strong> Partie anklicken für alle Spielereignisse bis 45'.
        </span>
        {#if manualMatches.length > 0}
          <span class="nv-num text-nv-ash">
            + {manualMatches.length} manuell getickerte {manualMatches.length === 1 ? "Partie" : "Partien"} bei Abpfiff
          </span>
        {/if}
      </div>
    {:else if phase === "fulltime"}
      <div class="flex flex-wrap items-center justify-between gap-2 border-b border-nv-primary/30 bg-nv-primary/10 px-3.5 py-1.5 text-[11px] text-nv-on-dark md:px-4">
        <span class="font-semibold">
          <strong class="text-nv-primary">Spieltag abgeschlossen:</strong> Partie anklicken für Ereignisse &amp; vollständigen Spielbericht.
        </span>
        {#if manualMatches.length > 0}
          <span class="nv-num text-nv-ash">
            {simulatedMatches.length} simuliert · {manualMatches.length} manuell
          </span>
        {/if}
      </div>
    {/if}

    <!-- Kompakte flache Live-Ticker-Liste: 7-8+ Spiele gleichzeitig ohne Scrollen sichtbar -->
    <div class="scroll-y flex-1 px-3 py-2 md:px-4 md:py-2.5" data-testid="live-matches-viewport">
      <div
        class="flex flex-col gap-1.5"
        data-testid="live-matches-grid"
        data-move-event-top={moveEventMatchesToTop ? "true" : "false"}>
        {#each orderedMatches as m (m.id)}
          {@const evs = visibleEvents(m)}
          {@const [hGoals, aGoals] = liveScore(m)}
          {@const eventFlash = isEventFlashing(m.id)}
          {@const goalFlash = isGoalFlashing(m.id)}
          {@const redFlash = isRedFlashing(m.id)}
          {@const homeReds = redCardCount(m, m.home_id)}
          {@const awayReds = redCardCount(m, m.away_id)}
          {@const latestEv = evs.length > 0 ? evs[evs.length - 1] : null}
          {@const isExpanded = expandedMatchId === m.id}
          {@const manual = !isSimulatedMatch(m)}
          {@const penDecided = isPenaltyDecided(m)}

          <article
            animate:flip={{ duration: prefersReducedMotion ? 0 : 260 }}
            class="flex flex-col rounded-[2px] border transition-colors duration-200 {eventFlash
              ? 'border-nv-primary bg-[#1a2b04]'
              : isExpanded
                ? 'border-nv-primary bg-[#141414]'
                : 'border-white/14 bg-[#111111]'}"
            data-testid="live-match-card"
            data-match-id={m.id}
            data-event-seq={lastEventSeq[m.id] ?? 0}
            data-flashing={eventFlash ? "true" : "false"}>
            <button
              type="button"
              class="flex min-h-[48px] w-full flex-col justify-center gap-1 px-3 py-1.5 text-left lg:grid lg:grid-cols-[132px_minmax(0,1fr)_250px] lg:items-center lg:gap-3 {canInspectEvents
                ? 'cursor-pointer hover:bg-white/[0.03]'
                : 'cursor-default'}"
              aria-expanded={canInspectEvents ? isExpanded : undefined}
              onclick={() => toggleExpand(m.id)}>
              <!-- Spalte 1 (Desktop): Wettbewerb -->
              <div class="hidden min-w-0 lg:block">
                <span class="block truncate text-[11px] font-semibold text-nv-ash" title={`${m.competition_name}${m.round_name ? ` · ${m.round_name}` : ""}`}>
                  {m.competition_name}
                </span>
              </div>

              <!-- Spalte 2: Spielstand-Zeile -->
              <div class="grid w-full grid-cols-[minmax(0,1fr)_64px_minmax(0,1fr)] items-center gap-2">
                <div class="flex min-w-0 items-center justify-end gap-1.5 text-right">
                  {#if homeReds > 0}
                    <span class="inline-flex shrink-0 items-center gap-0.5" title="Rote Karte Heim">
                      {#each Array(homeReds) as _}
                        <span class="inline-block h-2.5 w-1.5 rounded-[1px] bg-nv-error" aria-label="Rote Karte"></span>
                      {/each}
                    </span>
                  {/if}
                  <span class="truncate text-[13px] font-bold text-nv-on-dark">{m.home_name}</span>
                  <Logo name={m.home_name} size={18} />
                </div>

                <div class="flex items-center justify-center">
                  <span
                    class="nv-num w-full rounded-[2px] px-2 py-1 text-center text-[15px] font-extrabold leading-none transition-colors {goalFlash
                      ? 'bg-nv-primary text-nv-on-primary'
                      : eventFlash
                        ? 'border border-nv-primary bg-black text-nv-primary'
                        : phase === 'fulltime'
                          ? 'border border-nv-primary/60 bg-black text-nv-primary'
                          : 'border border-white/20 bg-black text-nv-on-dark'}"
                    data-testid="live-score">
                    {hGoals}:{aGoals}
                  </span>
                </div>

                <div class="flex min-w-0 items-center justify-start gap-1.5 text-left">
                  <Logo name={m.away_name} size={18} />
                  <span class="truncate text-[13px] font-bold text-nv-on-dark">{m.away_name}</span>
                  {#if awayReds > 0}
                    <span class="inline-flex shrink-0 items-center gap-0.5" title="Rote Karte Gast">
                      {#each Array(awayReds) as _}
                        <span class="inline-block h-2.5 w-1.5 rounded-[1px] bg-nv-error" aria-label="Rote Karte"></span>
                      {/each}
                    </span>
                  {/if}
                </div>
              </div>

              <!-- Spalte 3 (Desktop) / Kompakt-Subzeile (<lg): Wettbewerb (mobil) + Letztes Ereignis + Status-Badge -->
              <div class="flex min-w-0 items-center justify-between gap-2 text-[11px] lg:justify-end">
                <span class="truncate font-semibold text-nv-ash lg:hidden">
                  {m.competition_name}
                </span>

                <div class="flex min-w-0 flex-1 items-center justify-end gap-1.5">
                  {#if !isExpanded && latestEv}
                    <span class="nv-num shrink-0 font-bold text-nv-primary">{latestEv.minute}'</span>
                    {@render eventIcon(latestEv.type)}
                    <span class="min-w-0 truncate text-nv-on-dark-mute">{eventSummaryLine(latestEv)}</span>
                  {:else if penDecided && winnerName(m)}
                    <span class="truncate font-bold text-nv-warning-bright">Weiter: {winnerName(m)} (n. E.)</span>
                  {/if}

                  {#if eventFlash}
                    <span
                      class="nv-badge shrink-0 px-1.5 py-0.5 text-[10px] {redFlash
                        ? 'bg-nv-error text-white'
                        : 'bg-nv-primary text-nv-on-primary'}">
                      {flashBadgeLabel(m.id)}
                    </span>
                  {:else if manual}
                    <span class="nv-badge shrink-0 border border-nv-primary/60 bg-nv-primary/15 px-1.5 py-0.5 text-[10px] text-nv-primary">
                      Manuell
                    </span>
                  {:else if phase === "halftime"}
                    <span class="nv-badge nv-num shrink-0 border border-white/15 bg-black px-1.5 py-0.5 text-[10px] text-nv-ash">
                      {evs.length} {isExpanded ? "▴" : "▾"}
                    </span>
                  {:else if phase === "fulltime"}
                    {#if penDecided}
                      <span class="nv-badge shrink-0 border border-nv-warning-bright bg-nv-warning-bright/15 px-1.5 py-0.5 text-[10px] text-nv-warning-bright">
                        n. E.
                      </span>
                    {/if}
                    <span class="nv-badge nv-num shrink-0 border border-white/15 bg-black px-1.5 py-0.5 text-[10px] text-nv-ash">
                      {isExpanded ? "▴" : "▾"}
                    </span>
                  {/if}
                </div>
              </div>
            </button>

            <!-- Aufklappbare Ereignisliste (Halbzeit: strikt <= 45', Abpfiff: alle + Spielbericht-Link) -->
            {#if isExpanded}
              <div
                class="border-t border-white/12 bg-black/60 px-3 py-2"
                data-testid="expanded-events">
                <div class="mb-1.5 flex items-center justify-between gap-2">
                  <span class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">
                    {phase === "halftime"
                      ? "Bisherige Ereignisse (bis 45')"
                      : phase === "fulltime"
                        ? "Alle Spielereignisse"
                        : `Ereignisse bis ${currentMinute}'`}
                  </span>
                  {#if phase === "fulltime"}
                    <button
                      type="button"
                      class="nv-btn-outline min-h-8 px-2.5 py-1 text-xs"
                      onclick={() => (reportMatchId = m.id)}>
                      Vollständiger Spielbericht
                    </button>
                  {/if}
                </div>

                {#if evs.length === 0}
                  <p class="py-1 text-xs text-nv-ash">
                    {phase === "halftime"
                      ? "Keine besonderen Ereignisse in der 1. Halbzeit."
                      : "Keine besonderen Ereignisse protokolliert."}
                  </p>
                {:else}
                  <ul class="divide-y divide-white/8">
                    {#each evs as e, idx (idx)}
                      {@const isHome = e.club_id === m.home_id}
                      <li class="flex items-center gap-2 py-1 text-xs">
                        <span class="nv-num w-8 shrink-0 font-bold text-nv-primary">{e.minute}'</span>
                        {@render eventIcon(e.type)}
                        <span class="min-w-0 flex-1 text-nv-on-dark">{eventSummaryLine(e)}</span>
                        <span
                          class="shrink-0 truncate rounded-[2px] border px-1.5 py-0.5 text-[10px] font-semibold max-w-28 {isHome
                            ? 'border-nv-primary/40 bg-nv-primary/10 text-nv-on-dark'
                            : 'border-white/15 bg-[#181818] text-nv-ash'}">
                          {e.club_name}
                        </span>
                      </li>
                    {/each}
                  </ul>
                {/if}
              </div>
            {/if}
          </article>
        {:else}
          <p class="py-6 text-center text-sm text-nv-ash">
            Keine Spiele für diesen Filter in diesem Schritt.
          </p>
        {/each}
      </div>
    </div>

    <!-- Kompakte Fußzeile mit phasenspezifischem Haupt-CTA -->
    <footer class="flex flex-wrap items-center justify-between gap-2.5 border-t border-white/15 bg-[#111111] px-3.5 py-2 md:px-4">
      <div class="text-xs text-nv-ash">
        {#if phase === "first_half"}
          <span>1. Halbzeit läuft ({formatHalfDuration(halfDurationSeconds)}) · Echtzeit-Konferenz</span>
        {:else if phase === "halftime"}
          <span>Halbzeitstand nach 45 Minuten · Bereit für die 2. Hälfte</span>
        {:else if phase === "second_half"}
          <span>2. Halbzeit läuft ({formatHalfDuration(halfDurationSeconds)}) · Schlussphase</span>
        {:else}
          <span>Alle Partien des Spieltags beendet · Bereit zur Rückkehr ins Liga-Dashboard</span>
        {/if}
      </div>

      <div class="flex w-full flex-wrap items-center justify-end gap-2 sm:w-auto">
        {#if phase === "halftime"}
          <button
            type="button"
            class="nv-btn-neutral min-h-9 w-full px-3 py-1.5 text-xs sm:w-auto"
            onclick={skipToFulltime}
            data-testid="skip-second-half-btn">
            2. Halbzeit überspringen (Abpfiff)
          </button>
          <button
            type="button"
            class="nv-btn-primary min-h-9 w-full px-3.5 py-1.5 text-xs sm:w-auto"
            onclick={startSecondHalf}
            data-testid="start-second-half-btn">
            2. Halbzeit starten →
          </button>
        {:else if phase === "fulltime"}
          <button
            type="button"
            class="nv-btn-primary min-h-9 w-full px-3.5 py-1.5 text-xs sm:w-auto"
            onclick={oncomplete}
            data-testid="to-dashboard-btn">
            {seasonOver ? "Zum Saisonabschluss" : "Zum Liga-Dashboard"}
          </button>
        {:else if paused}
          <button
            type="button"
            class="nv-btn-outline min-h-9 w-full px-3 py-1.5 text-xs sm:w-auto"
            onclick={skipToFulltime}
            data-testid="footer-instant-btn">
            Sofort auswerten
          </button>
          <button
            type="button"
            class="nv-btn-primary min-h-9 w-full px-3.5 py-1.5 text-xs sm:w-auto"
            onclick={togglePause}
            data-testid="footer-start-btn">
            {currentMinute === 0 || currentMinute === 46 ? "Starten" : "Weiter"}
          </button>
        {:else}
          <span class="nv-badge border border-white/15 bg-black px-2.5 py-1.5 text-[11px] text-nv-ash">
            Simulation läuft …
          </span>
        {/if}
      </div>
    </footer>
  </div>
</div>

{#if reportMatchId !== null}
  <MatchReportModal matchId={reportMatchId} onclose={() => (reportMatchId = null)} />
{/if}
