<script lang="ts">
  import {
    api,
    type DevelopmentReport,
    type DevelopmentReportMeta,
    type MatchView,
    type Overview,
    type PlayedRoundView,
    type TableRow,
    type TransferRecord,
  } from "../lib/api";
  import Logo from "../lib/Logo.svelte";
  import MatchReportModal from "../lib/MatchReportModal.svelte";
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

  // Vergangene Spieltage + historische Spieltags-Tabelle
  let pastLeagueId = $state("");
  let playedRounds = $state<PlayedRoundView[]>([]);
  let selectedRoundIdx = $state(0);
  let historicalTable = $state<TableRow[]>([]);
  let pastLoading = $state(false);
  let pastTableLoading = $state(false);
  let reportMatchId = $state<number | null>(null);
  let pastRoundsReq = 0;
  let pastTableReq = 0;

  $effect(() => {
    if (
      overview.leagues.length > 0 &&
      !overview.leagues.some((l) => l.id === pastLeagueId)
    ) {
      pastLeagueId = overview.leagues[0].id;
    } else if (overview.leagues.length === 0) {
      pastLeagueId = "";
    }
  });

  const activeRound = $derived<PlayedRoundView | null>(
    playedRounds[selectedRoundIdx] ?? null,
  );

  // Lade gespielte Spieltage der gewählten Liga (standardmäßig automatisch letzter Spieltag)
  $effect(() => {
    const lid = pastLeagueId;
    const _md = overview.current_matchday;
    const _yr = overview.season_year;
    void _md;
    void _yr;
    if (!lid) {
      playedRounds = [];
      selectedRoundIdx = 0;
      historicalTable = [];
      return;
    }
    const req = ++pastRoundsReq;
    pastLoading = true;
    api
      .playedRounds(lid)
      .then((rounds) => {
        if (req !== pastRoundsReq) return;
        playedRounds = rounds;
        selectedRoundIdx = Math.max(0, rounds.length - 1);
      })
      .catch(() => {
        if (req !== pastRoundsReq) return;
        playedRounds = [];
        selectedRoundIdx = 0;
      })
      .finally(() => {
        if (req === pastRoundsReq) pastLoading = false;
      });
  });

  // Lade historische Tabelle exakt zum Stand des gewählten Spieltags N
  $effect(() => {
    const lid = pastLeagueId;
    const round = activeRound;
    const _yr = overview.season_year;
    void _yr;
    if (!lid || !round) {
      historicalTable = [];
      return;
    }
    const req = ++pastTableReq;
    pastTableLoading = true;
    api
      .table(lid, round.matchday)
      .then((rows) => {
        if (req !== pastTableReq) return;
        historicalTable = rows;
      })
      .catch(() => {
        if (req !== pastTableReq) return;
        historicalTable = [];
      })
      .finally(() => {
        if (req === pastTableReq) pastTableLoading = false;
      });
  });

  function formatDiff(d: number): string {
    return d > 0 ? `+${d}` : String(d);
  }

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

    <!-- Kachel 3 (links): Vergangene Spieltage + historische Tabelle rechts daneben -->
    <div class="fs27-tile past-tile" data-testid="saison-tile-past-matchdays">
      <div class="past-hdr">
        <div class="min-w-0">
          <div class="fs27-kicker">Rückblick</div>
          <div class="fs27-head" style="font-size: 14px; margin: 0;">
            <span>VERGANGENE SPIELTAGE</span>
          </div>
        </div>
        {#if overview.leagues.length > 1}
          <select
            class="past-league-select"
            aria-label="Liga für vergangene Spieltage"
            data-testid="saison-past-league-select"
            bind:value={pastLeagueId}>
            {#each overview.leagues as lg (lg.id)}
              <option value={lg.id}>{lg.name}</option>
            {/each}
          </select>
        {/if}
      </div>

      {#if overview.leagues.length === 0}
        <p class="past-empty" data-testid="saison-past-empty">
          Keine Liga in dieser Saison aktiv.
        </p>
      {:else if pastLoading && playedRounds.length === 0}
        <p class="past-empty">Lade Spieltage …</p>
      {:else if !activeRound}
        <p class="past-empty" data-testid="saison-past-empty">
          Noch kein Spieltag gespielt. Simuliere den ersten Spieltag, um Ergebnisse &amp; Spieltags-Tabelle hier einzusehen.
        </p>
      {:else}
        <div class="past-nav">
          <button
            type="button"
            class="past-arrow"
            aria-label="Vorheriger Spieltag"
            data-testid="saison-past-prev"
            disabled={selectedRoundIdx <= 0}
            onclick={() => (selectedRoundIdx = Math.max(0, selectedRoundIdx - 1))}>
            ◀
          </button>
          <span class="fs27-chip fs27-chip-on nv-num past-round-badge" data-testid="saison-past-label">
            {activeRound.round_label}{#if activeRound.date} · {formatDateDMY(activeRound.date)}{/if}
            <span class="opacity-75">({selectedRoundIdx + 1}/{playedRounds.length})</span>
          </span>
          <button
            type="button"
            class="past-arrow"
            aria-label="Nächster Spieltag"
            data-testid="saison-past-next"
            disabled={selectedRoundIdx >= playedRounds.length - 1}
            onclick={() =>
              (selectedRoundIdx = Math.min(playedRounds.length - 1, selectedRoundIdx + 1))}>
            ▶
          </button>
        </div>

        <div class="past-split">
          <!-- Linke Spalte: Spieltags-Ergebnisse -->
          <div class="past-pane" data-testid="saison-past-results">
            <div class="past-pane-title">
              <span>Ergebnisse</span>
              <span class="nv-num text-[#9AA4AE]">{activeRound.matches.length} Spiele</span>
            </div>
            <div class="past-scroll scroll-y">
              {#each activeRound.matches as m (m.id)}
                <div class="past-match-row">
                  <span class="past-team past-team-home" title={m.home_name}>
                    <span class="truncate">{m.home_name}</span>
                    <Logo name={m.home_name} size={14} />
                  </span>
                  <button
                    type="button"
                    class="past-score nv-num"
                    title="Spielbericht öffnen"
                    onclick={() => (reportMatchId = m.id)}>
                    {m.home_goals}:{m.away_goals}
                  </button>
                  <span class="past-team past-team-away" title={m.away_name}>
                    <Logo name={m.away_name} size={14} />
                    <span class="truncate">{m.away_name}</span>
                  </span>
                </div>
              {/each}
            </div>
          </div>

          <!-- Rechte Spalte: Historische Tabelle exakt nach diesem Spieltag -->
          <div class="past-pane" data-testid="saison-past-table">
            <div class="past-pane-title">
              <span>Tabelle · Stand ST {activeRound.matchday}</span>
              {#if pastTableLoading}
                <span class="text-[#9AA4AE]">…</span>
              {/if}
            </div>
            <div class="past-scroll scroll-y">
              <table class="fs27-ctbl past-tbl">
                <thead>
                  <tr>
                    <th class="r">#</th>
                    <th>Verein</th>
                    <th class="r">Sp</th>
                    <th class="r">TD</th>
                    <th class="r">Pkt</th>
                  </tr>
                </thead>
                <tbody>
                  {#each historicalTable as r (r.club_id)}
                    <tr class={r.rank === 1 ? "lead" : ""}>
                      <td class="r text-[#9AA4AE]">{r.rank}</td>
                      <td class="past-tbl-club">
                        <span class="inline-flex min-w-0 max-w-full items-center gap-1.5">
                          <Logo name={r.club_name} size={13} />
                          <span class="truncate font-semibold">{r.club_name}</span>
                        </span>
                      </td>
                      <td class="r" data-testid="saison-past-table-played">{r.played}</td>
                      <td class="r {r.goal_diff > 0 ? 'text-[#76B900]' : r.goal_diff < 0 ? 'text-[#9AA4AE]' : ''}">
                        {formatDiff(r.goal_diff)}
                      </td>
                      <td class="r font-extrabold text-[#F4F6F8]">{r.points}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      {/if}
    </div>
  </div>

  <!-- Rechte Spalte: Saison-News -->
  <div class="fs27-tile fs27-tile-bevel saison-news-tile" data-testid="saison-tile-news">
    <div class="fs27-kicker shrink-0">Aktuell</div>
    <div class="fs27-head shrink-0">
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

{#if reportMatchId !== null}
  <MatchReportModal matchId={reportMatchId} onclose={() => (reportMatchId = null)} />
{/if}

<style>
  .saison-cluster {
    width: 100%;
    max-width: 1080px;
    margin: 0 auto;
    display: grid;
    grid-template-columns: minmax(0, 1.65fr) minmax(0, 0.85fr);
    gap: 14px;
    align-items: stretch;
  }

  .saison-left {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-width: 0;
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

  /* Vergangene Spieltage + Historische Tabelle */
  .past-tile {
    min-width: 0;
    overflow: hidden;
  }

  .past-hdr {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 8px;
  }

  .past-league-select {
    min-height: 28px;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 700;
    background: #12161b;
    border: 1px solid #2b333b;
    color: #e3e8ee;
    max-width: 190px;
    cursor: pointer;
  }

  .past-league-select:focus {
    border-color: #76b900;
    outline: none;
  }

  .past-empty {
    margin: 4px 0 0 0;
    font-size: 12px;
    color: #9aa4ae;
    background: #12161b;
    border: 1px dashed #2b333b;
    padding: 10px 12px;
  }

  .past-nav {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 8px;
  }

  .past-arrow {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 34px;
    min-height: 28px;
    padding: 2px 8px;
    background: #12161b;
    border: 1px solid #2b333b;
    color: #f4f6f8;
    font-size: 11px;
    font-weight: 800;
    cursor: pointer;
    transition: border-color 140ms ease, color 140ms ease;
  }

  .past-arrow:hover:not(:disabled) {
    border-color: #76b900;
    color: #76b900;
  }

  .past-arrow:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  .past-round-badge {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .past-split {
    display: grid;
    grid-template-columns: minmax(0, 1.05fr) minmax(0, 0.95fr);
    gap: 10px;
    align-items: stretch;
    min-width: 0;
  }

  .past-pane {
    display: flex;
    flex-direction: column;
    min-width: 0;
    background: #12161b;
    border: 1px solid #2b333b;
    overflow: hidden;
  }

  .past-pane-title {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 6px;
    padding: 5px 8px;
    font-size: 9.5px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #76b900;
    background: #0e1115;
    border-bottom: 1px solid #2b333b;
    flex-shrink: 0;
  }

  .past-scroll {
    max-height: 215px;
    min-width: 0;
  }

  .past-match-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) 42px minmax(0, 1fr);
    align-items: center;
    gap: 5px;
    padding: 4px 6px;
    border-bottom: 1px solid rgba(43, 51, 59, 0.45);
    font-size: 11px;
  }

  .past-match-row:last-child {
    border-bottom: none;
  }

  .past-team {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
    color: #e3e8ee;
    font-weight: 600;
  }

  .past-team-home {
    justify-content: flex-end;
    text-align: right;
  }

  .past-team-away {
    justify-content: flex-start;
    text-align: left;
  }

  .past-score {
    padding: 2px 4px;
    background: #1c2127;
    border: 1px solid #76b900;
    color: #76b900;
    font-weight: 800;
    font-size: 10.5px;
    text-align: center;
    cursor: pointer;
  }

  .past-score:hover {
    background: #76b900;
    color: #0b0d0f;
  }

  .past-tbl {
    font-size: 11px;
    table-layout: fixed;
    width: 100%;
  }

  .past-tbl thead th,
  .past-tbl tbody td {
    padding: 4px 4px;
  }

  .past-tbl thead th:nth-child(1),
  .past-tbl tbody td:nth-child(1) {
    width: 24px;
  }

  .past-tbl thead th:nth-child(3),
  .past-tbl tbody td:nth-child(3) {
    width: 26px;
  }

  .past-tbl thead th:nth-child(4),
  .past-tbl tbody td:nth-child(4) {
    width: 34px;
  }

  .past-tbl thead th:nth-child(5),
  .past-tbl tbody td:nth-child(5) {
    width: 32px;
  }

  .past-tbl-club {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .saison-news-tile {
    display: flex;
    flex-direction: column;
    height: 0;
    min-height: 100%;
    min-width: 0;
    overflow: hidden;
  }

  .news-list {
    flex: 1 1 0;
    min-height: 0;
    overflow-y: auto;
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

  @media (max-width: 900px) {
    .saison-cluster {
      grid-template-columns: 1fr;
      align-items: start;
    }
    .saison-news-tile {
      height: auto;
      min-height: 0;
    }
    .news-list {
      flex: 0 1 auto;
      max-height: 220px;
    }
  }

  @media (max-width: 580px) {
    .past-split {
      grid-template-columns: 1fr;
    }
  }
</style>
