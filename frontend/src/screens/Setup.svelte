<script lang="ts">
  import { styleFor } from "../lib/competitionStyle";
  import CompLogo from "../lib/CompLogo.svelte";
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

{#snippet group(title: string, kind: "league" | "cup", list: CatalogEntry[])}
  <section class="space-y-3">
    <div class="flex flex-wrap items-center gap-2">
      <h3 class="h5 mr-auto font-bold">{title}</h3>
      <button class="btn touch preset-tonal" onclick={() => setAll(kind, true)}>alle</button>
      <button class="btn touch preset-tonal" onclick={() => setAll(kind, false)}>keine</button>
    </div>
    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
      {#each list as e (e.id)}
        {@const s = styleFor(e.id, kind)}
        <button
          type="button"
          role="checkbox"
          aria-checked={chosen[e.id] ?? false}
          class="card relative flex min-h-24 items-center gap-3 overflow-hidden p-4 text-left text-white shadow-md transition {chosen[e.id] ? 'ring-primary-500 ring-4' : 'opacity-50 grayscale'}"
          style="background: linear-gradient(135deg, {s.from}, {s.to})"
          onclick={() => (chosen[e.id] = !chosen[e.id])}>
          <span class="flex size-12 shrink-0 items-center justify-center rounded-lg bg-white/15 p-1.5">
            <CompLogo id={e.id} size={40} />
          </span>
          <span class="min-w-0 flex-1">
            <span class="block font-bold">{e.name}</span>
            <span class="block text-sm opacity-80">{e.country}</span>
          </span>
          <span class="badge {chosen[e.id] ? 'preset-filled-primary-500' : 'preset-filled-surface-500'} size-8 justify-center rounded-full text-base">{chosen[e.id] ? "✓" : ""}</span>
        </button>
      {/each}
    </div>
  </section>
{/snippet}

<section class="space-y-6">
  <div>
    <h2 class="h3 font-bold">Neue Saison 2025/26 – Wettbewerbe wählen</h2>
    <p class="text-surface-700-300">Nur gewählte Wettbewerbe werden simuliert und angezeigt. Karte antippen zum Ein-/Ausschalten.</p>
  </div>
  {#if error}<p class="card preset-filled-error-500 p-4">{error}</p>{/if}
  {@render group("Ligen", "league", leagues)}
  {@render group("Pokale", "cup", cups)}
  <div class="bg-surface-50-950/90 sticky bottom-0 -mx-4 flex flex-wrap items-center gap-3 px-4 py-3 backdrop-blur md:-mx-6 md:px-6">
    <button class="btn touch preset-filled-primary-500 flex-1 md:flex-none md:px-10" onclick={start} disabled={busy || count === 0}>
      Saison starten ({count} Wettbewerbe)
    </button>
    {#if current}<button class="btn touch preset-tonal" onclick={() => onstart(current!)}>Abbrechen</button>{/if}
  </div>
</section>
