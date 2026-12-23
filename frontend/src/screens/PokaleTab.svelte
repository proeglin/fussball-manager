<script lang="ts">
  import CompLogo from "../lib/CompLogo.svelte";
  import Logo from "../lib/Logo.svelte";
  import TrophyLogo from "../lib/TrophyLogo.svelte";
  import SquadModal from "../lib/SquadModal.svelte";
  import MatchReportModal from "../lib/MatchReportModal.svelte";
  import { api, type CompetitionView, type Overview, type RoundView } from "../lib/api";
  import { metaFor, shortRoundCode, sortCups } from "../lib/competitionMeta";
  import { formatDateDMY } from "../lib/format";

  let { overview }: { overview: Overview } = $props();

  const sortedCompetitions = $derived(
    sortCups(
      overview.competitions,
      (c) => c.id,
      (c) => c.name,
    ),
  );

  let activeCupId = $state("");
  let cupCache = $state<Record<string, CompetitionView>>({});
  let phaseView = $state<"rounds" | "league_phase">("rounds");
  let selectedRoundIdx = $state(0);
  let loading = $state(false);
  let error = $state("");
  let squadClub = $state<number | null>(null);
  let reportMatchId = $state<number | null>(null);

  $effect(() => {
    if (
      sortedCompetitions.length > 0 &&
      !sortedCompetitions.some((c) => c.id === activeCupId)
    ) {
      activeCupId = sortedCompetitions[0].id;
    }
  });

  // Alle aktiven Pokale vorladen, damit jede eingeklappte Leiste den echten Runden-Code (AF/VF/LP) zeigt.
  $effect(() => {
    const ids = sortedCompetitions.map((c) => c.id);
    const md = overview.current_matchday;
    const yr = overview.season_year;
    if (ids.length === 0) return;
    loading = true;
    error = "";
    Promise.allSettled(ids.map((id) => api.competition(id))).then((resList) => {
      if (overview.current_matchday !== md || overview.season_year !== yr) return;
      const next: Record<string, CompetitionView> = {};
      const errs: string[] = [];
      resList.forEach((res, i) => {
        if (res.status === "fulfilled") {
          next[ids[i]] = res.value;
        } else {
          errs.push(String(res.reason));
        }
      });
      cupCache = next;
      error = errs.join(" · ");
      loading = false;
    });
  });

  const activeComp = $derived<CompetitionView | null>(cupCache[activeCupId] ?? null);

  function pickCurrentRoundIndex(comp: CompetitionView): number {
    const rounds = comp.rounds;
    if (rounds.length === 0) return 0;
    // Bevorzuge die erste generierte Runde mit noch offenen Spielen, sonst letzte generierte Runde.
    const openIdx = rounds.findIndex(
      (r) => r.generated && r.matches.some((m) => m.status === "scheduled"),
    );
    if (openIdx >= 0) return openIdx;
    for (let i = rounds.length - 1; i >= 0; i -= 1) {
      if (rounds[i].generated && rounds[i].matches.length > 0) return i;
    }
    return 0;
  }

  $effect(() => {
    const comp = activeComp;
    if (!comp) return;
    const idx = pickCurrentRoundIndex(comp);
    selectedRoundIdx = idx;
    const currRound = comp.rounds[idx];
    if (comp.league_phase_table && currRound?.phase === "league_phase") {
      phaseView = "league_phase";
    } else {
      phaseView = "rounds";
    }
  });

  const activeRound = $derived<RoundView | null>(
    activeComp?.rounds[selectedRoundIdx] ?? activeComp?.rounds[0] ?? null,
  );

  function spineCodeFor(cupId: string, championName?: string | null): string {
    if (championName) return "SIEG";
    const c = cupCache[cupId];
    if (!c || c.rounds.length === 0) return metaFor(cupId, "cup").code;
    const idx = pickCurrentRoundIndex(c);
    const r = c.rounds[idx];
    return shortRoundCode(r?.name, r?.phase);
  }

  function formatDiff(d: number): string {
    return d > 0 ? `+${d}` : String(d);
  }
</script>

