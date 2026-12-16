<script lang="ts">
  import CompLogo from "../lib/CompLogo.svelte";
  import { api, type CatalogEntry, type Overview, type Selection } from "../lib/api";

  let {
    current,
    canCancel = false,
    onstart,
    oncancel,
    onopentournaments,
  }: {
    current: Overview | null;
    canCancel?: boolean;
    onstart: (o: Overview) => void;
    oncancel?: () => void;
    onopentournaments?: () => void;
  } = $props();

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
  {@const selectedInGroup = list.filter((e) => chosen[e.id]).length}
  <section class="space-y-3">
    <div class="flex flex-wrap items-center gap-2 border-b border-white/12 pb-2.5">
      <h3 class="mr-auto flex items-center gap-2.5 text-lg font-bold text-nv-on-dark">
        {title}
        <span class="nv-badge nv-num border border-white/15 bg-[#141414] text-nv-ash">
          {selectedInGroup} / {list.length}
        </span>
      </h3>
      <button type="button" class="nv-btn-neutral px-3 text-xs uppercase tracking-wider" onclick={() => setAll(kind, true)}>
        Alle
      </button>
      <button type="button" class="nv-btn-neutral px-3 text-xs uppercase tracking-wider" onclick={() => setAll(kind, false)}>
        Keine
      </button>
    </div>

    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
      {#each list as e (e.id)}
        {@const active = chosen[e.id] ?? false}
        <button
          type="button"
          role="checkbox"
          aria-checked={active}
          class="touch relative flex min-h-24 items-center gap-3.5 rounded-[2px] border p-4 text-left transition-colors {active
            ? 'border-nv-primary bg-nv-surface-elevated text-nv-on-dark'
            : 'border-white/12 bg-[#101010] text-nv-ash opacity-65 hover:border-nv-hairline-strong hover:opacity-90'}"
          onclick={() => (chosen[e.id] = !chosen[e.id])}>
          {#if active}
            <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
          {/if}
          <CompLogo id={e.id} size={36} framed />
          <span class="min-w-0 flex-1">
            <span class="block truncate text-base font-bold leading-snug text-nv-on-dark">{e.name}</span>
            <span class="block truncate text-xs text-nv-ash">{e.country}</span>
          </span>
          <span
            class="flex size-7 shrink-0 items-center justify-center rounded-[2px] border text-sm font-bold {active
              ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
              : 'border-nv-hairline-strong bg-transparent text-transparent'}"
            aria-hidden="true">
            <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2.5">
              <path d="M3 8.5l3.2 3.2L13 4.8" stroke-linecap="square" stroke-linejoin="miter" />
            </svg>
          </span>
        </button>
      {/each}
    </div>
  </section>
{/snippet}

<section class="space-y-6 pb-20">
  <div class="nv-panel relative flex flex-wrap items-center justify-between gap-4 p-5 md:p-6">
    <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>
    <div>
      <h2 class="text-2xl font-bold tracking-tight text-nv-on-dark md:text-3xl">
        Neue Saison 2026/27 starten – Wettbewerbe wählen
      </h2>
      <p class="mt-1.5 max-w-2xl text-sm text-nv-on-dark-mute">
        Nur gewählte Wettbewerbe werden simuliert und angezeigt. Karte antippen zum Ein- oder Ausschalten.
      </p>
    </div>
    {#if onopentournaments}
      <button type="button" class="nv-btn-outline px-4 text-sm" onclick={onopentournaments}>
        Historische Turniere (WM &amp; EM)
      </button>
    {/if}
  </div>

  {#if error}
    <p class="rounded-[2px] border border-nv-error bg-nv-error/15 p-4 font-bold text-nv-on-dark">{error}</p>
  {/if}

  {@render group("Ligen", "league", leagues)}
  {@render group("Pokale", "cup", cups)}

  <div
    class="sticky bottom-0 -mx-4 flex flex-wrap items-center gap-3 border-t border-white/15 bg-black/95 px-4 py-3.5 shadow-[0_0_5px_0_rgba(0,0,0,0.3)] md:-mx-6 md:px-6">
    <button
      type="button"
      class="nv-btn-primary nv-num flex-1 md:flex-none md:px-10"
      onclick={start}
      disabled={busy || count === 0}>
      {busy ? "Starte Saison …" : `Saison starten (${count} Wettbewerbe)`}
    </button>
    {#if canCancel && current}
      <button type="button" class="nv-btn-neutral" onclick={() => (oncancel ? oncancel() : onstart(current!))}>
        Abbrechen
      </button>
    {/if}
  </div>
</section>
