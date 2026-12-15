<script lang="ts">
  import { eur } from "./format";
  import Logo from "./Logo.svelte";
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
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

  const born = (d?: string | null) => (d ? d.split("-").reverse().join(".") : "–");
</script>


<Dialog open onOpenChange={(d) => !d.open && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/70" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content class="card bg-surface-100-900 flex max-h-full w-full max-w-4xl flex-col shadow-xl">
        <header class="border-surface-300-700 flex items-center justify-between gap-3 border-b p-4">
          <div class="flex items-center gap-3">
            {#if squad}<Logo name={squad.club.name} size={44} />{/if}
            <div>
              <Dialog.Title class="h4 font-bold">{squad?.club.name ?? "Kader"}</Dialog.Title>
              {#if squad}<Dialog.Description class="text-surface-700-300 text-sm">{squad.players.length} Spieler</Dialog.Description>{/if}
            </div>
          </div>
          <Dialog.CloseTrigger class="btn-icon touch preset-tonal text-xl" aria-label="Schließen">✕</Dialog.CloseTrigger>
        </header>
        <div class="scroll-y flex-1 space-y-6 p-4">
          {#if error}<p class="card preset-filled-error-500 p-4">{error}</p>{/if}
          {#if squad}
            {#each groups as [pos, label]}
              {@const list = byGroup(pos)}
              <section>
                <h3 class="h6 mb-2 font-bold">{label} <span class="badge preset-tonal">{list.length}</span></h3>
                <div class="table-wrap scroll-x">
                  <table class="table data-table">
                    <thead><tr><th>Name</th><th>Pos</th><th class="num">Alter</th><th>Geboren</th><th class="num">Stärke</th><th class="num">Marktwert</th></tr></thead>
                    <tbody>
                      {#each list as p (p.id)}
                        <tr>
                          <td class="font-semibold">{p.name}</td><td><span class="badge preset-tonal">{p.position}</span></td><td class="num">{p.age}</td><td>{born(p.birth_date)}</td>
                          <td class="num"><span class="badge preset-filled-primary-500">{p.overall}</span></td><td class="num">{eur(p.market_value)}</td>
                        </tr>
                      {:else}
                        <tr><td class="text-surface-700-300">Keine Spieler</td></tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
              </section>
            {/each}
          {:else if !error}
            <p class="text-surface-700-300">Lade…</p>
          {/if}
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
