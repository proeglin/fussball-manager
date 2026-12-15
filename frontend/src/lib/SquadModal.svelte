<script lang="ts">
  import { api, type Player, type Position, type Squad } from "./api";

  let { clubId, onclose }: { clubId: number; onclose: () => void } = $props();

  let squad = $state<Squad | null>(null);
  let error = $state("");

  const groups: [Position, string][] = [
    ["GK", "Torwart"],
    ["DF", "Verteidigung"],
    ["MF", "Mittelfeld"],
    ["FW", "Sturm"],
  ];

  $effect(() => {
    const id = clubId;
    squad = null;
    api.squad(id).then((s) => (squad = s)).catch((e) => (error = String(e)));
  });

  const byGroup = (pos: Position): Player[] =>
    (squad?.players ?? []).filter((p) => p.position === pos).sort((a, b) => b.overall - a.overall);

  const eur = (v: number) => (v >= 1_000_000 ? `${(v / 1_000_000).toFixed(1)} Mio. €` : `${Math.round(v / 1000)} Tsd. €`);
  const born = (d?: string | null) => (d ? d.split("-").reverse().join(".") : "–");
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onclose}>
  <div class="modal" role="dialog" aria-modal="true" tabindex="-1" onclick={(e) => e.stopPropagation()}>
    <div class="row">
      <h2>{squad?.club.name ?? "Kader"}</h2>
      <button onclick={onclose} aria-label="Schließen">✕</button>
    </div>
    {#if error}<p class="err">{error}</p>{/if}
    {#if squad}
      <p class="muted">{squad.players.length} Spieler</p>
      {#each groups as [pos, label]}
        {@const list = byGroup(pos)}
        <h3>{label} ({list.length})</h3>
        <table>
          <thead><tr><th class="l">Name</th><th>Pos</th><th>Alter</th><th>Geboren</th><th>Stärke</th><th>Marktwert</th></tr></thead>
          <tbody>
            {#each list as p (p.id)}
              <tr>
                <td class="l">{p.name}</td><td>{p.position}</td><td>{p.age}</td><td>{born(p.birth_date)}</td>
                <td>{p.overall}</td><td>{eur(p.market_value)}</td>
              </tr>
            {:else}
              <tr><td class="l muted">Keine Spieler</td></tr>
            {/each}
          </tbody>
        </table>
      {/each}
    {:else if !error}
      <p class="muted">Lade…</p>
    {/if}
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.65); display: flex; align-items: center; justify-content: center; z-index: 10; }
  .modal { background: #14221b; border-radius: 8px; padding: 1rem 1.2rem; width: min(760px, 94vw); max-height: 86vh; overflow-y: auto; }
  .modal .row { justify-content: space-between; }
  h2, h3 { margin: 0.3rem 0; }
  h3 { margin-top: 1rem; font-size: 1rem; }
  th:nth-child(2), td:nth-child(2) { text-align: right; }
</style>
