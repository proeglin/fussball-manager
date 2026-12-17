<script lang="ts">
  import Logo from "../lib/Logo.svelte";
  import PlayerAttributesPanel from "../lib/PlayerAttributesPanel.svelte";
  import { api, type MarketEntry, type Overview, type PositionFilter, type TransferRecord } from "../lib/api";
  import { injuryShortText, suspensionShortText } from "../lib/availability";
  import { eur } from "../lib/format";
  import { ALL_POSITIONS, POSITION_GROUPS, positionBadgeClass, positionLabel } from "../lib/positions";

  let { overview, onchange }: { overview: Overview; onchange: () => void } = $props();

  const clubs = $derived([...overview.leagues.flatMap((l) => l.clubs), ...overview.external_clubs]);
  const clubName = (id: number) => clubs.find((c) => c.id === id)?.name ?? `#${id}`;

  let leagueId = $state("");
  let position = $state<PositionFilter | "">("");
  let name = $state("");
  let expiringOnly = $state(false);
  let results = $state<MarketEntry[]>([]);
  let history = $state<TransferRecord[]>([]);
  let buyer = $state<Record<number, number>>({});
  let expandedPlayerId = $state<number | null>(null);
  let message = $state("");
  let error = $state("");

  function togglePlayer(id: number) {
    expandedPlayerId = expandedPlayerId === id ? null : id;
  }

  async function search() {
    try {
      results = await api.marketSearch({
        league_id: leagueId || undefined,
        position: position || undefined,
        name: name || undefined,
        expiring_only: expiringOnly || undefined,
        limit: 50,
      });
      history = (await api.transfers()).slice().reverse();
    } catch (e) {
      error = String(e);
    }
  }
  search();

  function toggleExpiring() {
    expiringOnly = !expiringOnly;
    search();
  }

  async function buy(p: MarketEntry) {
    const to = buyer[p.id];
    if (!to) return (error = "Käuferverein wählen");
    try {
      const r = await api.transfer(p.id, to);
      const feeLabel = r.fee === 0 ? "ablösefrei (0 €)" : `für ${eur(r.fee)}`;
      message = `${r.player_name}: ${clubName(r.from_club)} → ${clubName(r.to_club)} ${feeLabel}`;
      error = "";
      await search();
      onchange();
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="nv-panel mb-5 space-y-2.5 p-3.5">
  <div class="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-[1fr_1fr_2fr_auto]">
    <select class="nv-field w-full" bind:value={leagueId} onchange={search} aria-label="Liga">
      <option value="">Alle Ligen</option>
      {#each overview.leagues as l}<option value={l.id}>{l.name}</option>{/each}
      <option value="extern">Europapokal-Gäste (extern)</option>
    </select>
    <select class="nv-field w-full" bind:value={position} onchange={search} aria-label="Position">
      <option value="">Alle Positionen</option>
      <optgroup label="Mannschaftsteile">
        {#each POSITION_GROUPS as g}
          <option value={g.id}>{g.label} ({g.positions.join(", ")})</option>
        {/each}
      </optgroup>
      <optgroup label="Einzelpositionen">
        {#each ALL_POSITIONS as p}
          <option value={p}>{p} – {positionLabel(p)}</option>
        {/each}
      </optgroup>
    </select>
    <input
      class="nv-field w-full"
      placeholder="Spielername suchen …"
      bind:value={name}
      onkeydown={(e) => e.key === "Enter" && search()} />
    <button type="button" class="nv-btn-primary" onclick={search}>Suchen</button>
  </div>
  <div class="flex flex-wrap items-center gap-2 pt-0.5">
    <button
      type="button"
      class="touch inline-flex min-h-11 items-center gap-2 rounded-[2px] border px-3.5 text-xs font-bold uppercase tracking-wider transition-colors {expiringOnly
        ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
        : 'border-white/20 bg-[#111111] text-nv-on-dark hover:border-nv-warning-bright/70'}"
      aria-pressed={expiringOnly}
      onclick={toggleExpiring}>
      <span
        class="inline-block size-2 {expiringOnly ? 'bg-black' : 'bg-nv-warning-bright'}"
        aria-hidden="true"></span>
      <span>Nur auslaufende Verträge</span>
    </button>
    <span class="text-xs text-nv-ash">
      Ablöse berücksichtigt Restlaufzeit (Auslaufend ≈ 55 %, Ablösefrei = 0 €, ≥ 4 J. ≈ 115 %).
    </span>
  </div>
</div>

{#if message}
  <p class="mb-4 rounded-[2px] border border-nv-primary bg-nv-primary/15 p-3.5 font-bold text-nv-on-dark">{message}</p>
{/if}
{#if error}
  <p class="mb-4 rounded-[2px] border border-nv-error bg-nv-error/15 p-3.5 font-bold text-nv-on-dark">{error}</p>
{/if}

<div class="grid items-start gap-5 xl:grid-cols-[2.5fr_1fr]">
  <section class="nv-panel relative min-w-0 p-4 md:p-5">
    <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
    <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
      <h2 class="text-lg font-bold text-nv-on-dark">Spieler (nach Marktwert)</h2>
      <span class="nv-badge nv-num border border-white/15 bg-[#111111] text-nv-ash">{results.length} Treffer</span>
    </div>
    <div class="scroll-x scroll-y max-h-[70vh] rounded-[2px] border border-white/12">
      <table class="data-table">
        <thead class="sticky top-0 z-10">
          <tr>
            <th>Pos</th>
            <th>Name</th>
            <th class="num">Alter</th>
            <th class="num">Stärke</th>
            <th class="num">Marktwert</th>
            <th>Vertrag</th>
            <th class="num">Ablöse</th>
            <th>Verein</th>
            <th>Transfer (Käufer &amp; Budget)</th>
          </tr>
        </thead>
        <tbody>
          {#each results as p (p.id)}
            {@const susp = suspensionShortText(p)}
            {@const inj = injuryShortText(p)}
            {@const expanded = expandedPlayerId === p.id}
            {@const isFree = p.contract_until <= overview.season_year}
            {@const isExpiring = !isFree && p.contract_until <= overview.season_year + 1}
            <tr class={expanded ? "bg-nv-primary/10" : ""}>
              <td>
                <span
                  class="nv-badge {positionBadgeClass(p.position)}"
                  title={positionLabel(p.position)}>
                  {p.position}
                </span>
              </td>
              <td>
                <div class="flex flex-wrap items-center gap-1.5 whitespace-normal">
                  <button
                    type="button"
                    class="touch -my-1.5 inline-flex items-center gap-1.5 py-1.5 text-left font-bold text-nv-on-dark hover:text-nv-primary"
                    aria-expanded={expanded}
                    onclick={() => togglePlayer(p.id)}>
                    <svg
                      viewBox="0 0 12 12"
                      class="size-3 shrink-0 text-nv-primary transition-transform {expanded ? 'rotate-90' : ''}"
                      fill="currentColor"
                      aria-hidden="true">
                      <path d="M3 2l6 4-6 4V2z" />
                    </svg>
                    <span>{p.name}</span>
                  </button>
                  {#if susp}
                    <span class="nv-badge border border-nv-error bg-nv-error/20 text-[11px] text-nv-on-dark">{susp}</span>
                  {/if}
                  {#if inj}
                    <span class="nv-badge border border-nv-warning-bright bg-nv-warning-bright/15 text-[11px] text-nv-warning-bright">
                      {inj}
                    </span>
                  {/if}
                </div>
              </td>
              <td class="num">{p.age}</td>
              <td class="num"><span class="nv-badge bg-nv-primary text-nv-on-primary">{p.overall}</span></td>
              <td class="num font-semibold text-nv-on-dark-mute">{eur(p.market_value)}</td>
              <td>
                {#if isFree}
                  <span class="nv-badge border border-nv-primary bg-nv-primary/15 text-[11px] text-nv-primary">
                    Ablösefrei
                  </span>
                {:else if isExpiring}
                  <span class="nv-badge nv-num border border-nv-warning-bright/60 bg-nv-warning-bright/15 text-[11px] text-nv-warning-bright">
                    Auslaufend ({p.contract_until})
                  </span>
                {:else}
                  <span class="nv-num text-xs text-nv-on-dark-mute">bis {p.contract_until}</span>
                {/if}
              </td>
              <td class="num font-bold {isFree || isExpiring ? 'text-nv-primary' : 'text-nv-on-dark'}">
                {p.transfer_fee === 0 ? "0 €" : eur(p.transfer_fee)}
              </td>
              <td>
                <span class="inline-flex items-center gap-2">
                  <Logo name={p.club_name} size={20} />
                  <span>{p.club_name}</span>
                </span>
              </td>
              <td>
                <div class="flex items-center gap-2">
                  <select class="nv-field nv-num min-w-44 py-1.5 text-sm" bind:value={buyer[p.id]} aria-label="Käuferverein">
                    <option value={undefined}>Käufer wählen …</option>
                    {#each clubs.filter((c) => c.id !== p.club_id) as c}
                      <option value={c.id}>{c.name} ({eur(c.budget)})</option>
                    {/each}
                  </select>
                  <button type="button" class="nv-btn-outline px-4 text-sm" onclick={() => buy(p)}>Kaufen</button>
                </div>
              </td>
            </tr>
            {#if expanded}
              <tr class="bg-black/40">
                <td colspan="9" class="p-3 whitespace-normal">
                  <PlayerAttributesPanel
                    apiId={p.api_id}
                    name={p.name}
                    firstName={p.first_name}
                    lastName={p.last_name}
                    position={p.position}
                    overall={p.overall}
                    attributes={p.attributes} />
                </td>
              </tr>
            {/if}
          {:else}
            <tr><td colspan="9" class="py-4 text-sm text-nv-ash">Keine Spieler für diesen Filter gefunden.</td></tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  <section class="nv-panel min-w-0 p-4 md:p-5">
    <div class="mb-3 flex items-center justify-between gap-2 border-b border-white/12 pb-2">
      <h2 class="text-lg font-bold text-nv-on-dark">Getätigte Transfers</h2>
      <span class="nv-badge nv-num border border-white/15 bg-[#111111] text-nv-ash">{history.length}</span>
    </div>
    <ul class="divide-y divide-white/10">
      {#each history as t}
        <li class="space-y-1 py-2.5 text-sm">
          <div class="flex items-center justify-between gap-2">
            <span class="font-bold text-nv-on-dark">{t.player_name}</span>
            <span class="nv-badge border border-white/15 bg-[#111111] text-nv-ash">ST {t.matchday}</span>
          </div>
          <div class="text-xs text-nv-on-dark-mute">
            {clubName(t.from_club)} → {clubName(t.to_club)}
          </div>
          <div class="nv-num text-xs font-bold text-nv-primary">{eur(t.fee)}</div>
        </li>
      {:else}
        <li class="py-3 text-sm text-nv-ash">Noch keine Transfers in dieser Saison.</li>
      {/each}
    </ul>
  </section>
</div>
