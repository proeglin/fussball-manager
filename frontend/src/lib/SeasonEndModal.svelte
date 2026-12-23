<script lang="ts">
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import { keepDialogOpenForCardOverlays } from "./cardAssets";
  import { eur } from "./format";
  import { sortCups } from "./competitionMeta";
  import CompLogo from "./CompLogo.svelte";
  import Logo from "./Logo.svelte";
  import TrophyLogo from "./TrophyLogo.svelte";
  import { api, type AdvanceSeasonResult, type Overview, type SeasonSummary } from "./api";

  let {
    overview,
    onclose,
    onadvanced,
    onopendevelopment,
  }: {
    overview: Overview;
    onclose: () => void;
    onadvanced: (result: AdvanceSeasonResult) => void;
    onopendevelopment?: () => void;
  } = $props();

  let summary = $state<SeasonSummary | null>(null);
  let loading = $state(true);
  let advancing = $state(false);
  let error = $state("");

  async function loadSummary() {
    loading = true;
    error = "";
    try {
      summary = await api.seasonSummary();
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  const sortedSummaryCups = $derived(
    summary
      ? sortCups(
          summary.cups,
          (c) => c.competition_id,
          (c) => c.competition_name,
        )
      : [],
  );

  loadSummary();

  async function handleAdvance() {
    if (advancing) return;
    advancing = true;
    error = "";
    try {
      const res = await api.advanceSeason();
      onadvanced(res);
    } catch (e) {
      error = String(e);
      advancing = false;
    }
  }
</script>

<Dialog open onInteractOutside={keepDialogOpenForCardOverlays} onOpenChange={(d) => !d.open && !advancing && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-full w-full max-w-4xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

        <header class="border-b border-white/15 bg-[#111111] p-4 md:p-5">
          <div class="flex items-start justify-between gap-3">
            <div>
              <p class="text-[11px] font-bold uppercase tracking-wider text-nv-primary">
                Saisonabschluss
              </p>
              <Dialog.Title class="mt-0.5 text-xl font-bold tracking-tight text-nv-on-dark md:text-2xl">
                Saison {summary?.season_label ?? overview.season_label} abgeschlossen
              </Dialog.Title>
              <Dialog.Description class="mt-1 text-xs text-nv-ash">
                Meister, Pokalsieger, Auf- &amp; Abstieg und Übergang in die Saison {overview.next_season_label}
              </Dialog.Description>
            </div>
            <Dialog.CloseTrigger
              class="nv-btn-neutral size-11 shrink-0 p-0 text-lg"
              aria-label="Schließen"
              disabled={advancing}>
              <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
              </svg>
            </Dialog.CloseTrigger>
          </div>
        </header>

        <div class="scroll-y flex-1 space-y-6 p-4 md:p-5">
          {#if error}
            <p class="rounded-[2px] border border-nv-error bg-nv-error/15 p-4 text-sm font-bold text-nv-on-dark">
              {error}
            </p>
          {/if}

          {#if loading}
            <p class="py-8 text-center text-sm text-nv-ash">Lade Saisonabschluss …</p>
          {:else if summary}
            <!-- Meister & Torschützenkönige -->
            {#if summary.leagues.length > 0}
              <section class="space-y-3">
                <div class="flex items-center justify-between gap-2 border-b border-white/12 pb-2">
                  <h3 class="text-base font-bold text-nv-on-dark">Meister &amp; Torschützenkönige</h3>
                  <span class="nv-badge nv-num border border-white/15 bg-[#111111] text-nv-ash">
                    {summary.leagues.length} {summary.leagues.length === 1 ? "Liga" : "Ligen"}
                  </span>
                </div>

                <div class="grid gap-3 md:grid-cols-2">
                  {#each summary.leagues as lg (lg.league_id)}
                    <div class="nv-subpanel flex flex-col justify-between gap-3 p-3.5">
                      <div class="flex items-center justify-between gap-2 border-b border-white/10 pb-2">
                        <div class="flex min-w-0 items-center gap-2">
                          <CompLogo id={lg.league_id} size={22} framed />
                          <span class="truncate text-sm font-bold text-nv-on-dark">{lg.league_name}</span>
                        </div>
                        <span class="text-xs text-nv-ash">{lg.country}</span>
                      </div>

                      <div class="flex items-center justify-between gap-2">
                        <div class="flex min-w-0 items-center gap-2.5">
                          <Logo name={lg.champion.club_name} size={28} />
                          <div class="min-w-0">
                            <p class="text-[11px] font-bold uppercase tracking-wider text-nv-primary">Meister</p>
                            <p class="truncate text-sm font-bold text-nv-on-dark">{lg.champion.club_name}</p>
                          </div>
                        </div>
                        <div class="flex shrink-0 items-center gap-2">
                          <TrophyLogo id={lg.league_id} size={30} title={`${lg.league_name} Trophäe`} />
                          <span class="nv-badge nv-num bg-nv-primary text-nv-on-primary">
                            {lg.champion_points} Pkt
                          </span>
                        </div>
                      </div>

                      {#if lg.top_scorer}
                        <div class="flex items-center justify-between gap-2 border-t border-white/10 pt-2 text-xs">
                          <div class="min-w-0">
                            <span class="text-nv-ash">Torschützenkönig: </span>
                            <span class="font-bold text-nv-on-dark">{lg.top_scorer.player_name}</span>
                            <span class="text-nv-ash"> ({lg.top_scorer.club_name})</span>
                          </div>
                          <span class="nv-num shrink-0 font-bold text-nv-primary">
                            {lg.top_scorer.goals} Tore
                          </span>
                        </div>
                      {/if}

                      {#if lg.champion_season_bonus && lg.champion_season_bonus > 0}
                        <div class="flex items-center justify-between gap-2 border-t border-white/10 pt-2 text-xs">
                          <span class="text-nv-ash">TV- &amp; Meisterprämie</span>
                          <span class="nv-num shrink-0 font-bold text-nv-accent-green-pale">
                            +{eur(lg.champion_season_bonus)}
                          </span>
                        </div>
                      {/if}
                    </div>
                  {/each}
                </div>
              </section>
            {/if}

            <!-- Pokalsieger -->
            {#if summary.cups.length > 0}
              <section class="space-y-3">
                <div class="flex items-center justify-between gap-2 border-b border-white/12 pb-2">
                  <h3 class="text-base font-bold text-nv-on-dark">Pokalsieger</h3>
                  <span class="nv-badge nv-num border border-white/15 bg-[#111111] text-nv-ash">
                    {summary.cups.length} {summary.cups.length === 1 ? "Pokal" : "Pokale"}
                  </span>
                </div>

                <div class="grid gap-3 md:grid-cols-2">
                  {#each sortedSummaryCups as cup (cup.competition_id)}
                    <div class="nv-subpanel space-y-2.5 p-3.5">
                      <div class="flex items-center justify-between gap-2 border-b border-white/10 pb-2">
                        <div class="flex min-w-0 items-center gap-2">
                          <CompLogo id={cup.competition_id} size={22} framed />
                          <span class="truncate text-sm font-bold text-nv-on-dark">{cup.competition_name}</span>
                        </div>
                        <span class="nv-badge nv-num bg-nv-primary text-nv-on-primary">
                          {cup.final_score}
                        </span>
                      </div>
                      <div class="flex items-center justify-between gap-2.5">
                        <div class="flex min-w-0 items-center gap-2.5">
                          <Logo name={cup.winner.club_name} size={26} />
                          <div class="min-w-0">
                            <p class="truncate text-sm font-bold text-nv-on-dark">{cup.winner.club_name}</p>
                            {#if cup.runner_up}
                              <p class="truncate text-xs text-nv-ash">Finale vs. {cup.runner_up.club_name}</p>
                            {/if}
                          </div>
                        </div>
                        <TrophyLogo id={cup.competition_id} size={30} title={`${cup.competition_name} Pokal`} />
                      </div>
                    </div>
                  {/each}
                </div>
              </section>
            {/if}

            <!-- Auf- & Abstieg -->
            {#if summary.promotion_relegation.length > 0}
              <section class="space-y-3">
                <div class="flex items-center justify-between gap-2 border-b border-white/12 pb-2">
                  <h3 class="text-base font-bold text-nv-on-dark">Auf- &amp; Abstieg</h3>
                  <span class="text-xs text-nv-ash">Wechsel zur Saison {overview.next_season_label}</span>
                </div>

                <div class="space-y-3">
                  {#each summary.promotion_relegation as pr (pr.country)}
                    <div class="nv-subpanel p-3.5">
                      <div class="mb-2.5 flex flex-wrap items-center justify-between gap-2 border-b border-white/10 pb-2">
                        <span class="text-sm font-bold text-nv-on-dark">{pr.country}</span>
                        <span class="text-xs text-nv-ash">{pr.upper_league_name} ↔ {pr.lower_league_name}</span>
                      </div>
                      <div class="grid gap-3 sm:grid-cols-2">
                        <div class="space-y-1.5">
                          <span class="nv-badge bg-nv-primary text-nv-on-primary">
                            ↑ Aufstieg in {pr.upper_league_name}
                          </span>
                          <ul class="space-y-1.5 pt-1">
                            {#each pr.promoted as club (club.club_id)}
                              <li class="flex items-center gap-2 text-sm font-semibold text-nv-on-dark">
                                <Logo name={club.club_name} size={20} />
                                <span class="truncate">{club.club_name}</span>
                              </li>
                            {/each}
                          </ul>
                        </div>
                        <div class="space-y-1.5">
                          <span class="nv-badge bg-nv-error text-nv-on-dark">
                            ↓ Abstieg in {pr.lower_league_name}
                          </span>
                          <ul class="space-y-1.5 pt-1">
                            {#each pr.relegated as club (club.club_id)}
                              <li class="flex items-center gap-2 text-sm font-semibold text-nv-on-dark">
                                <Logo name={club.club_name} size={20} />
                                <span class="truncate">{club.club_name}</span>
                              </li>
                            {/each}
                          </ul>
                        </div>
                      </div>
                      {#if pr.playoff_note}
                        <div class="mt-3 flex items-center gap-2 rounded-[2px] border border-nv-warning-bright/45 bg-nv-warning-bright/10 px-3 py-2 text-xs text-nv-on-dark">
                          <span class="nv-badge shrink-0 bg-nv-warning-bright text-nv-ink">Entscheidung</span>
                          <span class="nv-num font-semibold">{pr.playoff_note}</span>
                        </div>
                      {/if}
                    </div>
                  {/each}
                </div>
              </section>
            {/if}

            <!-- Übergangs-Info -->
            <section class="rounded-[2px] border border-nv-primary/35 bg-nv-primary/10 p-3.5 text-xs text-nv-on-dark-mute">
              <p class="font-bold text-nv-on-dark">Was beim Wechsel in die Saison {overview.next_season_label} passiert:</p>
              <ul class="mt-1.5 list-disc space-y-0.5 pl-4">
                <li>Alle Spieler altern um +1 Jahr mit realistischer Stärke- &amp; Marktwert-Entwicklung.</li>
                <li>Karriereenden älterer Spieler werden durch 17–19-jährige Nachwuchsspieler ersetzt.</li>
                <li>Transfers, Kader &amp; Budgets bleiben erhalten (inkl. gestaffelter TV-, Tabellenplatz-, Meister-, Pokal- &amp; Aufstiegsprämien).</li>
                <li>Alle Ligen erhalten einen neuen Hin- &amp; Rückrunden-Spielplan; Pokale &amp; CL starten neu.</li>
              </ul>
            </section>
          {/if}
        </div>

        <footer class="flex flex-wrap items-center justify-end gap-3 border-t border-white/15 bg-[#111111] p-4">
          {#if onopendevelopment && overview.last_development_report}
            <button
              type="button"
              class="nv-btn-outline mr-auto text-xs"
              onclick={onopendevelopment}
              disabled={advancing}>
              Werte-Entwicklung ({overview.last_development_report.phase_label})
            </button>
          {/if}
          <button
            type="button"
            class="nv-btn-neutral"
            onclick={onclose}
            disabled={advancing}>
            Schließen
          </button>
          <button
            type="button"
            class="nv-btn-primary nv-num flex-1 sm:flex-none"
            onclick={handleAdvance}
            disabled={loading || advancing || !summary}>
            {advancing ? "Starte neue Saison …" : `Nächste Saison ${overview.next_season_label} starten`}
          </button>
        </footer>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
