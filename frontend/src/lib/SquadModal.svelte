<script lang="ts">
  import { eur, eurSigned, formatDateDMY } from "./format";
  import ClubKit from "./ClubKit.svelte";
  import Logo from "./Logo.svelte";
  import PlayerAvatar from "./PlayerAvatar.svelte";
  import PlayerAttributesPanel from "./PlayerAttributesPanel.svelte";
  import { clubKitsInstalled, hasClubKit } from "./dlc";
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import { api, type Player, type PositionGroupFilter, type Squad } from "./api";
  import { keepDialogOpenForCardOverlays } from "./cardAssets";
  import { POSITION_GROUPS, positionBadgeClass, positionGroupOf, positionLabel } from "./positions";
  import {
    absenceCounts,
    injuryBadgeText,
    isUnavailable,
    isYellowThreat,
    suspensionBadgeText,
    totalYellowCards,
  } from "./availability";

  let { clubId, onclose }: { clubId: number; onclose: () => void } = $props();

  let squad = $state<Squad | null>(null);
  let error = $state("");
  let expandedPlayerId = $state<number | null>(null);

  function togglePlayer(id: number) {
    expandedPlayerId = expandedPlayerId === id ? null : id;
  }

  $effect(() => {
    const id = clubId;
    squad = null;
    expandedPlayerId = null;
    api.squad(id).then((s) => (squad = s)).catch((e) => (error = String(e)));
  });

  const absences = $derived(absenceCounts(squad?.players ?? []));
  const seasonYear = $derived(squad?.season_year ?? 2026);
  const finance = $derived(squad?.club.season_finance ?? null);
  const operatingBalance = $derived(finance?.operating_balance ?? 0);

  const byGroup = (groupId: PositionGroupFilter): Player[] =>
    (squad?.players ?? [])
      .filter((p) => positionGroupOf(p.position) === groupId)
      .sort((a, b) => b.overall - a.overall);

  const born = (d?: string | null) => (d ? formatDateDMY(d) : "–");
</script>

