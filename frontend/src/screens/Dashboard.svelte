<script lang="ts">
  import SquadModal from "../lib/SquadModal.svelte";
  import MatchReportModal from "../lib/MatchReportModal.svelte";
  import Logo from "../lib/Logo.svelte";
  import CompLogo from "../lib/CompLogo.svelte";
  import TrophyLogo from "../lib/TrophyLogo.svelte";
  import {
    api,
    type CompetitionView,
    type Overview,
    type PlayedRoundView,
    type ScorerRow,
    type TableRow,
  } from "../lib/api";

  let {
    overview,
    onopenseasonend,
  }: {
    overview: Overview;
    onopenseasonend?: () => void;
  } = $props();

  const options = $derived([
    ...overview.leagues.map((l) => ({ id: l.id, name: l.name, sub: l.country, cup: false })),
    ...overview.competitions.map((c) => ({ id: c.id, name: c.name, sub: "Pokal", cup: true })),
  ]);
  let leagueId = $state(overview.leagues[0]?.id ?? overview.competitions[0]?.id ?? "");
  const isCup = $derived(overview.competitions.some((c) => c.id === leagueId));
  const currentLeague = $derived(overview.leagues.find((l) => l.id === leagueId) ?? null);
  let comp = $state<CompetitionView | null>(null);
  let table = $state<TableRow[]>([]);
  let scorers = $state<ScorerRow[]>([]);
  let playedRounds = $state<PlayedRoundView[]>([]);
  let selectedRoundIdx = $state(0);
  let error = $state("");
  let squadClub = $state<number | null>(null);
  let reportMatchId = $state<number | null>(null);

  const activeRound = $derived(playedRounds[selectedRoundIdx] ?? null);
  const results = $derived(activeRound?.matches ?? []);

  $effect(() => {
    const id = leagueId;
    overview.current_matchday;
    overview.season_year;
    if (!id) return;
    error = "";
    if (isCup) {
      api
        .competition(id)
        .then((c) => {
          if (leagueId === id) comp = c;
        })
        .catch((e) => {
          if (leagueId === id) error = String(e);
        });
    } else {
      Promise.allSettled([api.table(id), api.scorers(id, 10), api.playedRounds(id)]).then(
        ([tableRes, scorersRes, roundsRes]) => {
          if (leagueId !== id) return;
          const errors: string[] = [];

          if (tableRes.status === "fulfilled") {
            table = tableRes.value;
          } else {
            errors.push(String(tableRes.reason));
          }

          if (scorersRes.status === "fulfilled") {
            scorers = scorersRes.value;
          } else {
            errors.push(String(scorersRes.reason));
          }

          if (roundsRes.status === "fulfilled") {
            playedRounds = roundsRes.value;
            selectedRoundIdx = Math.max(0, roundsRes.value.length - 1);
          } else {
            playedRounds = [];
            selectedRoundIdx = 0;
            errors.push(String(roundsRes.reason));
          }

          error = errors.join(" · ");
        },
      );
    }
  });

  type Zone = "promo" | "playoff" | "relegation" | null;
  const PLAYOFF_SECOND_TIERS = new Set(["championship", "laliga2", "serie-b"]);

  function clSpotCount(id: string): number {
    if (id === "bundesliga" || id === "premier-league" || id === "laliga" || id === "serie-a") return 4;
    if (id === "ligue-1") return 3;
    if (id === "eredivisie" || id === "primeira-liga" || id === "super-lig" || id === "pro-league") return 2;
    return 1;
  }

  function leagueZone(rank: number, total: number): Zone {
    if (!currentLeague || total < 6) return null;
    if (currentLeague.tier === 1) {
      if (rank <= clSpotCount(currentLeague.id)) return "promo";
      if (currentLeague.id === "bundesliga") {
        if (rank === total - 2) return "playoff";
        if (rank >= total - 1) return "relegation";
      } else if (rank >= total - 2) {
        return "relegation";
      }
      return null;
    }
    if (rank <= 2) return "promo";
    if (currentLeague.id === "bundesliga2") {
      if (rank === 3) return "playoff";
      if (rank >= total - 1) return "relegation";
      return null;
    }
    if (PLAYOFF_SECOND_TIERS.has(currentLeague.id)) {
      if (rank >= 3 && rank <= 6) return "playoff";
      if (rank >= total - 2) return "relegation";
      return null;
    }
    if (rank === 3) return "playoff";
    if (rank >= total - 2) return "relegation";
    return null;
  }

  function playoffLegendLabel(id: string): string | null {
    if (id === "bundesliga") return "Relegation (Platz 16)";
    if (id === "bundesliga2") return "Relegation (Platz 3)";
    if (PLAYOFF_SECOND_TIERS.has(id)) return "Aufstiegs-Playoffs (3–6)";
    return null;
  }

  function relegationLegendLabel(id: string, tier: number): string {
    if (id === "bundesliga") return "Direkter Abstieg (17–18)";
    if (id === "premier-league" || id === "laliga" || id === "serie-a") return "Direkter Abstieg (18–20)";
    return tier === 1 ? "Abstieg" : "Abstiegszone";
  }

  function zoneBarClass(z: Zone): string {
    if (z === "promo") return "bg-nv-primary";
    if (z === "playoff") return "bg-nv-warning-bright";
    if (z === "relegation") return "bg-nv-error";
    return "bg-transparent";
  }

  function formatDiff(d: number): string {
    return d > 0 ? `+${d}` : String(d);
  }
