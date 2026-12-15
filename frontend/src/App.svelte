<script lang="ts">
  import { api, backendName, type Overview } from "./lib/api";
  import Setup from "./screens/Setup.svelte";
  import Dashboard from "./screens/Dashboard.svelte";
  import Matchday from "./screens/Matchday.svelte";
  import Transfers from "./screens/Transfers.svelte";

  type Screen = "dashboard" | "matchday" | "transfers";
  let screen = $state<Screen>("dashboard");
  let overview = $state<Overview | null>(null);
  let error = $state("");
  // Beim App-Start (und über "Neue Saison") erscheint zuerst die Wettbewerbs-Auswahl.
  let setup = $state(true);

  async function refresh() {
    try {
      overview = await api.overview();
    } catch (e) {
      error = String(e);
    }
  }
  refresh();

  const tabs: [Screen, string][] = [
    ["dashboard", "Liga-Dashboard"],
    ["matchday", "Spieltag"],
    ["transfers", "Transfermarkt"],
  ];
</script>

<div class="flex min-h-dvh flex-col">
  <header class="bg-surface-100-900 border-surface-300-700 sticky top-0 z-30 border-b">
    <div class="mx-auto flex w-full max-w-7xl flex-wrap items-center gap-x-4 gap-y-2 px-4 py-3">
      <h1 class="h4 mr-auto flex items-center gap-2 font-bold">⚽ Saison-Simulation</h1>
      {#if overview && !setup}
        <span class="text-surface-700-300 order-3 w-full text-sm md:order-none md:w-auto">
          {overview.season_over
            ? "Saison beendet"
            : `${overview.current_step?.label ?? "Spieltag"} (${overview.current_matchday} / ${overview.max_matchday})`}
          <span class="badge preset-tonal ml-2">{backendName}</span>
        </span>
        <button class="btn touch preset-tonal" onclick={() => (setup = true)}>Neue Saison</button>
      {/if}
    </div>
    {#if !setup}
      <nav class="mx-auto flex w-full max-w-7xl gap-2 px-4 pb-3" aria-label="Hauptnavigation">
        {#each tabs as [id, label]}
          <button
            class="btn touch flex-1 md:flex-none md:px-8 {screen === id ? 'preset-filled-primary-500' : 'preset-tonal'}"
            aria-current={screen === id ? "page" : undefined}
            onclick={() => (screen = id)}>{label}</button>
        {/each}
      </nav>
    {/if}
  </header>

  <main class="mx-auto w-full max-w-7xl flex-1 p-4 md:p-6">
    {#if error}
      <p class="card preset-filled-error-500 p-4">{error}</p>
    {:else if setup}
      <Setup
        current={overview}
        onstart={(o) => {
          overview = o;
          screen = "dashboard";
          setup = false;
        }}
      />
    {:else if overview}
      {#if screen === "dashboard"}
        <Dashboard {overview} />
      {:else if screen === "matchday"}
        <Matchday {overview} onchange={refresh} />
      {:else}
        <Transfers {overview} onchange={refresh} />
      {/if}
    {:else}
      <p class="text-surface-700-300">Lade …</p>
    {/if}
  </main>
</div>
