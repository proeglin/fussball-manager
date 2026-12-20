<script lang="ts">
  import ClubKit from "./ClubKit.svelte";
  import Logo from "./Logo.svelte";
  import PlayerAvatar from "./PlayerAvatar.svelte";
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import { api, type MatchReportEvent, type MatchReportLineup, type MatchReportView } from "./api";
  import { positionBadgeClass } from "./positions";

  let { matchId, onclose }: { matchId: number; onclose: () => void } = $props();

  let report = $state<MatchReportView | null>(null);
  let error = $state("");

  $effect(() => {
    const id = matchId;
    report = null;
    error = "";
    api
      .matchReport(id)
      .then((r) => (report = r))
      .catch((e) => (error = String(e)));
  });

  function share(home: number, away: number): [number, number] {
    const total = home + away;
    if (total <= 0) return [50, 50];
    const h = Math.round((home / total) * 100);
    return [h, 100 - h];
  }

  function formatDate(d?: string | null): string {
    if (!d) return "";
    const parts = d.split("-");
    return parts.length === 3 ? `${parts[2]}.${parts[1]}.${parts[0]}` : d;
  }

  function winnerName(r: MatchReportView): string | null {
    if (!r.winner_id) return null;
    return r.winner_id === r.home_id ? r.home_name : r.away_name;
  }
</script>