{#if sortedCompetitions.length === 0}
  <div class="fs27-tile fs27-tile-bevel mx-auto max-w-md text-center" data-testid="tab-pokale">
    <div class="fs27-kicker">Pokale</div>
    <div class="fs27-head justify-center">KEINE POKALE AKTIV</div>
    <p class="fs27-sub">In dieser Saison wurden keine nationalen oder internationalen Pokale gewählt.</p>
  </div>
{:else}
  <section class="sf-track-scroll" data-testid="tab-pokale" aria-label="Pokalwettbewerbe">
    <div class="sf-track" data-testid="pokale-accordion">
      {#each sortedCompetitions as cup (cup.id)}
        {@const isActive = cup.id === activeCupId}
        {@const meta = metaFor(cup.id, "cup")}
        <div
          class="sf-slide {isActive ? 'sf-active' : ''}"
          style="--accent: {meta.accent};"
          data-accordion-cup={cup.id}
          data-expanded={isActive ? "true" : "false"}>
          {#if !isActive}
            <button
              type="button"
              class="sf-spine"
              aria-label={`${cup.name} aufklappen`}
              aria-expanded="false"
              data-testid={`cup-spine-${cup.id}`}
              onclick={() => (activeCupId = cup.id)}>
              <span class="sf-spine-top">
                <span class="sf-spine-stripe" aria-hidden="true"></span>
                <span class="sf-spine-logo" data-testid={`cup-spine-logo-${cup.id}`}>
                  <CompLogo id={cup.id} size={24} framed />
                </span>
              </span>
              <span class="sf-spine-title">{cup.name}</span>
              <span class="sf-spine-code">{spineCodeFor(cup.id, cup.champion_name)}</span>
            </button>
          {:else}
            <div class="sf-body">
              <div class="sf-body-hdr">
                <div class="flex min-w-0 items-center gap-2.5">
                  <CompLogo id={cup.id} size={30} framed />
                  <TrophyLogo id={cup.id} size={26} title={`${cup.name} Pokal`} />
                  <div class="min-w-0">
                    <div class="fs27-kicker">
                      {cup.country} · {activeRound ? activeRound.name : `Saison ${cup.season}`}{#if activeRound?.date} · {formatDateDMY(activeRound.date)}{/if}
                    </div>
                    <div class="fs27-head truncate" style="margin: 0;">
                      <span class="truncate">{cup.name}</span>
                    </div>
                  </div>
                </div>

                <div class="flex flex-wrap items-center gap-1.5">
                  {#if activeComp?.champion_name}
                    <span class="fs27-chip fs27-chip-on">Sieger: {activeComp.champion_name}</span>
                  {/if}
                  {#if activeComp?.league_phase_table}
                    <button
                      type="button"
                      class="fs27-chip cursor-pointer {phaseView === 'league_phase' ? 'fs27-chip-on' : ''}"
                      onclick={() => (phaseView = "league_phase")}>
                      Ligaphase
                    </button>
                    <button
                      type="button"
                      class="fs27-chip cursor-pointer {phaseView === 'rounds' ? 'fs27-chip-on' : ''}"
                      onclick={() => (phaseView = "rounds")}>
                      Paarungen
                    </button>
                  {/if}
                </div>
              </div>

              {#if error}
                <p class="mb-2 border border-nv-error bg-nv-error/15 px-3 py-2 text-xs font-bold text-nv-on-dark">
                  {error}
                </p>
              {/if}

              {#if activeComp && phaseView === "rounds" && activeComp.rounds.length > 1}
                <div class="round-strip">
                  {#each activeComp.rounds as r, idx}
                    <button
                      type="button"
                      class="fs27-chip cursor-pointer {idx === selectedRoundIdx ? 'fs27-chip-on' : ''}"
                      onclick={() => (selectedRoundIdx = idx)}>
                      {r.name}
                    </button>
                  {/each}
                </div>
              {/if}

              <div class="sf-scroll">
                {#if !activeComp && loading}
                  <p class="py-6 text-center text-xs text-[#9AA4AE]">Lade Pokaldaten …</p>
                {:else if activeComp && phaseView === "league_phase" && activeComp.league_phase_table}
                  <table class="fs27-ctbl">
                    <thead>
                      <tr>
                        <th class="r">#</th>
                        <th>Verein</th>
                        <th class="r">Sp</th>
                        <th class="r">Tore</th>
                        <th class="r">TD</th>
                        <th class="r">Pkt</th>
                      </tr>
                    </thead>
                    <tbody>
                      {#each activeComp.league_phase_table as r (r.club_id)}
                        <tr
                          class="{r.rank === 1 ? 'lead' : ''} {r.rank <= 8
                            ? 'zone-cl'
                            : r.rank <= activeComp.qualify
                              ? 'zone-rel'
                              : ''}">
                          <td class="r text-[#9AA4AE]">{r.rank}</td>
                          <td>
                            <button
                              type="button"
                              class="cup-club-btn"
                              onclick={() => (squadClub = r.club_id)}>
                              <Logo name={r.club_name} size={16} />
                              <span class="truncate">{r.club_name}</span>
                            </button>
                          </td>
                          <td class="r">{r.played}</td>
                          <td class="r">{r.goals_for}:{r.goals_against}</td>
                          <td class="r">{formatDiff(r.goal_diff)}</td>
                          <td class="r font-extrabold text-[#F4F6F8]">{r.points}</td>
                        </tr>
                      {/each}
                    </tbody>
                  </table>
                {:else if activeRound}
                  {#if activeRound.matches.length > 0}
                    <div class="cup-pairs">
                      {#each activeRound.matches as m (m.id)}
                        {@const isPlayed = m.status === "played"}
                        {@const homeWin = isPlayed && (m.winner_id ? m.winner_id === m.home_id : m.home_goals > m.away_goals)}
                        {@const awayWin = isPlayed && (m.winner_id ? m.winner_id === m.away_id : m.away_goals > m.home_goals)}
                        <div class="cup-card {!isPlayed ? 'open' : ''}">
                          <div class="cup-line {homeWin ? 'win' : ''}">
                            <button
                              type="button"
                              class="cup-club-btn"
                              onclick={() => (squadClub = m.home_id)}>
                              <Logo name={m.home_name} size={15} />
                              <span class="truncate">{m.home_name}</span>
                            </button>
                            {#if isPlayed}
                              <button
                                type="button"
                                class="cup-sc cursor-pointer"
                                title="Spielbericht öffnen"
                                onclick={() => (reportMatchId = m.id)}>
                                {m.home_goals}
                              </button>
                            {:else}
                              <span class="cup-sc text-[#8B96A2]">–</span>
                            {/if}
                          </div>
                          <div class="cup-line {awayWin ? 'win' : ''}">
                            <button
                              type="button"
                              class="cup-club-btn"
                              onclick={() => (squadClub = m.away_id)}>
                              <Logo name={m.away_name} size={15} />
                              <span class="truncate">{m.away_name}</span>
                            </button>
                            {#if isPlayed}
                              <button
                                type="button"
                                class="cup-sc cursor-pointer"
                                title="Spielbericht öffnen"
                                onclick={() => (reportMatchId = m.id)}>
                                {m.away_goals}
                              </button>
                            {:else}
                              <span class="cup-sc text-[#8B96A2]">–</span>
                            {/if}
                          </div>
                        </div>
                      {/each}
                    </div>
                  {:else}
                    <p class="py-6 text-center text-xs text-[#9AA4AE]">
                      Paarungen für „{activeRound.name}“ werden nach Abschluss der Vorrunde ausgelost.
                    </p>
                  {/if}

                  {#if activeRound.byes.length > 0}
                    <p class="cup-byes mt-3 border-t border-[#2B333B] pt-2 text-[11px] text-[#9AA4AE]">
                      Freilos: {activeRound.byes.map((b) => b.name).join(", ")}
                    </p>
                  {/if}
                {/if}
              </div>
            </div>
          {/if}
        </div>
      {/each}
    </div>
  </section>
{/if}

{#if squadClub !== null}
  <SquadModal clubId={squadClub} onclose={() => (squadClub = null)} />
{/if}

{#if reportMatchId !== null}
  <MatchReportModal matchId={reportMatchId} onclose={() => (reportMatchId = null)} />
{/if}

<style>
  .round-strip {
    display: flex;
    flex-wrap: nowrap;
    gap: 5px;
    overflow-x: auto;
    padding-bottom: 6px;
    margin-bottom: 6px;
    flex-shrink: 0;
  }

  .cup-pairs {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
    width: 100%;
    min-width: 0;
  }

  .cup-card {
    background: #12161b;
    border: 1px solid #2b333b;
    padding: 7px 10px;
    font-size: 11.5px;
    min-width: 0;
    overflow: hidden;
  }

  .cup-card.open {
    border-left: 3px solid #76b900;
  }

  .cup-line {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    padding: 2px 0;
    color: #cfd6dd;
    min-width: 0;
  }

  .cup-byes {
    white-space: normal;
    overflow-wrap: anywhere;
    word-break: break-word;
    line-height: 1.45;
  }

  .cup-line.win {
    font-weight: 800;
    color: #ffffff;
  }

  .cup-club-btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    max-width: 100%;
    background: transparent;
    border: 0;
    padding: 1px 0;
    color: inherit;
    font: inherit;
    cursor: pointer;
    text-align: left;
  }

  .cup-club-btn:hover {
    color: #76b900;
  }

  .cup-sc {
    background: transparent;
    border: 0;
    padding: 0 2px;
    font-weight: 900;
    color: #76b900;
    font-variant-numeric: tabular-nums;
    flex-shrink: 0;
  }

  @media (max-width: 640px) {
    .cup-pairs {
      grid-template-columns: 1fr;
    }
  }
</style>
