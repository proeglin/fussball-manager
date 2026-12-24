<script lang="ts">
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import { authApi, isTauri, type AuthUser } from "./api";
  import { keepDialogOpenForCardOverlays } from "./cardAssets";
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
  import { COLLECTIBLE_CARDS_ENABLED } from "./features";
  import {
    audioMuted,
    audioVolume,
    playTestSound,
    setAudioVolume,
    setSoundAtmosphereEnabled,
    setSoundChantsEnabled,
    setSoundGoalAnthemsEnabled,
    soundAtmosphereEnabled,
    soundChantsEnabled,
    soundGoalAnthemsEnabled,
    toggleAudioMuted,
  } from "./matchAudio";
  import {
    CARD_PREVIEW_ENTRIES,
    resolveCardAssetUrl,
    type ImmersiveRevealRequest,
    type UnlockToastNotice,
  } from "./cardAssets";
  import {
    formatHalfDuration,
    loadSettings,
    MAX_SIM_HALF_DURATION_SECONDS,
    MIN_SIM_HALF_DURATION_SECONDS,
    saveSettings,
  } from "./settings";
  import { userProfileStorage } from "./storage";

  type SettingsTab = "funktionen" | "zusatzinhalte" | "benutzer";

  let {
    currentUser = null,
    userAvatar = null,
    onavatarchange,
    onlogout,
    onpreviewpopup,
    onpreviewcard,
    onclose,
  }: {
    currentUser?: AuthUser | null;
    userAvatar?: string | null;
    onavatarchange?: (avatarDataUrl: string | null) => void;
    onlogout?: () => void | Promise<void>;
    onpreviewpopup?: (notice: UnlockToastNotice) => void;
    onpreviewcard?: (req: ImmersiveRevealRequest) => void;
    onclose: () => void;
  } = $props();

  let activeTab = $state<SettingsTab>("funktionen");

  // Reiter 1: Funktionen (Halbzeit-Dauer, Live-Sim-Sortierung + 3 Sound-Kategorien)
  let simHalfDuration = $state<number>(loadSettings().simHalfDurationSeconds);
  let simMoveEventMatchesToTop = $state<boolean>(loadSettings().simMoveEventMatchesToTop);
  const DURATION_PRESETS = [
    { seconds: 15, label: "15 Sek." },
    { seconds: 30, label: "30 Sek." },
    { seconds: 60, label: "1 Min." },
    { seconds: 120, label: "2 Min." },
    { seconds: 300, label: "5 Min." },
  ] as const;

  function updateHalfDuration(nextSeconds: number) {
    const saved = saveSettings({ simHalfDurationSeconds: nextSeconds });
    simHalfDuration = saved.simHalfDurationSeconds;
  }

  function updateMoveEventMatchesToTop(enabled: boolean) {
    const saved = saveSettings({ simMoveEventMatchesToTop: enabled });
    simMoveEventMatchesToTop = saved.simMoveEventMatchesToTop;
  }

  // Reiter 2: Zusatzinhalte (DLCs + Update-Check)
  let checking = $state(false);
  let updatingPwa = $state(false);
  let dlcBusy = $state(false);
  let updateResult = $state<UpdateCheckResult | null>(null);
  let actionError = $state("");

  // Reiter 3: Benutzer (Avatar + Passwort)
  let avatarFileInput = $state<HTMLInputElement | null>(null);
  let avatarBusy = $state(false);
  let avatarError = $state("");
  let avatarSuccess = $state("");

  let currentPassword = $state("");
  let newPassword = $state("");
  let confirmPassword = $state("");
  let changingPassword = $state(false);
  let loggingOut = $state(false);
  let passwordError = $state("");
  let passwordSuccess = $state("");

  const platformLabel = detectPlatformLabel();
  const isLocked = $derived(updatingPwa || dlcBusy || changingPassword || loggingOut || avatarBusy);
  const userInitials = $derived((currentUser?.username ?? "AD").slice(0, 2).toUpperCase());

  const tabs: [SettingsTab, string][] = [
    ["funktionen", "Funktionen"],
    ["zusatzinhalte", "Zusatzinhalte"],
    ["benutzer", "Benutzer"],
  ];

  function formatAuthError(err: unknown): string {
    if (err instanceof Error) return err.message;
    return String(err).replace(/^Error:\s*/i, "");
  }

  /**
   * Skaliert und schneidet ein hochgeladenes Bild quadratisch (Center-Crop) auf 192×192 px zu
   * und gibt eine kompakte WebP- oder PNG-Data-URL zurück.
   */
  async function resizeImageFileToAvatarDataUrl(file: File, targetSize = 192): Promise<string> {
    if (!file.type.startsWith("image/")) {
      throw new Error("Bitte eine gültige Bilddatei (PNG, JPG, WebP oder AVIF) auswählen.");
    }
    if (file.size > 15 * 1024 * 1024) {
      throw new Error("Die ausgewählte Bilddatei ist zu groß (max. 15 MB).");
    }

    const objectUrl = URL.createObjectURL(file);
    try {
      const img = await new Promise<HTMLImageElement>((resolve, reject) => {
        const el = new Image();
        el.onload = () => resolve(el);
        el.onerror = () => reject(new Error("Das Bild konnte nicht dekodiert werden."));
        el.src = objectUrl;
      });

      const srcW = img.naturalWidth || img.width;
      const srcH = img.naturalHeight || img.height;
      if (srcW <= 0 || srcH <= 0) {
        throw new Error("Ungültige Bildabmessungen.");
      }

      const side = Math.min(srcW, srcH);
      const sx = Math.floor((srcW - side) / 2);
      const sy = Math.floor((srcH - side) / 2);

      const canvas = document.createElement("canvas");
      canvas.width = targetSize;
      canvas.height = targetSize;
      const context = canvas.getContext("2d");
      if (!context) {
        throw new Error("Canvas-Kontext für Bildverarbeitung nicht verfügbar.");
      }
      context.imageSmoothingEnabled = true;
      context.imageSmoothingQuality = "high";
      context.clearRect(0, 0, targetSize, targetSize);
      context.drawImage(img, sx, sy, side, side, 0, 0, targetSize, targetSize);

      const webpUrl = canvas.toDataURL("image/webp", 0.88);
      if (webpUrl.startsWith("data:image/webp;base64,") && webpUrl.length < 400_000) {
        return webpUrl;
      }
      const pngUrl = canvas.toDataURL("image/png");
      if (pngUrl.startsWith("data:image/png;base64,")) {
        return pngUrl;
      }
      throw new Error("Das Bild konnte nicht als Avatar kodiert werden.");
    } finally {
      URL.revokeObjectURL(objectUrl);
    }
  }

  async function handleAvatarFileSelected(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file || avatarBusy) return;

    avatarError = "";
    avatarSuccess = "";
    avatarBusy = true;
    try {
      const dataUrl = await resizeImageFileToAvatarDataUrl(file, 192);
      await userProfileStorage.setAvatar(dataUrl);
      onavatarchange?.(dataUrl);
      avatarSuccess = "Profilbild gespeichert und oben links aktiviert.";
    } catch (err) {
      avatarError = formatAuthError(err);
    } finally {
      avatarBusy = false;
    }
  }

  async function handleRemoveAvatar() {
    if (avatarBusy || !userAvatar) return;
    avatarError = "";
    avatarSuccess = "";
    avatarBusy = true;
    try {
      await userProfileStorage.deleteAvatar();
      onavatarchange?.(null);
      avatarSuccess = "Profilbild entfernt. Initialen-Plakette ist wieder aktiv.";
    } catch (err) {
      avatarError = formatAuthError(err);
    } finally {
      avatarBusy = false;
    }
  }

  async function handleChangePassword(event: SubmitEvent) {
    event.preventDefault();
    if (changingPassword) return;
    passwordError = "";
    passwordSuccess = "";

    if (!currentPassword) {
      passwordError = "Bitte das aktuelle Passwort eingeben.";
      return;
    }
    if (!newPassword) {
      passwordError = "Bitte ein neues Passwort eingeben.";
      return;
    }
    if (newPassword !== confirmPassword) {
      passwordError = "Das neue Passwort und die Bestätigung stimmen nicht überein.";
      return;
    }

    changingPassword = true;
    try {
      await authApi.changePassword(currentPassword, newPassword);
      currentPassword = "";
      newPassword = "";
      confirmPassword = "";
      passwordSuccess = "Passwort erfolgreich geändert. Beim nächsten Login gilt das neue Passwort.";
    } catch (err) {
      passwordError = formatAuthError(err);
    } finally {
      changingPassword = false;
    }
  }

  async function handleLogoutClick() {
    if (loggingOut || !onlogout) return;
    loggingOut = true;
    try {
      await onlogout();
    } finally {
      loggingOut = false;
    }
  }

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

