<script lang="ts">
  import SquadModal from "../lib/SquadModal.svelte";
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

<div class="row">
  <select bind:value={leagueId}>
    {#each options as o}
      <option value={o.id}>{o.name}</option>
    {/each}
  </select>
</div>
{#if error}<p class="err">{error}</p>{/if}

{#if isCup && comp}
  <h2>{comp.name}{comp.champion_name ? ` – Sieger: ${comp.champion_name}` : ""}</h2>
  <div class="grid">
    {#if comp.league_phase_table}
      <section class="card">
        <h2>Ligaphase (Top {comp.qualify} weiter)</h2>
        <table>
          <thead><tr><th>#</th><th>Verein</th><th>Sp</th><th>Tore</th><th>Diff</th><th>Pkt</th></tr></thead>
          <tbody>
            {#each comp.league_phase_table as r}
              <tr class:sel={r.rank <= comp.qualify}>
                <td>{r.rank}</td><td><button class="link" onclick={() => (squadClub = r.club_id)}>{r.club_name}</button></td>
                <td>{r.played}</td><td>{r.goals_for}:{r.goals_against}</td><td>{r.goal_diff}</td><td><b>{r.points}</b></td>
              </tr>
            {/each}
          </tbody>
        </table>
      </section>
    {/if}
    <div>
      {#each comp.rounds.filter((r) => r.phase === "knockout" || !comp?.league_phase_table) as r}
        <section class="card">
          <h2>{r.name} <span class="muted">{r.date ?? ""}</span></h2>
          {#each r.matches as m}
            <div class="row">
              <span class="l">
                <button class="link" onclick={() => (squadClub = m.home_id)}>{m.home_name}</button>
                <b>{m.status === "played" ? `${m.home_goals}:${m.away_goals}` : "–:–"}</b>
                <button class="link" onclick={() => (squadClub = m.away_id)}>{m.away_name}</button>
                {#if m.winner_id && m.home_goals === m.away_goals}<span class="muted">(weiter: {m.winner_id === m.home_id ? m.home_name : m.away_name})</span>{/if}
              </span>
              {#if m.manual}<span class="ok" title="Per Live-Ticker eingegeben">●</span>{/if}
            </div>
          {:else}
            <p class="muted">Paarungen werden nach der Vorrunde ausgelost.</p>
          {/each}
          {#if r.byes.length}<p class="muted">Freilos: {r.byes.map((b) => b.name).join(", ")}</p>{/if}
        </section>
      {/each}
    </div>
  </div>
{:else if !isCup}
<div class="grid">
  <section class="card">
    <h2>Tabelle</h2>
    <table>
      <thead><tr><th>#</th><th>Verein</th><th>Sp</th><th>S</th><th>U</th><th>N</th><th>Tore</th><th>Diff</th><th>Pkt</th></tr></thead>
      <tbody>
        {#each table as r}
          <tr>
            <td>{r.rank}</td><td><button class="link" onclick={() => (squadClub = r.club_id)}>{r.club_name}</button></td><td>{r.played}</td><td>{r.won}</td><td>{r.drawn}</td><td>{r.lost}</td>
            <td>{r.goals_for}:{r.goals_against}</td><td>{r.goal_diff}</td><td><b>{r.points}</b></td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>

  <div>
    <section class="card">
      <h2>Letzte Ergebnisse {results[0] ? `(${results[0].matchday}. Spieltag)` : ""}</h2>
      {#each results as m}
        <div class="row">
          <span class="l">
            <button class="link" onclick={() => (squadClub = m.home_id)}>{m.home_name}</button>
            <b>{m.home_goals}:{m.away_goals}</b>
            <button class="link" onclick={() => (squadClub = m.away_id)}>{m.away_name}</button>
          </span>
          {#if m.manual}<span class="ok" title="Per Live-Ticker eingegeben">●</span>{/if}
        </div>
      {:else}
        <p class="muted">Noch keine Spiele gespielt.</p>
      {/each}
    </section>
    <section class="card">
      <h2>Torschützen</h2>
      <table>
        <tbody>
          {#each scorers as s, i}
            <tr><td>{i + 1}</td><td>{s.name} <button class="link muted" onclick={() => (squadClub = s.club_id)}>({s.club_name})</button></td><td>{s.goals} Tore</td><td>{s.assists} Vorl.</td></tr>
          {:else}
            <tr><td class="muted">Noch keine Tore.</td></tr>
          {/each}
        </tbody>
      </table>
    </section>
  </div>
</div>
{/if}

{#if squadClub !== null}
  <SquadModal clubId={squadClub} onclose={() => (squadClub = null)} />
{/if}