</script>

{#snippet club(id: number, name: string)}
  <button
    type="button"
    class="touch inline-flex items-center gap-2 text-left font-semibold text-nv-on-dark transition-colors hover:text-nv-primary"
    onclick={() => (squadClub = id)}>
    <Logo {name} size={20} />
    <span>{name}</span>
  </button>
{/snippet}

{#if overview.season_finished || overview.season_over}
  <section
    class="nv-panel relative mb-5 flex flex-wrap items-center justify-between gap-4 border-nv-primary p-4 md:p-5"
    aria-label="Saisonabschluss">
    <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>
    <div class="min-w-0">
      <p class="text-[11px] font-bold uppercase tracking-wider text-nv-primary">Saisonende erreicht</p>
      <h2 class="mt-0.5 text-lg font-bold text-nv-on-dark md:text-xl">
        Saison {overview.season_label} abgeschlossen
      </h2>
      <p class="mt-0.5 text-sm text-nv-on-dark-mute">
        Sieh dir Meister, Pokalsieger sowie Auf- &amp; Abstieg an und starte die Saison {overview.next_season_label}.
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
{/if}

<div class="scroll-x -mx-4 mb-5 px-4 md:-mx-6 md:px-6" role="tablist" aria-label="Wettbewerbe">
  <div class="flex w-max gap-2 pb-1">
    {#each options as o}
      {@const active = leagueId === o.id}
      <button
        type="button"
        role="tab"
        aria-selected={active}
        class="touch inline-flex items-center gap-2 rounded-[2px] border px-3.5 py-2 text-sm font-bold transition-colors {active
          ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
          : 'border-white/15 bg-nv-surface-elevated text-nv-on-dark hover:border-nv-hairline-strong'}"
        onclick={() => (leagueId = o.id)}>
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

{#if isCup && comp}
  <div class="mb-4 flex flex-wrap items-center gap-3">
    <TrophyLogo id={comp.id} size={34} framed title={`${comp.name} Pokal`} />
    <h2 class="text-2xl font-bold tracking-tight text-nv-on-dark">{comp.name}</h2>
    {#if comp.champion_name}
      <span class="nv-badge gap-1.5 bg-nv-primary px-3 py-1 text-sm text-nv-on-primary">
        <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
          <path d="M4 2h8v4a4 4 0 0 1-8 0V2zM4 4H2v1a2 2 0 0 0 2 2M12 4h2v1a2 2 0 0 1-2 2M8 10v3M5 14h6" stroke-linecap="square" />
        </svg>
        {comp.champion_name}
      </span>
    {/if}
  </div>

  <div class="grid gap-5 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
    {#if comp.league_phase_table}
      <section class="nv-panel relative min-w-0 p-4 md:p-5">
        <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
        <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
          <h3 class="text-lg font-bold text-nv-on-dark">Ligaphase</h3>
          <span class="nv-badge border border-nv-primary/40 bg-nv-primary/15 text-nv-primary">
            Top {comp.qualify} weiter
          </span>
        </div>
        <div class="scroll-x rounded-[2px] border border-white/12">
          <table class="data-table">
            <thead>
              <tr>
                <th class="num">#</th>
                <th>Verein</th>
                <th class="num">Sp</th>
                <th class="num">Tore</th>
                <th class="num">Diff</th>
                <th class="num">Pkt</th>
              </tr>
            </thead>
            <tbody>
              {#each comp.league_phase_table as r}
                {@const z = r.rank <= 8 ? "promo" : r.rank <= comp.qualify ? "playoff" : null}
                <tr>
                  <td class="num">
                    <span class="inline-flex items-center justify-end gap-2">
                      <span class="inline-block h-3.5 w-1 rounded-[1px] {zoneBarClass(z)}" aria-hidden="true"></span>
                      <span>{r.rank}</span>
                    </span>
                  </td>
                  <td>{@render club(r.club_id, r.club_name)}</td>
                  <td class="num">{r.played}</td>
                  <td class="num">{r.goals_for}:{r.goals_against}</td>
                  <td class="num">{formatDiff(r.goal_diff)}</td>
                  <td class="num font-bold text-nv-on-dark">{r.points}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
        <div class="mt-3 flex flex-wrap gap-4 text-xs text-nv-ash">
          <span class="inline-flex items-center gap-1.5">
            <span class="inline-block size-2.5 bg-nv-primary"></span> Achtelfinale (1–8)
          </span>
          <span class="inline-flex items-center gap-1.5">
            <span class="inline-block size-2.5 bg-nv-warning-bright"></span> Playoff (9–{comp.qualify})
          </span>
        </div>
      </section>
    {/if}

    <div class="min-w-0 space-y-4">
      {#each comp.rounds.filter((r) => r.phase === "knockout" || !comp?.league_phase_table) as r}
        <section class="nv-panel p-4 md:p-5">
          <div class="mb-2.5 flex flex-wrap items-baseline justify-between gap-2 border-b border-white/12 pb-2">
            <h3 class="text-base font-bold text-nv-on-dark">{r.name}</h3>
            {#if r.date}<span class="nv-num text-xs text-nv-ash">{r.date}</span>{/if}
          </div>
          <ul class="divide-y divide-white/10">
            {#each r.matches as m (m.id)}
              <li class="grid grid-cols-[minmax(0,1fr)_3.75rem_minmax(0,1fr)_4.5rem] items-center gap-x-2 py-1">
                <button
                  type="button"
                  class="touch flex w-full min-w-0 cursor-pointer items-center justify-end gap-1.5 text-right font-semibold text-nv-on-dark transition-colors hover:text-nv-primary"
                  title={m.home_name}
                  onclick={() => (squadClub = m.home_id)}>
                  <span class="truncate text-sm">{m.home_name}</span>
                  <Logo name={m.home_name} size={20} />
                </button>
                {#if m.status === "played"}
                  <button
                    type="button"
                    class="touch nv-badge nv-num w-full cursor-pointer border bg-[#111111] px-2 py-1 text-sm font-bold text-nv-on-dark transition-colors hover:border-nv-primary hover:bg-nv-primary/15 hover:text-nv-primary {m.manual
                      ? 'border-nv-primary/70'
                      : 'border-white/25'}"
                    title={m.winner_id && m.home_goals === m.away_goals
                      ? `Spielbericht öffnen (weiter: ${m.winner_id === m.home_id ? m.home_name : m.away_name})`
                      : "Spielbericht öffnen"}
                    onclick={() => (reportMatchId = m.id)}>
                    {m.home_goals}:{m.away_goals}
                  </button>
                {:else}
                  <span class="nv-badge nv-num w-full border border-white/20 bg-[#111111] px-2 py-1 text-sm font-bold text-nv-on-dark">
                    –:–
                  </span>
                {/if}
                <button
                  type="button"
                  class="touch flex w-full min-w-0 cursor-pointer items-center justify-start gap-1.5 text-left font-semibold text-nv-on-dark transition-colors hover:text-nv-primary"
                  title={m.away_name}
                  onclick={() => (squadClub = m.away_id)}>
                  <Logo name={m.away_name} size={20} />
                  <span class="truncate text-sm">{m.away_name}</span>
                </button>
                {#if m.status === "played"}
                  <button
                    type="button"
                    class="touch inline-flex w-full cursor-pointer items-center justify-center rounded-[2px] border border-white/15 bg-[#111111] px-2 text-xs font-bold text-nv-ash transition-colors hover:border-nv-primary hover:text-nv-primary"
                    onclick={() => (reportMatchId = m.id)}>
                    Bericht
                  </button>
                {:else}
                  <span aria-hidden="true"></span>
                {/if}
              </li>
            {:else}
              <li class="py-2 text-sm text-nv-ash">Paarungen werden nach der Vorrunde ausgelost.</li>
            {/each}
          </ul>
          {#if r.byes.length}
            <p class="mt-2.5 border-t border-white/10 pt-2 text-xs text-nv-ash">
              Freilos: {r.byes.map((b) => b.name).join(", ")}
            </p>
          {/if}
        </section>
      {/each}
    </div>
  </div>
{:else if !isCup}
  <div class="grid gap-5 xl:grid-cols-[minmax(0,1.22fr)_minmax(0,1fr)]">
    <section class="nv-panel relative min-w-0 p-4 md:p-5">
      <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
      <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
        <div class="flex min-w-0 items-center gap-2.5">
          {#if currentLeague}
            <TrophyLogo id={currentLeague.id} size={28} title={`${currentLeague.name} Trophäe`} />
          {/if}
          <h2 class="truncate text-lg font-bold text-nv-on-dark">
            {currentLeague?.name ?? "Tabelle"}
          </h2>
        </div>
        {#if currentLeague}
          <span class="nv-num text-xs font-bold uppercase tracking-wider text-nv-ash">
            Saison {currentLeague.season}
          </span>
        {/if}
      </div>

      <div class="scroll-x rounded-[2px] border border-white/12">
        <table class="data-table dashboard-table">
          <thead>
            <tr>
              <th class="num">#</th>
              <th>Verein</th>
              <th class="num">Sp</th>
              <th class="num">S</th>
              <th class="num">U</th>
              <th class="num">N</th>
              <th class="num">Tore</th>
              <th class="num">Diff</th>
              <th class="num">Pkt</th>
            </tr>
          </thead>
          <tbody>
            {#each table as r}
              {@const z = leagueZone(r.rank, table.length)}
              <tr>
                <td class="num">
                  <span class="inline-flex items-center justify-end gap-2">
                    <span class="inline-block h-3.5 w-1 rounded-[1px] {zoneBarClass(z)}" aria-hidden="true"></span>
                    <span class="text-nv-on-dark-mute">{r.rank}</span>
                  </span>
                </td>
                <td>{@render club(r.club_id, r.club_name)}</td>
                <td class="num">{r.played}</td>
                <td class="num">{r.won}</td>
                <td class="num">{r.drawn}</td>
                <td class="num">{r.lost}</td>
                <td class="num">{r.goals_for}:{r.goals_against}</td>
                <td class="num {r.goal_diff > 0 ? 'text-nv-primary' : r.goal_diff < 0 ? 'text-nv-ash' : ''}">
                  {formatDiff(r.goal_diff)}
                </td>
                <td class="num font-bold text-nv-on-dark">{r.points}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>

      {#if currentLeague}
        {@const poLabel = playoffLegendLabel(currentLeague.id)}
        <div class="mt-3 flex flex-wrap gap-4 text-xs text-nv-ash">
          <span class="inline-flex items-center gap-1.5">
            <span class="inline-block size-2.5 bg-nv-primary"></span>
            {currentLeague.tier === 1 ? "Champions League" : "Direkter Aufstieg (1–2)"}
          </span>
          {#if poLabel}
            <span class="inline-flex items-center gap-1.5">
              <span class="inline-block size-2.5 bg-nv-warning-bright"></span>
              {poLabel}
            </span>
          {/if}
          <span class="inline-flex items-center gap-1.5">
            <span class="inline-block size-2.5 bg-nv-error"></span>
            {relegationLegendLabel(currentLeague.id, currentLeague.tier)}
          </span>
        </div>
      {/if}
    </section>

    <div class="min-w-0 space-y-5">
      <section class="nv-panel min-w-0 p-4 md:p-5">
        <div class="mb-3 flex flex-wrap items-center justify-between gap-2 border-b border-white/12 pb-2.5">
          <h3 class="text-lg font-bold text-nv-on-dark">Ergebnisse</h3>
          {#if activeRound}
            <div class="inline-flex items-center gap-1.5" role="group" aria-label="Spieltag wechseln">
              <button
                type="button"
                class="touch inline-flex size-11 cursor-pointer items-center justify-center rounded-[2px] border border-white/20 bg-[#111111] text-nv-on-dark transition-colors hover:border-nv-primary hover:text-nv-primary disabled:cursor-not-allowed disabled:opacity-35"
                aria-label="Vorheriger Spieltag"
                title="Vorheriger Spieltag"
                disabled={selectedRoundIdx <= 0}
                onclick={() => (selectedRoundIdx = Math.max(0, selectedRoundIdx - 1))}>
                <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                  <path d="M10 3L5 8l5 5" stroke-linecap="square" />
                </svg>
              </button>
              <span
                class="nv-num inline-flex min-h-11 min-w-[6.75rem] items-center justify-center rounded-[2px] border border-white/15 bg-[#111111] px-3 text-xs font-bold text-nv-on-dark"
                data-round-label>
                {activeRound.round_label}
              </span>
              <button
                type="button"
                class="touch inline-flex size-11 cursor-pointer items-center justify-center rounded-[2px] border border-white/20 bg-[#111111] text-nv-on-dark transition-colors hover:border-nv-primary hover:text-nv-primary disabled:cursor-not-allowed disabled:opacity-35"
                aria-label="Nächster Spieltag"
                title="Nächster Spieltag"
                disabled={selectedRoundIdx >= playedRounds.length - 1}
                onclick={() => (selectedRoundIdx = Math.min(playedRounds.length - 1, selectedRoundIdx + 1))}>
                <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                  <path d="M6 3l5 5-5 5" stroke-linecap="square" />
                </svg>
              </button>
            </div>
          {/if}
        </div>
        <ul class="divide-y divide-white/10">
          {#each results as m (m.id)}
            <li class="grid grid-cols-[minmax(0,1fr)_3.25rem_minmax(0,1fr)_4.25rem] items-center gap-x-2 py-1">
              <button
                type="button"
                class="touch flex w-full min-w-0 cursor-pointer items-center justify-end gap-1.5 text-right font-semibold text-nv-on-dark transition-colors hover:text-nv-primary"
                title={m.home_name}
                onclick={() => (squadClub = m.home_id)}>
                <span class="truncate text-sm">{m.home_name}</span>
                <Logo name={m.home_name} size={20} />
              </button>
              <button
                type="button"
                class="touch nv-badge nv-num w-full cursor-pointer border bg-[#111111] px-2 py-1 text-sm font-bold text-nv-on-dark transition-colors hover:border-nv-primary hover:bg-nv-primary/15 hover:text-nv-primary {m.manual
                  ? 'border-nv-primary/70'
                  : 'border-white/25'}"
                title={m.manual ? "Spielbericht öffnen (Live-Ticker)" : "Spielbericht öffnen"}
                onclick={() => (reportMatchId = m.id)}>
                {m.home_goals}:{m.away_goals}
              </button>
              <button
                type="button"
                class="touch flex w-full min-w-0 cursor-pointer items-center justify-start gap-1.5 text-left font-semibold text-nv-on-dark transition-colors hover:text-nv-primary"
                title={m.away_name}
                onclick={() => (squadClub = m.away_id)}>
                <Logo name={m.away_name} size={20} />
                <span class="truncate text-sm">{m.away_name}</span>
              </button>
              <button
                type="button"
                class="touch inline-flex w-full cursor-pointer items-center justify-center rounded-[2px] border border-white/15 bg-[#111111] px-2 text-xs font-bold text-nv-ash transition-colors hover:border-nv-primary hover:text-nv-primary"
                onclick={() => (reportMatchId = m.id)}>
                Bericht
              </button>
            </li>
          {:else}
            <li class="py-3 text-sm text-nv-ash">Noch keine Spiele gespielt.</li>
          {/each}
        </ul>
      </section>

      <section class="nv-panel p-4 md:p-5">
        <h3 class="mb-3 text-lg font-bold text-nv-on-dark">Torschützen</h3>
        <div class="scroll-x rounded-[2px] border border-white/12">
          <table class="data-table">
            <thead>
              <tr>
                <th class="num">#</th>
                <th>Spieler / Verein</th>
                <th class="num">Tore</th>
                <th class="num">Vorl.</th>
              </tr>
            </thead>
            <tbody>
              {#each scorers as s, i}
                <tr>
                  <td class="num text-nv-ash">{i + 1}</td>
                  <td>
                    <span class="font-bold text-nv-on-dark">{s.name}</span>
                    <span class="ml-1.5 inline-flex">{@render club(s.club_id, s.club_name)}</span>
                  </td>
                  <td class="num font-bold text-nv-primary">{s.goals}</td>
                  <td class="num text-nv-on-dark-mute">{s.assists}</td>
                </tr>
              {:else}
                <tr><td colspan="4" class="py-3 text-sm text-nv-ash">Noch keine Tore erzielt.</td></tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    </div>
  </div>
{/if}

{#if squadClub !== null}
  <SquadModal clubId={squadClub} onclose={() => (squadClub = null)} />
{/if}

{#if reportMatchId !== null}
  <MatchReportModal matchId={reportMatchId} onclose={() => (reportMatchId = null)} />
{/if}

<style>
  .dashboard-table :global(th),
  .dashboard-table :global(td) {
    padding-left: 0.5rem;
    padding-right: 0.5rem;
  }
</style>
