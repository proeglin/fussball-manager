<script lang="ts">
  import type { AchievementsOverview, AuthUser, SaveSlotInfo } from "../lib/api";
  import { sceneBackgroundUrl } from "../lib/backgrounds";

  let {
    currentUser,
    hasActiveSeason,
    hasExistingSave,
    autosaveInfo,
    achievementsOverview,
    onNewSeason,
    onLoadSave,
    onTournaments,
    onEditor,
    onSettings,
    onAchievements,
  }: {
    currentUser: AuthUser;
    hasActiveSeason: boolean;
    hasExistingSave: boolean;
    autosaveInfo: SaveSlotInfo | null;
    achievementsOverview: AchievementsOverview | null;
    onNewSeason: () => void;
    onLoadSave: () => void;
    onTournaments: () => void;
    onEditor: () => void;
    onSettings: () => void;
    onAchievements: () => void;
  } = $props();

  type TileId = "new" | "load" | "tournaments" | "editor" | "settings" | "cards";
  let hoveredTile = $state<TileId | null>(null);

  const defaultHighlight = $derived<TileId>(hasExistingSave || hasActiveSeason ? "load" : "new");
  const activeTile = $derived<TileId>(hoveredTile ?? defaultHighlight);
  const bgUrl = sceneBackgroundUrl("start");

  const unlockedCount = $derived(achievementsOverview?.unlocked_count ?? 0);
  const totalCount = $derived(achievementsOverview?.total_count ?? 39);

  const userInitials = $derived(currentUser.username.slice(0, 2).toUpperCase());
</script>