<Dialog open onInteractOutside={keepDialogOpenForCardOverlays} onOpenChange={(d) => !d.open && !isLocked && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/82" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-[92dvh] w-full max-w-3xl flex-col rounded-[2px] border border-[#2B333B] bg-[#14181D] text-[#F4F6F8]"
        data-testid="settings-modal">
        <span class="absolute top-0 left-0 size-3 bg-[#76B900]" aria-hidden="true"></span>

        <!-- Header -->
        <header class="flex items-center justify-between gap-3 border-b border-[#2B333B] bg-[#0F1317] px-4 py-3.5 md:px-5">
          <div class="min-w-0">
            <Dialog.Title class="text-lg font-black uppercase tracking-wider text-[#F4F6F8] md:text-xl">
              Einstellungen
            </Dialog.Title>
            <Dialog.Description class="mt-0.5 flex flex-wrap items-center gap-2 text-xs text-[#9AA4AE]">
              <span>Simulation, Zusatzinhalte &amp; Benutzerprofil</span>
              <span class="text-white/25">·</span>
              <span
                class="fs27-chip fs27-chip-on"
                data-testid="settings-platform-badge">
                {platformLabel}
              </span>
            </Dialog.Description>
          </div>
          <Dialog.CloseTrigger
            class="nv-btn-neutral size-10 shrink-0 p-0 text-lg"
            aria-label="Schließen"
            disabled={isLocked}>
            <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
            </svg>
          </Dialog.CloseTrigger>
        </header>

        <!-- 3 Reiter oben: Funktionen | Zusatzinhalte | Benutzer -->
        <div
          class="settings-tabs"
          role="tablist"
          aria-label="Einstellungs-Bereiche"
          data-testid="settings-tablist">
          {#each tabs as [id, label]}
            <button
              type="button"
              role="tab"
              aria-selected={activeTab === id}
              aria-controls={`settings-panel-${id}`}
              data-testid={`settings-tab-${id}`}
              class="settings-tab {activeTab === id ? 'is-active' : ''}"
              disabled={isLocked}
              onclick={() => (activeTab = id)}>
              {label}
            </button>
          {/each}
        </div>

        <!-- Reiter-Inhalt -->
        <div class="scroll-y flex-1 space-y-5 p-4 md:p-5">
          <!-- ============================================================= -->
          <!-- REITER 1: FUNKTIONEN                                          -->
          <!-- ============================================================= -->
          {#if activeTab === "funktionen"}
            <div
              id="settings-panel-funktionen"
              role="tabpanel"
              data-testid="settings-panel-funktionen"
              class="space-y-5">
              <!-- 1. Halbzeitdauer der automatischen KI-Simulation -->
              <section class="space-y-2.5" data-testid="settings-half-duration-section">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h2 class="text-xs font-black uppercase tracking-wider text-[#76B900]">
                      Länge der automatisch simulierten Halbzeiten
                    </h2>
                    <p class="mt-0.5 text-xs text-[#9AA4AE]">
                      Steuert die Echtzeit-Dauer pro Halbzeit (1. &amp; 2. Hälfte) in der KI-Live-Konferenz.
                    </p>
                  </div>
                  <span
                    class="fs27-chip fs27-chip-on nv-num px-3 py-1 text-xs"
                    data-testid="settings-half-duration-value">
                    {formatHalfDuration(simHalfDuration)}
                  </span>
                </div>

                <div class="nv-subpanel space-y-3.5 p-4">
                  <div class="space-y-2">
                    <input
                      type="range"
                      min={MIN_SIM_HALF_DURATION_SECONDS}
                      max={MAX_SIM_HALF_DURATION_SECONDS}
                      step="5"
                      value={simHalfDuration}
                      aria-label="Länge einer automatisch simulierten Halbzeit in Sekunden"
                      data-testid="settings-half-duration-slider"
                      class="h-2.5 w-full cursor-pointer accent-[#76b900]"
                      oninput={(e) =>
                        updateHalfDuration(Number((e.currentTarget as HTMLInputElement).value))} />
                    <div class="nv-num flex justify-between text-[10.5px] font-bold text-[#8B96A2]">
                      <span>15 Sek.</span>
                      <span>1 Min.</span>
                      <span>2 Min.</span>
                      <span>3 Min.</span>
                      <span>5 Min.</span>
                    </div>
                  </div>

                  <div class="flex flex-wrap items-center gap-1.5 border-t border-white/10 pt-3">
                    <span class="mr-1 text-[10.5px] font-bold uppercase tracking-wider text-[#9AA4AE]">
                      Schnellwahl:
                    </span>
                    {#each DURATION_PRESETS as preset}
                      <button
                        type="button"
                        class="fs27-chip nv-num cursor-pointer {simHalfDuration === preset.seconds
                          ? 'fs27-chip-on'
                          : 'hover:border-[#76B900]'}"
                        data-testid={`settings-half-preset-${preset.seconds}`}
                        onclick={() => updateHalfDuration(preset.seconds)}>
                        {preset.label}
                      </button>
                    {/each}
                  </div>
                </div>
              </section>

              <!-- 2. KI-Live-Konferenz: Reihenfolge bei Live-Ereignissen -->
              <section class="space-y-2.5" data-testid="settings-live-sim-section">
                <h2 class="text-xs font-black uppercase tracking-wider text-[#76B900]">
                  KI-Live-Konferenz
                </h2>

                <div class="nv-subpanel">
                  <div class="flex items-center justify-between gap-3 px-4 py-3">
                    <div class="min-w-0">
                      <p class="text-sm font-bold text-[#F4F6F8]">
                        Ereignis-Spiele nach oben verschieben
                      </p>
                      <p class="text-xs text-[#9AA4AE]">
                        Spiele, in denen gerade etwas passiert, während der KI-Simulation automatisch ganz nach oben schieben
                      </p>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={simMoveEventMatchesToTop}
                      aria-label="Ereignis-Spiele nach oben verschieben aktivieren oder deaktivieren"
                      data-testid="settings-toggle-move-event-top"
                      class="sound-switch {simMoveEventMatchesToTop ? 'is-on' : ''}"
                      onclick={() => updateMoveEventMatchesToTop(!simMoveEventMatchesToTop)}>
                      <span class="sound-switch-knob"></span>
                      <span class="sound-switch-lbl">{simMoveEventMatchesToTop ? "EIN" : "AUS"}</span>
                    </button>
                  </div>
                </div>
              </section>

              <!-- 3. Sounds während der Simulation (3 Einzelschalter + Master-Lautstärke) -->
              <section class="space-y-2.5" data-testid="settings-audio-section">
                <div>
                  <h2 class="text-xs font-black uppercase tracking-wider text-[#76B900]">
                    Sounds während der Simulation
                  </h2>
                  <p class="mt-0.5 text-xs text-[#9AA4AE]">
                    Einzelne Audio-Kategorien während der Live-Simulation aktivieren oder stummschalten.
                  </p>
                </div>

                <div class="nv-subpanel divide-y divide-white/10">
                  <!-- Fangesänge -->
                  <div class="flex items-center justify-between gap-3 px-4 py-3">
                    <div class="min-w-0">
                      <p class="text-sm font-bold text-[#F4F6F8]">Fangesänge</p>
                      <p class="text-xs text-[#9AA4AE]">
                        Authentische Heim- &amp; Auswärts-Fangesänge während der laufenden Partie
                      </p>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={$soundChantsEnabled}
                      aria-label="Fangesänge aktivieren oder deaktivieren"
                      data-testid="settings-toggle-chants"
                      class="sound-switch {$soundChantsEnabled ? 'is-on' : ''}"
                      onclick={() => setSoundChantsEnabled(!$soundChantsEnabled)}>
                      <span class="sound-switch-knob"></span>
                      <span class="sound-switch-lbl">{$soundChantsEnabled ? "EIN" : "AUS"}</span>
                    </button>
                  </div>

                  <!-- Stimmung -->
                  <div class="flex items-center justify-between gap-3 px-4 py-3">
                    <div class="min-w-0">
                      <p class="text-sm font-bold text-[#F4F6F8]">Stimmung</p>
                      <p class="text-xs text-[#9AA4AE]">
                        Stadion-Grundrauschen, An-/Abpfiff, Foul-Pfiffe, Torjubel &amp; Buh-Rufe
                      </p>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={$soundAtmosphereEnabled}
                      aria-label="Stimmung aktivieren oder deaktivieren"
                      data-testid="settings-toggle-atmosphere"
                      class="sound-switch {$soundAtmosphereEnabled ? 'is-on' : ''}"
                      onclick={() => setSoundAtmosphereEnabled(!$soundAtmosphereEnabled)}>
                      <span class="sound-switch-knob"></span>
                      <span class="sound-switch-lbl">{$soundAtmosphereEnabled ? "EIN" : "AUS"}</span>
                    </button>
                  </div>

                  <!-- Torhymnen -->
                  <div class="flex items-center justify-between gap-3 px-4 py-3">
                    <div class="min-w-0">
                      <p class="text-sm font-bold text-[#F4F6F8]">Torhymnen</p>
                      <p class="text-xs text-[#9AA4AE]">
                        Vereinsspezifische Torhymnen bei Heimtoren sowie Pre-Match-Vereinshymnen
                      </p>
                    </div>
                    <button
                      type="button"
                      role="switch"
                      aria-checked={$soundGoalAnthemsEnabled}
                      aria-label="Torhymnen aktivieren oder deaktivieren"
                      data-testid="settings-toggle-goal-anthems"
                      class="sound-switch {$soundGoalAnthemsEnabled ? 'is-on' : ''}"
                      onclick={() => setSoundGoalAnthemsEnabled(!$soundGoalAnthemsEnabled)}>
                      <span class="sound-switch-knob"></span>
                      <span class="sound-switch-lbl">{$soundGoalAnthemsEnabled ? "EIN" : "AUS"}</span>
                    </button>
                  </div>

                  <!-- Kompakte Master-Lautstärke -->
                  <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5">
                    <div class="flex min-w-0 flex-1 flex-wrap items-center gap-3">
                      <button
                        type="button"
                        class="nv-btn-outline min-h-9 px-3 text-xs font-bold"
                        data-testid="settings-audio-mute-btn"
                        aria-pressed={$audioMuted}
                        onclick={toggleAudioMuted}>
                        {$audioMuted ? "Stumm (Aus)" : "Ton aktiv"}
                      </button>
                      <label class="flex min-w-44 flex-1 items-center gap-2.5 text-xs text-[#9AA4AE]">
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
                          oninput={(e) =>
                            setAudioVolume(Number((e.currentTarget as HTMLInputElement).value))} />
                        <span
                          class="nv-num w-10 text-right font-bold text-[#F4F6F8]"
                          data-testid="settings-audio-volume-value">
                          {$audioMuted ? "0%" : `${$audioVolume}%`}
                        </span>
                      </label>
                    </div>
                    {#if $anyAudioDlcInstalled}
                      <button
                        type="button"
                        class="nv-btn-neutral min-h-9 shrink-0 px-3 text-xs font-bold"
                        data-testid="settings-audio-test-btn"
                        disabled={$audioMuted}
                        onclick={() => void playTestSound()}>
                        Test-Pfiff
                      </button>
                    {:else}
                      <span class="text-[11px] text-[#8B96A2]">Audio-DLC unter „Zusatzinhalte“ ladbar</span>
                    {/if}
                  </div>
                </div>
              </section>
            </div>

          <!-- ============================================================= -->
          <!-- REITER 2: ZUSATZINHALTE (DLC-Upload/Verwaltung + App-Update)  -->
          <!-- ============================================================= -->
          {:else if activeTab === "zusatzinhalte"}
            <div
              id="settings-panel-zusatzinhalte"
              role="tabpanel"
              data-testid="settings-panel-zusatzinhalte"
              class="space-y-6">
              <!-- DLC-Inhalte hochladen / installieren / verwalten -->
              <section class="space-y-3" data-testid="settings-dlc-section">
                <h2 class="text-xs font-black uppercase tracking-wider text-[#76B900]">
                  DLC-Inhalte hochladen &amp; verwalten
                </h2>
                <DlcSection
                  release={updateResult?.release ?? null}
                  onBusyChange={(b) => (dlcBusy = b)}
                />
              </section>

              <!-- App & Update -->
              <section class="space-y-3 border-t border-white/10 pt-5" data-testid="settings-app-update-section">
                <div class="flex flex-wrap items-center justify-between gap-2">
                  <h2 class="text-xs font-black uppercase tracking-wider text-[#76B900]">
                    App &amp; Update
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
                        <span class="text-sm font-bold text-[#F4F6F8]">Fussball Saison</span>
                        <span
                          class="nv-badge nv-num border border-white/20 bg-[#141414] px-2 py-0.5 text-xs font-bold text-[#F4F6F8]"
                          data-testid="settings-app-version">
                          v{APP_VERSION}
                        </span>
                      </div>
                      <p class="font-mono text-[11px] text-[#9AA4AE]" data-testid="settings-build-id">
                        Build-ID: {APP_BUILD_ID}
                      </p>
                    </div>

                    {#if checking}
                      <span class="nv-badge border border-white/15 bg-[#181818] px-2.5 py-1 text-xs text-[#9AA4AE]">
                        Prüfe GitHub-Releases …
                      </span>
                    {:else if updateResult?.hasAppUpdate || (!isTauri && updateResult?.hasPwaBuildUpdate)}
                      <span
                        class="nv-badge nv-num border border-[#76B900] bg-[#76B900]/20 px-2.5 py-1 text-xs font-bold text-[#76B900]"
                        data-testid="settings-update-status">
                        Update verfügbar: {updateResult.release?.tagName ?? `v${updateResult.pwaRemote?.version ?? APP_VERSION}`}
                      </span>
                    {:else if updateResult && !updateResult.error}
                      <span
                        class="nv-badge nv-num border border-[#76B900]/50 bg-[#76B900]/10 px-2.5 py-1 text-xs font-bold text-[#76B900]"
                        data-testid="settings-update-status">
                        App ist aktuell (v{APP_VERSION})
                      </span>
                    {:else if updateResult?.error}
                      <span
                        class="nv-badge border border-nv-warning-bright/60 bg-nv-warning/15 px-2.5 py-1 text-xs font-bold text-[#F4F6F8]"
                        data-testid="settings-update-status">
                        Offline / GitHub nicht erreichbar
                      </span>
                    {/if}
                  </div>

                  {#if actionError}
                    <p class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3 py-2 text-xs font-bold text-[#F4F6F8]">
                      {actionError}
                    </p>
                  {/if}

                  {#if isTauri}
                    <div class="space-y-2.5 border-t border-white/10 pt-3">
                      <p class="text-xs leading-relaxed text-[#9AA4AE]">
                        Für schnelle Updates ohne DLC-Neukopie nutze das kompakte
                        <strong class="text-[#F4F6F8]">Windows Update-ZIP</strong>. Spielstände{COLLECTIBLE_CARDS_ENABLED ? ", Sammelkarten" : ""} und installierte DLCs in <code class="font-mono text-[#F4F6F8]">%APPDATA%</code>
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
                    <div class="space-y-2.5 border-t border-white/10 pt-3">
                      <p class="text-xs leading-relaxed text-[#9AA4AE]">
                        Erneuert den Service Worker sowie App-Shell- &amp; WASM-Caches.
                        <strong class="text-[#F4F6F8]">Spielstände{COLLECTIBLE_CARDS_ENABLED ? ", Sammelkarten" : ""} und DLCs in IndexedDB bleiben unangetastet.</strong>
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

              <!-- Optionale Sammelkarten-Vorschau (kompakt eingeklappt, hinter Feature-Flag) -->
              {#if COLLECTIBLE_CARDS_ENABLED && (onpreviewpopup || onpreviewcard)}
                <details
                  class="nv-subpanel border-t border-white/10"
                  data-testid="settings-card-preview-section">
                  <summary class="flex cursor-pointer items-center justify-between gap-2 px-4 py-3 text-xs font-bold uppercase tracking-wider text-[#9AA4AE] hover:text-[#F4F6F8]">
                    <span>Sammelkarten-Vorschau ({CARD_PREVIEW_ENTRIES.length})</span>
                    <span class="text-[11px] font-normal normal-case">Aufklappen ▾</span>
                  </summary>
                  <div
                    class="scroll-y max-h-[280px] divide-y divide-white/10 border-t border-white/10"
                    data-testid="settings-card-preview-list">
                    {#each CARD_PREVIEW_ENTRIES as entry (entry.achievementId)}
                      {@const thumbUrl = resolveCardAssetUrl(entry.card.artwork_path)}
                      <div
                        class="flex flex-wrap items-center justify-between gap-2.5 px-3.5 py-2.5"
                        data-testid={`settings-card-preview-row-${entry.card.card_id}`}>
                        <div class="flex min-w-0 flex-1 items-center gap-3">
                          {#if thumbUrl}
                            <img
                              src={thumbUrl}
                              alt={`${entry.card.card_number} ${entry.card.title}`}
                              class="aspect-[2/3] w-8 shrink-0 rounded-[2px] border border-white/15 object-cover"
                              loading="lazy" />
                          {/if}
                          <div class="min-w-0 flex-1">
                            <p class="truncate text-sm font-bold text-[#F4F6F8]">
                              <span class="nv-num text-[#9AA4AE]">{entry.card.card_number}</span>
                              <span class="mx-1 text-white/25">·</span>
                              <span>{entry.card.title}</span>
                            </p>
                            <p class="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11px] text-[#9AA4AE]">
                              <span
                                class="font-semibold {entry.rarity === 'common'
                                  ? 'text-[#86efac]'
                                  : entry.rarity === 'rare'
                                    ? 'text-[#93c5fd]'
                                    : entry.rarity === 'epic'
                                      ? 'text-[#d8b4fe]'
                                      : 'text-[#fde047]'}">
                                {entry.rarityLabel}
                              </span>
                              <span class="text-white/25">·</span>
                              <span>{entry.modeLabel}</span>
                            </p>
                          </div>
                        </div>

                        <div class="flex shrink-0 flex-wrap items-center gap-1.5">
                          {#if onpreviewpopup}
                            <button
                              type="button"
                              class="nv-btn-primary min-h-9 shrink-0 px-3 text-xs font-bold"
                              data-testid={`settings-card-preview-popup-${entry.card.card_id}`}
                              onclick={() => onpreviewpopup(entry.toast)}>
                              {entry.revealRequest ? "Popup + Reveal" : "Popup + Karte"}
                            </button>
                          {/if}
                          {#if onpreviewcard && entry.revealRequest}
                            {@const req = entry.revealRequest}
                            <button
                              type="button"
                              class="nv-btn-outline min-h-9 shrink-0 px-3 text-xs font-bold"
                              data-testid={`settings-card-preview-video-${entry.card.card_id}`}
                              onclick={() => onpreviewcard(req)}>
                              Video direkt
                            </button>
                          {/if}
                        </div>
                      </div>
                    {/each}
                  </div>
                </details>
              {/if}
            </div>

          <!-- ============================================================= -->
          <!-- REITER 3: BENUTZER (Avatar-Upload + Passwort ändern)          -->
          <!-- ============================================================= -->
          {:else}
            <div
              id="settings-panel-benutzer"
              role="tabpanel"
              data-testid="settings-panel-benutzer"
              class="space-y-5">
              {#if currentUser}
                <!-- Aktives Benutzerkonto -->
                <section class="nv-subpanel flex flex-wrap items-center justify-between gap-3 p-4" data-testid="settings-account-section">
                  <div class="min-w-0 space-y-0.5">
                    <p class="text-[11px] font-bold uppercase tracking-wider text-[#9AA4AE]">
                      Aktiver Benutzer
                    </p>
                    <p class="truncate text-sm font-bold text-[#F4F6F8]" data-testid="settings-current-user">
                      Angemeldet als: <span class="text-[#76B900]">{currentUser.username}</span>
                    </p>
                  </div>
                  {#if onlogout}
                    <button
                      type="button"
                      class="nv-btn-outline min-h-10 px-3.5 text-xs font-bold"
                      data-testid="settings-logout-btn"
                      disabled={isLocked}
                      onclick={handleLogoutClick}>
                      {loggingOut ? "Melde ab …" : "Abmelden / Benutzer wechseln"}
                    </button>
                  {/if}
                </section>

                <!-- Benutzer-Avatar hochladen -->
                <section class="space-y-2.5" data-testid="settings-avatar-section">
                  <h2 class="text-xs font-black uppercase tracking-wider text-[#76B900]">
                    Profilbild / Avatar
                  </h2>
                  <div class="nv-subpanel space-y-3.5 p-4">
                    <div class="flex flex-wrap items-center gap-4">
                      <div
                        class="avatar-preview"
                        data-testid="settings-avatar-preview">
                        {#if userAvatar}
                          <img
                            src={userAvatar}
                            alt={`Avatar von ${currentUser.username}`}
                            class="avatar-preview-img"
                            data-testid="settings-avatar-preview-img" />
                        {:else}
                          <span>{userInitials}</span>
                        {/if}
                      </div>

                      <div class="min-w-0 flex-1 space-y-2">
                        <p class="text-xs leading-relaxed text-[#9AA4AE]">
                          Lade ein eigenes Bild hoch (PNG, JPG, WebP oder AVIF). Es wird automatisch quadratisch auf
                          192×192 px skaliert, pro Benutzer gespeichert und oben links in der Benutzer-Plakette angezeigt.
                        </p>
                        <div class="flex flex-wrap items-center gap-2">
                          <button
                            type="button"
                            class="nv-btn-primary min-h-10 px-4 text-xs font-bold"
                            data-testid="settings-avatar-upload-btn"
                            disabled={isLocked}
                            onclick={() => avatarFileInput?.click()}>
                            {avatarBusy ? "Verarbeite Bild …" : userAvatar ? "Neues Bild hochladen" : "Avatar hochladen"}
                          </button>
                          {#if userAvatar}
                            <button
                              type="button"
                              class="nv-btn-neutral min-h-10 px-3.5 text-xs font-bold"
                              data-testid="settings-avatar-remove-btn"
                              disabled={isLocked}
                              onclick={handleRemoveAvatar}>
                              Avatar entfernen
                            </button>
                          {/if}
                        </div>
                      </div>
                    </div>

                    <input
                      bind:this={avatarFileInput}
                      type="file"
                      accept="image/png,image/jpeg,image/webp,image/avif,image/gif"
                      class="hidden"
                      tabindex="-1"
                      aria-hidden="true"
                      data-testid="settings-avatar-input"
                      onchange={handleAvatarFileSelected} />

                    {#if avatarError}
                      <p
                        role="alert"
                        class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3 py-2 text-xs font-bold text-[#F4F6F8]"
                        data-testid="settings-avatar-error">
                        {avatarError}
                      </p>
                    {/if}
                    {#if avatarSuccess}
                      <p
                        role="status"
                        class="rounded-[2px] border border-[#76B900] bg-[#76B900]/15 px-3 py-2 text-xs font-bold text-[#F4F6F8]"
                        data-testid="settings-avatar-success">
                        {avatarSuccess}
                      </p>
                    {/if}
                  </div>
                </section>

                <!-- Passwort ändern -->
                <section class="space-y-2.5" data-testid="settings-password-section">
                  <h2 class="text-xs font-black uppercase tracking-wider text-[#76B900]">
                    Passwort ändern
                  </h2>
                  <form class="nv-subpanel space-y-3 p-4" onsubmit={handleChangePassword} novalidate>
                    <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
                      <div class="space-y-1">
                        <label
                          for="settings-pw-current"
                          class="block text-[11px] font-bold uppercase tracking-wider text-[#9AA4AE]">
                          Aktuelles Passwort
                        </label>
                        <input
                          id="settings-pw-current"
                          type="password"
                          class="nv-field w-full text-sm"
                          data-testid="settings-current-password"
                          autocomplete="current-password"
                          bind:value={currentPassword}
                          disabled={changingPassword}
                          required />
                      </div>
                      <div class="space-y-1">
                        <label
                          for="settings-pw-new"
                          class="block text-[11px] font-bold uppercase tracking-wider text-[#9AA4AE]">
                          Neues Passwort
                        </label>
                        <input
                          id="settings-pw-new"
                          type="password"
                          class="nv-field w-full text-sm"
                          data-testid="settings-new-password"
                          autocomplete="new-password"
                          bind:value={newPassword}
                          disabled={changingPassword}
                          required />
                      </div>
                      <div class="space-y-1">
                        <label
                          for="settings-pw-confirm"
                          class="block text-[11px] font-bold uppercase tracking-wider text-[#9AA4AE]">
                          Bestätigen
                        </label>
                        <input
                          id="settings-pw-confirm"
                          type="password"
                          class="nv-field w-full text-sm"
                          data-testid="settings-confirm-password"
                          autocomplete="new-password"
                          bind:value={confirmPassword}
                          disabled={changingPassword}
                          required />
                      </div>
                    </div>

                    {#if passwordError}
                      <p
                        role="alert"
                        class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3 py-2 text-xs font-bold text-[#F4F6F8]"
                        data-testid="settings-password-error">
                        {passwordError}
                      </p>
                    {/if}

                    {#if passwordSuccess}
                      <p
                        role="status"
                        class="rounded-[2px] border border-[#76B900] bg-[#76B900]/15 px-3 py-2 text-xs font-bold text-[#F4F6F8]"
                        data-testid="settings-password-success">
                        {passwordSuccess}
                      </p>
                    {/if}

                    <div class="flex justify-end">
                      <button
                        type="submit"
                        class="nv-btn-primary min-h-10 px-4 text-sm"
                        data-testid="settings-change-password-btn"
                        disabled={changingPassword}>
                        {changingPassword ? "Speichere …" : "Passwort ändern"}
                      </button>
                    </div>
                  </form>
                </section>
              {/if}
            </div>
          {/if}
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>

<style>
  .settings-tabs {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    background: #0d1014;
    border-bottom: 1px solid #2b333b;
  }

  .settings-tab {
    min-height: 44px;
    padding: 10px 12px;
    background: transparent;
    border: 0;
    border-bottom: 3px solid transparent;
    color: #9aa4ae;
    font-size: 12.5px;
    font-weight: 800;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    cursor: pointer;
    transition: color 140ms ease, background-color 140ms ease, border-color 140ms ease;
  }

  .settings-tab:hover:not(:disabled) {
    color: #f4f6f8;
    background: rgba(255, 255, 255, 0.03);
  }

  .settings-tab.is-active {
    color: #76b900;
    border-bottom-color: #76b900;
    background: rgba(118, 185, 0, 0.08);
  }

  .settings-tab:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .sound-switch {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-width: 78px;
    min-height: 34px;
    padding: 4px 10px 4px 6px;
    border: 1px solid #35404b;
    background: #1a2026;
    color: #9aa4ae;
    font-size: 11px;
    font-weight: 900;
    letter-spacing: 0.06em;
    cursor: pointer;
    flex-shrink: 0;
    transition: background-color 140ms ease, border-color 140ms ease, color 140ms ease;
  }

  .sound-switch.is-on {
    background: #76b900;
    border-color: #8ee000;
    color: #0b0d0f;
    flex-direction: row-reverse;
    padding: 4px 6px 4px 10px;
  }

  .sound-switch-knob {
    width: 18px;
    height: 18px;
    background: #8b96a2;
    flex-shrink: 0;
    transition: background-color 140ms ease;
  }

  .sound-switch.is-on .sound-switch-knob {
    background: #0b0d0f;
  }

  .sound-switch-lbl {
    user-select: none;
  }

  .avatar-preview {
    width: 68px;
    height: 68px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    background: #76b900;
    color: #0b0d0f;
    border: 2px solid #2b333b;
    font-size: 24px;
    font-weight: 900;
    overflow: hidden;
  }

  .avatar-preview-img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
</style>
