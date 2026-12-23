<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import Logo from "./Logo.svelte";
  import NationLogo from "./NationLogo.svelte";
  import {
    api,
    type MatchEvent,
    type MatchView,
    type Player,
    type Squad,
  } from "./api";
  import {
    injuryShortText,
    isUnavailable,
    suspensionShortText,
  } from "./availability";
  import { anyAudioDlcInstalled } from "./dlc";
  import {
    audioMuted,
    audioVolume,
    playLiveMatchEvent,
    setAudioVolume,
    startLiveMatchAudio,
    stopLiveMatchAudio,
    toggleAudioMuted,
  } from "./matchAudio";
  import { positionGroupOf } from "./positions";

  let {
    match,
    squads,
    logoKind = "club",
    homeCode = "",
    awayCode = "",
    defaultHomeStarterIds = [],
    defaultAwayStarterIds = [],
    onopenlineup,
    onsubmit,
    onfinished,
  }: {
    match: MatchView;
    squads: Record<number, Squad>;
    logoKind?: "club" | "nation";
    homeCode?: string;
    awayCode?: string;
    defaultHomeStarterIds?: number[];
    defaultAwayStarterIds?: number[];
    onopenlineup?: () => void;
    onsubmit?: (
      events: MatchEvent[],
      winnerId?: number,
    ) => Promise<{ home_goals: number; away_goals: number }>;
    onfinished: (result: {
      home_goals: number;
      away_goals: number;
      eventsCount: number;
    }) => Promise<void> | void;
  } = $props();

  let events = $state<MatchEvent[]>([]);
  let winnerId = $state<number | null>(null);
  let saving = $state(false);
  let error = $state("");
  let audioStoppedOnFinish = false;

  onMount(() => {
    startLiveMatchAudio(match.home_name, match.away_name);
  });

  onDestroy(() => {
    if (!audioStoppedOnFinish) {
      stopLiveMatchAudio(false);
    }
  });

  // Live-Ticker-Formular
  let minute = $state(1);
  let side = $state<"home" | "away">("home");
  let type = $state<MatchEvent["type"]>("goal");
  let p1 = $state<number | null>(null);
  let p2 = $state<number | null>(null);
  let penalty = $state(false);
  let ownGoal = $state(false);
  let injuryDuration = $state<number | null>(null);

  const injuryDurationOptions: [number | null, string][] = [
    [null, "Auto"],
    [1, "1 Sp."],
    [2, "2 Sp."],
    [4, "4 Sp."],
    [6, "6 Sp."],
  ];

  const eventTypes: [MatchEvent["type"], string, string][] = [
    ["goal", "Tor", "Tor"],
    ["yellow_card", "Gelbe Karte", "Gelbe Karte"],
    ["red_card", "Rote Karte", "Rote Karte"],
    ["substitution", "Wechsel", "Auswechslung"],
    ["injury", "Verletzung", "Verletzung"],
    ["penalty_missed", "Elfm. versch.", "Elfmeter verschossen"],
  ];

  const quickMinutes = [1, 15, 30, 45, 60, 75, 90];
  const setMinute = (m: number) => (minute = Math.min(130, Math.max(0, m)));

  function computeFallbackStarters(allPlayers: Player[]): number[] {
    const avail = allPlayers.filter((p) => !isUnavailable(p));
    const pool = avail.length >= 11 ? avail : allPlayers;
    const byOvr = (list: Player[]) =>
      [...list].sort((a, b) => b.overall - a.overall || a.id - b.id);
    const chosen: number[] = [];
    const used = new Set<number>();
    const take = (list: Player[], n: number) => {
      let c = 0;
      for (const p of list) {
        if (c >= n || chosen.length >= 11) break;
        if (!used.has(p.id)) {
          used.add(p.id);
          chosen.push(p.id);
          c++;
        }
      }
    };
    take(byOvr(pool.filter((p) => positionGroupOf(p.position) === "TW")), 1);
    take(byOvr(pool.filter((p) => positionGroupOf(p.position) === "ABW")), 4);
    take(byOvr(pool.filter((p) => positionGroupOf(p.position) === "MF")), 4);
    take(byOvr(pool.filter((p) => positionGroupOf(p.position) === "ST_GRP")), 2);
    if (chosen.length < 11) {
      take(byOvr(pool.filter((p) => p.position !== "TW")), 11 - chosen.length);
    }
    if (chosen.length < 11) {
      take(byOvr(pool), 11 - chosen.length);
    }
    return chosen;
  }

  function resolveInitialStarters(
    cid: number,
    explicit: number[] | undefined,
    fallbackIds: number[],
  ): number[] {
    const squadPlayers = squads[cid]?.players ?? [];
    const validIds = new Set(squadPlayers.map((p) => p.id));
    if (explicit && explicit.length > 0) {
      const cleaned = explicit.filter((id) => validIds.has(id));
      if (cleaned.length > 0) return cleaned;
    }
    if (fallbackIds.length > 0) {
      const cleaned = fallbackIds.filter((id) => validIds.has(id));
      if (cleaned.length > 0) return cleaned;
    }
    return computeFallbackStarters(squadPlayers);
  }

  const homeInitialStarters = $derived.by(() =>
    resolveInitialStarters(
      match.home_id,
      match.home_lineup?.starter_ids,
      defaultHomeStarterIds,
    ),
  );

  const awayInitialStarters = $derived.by(() =>
    resolveInitialStarters(
      match.away_id,
      match.away_lineup?.starter_ids,
      defaultAwayStarterIds,
    ),
  );

  interface ClubPitchState {
    onPitch: Player[];
    bench: Player[];
    sentOffIds: Set<number>;
    yellowCounts: Map<number, number>;
  }

  function deriveClubPitchState(
    cid: number,
    initialStarters: number[],
    evList: MatchEvent[],
  ): ClubPitchState {
    const squadPlayers = squads[cid]?.players ?? [];
    const byId = new Map<number, Player>(squadPlayers.map((p) => [p.id, p]));
    const onPitchOrder: number[] = initialStarters.filter((id) => byId.has(id));
    const onPitchSet = new Set<number>(onPitchOrder);
    const everOnPitch = new Set<number>(onPitchOrder);
    const sentOffIds = new Set<number>();
    const yellowCounts = new Map<number, number>();

    for (const ev of evList) {
      if (ev.club_id !== cid) continue;
      if (ev.type === "substitution") {
        if (onPitchSet.has(ev.player_out)) {
          onPitchSet.delete(ev.player_out);
          const idx = onPitchOrder.indexOf(ev.player_out);
          if (idx >= 0) {
            onPitchOrder.splice(idx, 1, ev.player_in);
          } else {
            onPitchOrder.push(ev.player_in);
          }
        } else if (!onPitchSet.has(ev.player_in)) {
          onPitchOrder.push(ev.player_in);
        }
        onPitchSet.add(ev.player_in);
        everOnPitch.add(ev.player_in);
      } else if (ev.type === "red_card") {
        onPitchSet.delete(ev.player);
        const idx = onPitchOrder.indexOf(ev.player);
        if (idx >= 0) onPitchOrder.splice(idx, 1);
        sentOffIds.add(ev.player);
      } else if (ev.type === "yellow_card") {
        const nextY = (yellowCounts.get(ev.player) ?? 0) + 1;
        yellowCounts.set(ev.player, nextY);
        if (nextY >= 2) {
          onPitchSet.delete(ev.player);
          const idx = onPitchOrder.indexOf(ev.player);
          if (idx >= 0) onPitchOrder.splice(idx, 1);
          sentOffIds.add(ev.player);
        }
      }
    }

    const onPitch: Player[] = onPitchOrder
      .filter((id) => onPitchSet.has(id))
      .map((id) => byId.get(id))
      .filter((p): p is Player => Boolean(p));

    const bench: Player[] = squadPlayers
      .filter((p) => !everOnPitch.has(p.id) && !isUnavailable(p))
      .sort((a, b) => b.overall - a.overall || a.id - b.id);

    return { onPitch, bench, sentOffIds, yellowCounts };
  }

  const clubId = $derived(side === "home" ? match.home_id : match.away_id);
  const currentInitialStarters = $derived(
    side === "home" ? homeInitialStarters : awayInitialStarters,
  );
  const activePitchState = $derived.by(() =>
    deriveClubPitchState(clubId, currentInitialStarters, events),
  );

  const onPitchPlayers = $derived(activePitchState.onPitch);
  const benchPlayers = $derived(activePitchState.bench);

  // Für Standard-Ereignisse & "Spieler raus": ausschließlich Spieler auf dem Platz.
  const p1Options = $derived(onPitchPlayers);
  // Für Vorlage (Tor ohne Eigentor): Spieler auf dem Platz außer Torschütze.
  // Für Wechsel ("Spieler rein"): ausschließlich noch nicht eingewechselte Bankspieler.
  const p2Options = $derived.by<Player[]>(() => {
    if (type === "substitution") return benchPlayers;
    if (type === "goal" && !ownGoal) return onPitchPlayers.filter((p) => p.id !== p1);
    return [];
  });

  const validP1Ids = $derived(new Set(p1Options.map((p) => p.id)));
  const validP2Ids = $derived(new Set(p2Options.map((p) => p.id)));

  $effect(() => {
    if (p1 !== null && !validP1Ids.has(p1)) {
      p1 = null;
    }
  });

  $effect(() => {
    if (p2 !== null && !validP2Ids.has(p2)) {
      p2 = null;
    }
  });

  const optionLabel = (p: Player) => {
    const yellows = activePitchState.yellowCounts.get(p.id) ?? 0;
    const tag = suspensionShortText(p) ?? injuryShortText(p);
    const yellowTag = yellows === 1 ? " [Gelb]" : "";
    return tag
      ? `${p.name} (${p.position})${yellowTag} — ${tag}`
      : `${p.name} (${p.position})${yellowTag}`;
  };

  const nameOf = (id: number) =>
    Object.values(squads)
      .flatMap((s) => s.players)
      .find((p) => p.id === id)?.name ?? `#${id}`;

  const score = $derived.by(() => {
    let h = 0,
      a = 0;
    for (const e of events) {
      if (e.type !== "goal") continue;
      const forHome = (e.club_id === match.home_id) !== !!e.own_goal;
      forHome ? h++ : a++;
    }
    return [h, a];
  });

  const needsKnockoutDecision = $derived(
    Boolean(
      match.knockout &&
        score[0] + (match.prior_home_goals ?? 0) === score[1] + (match.prior_away_goals ?? 0),
    ),
  );

  // Escape darf das Live-Simulations-Popup NICHT schließen.
  function handleWindowKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
    }
  }

  function addEvent() {
    if (p1 == null || !validP1Ids.has(p1)) return (error = "Spieler auf dem Platz wählen");
    error = "";
    const base = { minute, club_id: clubId };
    let e: MatchEvent;
    if (type === "goal") {
      const safeAssist = !ownGoal && p2 != null && validP2Ids.has(p2) ? p2 : null;
      e = { ...base, type, scorer: p1, assist: safeAssist, penalty, own_goal: ownGoal };
    } else if (type === "substitution") {
      if (p2 == null || !validP2Ids.has(p2)) {
        return (error = "Einzuwechselnden Bankspieler wählen");
      }
      e = { ...base, type, player_out: p1, player_in: p2 };
    } else if (type === "injury") {
      e = { ...base, type, player: p1, matches_out: injuryDuration ?? undefined };
    } else {
      e = { ...base, type, player: p1 } as MatchEvent;
    }
    events = [...events, e].sort((a, b) => a.minute - b.minute);
    playLiveMatchEvent(e, match.home_id, match.home_name, match.away_name);
    p1 = null;
    p2 = null;
  }

  function removeEvent(index: number) {
    events = events.filter((_, j) => j !== index);
  }

  async function finishMatch() {
    if (saving) return;
    saving = true;
    error = "";
    audioStoppedOnFinish = true;
    stopLiveMatchAudio(true);
    try {
      const chosenWinner = needsKnockoutDecision ? (winnerId ?? undefined) : undefined;
      const r = onsubmit
        ? await onsubmit(events, chosenWinner)
        : await api.submitMatch(match.id, events, chosenWinner);
      await onfinished({ ...r, eventsCount: events.length });
    } catch (e) {
      error = String(e);
      saving = false;
    }
  }

  const describe = (e: MatchEvent) => {
    switch (e.type) {
      case "goal":
        return `Tor${e.own_goal ? " (Eigentor)" : e.penalty ? " (Elfmeter)" : ""}: ${nameOf(e.scorer)}${e.assist ? ` · Vorlage ${nameOf(e.assist)}` : ""}`;
      case "substitution":
        return `Wechsel: ${nameOf(e.player_out)} → ${nameOf(e.player_in)}`;
      case "yellow_card":
        return `Gelbe Karte: ${nameOf(e.player)}`;
      case "red_card":
        return `Rote Karte: ${nameOf(e.player)}`;
      case "injury":
        return `Verletzung: ${nameOf(e.player)} (${e.matches_out ? `${e.matches_out} Sp.` : "Auto"})`;
      case "penalty_missed":
        return `Elfmeter verschossen: ${nameOf(e.player)}`;
    }
  };
