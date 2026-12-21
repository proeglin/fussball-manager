<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import Logo from "./Logo.svelte";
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

  let {
    match,
    squads,
    onfinished,
  }: {
    match: MatchView;
    squads: Record<number, Squad>;
    onfinished: (result: { home_goals: number; away_goals: number; eventsCount: number }) => Promise<void> | void;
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

  const eventTypes: [MatchEvent["type"], string][] = [
    ["goal", "Tor"],
    ["yellow_card", "Gelbe Karte"],
    ["red_card", "Rote Karte"],
    ["substitution", "Wechsel"],
    ["injury", "Verletzung"],
    ["penalty_missed", "Elfmeter verschossen"],
  ];

  const quickMinutes = [1, 15, 30, 45, 60, 75, 90];
  const setMinute = (m: number) => (minute = Math.min(130, Math.max(0, m)));

  const clubId = $derived(side === "home" ? match.home_id : match.away_id);
  const activeLineup = $derived(
    side === "home" ? (match.home_lineup ?? null) : (match.away_lineup ?? null),
  );

  const players = $derived.by<Player[]>(() => {
    const raw = squads[clubId]?.players ?? [];
    const starterOrder = new Map<number, number>();
    if (activeLineup) {
      activeLineup.starter_ids.forEach((id, idx) => starterOrder.set(id, idx));
    }
    return [...raw].sort((a, b) => {
      const aStarter = starterOrder.has(a.id);
      const bStarter = starterOrder.has(b.id);
      if (aStarter !== bStarter) return aStarter ? -1 : 1;
      if (aStarter && bStarter) return (starterOrder.get(a.id) ?? 0) - (starterOrder.get(b.id) ?? 0);
      return Number(isUnavailable(a)) - Number(isUnavailable(b)) || b.overall - a.overall;
    });
  });

  const starterPlayers = $derived.by<Player[]>(() => {
    if (!activeLineup) return [];
    const byId = new Map((squads[clubId]?.players ?? []).map((p) => [p.id, p]));
    return activeLineup.starter_ids.map((id) => byId.get(id)).filter((p): p is Player => Boolean(p));
  });

  const nonStarterPlayers = $derived.by<Player[]>(() => {
    if (!activeLineup) return players;
    const set = new Set(activeLineup.starter_ids);
    return players.filter((p) => !set.has(p.id));
  });

  const optionLabel = (p: Player) => {
    const tag = suspensionShortText(p) ?? injuryShortText(p);
    return tag ? `${p.name} (${p.position}) — ${tag}` : `${p.name} (${p.position})`;
  };

  const nameOf = (id: number) =>
    Object.values(squads).flatMap((s) => s.players).find((p) => p.id === id)?.name ?? `#${id}`;

  const score = $derived.by(() => {
    let h = 0, a = 0;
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
    if (p1 == null) return (error = "Spieler wählen");
    error = "";
    const base = { minute, club_id: clubId };
    let e: MatchEvent;
    if (type === "goal") {
      e = { ...base, type, scorer: p1, assist: ownGoal ? null : p2, penalty, own_goal: ownGoal };
    } else if (type === "substitution") {
      if (p2 == null) return (error = "Einzuwechselnden Spieler wählen");
      e = { ...base, type, player_out: p1, player_in: p2 };
    } else if (type === "injury") {
      e = { ...base, type, player: p1, matches_out: injuryDuration ?? undefined };
    } else {
      e = { ...base, type, player: p1 } as MatchEvent;
    }
    events = [...events, e].sort((a, b) => a.minute - b.minute);
    playLiveMatchEvent(e, match.home_id, match.home_name, match.away_name);
    p1 = p2 = null;
  }

  async function finishMatch() {
    if (saving) return;
    saving = true;
    error = "";
    audioStoppedOnFinish = true;
    stopLiveMatchAudio(true);
    try {
      const r = await api.submitMatch(match.id, events, needsKnockoutDecision ? (winnerId ?? undefined) : undefined);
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

{#snippet eventIcon(kind: MatchEvent["type"], active: boolean)}
  {#if kind === "goal"}
    <svg viewBox="0 0 20 20" class="size-5" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <circle cx="10" cy="10" r="7.5" />
      <polygon points="10,6 13.5,8.5 12.2,12.5 7.8,12.5 6.5,8.5" fill="currentColor" stroke="none" />
    </svg>
  {:else if kind === "yellow_card"}
    <svg viewBox="0 0 20 20" class="size-5" aria-hidden="true">
      <rect x="5" y="2.5" width="10" height="15" rx="1" fill={active ? "#000000" : "#ef9100"} stroke={active ? "#000000" : "#ef9100"} stroke-width="1" />
    </svg>
  {:else if kind === "red_card"}
    <svg viewBox="0 0 20 20" class="size-5" aria-hidden="true">
      <rect x="5" y="2.5" width="10" height="15" rx="1" fill={active ? "#000000" : "#e52020"} stroke={active ? "#000000" : "#e52020"} stroke-width="1" />
    </svg>
  {:else if kind === "substitution"}
    <svg viewBox="0 0 20 20" class="size-5" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <path d="M4 7h11m0 0l-3-3m3 3l-3 3M16 13H5m0 0l3-3m-3 3l3 3" stroke-linecap="square" stroke-linejoin="miter" />
    </svg>
  {:else if kind === "injury"}
    <svg viewBox="0 0 20 20" class="size-5" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <path d="M10 4v12M4 10h12" stroke-linecap="square" />
    </svg>
  {:else}
    <svg viewBox="0 0 20 20" class="size-5" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <rect x="3" y="3" width="14" height="14" rx="1" />
      <path d="M7 7l6 6M13 7l-6 6" stroke-linecap="square" />
    </svg>
  {/if}
{/snippet}

<!-- Nicht wegklickbares Live-Simulations-Popup (kein X-Button, kein Backdrop-Close, kein Escape-Close) -->
<div
  class="fixed inset-0 z-50 flex items-center justify-center bg-black/85 p-2 sm:p-4 md:p-6"
  role="dialog"
  aria-modal="true"
  aria-label="Live-Simulation {match.home_name} gegen {match.away_name}"
  data-testid="live-sim-backdrop">
  <div
    class="relative flex max-h-[94dvh] w-full max-w-3xl flex-col overflow-hidden rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark"
    data-testid="live-sim-modal">
    <span class="absolute top-0 left-0 z-10 size-3 bg-nv-primary" aria-hidden="true"></span>

    <!-- Kopfzeile (sticky oben): LIVE-Indikator + Live-Scoreboard (bewusst ohne Schließen-Button) -->
    <header class="shrink-0 border-b border-white/15 bg-[#111111] px-4 py-3.5 md:px-5">
      <div class="mb-2 flex flex-wrap items-center justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2">
          <span class="nv-badge inline-flex items-center gap-1.5 border border-nv-primary/60 bg-nv-primary/15 text-nv-primary">
            <span class="inline-block size-2 animate-pulse rounded-full bg-nv-primary" aria-hidden="true"></span>
            LIVE
          </span>
          {#if match.round_name}
            <span class="truncate text-xs font-bold uppercase tracking-wider text-nv-ash">{match.round_name}</span>
          {/if}
        </div>
        {#if $anyAudioDlcInstalled}
          <div
            class="flex shrink-0 items-center gap-2 rounded-[2px] border border-white/12 bg-[#181818] px-2 py-1"
            data-testid="live-audio-controls">
            <button
              type="button"
              class="inline-flex size-8 items-center justify-center rounded-[2px] border border-white/15 bg-[#111111] text-nv-on-dark transition-colors hover:border-nv-primary"
              aria-label={$audioMuted ? "Stadion-Audio einschalten" : "Stadion-Audio stummschalten"}
              aria-pressed={$audioMuted}
              data-testid="live-audio-mute-btn"
              onclick={toggleAudioMuted}>
              {#if $audioMuted}
                <svg viewBox="0 0 20 20" class="size-4 text-nv-ash" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                  <path d="M3 8h3l4-3.5v11L6 12H3z" fill="currentColor" stroke="none" />
                  <path d="M13 7.5l4 5M17 7.5l-4 5" stroke-linecap="square" />
                </svg>
              {:else}
                <svg viewBox="0 0 20 20" class="size-4 text-nv-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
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
              class="h-1.5 w-20 cursor-pointer accent-[#76b900] disabled:opacity-40 sm:w-24"
              oninput={(e) => setAudioVolume(Number((e.currentTarget as HTMLInputElement).value))} />
            <span class="nv-num w-8 text-right text-[11px] font-bold text-nv-ash">
              {$audioMuted ? "Aus" : `${$audioVolume}%`}
            </span>
          </div>
        {/if}
      </div>

      <div class="flex flex-wrap items-center justify-center gap-3 text-center">
        <div class="flex min-w-0 items-center gap-2 text-base font-bold text-nv-on-dark md:text-lg">
          <Logo name={match.home_name} size={32} />
          <span class="truncate">{match.home_name}</span>
        </div>
        <span
          class="nv-badge nv-num bg-nv-primary px-4 py-1.5 text-2xl font-bold text-nv-on-primary"
          data-testid="live-sim-score">
          {score[0]}:{score[1]}
        </span>
        <div class="flex min-w-0 items-center gap-2 text-base font-bold text-nv-on-dark md:text-lg">
          <span class="truncate">{match.away_name}</span>
          <Logo name={match.away_name} size={32} />
        </div>
      </div>

      {#if match.prior_home_goals != null && match.prior_away_goals != null}
        <div class="mt-2 border-t border-white/10 pt-2 text-center text-xs text-nv-ash">
          Hinspiel: {match.away_name} {match.prior_away_goals}:{match.prior_home_goals} {match.home_name}
          · <strong class="nv-num text-nv-warning-bright">
            Gesamt: {score[0] + match.prior_home_goals}:{score[1] + match.prior_away_goals}
          </strong>
        </div>
      {/if}
    </header>

    <!-- Mittelteil (sauber scrollbar): Alle Live-Simulations-Bedienelemente -->
    <div class="scroll-y flex-1 space-y-4 p-4 md:p-5">
      {#if error}
        <p class="rounded-[2px] border border-nv-error bg-nv-error/15 p-3 text-sm font-bold text-nv-on-dark">{error}</p>
      {/if}

      <div>
        <span class="mb-1.5 block text-xs font-bold uppercase tracking-wider text-nv-ash">Minute</span>
        <div class="flex items-center gap-2">
          <button
            type="button"
            class="nv-btn-neutral size-11 p-0 text-xl"
            aria-label="Minute zurück"
            onclick={() => setMinute(minute - 1)}>
            −
          </button>
          <input
            class="nv-field nv-num w-20 text-center text-xl font-bold"
            type="number"
            inputmode="numeric"
            min="0"
            max="130"
            bind:value={minute}
            aria-label="Minute" />
          <button
            type="button"
            class="nv-btn-neutral size-11 p-0 text-xl"
            aria-label="Minute vor"
            onclick={() => setMinute(minute + 1)}>
            +
          </button>
          <span class="text-lg font-bold text-nv-ash">'</span>
        </div>
        <div class="scroll-x mt-2.5">
          <div class="flex w-max gap-1.5">
            {#each quickMinutes as q}
              <button
                type="button"
                class="touch nv-num rounded-[2px] border px-3 text-sm font-bold transition-colors {minute === q
                  ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                  : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
                onclick={() => setMinute(q)}>
                {q}'
              </button>
            {/each}
          </div>
        </div>
      </div>

      <div class="grid grid-cols-2 gap-2">
        <button
          type="button"
          class="touch flex min-w-0 items-center justify-center gap-2 rounded-[2px] border px-3 py-2 text-sm font-bold transition-colors {side === 'home'
            ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
            : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
          onclick={() => {
            side = "home";
            p1 = p2 = null;
          }}>
          <Logo name={match.home_name} size={18} />
          <span class="truncate">{match.home_name}</span>
        </button>
        <button
          type="button"
          class="touch flex min-w-0 items-center justify-center gap-2 rounded-[2px] border px-3 py-2 text-sm font-bold transition-colors {side === 'away'
            ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
            : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
          onclick={() => {
            side = "away";
            p1 = p2 = null;
          }}>
          <Logo name={match.away_name} size={18} />
          <span class="truncate">{match.away_name}</span>
        </button>
      </div>

      <div class="grid grid-cols-2 gap-2 sm:grid-cols-3">
        {#each eventTypes as [t, label]}
          {@const active = type === t}
          <button
            type="button"
            class="touch flex h-16 flex-col items-center justify-center gap-1.5 rounded-[2px] border px-2 text-xs font-bold transition-colors {active
              ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
              : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
            aria-pressed={active}
            onclick={() => (type = t)}>
            {@render eventIcon(t, active)}
            <span class="leading-none">{label}</span>
          </button>
        {/each}
      </div>

      <div class="grid gap-2 sm:grid-cols-2">
        <select class="nv-field w-full" bind:value={p1} aria-label="Spieler">
          <option value={null}>{type === "goal" ? "Torschütze" : type === "substitution" ? "Raus" : "Spieler"}</option>
          {#if activeLineup && starterPlayers.length > 0}
            <optgroup label="Startelf ({activeLineup.formation})">
              {#each starterPlayers as p (p.id)}
                <option value={p.id} disabled={isUnavailable(p)}>{optionLabel(p)}</option>
              {/each}
            </optgroup>
            <optgroup label="Bank &amp; Kader">
              {#each nonStarterPlayers as p (p.id)}
                <option value={p.id} disabled={isUnavailable(p)}>{optionLabel(p)}</option>
              {/each}
            </optgroup>
          {:else}
            {#each players as p (p.id)}
              <option value={p.id} disabled={isUnavailable(p)}>{optionLabel(p)}</option>
            {/each}
          {/if}
        </select>
        {#if (type === "goal" && !ownGoal) || type === "substitution"}
          <select class="nv-field w-full" bind:value={p2} aria-label="Zweiter Spieler">
            <option value={null}>{type === "goal" ? "Vorlage (optional)" : "Rein"}</option>
            {#if activeLineup && starterPlayers.length > 0}
              <optgroup label="Startelf ({activeLineup.formation})">
                {#each starterPlayers.filter((p) => p.id !== p1) as p (p.id)}
                  <option value={p.id} disabled={isUnavailable(p)}>{optionLabel(p)}</option>
                {/each}
              </optgroup>
              <optgroup label="Bank &amp; Kader">
                {#each nonStarterPlayers.filter((p) => p.id !== p1) as p (p.id)}
                  <option value={p.id} disabled={isUnavailable(p)}>{optionLabel(p)}</option>
                {/each}
              </optgroup>
            {:else}
              {#each players.filter((p) => p.id !== p1) as p (p.id)}
                <option value={p.id} disabled={isUnavailable(p)}>{optionLabel(p)}</option>
              {/each}
            {/if}
          </select>
        {/if}
      </div>

      {#if type === "goal"}
        <div class="flex flex-wrap gap-5">
          <label class="touch inline-flex min-h-11 cursor-pointer items-center gap-2.5 px-1 text-sm font-semibold text-nv-on-dark">
            <input class="size-6 shrink-0 accent-[#76b900]" type="checkbox" bind:checked={penalty} /> Elfmeter
          </label>
          <label class="touch inline-flex min-h-11 cursor-pointer items-center gap-2.5 px-1 text-sm font-semibold text-nv-on-dark">
            <input class="size-6 shrink-0 accent-[#76b900]" type="checkbox" bind:checked={ownGoal} /> Eigentor
          </label>
        </div>
      {:else if type === "injury"}
        <div>
          <span class="mb-1.5 block text-xs font-bold uppercase tracking-wider text-nv-ash">Ausfalldauer</span>
          <div class="flex flex-wrap gap-1.5">
            {#each injuryDurationOptions as [val, label]}
              <button
                type="button"
                class="touch nv-num rounded-[2px] border px-3 text-sm font-bold transition-colors {injuryDuration === val
                  ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                  : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
                aria-pressed={injuryDuration === val}
                onclick={() => (injuryDuration = val)}>
                {label}
              </button>
            {/each}
          </div>
        </div>
      {/if}

      <button type="button" class="nv-btn-outline w-full" data-testid="live-sim-add-event-btn" onclick={addEvent}>
        Ereignis hinzufügen
      </button>

      {#if needsKnockoutDecision}
        <div class="nv-subpanel space-y-2 border-nv-warning-bright/60 bg-nv-warning-bright/10 p-3">
          <span class="block text-xs font-bold uppercase tracking-wider text-nv-warning-bright">
            {match.prior_home_goals != null
              ? "Relegation, Gesamt-Remis: Wer gewinnt das Elfmeterschießen?"
              : "K.o.-Spiel, Remis: Wer kommt weiter?"}
          </span>
          <select class="nv-field w-full" bind:value={winnerId} aria-label="Sieger im Elfmeterschießen">
            <option value={null}>automatisch (Elfmeterschießen)</option>
            <option value={match.home_id}>{match.home_name}</option>
            <option value={match.away_id}>{match.away_name}</option>
          </select>
        </div>
      {/if}

      <div class="nv-subpanel p-3">
        <div class="mb-2 flex items-center justify-between gap-2">
          <span class="text-xs font-bold uppercase tracking-wider text-nv-ash">Ereignisse</span>
          <span class="nv-num text-xs text-nv-ash">{events.length}</span>
        </div>
        {#if events.length > 0}
          <ul class="divide-y divide-white/10" data-testid="live-sim-events-list">
            {#each events as e, i}
              <li class="flex items-center gap-2.5 py-2 first:pt-0 last:pb-0">
                <span class="nv-badge border border-white/20 bg-[#181818] text-nv-primary">{e.minute}'</span>
                <span class="min-w-0 flex-1 text-sm text-nv-on-dark">
                  <strong>{e.club_id === match.home_id ? match.home_name : match.away_name}</strong> – {describe(e)}
                </span>
                <button
                  type="button"
                  class="nv-btn-danger shrink-0 text-xs"
                  aria-label="Ereignis entfernen"
                  onclick={() => (events = events.filter((_, j) => j !== i))}>
                  Entfernen
                </button>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="text-xs text-nv-ash">Noch keine Ereignisse eingetragen. Ohne Tore endet die Partie 0:0.</p>
        {/if}
      </div>
    </div>

    <!-- Fußzeile (sticky unten): Prominenter Abschluss-Button Abpfiff -->
    <footer class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t border-white/15 bg-[#111111] px-4 py-3.5 md:px-5">
      <span class="text-xs text-nv-ash">
        {events.length === 0
          ? "Spiel läuft · Bereit für Ereignisse"
          : `${events.length} ${events.length === 1 ? "Ereignis" : "Ereignisse"} erfasst`}
      </span>
      <button
        type="button"
        class="nv-btn-primary w-full sm:w-auto sm:min-w-48"
        disabled={saving}
        data-testid="live-sim-abpfiff-btn"
        onclick={finishMatch}>
        {saving ? "Speichere Ergebnis …" : "Abpfiff"}
      </button>
    </footer>
  </div>
</div>
