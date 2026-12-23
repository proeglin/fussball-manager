<script lang="ts">
  import CompLogo from "../lib/CompLogo.svelte";
  import TrophyLogo from "../lib/TrophyLogo.svelte";
  import { api, type CatalogEntry, type Overview, type Selection } from "../lib/api";
  import { sceneBackgroundUrl } from "../lib/backgrounds";
  import { metaFor, sortCups } from "../lib/competitionMeta";

  let {
    current,
    canCancel = false,
    onstart,
    oncancel,
  }: {
    current: Overview | null;
    canCancel?: boolean;
    onstart: (o: Overview) => void;
    oncancel?: () => void;
  } = $props();

  let step = $state<1 | 2>(1);
  let catalog = $state<CatalogEntry[]>([]);
  let chosen = $state<Record<string, boolean>>({});
  let focusedId = $state<string>("");
  let error = $state("");
  let busy = $state(false);

  api
    .catalog()
    .then((c) => {
      catalog = c;
      const prev = current
        ? new Set([...current.selection.leagues, ...current.selection.competitions])
        : null;
      chosen = Object.fromEntries(c.map((e) => [e.id, prev ? prev.has(e.id) : true]));
      const firstLeague = c.find((e) => e.kind === "league");
      if (firstLeague) focusedId = firstLeague.id;
    })
    .catch((e) => (error = String(e)));

  const leagues = $derived(catalog.filter((e) => e.kind === "league"));
  const cups = $derived(
    sortCups(
      catalog.filter((e) => e.kind === "cup"),
      (e) => e.id,
      (e) => e.name,
    ),
  );
  const activeList = $derived(step === 1 ? leagues : cups);
  const selectedLeaguesCount = $derived(leagues.filter((e) => chosen[e.id]).length);
  const selectedCupsCount = $derived(cups.filter((e) => chosen[e.id]).length);
  const totalSelected = $derived(selectedLeaguesCount + selectedCupsCount);

  $effect(() => {
    const list = activeList;
    if (list.length > 0 && !list.some((e) => e.id === focusedId)) {
      focusedId = list[0].id;
    }
  });

  const focusedEntry = $derived(
    activeList.find((e) => e.id === focusedId) ?? activeList[0] ?? null,
  );
  const focusedMeta = $derived(
    focusedEntry ? metaFor(focusedEntry.id, focusedEntry.kind) : null,
  );

  const bgUrl = $derived(sceneBackgroundUrl(step === 1 ? "wizard-leagues" : "wizard-cups"));

  function setAll(kind: "league" | "cup", on: boolean) {
    for (const e of catalog) {
      if (e.kind === kind) chosen[e.id] = on;
    }
  }

  function toggleItem(entry: CatalogEntry) {
    focusedId = entry.id;
    chosen[entry.id] = !chosen[entry.id];
  }

  function goStep(next: 1 | 2) {
    step = next;
    const list = next === 1 ? leagues : cups;
    if (list.length > 0) focusedId = list[0].id;
  }

  async function start() {
    if (busy || totalSelected === 0) return;
    const selection: Selection = {
      leagues: leagues.filter((e) => chosen[e.id]).map((e) => e.id),
      competitions: cups.filter((e) => chosen[e.id]).map((e) => e.id),
    };
    busy = true;
    error = "";
    try {
      onstart(await api.newGame(Math.floor(Math.random() * 1e9), selection));
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }
</script>

<div
  class="fs27-stage wiz-stage"
  data-testid="fs27-wizard"
  data-wizard-step={step}
  style="background-image: radial-gradient(ellipse at 50% 42%, rgba(10,12,15,0.44) 0%, rgba(10,12,15,0.88) 100%), url('{bgUrl}');">
  <div class="wiz-shell">
    <!-- Top Step Banner (wie Referenzbild #2) -->
    <header class="wiz-header">
      <div class="wiz-step-plaque">
        <div class="wiz-step-kicker">NEUE SAISON 2026/27</div>
        <div class="wiz-stepper" role="tablist" aria-label="Assistent-Schritte">
          <button
            type="button"
            role="tab"
            aria-selected={step === 1}
            class="wiz-step-dot {step === 1 ? 'is-on' : 'is-done'}"
            onclick={() => goStep(1)}>
            1
          </button>
          <span class="wiz-step-line {step === 2 ? 'is-on' : ''}" aria-hidden="true"></span>
          <button
            type="button"
            role="tab"
            aria-selected={step === 2}
            class="wiz-step-dot {step === 2 ? 'is-on' : ''}"
            onclick={() => goStep(2)}>
            2
          </button>
          <span class="wiz-step-caption">
            {step === 1 ? "Schritt 1 · Ligen" : "Schritt 2 · Pokale & Wettbewerbe"}
          </span>
        </div>
      </div>

      <div class="wiz-logo" aria-hidden="true">
        <span class="w">FS</span><span class="g">27</span>
      </div>
    </header>

    {#if error}
      <p class="mb-3 border border-nv-error bg-nv-error/15 px-4 py-2.5 text-sm font-bold text-nv-on-dark">
        {error}
      </p>
    {/if}

    <!-- Section Label Strip + Alle/Keine Quick Controls -->
    <div class="wiz-subbar">
      <div class="wiz-tab-strip">
        {step === 1 ? "Ligen auswählen" : "Pokale & Wettbewerbe auswählen"}
      </div>
      <div class="wiz-quick-actions">
        <span class="fs27-chip fs27-chip-on nv-num">
          {step === 1
            ? `${selectedLeaguesCount} / ${leagues.length} Ligen`
            : `${selectedCupsCount} / ${cups.length} Pokale`}
        </span>
        <button
          type="button"
          class="fs27-btn-flat min-h-8 px-2.5 py-1 text-[10.5px]"
          onclick={() => setAll(step === 1 ? "league" : "cup", true)}>
          Alle
        </button>
        <button
          type="button"
          class="fs27-btn-flat min-h-8 px-2.5 py-1 text-[10.5px]"
          onclick={() => setAll(step === 1 ? "league" : "cup", false)}>
          Keine
        </button>
      </div>
    </div>

    <!-- 2-Spalten Flat-Split: Links Kachel-Grid | Rechts Detail-Vorschau -->
    <div class="wiz-body">
      <div class="wiz-grid-wrap" data-testid={step === 1 ? "wizard-leagues-grid" : "wizard-cups-grid"}>
        <div class="wiz-grid">
          {#each activeList as entry (entry.id)}
            {@const isSelected = chosen[entry.id] ?? false}
            {@const isFocused = focusedEntry?.id === entry.id}
            <button
              type="button"
              role="checkbox"
              aria-checked={isSelected}
              data-comp-id={entry.id}
              class="wiz-tile {isSelected ? 'is-selected' : ''} {isFocused ? 'is-focused' : ''}"
              onmouseenter={() => (focusedId = entry.id)}
              onfocus={() => (focusedId = entry.id)}
              onclick={() => toggleItem(entry)}>
              <span class="wiz-tile-check" aria-hidden="true">
                {#if isSelected}✓{/if}
              </span>
              <span class="wiz-tile-logo">
                <CompLogo id={entry.id} size={38} framed />
              </span>
              <span class="wiz-tile-name">{entry.name}</span>
              <span class="wiz-tile-country">{entry.country}</span>
            </button>
          {/each}
        </div>
      </div>

      <!-- Rechte Detail-Vorschau (abgeschrägte rechte obere Ecke wie Referenzbild #2) -->
      <aside class="wiz-detail" aria-label="Wettbewerbs-Vorschau">
        <div class="wiz-detail-top">
          <div class="min-w-0 flex-1">
            <div class="fs27-kicker">
              {step === 1 ? "Schritt 1 von 2 · Liga-Konfiguration" : "Schritt 2 von 2 · Pokal-Konfiguration"}
            </div>
            <h2 class="wiz-detail-title">
              {step === 1 ? "LIGEN AUSWÄHLEN" : "POKALE & WETTBEWERBE"}
            </h2>
            {#if focusedEntry}
              <div class="wiz-detail-focus">
                <span class="wiz-pin" aria-hidden="true">●</span>
                <span>{focusedEntry.name}</span>
                <span class="wiz-detail-country">· {focusedEntry.country}</span>
              </div>
            {/if}
          </div>

          {#if focusedEntry}
            <div class="wiz-detail-emblem">
              <CompLogo id={focusedEntry.id} size={52} framed />
              <div class="mt-1.5 flex justify-center">
                <TrophyLogo id={focusedEntry.id} size={34} title={focusedEntry.name} />
              </div>
            </div>
          {/if}
        </div>

        {#if focusedEntry && focusedMeta}
          <div class="wiz-detail-desc">
            <p>{focusedMeta.summary}</p>
            <div class="wiz-detail-meta">
              <span class="fs27-chip">{focusedEntry.kind === "league" ? "Liga" : "Pokal / Wettbewerb"}</span>
              <span class="fs27-chip">Kürzel: {focusedMeta.code}</span>
              <span class="fs27-chip {chosen[focusedEntry.id] ? 'fs27-chip-on' : ''}">
                {chosen[focusedEntry.id] ? "Ausgewählt" : "Nicht aktiv"}
              </span>
            </div>
          </div>
        {/if}

        <div class="wiz-detail-summary">
          <div class="wiz-sum-row">
            <span>Aktive Ligen</span>
            <strong class="nv-num text-[#76B900]">{selectedLeaguesCount} / {leagues.length}</strong>
          </div>
          <div class="wiz-sum-row">
            <span>Aktive Pokale &amp; Europapokale</span>
            <strong class="nv-num text-[#76B900]">{selectedCupsCount} / {cups.length}</strong>
          </div>
          <p class="wiz-sum-hint">
            Kacheln anklicken zum Ein- oder Ausschalten. Nur gewählte Wettbewerbe werden simuliert.
          </p>
        </div>

        <div class="wiz-actions">
          {#if step === 1}
            {#if oncancel}
              <button
                type="button"
                class="fs27-btn-flat"
                data-testid="wizard-back-start-btn"
                onclick={() => oncancel?.()}>
                ◀ {canCancel ? "Abbrechen" : "Startscreen"}
              </button>
            {/if}
            <button
              type="button"
              class="fs27-cta ml-auto"
              data-testid="wizard-next-cups-btn"
              onclick={() => goStep(2)}>
              Weiter zu Pokalen ▶
            </button>
          {:else}
            <button
              type="button"
              class="fs27-btn-flat"
              data-testid="wizard-prev-leagues-btn"
              onclick={() => goStep(1)}>
              ◀ Ligen
            </button>
            <button
              type="button"
              class="fs27-cta ml-auto"
              data-testid="wizard-start-season-btn"
              disabled={busy || totalSelected === 0}
              onclick={start}>
              {busy ? "Starte Saison …" : `Saison starten (${totalSelected}) ▶`}
            </button>
          {/if}
        </div>
      </aside>
    </div>
  </div>
</div>

<style>
  .wiz-stage {
    padding: 18px 22px 24px 22px;
    justify-content: center;
  }

  .wiz-shell {
    width: 100%;
    max-width: 980px;
    margin: 0 auto;
    display: flex;
    flex-direction: column;
  }

  .wiz-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 16px;
  }

  .wiz-step-plaque {
    background: rgba(20, 24, 29, 0.92);
    border: 1px solid #2b333b;
    padding: 8px 24px 9px 14px;
    clip-path: polygon(0 0, 100% 0, calc(100% - 16px) 100%, 0 100%);
  }

  .wiz-step-kicker {
    font-size: 11px;
    font-weight: 800;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: #d6dce2;
    margin-bottom: 6px;
  }

  .wiz-stepper {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .wiz-step-dot {
    width: 24px;
    height: 24px;
    border-radius: 9999px;
    border: 1px solid #48535e;
    background: #14181d;
    color: #9aa4ae;
    font-size: 11px;
    font-weight: 900;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .wiz-step-dot.is-done {
    border-color: #76b900;
    color: #76b900;
  }

  .wiz-step-dot.is-on {
    background: #76b900;
    border-color: #76b900;
    color: #0b0d0f;
  }

  .wiz-step-line {
    width: 34px;
    height: 2px;
    background: #35404b;
  }

  .wiz-step-line.is-on {
    background: #76b900;
  }

  .wiz-step-caption {
    margin-left: 6px;
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #9aa4ae;
  }

  .wiz-logo {
    font-size: 28px;
    font-weight: 900;
    font-style: italic;
    line-height: 1;
    text-shadow: 2px 2px 0 #000;
    user-select: none;
  }

  .wiz-logo .w {
    color: #f4f6f8;
  }
  .wiz-logo .g {
    color: #76b900;
  }

  .wiz-subbar {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 6px;
  }

  .wiz-tab-strip {
    background: rgba(34, 41, 49, 0.96);
    border: 1px solid #35404b;
    border-bottom-color: #76b900;
    padding: 6px 26px 6px 14px;
    font-size: 12px;
    font-weight: 800;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: #f4f6f8;
    clip-path: polygon(0 0, calc(100% - 14px) 0, 100% 100%, 0 100%);
  }

  .wiz-quick-actions {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .wiz-body {
    display: grid;
    grid-template-columns: minmax(0, 1.15fr) minmax(0, 0.85fr);
    gap: 8px;
    align-items: stretch;
  }

  .wiz-grid-wrap {
    background: rgba(14, 17, 21, 0.9);
    border: 1px solid #2b333b;
    max-height: min(460px, calc(100dvh - 230px));
    min-height: 320px;
    overflow-y: auto;
    padding: 4px;
  }

  .wiz-grid {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 4px;
  }

  .wiz-tile {
    position: relative;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 6px;
    min-height: 118px;
    padding: 12px 8px 10px 8px;
    background: rgba(24, 29, 35, 0.94);
    border: 1px solid #2b333b;
    color: #cfd6dd;
    cursor: pointer;
    user-select: none;
    transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease;
  }

  .wiz-tile:hover {
    border-color: #76b900;
  }

  .wiz-tile.is-selected {
    background: rgba(31, 46, 12, 0.94);
    border-color: rgba(118, 185, 0, 0.72);
    color: #f4f6f8;
    box-shadow: inset 0 3px 0 #76b900;
  }

  .wiz-tile.is-focused.is-selected {
    background: #76b900;
    border-color: #8ee000;
    color: #0b0d0f;
  }

  .wiz-tile.is-focused:not(.is-selected) {
    border-color: #f4f6f8;
  }

  .wiz-tile-check {
    position: absolute;
    top: 6px;
    right: 6px;
    width: 18px;
    height: 18px;
    border: 1px solid #48535e;
    background: rgba(10, 12, 15, 0.65);
    color: #0b0d0f;
    font-size: 11px;
    font-weight: 900;
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .wiz-tile.is-selected .wiz-tile-check {
    background: #76b900;
    border-color: #76b900;
    color: #0b0d0f;
  }

  .wiz-tile.is-focused.is-selected .wiz-tile-check {
    background: #0b0d0f;
    border-color: #0b0d0f;
    color: #76b900;
  }

  .wiz-tile-logo {
    display: inline-flex;
    align-items: center;
    justify-content: center;
  }

  .wiz-tile-name {
    font-size: 11.5px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.03em;
    line-height: 1.2;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    display: -webkit-box;
    line-clamp: 2;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  .wiz-tile-country {
    font-size: 10px;
    color: #9aa4ae;
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .wiz-tile.is-focused.is-selected .wiz-tile-country {
    color: #0b0d0f;
    opacity: 0.82;
    font-weight: 700;
  }

  .wiz-detail {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
    gap: 14px;
    background: rgba(20, 24, 29, 0.95);
    border: 1px solid #35404b;
    padding: 18px 20px;
    clip-path: polygon(0 0, calc(100% - 18px) 0, 100% 18px, 100% 100%, 0 100%);
  }

  .wiz-detail-top {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 14px;
  }

  .wiz-detail-title {
    margin: 0;
    font-size: 24px;
    font-weight: 900;
    letter-spacing: 0.04em;
    text-transform: uppercase;
    line-height: 1.05;
    color: #f4f6f8;
  }

  .wiz-detail-focus {
    margin-top: 8px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #76b900;
  }

  .wiz-detail-country {
    color: #9aa4ae;
    font-weight: 700;
  }

  .wiz-pin {
    font-size: 10px;
  }

  .wiz-detail-emblem {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 8px;
    background: rgba(11, 13, 15, 0.72);
    border: 1px solid #2b333b;
  }

  .wiz-detail-desc {
    border-top: 1px solid #2b333b;
    padding-top: 12px;
    font-size: 13px;
    line-height: 1.45;
    color: #d6dce2;
  }

  .wiz-detail-desc p {
    margin: 0 0 10px 0;
  }

  .wiz-detail-meta {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .wiz-detail-summary {
    background: rgba(11, 13, 15, 0.65);
    border: 1px solid #2b333b;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .wiz-sum-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    font-size: 12px;
    color: #cfd6dd;
  }

  .wiz-sum-hint {
    margin: 4px 0 0 0;
    font-size: 11px;
    color: #8b96a2;
  }

  .wiz-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px;
    padding-top: 4px;
  }

  @media (max-width: 820px) {
    .wiz-body {
      grid-template-columns: 1fr;
    }
    .wiz-grid-wrap {
      max-height: 310px;
      min-height: 220px;
    }
  }

  @media (max-width: 520px) {
    .wiz-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
