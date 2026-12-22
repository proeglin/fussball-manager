<script lang="ts">
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import { isTauri } from "./api";
  import {
    APP_BUILD_ID,
    APP_VERSION,
    applyPwaUpdateAndReload,
    checkForUpdates,
    detectPlatformLabel,
    GITHUB_RELEASES_PAGE_URL,
    openExternalUrl,
    type UpdateCheckResult,
  } from "./appUpdate";
  import DlcSection from "./DlcSection.svelte";
  import { anyAudioDlcInstalled, formatBytesMiB } from "./dlc";
  import {
    audioMuted,
    audioVolume,
    playTestSound,
    setAudioVolume,
    toggleAudioMuted,
  } from "./matchAudio";
  import {
    HAND_OF_GOD_PREVIEW_REQUEST,
    HAND_OF_GOD_PREVIEW_TOAST,
    TOTAL_FOOTBALL_PREVIEW_TOAST,
    type ImmersiveRevealRequest,
    type UnlockToastNotice,
  } from "./cardAssets";

  let {
    onpreviewpopup,
    onpreviewcard,
    onclose,
  }: {
    onpreviewpopup?: (notice: UnlockToastNotice) => void;
    onpreviewcard?: (req: ImmersiveRevealRequest) => void;
    onclose: () => void;
  } = $props();

  let checking = $state(false);
  let updatingPwa = $state(false);
  let dlcBusy = $state(false);
  let updateResult = $state<UpdateCheckResult | null>(null);
  let actionError = $state("");

  const platformLabel = detectPlatformLabel();
  const isLocked = $derived(updatingPwa || dlcBusy);

  async function runUpdateCheck() {
    if (checking) return;
    checking = true;
    actionError = "";
    try {
      updateResult = await checkForUpdates();
    } catch (err) {
      actionError = String(err);
    } finally {
      checking = false;
    }
  }

  async function handlePwaUpdate() {
    if (isTauri || updatingPwa) return;
    updatingPwa = true;
    actionError = "";
    try {
      await applyPwaUpdateAndReload();
    } catch (err) {
      actionError = String(err);
      updatingPwa = false;
    }
  }

  async function handleOpenUrl(url: string) {
    actionError = "";
    try {
      await openExternalUrl(url);
    } catch (err) {
      actionError = String(err);
    }
  }

  // Direkt beim Öffnen sanft auf neue Releases / PWA-Builds prüfen (offline-resilient)
  runUpdateCheck();
</script>

