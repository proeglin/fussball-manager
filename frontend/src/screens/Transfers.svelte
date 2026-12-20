<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import Logo from "../lib/Logo.svelte";
  import PlayerAttributesPanel from "../lib/PlayerAttributesPanel.svelte";
  import {
    api,
    type MarketEntry,
    type MarketSortBy,
    type Overview,
    type PositionFilter,
    type SortDir,
    type TransferRecord,
  } from "../lib/api";
  import { injuryShortText, suspensionShortText } from "../lib/availability";
  import { eur } from "../lib/format";
  import { ALL_POSITIONS, POSITION_GROUPS, positionBadgeClass, positionLabel } from "../lib/positions";

  interface SelectableClub {
    id: number;
    name: string;
    short: string;
    budget: number;
    squadSize?: number;
    leagueId: string;
    leagueName: string;
  }

  let {
    overview,
    onchange,
    onback,
  }: {
    overview: Overview;
    onchange: () => void | Promise<void>;
    onback?: () => void;
  } = $props();

  const leagueNameById = $derived.by(() => {
    const map = new Map<string, string>();
    for (const l of overview.leagues) {
      map.set(l.id, l.name);
    }
    map.set("extern", "Europapokal-Gäste (extern)");
    return map;
  });

  const clubs = $derived.by((): SelectableClub[] => {
    const list: SelectableClub[] = [];
    for (const l of overview.leagues) {
      for (const c of l.clubs) {
        list.push({
          id: c.id,
          name: c.name,
          short: c.short,
          budget: c.budget,
          squadSize: c.squad_size,
          leagueId: l.id,
          leagueName: l.name,
        });
      }
    }
    for (const c of overview.external_clubs) {
      list.push({
        id: c.id,
        name: c.name,
        short: c.short,
        budget: c.budget,
        squadSize: c.squad_size,
        leagueId: c.league_id,
        leagueName: leagueNameById.get(c.league_id) ?? "Europapokal-Gäste (extern)",
      });
    }
    return list;
  });

  const clubName = (id: number) => clubs.find((c) => c.id === id)?.name ?? `#${id}`;

  // Wird bei jedem Neu-Betreten des Reiters Transfermarkt frisch auf null initialisiert.
  let selectedBuyerClubId = $state<number | null>(null);
  let buyerSearch = $state("");
  let buyerLeagueFilter = $state("");

  const selectedBuyerClub = $derived(
    selectedBuyerClubId === null ? null : (clubs.find((c) => c.id === selectedBuyerClubId) ?? null),
  );

  // Falls ein anderer Spielstand geladen wird und die gewählte Vereins-ID nicht mehr existiert, zurücksetzen.
  $effect(() => {
    if (selectedBuyerClubId !== null && !clubs.some((c) => c.id === selectedBuyerClubId)) {
      selectedBuyerClubId = null;
    }
  });

  const filteredBuyerClubs = $derived.by(() => {
    const q = buyerSearch.trim().toLowerCase();
    return clubs.filter((c) => {
      if (buyerLeagueFilter && c.leagueId !== buyerLeagueFilter) return false;
      if (!q) return true;
      return (
        c.name.toLowerCase().includes(q) ||
        c.short.toLowerCase().includes(q) ||
        c.leagueName.toLowerCase().includes(q)
      );
    });
  });

  let leagueId = $state("");
  let position = $state<PositionFilter | "">("");
  let name = $state("");
  let expiringOnly = $state(false);
  let sortBy = $state<MarketSortBy>("market_value");
  let sortDir = $state<SortDir>("desc");
  let results = $state<MarketEntry[]>([]);
  let history = $state<TransferRecord[]>([]);
  let expandedPlayerId = $state<number | null>(null);
  let buyingId = $state<number | null>(null);
  let confirmBuyPlayer = $state<MarketEntry | null>(null);
  let confirmBuyBtn = $state<HTMLButtonElement | null>(null);
  let buyerPanelEl = $state<HTMLElement | null>(null);
  let message = $state("");
  let toastMessage = $state("");
  let toastBudget = $state("");
  let error = $state("");
  let searchTimer: ReturnType<typeof setTimeout> | null = null;
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  onDestroy(() => {
    if (searchTimer) clearTimeout(searchTimer);
    if (toastTimer) clearTimeout(toastTimer);
  });

  function scheduleSearch() {
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => {
      search();
    }, 220);
  }

  function showTransferToast(text: string, remainingBudget: string) {
    toastMessage = text;
    toastBudget = remainingBudget;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toastMessage = "";
      toastBudget = "";
    }, 7000);
  }

  const sortLabels: Record<MarketSortBy, string> = {
    position: "Position",
    name: "Name",
    age: "Alter",
    strength: "Stärke",
    market_value: "Marktwert",
    contract_until: "Vertrag",
    transfer_fee: "Ablöse",
    club: "Verein",
  };

  function defaultDirFor(col: MarketSortBy): SortDir {
    switch (col) {
      case "market_value":
      case "transfer_fee":
      case "strength":
        return "desc";
      case "age":
      case "contract_until":
      case "position":
      case "club":
      case "name":
        return "asc";
    }
  }

  function toggleSort(col: MarketSortBy) {
    if (sortBy === col) {
      sortDir = sortDir === "asc" ? "desc" : "asc";
    } else {
      sortBy = col;
      sortDir = defaultDirFor(col);
    }
    search();
  }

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
        sort_by: sortBy,
        sort_dir: sortDir,
        limit: 50,
      });
      history = (await api.transfers()).slice().reverse();
    } catch (e) {
      error = String(e);
    }
  }

  function selectBuyerClub(id: number) {
    selectedBuyerClubId = id;
    confirmBuyPlayer = null;
    message = "";
    toastMessage = "";
    error = "";
    if (typeof window !== "undefined") {
      window.scrollTo({ top: 0, behavior: "instant" as ScrollBehavior });
    }
    search();
    tick().then(() => {
      buyerPanelEl?.focus({ preventScroll: true });
    });
  }

  function toggleExpiring() {
    expiringOnly = !expiringOnly;
    search();
  }

  function requestBuy(p: MarketEntry) {
    if (!selectedBuyerClub) {
      error = "Bitte zuerst einen Käufer-Verein auswählen.";
      return;
    }
    if (p.club_id === selectedBuyerClub.id) {
      error = "Dieser Spieler spielt bereits bei deinem gewählten Verein.";
      return;
    }
    if (selectedBuyerClub.budget < p.transfer_fee) {
      error = `Budget zu gering (benötigt ${eur(p.transfer_fee)}, verfügbar ${eur(selectedBuyerClub.budget)}).`;
      return;
    }
    error = "";
    confirmBuyPlayer = p;
    tick().then(() => {
      confirmBuyBtn?.focus();
    });
  }

  async function confirmBuy() {
    const p = confirmBuyPlayer;
    if (!p || !selectedBuyerClub) return;
    const expectedRemaining = Math.max(0, selectedBuyerClub.budget - p.transfer_fee);
    buyingId = p.id;
    confirmBuyPlayer = null;
    try {
      const r = await api.transfer(p.id, selectedBuyerClub.id);
      const feeLabel = r.fee === 0 ? "ablösefrei (0 €)" : `für ${eur(r.fee)}`;
      history = [r, ...history];
      const msg = `Transfer abgeschlossen: ${r.player_name} wechselt von ${clubName(r.from_club)} zu ${clubName(r.to_club)} (${feeLabel}).`;
      message = msg;
      showTransferToast(msg, eur(expectedRemaining));
      error = "";
      await Promise.all([search(), Promise.resolve(onchange())]);
    } catch (e) {
      error = String(e);
    } finally {
      buyingId = null;
    }
  }
