<script lang="ts">
  import { tick } from "svelte";
  import { fade } from "svelte/transition";
  import {
    api,
    authApi,
    backendName,
    type AchievementsOverview,
    type AdvanceSeasonResult,
    type AuthUser,
    type DevelopmentReportMeta,
    type LoadedSave,
    type Overview,
    type SaveSlotInfo,
    type UnlockedAchievementNotice,
  } from "./lib/api";
  import AchievementsModal from "./lib/AchievementsModal.svelte";
  import AchievementToast from "./lib/AchievementToast.svelte";
  import CardShowcaseModal from "./lib/CardShowcaseModal.svelte";
  import DevelopmentReportModal from "./lib/DevelopmentReportModal.svelte";
  import ImmersiveCardReveal from "./lib/ImmersiveCardReveal.svelte";
  import {
    categoryLabelFor,
    extractHistoricalBadge,
    rarityLabelFor,
    type CardShowcaseRequest,
    type ImmersiveRevealRequest,
    type OriginRect,
    type UnlockToastNotice,
  } from "./lib/cardAssets";
  import DlcModal from "./lib/DlcModal.svelte";
  import { clubKitsInstalled, initDlc, playerFacesInstalled } from "./lib/dlc";
  import EditorModal from "./lib/EditorModal.svelte";
  import LoginModal from "./lib/LoginModal.svelte";
  import SaveModal from "./lib/SaveModal.svelte";
  import SeasonEndModal from "./lib/SeasonEndModal.svelte";
  import SettingsModal from "./lib/SettingsModal.svelte";
  import SquadModal from "./lib/SquadModal.svelte";
  import { achievementsStorage, customDbStorage, saveStorage } from "./lib/storage";
  import Setup from "./screens/Setup.svelte";
  import Dashboard from "./screens/Dashboard.svelte";
  import Matchday from "./screens/Matchday.svelte";
  import Transfers from "./screens/Transfers.svelte";
  import Stats from "./screens/Stats.svelte";
  import HistoricalTournaments from "./screens/HistoricalTournaments.svelte";

  type Screen = "dashboard" | "matchday" | "transfers" | "stats";
  let authReady = $state(false);
  let currentUser = $state<AuthUser | null>(null);
  let screen = $state<Screen>("dashboard");
  let tournamentsMode = $state(false);
  let overview = $state<Overview | null>(null);
  let error = $state("");
  let autosaveNotice = $state("");
  let initializing = $state(false);
  let setup = $state(true);
  let hasActiveSeason = $state(false);
  let editorModalOpen = $state(false);
  let dlcModalOpen = $state(false);
  let settingsModalOpen = $state(false);
  let saveModalOpen = $state(false);
  let seasonEndModalOpen = $state(false);
  let developmentModalOpen = $state(false);
  let devClubModalId = $state<number | null>(null);
  let lastSeenDevReportId = $state(0);
  let developmentBanner = $state<DevelopmentReportMeta | null>(null);
  let achievementsModalOpen = $state(false);
  let achievementsInitialId = $state<string | null>(null);
  let achievementsOverview = $state<AchievementsOverview | null>(null);
  let achievementNotices = $state<UnlockToastNotice[]>([]);
  let activeAchievementNotice = $derived<UnlockToastNotice | null>(
    achievementNotices[0] ?? null,
  );
  let revealQueue = $state<ImmersiveRevealRequest[]>([]);
  let activeReveal = $derived<ImmersiveRevealRequest | null>(revealQueue[0] ?? null);
  let showcaseQueue = $state<CardShowcaseRequest[]>([]);
  let activeShowcase = $derived<CardShowcaseRequest | null>(
    activeReveal ? null : (showcaseQueue[0] ?? null),
  );
  let visibleAchievementNotice = $derived<UnlockToastNotice | null>(
    activeReveal || activeShowcase ? null : activeAchievementNotice,
  );
  let reopenAchievementsAfterReveal = $state<string | null>(null);
  let rolloverNotice = $state("");
  let autosaveInfo = $state<SaveSlotInfo | null>(null);
  let mainEl = $state<HTMLElement | null>(null);
  let lastViewKey = "";

  $effect(() => {
    const viewKey = `${initializing}|${setup}|${tournamentsMode}|${screen}`;
    if (initializing) {
      lastViewKey = viewKey;
      return;
    }
    if (lastViewKey && lastViewKey !== viewKey) {
      lastViewKey = viewKey;
      if (typeof window !== "undefined") {
        window.scrollTo({ top: 0, behavior: "instant" as ScrollBehavior });
      }
      tick().then(() => {
        mainEl?.focus({ preventScroll: true });
      });
    } else {
      lastViewKey = viewKey;
    }
  });

  function dismissAchievementNotice(id: string) {
    const idx = achievementNotices.findIndex((n) => n.id === id);
    if (idx < 0) return;
    achievementNotices = [
      ...achievementNotices.slice(0, idx),
      ...achievementNotices.slice(idx + 1),
    ];
  }

  function enqueueReveal(req: ImmersiveRevealRequest) {
    revealQueue = [...revealQueue, req];
  }

  function enqueueShowcase(req: CardShowcaseRequest) {
    showcaseQueue = [...showcaseQueue, req];
  }

  function maybeReopenAchievements() {
    if (
      revealQueue.length === 0 &&
      showcaseQueue.length === 0 &&
      reopenAchievementsAfterReveal !== null
    ) {
      const targetId = reopenAchievementsAfterReveal;
      reopenAchievementsAfterReveal = null;
      achievementsInitialId = targetId;
      achievementsModalOpen = true;
    }
  }

  function closeActiveReveal() {
    revealQueue = revealQueue.slice(1);
    maybeReopenAchievements();
  }

  function closeActiveShowcase() {
    showcaseQueue = showcaseQueue.slice(1);
    maybeReopenAchievements();
  }

  function showPreviewAchievementToast(notice: UnlockToastNotice) {
    const filtered = achievementNotices.filter(
      (n) => !(n.isPreview && n.id === notice.id),
    );
    achievementNotices = [{ ...notice, isPreview: true }, ...filtered];
  }

  function handleOpenAchievementToast(
    notice: UnlockToastNotice,
    originRect: OriginRect | null,
  ) {
    dismissAchievementNotice(notice.id);
    if (notice.card.reveal_video_path && notice.rarity !== "common") {
      enqueueReveal({
        achievementId: notice.id,
        card: notice.card,
        rarity: notice.rarity,
        rarityLabel: notice.rarityLabel || rarityLabelFor(notice.rarity),
        historicalBadge: notice.historicalBadge ?? extractHistoricalBadge(notice.card),
        userInitiated: true,
        isPreview: Boolean(notice.isPreview),
        originRect,
      });
    } else {
      enqueueShowcase({
        achievementId: notice.id,
        card: notice.card,
        rarity: notice.rarity,
        rarityLabel: notice.rarityLabel || rarityLabelFor(notice.rarity),
        categoryLabel: notice.categoryLabel || notice.card.subtitle,
        description: notice.description ?? null,
        isPreview: Boolean(notice.isPreview),
        fromAlbum: false,
        originRect,
      });
    }
  }

  function pushAchievementNotices(items: UnlockedAchievementNotice[]) {
    if (!items.length) return;
    const existingIds = new Set(
      achievementNotices.filter((n) => !n.isPreview).map((n) => n.id),
    );
    const fresh: UnlockToastNotice[] = [];

    for (const item of items) {
      if (!existingIds.has(item.id)) {
        existingIds.add(item.id);
        fresh.push({
          id: item.id,
          card: item.card,
          rarity: item.rarity,
          rarityLabel: rarityLabelFor(item.rarity),
          categoryLabel: categoryLabelFor(item.category),
          description: item.description,
          historicalBadge: extractHistoricalBadge(item.card),
          isPreview: false,
        });
      }
    }

    if (fresh.length > 0) {
      achievementNotices = [...achievementNotices, ...fresh];
    }
  }

  async function recordStatsTabVisit(tab: string) {
    try {
      const res = await achievementsStorage.recordEvent({ type: "stats_tab_visited", tab });
      achievementsOverview = res.overview;
      if (res.newly_unlocked.length > 0) {
        pushAchievementNotices(res.newly_unlocked);
      }
    } catch {
      // Achievement-Tracking darf den Spielfluss niemals blockieren
    }
  }

  async function syncAchievements() {
    try {
      const [ov, notices] = await Promise.all([
        api.achievementsOverview(),
        api.achievementsConsumeNotices(),
      ]);
      achievementsOverview = ov;
      if (notices.length > 0) {
        pushAchievementNotices(notices);
      }
      await achievementsStorage.persistFromCore().catch(() => {});
    } catch {
      // Achievement-Sync darf den Spielfluss niemals blockieren
    }
  }

  async function openAchievementsModal(cardId: string | null = null) {
    achievementsInitialId = cardId;
    if (!achievementsOverview) {
      await syncAchievements();
    } else {
      syncAchievements();
    }
    achievementsModalOpen = true;
  }

  async function persistAutosave() {
    try {
      autosaveInfo = await saveStorage.saveAutosave();
      autosaveNotice = "";
    } catch (e) {
      autosaveNotice = `Auto-Save fehlgeschlagen: ${String(e)}`;
    }
  }

  async function refreshAndAutosave() {
    try {
      const next = await api.overview();
      overview = next;
      const rep = next.last_development_report ?? null;
      if (rep && rep.id > lastSeenDevReportId) {
        lastSeenDevReportId = rep.id;
        developmentBanner = rep;
      }
      await persistAutosave();
      await syncAchievements();
    } catch (e) {
      error = String(e);
    }
  }

  function resetUiState() {
    screen = "dashboard";
    tournamentsMode = false;
    overview = null;
    error = "";
    autosaveNotice = "";
    setup = true;
    hasActiveSeason = false;
    editorModalOpen = false;
    dlcModalOpen = false;
    settingsModalOpen = false;
    saveModalOpen = false;
    seasonEndModalOpen = false;
    developmentModalOpen = false;
    devClubModalId = null;
    lastSeenDevReportId = 0;
    developmentBanner = null;
    achievementsModalOpen = false;
    achievementsInitialId = null;
    achievementsOverview = null;
    achievementNotices = [];
    revealQueue = [];
    showcaseQueue = [];
    reopenAchievementsAfterReveal = null;
    rolloverNotice = "";
    autosaveInfo = null;
  }

  async function loadAuthenticatedUserSession() {
    initializing = true;
    try {
      try {
        await customDbStorage.loadIntoCore();
      } catch {
        // Custom-DB-Load ist optional (z. B. ohne IndexedDB)
      }
      try {
        achievementsOverview = await achievementsStorage.loadIntoCore();
      } catch {
        // Achievement-Load ist optional
      }
      try {
        const loaded = await saveStorage.loadAutosave();
        if (loaded) {
          overview = loaded.overview;
          lastSeenDevReportId = loaded.overview.last_development_report?.id ?? 0;
          developmentBanner = null;
          hasActiveSeason = true;
          setup = false;
          screen = "dashboard";
          autosaveInfo = await saveStorage.getAutosaveInfo().catch(() => null);
          return;
        }
      } catch (e) {
        autosaveNotice = `Auto-Save konnte nicht geladen werden (${String(e)}). Starte im Setup.`;
      }
      try {
        overview = await api.overview();
        hasActiveSeason = false;
        setup = true;
      } catch (e) {
        error = String(e);
      }
    } finally {
      initializing = false;
    }
  }

  async function handleAuthenticated(user: AuthUser) {
    resetUiState();
    currentUser = user;
    await loadAuthenticatedUserSession();
  }

  async function handleLogout() {
    try {
      await authApi.logout();
    } catch {
      // Auch bei Fehler lokalen Zustand sauber zurücksetzen
    }
    resetUiState();
    currentUser = null;
  }

  async function initApp() {
    initDlc().catch(() => {
      // DLC-Status-Check darf den App-Start niemals blockieren
    });
    try {
      await authApi.status();
    } catch {
      // Bei Initialisierungsfehler bleibt Login-Modal sichtbar
    } finally {
      // Kein automatisches stilles Einloggen beim App-Start
      currentUser = null;
      authReady = true;
    }
  }

  initApp();

  function handleSaveLoaded(loaded: LoadedSave) {
    overview = loaded.overview;
    lastSeenDevReportId = loaded.overview.last_development_report?.id ?? 0;
    developmentBanner = null;
    developmentModalOpen = false;
    devClubModalId = null;
    hasActiveSeason = true;
    setup = false;
    tournamentsMode = false;
    editorModalOpen = false;
    screen = "dashboard";
    autosaveNotice = "";
    rolloverNotice = "";
    seasonEndModalOpen = false;
    error = "";
  }

  async function handleSeasonAdvanced(result: AdvanceSeasonResult) {
    overview = result.overview;
    seasonEndModalOpen = false;
    screen = "dashboard";
    error = "";
    const rep = result.overview.last_development_report ?? null;
    if (rep && rep.id > lastSeenDevReportId) {
      lastSeenDevReportId = rep.id;
      developmentBanner = rep;
    }
    const r = result.report;
    rolloverNotice = `Saison ${result.new_season} gestartet · ${r.retired_players} Karriereenden, ${r.youth_players_added} Nachwuchsspieler`;
    await persistAutosave();
    await syncAchievements();
  }

  async function handleMatchdayFinishComplete(seasonOver: boolean) {
    await refreshAndAutosave();
    screen = "dashboard";
    if (seasonOver) {
      seasonEndModalOpen = true;
    }
  }

  const tabs: [Screen, string][] = [
    ["dashboard", "Liga-Dashboard"],
    ["matchday", "Spieltag"],
    ["transfers", "Transfermarkt"],
    ["stats", "Statistiken"],
  ];