<div
  class="fs27-stage start-stage"
  data-testid="fs27-startscreen"
  style="background-image: linear-gradient(180deg, rgba(10,12,15,0.42) 0%, rgba(10,12,15,0.34) 44%, rgba(10,12,15,0.86) 100%), radial-gradient(ellipse at 50% 38%, rgba(10,12,15,0.12) 0%, rgba(10,12,15,0.72) 100%), url('{bgUrl}');">
  <!-- Subtile Benutzer-Plakette oben links -->
  <div class="start-top">
    <div class="start-user-plaque">
      <span class="start-avatar" aria-hidden="true">{userInitials}</span>
      <div class="min-w-0">
        <div class="start-user-name">{currentUser.username}</div>
        <div class="start-user-sub">
          {#if autosaveInfo}
            Auto-Save · {autosaveInfo.meta.season_label} (ST {autosaveInfo.meta.matchday})
          {:else}
            Bereit für Saison 2026/27
          {/if}
        </div>
      </div>
    </div>
  </div>

  <!-- Zentrum: Großes FS27 Logo + 6 quadratische Flat-Kacheln -->
  <div class="start-center">
    <div class="start-hero">
      <div class="start-logo" aria-label="FS27">
        <span class="fs-w">FS</span><span class="fs-g">27</span>
      </div>
      <p class="start-tagline">FUSSBALL SAISON-SIMULATION · 2026/27</p>
    </div>

    <nav
      class="start-tiles"
      aria-label="Startmenü"
      data-testid="start-tiles"
      onmouseleave={() => (hoveredTile = null)}>
      <!-- 1. Neue Saison -->
      <button
        type="button"
        class="start-tile {activeTile === 'new' ? 'is-active' : ''}"
        data-testid="start-tile-new-season"
        onmouseenter={() => (hoveredTile = "new")}
        onfocus={() => (hoveredTile = "new")}
        onclick={onNewSeason}>
        <span class="start-tile-title">Neue Saison</span>
        <span class="start-tile-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="9.5" />
            <polygon points="12 7.5 16 10.4 14.5 15 9.5 15 8 10.4" fill="currentColor" stroke="none" />
            <path d="M12 2.5V7.5M21 9.5L16 10.4M17.8 19.4L14.5 15M6.2 19.4L9.5 15M3 9.5L8 10.4" />
          </svg>
        </span>
      </button>

      <!-- 2. Spielstand laden -->
      <button
        type="button"
        class="start-tile {activeTile === 'load' ? 'is-active' : ''}"
        data-testid="start-tile-load-save"
        onmouseenter={() => (hoveredTile = "load")}
        onfocus={() => (hoveredTile = "load")}
        onclick={onLoadSave}>
        <span class="start-tile-title">Spielstand laden</span>
        {#if hasExistingSave || hasActiveSeason}
          <span class="start-tile-meta">Fortsetzen</span>
        {/if}
        <span class="start-tile-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="square" stroke-linejoin="miter">
            <path d="M19 21H5a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1h11l4 4v13a1 1 0 0 1-1 1z" />
            <rect x="8" y="3" width="7" height="5" />
            <rect x="7" y="13" width="10" height="8" />
          </svg>
        </span>
      </button>

      <!-- 3. Historische Turniere -->
      <button
        type="button"
        class="start-tile {activeTile === 'tournaments' ? 'is-active' : ''}"
        data-testid="start-tile-tournaments"
        onmouseenter={() => (hoveredTile = "tournaments")}
        onfocus={() => (hoveredTile = "tournaments")}
        onclick={onTournaments}>
        <span class="start-tile-title">Historische Turniere</span>
        <span class="start-tile-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="square" stroke-linejoin="miter">
            <rect x="3" y="7" width="18" height="13" rx="1" />
            <path d="M8 3l4 4 4-4" />
            <rect x="6" y="10" width="8" height="7" />
            <circle cx="17.5" cy="11.5" r="1" fill="currentColor" stroke="none" />
            <circle cx="17.5" cy="15.5" r="1" fill="currentColor" stroke="none" />
          </svg>
        </span>
      </button>

      <!-- 4. Editor -->
      <button
        type="button"
        class="start-tile {activeTile === 'editor' ? 'is-active' : ''}"
        data-testid="start-tile-editor"
        onmouseenter={() => (hoveredTile = "editor")}
        onfocus={() => (hoveredTile = "editor")}
        onclick={onEditor}>
        <span class="start-tile-title">Editor</span>
        <span class="start-tile-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="square" stroke-linejoin="miter">
            <path d="M16.5 3.5l4 4L8 20H4v-4L16.5 3.5z" />
            <path d="M13.5 6.5l4 4" />
          </svg>
        </span>
      </button>

      <!-- 5. Einstellungen -->
      <button
        type="button"
        class="start-tile {activeTile === 'settings' ? 'is-active' : ''}"
        data-testid="start-tile-settings"
        onmouseenter={() => (hoveredTile = "settings")}
        onfocus={() => (hoveredTile = "settings")}
        onclick={onSettings}>
        <span class="start-tile-title">Einstellungen</span>
        <span class="start-tile-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="12" cy="12" r="3.2" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" />
          </svg>
        </span>
      </button>

      <!-- 6. Sammelkarten -->
      <button
        type="button"
        class="start-tile {activeTile === 'cards' ? 'is-active' : ''} {unlockedCount === 0 ? 'is-muted' : ''}"
        data-testid="start-tile-cards"
        onmouseenter={() => (hoveredTile = "cards")}
        onfocus={() => (hoveredTile = "cards")}
        onclick={onAchievements}>
        <span class="start-tile-title">Sammelkarten</span>
        <span class="start-tile-meta nv-num">
          {unlockedCount} / {totalCount}
        </span>
        <span class="start-tile-icon" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="square" stroke-linejoin="miter">
            <rect x="4" y="5" width="11" height="15" rx="1" />
            <path d="M15 7l4.5 1.2-2.7 12.2-3.3-.8" />
          </svg>
        </span>
      </button>
    </nav>
  </div>
</div>

<style>
  .start-stage {
    padding: 20px 24px 36px 24px;
    justify-content: space-between;
  }

  .start-top {
    display: flex;
    align-items: center;
    justify-content: flex-start;
  }

  .start-user-plaque {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    background: rgba(20, 24, 29, 0.9);
    border: 1px solid #2b333b;
    padding: 6px 18px 6px 8px;
    clip-path: polygon(8px 0, 100% 0, calc(100% - 12px) 100%, 0 100%, 0 8px);
  }

  .start-avatar {
    width: 28px;
    height: 28px;
    background: #76b900;
    color: #0b0d0f;
    font-weight: 900;
    font-size: 12px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .start-user-name {
    font-size: 12px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #f4f6f8;
  }

  .start-user-sub {
    font-size: 10.5px;
    color: #9aa4ae;
  }

  .start-center {
    width: 100%;
    max-width: 840px;
    margin: auto;
    display: flex;
    flex-direction: column;
    gap: 44px;
    padding: 20px 0 18px 0;
  }

  .start-hero {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }

  .start-logo {
    font-size: clamp(4.25rem, 11vw, 7.25rem);
    font-weight: 900;
    font-style: italic;
    letter-spacing: -0.02em;
    line-height: 0.9;
    user-select: none;
    text-shadow: 5px 5px 0 #000000;
  }

  .start-logo .fs-w {
    color: #f4f6f8;
  }

  .start-logo .fs-g {
    color: #76b900;
  }

  .start-tagline {
    margin: 10px 0 0 4px;
    font-size: 12px;
    font-weight: 800;
    letter-spacing: 0.18em;
    text-transform: uppercase;
    color: #d6dce2;
    text-shadow: 1px 1px 0 #000;
  }

  .start-tiles {
    width: 100%;
    display: grid;
    grid-template-columns: repeat(6, minmax(0, 1fr));
    gap: 6px;
    align-items: stretch;
  }

  .start-tile {
    position: relative;
    aspect-ratio: 1 / 1;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: flex-start;
    padding: 13px 12px;
    background: rgba(18, 22, 27, 0.92);
    border: 1px solid #2b333b;
    color: #f4f6f8;
    text-align: left;
    cursor: pointer;
    user-select: none;
    transition:
      background-color 140ms ease,
      border-color 140ms ease,
      color 140ms ease,
      transform 140ms ease;
  }

  .start-tile.is-muted:not(.is-active) {
    color: #b4bec8;
  }

  .start-tile:hover,
  .start-tile:focus-visible {
    border-color: #76b900;
  }

  .start-tile.is-active {
    background: #76b900;
    border-color: #8ee000;
    color: #0b0d0f;
    transform: translateY(-4px);
    z-index: 2;
  }

  .start-tile-title {
    font-size: 14px;
    font-weight: 800;
    line-height: 1.2;
    letter-spacing: 0.02em;
    max-width: 100%;
  }

  .start-tile-meta {
    margin-top: 4px;
    font-size: 10.5px;
    font-weight: 800;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #76b900;
  }

  .start-tile.is-active .start-tile-meta {
    color: #0b0d0f;
    opacity: 0.8;
  }

  .start-tile-icon {
    position: absolute;
    right: 11px;
    bottom: 11px;
    width: 34px;
    height: 34px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: #e3e8ee;
  }

  .start-tile.is-muted:not(.is-active) .start-tile-icon {
    color: #8f9aa5;
  }

  .start-tile.is-active .start-tile-icon {
    color: #0b0d0f;
  }

  .start-tile-icon svg {
    width: 100%;
    height: 100%;
  }

  @media (max-width: 820px) {
    .start-tiles {
      grid-template-columns: repeat(3, minmax(0, 1fr));
      gap: 8px;
    }
    .start-center {
      gap: 32px;
    }
  }

  @media (max-width: 520px) {
    .start-tiles {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