<Dialog open onInteractOutside={keepDialogOpenForCardOverlays} onOpenChange={(d) => !d.open && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-full w-full max-w-4xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>
        <header class="border-b border-white/15 bg-[#111111] p-4">
          <div class="flex items-center justify-between gap-3">
            <div class="flex min-w-0 items-center gap-3">
              {#if squad}<Logo name={squad.club.name} size={44} />{/if}
              <div class="min-w-0">
                <Dialog.Title class="truncate text-xl font-bold text-nv-on-dark">{squad?.club.name ?? "Kader"}</Dialog.Title>
                {#if squad}
                  <Dialog.Description class="nv-num mt-0.5 flex flex-wrap items-center gap-2 text-xs text-nv-ash">
                    <span>{squad.players.length} Spieler</span>
                    <span>·</span>
                    <span>Budget: <strong class="text-nv-primary">{eur(squad.club.budget)}</strong></span>
                  </Dialog.Description>
                {/if}
              </div>
            </div>
            <div class="flex shrink-0 items-center gap-2.5">
              {#if squad && $clubKitsInstalled && hasClubKit(squad.club.name)}
                <div
                  class="hidden items-center gap-1.5 sm:flex"
                  data-testid="squad-header-kits"
                  aria-label="Vereinstrikots">
                  <ClubKit clubName={squad.club.name} variant="home" size={40} label="Heim" />
                  <ClubKit clubName={squad.club.name} variant="away" size={40} label="Auswärts" />
                </div>
              {/if}
              <Dialog.CloseTrigger class="nv-btn-neutral size-11 shrink-0 p-0 text-lg" aria-label="Schließen">
                <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
                  <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
                </svg>
              </Dialog.CloseTrigger>
            </div>
          </div>

          {#if squad}
            {#if finance}
              <div
                class="mt-3 rounded-[2px] border border-white/12 bg-black/45 px-3 py-2.5 text-xs"
                data-testid="squad-season-finance"
                title="Operativer Saison-Saldo: Spieltags-Einnahmen (Heimspiele, Siege/Remis, Pokal &amp; Europa) abzüglich laufender Gehalts- &amp; Betriebskosten.">
                <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
                  <div class="flex flex-wrap items-center gap-2">
                    <span class="font-bold uppercase tracking-wider text-nv-ash">
                      Saison-Saldo (operativ)
                    </span>
                    <span
                      class="nv-badge nv-num border text-xs font-bold {operatingBalance > 0
                        ? 'border-nv-primary/50 bg-nv-primary/15 text-nv-accent-green-pale'
                        : operatingBalance < 0
                          ? 'border-nv-error/60 bg-nv-error/15 text-red-400'
                          : 'border-white/20 bg-white/5 text-nv-ash'}"
                      data-testid="squad-operating-balance">
                      {eurSigned(operatingBalance)}
                    </span>
                  </div>

                  <div class="nv-num flex flex-wrap items-center gap-x-4 gap-y-1 text-nv-on-dark-mute">
                    <span>
                      Einnahmen:
                      <strong class="text-nv-on-dark" data-testid="squad-match-income">
                        {eur(finance.match_income)}
                      </strong>
                    </span>
                    <span>
                      Kosten:
                      <strong class="text-nv-on-dark" data-testid="squad-operating-expenses">
                        {eur(finance.operating_expenses)}
                      </strong>
                    </span>
                    {#if finance.transfer_net !== 0}
                      <span>
                        Transfers:
                        <strong
                          class={finance.transfer_net > 0 ? "text-nv-accent-green-pale" : "text-red-400"}
                          data-testid="squad-transfer-net">
                          {eurSigned(finance.transfer_net)}
                        </strong>
                      </span>
                    {/if}
                    {#if finance.season_bonus > 0}
                      <span>
                        TV-/Titelprämie:
                        <strong class="text-nv-primary" data-testid="squad-season-bonus">
                          +{eur(finance.season_bonus)}
                        </strong>
                      </span>
                    {/if}
                  </div>
                </div>
                <p class="mt-1.5 text-[11px] text-nv-ash">
                  Einnahmen aus Heimspielen, Siegen/Remis, Pokal &amp; Europa abzüglich laufender Gehalts- &amp; Spielbetriebskosten.
                </p>
              </div>
            {/if}

            <div class="mt-3 flex flex-wrap items-center gap-2 border-t border-white/10 pt-2.5 text-xs">
              {#if absences.total > 0}
                <span class="nv-badge border border-white/20 bg-black text-nv-on-dark">
                  {absences.total} {absences.total === 1 ? "Ausfall" : "Ausfälle"}
                </span>
                {#if absences.suspended > 0}
                  <span class="nv-badge border border-nv-error bg-nv-error/20 text-nv-on-dark">
                    {absences.suspended} gesperrt
                  </span>
                {/if}
                {#if absences.injured > 0}
                  <span class="nv-badge border border-nv-warning-bright bg-nv-warning-bright/15 text-nv-warning-bright">
                    {absences.injured} verletzt
                  </span>
                {/if}
              {:else}
                <span class="nv-badge border border-nv-primary/40 bg-nv-primary/10 text-nv-primary">
                  Alle Spieler verfügbar
                </span>
              {/if}
            </div>
          {/if}
        </header>

        <div class="scroll-y flex-1 space-y-6 p-4">
          {#if error}
            <p class="rounded-[2px] border border-nv-error bg-nv-error/15 p-4 font-bold text-nv-on-dark">{error}</p>
          {/if}
          {#if squad}
            {#each POSITION_GROUPS as group (group.id)}
              {@const list = byGroup(group.id)}
              <section>
                <h3 class="mb-2 flex items-center gap-2 text-sm font-bold uppercase tracking-wider text-nv-on-dark">
                  {group.label}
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
                        <th class="num">Vertrag</th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each list as p (p.id)}
                        {@const suspText = suspensionBadgeText(p)}
                        {@const injText = injuryBadgeText(p)}
                        {@const yc = totalYellowCards(p)}
                        {@const threat = isYellowThreat(p)}
                        {@const out = isUnavailable(p)}
                        {@const expanded = expandedPlayerId === p.id}
                        <tr
                          class="cursor-pointer transition-colors {expanded
                            ? 'bg-nv-primary/10'
                            : 'hover:bg-white/[0.04]'}"
                          onclick={() => togglePlayer(p.id)}>
                          <td>
                            <div class="flex flex-col gap-1 whitespace-normal">
                              <button
                                type="button"
                                class="touch -my-1.5 flex w-full items-center gap-2 py-1.5 text-left"
                                aria-expanded={expanded}
                                onclick={(e) => {
                                  e.stopPropagation();
                                  togglePlayer(p.id);
                                }}>
                                <svg
                                  viewBox="0 0 12 12"
                                  class="size-3 shrink-0 text-nv-primary transition-transform {expanded ? 'rotate-90' : ''}"
                                  fill="currentColor"
                                  aria-hidden="true">
                                  <path d="M3 2l6 4-6 4V2z" />
                                </svg>
                                <PlayerAvatar apiId={p.api_id} name={p.name} size={26} />
                                <span class="font-bold {out ? 'text-nv-on-dark-mute' : 'text-nv-on-dark'}">{p.name}</span>
                              </button>
                              {#if suspText || injText || yc > 0}
                                <div class="flex flex-wrap items-center gap-1.5 pl-5">
                                  {#if suspText}
                                    <span class="nv-badge border border-nv-error bg-nv-error/20 text-[11px] text-nv-on-dark">
                                      {suspText}
                                    </span>
                                  {/if}
                                  {#if injText}
                                    <span class="nv-badge border border-nv-warning-bright bg-nv-warning-bright/15 text-[11px] text-nv-warning-bright">
                                      {injText}
                                    </span>
                                  {/if}
                                  {#if yc > 0}
                                    <span
                                      class="nv-badge gap-1 border border-white/15 bg-[#111111] text-[11px] text-nv-on-dark"
                                      title="Gelbe Karten (Liga: {p.league_yellow_cards ?? 0})">
                                      <svg viewBox="0 0 12 16" class="h-3 w-2.5 shrink-0" aria-hidden="true">
                                        <rect x="1" y="1" width="10" height="14" rx="1" fill="#ef9100" />
                                      </svg>
                                      {yc}
                                    </span>
                                  {/if}
                                  {#if threat}
                                    <span class="nv-badge border border-nv-warning/60 bg-nv-warning/15 text-[11px] text-nv-warning-bright">
                                      Sperre droht
                                    </span>
                                  {/if}
                                </div>
                              {/if}
                            </div>
                          </td>
                          <td>
                            <span
                              class="nv-badge {positionBadgeClass(p.position)}"
                              title={positionLabel(p.position)}>
                              {p.position}
                            </span>
                          </td>
                          <td class="num">{p.age}</td>
                          <td class="nv-num text-nv-on-dark-mute">{born(p.birth_date)}</td>
                          <td class="num">
                            <div class="inline-flex items-center justify-end gap-1.5">
                              <span class="nv-badge bg-nv-primary text-nv-on-primary">{p.overall}</span>
                              {#if p.last_development && p.last_development.delta !== 0}
                                {@const d = p.last_development}
                                <span
                                  class="nv-badge nv-num text-[11px] font-bold {d.delta > 0
                                    ? 'border border-nv-primary/60 bg-nv-primary/20 text-nv-accent-green-pale'
                                    : 'border border-nv-error/70 bg-nv-error/20 text-red-300'}"
                                  data-testid="player-dev-delta"
                                  title={`${d.phase === "winter" ? "Winterpause" : "Saisonabschluss"}: ${d.reason} · ${d.delta > 0 ? `+${d.delta}` : d.delta} OVR (${d.old_overall} → ${d.new_overall})`}>
                                  {d.delta > 0 ? `+${d.delta}` : d.delta}
                                </span>
                              {/if}
                            </div>
                          </td>
                          <td class="num font-semibold">{eur(p.market_value)}</td>
                          <td class="num">
                            {#if p.contract_until <= seasonYear}
                              <span
                                class="nv-badge border border-nv-primary/60 bg-nv-primary/15 text-[11px] text-nv-primary"
                                title="Vertrag ausgelaufen – ablösefrei">
                                Ablösefrei
                              </span>
                            {:else if p.contract_until <= seasonYear + 1}
                              <span
                                class="nv-num font-bold text-nv-warning-bright"
                                title="Auslaufender Vertrag">
                                bis {p.contract_until}
                              </span>
                            {:else}
                              <span class="nv-num text-nv-on-dark-mute">bis {p.contract_until}</span>
                            {/if}
                          </td>
                        </tr>
                        {#if expanded}
                          <tr class="bg-black/40">
                            <td colspan="7" class="p-3 whitespace-normal">
                              <div class="sticky left-0 w-full max-w-[calc(100vw-3rem)] min-w-0 sm:static sm:max-w-full">
                                <PlayerAttributesPanel
                                  apiId={p.api_id}
                                  name={p.name}
                                  firstName={p.first_name}
                                  lastName={p.last_name}
                                  position={p.position}
                                  overall={p.overall}
                                  attributes={p.attributes}
                                  lastDevelopment={p.last_development} />
                              </div>
                            </td>
                          </tr>
                        {/if}
                      {:else}
                        <tr><td colspan="7" class="text-nv-ash">Keine Spieler</td></tr>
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