</script>

{#snippet sortHeader(col: MarketSortBy, label: string, numeric = false, extraClass = "")}
  {@const active = sortBy === col}
  <th
    class="{numeric ? 'num' : ''} {extraClass}"
    aria-sort={active ? (sortDir === "asc" ? "ascending" : "descending") : "none"}>
    <button
      type="button"
      data-sort-col={col}
      class="inline-flex min-h-9 min-w-7 cursor-pointer items-center gap-0.5 whitespace-nowrap px-0.5 font-bold uppercase tracking-wider transition-colors lg:min-w-9 lg:gap-1 lg:px-1.5 {numeric
        ? 'ml-auto justify-end'
        : 'justify-start'} {active ? 'text-nv-primary' : 'text-nv-ash hover:text-nv-on-dark'}"
      onclick={() => toggleSort(col)}>
      <span>{label}</span>
      {#if active}
        <span class="text-[11px] leading-none text-nv-primary" aria-hidden="true">
          {sortDir === "asc" ? "▲" : "▼"}
        </span>
      {/if}
    </button>
  </th>
{/snippet}

{#if !selectedBuyerClub}
  <!-- Geführte Vereinsauswahl beim Öffnen des Transfermarkts -->
  <div
    class="mx-auto max-w-4xl py-2 md:py-4"
    role="dialog"
    aria-modal="true"
    aria-labelledby="buyer-select-title">
    <section class="nv-panel relative overflow-hidden border-nv-primary/40 p-5 md:p-7">
      <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

      <div class="mb-5 flex flex-wrap items-start justify-between gap-3 border-b border-white/12 pb-4">
        <div class="space-y-1.5">
          <p class="text-[11px] font-bold uppercase tracking-widest text-nv-primary">
            Transfermarkt · Vereinsauswahl
          </p>
          <h2 id="buyer-select-title" class="text-xl font-bold tracking-tight text-nv-on-dark md:text-2xl">
            Mit welchem Verein möchtest du Transfers tätigen?
          </h2>
          <p class="text-sm text-nv-ash">
            Wähle deinen aktiven Käufer-Verein für diese Transfermarkt-Sitzung. Alle Käufe werden ausschließlich im
            aktuellen Spielstand gespeichert.
          </p>
        </div>
        {#if onback}
          <button
            type="button"
            class="nv-btn-neutral min-h-11 shrink-0 px-4 text-sm"
            onclick={onback}>
            ← Zurück zum Liga-Dashboard
          </button>
        {/if}
      </div>

      <div class="mb-4 grid gap-2.5 sm:grid-cols-[1.5fr_1fr]">
        <input
          type="search"
          class="nv-field min-h-11 w-full"
          placeholder="Verein oder Liga suchen …"
          aria-label="Verein oder Liga suchen"
          bind:value={buyerSearch} />
        <select
          class="nv-field min-h-11 w-full"
          aria-label="Liga filtern"
          bind:value={buyerLeagueFilter}>
          <option value="">Alle Ligen ({clubs.length} Vereine)</option>
          {#each overview.leagues as l}
            <option value={l.id}>{l.name} ({l.clubs.length})</option>
          {/each}
          {#if overview.external_clubs.length > 0}
            <option value="extern">Europapokal-Gäste ({overview.external_clubs.length})</option>
          {/if}
        </select>
      </div>

      <div class="scroll-y max-h-[58vh] pr-1">
        <div class="grid gap-2.5 sm:grid-cols-2">
          {#each filteredBuyerClubs as c (c.id)}
            <button
              type="button"
              data-buyer-club-id={c.id}
              class="touch group flex min-h-16 w-full cursor-pointer items-center justify-between gap-3 rounded-[2px] border border-white/14 bg-[#121212] px-3.5 py-2.5 text-left transition-colors hover:border-nv-primary hover:bg-[#181f10] focus-visible:border-nv-primary"
              onclick={() => selectBuyerClub(c.id)}>
              <div class="flex min-w-0 items-center gap-3">
                <Logo name={c.name} size={28} />
                <div class="min-w-0">
                  <div class="truncate text-sm font-bold text-nv-on-dark group-hover:text-nv-primary">
                    {c.name}
                  </div>
                  <div class="mt-0.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-nv-ash">
                    <span class="truncate">{c.leagueName}</span>
                    {#if c.squadSize !== undefined}
                      <span class="text-white/25">·</span>
                      <span class="nv-num">{c.squadSize} Spieler</span>
                    {/if}
                  </div>
                </div>
              </div>
              <div class="shrink-0 text-right">
                <div class="text-[10px] font-bold uppercase tracking-wider text-nv-ash">Budget</div>
                <div class="nv-num text-sm font-bold text-nv-primary">{eur(c.budget)}</div>
              </div>
            </button>
          {:else}
            <p class="col-span-full py-6 text-center text-sm text-nv-ash">
              Kein Verein für „{buyerSearch}“ gefunden.
            </p>
          {/each}
        </div>
      </div>
    </section>
  </div>
{:else}
  <!-- Aktiver Käufer-Verein (ausgegraut / fixiert für diese Transfermarkt-Sitzung) -->
  <section
    bind:this={buyerPanelEl}
    tabindex="-1"
    class="nv-panel relative mb-4 border-white/15 bg-[#121212] p-3.5 focus:outline-none md:p-4"
    aria-label="Gewählter Käufer-Verein">
    <span class="absolute top-0 left-0 size-2.5 bg-nv-ash/70" aria-hidden="true"></span>
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div
        class="flex min-w-0 flex-1 items-center gap-3 rounded-[2px] border border-white/12 bg-[#1a1a1a]/90 px-3.5 py-2.5 opacity-80 select-none"
        aria-disabled="true"
        data-locked-buyer={selectedBuyerClub.id}>
        <div class="shrink-0 opacity-85 grayscale-[30%]">
          <Logo name={selectedBuyerClub.name} size={32} />
        </div>
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            <span class="text-[11px] font-bold uppercase tracking-wider text-nv-ash">
              Aktiver Käufer-Verein
            </span>
            <span
              class="inline-flex items-center gap-1 rounded-[2px] border border-white/15 bg-black/50 px-1.5 py-0.5 text-[10px] font-bold uppercase tracking-wider text-nv-ash">
              <svg
                viewBox="0 0 16 16"
                class="size-3 shrink-0"
                fill="none"
                stroke="currentColor"
                stroke-width="1.7"
                aria-hidden="true">
                <rect x="3" y="7" width="10" height="7" rx="1" />
                <path d="M5.5 7V5a2.5 2.5 0 0 1 5 0v2" />
              </svg>
              Fixiert
            </span>
          </div>
          <div class="mt-0.5 flex flex-wrap items-baseline gap-x-2.5 gap-y-0.5">
            <span class="truncate text-base font-bold text-nv-on-dark-mute md:text-lg">
              {selectedBuyerClub.name}
            </span>
            <span class="text-xs text-nv-ash">{selectedBuyerClub.leagueName}</span>
            {#if selectedBuyerClub.squadSize !== undefined}
              <span class="nv-num text-xs text-nv-ash">· Kader: {selectedBuyerClub.squadSize} Spieler</span>
            {/if}
          </div>
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-4">
        <div class="rounded-[2px] border border-nv-primary/35 bg-[#0f1706] px-4 py-2 text-right">
          <div class="text-[10px] font-bold uppercase tracking-wider text-nv-ash">Restbudget</div>
          <div class="nv-num text-lg font-bold text-nv-primary md:text-xl" data-buyer-budget>
            {eur(selectedBuyerClub.budget)}
          </div>
        </div>
      </div>
    </div>
    <p class="mt-2 text-xs text-nv-ash">
      Verlassen des Transfermarkts setzt die Vereinsauswahl zurück. Getätigte Transfers gelten nur für diesen
      Spielstand.
    </p>
  </section>

  <!-- Such- und Filterleiste -->
  <div class="nv-panel mb-4 space-y-2.5 p-3.5">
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
      <div class="w-full">
        <label class="sr-only" for="transfer-search">Spielername suchen</label>
        <input
          id="transfer-search"
          type="search"
          class="nv-field w-full"
          placeholder="Spielername suchen …"
          aria-label="Spielername suchen"
          bind:value={name}
          oninput={scheduleSearch}
          onkeydown={(e) => e.key === "Enter" && search()} />
      </div>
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
    <p
      class="mb-4 rounded-[2px] border border-nv-primary bg-nv-primary/15 p-3.5 font-bold text-nv-on-dark"
      role="status">
      {message}
    </p>
  {/if}
  {#if error}
    <p
      class="mb-4 rounded-[2px] border border-nv-error bg-nv-error/15 p-3.5 font-bold text-nv-on-dark"
      role="alert">
      {error}
    </p>
  {/if}

  <!-- Vollbreite Spielertabelle (keine abgeschnittenen Spalten auf Desktop & iPad Portrait) -->
  <section class="nv-panel relative mb-5 min-w-0 p-3 lg:p-5">
    <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>
    <div class="mb-3 flex flex-wrap items-center justify-between gap-2">
      <div class="flex flex-wrap items-baseline gap-x-2.5 gap-y-0.5">
        <h2 class="text-lg font-bold text-nv-on-dark">Transfermarkt</h2>
        <span class="text-xs text-nv-ash">
          Sortiert nach <strong class="text-nv-primary">{sortLabels[sortBy]}</strong>
          ({sortDir === "asc" ? "aufsteigend ▲" : "absteigend ▼"})
        </span>
      </div>
      <span class="nv-badge nv-num border border-white/15 bg-[#111111] text-nv-ash">
        {results.length} Treffer
      </span>
    </div>

    <div class="scroll-x scroll-y max-h-[68vh] rounded-[2px] border border-white/12">
      <table class="data-table transfer-table w-full">
        <thead class="sticky top-0 z-10">
          <tr>
            {@render sortHeader("position", "Pos")}
            {@render sortHeader("name", "Name")}
            {@render sortHeader("age", "Alter", true)}
            {@render sortHeader("strength", "Stärke", true)}
            {@render sortHeader("market_value", "Marktwert", true)}
            {@render sortHeader("contract_until", "Vertrag")}
            {@render sortHeader("transfer_fee", "Ablöse", true)}
            {@render sortHeader("club", "Verein")}
            <th class="num">Aktion</th>
          </tr>
        </thead>
        <tbody>
          {#each results as p (p.id)}
            {@const susp = suspensionShortText(p)}
            {@const inj = injuryShortText(p)}
            {@const expanded = expandedPlayerId === p.id}
            {@const isFree = p.contract_until <= overview.season_year}
            {@const isExpiring = !isFree && p.contract_until <= overview.season_year + 1}
            {@const isOwnClub = p.club_id === selectedBuyerClub.id}
            {@const canAfford = selectedBuyerClub.budget >= p.transfer_fee}
            <tr class={expanded ? "bg-nv-primary/10" : ""}>
              <td>
                <span
                  class="nv-badge {positionBadgeClass(p.position)}"
                  title={positionLabel(p.position)}>
                  {p.position}
                </span>
              </td>
              <td class="max-w-[104px] lg:max-w-[230px]">
                <div class="flex flex-wrap items-center gap-1 whitespace-normal">
                  <button
                    type="button"
                    class="touch -my-1.5 inline-flex items-center gap-1 py-1.5 text-left font-bold text-nv-on-dark hover:text-nv-primary lg:gap-1.5"
                    aria-expanded={expanded}
                    onclick={() => togglePlayer(p.id)}>
                    <svg
                      viewBox="0 0 12 12"
                      class="size-2.5 shrink-0 text-nv-primary transition-transform lg:size-3 {expanded ? 'rotate-90' : ''}"
                      fill="currentColor"
                      aria-hidden="true">
                      <path d="M3 2l6 4-6 4V2z" />
                    </svg>
                    <span class="leading-tight">{p.name}</span>
                  </button>
                  {#if susp}
                    <span class="nv-badge border border-nv-error bg-nv-error/20 text-[10px] text-nv-on-dark">
                      {susp}
                    </span>
                  {/if}
                  {#if inj}
                    <span
                      class="nv-badge border border-nv-warning-bright bg-nv-warning-bright/15 text-[10px] text-nv-warning-bright">
                      {inj}
                    </span>
                  {/if}
                </div>
              </td>
              <td class="num">{p.age}</td>
              <td class="num">
                <span class="nv-badge bg-nv-primary text-nv-on-primary">{p.overall}</span>
              </td>
              <td class="num font-semibold text-nv-on-dark-mute">{eur(p.market_value)}</td>
              <td>
                {#if isFree}
                  <span class="nv-badge border border-nv-primary bg-nv-primary/15 text-[11px] text-nv-primary">
                    Ablösefrei
                  </span>
                {:else if isExpiring}
                  <span
                    class="nv-badge nv-num border border-nv-warning-bright/60 bg-nv-warning-bright/15 text-[11px] text-nv-warning-bright">
                    {p.contract_until}
                  </span>
                {:else}
                  <span class="nv-num text-xs text-nv-on-dark-mute">{p.contract_until}</span>
                {/if}
              </td>
              <td class="num font-bold {isFree || isExpiring ? 'text-nv-primary' : 'text-nv-on-dark'}">
                {p.transfer_fee === 0 ? "0 €" : eur(p.transfer_fee)}
              </td>
              <td class="max-w-[92px] lg:max-w-[200px]">
                <span class="inline-flex max-w-full items-center gap-1 lg:gap-1.5" title={p.club_name}>
                  <Logo name={p.club_name} size={18} />
                  <span class="truncate">{p.club_name}</span>
                </span>
              </td>
              <td class="text-right">
                {#if isOwnClub}
                  <span
                    class="inline-flex min-h-11 max-w-[76px] items-center justify-center rounded-[2px] border border-white/15 bg-white/5 px-1.5 text-center text-[10px] font-bold leading-tight uppercase tracking-wider whitespace-normal text-nv-ash lg:max-w-none lg:px-2.5 lg:text-[11px] lg:whitespace-nowrap">
                    Eigener Verein
                  </span>
                {:else if !canAfford}
                  <button
                    type="button"
                    disabled
                    title="Budget zu gering (benötigt {eur(p.transfer_fee)}, verfügbar {eur(selectedBuyerClub.budget)})"
                    class="inline-flex min-h-11 max-w-[78px] cursor-not-allowed items-center justify-center rounded-[2px] border border-white/25 bg-[#232323] px-1.5 text-center text-[10px] font-bold leading-tight whitespace-normal text-[#c8c8c8] lg:max-w-none lg:px-2.5 lg:text-xs lg:whitespace-nowrap">
                    Budget zu gering
                  </button>
                {:else}
                  <button
                    type="button"
                    data-buy-player={p.id}
                    disabled={buyingId === p.id}
                    class="touch inline-flex min-h-11 cursor-pointer items-center justify-center rounded-[2px] border border-nv-primary bg-nv-primary px-2 text-xs font-bold text-nv-on-primary transition-colors hover:bg-nv-primary-dark disabled:opacity-60 lg:px-4 lg:text-sm"
                    onclick={() => requestBuy(p)}>
                    {buyingId === p.id ? "…" : "Kaufen"}
                  </button>
                {/if}
              </td>
            </tr>
            {#if expanded}
              <tr class="bg-black/40">
                <td colspan="9" class="attr-expand-cell p-3 whitespace-normal">
                  <div class="sticky left-0 w-full max-w-[calc(100vw-3rem)] min-w-0 sm:static sm:max-w-full">
                    <PlayerAttributesPanel
                      apiId={p.api_id}
                      name={p.name}
                      firstName={p.first_name}
                      lastName={p.last_name}
                      position={p.position}
                      overall={p.overall}
                      attributes={p.attributes} />
                  </div>
                </td>
              </tr>
            {/if}
          {:else}
            <tr>
              <td colspan="9" class="py-4 text-sm text-nv-ash">Keine Spieler für diesen Filter gefunden.</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  </section>

  <!-- Getätigte Transfers unterhalb der Tabelle -->
  <section class="nv-panel min-w-0 p-4 md:p-5" aria-label="Getätigte Transfers">
    <div class="mb-3 flex items-center justify-between gap-2 border-b border-white/12 pb-2">
      <h2 class="text-lg font-bold text-nv-on-dark">Getätigte Transfers</h2>
      <span class="nv-badge nv-num border border-white/15 bg-[#111111] text-nv-ash">{history.length}</span>
    </div>
    {#if history.length > 0}
      <ul class="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
        {#each history as t}
          <li class="space-y-1 rounded-[2px] border border-white/12 bg-[#121212] p-3 text-sm">
            <div class="flex items-center justify-between gap-2">
              <span class="truncate font-bold text-nv-on-dark">{t.player_name}</span>
              <span class="nv-badge shrink-0 border border-white/15 bg-[#1a1a1a] text-nv-ash">
                ST {t.matchday}
              </span>
            </div>
            <div class="truncate text-xs text-nv-on-dark-mute">
              {clubName(t.from_club)} → {clubName(t.to_club)}
            </div>
            <div class="nv-num text-xs font-bold text-nv-primary">
              {t.fee === 0 ? "Ablösefrei (0 €)" : eur(t.fee)}
            </div>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="py-2 text-sm text-nv-ash">Noch keine Transfers in dieser Saison.</p>
    {/if}
  </section>

  <!-- 2-Schritt-Kaufbestätigung -->
  {#if confirmBuyPlayer}
    {@const target = confirmBuyPlayer}
    {@const afterBudget = Math.max(0, selectedBuyerClub.budget - target.transfer_fee)}
    <div
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4"
      role="dialog"
      aria-modal="true"
      aria-labelledby="confirm-buy-title"
      data-testid="transfer-confirm-modal"
      tabindex="-1"
      onkeydown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          confirmBuyPlayer = null;
        }
      }}>
      <div class="relative w-full max-w-md rounded-[2px] border border-nv-primary bg-nv-surface-elevated p-5 text-nv-on-dark">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>
        <p class="text-[11px] font-bold uppercase tracking-widest text-nv-primary">Transfer bestätigen</p>
        <h3 id="confirm-buy-title" class="mt-1 text-lg font-bold text-nv-on-dark">
          {target.name} verpflichten?
        </h3>
        <p class="mt-1 text-sm text-nv-ash">
          {target.position} · Stärke {target.overall} · von <strong class="text-nv-on-dark">{target.club_name}</strong> zu <strong class="text-nv-on-dark">{selectedBuyerClub.name}</strong>
        </p>

        <div class="nv-subpanel nv-num mt-4 space-y-1.5 p-3.5 text-sm">
          <div class="flex items-center justify-between gap-2">
            <span class="text-nv-ash">Ablöse</span>
            <strong class="text-nv-primary">
              {target.transfer_fee === 0 ? "Ablösefrei (0 €)" : eur(target.transfer_fee)}
            </strong>
          </div>
          <div class="flex items-center justify-between gap-2">
            <span class="text-nv-ash">Aktuelles Budget</span>
            <span>{eur(selectedBuyerClub.budget)}</span>
          </div>
          <div class="flex items-center justify-between gap-2 border-t border-white/10 pt-1.5">
            <span class="text-nv-ash">Restbudget danach</span>
            <strong class="text-nv-on-dark">{eur(afterBudget)}</strong>
          </div>
        </div>

        <div class="mt-5 flex flex-wrap justify-end gap-2">
          <button
            type="button"
            class="nv-btn-neutral px-4 text-sm"
            onclick={() => (confirmBuyPlayer = null)}>
            Abbrechen
          </button>
          <button
            bind:this={confirmBuyBtn}
            type="button"
            data-testid="confirm-buy-btn"
            class="nv-btn-primary px-5 text-sm"
            onclick={confirmBuy}>
            Kauf bestätigen
          </button>
        </div>
      </div>
    </div>
  {/if}

  <!-- Immer sichtbares Transfer-Feedback-Banner (auch bei gescrollter Tabelle) -->
  {#if toastMessage}
    <div
      class="fixed right-4 bottom-4 left-4 z-40 mx-auto max-w-md rounded-[2px] border border-nv-primary bg-[#111a06] p-4 text-sm text-nv-on-dark shadow-[0_6px_24px_rgba(0,0,0,0.65)] sm:left-auto"
      role="status"
      aria-live="polite"
      data-testid="transfer-toast">
      <div class="flex items-start justify-between gap-3">
        <div class="min-w-0 space-y-1">
          <p class="font-bold text-nv-on-dark">{toastMessage}</p>
          {#if toastBudget}
            <p class="nv-num text-xs font-bold text-nv-primary">
              Neues Restbudget: {toastBudget}
            </p>
          {/if}
        </div>
        <button
          type="button"
          class="nv-btn-neutral min-h-9 shrink-0 px-2.5 py-1 text-xs"
          aria-label="Hinweis schließen"
          onclick={() => {
            toastMessage = "";
            toastBudget = "";
          }}>
          OK
        </button>
      </div>
    </div>
  {/if}
{/if}

<style>
  /* Kompakte Zellen auf schmalen Viewports (z. B. iPad Portrait 768px), damit alle 9 Spalten inkl. Verein & Kaufen ohne Abschneiden sichtbar sind. */
  .transfer-table :global(th) {
    padding-left: 0.2rem;
    padding-right: 0.2rem;
    font-size: 0.625rem;
  }
  .transfer-table :global(td) {
    padding-left: 0.2rem;
    padding-right: 0.2rem;
    font-size: 0.72rem;
  }
  .transfer-table :global(td.attr-expand-cell) {
    padding: 0.75rem;
    white-space: normal;
  }
  @media (min-width: 1024px) {
    .transfer-table :global(th) {
      padding-left: 0.75rem;
      padding-right: 0.75rem;
      font-size: 0.75rem;
    }
    .transfer-table :global(td) {
      padding-left: 0.75rem;
      padding-right: 0.75rem;
      font-size: 0.875rem;
    }
  }
</style>
