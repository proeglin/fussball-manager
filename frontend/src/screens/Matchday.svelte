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

  // "" = alle Wettbewerbe des aktuellen Kalenderschritts
  let leagueId = $state("");
  const compName = (id: string) =>
    overview.leagues.find((l) => l.id === id)?.name ??
    overview.competitions.find((c) => c.id === id)?.name ??
    overview.postseason?.find((p) => p.id === id)?.name ??
    id;
  const isPostseasonMatch = (id: string) =>
    (overview.postseason ?? []).some((p) => p.id === id);

  let matches = $state<MatchView[]>([]);
  let selected = $state<MatchView | null>(null);
  let lastFinished = $state<MatchView | null>(null);
  let loadingSquads = $state(false);
  let lineupOpen = $state(false);
  let manualLiveOpen = $state(false);
  let reportMatchId = $state<number | null>(null);
  let finishing = $state(false);
  let liveModalData = $state<{
    stepResults: StepResultsView;
    simulatedMatchIds: Set<number>;
    initialLeagueId: string;
    seasonOver: boolean;
  } | null>(null);
  let squads = $state<Record<number, Squad>>({});
  let message = $state("");
  let error = $state("");

  const hasCustomLineup = $derived(Boolean(selected?.home_lineup || selected?.away_lineup));
  const homeAbsences = $derived<Player[]>(
    selected ? (squads[selected.home_id]?.players ?? []).filter(isUnavailable) : [],
  );
  const awayAbsences = $derived<Player[]>(
    selected ? (squads[selected.away_id]?.players ?? []).filter(isUnavailable) : [],
  );
  const canPlayHomeAnthem = $derived(
    Boolean(selected && $clubAnthemsInstalled && hasClubAnthem(selected.home_name)),
  );

  onDestroy(() => {
    stopPreMatchAnthem(0.3);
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
    stopPreMatchAnthem(0.4);
    selected = null;
    lastFinished = null;
    manualLiveOpen = false;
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
    onachievements?.();
  }

  async function select(m: MatchView) {
    stopPreMatchAnthem(0.4);
    if (m.status === "played") {
      reportMatchId = m.id;
      return;
    }
    selected = m;
    lastFinished = null;
    lineupOpen = false;
    manualLiveOpen = false;
    message = error = "";
    loadingSquads = true;
    try {
      for (const id of [m.home_id, m.away_id]) {
        squads[id] = await api.squad(id);
      }
    } catch (e) {
      error = String(e);
    } finally {
      loadingSquads = false;
    }
  }

  async function startKickoff() {
    if (!selected || loadingSquads) return;
    // Synchron im Click-Handler entsperren (iPadOS Safari) & Pre-Match-Hymne sanft ausblenden
    unlockAudio();
    stopPreMatchAnthem(0.8);
    error = "";
    if (!squads[selected.home_id] || !squads[selected.away_id]) {
      loadingSquads = true;
      try {
        for (const id of [selected.home_id, selected.away_id]) {
          squads[id] = await api.squad(id);
        }
      } catch (e) {
        error = String(e);
        loadingSquads = false;
        return;
      }
      loadingSquads = false;
    }
    lineupOpen = false;
    manualLiveOpen = true;
  }

  async function handleManualFinished(r: { home_goals: number; away_goals: number; eventsCount: number }) {
    const finished = selected;
    manualLiveOpen = false;
    selected = null;
    if (finished) {
      message = `${finished.home_name} ${r.home_goals}:${r.away_goals} ${finished.away_name} gespeichert`;
    }
    await load();
    if (finished) {
      lastFinished =
        matches.find((m) => m.id === finished.id) ?? {
          ...finished,
          status: "played",
          manual: true,
          home_goals: r.home_goals,
          away_goals: r.away_goals,
        };
    }
    onautosave?.();
    onachievements?.();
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
      lastFinished = null;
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
</script>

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
              data-testid={isOpen ? "match-row-open" : "match-row-played"}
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
                    <span
                      class="inline-flex size-9 items-center justify-center rounded-[2px] border transition-colors {isSelected
                        ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                        : 'border-nv-primary/60 bg-nv-primary/15 text-nv-primary'}"
                      role="img"
                      title="Spiel selbst simulieren"
                      aria-label="Spiel selbst simulieren"
                      data-testid="match-user-sim-icon">
                      <svg
                        viewBox="0 0 24 24"
                        class="size-4.5"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="2"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        aria-hidden="true">
                        <circle cx="12" cy="8" r="4" />
                        <path d="M5 20a7 7 0 0 1 14 0" />
                      </svg>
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
      <section class="nv-panel relative space-y-4 p-4 md:p-5" data-testid="pre-match-panel">
        <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
        <div class="nv-subpanel flex flex-wrap items-center justify-center gap-3 p-4 text-center">
          <div class="flex items-center gap-2 text-base font-bold text-nv-on-dark md:text-lg">
            <Logo name={selected.home_name} size={32} />
            <span>{selected.home_name}</span>
          </div>
          <span class="nv-badge nv-num bg-nv-primary px-4 py-1.5 text-2xl font-bold text-nv-on-primary">
            0:0
          </span>
          <div class="flex items-center gap-2 text-base font-bold text-nv-on-dark md:text-lg">
            <span>{selected.away_name}</span>
            <Logo name={selected.away_name} size={32} />
          </div>
          {#if selected.prior_home_goals != null && selected.prior_away_goals != null}
            <div class="w-full border-t border-white/10 pt-2 text-xs text-nv-ash">
              Hinspiel: {selected.away_name} {selected.prior_away_goals}:{selected.prior_home_goals} {selected.home_name}
              · <strong class="nv-num text-nv-warning-bright">
                Gesamt: {selected.prior_home_goals}:{selected.prior_away_goals}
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

        {#if canPlayHomeAnthem}
          <div class="nv-subpanel flex flex-wrap items-center justify-between gap-2.5 px-3.5 py-2.5">
            <div class="min-w-0 space-y-0.5 text-xs">
              <span class="block font-bold uppercase tracking-wider text-nv-ash">Stadion-Atmosphäre</span>
              <span class="block truncate text-nv-on-dark">
                Vereinshymne · {selected.home_name}
              </span>
            </div>
            <button
              type="button"
              class="{$preMatchAnthemPlaying ? 'nv-btn-primary' : 'nv-btn-outline'} shrink-0 gap-2 text-sm"
              data-testid="pre-match-anthem-btn"
              aria-pressed={$preMatchAnthemPlaying}
              onclick={() => selected && void togglePreMatchAnthem(selected.home_name)}>
              {#if $preMatchAnthemPlaying}
                <svg viewBox="0 0 16 16" class="size-3.5" fill="currentColor" aria-hidden="true">
                  <rect x="3" y="3" width="10" height="10" />
                </svg>
                Hymne stoppen
              {:else}
                <svg viewBox="0 0 16 16" class="size-3.5" fill="currentColor" aria-hidden="true">
                  <polygon points="4,2 14,8 4,14" />
                </svg>
                Vereinshymne
              {/if}
            </button>
          </div>
        {/if}

        <button
          type="button"
          class="nv-btn-primary w-full text-base"
          disabled={loadingSquads}
          data-testid="kickoff-btn"
          onclick={startKickoff}>
          {loadingSquads ? "Kader wird geladen …" : "Anpfiff"}
        </button>
      </section>
    {:else if lastFinished}
      <section class="nv-panel relative space-y-4 p-4 md:p-5" data-testid="post-match-panel">
        <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
        <div class="flex items-center justify-between gap-2">
          <span class="nv-badge border border-nv-primary/60 bg-nv-primary/15 text-nv-primary">
            Abgepfiffen · Gespeichert
          </span>
          <span class="truncate text-xs text-nv-ash">
            {compName(lastFinished.league_id)}{lastFinished.round_name ? ` · ${lastFinished.round_name}` : ""}
          </span>
        </div>

        <div class="nv-subpanel flex flex-wrap items-center justify-center gap-3 p-4 text-center">
          <div class="flex items-center gap-2 text-base font-bold text-nv-on-dark md:text-lg">
            <Logo name={lastFinished.home_name} size={32} />
            <span>{lastFinished.home_name}</span>
          </div>
          <span
            class="nv-badge nv-num bg-nv-primary px-4 py-1.5 text-2xl font-bold text-nv-on-primary"
            data-testid="post-match-score">
            {lastFinished.home_goals}:{lastFinished.away_goals}
          </span>
          <div class="flex items-center gap-2 text-base font-bold text-nv-on-dark md:text-lg">
            <span>{lastFinished.away_name}</span>
            <Logo name={lastFinished.away_name} size={32} />
          </div>
        </div>

        <div class="flex flex-wrap items-center justify-between gap-3">
          <p class="text-xs text-nv-ash">
            Wähle links ein weiteres Spiel aus oder schließe den Spieltag oben ab.
          </p>
          <button
            type="button"
            class="nv-btn-outline w-full sm:w-auto"
            onclick={() => {
              if (lastFinished) reportMatchId = lastFinished.id;
            }}>
            Spielbericht öffnen
          </button>
        </div>
      </section>
    {:else}
      <section class="nv-panel flex min-h-64 flex-col items-center justify-center p-8 text-center">
        <span class="mb-3 inline-block size-3 bg-nv-primary" aria-hidden="true"></span>
        <h3 class="text-lg font-bold text-nv-on-dark">Spiel selbst simulieren</h3>
        <p class="mt-1.5 max-w-sm text-sm text-nv-on-dark-mute">
          Wähle links ein anstehendes Spiel aus, passe bei Bedarf die Aufstellung an und starte die Live-Simulation per Anpfiff. Alle übrigen Spiele werden beim Abschließen automatisch simuliert.
        </p>
      </section>
    {/if}
  </div>
{/if}

{#if lineupOpen && selected}
  <LineupModal
    matchId={selected.id}
    initialSide="home"
    onclose={() => (lineupOpen = false)}
    onsaved={handleLineupSaved} />
{/if}

{#if manualLiveOpen && selected}
  <ManualMatchModal
    match={selected}
    {squads}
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
