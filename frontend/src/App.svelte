<script lang="ts">
  import { api, backendName, type Overview } from "./lib/api";
  import Dashboard from "./screens/Dashboard.svelte";
  import Matchday from "./screens/Matchday.svelte";
  import Transfers from "./screens/Transfers.svelte";

  type Screen = "dashboard" | "matchday" | "transfers";
  let screen = $state<Screen>("dashboard");
  let overview = $state<Overview | null>(null);
  let error = $state("");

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

<header>
  <h1>⚽ Saison-Simulation</h1>
  <nav>
    {#each tabs as [id, label]}
      <button class:active={screen === id} onclick={() => (screen = id)}>{label}</button>
    {/each}
  </nav>
  {#if overview}
    <span class="muted">
      {overview.season_over ? "Saison beendet" : `Spieltag ${overview.current_matchday} / ${overview.max_matchday}`}
      · Backend: {backendName}
    </span>
  {/if}
</header>

<main>
  {#if error}
    <p class="err">{error}</p>
  {:else if overview}
    {#if screen === "dashboard"}
      <Dashboard {overview} />
    {:else if screen === "matchday"}
      <Matchday {overview} onchange={refresh} />
    {:else}
      <Transfers {overview} onchange={refresh} />
    {/if}
  {:else}
    <p class="muted">Lade …</p>
  {/if}
</main>
