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
  import {
    ALL_POSITIONS,
    POSITION_GROUPS,
    positionBadgeClass,
    positionLabel,
  } from "../lib/positions";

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
    for (const l of overview.leagues) map.set(l.id, l.name);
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

  // Schritt 1 -> Schritt 2 (wird beim Neu-Betreten des Tabs frisch auf null gesetzt)
  let pendingClubId = $state<number | null>(null);
  let selectedBuyerClubId = $state<number | null>(null);
  let buyerSearch = $state("");
  let buyerLeagueFilter = $state("");

  const selectedBuyerClub = $derived(
    selectedBuyerClubId === null
      ? null
      : (clubs.find((c) => c.id === selectedBuyerClubId) ?? null),
  );

  $effect(() => {
    if (selectedBuyerClubId !== null && !clubs.some((c) => c.id === selectedBuyerClubId)) {
      selectedBuyerClubId = null;
    }
    if (pendingClubId === null && clubs.length > 0) {
      pendingClubId = clubs[0].id;
    } else if (pendingClubId !== null && !clubs.some((c) => c.id === pendingClubId)) {
      pendingClubId = clubs[0]?.id ?? null;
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

  const pendingClub = $derived(
    pendingClubId === null ? null : (clubs.find((c) => c.id === pendingClubId) ?? null),
  );

  // Schritt 2: Filter & Rubriken (100 % der bisherigen Transfer-App-Rubriken erhalten)
  let rightPane = $state<"market" | "history">("market");
  let leagueId = $state("");
  let position = $state<PositionFilter | "">("");
  let name = $state("");
  let minOverallInput = $state("");
  let maxValueMioInput = $state("");
  let expiringOnly = $state(false);
  let sortBy = $state<MarketSortBy>("market_value");
  let sortDir = $state<SortDir>("desc");

  let results = $state<MarketEntry[]>([]);
  let history = $state<TransferRecord[]>([]);
  let expandedPlayerId = $state<number | null>(null);
  let buyingId = $state<number | null>(null);
  let confirmBuyPlayer = $state<MarketEntry | null>(null);
  let confirmBuyBtn = $state<HTMLButtonElement | null>(null);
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

  function parseOptionalInt(raw: string): number | undefined {
    const n = Number(raw.trim().replace(",", "."));
    return raw.trim() !== "" && Number.isFinite(n) && n > 0 ? Math.round(n) : undefined;
  }

  function parseMaxValueEur(raw: string): number | undefined {
    const n = Number(raw.trim().replace(",", "."));
    return raw.trim() !== "" && Number.isFinite(n) && n > 0 ? Math.round(n * 1_000_000) : undefined;
  }

  async function search() {
    try {
      results = await api.marketSearch({
        league_id: leagueId || undefined,
        position: position || undefined,
        name: name || undefined,
        min_overall: parseOptionalInt(minOverallInput),
        max_value: parseMaxValueEur(maxValueMioInput),
        expiring_only: expiringOnly || undefined,
        sort_by: sortBy,
        sort_dir: sortDir,
        limit: 60,
      });
      history = (await api.transfers()).slice().reverse();
    } catch (e) {
      error = String(e);
    }
  }

  function resetFilters() {
    leagueId = "";
    position = "";
    name = "";
    minOverallInput = "";
    maxValueMioInput = "";
    expiringOnly = false;
    sortBy = "market_value";
    sortDir = "desc";
    search();
  }

  function enterMarket(id: number) {
    selectedBuyerClubId = id;
    pendingClubId = id;
    rightPane = "market";
    confirmBuyPlayer = null;
    message = "";
    toastMessage = "";
    error = "";
    search();
  }

  function switchBuyerClub() {
    selectedBuyerClubId = null;
    confirmBuyPlayer = null;
    error = "";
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
    class="{numeric ? 'r' : ''} {extraClass}"
    aria-sort={active ? (sortDir === "asc" ? "ascending" : "descending") : "none"}>
    <button
      type="button"
      data-sort-col={col}
      class="tr-sort-btn {numeric ? 'is-num' : ''} {active ? 'is-active' : ''}"
      onclick={() => toggleSort(col)}>
      <span>{label}</span>
      {#if active}
        <span aria-hidden="true">{sortDir === "asc" ? "▲" : "▼"}</span>
      {/if}
    </button>
  </th>
{/snippet}

<section class="tr-wrap" data-testid="tab-transfer" aria-label="Transfermarkt">
  {#if !selectedBuyerClub}
    <!-- SCHRITT 1: Kompaktes zentriertes Frage-Fenster -->
    <div class="club-modal" data-testid="transfer-step-1" role="region" aria-labelledby="buyer-select-title">
      <div class="flex items-start justify-between gap-2">
        <div>
          <div class="fs27-kicker">Transfermarkt · Schritt 1</div>
          <h2 id="buyer-select-title" class="fs27-head" style="font-size: 17px; margin-bottom: 4px;">
            MIT WELCHEM VEREIN WILLST DU HANDELN?
          </h2>
        </div>
        {#if onback}
          <button type="button" class="fs27-btn-flat min-h-8 px-2.5 py-1 text-[10.5px]" onclick={onback}>
            ◀ Saison
          </button>
        {/if}
      </div>
      <p class="fs27-sub mb-3">
        Wähle deinen Käufer-Verein für diesen Besuch. Beim Verlassen des Tabs wird die Auswahl zurückgesetzt.
      </p>

      <div class="mb-2.5 grid grid-cols-1 gap-2 sm:grid-cols-[1.2fr_1fr]">
        <input
          type="search"
          class="tr-input"
          placeholder="Verein suchen …"
          aria-label="Verein suchen"
          bind:value={buyerSearch} />
        <select class="tr-input" aria-label="Liga filtern" bind:value={buyerLeagueFilter}>
          <option value="">Alle Ligen ({clubs.length})</option>
          {#each overview.leagues as l}
            <option value={l.id}>{l.name} ({l.clubs.length})</option>
          {/each}
          {#if overview.external_clubs.length > 0}
            <option value="extern">Europapokal-Gäste ({overview.external_clubs.length})</option>
          {/if}
        </select>
      </div>

      <div class="club-pick-grid scroll-y">
        {#each filteredBuyerClubs as c (c.id)}
          {@const isPending = pendingClubId === c.id}
          <button
            type="button"
            data-buyer-club-id={c.id}
            class="club-opt {isPending ? 'is-active' : ''}"
            onclick={() => (pendingClubId = c.id)}
            ondblclick={() => enterMarket(c.id)}>
            <span class="flex min-w-0 items-center gap-2">
              <Logo name={c.name} size={20} />
              <span class="min-w-0 truncate">
                <span class="block truncate font-bold">{c.name}</span>
                <span class="block truncate text-[10px] opacity-75">{c.leagueName}</span>
              </span>
            </span>
            <span class="club-opt-budget nv-num">{eur(c.budget)}</span>
          </button>
        {:else}
          <p class="col-span-full py-5 text-center text-xs text-[#9AA4AE]">
            Kein Verein für „{buyerSearch}“ gefunden.
          </p>
        {/each}
      </div>

      <button
        type="button"
        class="tr-confirm-club"
        data-testid="transfer-enter-market-btn"
        disabled={!pendingClub}
        onclick={() => pendingClub && enterMarket(pendingClub.id)}>
        {#if pendingClub}
          Mit {pendingClub.name} handeln →
        {:else}
          Bitte Verein wählen
        {/if}
      </button>
    </div>
  {:else}
    <!-- SCHRITT 2: Kompakter 2-Spalten-Split (Links Filter | Rechts Ergebnisse) -->
    <div class="tr-split" data-testid="transfer-step-2">
      <!-- Linkes Fenster: Aktiver Verein + Alle Suchkriterien -->
      <aside class="fs27-tile fs27-tile-bevel tr-filter-pane" aria-label="Suchkriterien">
        <div class="fs27-kicker">Aktiver Verein · Fixiert</div>
        <div class="mb-2 flex items-center justify-between gap-2" data-locked-buyer={selectedBuyerClub.id}>
          <div class="flex min-w-0 items-center gap-2">
            <Logo name={selectedBuyerClub.name} size={24} />
            <div class="min-w-0">
              <div class="truncate text-[13px] font-extrabold uppercase tracking-wide text-[#F4F6F8]">
                {selectedBuyerClub.name}
              </div>
              <div class="truncate text-[10.5px] text-[#9AA4AE]">
                {selectedBuyerClub.leagueName}
                {#if selectedBuyerClub.squadSize !== undefined}
                  · {selectedBuyerClub.squadSize} Sp.
                {/if}
              </div>
            </div>
          </div>
          <button
            type="button"
            class="fs27-chip cursor-pointer hover:border-[#76B900] hover:text-[#76B900]"
            title="Verein wechseln"
            data-testid="transfer-change-club-btn"
            onclick={switchBuyerClub}>
            ↺
          </button>
        </div>

        <div class="tr-budget-box">
          <span>Restbudget</span>
          <strong class="nv-num text-[#76B900]" data-buyer-budget>{eur(selectedBuyerClub.budget)}</strong>
        </div>

        <div class="tr-field">
          <label class="tr-lbl" for="transfer-search">Spielername</label>
          <input
            id="transfer-search"
            type="search"
            class="tr-input"
            placeholder="Suche …"
            bind:value={name}
            oninput={scheduleSearch}
            onkeydown={(e) => e.key === "Enter" && search()} />
        </div>

        <div class="tr-field">
          <label class="tr-lbl" for="transfer-league">Liga</label>
          <select id="transfer-league" class="tr-input" bind:value={leagueId} onchange={search}>
            <option value="">Alle Ligen</option>
            {#each overview.leagues as l}<option value={l.id}>{l.name}</option>{/each}
            <option value="extern">Europapokal-Gäste (extern)</option>
          </select>
        </div>

        <div class="tr-field">
          <label class="tr-lbl" for="transfer-pos">Position</label>
          <select id="transfer-pos" class="tr-input" bind:value={position} onchange={search}>
            <option value="">Alle (TW / ABW / MF / ST)</option>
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
        </div>

        <div class="grid grid-cols-2 gap-2">
          <div class="tr-field">
            <label class="tr-lbl" for="transfer-min-ovr">Min. Stärke</label>
            <input
              id="transfer-min-ovr"
              type="number"
              min="1"
              max="99"
              class="tr-input nv-num"
              placeholder="z. B. 80"
              bind:value={minOverallInput}
              oninput={scheduleSearch} />
          </div>
          <div class="tr-field">
            <label class="tr-lbl" for="transfer-max-val">Max. Wert (Mio €)</label>
            <input
              id="transfer-max-val"
              type="number"
              min="0"
              step="1"
              class="tr-input nv-num"
              placeholder="z. B. 50"
              bind:value={maxValueMioInput}
              oninput={scheduleSearch} />
          </div>
        </div>

        <button
          type="button"
          class="tr-expiring-btn {expiringOnly ? 'is-on' : ''}"
          aria-pressed={expiringOnly}
          data-testid="transfer-expiring-toggle"
          onclick={toggleExpiring}>
          <span class="dot-ind" aria-hidden="true"></span>
          <span>Nur auslaufende Verträge</span>
        </button>

        <div class="mt-2.5 flex gap-1.5">
          <button type="button" class="tr-search-btn flex-1" onclick={search}>Suchen</button>
          <button type="button" class="fs27-btn-flat min-h-9 px-2.5 text-[10.5px]" onclick={resetFilters}>
            Reset
          </button>
        </div>

        <p class="mt-2 text-[10px] leading-snug text-[#8B96A2]">
          Ablöse richtet sich nach Restlaufzeit (Auslaufend ≈ 55 %, Ablösefrei = 0 €, ≥ 4 J. ≈ 115 %).
        </p>
      </aside>

      <!-- Rechtes Fenster: Suchergebnisse & Transfer-Chronik -->
      <div class="fs27-tile tr-results-pane">
        <div class="mb-2.5 flex flex-wrap items-center justify-between gap-2 border-b border-[#2B333B] pb-2">
          <div>
            <div class="fs27-head" style="margin: 0; font-size: 14px;">
              {#if rightPane === "market"}
                <span>SUCHERGEBNISSE ({results.length} SPIELER)</span>
              {:else}
                <span>TRANSFER-CHRONIK ({history.length})</span>
              {/if}
            </div>
            {#if rightPane === "market"}
              <div class="text-[10.5px] text-[#9AA4AE]">
                Sortiert: <strong class="text-[#76B900]">{sortLabels[sortBy]}</strong>
                ({sortDir === "asc" ? "▲" : "▼"}) · Spielername anklicken für Detail-Attribute
              </div>
            {/if}
          </div>

          <div class="flex items-center gap-1.5">
            <button
              type="button"
              class="fs27-chip cursor-pointer {rightPane === 'market' ? 'fs27-chip-on' : ''}"
              data-testid="transfer-pane-market"
              onclick={() => (rightPane = "market")}>
              Markt ({results.length})
            </button>
            <button
              type="button"
              class="fs27-chip cursor-pointer {rightPane === 'history' ? 'fs27-chip-on' : ''}"
              data-testid="transfer-pane-history"
              onclick={() => (rightPane = "history")}>
              Chronik ({history.length})
            </button>
          </div>
        </div>

        {#if message}
          <p class="mb-2 border border-[#76B900] bg-[#76B900]/15 px-3 py-2 text-xs font-bold text-[#F4F6F8]" role="status">
            {message}
          </p>
        {/if}
        {#if error}
          <p class="mb-2 border border-nv-error bg-nv-error/15 px-3 py-2 text-xs font-bold text-[#F4F6F8]" role="alert">
            {error}
          </p>
        {/if}

        {#if rightPane === "market"}
          <div class="tr-table-scroll scroll-y scroll-x">
            <table class="fs27-ctbl">
              <thead>
                <tr>
                  {@render sortHeader("position", "Pos")}
                  {@render sortHeader("name", "Name")}
                  {@render sortHeader("age", "Alt", true)}
                  {@render sortHeader("strength", "GES", true)}
                  {@render sortHeader("market_value", "Wert", true)}
                  {@render sortHeader("contract_until", "Vertr.")}
                  {@render sortHeader("transfer_fee", "Ablöse", true)}
                  {@render sortHeader("club", "Verein")}
                  <th class="r">Deal</th>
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
                  {@const devDelta = p.last_development?.delta ?? 0}
                  <tr class={expanded ? "lead" : ""}>
                    <td>
                      <span
                        class="nv-badge px-1.5 py-0.5 text-[10px] {positionBadgeClass(p.position)}"
                        title={positionLabel(p.position)}>
                        {p.position}
                      </span>
                    </td>
                    <td>
                      <div class="flex flex-wrap items-center gap-1">
                        <button
                          type="button"
                          class="tr-name-btn"
                          aria-expanded={expanded}
                          onclick={() => togglePlayer(p.id)}>
                          <span class="text-[9px] text-[#76B900]">{expanded ? "▼" : "▶"}</span>
                          <span class="max-w-[130px] truncate">{p.name}</span>
                        </button>
                        {#if susp}
                          <span class="nv-badge border border-nv-error bg-nv-error/20 px-1 py-0 text-[9px] text-white">
                            {susp}
                          </span>
                        {/if}
                        {#if inj}
                          <span class="nv-badge border border-nv-warning-bright bg-nv-warning-bright/15 px-1 py-0 text-[9px] text-nv-warning-bright">
                            {inj}
                          </span>
                        {/if}
                      </div>
                    </td>
                    <td class="r">{p.age}</td>
                    <td class="r">
                      <span class="font-extrabold text-[#F4F6F8]">{p.overall}</span>
                      {#if devDelta > 0}
                        <span class="ml-0.5 text-[10px] font-extrabold text-[#76B900]">▲{devDelta}</span>
                      {:else if devDelta < 0}
                        <span class="ml-0.5 text-[10px] font-extrabold text-[#EF4444]">▼{Math.abs(devDelta)}</span>
                      {/if}
                    </td>
                    <td class="r text-[#C7CFD7]">{eur(p.market_value)}</td>
                    <td>
                      {#if isFree}
                        <span class="text-[10px] font-extrabold uppercase text-[#76B900]">Frei</span>
                      {:else if isExpiring}
                        <span class="nv-num text-[11px] font-extrabold text-[#F59E0B]">{p.contract_until}</span>
                      {:else}
                        <span class="nv-num text-[11px] text-[#9AA4AE]">{p.contract_until}</span>
                      {/if}
                    </td>
                    <td class="r font-bold {isFree || isExpiring ? 'text-[#76B900]' : 'text-[#F4F6F8]'}">
                      {p.transfer_fee === 0 ? "0 €" : eur(p.transfer_fee)}
                    </td>
                    <td>
                      <span class="inline-flex max-w-[110px] items-center gap-1" title={p.club_name}>
                        <Logo name={p.club_name} size={14} />
                        <span class="truncate">{p.club_name}</span>
                      </span>
                    </td>
                    <td class="r">
                      {#if isOwnClub}
                        <span class="text-[10px] font-bold uppercase text-[#8B96A2]">Eigener</span>
                      {:else if !canAfford}
                        <button
                          type="button"
                          disabled
                          title="Budget zu gering"
                          class="tr-buy-btn is-disabled">
                          Budget
                        </button>
                      {:else}
                        <button
                          type="button"
                          data-buy-player={p.id}
                          disabled={buyingId === p.id}
                          class="tr-buy-btn"
                          onclick={() => requestBuy(p)}>
                          {buyingId === p.id ? "…" : "Kaufen"}
                        </button>
                      {/if}
                    </td>
                  </tr>
                  {#if expanded}
                    <tr class="bg-black/45">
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
                  <tr>
                    <td colspan="9" class="py-6 text-center text-xs text-[#9AA4AE]">
                      Keine Spieler für diesen Filter gefunden.
                    </td>
                  </tr>
                {/each}
              </tbody>
            </table>
          </div>
        {:else}
          <!-- Transfer-Chronik -->
          <div class="tr-table-scroll scroll-y">
            {#if history.length > 0}
              <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                {#each history as t}
                  <div class="border border-[#2B333B] bg-[#12161B] p-2.5 text-xs">
                    <div class="flex items-center justify-between gap-2">
                      <strong class="truncate text-[#F4F6F8]">{t.player_name}</strong>
                      <span class="fs27-chip nv-num">ST {t.matchday}</span>
                    </div>
                    <div class="mt-1 truncate text-[11px] text-[#9AA4AE]">
                      {clubName(t.from_club)} → {clubName(t.to_club)}
                    </div>
                    <div class="nv-num mt-1 font-extrabold text-[#76B900]">
                      {t.fee === 0 ? "Ablösefrei (0 €)" : eur(t.fee)}
                    </div>
                  </div>
                {/each}
              </div>
            {:else}
              <p class="py-8 text-center text-xs text-[#9AA4AE]">
                Noch keine Transfers in dieser Saison getätigt.
              </p>
            {/if}
          </div>
        {/if}
      </div>
    </div>
  {/if}
</section>

<!-- 2-Schritt-Kaufbestätigung -->
{#if confirmBuyPlayer && selectedBuyerClub}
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
    <div class="relative w-full max-w-md border border-[#76B900] bg-[#14181D] p-5 text-[#F4F6F8]">
      <span class="absolute top-0 left-0 size-3 bg-[#76B900]" aria-hidden="true"></span>
      <p class="fs27-kicker">Transfer bestätigen</p>
      <h3 id="confirm-buy-title" class="mt-1 text-lg font-extrabold text-[#F4F6F8]">
        {target.name} verpflichten?
      </h3>
      <p class="mt-1 text-xs text-[#9AA4AE]">
        {target.position} · Stärke {target.overall} · von <strong class="text-white">{target.club_name}</strong> zu
        <strong class="text-white">{selectedBuyerClub.name}</strong>
      </p>

      <div class="nv-num mt-4 space-y-1.5 border border-[#2B333B] bg-[#0E1115] p-3 text-xs">
        <div class="flex justify-between">
          <span class="text-[#9AA4AE]">Ablöse</span>
          <strong class="text-[#76B900]">
            {target.transfer_fee === 0 ? "Ablösefrei (0 €)" : eur(target.transfer_fee)}
          </strong>
        </div>
        <div class="flex justify-between">
          <span class="text-[#9AA4AE]">Aktuelles Budget</span>
          <span>{eur(selectedBuyerClub.budget)}</span>
        </div>
        <div class="flex justify-between border-t border-[#2B333B] pt-1.5">
          <span class="text-[#9AA4AE]">Restbudget danach</span>
          <strong class="text-white">{eur(afterBudget)}</strong>
        </div>
      </div>

      <div class="mt-4 flex justify-end gap-2">
        <button type="button" class="fs27-btn-flat" onclick={() => (confirmBuyPlayer = null)}>
          Abbrechen
        </button>
        <button
          bind:this={confirmBuyBtn}
          type="button"
          data-testid="confirm-buy-btn"
          class="fs27-cta min-h-10 px-5 py-2 text-xs"
          onclick={confirmBuy}>
          Kauf bestätigen
        </button>
      </div>
    </div>
  </div>
{/if}

{#if toastMessage}
  <div
    class="fixed right-4 bottom-4 left-4 z-40 mx-auto max-w-md border border-[#76B900] bg-[#111a06] p-3.5 text-xs text-[#F4F6F8] sm:left-auto"
    role="status"
    aria-live="polite"
    data-testid="transfer-toast">
    <div class="flex items-start justify-between gap-3">
      <div class="min-w-0 space-y-0.5">
        <p class="font-bold">{toastMessage}</p>
        {#if toastBudget}
          <p class="nv-num font-extrabold text-[#76B900]">Neues Restbudget: {toastBudget}</p>
        {/if}
      </div>
      <button
        type="button"
        class="fs27-btn-flat min-h-8 px-2 text-[10px]"
        onclick={() => {
          toastMessage = "";
          toastBudget = "";
        }}>
        OK
      </button>
    </div>
  </div>
{/if}

<style>
  .tr-wrap {
    width: 100%;
    max-width: 980px;
    margin: 0 auto;
  }

  .club-modal {
    width: 100%;
    max-width: 540px;
    margin: 0 auto;
    background: rgba(20, 24, 29, 0.96);
    border: 1px solid #76b900;
    padding: 18px 20px;
    clip-path: polygon(12px 0, 100% 0, 100% 100%, 0 100%, 0 12px);
  }

  .club-pick-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 6px;
    max-height: 255px;
    padding-right: 4px;
    margin-bottom: 12px;
  }

  .club-opt {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 8px 10px;
    background: #12161b;
    border: 1px solid #2b333b;
    color: #e3e8ee;
    font-size: 11.5px;
    text-align: left;
    cursor: pointer;
    transition: border-color 140ms ease, background-color 140ms ease;
  }

  .club-opt:hover {
    border-color: #76b900;
  }

  .club-opt-budget {
    font-weight: 800;
    color: #76b900;
    white-space: nowrap;
    flex-shrink: 0;
  }

  .club-opt.is-active {
    background: #76b900;
    border-color: #8ee000;
    color: #0b0d0f;
  }

  .club-opt.is-active .club-opt-budget {
    color: #0b0d0f;
  }

  .tr-confirm-club {
    display: block;
    width: 100%;
    padding: 10px 14px;
    background: #76b900;
    border: 1px solid #8ee000;
    color: #0b0d0f;
    font-size: 12.5px;
    font-weight: 900;
    letter-spacing: 0.07em;
    text-transform: uppercase;
    cursor: pointer;
  }

  .tr-confirm-club:disabled {
    background: #232a31;
    border-color: #35404b;
    color: #7d8792;
    cursor: not-allowed;
  }

  .tr-split {
    display: grid;
    grid-template-columns: 265px minmax(0, 1fr);
    gap: 12px;
    align-items: start;
  }

  .tr-budget-box {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 6px 9px;
    margin-bottom: 10px;
    background: rgba(118, 185, 0, 0.12);
    border: 1px solid rgba(118, 185, 0, 0.45);
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #cfd6dd;
  }

  .tr-field {
    margin-bottom: 8px;
  }

  .tr-lbl {
    display: block;
    font-size: 9.5px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #9aa4ae;
    margin-bottom: 3px;
  }

  .tr-input {
    width: 100%;
    min-height: 34px;
    padding: 5px 8px;
    background: #101418;
    border: 1px solid #2b333b;
    color: #f4f6f8;
    font-size: 11.5px;
  }

  .tr-input:focus {
    border-color: #76b900;
    outline: none;
  }

  .tr-expiring-btn {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 7px 9px;
    background: #111519;
    border: 1px solid #2b333b;
    color: #cfd6dd;
    font-size: 10.5px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    cursor: pointer;
  }

  .tr-expiring-btn .dot-ind {
    width: 8px;
    height: 8px;
    background: #f59e0b;
    flex-shrink: 0;
  }

  .tr-expiring-btn.is-on {
    background: #76b900;
    border-color: #76b900;
    color: #0b0d0f;
  }

  .tr-expiring-btn.is-on .dot-ind {
    background: #0b0d0f;
  }

  .tr-search-btn {
    min-height: 36px;
    padding: 6px 12px;
    background: #76b900;
    border: 1px solid #88d100;
    color: #0b0d0f;
    font-size: 11.5px;
    font-weight: 900;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    cursor: pointer;
  }

  .tr-results-pane {
    min-width: 0;
  }

  .tr-table-scroll {
    max-height: min(430px, calc(100dvh - 280px));
    min-height: 240px;
  }

  .tr-sort-btn {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    background: transparent;
    border: 0;
    padding: 0;
    color: #9aa4ae;
    font: inherit;
    cursor: pointer;
  }

  .tr-sort-btn.is-num {
    margin-left: auto;
    justify-content: flex-end;
  }

  .tr-sort-btn.is-active,
  .tr-sort-btn:hover {
    color: #76b900;
  }

  .tr-name-btn {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    background: transparent;
    border: 0;
    padding: 1px 0;
    color: #f4f6f8;
    font: inherit;
    font-weight: 700;
    cursor: pointer;
    text-align: left;
  }

  .tr-name-btn:hover {
    color: #76b900;
  }

  .tr-buy-btn {
    padding: 3px 8px;
    background: #76b900;
    border: 1px solid #76b900;
    color: #0b0d0f;
    font-size: 10px;
    font-weight: 900;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    cursor: pointer;
  }

  .tr-buy-btn.is-disabled {
    background: #232a31;
    border-color: #35404b;
    color: #8b96a2;
    cursor: not-allowed;
  }

  @media (max-width: 900px) {
    .tr-split {
      grid-template-columns: 1fr;
    }
  }

  @media (max-width: 520px) {
    .club-pick-grid {
      grid-template-columns: 1fr;
    }
  }
</style>
