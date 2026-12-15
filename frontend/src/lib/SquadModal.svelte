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
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-full w-full max-w-4xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>
        <header class="flex items-center justify-between gap-3 border-b border-white/15 bg-[#111111] p-4">
          <div class="flex items-center gap-3">
            {#if squad}<Logo name={squad.club.name} size={44} />{/if}
            <div>
              <Dialog.Title class="text-xl font-bold text-nv-on-dark">{squad?.club.name ?? "Kader"}</Dialog.Title>
              {#if squad}
                <Dialog.Description class="nv-num mt-0.5 flex flex-wrap items-center gap-2 text-xs text-nv-ash">
                  <span>{squad.players.length} Spieler</span>
                  <span>·</span>
                  <span>Budget: <strong class="text-nv-primary">{eur(squad.club.budget)}</strong></span>
                </Dialog.Description>
              {/if}
            </div>
          </div>
          <Dialog.CloseTrigger class="nv-btn-neutral size-11 p-0 text-lg" aria-label="Schließen">
            <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
            </svg>
          </Dialog.CloseTrigger>
        </header>

        <div class="scroll-y flex-1 space-y-6 p-4">
          {#if error}
            <p class="rounded-[2px] border border-nv-error bg-nv-error/15 p-4 font-bold text-nv-on-dark">{error}</p>
          {/if}
          {#if squad}
            {#each groups as [pos, label]}
              {@const list = byGroup(pos)}
              <section>
                <h3 class="mb-2 flex items-center gap-2 text-sm font-bold uppercase tracking-wider text-nv-on-dark">
                  {label}
                  <span class="nv-badge border border-white/15 bg-[#111111] text-nv-ash">{list.length}</span>
                </h3>
                <div class="scroll-x rounded-[2px] border border-white/12">
                  <table class="data-table">
                    <thead>
                      <tr>
                        <th>Name</th>
                        <th>Pos</th>
                        <th class="num">Alter</th>
                        <th>Geboren</th>
                        <th class="num">Stärke</th>
                        <th class="num">Marktwert</th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each list as p (p.id)}
                        <tr>
                          <td class="font-bold text-nv-on-dark">{p.name}</td>
                          <td><span class="nv-badge border border-white/15 bg-[#111111] text-nv-ash">{p.position}</span></td>
                          <td class="num">{p.age}</td>
                          <td class="nv-num text-nv-on-dark-mute">{born(p.birth_date)}</td>
                          <td class="num">
                            <span class="nv-badge bg-nv-primary text-nv-on-primary">{p.overall}</span>
                          </td>
                          <td class="num font-semibold">{eur(p.market_value)}</td>
                        </tr>
                      {:else}
                        <tr><td colspan="6" class="text-nv-ash">Keine Spieler</td></tr>
                      {/each}
                    </tbody>
                  </table>
                </div>
              </section>
            {/each}
          {:else if !error}
            <p class="text-nv-ash">Lade …</p>
          {/if}
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
