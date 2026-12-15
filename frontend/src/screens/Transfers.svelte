<script lang="ts">
  import { api, type MarketEntry, type Overview, type Position, type TransferRecord } from "../lib/api";
  import { eur } from "../lib/format";

  let { overview, onchange }: { overview: Overview; onchange: () => void } = $props();

  const clubs = $derived([...overview.leagues.flatMap((l) => l.clubs), ...overview.external_clubs]);
  const clubName = (id: number) => clubs.find((c) => c.id === id)?.name ?? `#${id}`;

  let leagueId = $state("");
  let position = $state<Position | "">("");
  let name = $state("");
  let results = $state<MarketEntry[]>([]);
  let history = $state<TransferRecord[]>([]);
  let buyer = $state<Record<number, number>>({});
  let message = $state("");
  let error = $state("");

  async function search() {
    try {
      results = await api.marketSearch({
        league_id: leagueId || undefined,
        position: position || undefined,
        name: name || undefined,
        limit: 50,
      });
      history = (await api.transfers()).slice().reverse();
    } catch (e) {
      error = String(e);
    }
  }
  search();

  async function buy(p: MarketEntry) {
    const to = buyer[p.id];
    if (!to) return (error = "Käuferverein wählen");
    try {
      const r = await api.transfer(p.id, to);
      message = `${r.player_name}: ${clubName(r.from_club)} → ${clubName(r.to_club)} für ${eur(r.fee)}`;
      error = "";
      await search();
      onchange();
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="row">
  <select bind:value={leagueId} onchange={search}>
    <option value="">Alle Ligen</option>
    {#each overview.leagues as l}<option value={l.id}>{l.name}</option>{/each}
    <option value="extern">Europapokal-Gäste (extern)</option>
  </select>
  <select bind:value={position} onchange={search}>
    <option value="">Alle Positionen</option>
    {#each ["GK", "DF", "MF", "FW"] as p}<option value={p}>{p}</option>{/each}
  </select>
  <input placeholder="Name" bind:value={name} onkeydown={(e) => e.key === "Enter" && search()} />
  <button onclick={search}>Suchen</button>
</div>
{#if message}<p class="ok">{message}</p>{/if}
{#if error}<p class="err">{error}</p>{/if}

<div class="grid">
  <section class="card">
    <h2>Spieler (nach Marktwert)</h2>
    <table>
      <thead><tr><th>Pos</th><th>Name</th><th>Alter</th><th>Stärke</th><th>Marktwert</th><th>Verein</th><th></th></tr></thead>
      <tbody>
        {#each results as p}
          <tr>
            <td>{p.position}</td><td>{p.name}</td><td>{p.age}</td><td>{p.overall}</td><td>{eur(p.market_value)}</td>
            <td class="l">{p.club_name}</td>
            <td class="l">
              <select bind:value={buyer[p.id]}>
                <option value={undefined}>Käufer …</option>
                {#each clubs.filter((c) => c.id !== p.club_id) as c}<option value={c.id}>{c.name} ({eur(c.budget)})</option>{/each}
              </select>
              <button onclick={() => buy(p)}>Kaufen</button>
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
  <section class="card">
    <h2>Getätigte Transfers</h2>
    {#each history as t}
      <p>{t.player_name}: {clubName(t.from_club)} → {clubName(t.to_club)}, {eur(t.fee)} <span class="muted">(ST {t.matchday})</span></p>
    {:else}
      <p class="muted">Noch keine Transfers.</p>
    {/each}
  </section>
</div>
