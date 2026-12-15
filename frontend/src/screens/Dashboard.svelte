<script lang="ts">
  import SquadModal from "../lib/SquadModal.svelte";
  import Logo from "../lib/Logo.svelte";
  import CompLogo from "../lib/CompLogo.svelte";
  import { api, type CompetitionView, type MatchView, type Overview, type ScorerRow, type TableRow } from "../lib/api";

  let { overview }: { overview: Overview } = $props();

  const options = $derived([
    ...overview.leagues.map((l) => ({ id: l.id, name: `${l.name} (${l.country})`, cup: false })),
    ...overview.competitions.map((c) => ({ id: c.id, name: `${c.name} (Pokal)`, cup: true })),
  ]);
  let leagueId = $state(overview.leagues[0]?.id ?? overview.competitions[0]?.id ?? "");
  const isCup = $derived(overview.competitions.some((c) => c.id === leagueId));
  let comp = $state<CompetitionView | null>(null);
  let table = $state<TableRow[]>([]);
  let scorers = $state<ScorerRow[]>([]);
  let results = $state<MatchView[]>([]);
  let error = $state("");
  let squadClub = $state<number | null>(null);

  $effect(() => {
    const id = leagueId;
    overview.current_matchday;
    if (!id) return;
    if (isCup) {
      api
        .competition(id)
        .then((c) => (comp = c))
        .catch((e) => (error = String(e)));
    } else {
      Promise.all([api.table(id), api.scorers(id, 10), api.lastResults(id)])
        .then(([t, s, r]) => {
          table = t;
          scorers = s;
          results = r;
        })
        .catch((e) => (error = String(e)));
    }
  });
</script>

