<script lang="ts">
  import Logo from "../lib/Logo.svelte";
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

<div class="mb-4 grid gap-2 sm:grid-cols-2 lg:grid-cols-[1fr_1fr_2fr_auto]">
  <select class="select touch" bind:value={leagueId} onchange={search} aria-label="Liga">
    <option value="">Alle Ligen</option>
    {#each overview.leagues as l}<option value={l.id}>{l.name}</option>{/each}
    <option value="extern">Europapokal-Gäste (extern)</option>
  </select>
  <select class="select touch" bind:value={position} onchange={search} aria-label="Position">
    <option value="">Alle Positionen</option>
    {#each ["GK", "DF", "MF", "FW"] as p}<option value={p}>{p}</option>{/each}
  </select>
  <input class="input touch" placeholder="Name" bind:value={name} onkeydown={(e) => e.key === "Enter" && search()} />
  <button class="btn touch preset-filled-primary-500" onclick={search}>Suchen</button>
</div>
{#if message}<p class="card preset-filled-success-500 mb-4 p-4">{message}</p>{/if}
{#if error}<p class="card preset-filled-error-500 mb-4 p-4">{error}</p>{/if}

<div class="grid items-start gap-4 xl:grid-cols-[2fr_1fr]">
  <section class="card preset-filled-surface-100-900 p-4">
    <h2 class="h5 mb-3 font-bold">Spieler (nach Marktwert)</h2>
    <div class="table-wrap scroll-x max-h-[70vh] overflow-y-auto">
      <table class="table data-table">
        <thead><tr><th>Pos</th><th>Name</th><th class="num">Alter</th><th class="num">Stärke</th><th class="num">Marktwert</th><th>Verein</th><th>Transfer</th></tr></thead>
        <tbody>
          {#each results as p (p.id)}
            <tr>
              <td><span class="badge preset-tonal">{p.position}</span></td>
              <td class="font-semibold">{p.name}</td>
              <td class="num">{p.age}</td>
              <td class="num"><span class="badge preset-filled-primary-500">{p.overall}</span></td>
              <td class="num">{eur(p.market_value)}</td>
              <td><span class="inline-flex items-center gap-1.5"><Logo name={p.club_name} size={20} />{p.club_name}</span></td>
              <td>
                <div class="flex items-center gap-2">
                  <select class="select touch min-w-52" bind:value={buyer[p.id]} aria-label="Käuferverein">
                    <option value={undefined}>Käufer …</option>
                    {#each clubs.filter((c) => c.id !== p.club_id) as c}<option value={c.id}>{c.name} ({eur(c.budget)})</option>{/each}
                  </select>
                  <button class="btn touch preset-filled-secondary-500" onclick={() => buy(p)}>Kaufen</button>
                </div>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>
  <section class="card preset-filled-surface-100-900 p-4">
    <h2 class="h5 mb-3 font-bold">Getätigte Transfers</h2>
    <ul class="divide-surface-300-700 divide-y">
      {#each history as t}
        <li class="py-2">
          <span class="font-semibold">{t.player_name}</span>: {clubName(t.from_club)} → {clubName(t.to_club)}, {eur(t.fee)}
          <span class="badge preset-tonal">ST {t.matchday}</span>
        </li>
      {:else}
        <li class="text-surface-700-300 py-2">Noch keine Transfers.</li>
      {/each}
    </ul>
  </section>
</div>