<Dialog open onOpenChange={(d) => !d.open && !isLocked && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-full w-full max-w-3xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark"
        data-testid="settings-modal">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

        <header class="flex items-center justify-between gap-3 border-b border-white/15 bg-[#111111] p-4">
          <div class="min-w-0">
            <Dialog.Title class="text-xl font-bold text-nv-on-dark">Einstellungen</Dialog.Title>
            <Dialog.Description class="mt-0.5 flex flex-wrap items-center gap-2 text-xs text-nv-ash">
              <span>App-Updates, Stadion-Audio &amp; DLCs</span>
              <span class="text-white/25">·</span>
              <span
                class="nv-badge border border-nv-primary/40 bg-nv-primary/10 px-2 py-0.5 text-[11px] font-bold text-nv-primary"
                data-testid="settings-platform-badge">
                {platformLabel}
              </span>
            </Dialog.Description>
          </div>
          <Dialog.CloseTrigger
            class="nv-btn-neutral size-11 shrink-0 p-0 text-lg"
            aria-label="Schließen"
            disabled={isLocked}>
            <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
            </svg>
          </Dialog.CloseTrigger>
        </header>

        <div class="scroll-y flex-1 space-y-6 p-4 md:p-5">
          <!-- Abschnitt 1: App & Update -->
          <section class="space-y-3" data-testid="settings-app-update-section">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <h2 class="text-sm font-bold uppercase tracking-wider text-nv-primary">
                App & Update
              </h2>
              <button
                type="button"
                class="nv-btn-neutral min-h-9 px-3 text-xs"
                data-testid="settings-check-update-btn"
                disabled={checking || updatingPwa}
                onclick={runUpdateCheck}>
                {checking ? "Prüfe …" : "Nach Update suchen"}
              </button>
            </div>

            <div class="nv-subpanel space-y-3.5 p-4">
              <div class="flex flex-wrap items-center justify-between gap-3">
                <div class="space-y-1">
                  <div class="flex flex-wrap items-center gap-2">
                    <span class="text-sm font-bold text-nv-on-dark">Fussball Saison</span>
                    <span
                      class="nv-badge nv-num border border-white/20 bg-[#141414] px-2 py-0.5 text-xs font-bold text-nv-on-dark"
                      data-testid="settings-app-version">
                      v{APP_VERSION}
                    </span>
                  </div>
                  <p class="font-mono text-[11px] text-nv-ash" data-testid="settings-build-id">
                    Build-ID: {APP_BUILD_ID}
                  </p>
                </div>

                {#if checking}
                  <span class="nv-badge border border-white/15 bg-[#181818] px-2.5 py-1 text-xs text-nv-ash">
                    Prüfe GitHub-Releases …
                  </span>
                {:else if updateResult?.hasAppUpdate || (!isTauri && updateResult?.hasPwaBuildUpdate)}
                  <span
                    class="nv-badge nv-num border border-nv-primary bg-nv-primary/20 px-2.5 py-1 text-xs font-bold text-nv-primary"
                    data-testid="settings-update-status">
                    Update verfügbar: {updateResult.release?.tagName ?? `v${updateResult.pwaRemote?.version ?? APP_VERSION}`}
                  </span>
                {:else if updateResult && !updateResult.error}
                  <span
                    class="nv-badge nv-num border border-nv-primary/50 bg-nv-primary/10 px-2.5 py-1 text-xs font-bold text-nv-primary"
                    data-testid="settings-update-status">
                    App ist aktuell (v{APP_VERSION})
                  </span>
                {:else if updateResult?.error}
                  <span
                    class="nv-badge border border-nv-warning-bright/60 bg-nv-warning/15 px-2.5 py-1 text-xs font-bold text-nv-on-dark"
                    data-testid="settings-update-status">
                    Offline / GitHub nicht erreichbar
                  </span>
                {/if}
              </div>

              {#if actionError}
                <p class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3 py-2 text-xs font-bold text-nv-on-dark">
                  {actionError}
                </p>
              {/if}

              {#if isTauri}
                <!-- Windows Desktop (Tauri) Update-Workflow -->
                <div class="space-y-2.5 border-t border-white/10 pt-3">
                  <p class="text-xs leading-relaxed text-nv-ash">
                    Für schnelle Updates ohne DLC-Neukopie nutze das kompakte
                    <strong class="text-nv-on-dark">Windows Update-ZIP</strong> (enthält nur
                    <code class="font-mono text-nv-on-dark">fussball-saison.exe</code> +
                    <code class="font-mono text-nv-on-dark">update-windows.ps1</code>). Spielstände,
                    Sammelkarten und installierte DLCs in <code class="font-mono text-nv-on-dark">%APPDATA%</code>
                    bleiben vollständig erhalten.
                  </p>
                  <div class="flex flex-wrap items-center gap-2">
                    {#if updateResult?.release?.windowsUpdateZip}
                      {@const upd = updateResult.release.windowsUpdateZip}
                      <button
                        type="button"
                        class="nv-btn-primary px-4 text-sm"
                        data-testid="settings-win-update-zip-btn"
                        onclick={() => handleOpenUrl(upd.downloadUrl)}>
                        Windows Update-ZIP laden ({updateResult.release.tagName} · {formatBytesMiB(upd.size)})
                      </button>
                    {:else}
                      <button
                        type="button"
                        class="nv-btn-primary px-4 text-sm"
                        data-testid="settings-win-update-zip-btn"
                        onclick={() => handleOpenUrl(updateResult?.release?.htmlUrl ?? GITHUB_RELEASES_PAGE_URL)}>
                        Windows Update-Release auf GitHub öffnen
                      </button>
                    {/if}

                    {#if updateResult?.release?.windowsSetupExe}
                      {@const setupAsset = updateResult.release.windowsSetupExe}
                      <button
                        type="button"
                        class="nv-btn-outline px-3.5 text-sm"
                        data-testid="settings-win-installer-btn"
                        onclick={() => handleOpenUrl(setupAsset.downloadUrl)}>
                        Vollständiger Installer (.exe · {formatBytesMiB(setupAsset.size)})
                      </button>
                    {/if}

                    <button
                      type="button"
                      class="nv-btn-neutral px-3.5 text-sm"
                      data-testid="settings-release-notes-btn"
                      onclick={() => handleOpenUrl(updateResult?.release?.htmlUrl ?? GITHUB_RELEASES_PAGE_URL)}>
                      Release-Notes
                    </button>
                  </div>
                </div>
              {:else}
                <!-- iPad / Web-PWA Update-Workflow -->
                <div class="space-y-2.5 border-t border-white/10 pt-3">
                  <p class="text-xs leading-relaxed text-nv-ash">
                    Erneuert den Service Worker sowie App-Shell- & WASM-Caches
                    (<code class="font-mono text-nv-on-dark">saison-pwa-*</code>) und lädt die App neu.
                    <strong class="text-nv-on-dark">Spielstände, Sammelkarten und Grafik-DLCs in IndexedDB bleiben unangetastet.</strong>
                  </p>
                  <div class="flex flex-wrap items-center gap-2">
                    {#if updateResult?.hasAppUpdate || updateResult?.hasPwaBuildUpdate}
                      <button
                        type="button"
                        class="nv-btn-primary px-4 text-sm"
                        data-testid="settings-pwa-update-btn"
                        disabled={updatingPwa || dlcBusy}
                        onclick={handlePwaUpdate}>
                        {updatingPwa ? "Aktualisiere App …" : "App aktualisieren"}
                      </button>
                    {:else}
                      <button
                        type="button"
                        class="nv-btn-outline px-4 text-sm"
                        data-testid="settings-pwa-refresh-btn"
                        disabled={updatingPwa || dlcBusy}
                        onclick={handlePwaUpdate}>
                        {updatingPwa ? "Erneuere Cache …" : "Cache erneuern & neu laden"}
                      </button>
                    {/if}
                    <a
                      href={updateResult?.release?.htmlUrl ?? GITHUB_RELEASES_PAGE_URL}
                      target="_blank"
                      rel="noopener noreferrer"
                      class="nv-btn-neutral inline-flex items-center px-3.5 text-sm no-underline"
                      data-testid="settings-release-notes-link">
                      Release-Notes
                    </a>
                  </div>
                </div>
              {/if}
            </div>
          </section>

          <!-- Abschnitt 2: Stadion-Audio -->
          <section class="space-y-3" data-testid="settings-audio-section">
            <h2 class="text-sm font-bold uppercase tracking-wider text-nv-primary">
              Stadion-Audio
            </h2>
            <div class="nv-subpanel flex flex-wrap items-center justify-between gap-3 p-4">
              <div class="flex min-w-0 flex-1 flex-wrap items-center gap-3">
                <button
                  type="button"
                  class="nv-btn-outline min-h-10 px-3 text-xs font-bold"
                  data-testid="settings-audio-mute-btn"
                  aria-pressed={$audioMuted}
                  onclick={toggleAudioMuted}>
                  {$audioMuted ? "Stumm (Aus)" : "Ton aktiv"}
                </button>
                <label class="flex min-w-44 flex-1 items-center gap-2.5 text-xs text-nv-ash">
                  <span class="shrink-0 font-bold uppercase tracking-wider">Lautstärke</span>
                  <input
                    type="range"
                    min="0"
                    max="100"
                    step="1"
                    value={$audioVolume}
                    disabled={$audioMuted}
                    aria-label="Stadion-Audio Master-Lautstärke"
                    data-testid="settings-audio-volume-slider"
                    class="h-2 flex-1 cursor-pointer accent-[#76b900] disabled:opacity-40"
                    oninput={(e) => setAudioVolume(Number((e.currentTarget as HTMLInputElement).value))} />
                  <span class="nv-num w-10 text-right font-bold text-nv-on-dark" data-testid="settings-audio-volume-value">
                    {$audioMuted ? "0%" : `${$audioVolume}%`}
                  </span>
                </label>
              </div>
              {#if $anyAudioDlcInstalled}
                <button
                  type="button"
                  class="nv-btn-neutral min-h-10 shrink-0 px-3.5 text-xs font-bold"
                  data-testid="settings-audio-test-btn"
                  disabled={$audioMuted}
                  onclick={() => void playTestSound()}>
                  Test-Pfiff
                </button>
              {:else}
                <span class="text-xs text-nv-ash">Kein Audio-DLC installiert</span>
              {/if}
            </div>
          </section>

          <!-- Abschnitt 3: Sammelkarten-Vorschau -->
          {#if onpreviewpopup || onpreviewcard}
            <section class="space-y-3" data-testid="settings-card-preview-section">
              <h2 class="text-sm font-bold uppercase tracking-wider text-nv-primary">
                Sammelkarten-Vorschau
              </h2>
              <div class="nv-subpanel flex flex-wrap items-center justify-between gap-3 p-4">
                <div class="min-w-0 flex-1 space-y-1">
                  <p class="text-sm font-bold text-nv-on-dark">
                    01/39 · Der totale Fußball <span class="text-xs font-normal text-[#86efac]">(Gewöhnlich · 3D-Karte + Beschreibung)</span>
                  </p>
                  <p class="text-xs leading-relaxed text-nv-ash">
                    Testet das Top-Right-Popup für Gewöhnlich-Karten mit flüssigem Expand in die 3D-Kartenansicht
                    inklusive Beschreibung daneben (ohne Video). Reine Vorschau — 0 Karten werden freigeschaltet.
                  </p>
                </div>
                {#if onpreviewpopup}
                  <div class="flex flex-wrap items-center gap-2 shrink-0">
                    <button
                      type="button"
                      class="nv-btn-primary min-h-10 shrink-0 px-4 text-xs font-bold"
                      data-testid="settings-card-preview-common-popup-btn"
                      onclick={() => onpreviewpopup(TOTAL_FOOTBALL_PREVIEW_TOAST)}>
                      Popup + Karte testen
                    </button>
                  </div>
                {/if}
              </div>
              <div class="nv-subpanel flex flex-wrap items-center justify-between gap-3 p-4">
                <div class="min-w-0 flex-1 space-y-1">
                  <p class="text-sm font-bold text-nv-on-dark">
                    04/39 · Die Hand Gottes <span class="text-xs font-normal text-nv-ash">(Selten · Immersive 3D-Reveal)</span>
                  </p>
                  <p class="text-xs leading-relaxed text-nv-ash">
                    Testet das klickbare Top-Right-Popup mit flüssigem Expand in die 5-Phasen-Enthüllungsanimation
                    (WM-1986-Video, Zoom-Morph bei 10,2 s &amp; 3D-Hologramm-Karte). Reine Vorschau — die Karte wird
                    dadurch nicht im Profil freigeschaltet.
                  </p>
                </div>
                <div class="flex flex-wrap items-center gap-2 shrink-0">
                  {#if onpreviewpopup}
                    <button
                      type="button"
                      class="nv-btn-primary min-h-10 shrink-0 px-4 text-xs font-bold"
                      data-testid="settings-card-preview-popup-btn"
                      onclick={() => onpreviewpopup(HAND_OF_GOD_PREVIEW_TOAST)}>
                      Popup + Reveal testen
                    </button>
                  {/if}
                  {#if onpreviewcard}
                    <button
                      type="button"
                      class="nv-btn-outline min-h-10 shrink-0 px-3.5 text-xs font-bold"
                      data-testid="settings-card-preview-btn"
                      onclick={() => onpreviewcard(HAND_OF_GOD_PREVIEW_REQUEST)}>
                      Video direkt starten
                    </button>
                  {/if}
                </div>
              </div>
            </section>
          {/if}

          <!-- Abschnitt 4: DLC herunterladen & aktualisieren -->
          <section class="space-y-3" data-testid="settings-dlc-section">
            <h2 class="text-sm font-bold uppercase tracking-wider text-nv-primary">
              DLC herunterladen & aktualisieren
            </h2>
            <DlcSection
              release={updateResult?.release ?? null}
              onBusyChange={(b) => (dlcBusy = b)}
            />
          </section>
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
