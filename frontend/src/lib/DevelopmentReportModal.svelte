<script lang="ts">
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import { keepDialogOpenForCardOverlays } from "./cardAssets";
  import { eur, eurSigned } from "./format";
  import Logo from "./Logo.svelte";
  import PlayerAvatar from "./PlayerAvatar.svelte";
  import { positionBadgeClass, positionLabel } from "./positions";
  import { api, type DevelopmentEntry, type DevelopmentReport } from "./api";

  let {
    onclose,
    onopenclub,
  }: {
    onclose: () => void;
    onopenclub?: (clubId: number) => void;
  } = $props();

  let report = $state<DevelopmentReport | null>(null);
  let loading = $state(true);
  let error = $state("");
  let selectedLeague = $state<string>("all");

  async function loadReport() {
    loading = true;
    error = "";
    try {
      report = await api.developmentReport();
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  loadReport();

  const activeCounts = $derived.by(() => {
    if (!report) return { improved: 0, declined: 0, unchanged: 0 };
    if (selectedLeague === "all") {
      return {
        improved: report.improved_count,
        declined: report.declined_count,
        unchanged: report.unchanged_count,
      };
    }
    const lg = report.by_league.find((l) => l.league_id === selectedLeague);
    return {
      improved: lg?.improved_count ?? 0,
      declined: lg?.declined_count ?? 0,
      unchanged: lg?.unchanged_count ?? 0,
    };
  });

  const risers = $derived.by((): DevelopmentEntry[] => {
    if (!report) return [];
    if (selectedLeague === "all") {
      return report.top_risers.slice(0, 15);
    }
    return report.entries
      .filter((e) => e.league_id === selectedLeague && e.delta > 0)
      .sort(
        (a, b) =>
          b.delta - a.delta ||
          b.new_overall - a.new_overall ||
          b.new_market_value - b.old_market_value - (a.new_market_value - a.old_market_value),
      )
      .slice(0, 15);
  });

  const fallers = $derived.by((): DevelopmentEntry[] => {
    if (!report) return [];
    if (selectedLeague === "all") {
      return report.top_fallers.slice(0, 15);
    }
    return report.entries
      .filter((e) => e.league_id === selectedLeague && e.delta < 0)
      .sort(
        (a, b) =>
          a.delta - b.delta ||
          b.old_overall - a.old_overall ||
          b.old_market_value - b.new_market_value - (a.old_market_value - a.new_market_value),
      )
      .slice(0, 15);
  });

  function formatDelta(d: number): string {
    return d > 0 ? `+${d}` : `${d}`;
  }
</script>

{#snippet entryRow(e: DevelopmentEntry, positive: boolean)}
  {@const mvDelta = e.new_market_value - e.old_market_value}
  <div
    class="nv-subpanel flex flex-col gap-2 p-3 transition-colors hover:border-white/25"
    data-testid={positive ? "dev-riser-row" : "dev-faller-row"}>
    <div class="flex items-start justify-between gap-2.5">
      <div class="flex min-w-0 items-center gap-2.5">
        <PlayerAvatar apiId={e.api_id} name={e.player_name} size={32} />
        <div class="min-w-0">
          <div class="flex flex-wrap items-center gap-1.5">
            <span class="truncate text-sm font-bold text-nv-on-dark">{e.player_name}</span>
            <span
              class="nv-badge {positionBadgeClass(e.position)} text-[10px]"
              title={positionLabel(e.position)}>
              {e.position}
            </span>
            <span class="nv-num text-xs text-nv-ash">{e.age} J.</span>
          </div>
          <div class="mt-0.5 flex items-center gap-1.5 text-xs text-nv-ash">
            {#if onopenclub}
              <button
                type="button"
                class="inline-flex min-w-0 cursor-pointer items-center gap-1.5 text-left text-nv-on-dark-mute transition-colors hover:text-nv-primary"
                onclick={() => onopenclub?.(e.club_id)}>
                <Logo name={e.club_name} size={16} />
                <span class="truncate font-semibold">{e.club_name}</span>
              </button>
            {:else}
              <Logo name={e.club_name} size={16} />
              <span class="truncate font-semibold text-nv-on-dark-mute">{e.club_name}</span>
            {/if}
            {#if selectedLeague === "all" && (report?.by_league.length ?? 0) > 1}
              <span class="text-white/25">·</span>
              <span class="truncate">{e.league_name}</span>
            {/if}
          </div>
        </div>
      </div>

      <div class="nv-num flex shrink-0 items-center gap-1.5">
        <span class="text-xs text-nv-ash">{e.old_overall}</span>
        <span class="text-xs text-white/30" aria-hidden="true">→</span>
        <span class="nv-badge bg-white/10 text-sm font-bold text-nv-on-dark">{e.new_overall}</span>
        <span
          class="nv-badge text-xs font-bold {positive
            ? 'bg-nv-primary text-nv-on-primary'
            : 'bg-nv-error text-nv-on-dark'}">
          {formatDelta(e.delta)}
        </span>
      </div>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-2 border-t border-white/10 pt-2 text-xs">
      <span class="font-semibold text-nv-on-dark-mute">{e.reason}</span>
      <div class="nv-num flex items-center gap-1.5">
        <span class="font-semibold text-nv-on-dark">{eur(e.new_market_value)}</span>
        {#if mvDelta !== 0}
          <span class={mvDelta > 0 ? "text-nv-accent-green-pale" : "text-red-400"}>
            ({eurSigned(mvDelta)})
          </span>
        {/if}
      </div>
    </div>
  </div>
{/snippet}

<Dialog open onInteractOutside={keepDialogOpenForCardOverlays} onOpenChange={(d) => !d.open && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-full w-full max-w-5xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark"
        data-testid="development-report-modal">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

        <header class="border-b border-white/15 bg-[#111111] p-4 md:p-5">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
              <p class="text-[11px] font-bold uppercase tracking-wider text-nv-primary">
                Dynamische Spielerentwicklung
              </p>
              <Dialog.Title class="mt-0.5 text-xl font-bold tracking-tight text-nv-on-dark md:text-2xl">
                {#if report}
                  Werte-Update · {report.phase_label} ({report.season_label})
                {:else}
                  Werte-Entwicklung
                {/if}
              </Dialog.Title>
              <Dialog.Description class="mt-1 text-xs text-nv-ash">
                Leistungs-, Spielpraxis- und altersbasierte Anpassung der EA-FC-27-Attribute, Gesamtstärken &amp; Marktwerte.
              </Dialog.Description>
            </div>
            <Dialog.CloseTrigger
              class="nv-btn-neutral size-11 shrink-0 p-0 text-lg"
              aria-label="Schließen">
              <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
              </svg>
            </Dialog.CloseTrigger>
          </div>

          {#if report}
            <div class="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-white/10 pt-3">
              <div class="nv-num flex flex-wrap items-center gap-2 text-xs">
                <span class="nv-badge border border-nv-primary/50 bg-nv-primary/15 text-nv-accent-green-pale">
                  ↑ {activeCounts.improved} Aufwertungen
                </span>
                <span class="nv-badge border border-nv-error/60 bg-nv-error/15 text-red-400">
                  ↓ {activeCounts.declined} Abwertungen
                </span>
                <span class="nv-badge border border-white/15 bg-black/50 text-nv-ash">
                  = {activeCounts.unchanged} unverändert
                </span>
              </div>

              {#if report.by_league.length > 1}
                <select
                  class="nv-field min-h-9 py-1.5 text-xs"
                  bind:value={selectedLeague}
                  aria-label="Liga filtern">
                  <option value="all">Alle Ligen ({report.by_league.length})</option>
                  {#each report.by_league as lg (lg.league_id)}
                    <option value={lg.league_id}>
                      {lg.league_name} (+{lg.improved_count} / −{lg.declined_count})
                    </option>
                  {/each}
                </select>
              {/if}
            </div>
          {/if}
        </header>

        <div class="scroll-y flex-1 p-4 md:p-5">
          {#if error}
            <p class="rounded-[2px] border border-nv-error bg-nv-error/15 p-4 text-sm font-bold text-nv-on-dark">
              {error}
            </p>
          {:else if loading}
            <p class="py-8 text-center text-sm text-nv-ash">Lade Entwicklungsbericht …</p>
          {:else if !report}
            <div class="nv-subpanel p-6 text-center">
              <p class="text-sm font-bold text-nv-on-dark">Noch kein Werte-Update in dieser Saison</p>
              <p class="mx-auto mt-1.5 max-w-md text-xs text-nv-ash">
                Spielerwerte werden zweimal pro Saison automatisch aktualisiert: einmal zur Winterpause (Jahreswechsel)
                und einmal beim Saisonabschluss.
              </p>
            </div>
          {:else}
            <div class="grid grid-cols-1 gap-5 lg:grid-cols-2">
              <section class="min-w-0 space-y-2.5" aria-label="Top-Aufsteiger">
                <div class="flex items-center justify-between gap-2 border-b border-white/12 pb-2">
                  <h3 class="text-sm font-bold uppercase tracking-wider text-nv-primary">
                    Top-Aufsteiger
                  </h3>
                  <span class="nv-badge nv-num border border-nv-primary/40 bg-nv-primary/10 text-nv-primary">
                    {risers.length}
                  </span>
                </div>
                {#if risers.length > 0}
                  <div class="space-y-2">
                    {#each risers as entry (entry.player_id)}
                      {@render entryRow(entry, true)}
                    {/each}
                  </div>
                {:else}
                  <p class="nv-subpanel p-4 text-xs text-nv-ash">Keine Aufwertungen in dieser Auswahl.</p>
                {/if}
              </section>

              <section class="min-w-0 space-y-2.5" aria-label="Größte Absteiger">
                <div class="flex items-center justify-between gap-2 border-b border-white/12 pb-2">
                  <h3 class="text-sm font-bold uppercase tracking-wider text-red-400">
                    Größte Absteiger
                  </h3>
                  <span class="nv-badge nv-num border border-nv-error/50 bg-nv-error/15 text-red-400">
                    {fallers.length}
                  </span>
                </div>
                {#if fallers.length > 0}
                  <div class="space-y-2">
                    {#each fallers as entry (entry.player_id)}
                      {@render entryRow(entry, false)}
                    {/each}
                  </div>
                {:else}
                  <p class="nv-subpanel p-4 text-xs text-nv-ash">Keine Abwertungen in dieser Auswahl.</p>
                {/if}
              </section>
            </div>
          {/if}
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
