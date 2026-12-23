<script lang="ts">
  import {
    api,
    type DevelopmentReport,
    type DevelopmentReportMeta,
    type MatchView,
    type Overview,
    type TransferRecord,
  } from "../lib/api";
  import { eur, formatDateDMY } from "../lib/format";

  let {
    overview,
    developmentBanner = null,
    rolloverNotice = "",
    onGoMatchday,
    onOpenDevelopment,
    onOpenSeasonEnd,
  }: {
    overview: Overview;
    developmentBanner?: DevelopmentReportMeta | null;
    rolloverNotice?: string;
    onGoMatchday: () => void;
    onOpenDevelopment: () => void;
    onOpenSeasonEnd: () => void;
  } = $props();

  let upcomingMatches = $state<MatchView[]>([]);
  let recentTransfers = $state<TransferRecord[]>([]);
  let devReport = $state<DevelopmentReport | null>(null);
  let recentResults = $state<MatchView[]>([]);

  const isSeasonOver = $derived(overview.season_finished || overview.season_over);
  const progressPct = $derived(
    overview.max_matchday > 0
      ? Math.min(100, Math.round((overview.current_matchday / overview.max_matchday) * 100))
      : 0,
  );

  const clubNameMap = $derived.by(() => {
    const map = new Map<number, string>();
    for (const l of overview.leagues) {
      for (const c of l.clubs) map.set(c.id, c.name);
    }
    for (const c of overview.external_clubs) {
      map.set(c.id, c.name);
    }
    return map;
  });

  const compName = (id: string) =>
    overview.leagues.find((l) => l.id === id)?.name ??
    overview.competitions.find((c) => c.id === id)?.name ??
    overview.postseason?.find((p) => p.id === id)?.name ??
    id;

  const openMatches = $derived(upcomingMatches.filter((m) => m.status === "scheduled"));
  const topFixture = $derived(openMatches[0] ?? upcomingMatches[0] ?? null);

  const nextCupStep = $derived.by(() => {
    const idx = Math.max(0, overview.current_matchday - 1);
    for (let i = idx; i < overview.calendar.length; i += 1) {
      const st = overview.calendar[i];
      if (!st) continue;
      if (st.league_day == null) {
        return { stepNum: i + 1, label: st.label, date: st.date };
      }
    }
    return null;
  });

  const phaseLabel = $derived.by(() => {
    if (isSeasonOver) return "Saisonende";
    if (overview.winter_update_done) return "Rückrunde";
    if (
      overview.winter_trigger_step &&
      overview.current_matchday >= overview.winter_trigger_step - 1
    ) {
      return "Winterpause";
    }
    return "Hinrunde";
  });

  $effect(() => {
    const md = overview.current_matchday;
    const yr = overview.season_year;
    const primaryLeagueId = overview.leagues[0]?.id ?? "";
    const hasDev = Boolean(overview.last_development_report);

    Promise.allSettled([
      api.matchday(undefined, md),
      api.transfers(),
      hasDev ? api.developmentReport() : Promise.resolve(null),
      primaryLeagueId ? api.lastResults(primaryLeagueId) : Promise.resolve([]),
    ]).then(([mRes, tRes, dRes, rRes]) => {
      if (overview.current_matchday !== md || overview.season_year !== yr) return;
      upcomingMatches = mRes.status === "fulfilled" ? mRes.value : [];
      recentTransfers = tRes.status === "fulfilled" ? tRes.value.slice(-5).reverse() : [];
      devReport = dRes.status === "fulfilled" ? dRes.value : null;
      recentResults = rRes.status === "fulfilled" ? rRes.value : [];
    });
  });

  interface NewsItem {
    tag: string;
    title: string;
    text: string;
  }

  const newsItems = $derived.by((): NewsItem[] => {
    const items: NewsItem[] = [];

    if (rolloverNotice) {
      items.push({
        tag: "Saison",
        title: "Saisonwechsel:",
        text: rolloverNotice,
      });
    }

    if (devReport) {
      const topUp = devReport.top_risers
        .slice(0, 2)
        .map((p) => `${p.player_name} (+${p.delta} → ${p.new_overall})`)
        .join(" & ");
      const topDown = devReport.top_fallers
        .slice(0, 1)
        .map((p) => `${p.player_name} (${p.delta})`)
        .join("");
      items.push({
        tag: "Werte",
        title: `${devReport.phase_label}:`,
        text:
          topUp || topDown
            ? `${topUp}${topUp && topDown ? ", " : ""}${topDown ? `${topDown} fällt.` : "steigen."}`
            : `${devReport.improved_count} Aufwertungen, ${devReport.declined_count} Abwertungen.`,
      });
    }

    for (const tr of recentTransfers.slice(0, 3)) {
      const toName = clubNameMap.get(tr.to_club) ?? `Klub #${tr.to_club}`;
      const feeStr = tr.fee === 0 ? "ablösefrei" : `für ${eur(tr.fee)}`;
      items.push({
        tag: "Deal",
        title: "Transfer:",
        text: `${tr.player_name} wechselt ${feeStr} zu ${toName} (ST ${tr.matchday}).`,
      });
    }

    if (recentResults.length > 0) {
      const topScored = [...recentResults].sort(
        (a, b) => b.home_goals + b.away_goals - (a.home_goals + a.away_goals),
      )[0];
      if (topScored) {
        items.push({
          tag: "Ergebnis",
          title: `${compName(topScored.league_id)}:`,
          text: `${topScored.home_name} ${topScored.home_goals}:${topScored.away_goals} ${topScored.away_name} im Fokus des letzten Spieltags.`,
        });
      }
    }

    const cupMatch = openMatches.find((m) => m.knockout || overview.competitions.some((c) => c.id === m.league_id));
    if (cupMatch) {
      items.push({
        tag: "Pokal",
        title: `${compName(cupMatch.league_id)}${cupMatch.round_name ? ` (${cupMatch.round_name})` : ""}:`,
        text: `${cupMatch.home_name} trifft auf ${cupMatch.away_name}.`,
      });
    } else if (nextCupStep) {
      items.push({
        tag: "Termin",
        title: "Nächster Pokaltermin:",
        text: `${nextCupStep.label}${nextCupStep.date ? ` am ${formatDateDMY(nextCupStep.date)}` : ` (Schritt ${nextCupStep.stepNum})`}.`,
      });
    }

    if (items.length < 3) {
      items.push({
        tag: "Start",
        title: `Saison ${overview.season_label}:`,
        text: `${overview.leagues.length} Ligen und ${overview.competitions.length} Pokale aktiv im Spielplan.`,
      });
      if (topFixture) {
        items.push({
          tag: "Topspiel",
          title: `${compName(topFixture.league_id)}:`,
          text: `${topFixture.home_name} vs. ${topFixture.away_name} steht als Highlight an.`,
        });
      }
      items.push({
        tag: "Markt",
        title: "Transfermarkt:",
        text: "Kader-Verstärkungen und ablösefreie Spieler sind im Tab „Transfer“ verfügbar.",
      });
    }

    return items;
  });

  const devBadgeMeta = $derived(developmentBanner ?? overview.last_development_report ?? null);

  const heroTitle = $derived.by(() => {
    const label = overview.current_step?.label ?? `${overview.current_matchday}. Spieltag`;
    if (!topFixture) return label;
    const comp = compName(topFixture.league_id);
    if (!comp || label.toLowerCase().includes(comp.toLowerCase())) return label;
    return `${label} · ${comp}`;
  });
