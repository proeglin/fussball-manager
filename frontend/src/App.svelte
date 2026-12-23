<script lang="ts">
  import { tick } from "svelte";
  import {
    api,
    authApi,
    type AchievementsOverview,
    type AdvanceSeasonResult,
    type AuthUser,
    type DevelopmentReportMeta,
    type LoadedSave,
    type Overview,
    type SaveSlotInfo,
    type UnlockedAchievementNotice,
  } from "./lib/api";
  import { sceneBackgroundUrl } from "./lib/backgrounds";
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
  import { initDlc } from "./lib/dlc";
  import { COLLECTIBLE_CARDS_ENABLED } from "./lib/features";
  import { formatDateDMY } from "./lib/format";
  import { syncAudioSettingsFromStorage } from "./lib/matchAudio";
  import EditorModal from "./lib/EditorModal.svelte";
  import LoginModal from "./lib/LoginModal.svelte";
  import SaveModal from "./lib/SaveModal.svelte";
  import SeasonEndModal from "./lib/SeasonEndModal.svelte";
  import SettingsModal from "./lib/SettingsModal.svelte";
  import SquadModal from "./lib/SquadModal.svelte";
  import { achievementsStorage, customDbStorage, saveStorage, userProfileStorage } from "./lib/storage";
  import StartScreen from "./screens/StartScreen.svelte";
  import Setup from "./screens/Setup.svelte";
  import SaisonTab from "./screens/SaisonTab.svelte";
  import TabellenTab from "./screens/TabellenTab.svelte";
  import PokaleTab from "./screens/PokaleTab.svelte";
  import Transfers from "./screens/Transfers.svelte";
  import Stats from "./screens/Stats.svelte";
  import Matchday from "./screens/Matchday.svelte";
  import HistoricalTournaments from "./screens/HistoricalTournaments.svelte";

  type AppView = "start" | "wizard" | "hub" | "tournaments";
  type HubTab = "saison" | "tabellen" | "pokale" | "transfer" | "statistiken" | "spieltag";

  let authReady = $state(false);
  let currentUser = $state<AuthUser | null>(null);
  let userAvatar = $state<string | null>(null);
  let view = $state<AppView>("start");
  let tab = $state<HubTab>("saison");
  let overview = $state<Overview | null>(null);
  let error = $state("");
  let autosaveNotice = $state("");
  let initializing = $state(false);
  let hasActiveSeason = $state(false);
  let editorModalOpen = $state(false);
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

  const hubBgUrl = $derived(sceneBackgroundUrl(tab));
  const loginBgUrl = sceneBackgroundUrl("start");

  const hubTabs: [HubTab, string][] = [
    ["saison", "Saison"],
    ["tabellen", "Tabellen"],
    ["pokale", "Pokale"],
    ["transfer", "Transfer"],
    ["statistiken", "Statistiken"],
    ["spieltag", "Spieltag"],
  ];

  $effect(() => {
    const viewKey = `${initializing}|${view}|${tab}`;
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
    if (!COLLECTIBLE_CARDS_ENABLED) return;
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
    if (!COLLECTIBLE_CARDS_ENABLED || !items.length) return;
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

  async function recordStatsTabVisit(statTab: string) {
    if (!COLLECTIBLE_CARDS_ENABLED) return;
    try {
      const res = await achievementsStorage.recordEvent({
        type: "stats_tab_visited",
        tab: statTab,
      });
      achievementsOverview = res.overview;
      if (res.newly_unlocked.length > 0) {
        pushAchievementNotices(res.newly_unlocked);
      }
    } catch {
      // Achievement-Tracking darf den Spielfluss niemals blockieren
    }
  }

  async function syncAchievements() {
    if (!COLLECTIBLE_CARDS_ENABLED) return;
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
    if (!COLLECTIBLE_CARDS_ENABLED) return;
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

  async function returnToStartScreen() {
    if (hasActiveSeason) {
      await persistAutosave();
    }
    view = "start";
  }

  function resetUiState() {
    view = "start";
    tab = "saison";
    overview = null;
    error = "";
    autosaveNotice = "";
    hasActiveSeason = false;
    editorModalOpen = false;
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
    userAvatar = null;
  }

  async function loadAuthenticatedUserSession() {
    initializing = true;
    try {
      syncAudioSettingsFromStorage();
      userAvatar = await userProfileStorage.getAvatar().catch(() => null);
      try {
        await customDbStorage.loadIntoCore();
      } catch {
        // Custom-DB-Load ist optional
      }
      try {
        achievementsOverview = await achievementsStorage.loadIntoCore();
      } catch {
        // Achievement-Load ist optional
      }
      const autoInfo = await saveStorage.getAutosaveInfo().catch(() => null);
      autosaveInfo = autoInfo;

      if (autoInfo) {
        try {
          const loaded = await saveStorage.loadAutosave();
          if (loaded) {
            overview = loaded.overview;
            lastSeenDevReportId = loaded.overview.last_development_report?.id ?? 0;
            developmentBanner = null;
            hasActiveSeason = true;
            // Immer auf dem FS27-Startscreen landen nach Login
            view = "start";
            return;
          }
        } catch (e) {
          autosaveNotice = `Auto-Save konnte nicht vorgeladen werden (${String(e)}).`;
        }
      }

      try {
        overview = await api.overview();
        hasActiveSeason = false;
        view = "start";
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
    initDlc().catch(() => {});
    try {
      await authApi.status();
    } catch {
      // Login-Modal bleibt sichtbar
    } finally {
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
    editorModalOpen = false;
    saveModalOpen = false;
    view = "hub";
    tab = "saison";
    autosaveNotice = "";
    rolloverNotice = "";
    seasonEndModalOpen = false;
    error = "";
  }

  async function handleSeasonAdvanced(result: AdvanceSeasonResult) {
    overview = result.overview;
    seasonEndModalOpen = false;
    view = "hub";
    tab = "saison";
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
    tab = "saison";
    if (seasonOver) {
      seasonEndModalOpen = true;
    }
  }
</script>

{#if !currentUser}
  <div
    class="fs27-stage items-center justify-center p-6"
    style="background-image: radial-gradient(ellipse at 50% 45%, rgba(10,12,15,0.45) 0%, rgba(10,12,15,0.92) 100%), url('{loginBgUrl}');">
    <div class="text-center">
      <div class="mb-2 text-5xl font-black italic tracking-tight" style="text-shadow: 3px 3px 0 #000;">
        <span class="text-[#F4F6F8]">FS</span><span class="text-[#76B900]">27</span>
      </div>
      <p class="text-xs font-bold uppercase tracking-widest text-[#9AA4AE]">
        {authReady ? "Anmeldung erforderlich …" : "Initialisiere …"}
      </p>
    </div>
  </div>
{:else if initializing}
  <div
    class="fs27-stage items-center justify-center p-6"
    style="background-image: radial-gradient(ellipse at 50% 45%, rgba(10,12,15,0.5) 0%, rgba(10,12,15,0.94) 100%), url('{loginBgUrl}');">
    <p class="text-sm font-bold uppercase tracking-widest text-[#9AA4AE]">Lade Benutzerprofil …</p>
  </div>
{:else if view === "start"}
  <StartScreen
    {currentUser}
    {userAvatar}
    {autosaveInfo}
    {achievementsOverview}
    onNewSeason={() => {
      editorModalOpen = false;
      view = "wizard";
    }}
    onLoadSave={() => (saveModalOpen = true)}
    onTournaments={() => {
      editorModalOpen = false;
      view = "tournaments";
    }}
    onEditor={() => (editorModalOpen = true)}
    onSettings={() => (settingsModalOpen = true)}
    onAchievements={() => openAchievementsModal(null)}
  />
{:else if view === "wizard"}
  <Setup
    current={overview}
    canCancel={hasActiveSeason}
    onstart={(o) => {
      overview = o;
      lastSeenDevReportId = o.last_development_report?.id ?? 0;
      developmentBanner = null;
      hasActiveSeason = true;
      view = "hub";
      tab = "saison";
      editorModalOpen = false;
      autosaveNotice = "";
      rolloverNotice = "";
      persistAutosave();
      syncAchievements();
    }}
    oncancel={() => {
      editorModalOpen = false;
      view = "start";
    }}
  />
{:else if view === "tournaments"}
  <div class="flex min-h-dvh flex-col bg-[#0A0C0F] text-[#F4F6F8]">
    <header class="border-b border-[#2B333B] bg-[#14181D] px-4 py-3 md:px-6">
      <div class="mx-auto flex w-full max-w-7xl items-center justify-between gap-3">
        <button
          type="button"
          class="fs27-btn-flat"
          onclick={() => (view = "start")}>
          ◀ Startscreen
        </button>
        <div class="text-2xl font-black italic tracking-tight" style="text-shadow: 2px 2px 0 #000;">
          <span class="text-[#F4F6F8]">FS</span><span class="text-[#76B900]">27</span>
        </div>
        <button
          type="button"
          class="fs27-btn-flat"
          onclick={() => (settingsModalOpen = true)}>
          Einstellungen
        </button>
      </div>
    </header>
    <main class="mx-auto w-full max-w-7xl flex-1 p-4 md:p-6">
      <HistoricalTournaments
        onachievements={syncAchievements}
        onback={() => (view = "start")}
      />
    </main>
  </div>
{:else if overview}
  <!-- HAUPTMENÜ-RAHMEN (Gemeinsamer Header + 6 Tabs + HD-Druckraster-Hintergrund · KEIN Footer!) -->
  <div
    class="fs27-stage hub-stage"
    data-testid="fs27-hub"
    style="background-image: radial-gradient(ellipse at 50% 45%, rgba(10,12,15,0.34) 0%, rgba(10,12,15,0.84) 100%), url('{hubBgUrl}');">
    <!-- GEMEINSAMER TOP-HEADER: Links Benutzer/Saison | Mitte FS27 | Rechts AUSSCHLIESSLICH 3 Icons -->
    <header class="hub-header" data-testid="fs27-hub-header">
      <div class="hdr-left">
        <div class="hdr-avatar" aria-hidden={userAvatar ? undefined : "true"}>
          {#if userAvatar}
            <img
              src={userAvatar}
              alt={`Avatar von ${currentUser.username}`}
              class="hdr-avatar-img"
              data-testid="hub-user-avatar-img" />
          {:else}
            {currentUser.username.slice(0, 2).toUpperCase()}
          {/if}
        </div>
        <div class="min-w-0">
          <div class="hdr-user truncate">
            {currentUser.username} · Saison {overview.season_label}
          </div>
          <div class="hdr-sub truncate nv-num">
            {#if overview.season_finished || overview.season_over}
              Saison abgeschlossen
            {:else}
              {overview.current_step?.label ?? `${overview.current_matchday}. Spieltag`}
              · {overview.current_matchday}/{overview.max_matchday}
              {#if overview.current_step?.date}
                · {formatDateDMY(overview.current_step.date)}
              {/if}
            {/if}
          </div>
        </div>
      </div>

      <div class="hdr-logo" aria-label="FS27">
        <span class="w">FS</span><span class="g">27</span>
      </div>

      <div class="hdr-right" data-testid="fs27-header-icons">
        <!-- 1. Diskette: Speichern -->
        <button
          type="button"
          class="icon-btn"
          title="Speichern / Spielstand"
          aria-label="Speichern"
          data-testid="hdr-save-btn"
          onclick={() => (saveModalOpen = true)}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M19 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11l5 5v11a2 2 0 0 1-2 2z" />
            <polyline points="17 21 17 13 7 13 7 21" />
            <polyline points="7 3 7 8 15 8" />
          </svg>
        </button>

        <!-- 2. Zahnrad: Einstellungen -->
        <button
          type="button"
          class="icon-btn"
          title="Einstellungen"
          aria-label="Einstellungen"
          data-testid="hdr-settings-btn"
          onclick={() => (settingsModalOpen = true)}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
          </svg>
        </button>

        <!-- 3. Power-Off: Zurück zum Startscreen -->
        <button
          type="button"
          class="icon-btn power"
          title="Zurück zum Startscreen"
          aria-label="Zurück zum Startscreen"
          data-testid="hdr-home-btn"
          onclick={returnToStartScreen}>
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M18.36 6.64a9 9 0 1 1-12.73 0" />
            <line x1="12" y1="2" x2="12" y2="12" />
          </svg>
        </button>
      </div>
    </header>

    <!-- 6 HAUPTMENÜ-TABS DIREKT DARUNTER -->
    <nav class="main-nav" aria-label="Hauptmenü" data-testid="fs27-main-nav">
      {#each hubTabs as [id, label]}
        <button
          type="button"
          class="nav-tab {tab === id ? 'is-active' : ''}"
          aria-current={tab === id ? "page" : undefined}
          data-testid={`nav-tab-${id}`}
          onclick={() => (tab = id)}>
          {label}
        </button>
      {/each}
    </nav>

    <!-- KOMPAKTER HAUPTBEREICH (KEIN FOOTER!) -->
    <main bind:this={mainEl} tabindex="-1" class="hub-main focus:outline-none">
      {#if autosaveNotice}
        <p class="mx-auto mb-3 w-full max-w-[820px] border border-nv-warning-bright bg-nv-warning/15 px-4 py-2 text-xs font-bold text-white">
          {autosaveNotice}
        </p>
      {/if}
      {#if error}
        <p class="mx-auto mb-3 w-full max-w-[820px] border border-nv-error bg-nv-error/15 px-4 py-2 text-xs font-bold text-white">
          {error}
        </p>
      {/if}

      {#if tab === "saison"}
        <SaisonTab
          {overview}
          {developmentBanner}
          {rolloverNotice}
          onGoMatchday={() => (tab = "spieltag")}
          onOpenDevelopment={() => {
            developmentModalOpen = true;
            developmentBanner = null;
          }}
          onOpenSeasonEnd={() => (seasonEndModalOpen = true)}
        />
      {:else if tab === "tabellen"}
        <TabellenTab {overview} />
      {:else if tab === "pokale"}
        <PokaleTab {overview} />
      {:else if tab === "transfer"}
        <Transfers
          {overview}
          onchange={refreshAndAutosave}
          onback={() => (tab = "saison")}
        />
      {:else if tab === "statistiken"}
        <Stats
          {overview}
          onachievements={syncAchievements}
          onstatsvisit={recordStatsTabVisit}
          onopendevelopment={() => (developmentModalOpen = true)}
        />
      {:else}
        <Matchday
          {overview}
          onchange={refreshAndAutosave}
          onautosave={persistAutosave}
          onachievements={syncAchievements}
          onopenseasonend={() => (seasonEndModalOpen = true)}
          onfinishcomplete={handleMatchdayFinishComplete}
        />
      {/if}
    </main>
  </div>
{/if}

<!-- BESTEHENDE MODALS (Welle 2 — voll funktionsfähig beibehalten) -->
{#if editorModalOpen && currentUser}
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

{#if settingsModalOpen && currentUser}
  <SettingsModal
    {currentUser}
    {userAvatar}
    onavatarchange={(next) => (userAvatar = next)}
    onlogout={handleLogout}
    onpreviewpopup={COLLECTIBLE_CARDS_ENABLED
      ? (notice) => {
          settingsModalOpen = false;
          showPreviewAchievementToast(notice);
        }
      : undefined}
    onpreviewcard={COLLECTIBLE_CARDS_ENABLED
      ? (req) => {
          settingsModalOpen = false;
          enqueueReveal(req);
        }
      : undefined}
    onclose={() => (settingsModalOpen = false)} />
{/if}

{#if authReady && !currentUser}
  <LoginModal onauthenticated={handleAuthenticated} />
{/if}

{#if COLLECTIBLE_CARDS_ENABLED}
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
    {#key `${activeReveal.achievementId}-${activeReveal.isPreview ? "p" : "r"}`}
      <ImmersiveCardReveal request={activeReveal} onclose={closeActiveReveal} />
    {/key}
  {/if}

  {#if activeShowcase}
    {#key `${activeShowcase.achievementId}-${activeShowcase.isPreview ? "p" : "r"}`}
      <CardShowcaseModal request={activeShowcase} onclose={closeActiveShowcase} />
    {/key}
  {/if}

  <AchievementToast
    notice={visibleAchievementNotice}
    remainingCount={visibleAchievementNotice ? Math.max(0, achievementNotices.length - 1) : 0}
    onopen={handleOpenAchievementToast}
    ondismiss={dismissAchievementNotice}
  />
{/if}

{#if saveModalOpen}
  <SaveModal
    {overview}
    {hasActiveSeason}
    {autosaveInfo}
    onclose={() => (saveModalOpen = false)}
    onloaded={handleSaveLoaded}
    onautosaveupdate={(info) => {
      autosaveInfo = info;
    }}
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

<style>
  .hub-stage {
    padding: 16px 22px 24px 22px;
  }

  .hub-header {
    width: 100%;
    max-width: 1120px;
    margin: 0 auto 10px auto;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
    align-items: center;
    gap: 12px;
  }

  .hdr-left {
    display: inline-flex;
    align-items: center;
    gap: 9px;
    max-width: 100%;
    background: rgba(22, 26, 30, 0.92);
    border: 1px solid #2b333b;
    padding: 5px 18px 5px 8px;
    clip-path: polygon(7px 0, 100% 0, calc(100% - 11px) 100%, 0 100%, 0 7px);
    width: fit-content;
  }

  .hdr-avatar {
    width: 28px;
    height: 28px;
    background: #76b900;
    color: #0b0d0f;
    font-weight: 900;
    font-size: 11.5px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    overflow: hidden;
  }

  .hdr-avatar-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .hdr-user {
    font-size: 11.5px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: #f4f6f8;
  }

  .hdr-sub {
    font-size: 10.5px;
    color: #9aa4ae;
  }

  .hdr-logo {
    font-size: 30px;
    font-weight: 900;
    font-style: italic;
    letter-spacing: 0.02em;
    line-height: 1;
    user-select: none;
    text-shadow: 2px 2px 0 #000;
  }

  .hdr-logo .w {
    color: #f4f6f8;
  }
  .hdr-logo .g {
    color: #76b900;
  }

  .hdr-right {
    display: inline-flex;
    align-items: center;
    justify-self: end;
    gap: 6px;
  }

  .icon-btn {
    width: 38px;
    height: 36px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: rgba(22, 26, 30, 0.92);
    border: 1px solid #2b333b;
    color: #d6dce2;
    cursor: pointer;
    transition: border-color 140ms ease, color 140ms ease, background-color 140ms ease;
  }

  .icon-btn:hover {
    border-color: #76b900;
    color: #76b900;
    background: rgba(28, 33, 39, 0.98);
  }

  .icon-btn.power:hover {
    border-color: #ef4444;
    color: #ef4444;
  }

  .icon-btn svg {
    width: 17px;
    height: 17px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.9;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .main-nav {
    width: 100%;
    max-width: 1120px;
    margin: 0 auto 18px auto;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 26px;
    padding: 2px 0 10px 0;
    border-bottom: 1px solid rgba(43, 51, 59, 0.72);
  }

  .nav-tab {
    background: transparent;
    border: 0;
    border-bottom: 3px solid transparent;
    font-size: 14px;
    font-weight: 800;
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: #b8c2cc;
    padding: 6px 2px 7px 2px;
    cursor: pointer;
    user-select: none;
    transition: color 140ms ease, border-color 140ms ease;
  }

  .nav-tab:hover {
    color: #f4f6f8;
  }

  .nav-tab.is-active {
    color: #76b900;
    border-bottom-color: #76b900;
  }

  .hub-main {
    width: 100%;
    flex: 1;
    display: flex;
    flex-direction: column;
    justify-content: center;
  }

  @media (max-width: 720px) {
    .hub-stage {
      padding: 12px 12px 20px 12px;
    }
    .hub-header {
      grid-template-columns: auto 1fr;
      grid-template-areas:
        "logo right"
        "left left";
    }
    .hdr-logo {
      grid-area: logo;
      font-size: 26px;
    }
    .hdr-right {
      grid-area: right;
    }
    .hdr-left {
      grid-area: left;
      width: 100%;
    }
    .main-nav {
      gap: 14px;
    }
    .nav-tab {
      font-size: 12.5px;
    }
  }
</style>