</script>

<svelte:window onkeydown={handleWindowKeydown} />

{#snippet teamBadge(isHome: boolean, size: number)}
  {#if logoKind === "nation" && (isHome ? homeCode : awayCode)}
    <NationLogo
      code={isHome ? homeCode : awayCode}
      name={isHome ? match.home_name : match.away_name}
      {size} />
  {:else}
    <Logo name={isHome ? match.home_name : match.away_name} {size} />
  {/if}
{/snippet}

{#snippet eventIcon(kind: MatchEvent["type"], active: boolean)}
  {#if kind === "goal"}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <circle cx="10" cy="10" r="7.5" />
      <polygon points="10,6 13.5,8.5 12.2,12.5 7.8,12.5 6.5,8.5" fill="currentColor" stroke="none" />
    </svg>
  {:else if kind === "yellow_card"}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0" aria-hidden="true">
      <rect x="5" y="2.5" width="10" height="15" rx="1" fill={active ? "#000000" : "#ef9100"} stroke={active ? "#000000" : "#ef9100"} stroke-width="1" />
    </svg>
  {:else if kind === "red_card"}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0" aria-hidden="true">
      <rect x="5" y="2.5" width="10" height="15" rx="1" fill={active ? "#000000" : "#e52020"} stroke={active ? "#000000" : "#e52020"} stroke-width="1" />
    </svg>
  {:else if kind === "substitution"}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <path d="M4 7h11m0 0l-3-3m3 3l-3 3M16 13H5m0 0l3-3m-3 3l3 3" stroke-linecap="square" stroke-linejoin="miter" />
    </svg>
  {:else if kind === "injury"}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <path d="M10 4v12M4 10h12" stroke-linecap="square" />
    </svg>
  {:else}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <rect x="3" y="3" width="14" height="14" rx="1" />
      <path d="M7 7l6 6M13 7l-6 6" stroke-linecap="square" />
    </svg>
  {/if}
{/snippet}

<!-- Nicht wegklickbares Live-Simulations-Popup (kompakt, alle Hauptbedienelemente auf 1280x800 ohne Scrollen sichtbar) -->
<div
  class="fixed inset-0 z-50 flex items-center justify-center bg-black/85 p-2 sm:p-3"
  role="dialog"
  aria-modal="true"
  aria-label="Live-Simulation {match.home_name} gegen {match.away_name}"
  data-testid="live-sim-backdrop">
  <div
    class="relative flex max-h-[95dvh] w-full max-w-4xl flex-col overflow-hidden rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark"
    data-testid="live-sim-modal">
    <span class="absolute top-0 left-0 z-10 size-3 bg-nv-primary" aria-hidden="true"></span>

    <!-- Kompakter Kopfbereich: LIVE + Scoreboard + Audio -->
    <header class="shrink-0 border-b border-white/15 bg-[#111111] px-3.5 py-2.5">
      <div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1.5">
        <div class="flex min-w-0 items-center gap-2">
          <span class="nv-badge inline-flex items-center gap-1.5 border border-nv-primary/60 bg-nv-primary/15 px-2 py-0.5 text-[11px] text-nv-primary">
            <span class="inline-block size-1.5 animate-pulse rounded-full bg-nv-primary" aria-hidden="true"></span>
            LIVE
          </span>
          {#if match.round_name}
            <span class="truncate text-[11px] font-bold uppercase tracking-wider text-nv-ash">{match.round_name}</span>
          {/if}
        </div>

        <div class="flex min-w-0 flex-1 items-center justify-center gap-2.5 text-center">
          <div class="flex min-w-0 items-center gap-1.5 text-sm font-bold text-nv-on-dark sm:text-base">
            {@render teamBadge(true, 24)}
            <span class="truncate">{match.home_name}</span>
          </div>
          <span
            class="nv-badge nv-num shrink-0 bg-nv-primary px-3 py-0.5 text-lg font-bold text-nv-on-primary sm:text-xl"
            data-testid="live-sim-score">
            {score[0]}:{score[1]}
          </span>
          <div class="flex min-w-0 items-center gap-1.5 text-sm font-bold text-nv-on-dark sm:text-base">
            <span class="truncate">{match.away_name}</span>
            {@render teamBadge(false, 24)}
          </div>
        </div>

        {#if $anyAudioDlcInstalled}
          <div
            class="flex shrink-0 items-center gap-1.5 rounded-[2px] border border-white/12 bg-[#181818] px-1.5 py-0.5"
            data-testid="live-audio-controls">
            <button
              type="button"
              class="inline-flex size-7 items-center justify-center rounded-[2px] border border-white/15 bg-[#111111] text-nv-on-dark transition-colors hover:border-nv-primary"
              aria-label={$audioMuted ? "Stadion-Audio einschalten" : "Stadion-Audio stummschalten"}
              aria-pressed={$audioMuted}
              data-testid="live-audio-mute-btn"
              onclick={toggleAudioMuted}>
              {#if $audioMuted}
                <svg viewBox="0 0 20 20" class="size-3.5 text-nv-ash" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                  <path d="M3 8h3l4-3.5v11L6 12H3z" fill="currentColor" stroke="none" />
                  <path d="M13 7.5l4 5M17 7.5l-4 5" stroke-linecap="square" />
                </svg>
              {:else}
                <svg viewBox="0 0 20 20" class="size-3.5 text-nv-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                  <path d="M3 8h3l4-3.5v11L6 12H3z" fill="currentColor" stroke="none" />
                  <path d="M13 7a4 4 0 0 1 0 6M15.2 4.8a7 7 0 0 1 0 10.4" stroke-linecap="round" />
                </svg>
              {/if}
            </button>
            <input
              type="range"
              min="0"
              max="100"
              step="1"
              value={$audioVolume}
              disabled={$audioMuted}
              aria-label="Stadion-Audio Lautstärke"
              data-testid="live-audio-volume-slider"
              class="h-1.5 w-16 cursor-pointer accent-[#76b900] disabled:opacity-40 sm:w-20"
              oninput={(e) => setAudioVolume(Number((e.currentTarget as HTMLInputElement).value))} />
            <span class="nv-num w-7 text-right text-[10px] font-bold text-nv-ash">
              {$audioMuted ? "Aus" : `${$audioVolume}%`}
            </span>
          </div>
        {/if}
      </div>

      {#if match.prior_home_goals != null && match.prior_away_goals != null}
        <div class="mt-1.5 border-t border-white/10 pt-1 text-center text-[11px] text-nv-ash">
          Hinspiel: {match.away_name} {match.prior_away_goals}:{match.prior_home_goals} {match.home_name}
          · <strong class="nv-num text-nv-warning-bright">
            Gesamt: {score[0] + match.prior_home_goals}:{score[1] + match.prior_away_goals}
          </strong>
        </div>
      {/if}
    </header>

    <!-- Hauptbereich: Festes kompaktes Formular oben + intern scrollendes Ereignisprotokoll darunter -->
    <div class="flex min-h-0 flex-1 flex-col gap-2.5 overflow-hidden p-3 sm:p-3.5">
      <!-- Kompaktes Eingabeformular (bleibt immer sichtbar, scrollt nicht weg) -->
      <div class="shrink-0 space-y-2" data-testid="live-sim-form">
        {#if error}
          <p class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3 py-1.5 text-xs font-bold text-nv-on-dark">
            {error}
          </p>
        {/if}

        <!-- Zeile 1: Minute + Schnellwahl in einer kompakten Zeile -->
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-center gap-1.5">
            <span class="mr-0.5 text-[11px] font-bold uppercase tracking-wider text-nv-ash">Min</span>
            <button
              type="button"
              class="nv-btn-neutral inline-flex size-9 min-h-0 items-center justify-center p-0 text-lg leading-none"
              aria-label="Minute zurück"
              onclick={() => setMinute(minute - 1)}>
              −
            </button>
            <input
              class="nv-field nv-num h-9 min-h-0 w-16 px-2 py-1 text-center text-base font-bold"
              type="number"
              inputmode="numeric"
              min="0"
              max="130"
              bind:value={minute}
              aria-label="Minute" />
            <button
              type="button"
              class="nv-btn-neutral inline-flex size-9 min-h-0 items-center justify-center p-0 text-lg leading-none"
              aria-label="Minute vor"
              onclick={() => setMinute(minute + 1)}>
              +
            </button>
            <span class="text-sm font-bold text-nv-ash">'</span>
          </div>

          <div class="flex flex-wrap items-center gap-1">
            {#each quickMinutes as q}
              <button
                type="button"
                class="nv-num inline-flex h-8 items-center justify-center rounded-[2px] border px-2 text-xs font-bold transition-colors {minute === q
                  ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                  : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
                onclick={() => setMinute(q)}>
                {q}'
              </button>
            {/each}
          </div>
        </div>

        <!-- Zeile 2: Team-Umschalter -->
        <div class="grid grid-cols-2 gap-2">
          <button
            type="button"
            class="flex h-9 min-w-0 items-center justify-center gap-2 rounded-[2px] border px-2.5 text-xs font-bold transition-colors sm:text-sm {side === 'home'
              ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
              : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
            data-testid="live-sim-side-home"
            onclick={() => {
              side = "home";
              p1 = p2 = null;
            }}>
            {@render teamBadge(true, 18)}
            <span class="truncate">{match.home_name}</span>
          </button>
          <button
            type="button"
            class="flex h-9 min-w-0 items-center justify-center gap-2 rounded-[2px] border px-2.5 text-xs font-bold transition-colors sm:text-sm {side === 'away'
              ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
              : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
            data-testid="live-sim-side-away"
            onclick={() => {
              side = "away";
              p1 = p2 = null;
            }}>
            {@render teamBadge(false, 18)}
            <span class="truncate">{match.away_name}</span>
          </button>
        </div>

        <!-- Zeile 3: Alle 6 Ereignistypen kompakt in einer Reihe -->
        <div class="grid grid-cols-3 gap-1.5 sm:grid-cols-6">
          {#each eventTypes as [t, label, fullTitle]}
            {@const active = type === t}
            <button
              type="button"
              title={fullTitle}
              class="flex h-10 min-w-0 items-center justify-center gap-1.5 rounded-[2px] border px-2 text-xs font-bold transition-colors {active
                ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
              aria-pressed={active}
              data-testid="live-sim-event-type-{t}"
              onclick={() => {
                type = t;
                if (t !== "goal") {
                  penalty = false;
                  ownGoal = false;
                }
              }}>
              {@render eventIcon(t, active)}
              <span class="truncate leading-none">{label}</span>
            </button>
          {/each}
        </div>

        <!-- Zeile 4: Spieler-Auswahl (strikt gefiltert: nur auf dem Platz; Bank nur bei Wechsel „Rein“) -->
        <div class="grid gap-2 {(type === 'goal' && !ownGoal) || type === 'substitution' ? 'sm:grid-cols-2' : 'grid-cols-1'}">
          <select
            class="nv-field h-10 min-h-0 w-full py-1.5 text-sm"
            bind:value={p1}
            aria-label={type === "substitution" ? "Spieler raus (auf dem Platz)" : "Spieler auf dem Platz"}
            data-testid="live-sim-player1">
            <option value={null}>
              {type === "goal"
                ? `Torschütze (auf dem Platz: ${p1Options.length})`
                : type === "substitution"
                  ? `Spieler raus (auf dem Platz: ${p1Options.length})`
                  : `Spieler (auf dem Platz: ${p1Options.length})`}
            </option>
            {#each p1Options as p (p.id)}
              <option value={p.id}>{optionLabel(p)}</option>
            {/each}
          </select>

          {#if (type === "goal" && !ownGoal) || type === "substitution"}
            <select
              class="nv-field h-10 min-h-0 w-full py-1.5 text-sm"
              bind:value={p2}
              aria-label={type === "substitution" ? "Spieler rein (Bank)" : "Vorlage (auf dem Platz)"}
              data-testid="live-sim-player2">
              <option value={null}>
                {type === "goal"
                  ? "Vorlage (optional, auf dem Platz)"
                  : `Spieler rein (Bank: ${p2Options.length})`}
              </option>
              {#each p2Options as p (p.id)}
                <option value={p.id}>{optionLabel(p)}</option>
              {/each}
            </select>
          {/if}
        </div>

        <!-- Zeile 5: Event-Optionen + Button „Ereignis hinzufügen“ gemeinsam kompakt in einer Zeile -->
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex flex-wrap items-center gap-3">
            {#if type === "goal"}
              <label class="inline-flex h-9 cursor-pointer items-center gap-2 px-1 text-xs font-semibold text-nv-on-dark sm:text-sm">
                <input class="size-5 shrink-0 accent-[#76b900]" type="checkbox" bind:checked={penalty} />
                Elfmeter
              </label>
              <label class="inline-flex h-9 cursor-pointer items-center gap-2 px-1 text-xs font-semibold text-nv-on-dark sm:text-sm">
                <input
                  class="size-5 shrink-0 accent-[#76b900]"
                  type="checkbox"
                  bind:checked={ownGoal}
                  onchange={() => {
                    if (ownGoal) p2 = null;
                  }} />
                Eigentor
              </label>
            {:else if type === "injury"}
              <div class="flex flex-wrap items-center gap-1">
                <span class="mr-1 text-[11px] font-bold uppercase tracking-wider text-nv-ash">Ausfall:</span>
                {#each injuryDurationOptions as [val, label]}
                  <button
                    type="button"
                    class="nv-num inline-flex h-8 items-center justify-center rounded-[2px] border px-2 text-xs font-bold transition-colors {injuryDuration === val
                      ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                      : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
                    aria-pressed={injuryDuration === val}
                    onclick={() => (injuryDuration = val)}>
                    {label}
                  </button>
                {/each}
              </div>
            {:else}
              <span class="text-xs text-nv-ash">
                Auf dem Platz: <strong class="nv-num text-nv-on-dark">{onPitchPlayers.length}</strong> · Bank:
                <strong class="nv-num text-nv-on-dark">{benchPlayers.length}</strong>
              </span>
            {/if}
          </div>

          <button
            type="button"
            class="nv-btn-outline min-h-10 w-full px-5 py-2 text-sm sm:w-auto sm:min-w-52"
            data-testid="live-sim-add-event-btn"
            onclick={addEvent}>
            Ereignis hinzufügen
          </button>
        </div>

        {#if needsKnockoutDecision}
          <div class="nv-subpanel flex flex-wrap items-center justify-between gap-2 border-nv-warning-bright/60 bg-nv-warning-bright/10 px-3 py-2">
            <span class="text-xs font-bold uppercase tracking-wider text-nv-warning-bright">
              {match.prior_home_goals != null
                ? "Relegation, Gesamt-Remis: Sieger Elfmeterschießen"
                : "K.o.-Spiel, Remis: Wer kommt weiter?"}
            </span>
            <select
              class="nv-field h-9 min-h-0 w-full py-1 text-xs sm:w-64"
              bind:value={winnerId}
              aria-label="Sieger im Elfmeterschießen">
              <option value={null}>automatisch (Elfmeterschießen)</option>
              <option value={match.home_id}>{match.home_name}</option>
              <option value={match.away_id}>{match.away_name}</option>
            </select>
          </div>
        {/if}
      </div>

      <!-- Ereignis-Protokoll-Liste: scrollt ausschließlich intern -->
      <div class="nv-subpanel flex min-h-0 flex-1 flex-col overflow-hidden p-2.5">
        <div class="mb-1.5 flex shrink-0 items-center justify-between gap-2">
          <span class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">
            Ereignis-Protokoll
          </span>
          <span class="nv-num text-[11px] text-nv-ash">
            {events.length} {events.length === 1 ? "Ereignis" : "Ereignisse"} · Platz {onPitchPlayers.length} / Bank {benchPlayers.length}
          </span>
        </div>
        <div
          class="scroll-y min-h-[68px] flex-1 overflow-y-auto pr-1"
          data-testid="live-sim-events-scroll">
          {#if events.length > 0}
            <ul class="divide-y divide-white/10" data-testid="live-sim-events-list">
              {#each events as e, i}
                <li class="flex items-center gap-2 py-1.5 first:pt-0 last:pb-0">
                  <span class="nv-badge shrink-0 border border-white/20 bg-[#181818] px-1.5 py-0.5 text-[11px] text-nv-primary">
                    {e.minute}'
                  </span>
                  <span class="min-w-0 flex-1 truncate text-xs text-nv-on-dark sm:text-sm">
                    <strong>{e.club_id === match.home_id ? match.home_name : match.away_name}</strong> – {describe(e)}
                  </span>
                  <button
                    type="button"
                    class="nv-btn-danger min-h-7 shrink-0 px-2 py-0.5 text-[11px]"
                    aria-label="Ereignis entfernen"
                    onclick={() => removeEvent(i)}>
                    Entfernen
                  </button>
                </li>
              {/each}
            </ul>
          {:else}
            <p class="py-2 text-xs text-nv-ash">
              Noch keine Ereignisse eingetragen. Ohne Tore endet die Partie 0:0.
            </p>
          {/if}
        </div>
      </div>
    </div>

    <!-- Kompakte Fußzeile (sticky unten): Startaufstellung + Abpfiff -->
    <footer class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-t border-white/15 bg-[#111111] px-3.5 py-2.5">
      <div class="flex flex-wrap items-center gap-2">
        {#if onopenlineup}
          <button
            type="button"
            class="nv-btn-neutral min-h-10 px-3 py-1.5 text-xs"
            data-testid="live-sim-lineup-btn"
            onclick={onopenlineup}>
            Aufstellung
          </button>
        {/if}
        <span class="text-xs text-nv-ash">
          {events.length === 0
            ? "Spiel läuft · Bereit für Ereignisse"
            : `${events.length} ${events.length === 1 ? "Ereignis" : "Ereignisse"} erfasst`}
        </span>
      </div>
      <button
        type="button"
        class="nv-btn-primary min-h-10 w-full px-6 py-2 text-sm sm:w-auto sm:min-w-44"
        disabled={saving}
        data-testid="live-sim-abpfiff-btn"
        onclick={finishMatch}>
        {saving ? "Speichere Ergebnis …" : "Abpfiff"}
      </button>
    </footer>
  </div>
</div>
