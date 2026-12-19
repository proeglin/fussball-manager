<script lang="ts">
  import { tick } from "svelte";
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import type {
    AchievementCategory,
    AchievementOverviewEntry,
    AchievementsOverview,
    CardRarity,
  } from "./api";
  import { formatTimestamp } from "./storage";

  let {
    overview,
    initialSelectedId = null,
    onclose,
  }: {
    overview: AchievementsOverview;
    initialSelectedId?: string | null;
    onclose: () => void;
  } = $props();

  type StatusFilter = "all" | "unlocked" | "locked";
  let statusFilter = $state<StatusFilter>("all");
  let categoryFilter = $state<"all" | AchievementCategory>("all");
  let rarityFilter = $state<"all" | CardRarity>("all");
  let selectedId = $state<string | null>(null);
  let detailOverlayEl = $state<HTMLDivElement | null>(null);
  let detailCloseBtn = $state<HTMLButtonElement | null>(null);
  let lastFocusedCardEl: HTMLElement | null = null;

  function openDetail(id: string) {
    lastFocusedCardEl = (document.activeElement as HTMLElement | null) ?? null;
    selectedId = id;
  }

  function closeDetail() {
    const returnTarget = lastFocusedCardEl;
    selectedId = null;
    lastFocusedCardEl = null;
    tick().then(() => {
      if (returnTarget && returnTarget.isConnected) {
        returnTarget.scrollIntoView({ block: "nearest" });
        returnTarget.focus({ preventScroll: true });
      }
    });
  }

  function handleDetailKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeDetail();
      return;
    }
    if (e.key === "Tab" && detailOverlayEl) {
      const focusables = Array.from(
        detailOverlayEl.querySelectorAll<HTMLElement>(
          'button:not([disabled]), a[href], input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])',
        ),
      ).filter((el) => el.offsetParent !== null);
      if (focusables.length === 0) {
        e.preventDefault();
        return;
      }
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      const active = document.activeElement as HTMLElement | null;
      if (e.shiftKey) {
        if (!active || active === first || !detailOverlayEl.contains(active)) {
          e.preventDefault();
          last.focus();
        }
      } else {
        if (!active || active === last || !detailOverlayEl.contains(active)) {
          e.preventDefault();
          first.focus();
        }
      }
    }
  }

  $effect(() => {
    if (selectedId) {
      tick().then(() => {
        detailCloseBtn?.focus();
      });
    }
  });

  $effect(() => {
    if (initialSelectedId) {
      selectedId = initialSelectedId;
    }
  });

  const categories: { id: "all" | AchievementCategory; label: string }[] = [
    { id: "all", label: "Alle Kategorien" },
    { id: "season", label: "Saison" },
    { id: "matchday", label: "Spieltag" },
    { id: "transfer_market", label: "Transfermarkt" },
    { id: "statistics", label: "Statistiken" },
    { id: "tournaments", label: "Historische Turniere" },
    { id: "editor", label: "Editor" },
    { id: "secret", label: "Geheimnis" },
  ];

  const rarities: { id: "all" | CardRarity; label: string }[] = [
    { id: "all", label: "Alle Seltenheiten" },
    { id: "common", label: "Standard" },
    { id: "rare", label: "Selten" },
    { id: "epic", label: "Episch" },
    { id: "legend", label: "Legende" },
  ];

  const lockedCount = $derived(Math.max(0, overview.total_count - overview.unlocked_count));
  const progressPct = $derived(
    overview.total_count > 0 ? Math.round((overview.unlocked_count / overview.total_count) * 100) : 0,
  );

  const filteredEntries = $derived(
    overview.entries.filter((entry) => {
      if (statusFilter === "unlocked" && !entry.unlocked) return false;
      if (statusFilter === "locked" && entry.unlocked) return false;
      if (categoryFilter !== "all" && entry.category !== categoryFilter) return false;
      if (rarityFilter !== "all" && entry.rarity !== rarityFilter) return false;
      return true;
    }),
  );

  const selectedEntry = $derived<AchievementOverviewEntry | null>(
    selectedId ? (overview.entries.find((e) => e.id === selectedId) ?? null) : null,
  );

  function pad2(n: number): string {
    return String(n).padStart(2, "0");
  }

  function rarityBorderClass(rarity: CardRarity): string {
    switch (rarity) {
      case "legend":
        return "border-nv-primary";
      case "epic":
        return "border-nv-warning-bright";
      case "rare":
        return "border-[#60a5fa]";
      default:
        return "border-nv-hairline-strong";
    }
  }

  function rarityAccentBg(rarity: CardRarity): string {
    switch (rarity) {
      case "legend":
        return "bg-nv-primary";
      case "epic":
        return "bg-nv-warning-bright";
      case "rare":
        return "bg-[#60a5fa]";
      default:
        return "bg-nv-hairline-strong";
    }
  }

  function rarityBadgeClass(rarity: CardRarity): string {
    switch (rarity) {
      case "legend":
        return "border-nv-primary/60 bg-nv-primary/15 text-nv-primary";
      case "epic":
        return "border-nv-warning-bright/60 bg-nv-warning-bright/15 text-nv-warning-bright";
      case "rare":
        return "border-[#60a5fa]/60 bg-[#60a5fa]/15 text-[#93c5fd]";
      default:
        return "border-white/20 bg-white/5 text-nv-ash";
    }
  }

  function cardArtworkUrl(path?: string | null): string | null {
    if (!path) return null;
    const trimmed = path.trim();
    if (!trimmed) return null;
    if (/^https?:\/\//i.test(trimmed) || trimmed.startsWith("/")) return trimmed;
    const base = import.meta.env.BASE_URL || "/";
    return `${base.replace(/\/$/, "")}/${trimmed.replace(/^\//, "")}`;
  }

  function resetFilters() {
    statusFilter = "all";
    categoryFilter = "all";
    rarityFilter = "all";
  }
</script>

<Dialog
  open
  onOpenChange={(d) => {
    if (!d.open) {
      if (selectedId) {
        closeDetail();
      } else {
        onclose();
      }
    }
  }}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/85" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-[94dvh] w-full max-w-6xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark">
        <span class="absolute top-0 left-0 z-10 size-3 bg-nv-primary" aria-hidden="true"></span>

        <!-- Kopfzeile -->
        <header class="border-b border-white/15 bg-[#111111] px-4 py-4 md:px-6">
          <div class="flex items-start justify-between gap-4">
            <div class="min-w-0 flex-1">
              <div class="flex flex-wrap items-center gap-x-3 gap-y-1">
                <Dialog.Title class="text-xl font-bold tracking-tight text-nv-on-dark md:text-2xl">
                  Achievements &amp; Sammelkarten
                </Dialog.Title>
                <span
                  class="nv-badge nv-num border border-nv-primary/50 bg-nv-primary/15 text-nv-primary"
                  data-testid="achievements-progress-badge">
                  {overview.unlocked_count} / {overview.total_count} entdeckt
                </span>
              </div>
              <Dialog.Description class="mt-1 text-xs text-nv-ash">
                Spielstandübergreifendes Sammelalbum · Entdecke versteckte Achievements für exklusive digitale Sammelkarten.
              </Dialog.Description>

              <!-- NVIDIA-Grüner Fortschrittsbalken -->
              <div class="mt-3 flex items-center gap-3">
                <div
                  class="h-2 flex-1 overflow-hidden rounded-[1px] border border-white/10 bg-[#1a1a1a]"
                  role="progressbar"
                  aria-valuenow={overview.unlocked_count}
                  aria-valuemin={0}
                  aria-valuemax={overview.total_count}
                  aria-label="Fortschritt Achievements und Sammelkarten">
                  <div
                    class="h-full bg-nv-primary transition-[width] duration-300"
                    style="width: {progressPct}%">
                  </div>
                </div>
                <span class="nv-num shrink-0 text-xs font-bold text-nv-ash">{progressPct}%</span>
              </div>
            </div>

            <Dialog.CloseTrigger
              class="nv-btn-neutral size-11 shrink-0 p-0 text-lg"
              aria-label="Schließen"
              onclick={() => {
                selectedId = null;
                onclose();
              }}>
              <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
              </svg>
            </Dialog.CloseTrigger>
          </div>
        </header>

        <!-- Filterleiste -->
        <div
          class="flex flex-wrap items-center justify-between gap-2.5 border-b border-white/10 bg-[#141414] px-4 py-3 md:px-6">
          <div class="flex flex-wrap items-center gap-1.5" role="group" aria-label="Status-Filter">
            <button
              type="button"
              class="touch rounded-[2px] border px-3 py-1.5 text-xs font-bold transition-colors {statusFilter === 'all'
                ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                : 'border-white/15 bg-[#1a1a1a] text-nv-on-dark hover:border-nv-hairline-strong'}"
              onclick={() => (statusFilter = "all")}>
              <span class="nv-num">Alle ({overview.total_count})</span>
            </button>
            <button
              type="button"
              class="touch rounded-[2px] border px-3 py-1.5 text-xs font-bold transition-colors {statusFilter === 'unlocked'
                ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                : 'border-white/15 bg-[#1a1a1a] text-nv-on-dark hover:border-nv-hairline-strong'}"
              onclick={() => (statusFilter = "unlocked")}>
              <span class="nv-num">Entdeckt ({overview.unlocked_count})</span>
            </button>
            <button
              type="button"
              class="touch rounded-[2px] border px-3 py-1.5 text-xs font-bold transition-colors {statusFilter === 'locked'
                ? 'border-nv-primary bg-nv-primary text-nv-on-primary'
                : 'border-white/15 bg-[#1a1a1a] text-nv-on-dark hover:border-nv-hairline-strong'}"
              onclick={() => (statusFilter = "locked")}>
              <span class="nv-num">Versteckt ({lockedCount})</span>
            </button>
          </div>

          <div class="flex flex-wrap items-center gap-2">
            <select
              class="nv-field py-2 text-xs font-bold"
              aria-label="Kategorie filtern"
              bind:value={categoryFilter}>
              {#each categories as cat}
                <option value={cat.id}>{cat.label}</option>
              {/each}
            </select>
            <select
              class="nv-field py-2 text-xs font-bold"
              aria-label="Seltenheit filtern"
              bind:value={rarityFilter}>
              {#each rarities as rar}
                <option value={rar.id}>{rar.label}</option>
              {/each}
            </select>
          </div>
        </div>

        <!-- 39-Karten-Sammelalbum -->
        <div class="scroll-y flex-1 p-4 md:p-6">
          {#if filteredEntries.length === 0}
            <div class="nv-subpanel flex flex-col items-center justify-center gap-3 px-6 py-12 text-center">
              <p class="text-sm font-bold text-nv-on-dark">Keine Sammelkarten für diesen Filter gefunden.</p>
              <p class="text-xs text-nv-ash">
                Passe Status-, Kategorie- oder Seltenheitsfilter an, um alle {overview.total_count} Karten zu sehen.
              </p>
              <button type="button" class="nv-btn-outline px-4 text-xs" onclick={resetFilters}>
                Filter zurücksetzen
              </button>
            </div>
          {:else}
            <div
              class="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5"
              data-testid="achievements-card-grid">
              {#each filteredEntries as entry (entry.id)}
                {@const artUrl = entry.unlocked ? cardArtworkUrl(entry.card.artwork_path) : null}
                {#if entry.unlocked}
                  <!-- Freigeschaltete digitale Sammelkarte -->
                  <button
                    type="button"
                    data-testid="achievement-card-{entry.id}"
                    class="group relative flex aspect-[5/7] scroll-my-6 flex-col overflow-hidden rounded-[2px] border {rarityBorderClass(entry.rarity)} bg-[#111111] p-2.5 text-left transition-colors hover:bg-[#161616]"
                    onfocus={(e) => e.currentTarget.scrollIntoView({ block: "nearest" })}
                    onclick={() => openDetail(entry.id)}>
                    <span
                      class="absolute top-0 left-0 size-2.5 {rarityAccentBg(entry.rarity)}"
                      aria-hidden="true"></span>

                    <div class="flex items-center justify-between gap-1 text-[11px] font-bold">
                      <span class="nv-num text-nv-ash">#{pad2(entry.number)}</span>
                      <span class="nv-badge border px-1.5 py-0.5 text-[10px] uppercase {rarityBadgeClass(entry.rarity)}">
                        {entry.rarity_label}
                      </span>
                    </div>

                    <!-- Artwork-Container -->
                    <div
                      class="relative my-2 flex flex-1 items-center justify-center overflow-hidden rounded-[1px] border border-white/10 bg-[#0a0a0a]">
                      {#if artUrl}
                        <img
                          src={artUrl}
                          alt={entry.card.title}
                          class="h-full w-full object-cover"
                          loading="lazy" />
                      {:else}
                        <div class="flex flex-col items-center justify-center gap-2 p-2 text-center">
                          <svg
                            viewBox="0 0 48 48"
                            class="size-11 text-nv-primary"
                            fill="none"
                            stroke="currentColor"
                            stroke-width="1.6"
                            aria-hidden="true">
                            <rect x="7" y="5" width="34" height="38" />
                            <path d="M15 15h18v9a9 9 0 0 1-18 0v-9z" />
                            <path d="M24 33v5M18 38h12" />
                          </svg>
                          <span class="nv-num text-[10px] font-bold tracking-widest uppercase text-nv-ash">
                            {entry.card.card_number}
                          </span>
                        </div>
                      {/if}
                    </div>

                    <!-- Kartentitel & Meta -->
                    <div class="space-y-1">
                      <p class="line-clamp-2 text-xs leading-snug font-bold text-nv-on-dark">
                        {entry.card.title}
                      </p>
                      <p class="truncate text-[11px] text-nv-ash">{entry.card.subtitle}</p>
                      <div class="flex items-center justify-between gap-1 pt-0.5 text-[10px] text-nv-stone">
                        <span class="truncate uppercase">{entry.category_label}</span>
                        <span class="nv-num shrink-0">{entry.card.card_number}</span>
                      </div>
                    </div>
                  </button>
                {:else}
                  <!-- Versteckte / gesperrte Kartenrückseite -->
                  <button
                    type="button"
                    data-testid="achievement-card-{entry.id}"
                    class="group relative flex aspect-[5/7] scroll-my-6 flex-col justify-between overflow-hidden rounded-[2px] border border-white/15 bg-[#111111] p-2.5 text-left transition-colors hover:border-nv-primary/70 hover:bg-[#151515]"
                    onfocus={(e) => e.currentTarget.scrollIntoView({ block: "nearest" })}
                    onclick={() => openDetail(entry.id)}>
                    <!-- Dezente Seltenheits-Kopfzeile -->
                    <span
                      class="absolute top-0 right-0 left-0 h-[2px] {rarityAccentBg(entry.rarity)} opacity-55 transition-opacity group-hover:opacity-100"
                      aria-hidden="true"></span>

                    <div class="flex items-center justify-between gap-1 pt-0.5 text-[11px] font-bold">
                      <span class="nv-num text-nv-on-dark">#{pad2(entry.number)}</span>
                      <span class="nv-num text-[10px] text-nv-stone">{entry.card.card_number}</span>
                    </div>

                    <!-- Geometrisches Kartenrückseiten-Emblem + Schloss -->
                    <div
                      class="relative my-2 flex flex-1 flex-col items-center justify-center rounded-[1px] border border-white/10 bg-[#0b0b0b] px-2">
                      <div
                        class="pointer-events-none absolute inset-2 border border-white/[0.06]"
                        aria-hidden="true"></div>
                      <svg
                        viewBox="0 0 36 36"
                        class="size-8 text-nv-stone transition-colors group-hover:text-nv-primary"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.7"
                        aria-hidden="true">
                        <rect x="8" y="16" width="20" height="14" />
                        <path d="M12 16v-4a6 6 0 0 1 12 0v4" />
                        <circle cx="18" cy="23" r="1.6" fill="currentColor" />
                      </svg>
                      <span class="mt-2 text-[11px] font-bold tracking-widest text-nv-ash">???</span>
                    </div>

                    <div class="space-y-1">
                      <p class="truncate text-[11px] font-bold text-nv-ash">??? · Verstecktes Achievement</p>
                      <div class="flex items-center justify-between gap-1">
                        <span class="truncate text-[10px] uppercase text-nv-stone">{entry.category_label}</span>
                        <span class="nv-badge border px-1.5 py-0 text-[10px] {rarityBadgeClass(entry.rarity)}">
                          {entry.rarity_label}
                        </span>
                      </div>
                    </div>
                  </button>
                {/if}
              {/each}
            </div>
          {/if}
        </div>

        <!-- Karten-Detailansicht (Inspektor-Overlay) -->
        {#if selectedEntry}
          {@const artUrl = selectedEntry.unlocked ? cardArtworkUrl(selectedEntry.card.artwork_path) : null}
          <div
            bind:this={detailOverlayEl}
            class="absolute inset-0 z-20 flex items-center justify-center bg-black/85 p-4 md:p-8"
            role="dialog"
            aria-modal="true"
            aria-label="Karten-Detailansicht"
            tabindex="-1"
            onkeydown={handleDetailKeydown}
            data-testid="achievement-detail-overlay">
            <div
              class="relative w-full {selectedEntry.unlocked ? 'max-w-2xl' : 'max-w-md'} rounded-[2px] border {selectedEntry.unlocked
                ? rarityBorderClass(selectedEntry.rarity)
                : 'border-nv-hairline-strong'} bg-nv-surface-elevated p-5 md:p-6">
              <span
                class="absolute top-0 left-0 size-3 {selectedEntry.unlocked
                  ? rarityAccentBg(selectedEntry.rarity)
                  : 'bg-nv-primary'}"
                aria-hidden="true"></span>

              <div class="flex items-start justify-between gap-3 border-b border-white/15 pb-3">
                <div class="min-w-0">
                  <p class="nv-num text-xs font-bold tracking-wider uppercase text-nv-ash">
                    #{pad2(selectedEntry.number)} / {overview.total_count} · {selectedEntry.category_label}
                  </p>
                  <h3 class="mt-1 text-lg font-bold text-nv-on-dark">
                    {selectedEntry.unlocked ? selectedEntry.card.title : "Verstecktes Achievement"}
                  </h3>
                </div>
                <button
                  bind:this={detailCloseBtn}
                  type="button"
                  class="nv-btn-neutral size-11 shrink-0 p-0"
                  aria-label="Detailansicht schließen"
                  onclick={closeDetail}>
                  <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
                    <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
                  </svg>
                </button>
              </div>

              {#if selectedEntry.unlocked}
                <div class="mt-5 grid gap-5 sm:grid-cols-[200px_1fr]">
                  <!-- Große digitale Sammelkarte -->
                  <div
                    class="relative mx-auto flex aspect-[5/7] w-full max-w-[200px] flex-col justify-between overflow-hidden rounded-[2px] border-2 {rarityBorderClass(selectedEntry.rarity)} bg-[#0d0d0d] p-3">
                    <div class="flex items-center justify-between text-xs font-bold">
                      <span class="nv-num text-nv-ash">{selectedEntry.card.card_number}</span>
                      <span class="nv-badge border text-[10px] uppercase {rarityBadgeClass(selectedEntry.rarity)}">
                        {selectedEntry.rarity_label}
                      </span>
                    </div>
                    <div
                      class="my-2 flex flex-1 items-center justify-center overflow-hidden rounded-[1px] border border-white/10 bg-[#141414]">
                      {#if artUrl}
                        <img src={artUrl} alt={selectedEntry.card.title} class="h-full w-full object-cover" />
                      {:else}
                        <svg
                          viewBox="0 0 48 48"
                          class="size-16 text-nv-primary"
                          fill="none"
                          stroke="currentColor"
                          stroke-width="1.6"
                          aria-hidden="true">
                          <rect x="7" y="5" width="34" height="38" />
                          <path d="M15 15h18v9a9 9 0 0 1-18 0v-9z" />
                          <path d="M24 33v5M18 38h12" />
                        </svg>
                      {/if}
                    </div>
                    <div>
                      <p class="text-sm font-bold text-nv-on-dark">{selectedEntry.card.title}</p>
                      <p class="text-xs text-nv-ash">{selectedEntry.card.subtitle}</p>
                    </div>
                  </div>

                  <!-- Achievement- & Kartendetails -->
                  <div class="flex flex-col justify-between gap-4">
                    <div class="space-y-3">
                      <div class="flex flex-wrap items-center gap-2">
                        <span class="nv-badge border {rarityBadgeClass(selectedEntry.rarity)}">
                          {selectedEntry.rarity_label}
                        </span>
                        <span class="nv-badge border border-white/15 bg-[#111111] text-nv-ash">
                          {selectedEntry.category_label}
                        </span>
                      </div>
                      <div>
                        <p class="text-xs font-bold tracking-wider uppercase text-nv-ash">Achievement</p>
                        <p class="mt-0.5 text-base font-bold text-nv-on-dark">{selectedEntry.title}</p>
                        {#if selectedEntry.description}
                          <p class="mt-1 text-sm text-nv-on-dark-mute">{selectedEntry.description}</p>
                        {/if}
                      </div>
                      {#if selectedEntry.card.flavor_text}
                        <blockquote class="border-l-2 border-nv-primary bg-[#111111] px-3 py-2 text-xs italic text-nv-ash">
                          {selectedEntry.card.flavor_text}
                        </blockquote>
                      {/if}
                    </div>

                    <div class="nv-subpanel flex flex-wrap items-center justify-between gap-2 px-3 py-2.5 text-xs">
                      <span class="text-nv-ash">Entdeckt am</span>
                      <span class="nv-num font-bold text-nv-on-dark">
                        {formatTimestamp(selectedEntry.unlocked_at_iso)}
                      </span>
                      {#if selectedEntry.context_note}
                        <span class="w-full border-t border-white/10 pt-1.5 text-[11px] text-nv-ash">
                          Kontext: <strong class="text-nv-on-dark">{selectedEntry.context_note}</strong>
                        </span>
                      {/if}
                    </div>
                  </div>
                </div>
              {:else}
                <!-- Kompakte Ansicht für gesperrte / versteckte Karte -->
                <div class="mt-5 space-y-4">
                  <div class="nv-subpanel flex items-center gap-4 p-4">
                    <div
                      class="flex size-16 shrink-0 items-center justify-center rounded-[2px] border border-white/15 bg-[#0b0b0b]">
                      <svg
                        viewBox="0 0 36 36"
                        class="size-8 text-nv-stone"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.8"
                        aria-hidden="true">
                        <rect x="8" y="16" width="20" height="14" />
                        <path d="M12 16v-4a6 6 0 0 1 12 0v4" />
                        <circle cx="18" cy="23" r="1.6" fill="currentColor" />
                      </svg>
                    </div>
                    <div class="min-w-0 space-y-1">
                      <div class="flex flex-wrap items-center gap-2">
                        <span class="nv-num text-sm font-bold text-nv-on-dark">
                          #{pad2(selectedEntry.number)} / {overview.total_count}
                        </span>
                        <span class="nv-badge border {rarityBadgeClass(selectedEntry.rarity)}">
                          {selectedEntry.rarity_label}
                        </span>
                      </div>
                      <p class="text-xs text-nv-ash">
                        Dieses Achievement ist noch versteckt. Entdecke es im Spielverlauf, um die exklusive digitale Sammelkarte freizuschalten.
                      </p>
                    </div>
                  </div>

                  {#if selectedEntry.hint}
                    <div class="rounded-[2px] border border-nv-primary/40 bg-nv-primary/10 px-3.5 py-2.5 text-xs">
                      <span class="font-bold uppercase text-nv-primary">Hinweis: </span>
                      <span class="text-nv-on-dark">{selectedEntry.hint}</span>
                    </div>
                  {/if}

                  <div class="flex justify-end">
                    <button type="button" class="nv-btn-neutral px-4 text-sm" onclick={closeDetail}>
                      Zurück zum Album
                    </button>
                  </div>
                </div>
              {/if}
            </div>
          </div>
        {/if}
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
