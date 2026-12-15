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

<header>
  <h1>⚽ Saison-Simulation</h1>
  <nav class:hidden={setup}>
    {#each tabs as [id, label]}
      <button class:active={screen === id} onclick={() => (screen = id)}>{label}</button>
    {/each}
  </nav>
  {#if overview && !setup}
    <span class="muted">
      {overview.season_over
        ? "Saison beendet"
        : `${overview.current_step?.label ?? "Spieltag"} (${overview.current_matchday} / ${overview.max_matchday})`}
      · Backend: {backendName}
    </span>
    <button onclick={() => (setup = true)}>Neue Saison</button>
  {/if}
</header>

<main>
  {#if error}
    <p class="err">{error}</p>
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
    <p class="muted">Lade …</p>
  {/if}
</main>
