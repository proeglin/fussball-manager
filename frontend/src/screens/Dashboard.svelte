<script lang="ts">
  import SquadModal from "../lib/SquadModal.svelte";
  import { api, type MatchView, type Overview, type ScorerRow, type TableRow } from "../lib/api";

  let { overview }: { overview: Overview } = $props();

  let leagueId = $state(overview.leagues[0]?.id ?? "");
  let table = $state<TableRow[]>([]);
  let scorers = $state<ScorerRow[]>([]);
  let results = $state<MatchView[]>([]);
  let error = $state("");
  let squadClub = $state<number | null>(null);

  const lastDay = $derived(overview.current_matchday - 1);

  $effect(() => {
    const id = leagueId;
    const day = lastDay;
    Promise.all([api.table(id), api.scorers(id, 10), day >= 1 ? api.matchday(id, day) : Promise.resolve([])])
      .then(([t, s, r]) => {
        table = t;
        scorers = s;
        results = r;
      })
      .catch((e) => (error = String(e)));
  });
</script>

<div class="row">
  <select bind:value={leagueId}>
    {#each overview.leagues as l}
      <option value={l.id}>{l.name} ({l.country})</option>
    {/each}
  </select>
</div>
{#if error}<p class="err">{error}</p>{/if}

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
      <h2>Ergebnisse {lastDay >= 1 ? `(${lastDay}. Spieltag)` : ""}</h2>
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

{#if squadClub !== null}
  <SquadModal clubId={squadClub} onclose={() => (squadClub = null)} />
{/if}