</script>

<section class="saison-cluster" data-testid="tab-saison" aria-label="Saison-Übersicht">
  <div class="saison-left">
    <!-- Kachel 1: Nächster Spieltag (Highlight in #76B900) -->
    {#if isSeasonOver}
      <button
        type="button"
        class="fs27-tile fs27-tile-bevel fs27-tile-hero saison-hero-btn"
        data-testid="saison-tile-next"
        onclick={onOpenSeasonEnd}>
        <div class="fs27-kicker">Saisonende erreicht</div>
        <div class="fs27-head" style="font-size: 17px;">
          <span>SAISON {overview.season_label} ABSCHLUSS</span>
          <span aria-hidden="true">▶</span>
        </div>
        <p class="fs27-sub">Meister, Pokalsieger &amp; Übergang in Saison {overview.next_season_label}</p>
        <div class="saison-hero-foot">
          <span>Alle {overview.max_matchday} Schritte gespielt</span>
          <span>Bericht öffnen</span>
        </div>
      </button>
    {:else}
      <button
        type="button"
        class="fs27-tile fs27-tile-bevel fs27-tile-hero saison-hero-btn"
        data-testid="saison-tile-next"
        onclick={onGoMatchday}>
        <div class="fs27-kicker">Nächster Spieltag Highlight</div>
        <div class="fs27-head" style="font-size: 17px;">
          <span class="truncate">{heroTitle}</span>
          <span class="shrink-0" aria-hidden="true">▶</span>
        </div>
        <p class="fs27-sub truncate">
          {#if topFixture}
            Topspiel: {topFixture.home_name} vs. {topFixture.away_name}
          {:else}
            Bereit für den nächsten Kalenderschritt
          {/if}
        </p>
        <div class="saison-hero-foot nv-num">
          <span>{openMatches.length} {openMatches.length === 1 ? "Partie" : "Partien"} offen</span>
          <span>{overview.current_step?.date ? formatDateDMY(overview.current_step.date) : `Schritt ${overview.current_matchday}`}</span>
        </div>
      </button>
    {/if}

    <!-- Kachel 2: Saison-Fortschritt -->
    <div class="fs27-tile" data-testid="saison-tile-progress">
      <div class="fs27-kicker">Saison-Fortschritt</div>
      <div class="fs27-head" style="font-size: 14px;">
        <span>SAISON {overview.season_label}</span>
        <span class="nv-num text-[12px] text-[#76B900]">
          {overview.current_matchday} / {overview.max_matchday} · {progressPct} %
        </span>
      </div>
      <div
        class="prog-bar"
        role="progressbar"
        aria-valuenow={overview.current_matchday}
        aria-valuemin={0}
        aria-valuemax={overview.max_matchday}
        aria-label="Saison-Fortschritt">
        <div class="prog-fill" style="width: {progressPct}%;"></div>
      </div>
      <div class="chip-row">
        <span class="fs27-chip fs27-chip-on">{phaseLabel}</span>
        <span class="fs27-chip nv-num">
          {overview.leagues.length} Ligen · {overview.competitions.length} Pokale
        </span>
        {#if nextCupStep}
          <span class="fs27-chip truncate max-w-full">{nextCupStep.label}</span>
        {/if}
        {#if devBadgeMeta}
          <button
            type="button"
            class="fs27-chip fs27-chip-on cursor-pointer hover:bg-[#76B900] hover:text-[#0B0D0F]"
            data-testid="saison-dev-report-chip"
            onclick={onOpenDevelopment}>
            Werte-Update: ↑{devBadgeMeta.improved_count} / ↓{devBadgeMeta.declined_count} ▶
          </button>
        {/if}
      </div>
    </div>
  </div>

  <!-- Kachel 3: Saison-News -->
  <div class="fs27-tile fs27-tile-bevel" data-testid="saison-tile-news">
    <div class="fs27-kicker">Aktuell</div>
    <div class="fs27-head">
      <span>SAISON-NEWS</span>
      <span class="nv-num text-[10.5px] font-bold text-[#9AA4AE]">{newsItems.length} Meldungen</span>
    </div>
    <div class="news-list scroll-y">
      {#each newsItems as item}
        <div class="news-row">
          <span class="news-tag">{item.tag}</span>
          <div class="min-w-0 leading-snug text-[#D6DCE2]">
            <strong class="text-[#F4F6F8]">{item.title}</strong>
            {" "}{item.text}
          </div>
        </div>
      {/each}
    </div>
  </div>
</section>

<style>
  .saison-cluster {
    width: 100%;
    max-width: 820px;
    margin: 0 auto;
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    align-items: start;
  }

  .saison-left {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .saison-hero-btn {
    width: 100%;
    text-align: left;
    cursor: pointer;
    transition: background-color 140ms ease, transform 140ms ease;
  }

  .saison-hero-btn:hover {
    background: #84cc00;
    transform: translateY(-1px);
  }

  .saison-hero-foot {
    display: flex;
    justify-content: space-between;
    gap: 8px;
    font-size: 11px;
    font-weight: 800;
    margin-top: 10px;
    padding-top: 7px;
    border-top: 1px solid rgba(11, 13, 15, 0.22);
    color: #0b0d0f;
  }

  .prog-bar {
    height: 6px;
    background: #0b0d0f;
    border: 1px solid #2b333b;
    margin: 8px 0;
  }

  .prog-fill {
    height: 100%;
    background: #76b900;
    transition: width 260ms ease;
  }

  .chip-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }

  .news-list {
    max-height: 245px;
    padding-right: 4px;
  }

  .news-row {
    display: flex;
    gap: 9px;
    padding: 7px 0;
    border-bottom: 1px solid rgba(43, 51, 59, 0.55);
    font-size: 12px;
  }

  .news-row:last-child {
    border-bottom: none;
  }

  .news-tag {
    font-size: 9px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    padding: 2px 6px;
    background: #232a31;
    color: #76b900;
    height: fit-content;
    flex-shrink: 0;
  }

  @media (max-width: 720px) {
    .saison-cluster {
      grid-template-columns: 1fr;
    }
  }
</style>