</script>

<div class="flex min-h-dvh flex-col bg-nv-surface-dark text-nv-on-dark">
  <header
    class="static top-0 z-30 border-b border-white/15 bg-nv-surface-dark pt-[env(safe-area-inset-top)] shadow-[0_0_5px_0_rgba(0,0,0,0.3)] sm:sticky">
    <div class="mx-auto flex w-full max-w-7xl flex-wrap items-center gap-x-3 gap-y-2 px-4 py-3 md:px-6">
      <div class="mr-auto flex items-center gap-2.5">
        <span class="inline-block size-3 shrink-0 bg-nv-primary" aria-hidden="true"></span>
        <h1 class="text-lg font-bold tracking-tight text-nv-on-dark md:text-xl">Saison-Simulation</h1>
      </div>

      {#if overview && !setup && !tournamentsMode}
        <div class="order-3 flex w-full flex-wrap items-center gap-2 text-sm md:order-none md:w-auto">
          <span class="nv-subpanel nv-num inline-flex items-center gap-2 px-3 py-1.5 text-xs font-bold text-nv-on-dark">
            <span class="inline-block size-2 bg-nv-primary" aria-hidden="true"></span>
            <span class="text-nv-primary">Saison {overview.season_label}</span>
            <span class="text-white/25">·</span>
            {#if overview.season_finished || overview.season_over}
              <span>Abgeschlossen</span>
            {:else}
              <span>{overview.current_step?.label ?? "Spieltag"}</span>
              <span class="text-nv-ash">{overview.current_matchday} / {overview.max_matchday}</span>
            {/if}
          </span>
          <span class="nv-badge border border-white/15 bg-[#141414] uppercase tracking-wider text-nv-ash">
            {backendName}
          </span>
        </div>
      {/if}

      {#if currentUser && !initializing}
        <div class="flex flex-wrap items-center gap-2">
          {#if (achievementsOverview?.unlocked_count ?? 0) > 0}
            <button
              type="button"
              class="nv-btn-neutral px-3 text-sm"
              data-testid="header-achievements-btn"
              transition:fade={{ duration: 180 }}
              onclick={() => openAchievementsModal(null)}>
              <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                <rect x="4" y="2.5" width="12" height="15" stroke-linejoin="miter" />
                <path d="M7.5 8h5M7.5 11.5h5M10 5.5v0" stroke-linecap="square" />
              </svg>
              <span class="nv-num">
                Sammelkarten {achievementsOverview!.unlocked_count}/{achievementsOverview!.total_count}
              </span>
            </button>
          {/if}
          {#if tournamentsMode}
            <button
              type="button"
              class="nv-btn-primary px-3.5 text-sm"
              onclick={() => {
                tournamentsMode = false;
                setup = true;
              }}>
              <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-on-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                <path d="M6 3h8v4a4 4 0 0 1-8 0V3zM6 5H3v2a3 3 0 0 0 3 3M14 5h3v2a3 3 0 0 1-3 3M10 11v4M7 17h6" stroke-linejoin="miter" />
              </svg>
              <span>Zurück zur Saison-Simulation</span>
            </button>
          {:else}
            {#if setup}
              <button
                type="button"
                class="nv-btn-outline px-3.5 text-sm"
                onclick={() => {
                  editorModalOpen = false;
                  tournamentsMode = true;
                }}>
                <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                  <path d="M6 3h8v4a4 4 0 0 1-8 0V3zM6 5H3v2a3 3 0 0 0 3 3M14 5h3v2a3 3 0 0 1-3 3M10 11v4M7 17h6" stroke-linejoin="miter" />
                </svg>
                <span>Historische Turniere</span>
              </button>
              <button
                type="button"
                class="nv-btn-outline px-3.5 text-sm"
                onclick={() => (editorModalOpen = true)}>
                <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                  <path d="M13.5 3.5l3 3L7 16H4v-3l9.5-9.5z" stroke-linejoin="miter" />
                </svg>
                <span>Editor</span>
              </button>
              <button
                type="button"
                class="nv-btn-outline px-3.5 text-sm"
                data-testid="header-dlc-btn"
                onclick={() => (dlcModalOpen = true)}>
                <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                  <rect x="3" y="4" width="14" height="12" stroke-linejoin="miter" />
                  <circle cx="7.5" cy="8.5" r="1.3" />
                  <path d="M3.5 14l4-4 3 3 2.5-2.5 3.5 3.5" stroke-linejoin="miter" />
                </svg>
                <span>Grafik-DLC</span>
                {#if $playerFacesInstalled || $clubKitsInstalled}
                  <span class="inline-block size-2 rounded-full bg-nv-primary" aria-label="Aktiv"></span>
                {/if}
              </button>
            {/if}
            <button
              type="button"
              class="nv-btn-neutral px-3.5 text-sm"
              onclick={() => (saveModalOpen = true)}>
              <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                <path d="M4 3h9l3 3v11H4V3z" stroke-linejoin="miter" />
                <path d="M7 3v5h6V3M7 17v-5h6v5" stroke-linejoin="miter" />
              </svg>
              <span>Spielstand</span>
            </button>
            {#if overview && !setup}
              <button type="button" class="nv-btn-neutral px-3.5 text-sm" onclick={() => (setup = true)}>
                Neue Saison
              </button>
            {/if}
          {/if}
          <button
            type="button"
            class="nv-btn-neutral px-3 text-sm"
            data-testid="header-settings-btn"
            aria-label="Einstellungen"
            onclick={() => (settingsModalOpen = true)}>
            <svg viewBox="0 0 20 20" class="size-4 shrink-0 text-nv-primary" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
              <circle cx="10" cy="10" r="2.8" />
              <path d="M10 2.5v2M10 15.5v2M2.5 10h2M15.5 10h2M4.7 4.7l1.4 1.4M13.9 13.9l1.4 1.4M15.3 4.7l-1.4 1.4M6.1 13.9l-1.4 1.4" stroke-linecap="square" />
            </svg>
            <span>Einstellungen</span>
          </button>
        </div>
      {/if}
    </div>

    {#if currentUser && !setup && !initializing && !tournamentsMode}
      <nav
        class="scroll-x mx-auto flex w-full max-w-7xl gap-2 border-t border-white/10 px-4 md:gap-1 md:px-6"
        aria-label="Hauptnavigation">
        {#each tabs as [id, label]}
          {@const active = screen === id}
          <button
            class="touch relative flex shrink-0 items-center justify-center whitespace-nowrap border-b-2 px-3 text-sm font-bold transition-colors sm:flex-1 sm:px-4 md:flex-none md:px-6 {active
              ? 'border-nv-primary bg-[#141414] text-nv-on-dark'
              : 'border-transparent text-nv-ash hover:bg-[#111111] hover:text-nv-on-dark'}"
            aria-current={active ? "page" : undefined}
            onclick={() => (screen = id)}>
            {label}
          </button>
        {/each}
      </nav>
    {/if}
  </header>

  <main
    bind:this={mainEl}
    tabindex="-1"
    class="mx-auto w-full max-w-7xl flex-1 p-4 focus:outline-none md:p-6">
    {#if autosaveNotice}
      <p class="mb-4 rounded-[2px] border border-nv-warning-bright bg-nv-warning/15 px-4 py-3 text-sm font-bold text-nv-on-dark">
        {autosaveNotice}
      </p>
    {/if}

    {#if developmentBanner && !setup && !tournamentsMode}
      <div
        class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-[2px] border border-nv-primary bg-nv-primary/15 px-4 py-3 text-sm text-nv-on-dark"
        data-testid="development-update-banner"
        role="status">
        <div class="flex min-w-0 flex-wrap items-center gap-x-2.5 gap-y-1">
          <span class="inline-block size-2.5 shrink-0 bg-nv-primary" aria-hidden="true"></span>
          <strong class="font-bold">
            {developmentBanner.phase === "winter"
              ? "Winter-Werteupdate durchgeführt"
              : "Saisonabschluss-Werteupdate durchgeführt"}
          </strong>
          <span class="nv-num text-xs text-nv-on-dark-mute">
            ↑ {developmentBanner.improved_count} Aufwertungen · ↓ {developmentBanner.declined_count} Abwertungen
          </span>
        </div>
        <div class="flex shrink-0 items-center gap-2">
          <button
            type="button"
            class="nv-btn-primary min-h-9 px-3.5 py-1.5 text-xs"
            data-testid="open-development-report-btn"
            onclick={() => {
              developmentModalOpen = true;
              developmentBanner = null;
            }}>
            Übersicht öffnen
          </button>
          <button
            type="button"
            class="nv-btn-neutral min-h-9 px-2.5 py-1 text-xs"
            aria-label="Hinweis schließen"
            onclick={() => (developmentBanner = null)}>
            ×
          </button>
        </div>
      </div>
    {/if}

    {#if rolloverNotice}
      <div class="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-[2px] border border-nv-primary bg-nv-primary/15 px-4 py-3 text-sm font-bold text-nv-on-dark">
        <span class="nv-num">{rolloverNotice}</span>
        <button
          type="button"
          class="nv-btn-neutral min-h-9 px-3 py-1 text-xs"
          onclick={() => (rolloverNotice = "")}>
          OK
        </button>
      </div>
    {/if}

    {#if !currentUser}
      <p class="text-nv-ash">{authReady ? "Anmeldung erforderlich …" : "Initialisiere …"}</p>
    {:else if error}
      <p class="mb-4 rounded-[2px] border border-nv-error bg-nv-error/15 p-4 font-bold text-nv-on-dark">{error}</p>
    {:else if initializing}
      <p class="text-nv-ash">Lade Spielstand …</p>
    {:else if tournamentsMode}
      <HistoricalTournaments
        onachievements={syncAchievements}
        onback={() => {
          tournamentsMode = false;
          setup = true;
        }}
      />
    {:else if setup}
      <Setup
        current={overview}
        canCancel={hasActiveSeason}
        onstart={(o) => {
          overview = o;
          lastSeenDevReportId = o.last_development_report?.id ?? 0;
          developmentBanner = null;
          hasActiveSeason = true;
          screen = "dashboard";
          setup = false;
          tournamentsMode = false;
          editorModalOpen = false;
          autosaveNotice = "";
          rolloverNotice = "";
          persistAutosave();
          syncAchievements();
        }}
        oncancel={() => {
          setup = false;
          editorModalOpen = false;
        }}
      />
    {:else if overview}
      {#if screen === "dashboard"}
        <Dashboard {overview} onopenseasonend={() => (seasonEndModalOpen = true)} />
      {:else if screen === "matchday"}
        <Matchday
          {overview}
          onchange={refreshAndAutosave}
          onautosave={persistAutosave}
          onachievements={syncAchievements}
          onopenseasonend={() => (seasonEndModalOpen = true)}
          onfinishcomplete={handleMatchdayFinishComplete}
        />
      {:else if screen === "transfers"}
        <Transfers
          {overview}
          onchange={refreshAndAutosave}
          onback={() => (screen = "dashboard")}
        />
      {:else}
        <Stats
          {overview}
          onachievements={syncAchievements}
          onstatsvisit={recordStatsTabVisit}
          onopendevelopment={() => (developmentModalOpen = true)}
        />
      {/if}
    {:else}
      <p class="text-nv-ash">Lade …</p>
    {/if}
  </main>
</div>

{#if editorModalOpen && setup && !tournamentsMode}
  <EditorModal
    {hasActiveSeason}
    onclose={() => (editorModalOpen = false)}
    onachievements={syncAchievements}
    onmutated={() => {
      syncAchievements();
      if (hasActiveSeason) {
        refreshAndAutosave();
      }
    }}
  />
{/if}

{#if dlcModalOpen}
  <DlcModal onclose={() => (dlcModalOpen = false)} />
{/if}

{#if settingsModalOpen && currentUser}
  <SettingsModal
    {currentUser}
    onlogout={handleLogout}
    onpreviewpopup={(notice) => {
      settingsModalOpen = false;
      showPreviewAchievementToast(notice);
    }}
    onpreviewcard={(req) => {
      settingsModalOpen = false;
      enqueueReveal(req);
    }}
    onclose={() => (settingsModalOpen = false)} />
{/if}

{#if authReady && !currentUser}
  <LoginModal onauthenticated={handleAuthenticated} />
{/if}

{#if achievementsModalOpen && achievementsOverview}
  <AchievementsModal
    overview={achievementsOverview}
    initialSelectedId={achievementsInitialId}
    onreplay={(req) => {
      reopenAchievementsAfterReveal = req.achievementId;
      achievementsModalOpen = false;
      enqueueReveal(req);
    }}
    onshowcase={(req) => {
      reopenAchievementsAfterReveal = req.achievementId;
      achievementsModalOpen = false;
      enqueueShowcase(req);
    }}
    onclose={() => {
      achievementsModalOpen = false;
      achievementsInitialId = null;
    }}
  />
{/if}

{#if activeReveal}
  <ImmersiveCardReveal request={activeReveal} onclose={closeActiveReveal} />
{/if}

{#if activeShowcase}
  <CardShowcaseModal request={activeShowcase} onclose={closeActiveShowcase} />
{/if}

<AchievementToast
  notice={visibleAchievementNotice}
  remainingCount={visibleAchievementNotice ? Math.max(0, achievementNotices.length - 1) : 0}
  onopen={handleOpenAchievementToast}
  ondismiss={dismissAchievementNotice}
/>

{#if saveModalOpen}
  <SaveModal
    {overview}
    {hasActiveSeason}
    {autosaveInfo}
    onclose={() => (saveModalOpen = false)}
    onloaded={handleSaveLoaded}
    onautosaveupdate={(info) => (autosaveInfo = info)}
  />
{/if}

{#if seasonEndModalOpen && overview}
  <SeasonEndModal
    {overview}
    onclose={() => (seasonEndModalOpen = false)}
    onadvanced={handleSeasonAdvanced}
    onopendevelopment={() => {
      seasonEndModalOpen = false;
      developmentModalOpen = true;
    }}
  />
{/if}

{#if developmentModalOpen}
  <DevelopmentReportModal
    onclose={() => (developmentModalOpen = false)}
    onopenclub={(cid) => {
      developmentModalOpen = false;
      devClubModalId = cid;
    }}
  />
{/if}

{#if devClubModalId !== null}
  <SquadModal clubId={devClubModalId} onclose={() => (devClubModalId = null)} />
{/if}
