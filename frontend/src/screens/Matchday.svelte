<script lang="ts">
  import Logo from "../lib/Logo.svelte";
  import LineupModal from "../lib/LineupModal.svelte";
  import MatchdayLiveModal from "../lib/MatchdayLiveModal.svelte";
  import MatchReportModal from "../lib/MatchReportModal.svelte";
  import {
    api,
    type MatchEvent,
    type MatchLineupOptions,
    type MatchView,
    type Overview,
    type Player,
    type Squad,
    type StepResultsView,
  } from "../lib/api";
  import {
    injuryBadgeText,
    injuryShortText,
    isUnavailable,
    suspensionBadgeText,
    suspensionShortText,
  } from "../lib/availability";

  let {
    overview,
    onchange,
    onautosave,
    onopenseasonend,
    onfinishcomplete,
  }: {
    overview: Overview;
    onchange: () => void;
    onautosave?: () => void;
    onopenseasonend?: () => void;
    onfinishcomplete?: (seasonOver: boolean) => void;
  } = $props();

  // "" = alle Wettbewerbe des aktuellen Kalenderschritts
  let leagueId = $state("");
  let winnerId = $state<number | null>(null);
  const compName = (id: string) =>
    overview.leagues.find((l) => l.id === id)?.name ??
    overview.competitions.find((c) => c.id === id)?.name ??
    overview.postseason?.find((p) => p.id === id)?.name ??
    id;
  const isPostseasonMatch = (id: string) =>
    (overview.postseason ?? []).some((p) => p.id === id);
  let matches = $state<MatchView[]>([]);
  let selected = $state<MatchView | null>(null);
  let lineupOpen = $state(false);
  let reportMatchId = $state<number | null>(null);
  let finishing = $state(false);
  let liveModalData = $state<{
    stepResults: StepResultsView;
    simulatedMatchIds: Set<number>;
    initialLeagueId: string;
    seasonOver: boolean;
  } | null>(null);
  let squads = $state<Record<number, Squad>>({});
  let events = $state<MatchEvent[]>([]);
  let message = $state("");
  let error = $state("");

  // Ticker-Formular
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

  const clubId = $derived(selected ? (side === "home" ? selected.home_id : selected.away_id) : 0);
  const activeLineup = $derived(
    selected ? (side === "home" ? selected.home_lineup ?? null : selected.away_lineup ?? null) : null,
  );
  const hasCustomLineup = $derived(Boolean(selected?.home_lineup || selected?.away_lineup));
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
  const homeAbsences = $derived<Player[]>(
    selected ? (squads[selected.home_id]?.players ?? []).filter(isUnavailable) : [],
  );
  const awayAbsences = $derived<Player[]>(
    selected ? (squads[selected.away_id]?.players ?? []).filter(isUnavailable) : [],
  );
  const optionLabel = (p: Player) => {
    const tag = suspensionShortText(p) ?? injuryShortText(p);
    return tag ? `${p.name} (${p.position}) — ${tag}` : `${p.name} (${p.position})`;
  };
  const nameOf = (id: number) =>
    Object.values(squads).flatMap((s) => s.players).find((p) => p.id === id)?.name ?? `#${id}`;
  const score = $derived.by(() => {
    if (!selected) return [0, 0];
    let h = 0, a = 0;
    for (const e of events) {
      if (e.type !== "goal") continue;
      const forHome = (e.club_id === selected.home_id) !== !!e.own_goal;
      forHome ? h++ : a++;
    }
    return [h, a];
  });

  async function load() {
    try {
      matches = await api.matchday(leagueId || undefined);
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => {
    leagueId;
    overview.current_matchday;
    overview.season_year;
    selected = null;
    squads = {};
    load();
  });

  async function handleLineupSaved(updated: MatchLineupOptions) {
    await load();
    if (selected && selected.id === updated.match_id) {
      const fresh = matches.find((m) => m.id === updated.match_id);
      if (fresh) selected = fresh;
    }
    onautosave?.();
  }

  async function select(m: MatchView) {
    if (m.status === "played") {
      reportMatchId = m.id;
      return;
    }
    selected = m;
    lineupOpen = false;
    events = [];
    message = error = "";
    p1 = p2 = null;
    injuryDuration = null;
    winnerId = null;
    for (const id of [m.home_id, m.away_id]) squads[id] = await api.squad(id);
  }

  function addEvent() {
    if (!selected || p1 == null) return (error = "Spieler wählen");
    error = "";
    const base = { minute, club_id: clubId };
    let e: MatchEvent;
    if (type === "goal") e = { ...base, type, scorer: p1, assist: ownGoal ? null : p2, penalty, own_goal: ownGoal };
    else if (type === "substitution") {
      if (p2 == null) return (error = "Einzuwechselnden Spieler wählen");
      e = { ...base, type, player_out: p1, player_in: p2 };
    } else if (type === "injury") {
      e = { ...base, type, player: p1, matches_out: injuryDuration ?? undefined };
    } else e = { ...base, type, player: p1 } as MatchEvent;
    events = [...events, e].sort((a, b) => a.minute - b.minute);
    p1 = p2 = null;
  }

  async function save() {
    if (!selected) return;
    try {
      const r = await api.submitMatch(selected.id, events, winnerId ?? undefined);
      message = `${selected.home_name} ${r.home_goals}:${r.away_goals} ${selected.away_name} gespeichert`;
      selected = null;
      await load();
      onautosave?.();
    } catch (e) {
      error = String(e);
    }
  }

  async function finish() {
    if (finishing) return;
    finishing = true;
    error = "";
    try {
      const allStepMatches = await api.matchday(undefined, overview.current_matchday);
      const openIds = new Set(
        allStepMatches.filter((m) => m.status === "scheduled").map((m) => m.id),
      );
      const s = await api.finishMatchday();
      const stepResults = await api.stepResults(s.finished_matchday);
      selected = null;
      onautosave?.();
      liveModalData = {
        stepResults,
        simulatedMatchIds: openIds,
        initialLeagueId: leagueId,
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

  const describe = (e: MatchEvent) => {
    switch (e.type) {
      case "goal": return `Tor${e.own_goal ? " (Eigentor)" : e.penalty ? " (Elfmeter)" : ""}: ${nameOf(e.scorer)}${e.assist ? ` · Vorlage ${nameOf(e.assist)}` : ""}`;
      case "substitution": return `Wechsel: ${nameOf(e.player_out)} → ${nameOf(e.player_in)}`;
      case "yellow_card": return `Gelbe Karte: ${nameOf(e.player)}`;
      case "red_card": return `Rote Karte: ${nameOf(e.player)}`;
      case "injury": return `Verletzung: ${nameOf(e.player)} (${e.matches_out ? `${e.matches_out} Sp.` : "Auto"})`;
      case "penalty_missed": return `Elfmeter verschossen: ${nameOf(e.player)}`;
    }
  };
</script>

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

{#if overview.season_finished || overview.season_over}
  <section
    class="nv-panel relative mb-5 flex flex-wrap items-center justify-between gap-4 border-nv-primary p-5 md:p-6"
    aria-label="Saisonabschluss">
    <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>
    <div class="min-w-0">
      <p class="text-[11px] font-bold uppercase tracking-wider text-nv-primary">Saisonende erreicht</p>
      <h2 class="mt-0.5 text-xl font-bold text-nv-on-dark md:text-2xl">
        Saison {overview.season_label} abgeschlossen
      </h2>
      <p class="mt-1 text-sm text-nv-on-dark-mute">
        Alle Spieltage und Pokalrunden wurden gespielt. Starte jetzt den Übergang in die Saison {overview.next_season_label}.
      </p>
    </div>
    {#if onopenseasonend}
      <button
        type="button"
        class="nv-btn-primary w-full sm:w-auto"
        onclick={onopenseasonend}>
        Saisonabschluss &amp; Wechsel
      </button>
    {/if}
  </section>
{:else}
  <div class="nv-panel mb-5 flex flex-wrap items-center gap-3 p-3.5">
    <select class="nv-field w-full md:w-auto md:min-w-72" bind:value={leagueId} aria-label="Wettbewerb filtern">
      <option value="">Alle Wettbewerbe</option>
      {#each overview.leagues as l}<option value={l.id}>{l.name}</option>{/each}
      {#each overview.competitions as c}<option value={c.id}>{c.name}</option>{/each}
      {#each overview.postseason ?? [] as p}<option value={p.id}>{p.name}</option>{/each}
    </select>
    <button
      type="button"
      class="nv-btn-primary w-full md:ml-auto md:w-auto"
      disabled={finishing}
      onclick={finish}>
      {finishing ? "Starte Simulation …" : "Spieltag abschließen (Rest simulieren)"}
    </button>
  </div>
{/if}

{#if message}
  <p class="mb-4 rounded-[2px] border border-nv-primary bg-nv-primary/15 p-3.5 font-bold text-nv-on-dark">{message}</p>
{/if}
{#if error}
  <p class="mb-4 rounded-[2px] border border-nv-error bg-nv-error/15 p-3.5 font-bold text-nv-on-dark">{error}</p>
{/if}

{#if !(overview.season_finished || overview.season_over)}
  <div class="grid min-w-0 items-start gap-5 lg:grid-cols-2">
    <section class="nv-panel relative min-w-0 overflow-hidden p-4 md:p-5">
      <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
      <div class="mb-3 flex flex-wrap items-baseline justify-between gap-2 border-b border-white/12 pb-2.5">
        <h2 class="text-lg font-bold text-nv-on-dark">
          {overview.current_step?.label ?? `${overview.current_matchday}. Spieltag`}
        </h2>
        {#if overview.current_step?.date}
          <span class="nv-num text-xs font-bold text-nv-ash">{overview.current_step.date}</span>
        {/if}
      </div>

      <ul class="scroll-y max-h-[70vh] space-y-2 pr-1">
        {#each matches as m}
          {@const isSelected = selected?.id === m.id}
          {@const isOpen = m.status === "scheduled"}
          <li>
            <button
              type="button"
              class="touch flex w-full min-w-0 cursor-pointer flex-wrap items-center gap-2 rounded-[2px] border p-3 text-left transition-colors sm:flex-nowrap sm:gap-3 {isSelected
                ? 'border-nv-primary bg-[#1d2b06] text-nv-on-dark'
                : isOpen
                  ? 'border-white/12 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'
                  : 'border-white/15 bg-[#101010] text-nv-on-dark hover:border-nv-primary'}"
              onclick={() => select(m)}>
              <span class="min-w-0 flex-1 basis-[12rem]">
                <span class="flex items-center gap-1.5 truncate text-xs text-nv-ash">
                  {#if isPostseasonMatch(m.league_id)}
                    <span class="nv-badge border border-nv-warning-bright/60 bg-nv-warning-bright/15 px-1.5 py-0 text-[10px] text-nv-warning-bright">
                      Postseason
                    </span>
                  {/if}
                  <span class="truncate">{compName(m.league_id)}{m.round_name ? ` · ${m.round_name}` : ""}</span>
                </span>
                <span class="mt-0.5 flex min-w-0 items-center gap-1.5 text-sm font-bold text-nv-on-dark">
                  <Logo name={m.home_name} size={18} />
                  <span class="min-w-0 truncate">{m.home_name}</span>
                  <span class="shrink-0 text-nv-stone">–</span>
                  <span class="min-w-0 truncate">{m.away_name}</span>
                  <Logo name={m.away_name} size={18} />
                </span>
              </span>

              <span class="ml-auto flex shrink-0 items-center gap-2">
                <span class="nv-badge border border-white/20 bg-black px-2.5 py-1 text-sm text-nv-on-dark">
                  {m.status === "played" ? `${m.home_goals}:${m.away_goals}` : "–:–"}
                </span>

                {#if isOpen}
                  <span class="flex items-center gap-1.5">
                    {#if m.home_lineup || m.away_lineup}
                      <span
                        class="inline-block size-2 bg-nv-primary"
                        title="Eigene Startaufstellung gesetzt"
                        aria-label="Eigene Startaufstellung gesetzt"></span>
                    {/if}
                    <span class="nv-badge {isSelected ? 'bg-nv-primary text-nv-on-primary' : 'border border-nv-primary/60 bg-nv-primary/15 text-nv-primary'}">
                      Ticker
                    </span>
                  </span>
                {:else if m.manual}
                  <span class="nv-badge bg-nv-primary text-nv-on-primary">Ticker · Bericht</span>
                {:else}
                  <span class="nv-badge border border-white/20 bg-[#1f1f1f] text-nv-on-dark">Bericht</span>
                {/if}
              </span>
            </button>
          </li>
        {:else}
          <li class="py-3 text-sm text-nv-ash">Keine Spiele in diesem Schritt.</li>
        {/each}
      </ul>
    </section>

    {#if selected}
      <section class="nv-panel relative space-y-4 p-4 md:p-5">
        <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
        <div class="nv-subpanel flex flex-wrap items-center justify-center gap-3 p-4 text-center">
          <div class="flex items-center gap-2 text-base font-bold text-nv-on-dark md:text-lg">
            <Logo name={selected.home_name} size={32} />
            <span>{selected.home_name}</span>
          </div>
          <span class="nv-badge nv-num bg-nv-primary px-4 py-1.5 text-2xl font-bold text-nv-on-primary">
            {score[0]}:{score[1]}
          </span>
          <div class="flex items-center gap-2 text-base font-bold text-nv-on-dark md:text-lg">
            <span>{selected.away_name}</span>
            <Logo name={selected.away_name} size={32} />
          </div>
          {#if selected.prior_home_goals != null && selected.prior_away_goals != null}
            <div class="w-full border-t border-white/10 pt-2 text-xs text-nv-ash">
              Hinspiel: {selected.away_name} {selected.prior_away_goals}:{selected.prior_home_goals} {selected.home_name}
              · <strong class="nv-num text-nv-warning-bright">
                Gesamt: {score[0] + selected.prior_home_goals}:{score[1] + selected.prior_away_goals}
              </strong>
            </div>
          {/if}
        </div>

        <div class="nv-subpanel flex flex-wrap items-center justify-between gap-2.5 px-3.5 py-2.5">
          <div class="min-w-0 space-y-0.5 text-xs">
            <span class="block font-bold uppercase tracking-wider text-nv-ash">Taktik &amp; Startelf</span>
            <div class="flex flex-wrap items-center gap-x-2 gap-y-1 text-nv-on-dark">
              {#if selected.home_lineup}
                <span class="nv-badge border border-nv-primary/60 bg-nv-primary/15 text-nv-primary">
                  Heim: {selected.home_lineup.formation} · Eigene Aufstellung
                </span>
              {/if}
              {#if selected.away_lineup}
                <span class="nv-badge border border-nv-primary/60 bg-nv-primary/15 text-nv-primary">
                  Gast: {selected.away_lineup.formation} · Eigene Aufstellung
                </span>
              {/if}
              {#if !selected.home_lineup && !selected.away_lineup}
                <span class="text-nv-ash">Automatik (optional vor Anpfiff anpassbar)</span>
              {/if}
            </div>
          </div>
          <button
            type="button"
            class="nv-btn-outline shrink-0 text-sm"
            onclick={() => (lineupOpen = true)}>
            {#if hasCustomLineup}
              <span class="inline-block size-2 bg-nv-primary" aria-hidden="true"></span>
            {/if}
            Aufstellung
          </button>
        </div>

        <div class="nv-subpanel space-y-2 p-3 text-xs">
          <div class="flex items-center justify-between gap-2">
            <span class="font-bold uppercase tracking-wider text-nv-ash">Ausfälle</span>
            <span class="nv-num text-nv-ash">
              {homeAbsences.length + awayAbsences.length === 0
                ? "Beide Teams komplett"
                : `${homeAbsences.length + awayAbsences.length} gesamt`}
            </span>
          </div>
          {#if homeAbsences.length > 0 || awayAbsences.length > 0}
            <div class="grid gap-2.5 sm:grid-cols-2">
              <div class="min-w-0 space-y-1">
                <span class="block truncate font-bold text-nv-on-dark">{selected.home_name}</span>
                {#if homeAbsences.length > 0}
                  <div class="flex flex-wrap gap-1">
                    {#each homeAbsences as p (p.id)}
                      {@const susp = suspensionBadgeText(p)}
                      {@const inj = injuryBadgeText(p)}
                      {#if susp}
                        <span class="nv-badge max-w-full whitespace-normal border border-nv-error bg-nv-error/20 text-left text-[11px] text-nv-on-dark">
                          {p.name} · {susp}
                        </span>
                      {/if}
                      {#if inj}
                        <span class="nv-badge max-w-full whitespace-normal border border-nv-warning-bright bg-nv-warning-bright/15 text-left text-[11px] text-nv-warning-bright">
                          {p.name} · {inj}
                        </span>
                      {/if}
                    {/each}
                  </div>
                {:else}
                  <span class="text-nv-ash">Keine Ausfälle</span>
                {/if}
              </div>
              <div class="min-w-0 space-y-1">
                <span class="block truncate font-bold text-nv-on-dark">{selected.away_name}</span>
                {#if awayAbsences.length > 0}
                  <div class="flex flex-wrap gap-1">
                    {#each awayAbsences as p (p.id)}
                      {@const susp = suspensionBadgeText(p)}
                      {@const inj = injuryBadgeText(p)}
                      {#if susp}
                        <span class="nv-badge max-w-full whitespace-normal border border-nv-error bg-nv-error/20 text-left text-[11px] text-nv-on-dark">
                          {p.name} · {susp}
                        </span>
                      {/if}
                      {#if inj}
                        <span class="nv-badge max-w-full whitespace-normal border border-nv-warning-bright bg-nv-warning-bright/15 text-left text-[11px] text-nv-warning-bright">
                          {p.name} · {inj}
                        </span>
                      {/if}
                    {/each}
                  </div>
                {:else}
                  <span class="text-nv-ash">Keine Ausfälle</span>
                {/if}
              </div>
            </div>
          {/if}
        </div>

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
            class="touch flex items-center justify-center gap-2 rounded-[2px] border px-3 py-2 text-sm font-bold transition-colors {side === 'home'
              ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
              : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
            onclick={() => {
              side = "home";
              p1 = p2 = null;
            }}>
            <Logo name={selected.home_name} size={18} />
            <span class="truncate">{selected.home_name}</span>
          </button>
          <button
            type="button"
            class="touch flex items-center justify-center gap-2 rounded-[2px] border px-3 py-2 text-sm font-bold transition-colors {side === 'away'
              ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
              : 'border-white/15 bg-[#111111] text-nv-on-dark hover:border-nv-hairline-strong'}"
            onclick={() => {
              side = "away";
              p1 = p2 = null;
            }}>
            <Logo name={selected.away_name} size={18} />
            <span class="truncate">{selected.away_name}</span>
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

        <button type="button" class="nv-btn-outline w-full" onclick={addEvent}>Ereignis hinzufügen</button>

        {#if selected.knockout && score[0] + (selected.prior_home_goals ?? 0) === score[1] + (selected.prior_away_goals ?? 0)}
          <div class="nv-subpanel space-y-2 p-3">
            <span class="block text-xs font-bold uppercase tracking-wider text-nv-warning-bright">
              {selected.prior_home_goals != null
                ? "Relegation, Gesamt-Remis: Wer gewinnt das Elfmeterschießen?"
                : "K.o.-Spiel, Remis: Wer kommt weiter?"}
            </span>
            <select class="nv-field w-full" bind:value={winnerId}>
              <option value={null}>automatisch (Elfmeterschießen)</option>
              <option value={selected.home_id}>{selected.home_name}</option>
              <option value={selected.away_id}>{selected.away_name}</option>
            </select>
          </div>
        {/if}

        <ul class="divide-y divide-white/10">
          {#each events as e, i}
            <li class="flex items-center gap-2.5 py-2">
              <span class="nv-badge border border-white/20 bg-[#111111] text-nv-primary">{e.minute}'</span>
              <span class="flex-1 text-sm text-nv-on-dark">
                <strong>{e.club_id === selected.home_id ? selected.home_name : selected.away_name}</strong> – {describe(e)}
              </span>
              <button
                type="button"
                class="nv-btn-danger text-xs"
                aria-label="Ereignis entfernen"
                onclick={() => (events = events.filter((_, j) => j !== i))}>
                Entfernen
              </button>
            </li>
          {/each}
        </ul>

        <button type="button" class="nv-btn-primary w-full" onclick={save}>Ergebnis speichern</button>
      </section>
    {:else}
      <section class="nv-panel flex min-h-64 flex-col items-center justify-center p-8 text-center">
        <span class="mb-3 inline-block size-3 bg-nv-primary" aria-hidden="true"></span>
        <h3 class="text-lg font-bold text-nv-on-dark">Live-Ticker bereit</h3>
        <p class="mt-1.5 max-w-sm text-sm text-nv-on-dark-mute">
          Wähle links ein offenes Spiel aus, um Tore, Karten, Wechsel und Verletzungen minutengenau zu erfassen. Alle übrigen Spiele werden beim Abschließen automatisch simuliert.
        </p>
      </section>
    {/if}
  </div>
{/if}

{#if lineupOpen && selected}
  <LineupModal
    matchId={selected.id}
    initialSide={side}
    onclose={() => (lineupOpen = false)}
    onsaved={handleLineupSaved} />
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
    oncomplete={handleLiveComplete} />
{/if}