{#snippet club(id: number, name: string)}
  <button class="anchor touch inline-flex items-center gap-1.5 text-left" onclick={() => (squadClub = id)}>
    <Logo {name} size={20} />{name}
  </button>
{/snippet}

<div class="scroll-x -mx-4 mb-4 px-4" role="tablist" aria-label="Wettbewerbe">
  <div class="flex w-max gap-2 pb-1">
    {#each options as o}
      <button
        role="tab"
        aria-selected={leagueId === o.id}
        class="btn touch {leagueId === o.id ? 'preset-filled-primary-500' : 'preset-tonal'}"
        onclick={() => (leagueId = o.id)}>
        <CompLogo id={o.id} size={20} />
        {o.name}
        {#if o.cup}<span class="badge preset-filled-warning-500">Pokal</span>{/if}
      </button>
    {/each}
  </div>
</div>
{#if error}<p class="card preset-filled-error-500 mb-4 p-4">{error}</p>{/if}

{#if isCup && comp}
  <h2 class="h3 mb-4 font-bold">
    {comp.name}
    {#if comp.champion_name}<span class="badge preset-filled-success-500 ml-2">🏆 {comp.champion_name}</span>{/if}
  </h2>
  <div class="grid gap-4 xl:grid-cols-2">
    {#if comp.league_phase_table}
      <section class="card preset-filled-surface-100-900 p-4">
        <h3 class="h5 mb-3 font-bold">Ligaphase <span class="badge preset-tonal">Top {comp.qualify} weiter</span></h3>
        <div class="table-wrap scroll-x">
          <table class="table data-table">
            <thead><tr><th class="num">#</th><th>Verein</th><th class="num">Sp</th><th class="num">Tore</th><th class="num">Diff</th><th class="num">Pkt</th></tr></thead>
            <tbody>
              {#each comp.league_phase_table as r}
                <tr class={r.rank <= comp.qualify ? "!bg-primary-500/15" : ""}>
                  <td class="num">{r.rank}</td><td>{@render club(r.club_id, r.club_name)}</td>
                  <td class="num">{r.played}</td><td class="num">{r.goals_for}:{r.goals_against}</td><td class="num">{r.goal_diff}</td><td class="num font-bold">{r.points}</td>
                </tr>
              {/each}
            </tbody>
          </table>
        </div>
      </section>
    {/if}
    <div class="space-y-4">
      {#each comp.rounds.filter((r) => r.phase === "knockout" || !comp?.league_phase_table) as r}
        <section class="card preset-filled-surface-100-900 p-4">
          <h3 class="h5 mb-2 font-bold">{r.name} <span class="text-surface-700-300 text-sm font-normal">{r.date ?? ""}</span></h3>
          <ul class="divide-surface-300-700 divide-y">
            {#each r.matches as m}
              <li class="flex flex-wrap items-center gap-x-2 py-1">
                {@render club(m.home_id, m.home_name)}
                <span class="badge preset-tonal font-bold">{m.status === "played" ? `${m.home_goals}:${m.away_goals}` : "–:–"}</span>
                {@render club(m.away_id, m.away_name)}
                {#if m.winner_id && m.home_goals === m.away_goals}<span class="text-surface-700-300 text-sm">(weiter: {m.winner_id === m.home_id ? m.home_name : m.away_name})</span>{/if}
                {#if m.manual}<span class="badge preset-filled-success-500 ml-auto">Ticker</span>{/if}
              </li>
            {:else}
              <li class="text-surface-700-300 py-2">Paarungen werden nach der Vorrunde ausgelost.</li>
            {/each}
          </ul>
          {#if r.byes.length}<p class="text-surface-700-300 mt-2 text-sm">Freilos: {r.byes.map((b) => b.name).join(", ")}</p>{/if}
        </section>
      {/each}
    </div>
  </div>
{:else if !isCup}
  <div class="grid gap-4 xl:grid-cols-2">
    <section class="card preset-filled-surface-100-900 p-4">
      <h3 class="h5 mb-3 font-bold">Tabelle</h3>
      <div class="table-wrap scroll-x">
        <table class="table data-table">
          <thead><tr><th class="num">#</th><th>Verein</th><th class="num">Sp</th><th class="num">S</th><th class="num">U</th><th class="num">N</th><th class="num">Tore</th><th class="num">Diff</th><th class="num">Pkt</th></tr></thead>
          <tbody>
            {#each table as r}
              <tr>
                <td class="num">{r.rank}</td><td>{@render club(r.club_id, r.club_name)}</td><td class="num">{r.played}</td><td class="num">{r.won}</td><td class="num">{r.drawn}</td><td class="num">{r.lost}</td>
                <td class="num">{r.goals_for}:{r.goals_against}</td><td class="num">{r.goal_diff}</td><td class="num font-bold">{r.points}</td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>

    <div class="space-y-4">
      <section class="card preset-filled-surface-100-900 p-4">
        <h3 class="h5 mb-2 font-bold">Letzte Ergebnisse {results[0] ? `(${results[0].matchday}. Spieltag)` : ""}</h3>
        <ul class="divide-surface-300-700 divide-y">
          {#each results as m}
            <li class="flex flex-wrap items-center gap-x-2 py-1">
              {@render club(m.home_id, m.home_name)}
              <span class="badge preset-tonal font-bold">{m.home_goals}:{m.away_goals}</span>
              {@render club(m.away_id, m.away_name)}
              {#if m.manual}<span class="badge preset-filled-success-500 ml-auto">Ticker</span>{/if}
            </li>
          {:else}
            <li class="text-surface-700-300 py-2">Noch keine Spiele gespielt.</li>
          {/each}
        </ul>
      </section>
      <section class="card preset-filled-surface-100-900 p-4">
        <h3 class="h5 mb-3 font-bold">Torschützen</h3>
        <div class="table-wrap scroll-x">
          <table class="table data-table">
            <tbody>
              {#each scorers as s, i}
                <tr>
                  <td class="num">{i + 1}</td>
                  <td>{s.name} {@render club(s.club_id, `(${s.club_name})`)}</td>
                  <td class="num">{s.goals} Tore</td><td class="num">{s.assists} Vorl.</td>
                </tr>
              {:else}
                <tr><td class="text-surface-700-300">Noch keine Tore.</td></tr>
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