{#snippet eventIcon(kind: MatchReportEvent["type"])}
  {#if kind === "goal"}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <circle cx="10" cy="10" r="7.5" />
      <polygon points="10,6 13.5,8.5 12.2,12.5 7.8,12.5 6.5,8.5" fill="currentColor" stroke="none" />
    </svg>
  {:else if kind === "yellow_card"}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0" aria-hidden="true">
      <rect x="5" y="2.5" width="10" height="15" rx="1" fill="#ef9100" />
    </svg>
  {:else if kind === "red_card"}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0" aria-hidden="true">
      <rect x="5" y="2.5" width="10" height="15" rx="1" fill="#e52020" />
    </svg>
  {:else if kind === "substitution"}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-ash" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <path d="M4 7h11m0 0l-3-3m3 3l-3 3M16 13H5m0 0l3-3m-3 3l3 3" stroke-linecap="square" />
    </svg>
  {:else if kind === "injury"}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-warning-bright" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
      <path d="M10 4v12M4 10h12" stroke-linecap="square" />
    </svg>
  {:else}
    <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-ash" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
      <rect x="3" y="3" width="14" height="14" rx="1" />
      <path d="M7 7l6 6M13 7l-6 6" stroke-linecap="square" />
    </svg>
  {/if}
{/snippet}

{#snippet lineupCard(clubName: string, lineup: MatchReportLineup)}
  <div class="nv-subpanel overflow-hidden">
    <div class="flex flex-wrap items-center justify-between gap-2 border-b border-white/10 bg-[#141414] px-3 py-2">
      <div class="flex min-w-0 items-center gap-2">
        <Logo name={clubName} size={18} />
        <span class="truncate text-xs font-bold text-nv-on-dark">{clubName}</span>
      </div>
      <div class="flex items-center gap-1.5">
        <span class="nv-badge bg-nv-primary text-nv-on-primary">{lineup.formation}</span>
        <span class="nv-badge nv-num border border-white/15 bg-black text-nv-ash" title="Gesamtrating Startelf">
          Ø {lineup.ratings.overall.toFixed(1)}
        </span>
      </div>
    </div>
    <ul class="divide-y divide-white/8">
      {#each lineup.starters as st (st.player_id)}
        <li class="flex items-center gap-2 px-3 py-1.5 text-xs">
          <span class="nv-num w-11 shrink-0 font-bold text-nv-ash">{st.slot_label}</span>
          <PlayerAvatar apiId={st.api_id} name={st.name} size={20} />
          <span class="min-w-0 flex-1 truncate font-semibold text-nv-on-dark">{st.name}</span>
          {#if st.fit === "out_of_position"}
            <span class="text-[10px] font-bold text-[#ff8a8a]" title="Fremdposition">Fremdpos.</span>
          {/if}
          <span class="nv-badge shrink-0 text-[10px] {positionBadgeClass(st.position)}">{st.position}</span>
          <span class="nv-num w-6 shrink-0 text-right font-bold text-nv-primary">{st.overall}</span>
        </li>
      {/each}
    </ul>
  </div>
{/snippet}

{#snippet statBar(label: string, homeText: string, awayText: string, homePct: number, awayPct: number, homeBarClass: string, awayBarClass: string, muted: boolean)}
  <div class="space-y-1.5">
    <div class="grid grid-cols-[1fr_auto_1fr] items-baseline gap-2 text-sm">
      <span class="nv-num text-left font-bold text-nv-on-dark">{homeText}</span>
      <span class="text-center text-xs font-bold uppercase tracking-wider text-nv-ash">{label}</span>
      <span class="nv-num text-right font-bold text-nv-on-dark">{awayText}</span>
    </div>
    <div class="flex h-2 w-full gap-0.5 overflow-hidden rounded-[1px] bg-black">
      {#if muted}
        <div class="h-full w-1/2 bg-white/10"></div>
        <div class="h-full w-1/2 bg-white/10"></div>
      {:else}
        <div class="h-full transition-all {homeBarClass}" style="width: {homePct}%"></div>
        <div class="h-full transition-all {awayBarClass}" style="width: {awayPct}%"></div>
      {/if}
    </div>
  </div>
{/snippet}

<Dialog open onOpenChange={(d) => !d.open && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-[92dvh] w-full max-w-3xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

        <header class="border-b border-white/15 bg-[#111111] p-4 md:px-5">
          <div class="flex items-start justify-between gap-3">
            <div class="min-w-0">
              <Dialog.Title class="text-base font-bold uppercase tracking-wider text-nv-primary md:text-lg">
                Spielbericht
              </Dialog.Title>
              {#if report}
                <Dialog.Description class="nv-num mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-nv-ash">
                  <span class="font-bold text-nv-on-dark">{report.competition_name}</span>
                  <span>·</span>
                  <span>{report.round_name ?? `${report.matchday}. Spieltag`}</span>
                  {#if report.date}
                    <span>·</span>
                    <span>{formatDate(report.date)}</span>
                  {/if}
                  <span
                    class="nv-badge ml-1 {report.manual
                      ? 'bg-nv-primary text-nv-on-primary'
                      : 'border border-white/15 bg-black text-nv-ash'}">
                    {report.manual ? "Live-Ticker" : "Simuliert"}
                  </span>
                </Dialog.Description>
              {/if}
            </div>
            <Dialog.CloseTrigger class="nv-btn-neutral size-11 shrink-0 p-0 text-lg" aria-label="Schließen">
              <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
              </svg>
            </Dialog.CloseTrigger>
          </div>

          {#if report}
            <div class="nv-subpanel mt-4 grid grid-cols-[1fr_auto_1fr] items-center gap-2.5 p-3.5 md:gap-3 md:p-4">
              <div class="flex min-w-0 items-center justify-end gap-2 text-right md:gap-2.5">
                <ClubKit clubName={report.home_name} variant="home" size={34} class="hidden sm:inline-block" />
                <span class="truncate text-sm font-bold text-nv-on-dark md:text-base">{report.home_name}</span>
                <Logo name={report.home_name} size={34} />
              </div>
              <div class="flex flex-col items-center">
                <span class="nv-badge nv-num bg-nv-primary px-4 py-1.5 text-2xl font-bold text-nv-on-primary md:text-3xl">
                  {report.home_goals}:{report.away_goals}
                </span>
                {#if report.knockout && report.home_goals === report.away_goals && winnerName(report)}
                  <span class="mt-1 text-[11px] font-bold text-nv-warning-bright">
                    Weiter: {winnerName(report)}
                  </span>
                {/if}
              </div>
              <div class="flex min-w-0 items-center justify-start gap-2 text-left md:gap-2.5">
                <Logo name={report.away_name} size={34} />
                <span class="truncate text-sm font-bold text-nv-on-dark md:text-base">{report.away_name}</span>
                <ClubKit clubName={report.away_name} variant="away" size={34} class="hidden sm:inline-block" />
              </div>
            </div>
          {/if}
        </header>

        <div class="scroll-y flex-1 space-y-5 p-4 md:p-5">
          {#if error}
            <p class="rounded-[2px] border border-nv-error bg-nv-error/15 p-4 font-bold text-nv-on-dark">{error}</p>
          {:else if !report}
            <p class="text-sm text-nv-ash">Lade Spielbericht …</p>
          {:else}
            {#if report.stats}
              {@const st = report.stats}
              {@const [chH, chA] = share(st.home_chances, st.away_chances)}
              {@const totalDuels = st.home_duels_won + st.away_duels_won}
              {@const [duelH, duelA] = share(st.home_duels_won, st.away_duels_won)}
              {@const [ycH, ycA] = share(st.home_yellow_cards, st.away_yellow_cards)}
              {@const [rcH, rcA] = share(st.home_red_cards, st.away_red_cards)}
              <section>
                <div class="mb-2.5 flex items-center justify-between gap-2">
                  <h3 class="text-xs font-bold uppercase tracking-wider text-nv-ash">Spielstatistik</h3>
                  <div class="flex items-center gap-3 text-[11px] text-nv-ash">
                    <span class="inline-flex items-center gap-1.5">
                      <span class="inline-block size-2 bg-nv-primary"></span> Heim
                    </span>
                    <span class="inline-flex items-center gap-1.5">
                      <span class="inline-block size-2 bg-nv-ash"></span> Gast
                    </span>
                  </div>
                </div>
                <div class="nv-subpanel space-y-4 p-4">
                  {@render statBar(
                    "Torchancen",
                    String(st.home_chances),
                    String(st.away_chances),
                    chH,
                    chA,
                    "bg-nv-primary",
                    "bg-nv-ash",
                    st.home_chances === 0 && st.away_chances === 0,
                  )}
                  {@render statBar(
                    "Zweikampfquote",
                    `${duelH}% (${st.home_duels_won}/${totalDuels})`,
                    `(${st.away_duels_won}/${totalDuels}) ${duelA}%`,
                    duelH,
                    duelA,
                    "bg-nv-primary",
                    "bg-nv-ash",
                    totalDuels === 0,
                  )}
                  {@render statBar(
                    "Gelbe Karten",
                    String(st.home_yellow_cards),
                    String(st.away_yellow_cards),
                    ycH,
                    ycA,
                    "bg-nv-warning-bright",
                    "bg-nv-warning-bright/55",
                    st.home_yellow_cards === 0 && st.away_yellow_cards === 0,
                  )}
                  {@render statBar(
                    "Rote Karten",
                    String(st.home_red_cards),
                    String(st.away_red_cards),
                    rcH,
                    rcA,
                    "bg-nv-error",
                    "bg-nv-error/55",
                    st.home_red_cards === 0 && st.away_red_cards === 0,
                  )}
                </div>
              </section>
            {:else}
              <div class="nv-subpanel p-3.5 text-xs text-nv-ash">
                {#if report.manual}
                  Manuell per Live-Ticker erfasst – detaillierte Spielstatistiken (Torchancen, Zweikämpfe) werden nur für automatisch simulierte Spiele berechnet.
                {:else}
                  Für dieses Spiel liegen keine erweiterten Spielstatistiken vor.
                {/if}
              </div>
            {/if}

            {#if report.home_lineup || report.away_lineup}
              <section>
                <div class="mb-2.5 flex items-center gap-2">
                  <h3 class="text-xs font-bold uppercase tracking-wider text-nv-ash">Startaufstellungen</h3>
                </div>
                <div class="grid gap-3 md:grid-cols-2">
                  {#if report.home_lineup}
                    {@render lineupCard(report.home_name, report.home_lineup)}
                  {/if}
                  {#if report.away_lineup}
                    {@render lineupCard(report.away_name, report.away_lineup)}
                  {/if}
                </div>
              </section>
            {/if}

            <section>
              <div class="mb-2.5 flex items-center gap-2">
                <h3 class="text-xs font-bold uppercase tracking-wider text-nv-ash">Ereignis-Chronologie</h3>
                <span class="nv-badge border border-white/15 bg-[#111111] text-nv-ash">{report.events.length}</span>
              </div>
              <div class="nv-subpanel overflow-hidden">
                {#if report.events.length === 0}
                  <p class="p-4 text-sm text-nv-ash">Keine besonderen Ereignisse protokolliert.</p>
                {:else}
                  <ul class="divide-y divide-white/10">
                    {#each report.events as e}
                      {@const isHome = e.club_id === report.home_id}
                      <li class="flex flex-wrap items-center gap-x-3 gap-y-1.5 px-3.5 py-2.5 text-sm">
                        <span class="nv-badge nv-num w-11 shrink-0 border border-white/15 bg-black text-nv-primary">
                          {e.minute}'
                        </span>
                        {@render eventIcon(e.type)}
                        <div class="min-w-0 flex-1">
                          {#if e.type === "goal"}
                            <span class="font-bold text-nv-on-dark">{e.scorer_name ?? `#${e.scorer}`}</span>
                            {#if e.own_goal}
                              <span class="nv-badge ml-1.5 border border-nv-error/50 bg-nv-error/15 text-nv-on-dark">
                                Eigentor
                              </span>
                            {:else if e.penalty}
                              <span class="nv-badge ml-1.5 border border-nv-primary/50 bg-nv-primary/15 text-nv-primary">
                                Elfmeter
                              </span>
                            {/if}
                            {#if e.assist_name}
                              <span class="ml-1.5 text-xs text-nv-ash">Vorlage: {e.assist_name}</span>
                            {/if}
                          {:else if e.type === "yellow_card"}
                            <span class="text-nv-on-dark">
                              Gelbe Karte · <strong class="font-bold">{e.player_name ?? `#${e.player}`}</strong>
                            </span>
                          {:else if e.type === "red_card"}
                            <span class="text-nv-on-dark">
                              Rote Karte · <strong class="font-bold text-nv-error">{e.player_name ?? `#${e.player}`}</strong>
                            </span>
                          {:else if e.type === "substitution"}
                            <span class="text-nv-on-dark">
                              Wechsel: {e.player_out_name ?? `#${e.player_out}`} → <strong>{e.player_in_name ?? `#${e.player_in}`}</strong>
                            </span>
                          {:else if e.type === "injury"}
                            <span class="text-nv-on-dark">
                              Verletzung · <strong class="font-bold text-nv-warning-bright">{e.player_name ?? `#${e.player}`}</strong>
                            </span>
                            {#if e.injury_kind || e.matches_out}
                              <span class="nv-badge ml-1.5 border border-nv-warning-bright/50 bg-nv-warning-bright/15 text-[11px] text-nv-warning-bright">
                                {e.injury_kind ?? "Ausfall"}{e.matches_out ? ` · ${e.matches_out} Sp.` : ""}
                              </span>
                            {/if}
                          {:else}
                            <span class="text-nv-on-dark">
                              Elfmeter verschossen · <strong>{e.player_name ?? `#${e.player}`}</strong>
                            </span>
                          {/if}
                        </div>
                        <span
                          class="inline-flex shrink-0 items-center gap-1.5 rounded-[2px] border px-2 py-0.5 text-xs font-semibold {isHome
                            ? 'border-nv-primary/40 bg-nv-primary/10 text-nv-on-dark'
                            : 'border-white/15 bg-[#181818] text-nv-ash'}">
                          <Logo name={e.club_name} size={14} />
                          <span class="max-w-36 truncate">{e.club_name}</span>
                        </span>
                      </li>
                    {/each}
                  </ul>
                {/if}
              </div>
            </section>
          {/if}
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
