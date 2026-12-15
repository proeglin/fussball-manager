<script lang="ts">
  import { api, type CatalogEntry, type Overview, type Selection } from "../lib/api";

  let { current, onstart }: { current: Overview | null; onstart: (o: Overview) => void } = $props();

  let catalog = $state<CatalogEntry[]>([]);
  let chosen = $state<Record<string, boolean>>({});
  let error = $state("");
  let busy = $state(false);

  api
    .catalog()
    .then((c) => {
      catalog = c;
      const prev = current ? new Set([...current.selection.leagues, ...current.selection.competitions]) : null;
      chosen = Object.fromEntries(c.map((e) => [e.id, prev ? prev.has(e.id) : true]));
    })
    .catch((e) => (error = String(e)));

  const leagues = $derived(catalog.filter((e) => e.kind === "league"));
  const cups = $derived(catalog.filter((e) => e.kind === "cup"));
  const count = $derived(Object.values(chosen).filter(Boolean).length);

  const setAll = (kind: "league" | "cup", on: boolean) => {
    for (const e of catalog) if (e.kind === kind) chosen[e.id] = on;
  };

  async function start() {
    const selection: Selection = {
      leagues: leagues.filter((e) => chosen[e.id]).map((e) => e.id),
      competitions: cups.filter((e) => chosen[e.id]).map((e) => e.id),
    };
    busy = true;
    try {
      onstart(await api.newGame(Math.floor(Math.random() * 1e9), selection));
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }
</script>

<section class="card">
  <h2>Neue Saison 2025/26 – Wettbewerbe wählen</h2>
  <p class="muted">Nur gewählte Wettbewerbe werden simuliert und angezeigt.</p>
  {#if error}<p class="err">{error}</p>{/if}
  <div class="grid">
    <div>
      <h3>Ligen <button class="link" onclick={() => setAll("league", true)}>alle</button> <button class="link" onclick={() => setAll("league", false)}>keine</button></h3>
      {#each leagues as e}
        <label class="row"><input type="checkbox" bind:checked={chosen[e.id]} /> {e.name} <span class="muted">({e.country})</span></label>
      {/each}
    </div>
    <div>
      <h3>Pokale <button class="link" onclick={() => setAll("cup", true)}>alle</button> <button class="link" onclick={() => setAll("cup", false)}>keine</button></h3>
      {#each cups as e}
        <label class="row"><input type="checkbox" bind:checked={chosen[e.id]} /> {e.name} <span class="muted">({e.country})</span></label>
      {/each}
    </div>
  </div>
  <p>
    <button onclick={start} disabled={busy || count === 0}>Saison starten ({count} Wettbewerbe)</button>
    {#if current}<button class="link" onclick={() => onstart(current!)}>Abbrechen</button>{/if}
  </p>
</section>
