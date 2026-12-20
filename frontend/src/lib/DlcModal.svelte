<script lang="ts">
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import { isTauri } from "./api";
  import {
    dlcPacks,
    formatBytesMiB,
    getExpectedClubKitCounts,
    getExpectedPlayerFaceCount,
    importDlcLocalFolder,
    importDlcZipFile,
    importDlcZipPath,
    PACK_CLUB_KITS,
    PACK_PLAYER_FACES,
    pickDlcFolderPath,
    pickDlcZipPath,
    refreshDlcStatus,
    removeDlcPack,
    type DlcImportProgress,
  } from "./dlc";
  import { formatTimestamp } from "./storage";

  let {
    onclose,
  }: {
    onclose: () => void;
  } = $props();

  let busy = $state(false);
  let busyLabel = $state("");
  let progress = $state<DlcImportProgress | null>(null);
  let confirmRemoveId = $state<string | null>(null);
  let message = $state("");
  let error = $state("");
  let fileInput = $state<HTMLInputElement | null>(null);

  const expectedFacesCount = getExpectedPlayerFaceCount();
  const expectedKits = getExpectedClubKitCounts();
  const playerFacesPack = $derived(
    $dlcPacks.find((p) => p.pack_id === PACK_PLAYER_FACES) ?? {
      pack_id: PACK_PLAYER_FACES,
      name: "FM27 HD-Spielerbilder",
      installed: false,
      version: null,
      file_count: 0,
      total_bytes: 0,
      installed_at: null,
    },
  );
  const clubKitsPack = $derived(
    $dlcPacks.find((p) => p.pack_id === PACK_CLUB_KITS) ?? {
      pack_id: PACK_CLUB_KITS,
      name: "FM27 HD-Trikots",
      installed: false,
      version: null,
      file_count: 0,
      total_bytes: 0,
      installed_at: null,
    },
  );

  const progressPercent = $derived(
    progress && progress.total > 0
      ? Math.min(100, Math.round((progress.current / progress.total) * 100))
      : null,
  );

  refreshDlcStatus();

  async function handleImportZipClick() {
    if (busy) return;
    error = "";
    message = "";
    confirmRemoveId = null;

    if (isTauri) {
      try {
        const picked = await pickDlcZipPath();
        if (!picked) return;
        busy = true;
        busyLabel = "Entpacke DLC-ZIP verlustfrei …";
        progress = null;
        const status = await importDlcZipPath(picked);
        message = `${status.name} installiert: ${status.file_count.toLocaleString("de-DE")} Original-PNGs (${formatBytesMiB(status.total_bytes)}).`;
      } catch (err) {
        error = String(err);
      } finally {
        busy = false;
        busyLabel = "";
        progress = null;
      }
      return;
    }

    fileInput?.click();
  }

  async function handleBrowserFileSelected(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file || busy) return;
    error = "";
    message = "";
    confirmRemoveId = null;
    busy = true;
    busyLabel = `Importiere „${file.name}“ in IndexedDB …`;
    progress = { phase: "reading", current: 0, total: 1 };
    try {
      const status = await importDlcZipFile(file, (p) => {
        progress = p;
      });
      message = `${status.name} installiert: ${status.file_count.toLocaleString("de-DE")} Original-PNGs (${formatBytesMiB(status.total_bytes)}).`;
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
      busyLabel = "";
      progress = null;
    }
  }

  async function handleImportFolderClick(packId: string) {
    if (!isTauri || busy) return;
    error = "";
    message = "";
    confirmRemoveId = null;
    try {
      const picked = await pickDlcFolderPath();
      if (!picked) return;
      busy = true;
      busyLabel =
        packId === PACK_CLUB_KITS
          ? "Kopiere passende Original-Trikot-PNGs aus lokalem Ordner …"
          : "Kopiere passende Original-PNGs aus lokalem Ordner …";
      progress = null;
      const status = await importDlcLocalFolder(packId, picked);
      const unit = packId === PACK_CLUB_KITS ? "Trikots" : "Bilder";
      message = `${status.name} aus lokalem Ordner importiert: ${status.file_count.toLocaleString("de-DE")} ${unit} (${formatBytesMiB(status.total_bytes)}).`;
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
      busyLabel = "";
      progress = null;
    }
  }

  async function handleRemovePack(packId: string) {
    if (busy) return;
    error = "";
    message = "";
    busy = true;
    busyLabel = "Entferne Grafik-DLC …";
    try {
      await removeDlcPack(packId);
      confirmRemoveId = null;
      message =
        packId === PACK_CLUB_KITS
          ? "FM27 HD-Trikots entfernt. Trikot-Slots wurden sauber ausgeblendet."
          : "FM27 HD-Spielerbilder entfernt. Standard-Cartoons und Initialen sind wieder aktiv.";
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
      busyLabel = "";
    }
  }
</script>

<Dialog open onOpenChange={(d) => !d.open && !busy && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-full w-full max-w-3xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark"
        data-testid="dlc-modal">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

        <header class="flex items-center justify-between gap-3 border-b border-white/15 bg-[#111111] p-4">
          <div class="min-w-0">
            <Dialog.Title class="text-xl font-bold text-nv-on-dark">Grafik-DLC verwalten</Dialog.Title>
            <Dialog.Description class="mt-0.5 text-xs text-nv-ash">
              Optionale HD-Grafikpakete · Speicherort: {isTauri
                ? "Lokales App-Verzeichnis (Tauri · dlc://)"
                : "IndexedDB (Browser / iPad-PWA)"}
            </Dialog.Description>
          </div>
          <Dialog.CloseTrigger
            class="nv-btn-neutral size-11 shrink-0 p-0 text-lg"
            aria-label="Schließen"
            disabled={busy}>
            <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
            </svg>
          </Dialog.CloseTrigger>
        </header>

        <div class="scroll-y flex-1 space-y-5 p-4 md:p-5">
          <p class="rounded-[2px] border border-white/10 bg-[#111111] px-3.5 py-2.5 text-xs leading-relaxed text-nv-ash">
            Grafik-DLCs sind vollständig optional. Ohne installiertes Paket nutzt das Spiel automatisch
            die bisherigen Spieler-Cartoons und Initialen ohne Fehlermeldungen. Alle Original-PNGs werden
            1:1 verlustfrei importiert.
          </p>

          {#if message}
            <p
              class="rounded-[2px] border border-nv-primary bg-nv-primary/15 px-3.5 py-3 text-sm font-bold text-nv-on-dark"
              data-testid="dlc-message">
              {message}
            </p>
          {/if}
          {#if error}
            <p
              class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3.5 py-3 text-sm font-bold text-nv-on-dark"
              data-testid="dlc-error">
              {error}
            </p>
          {/if}

          {#if busy}
            <div class="nv-subpanel space-y-2 p-4" role="status" aria-live="polite">
              <div class="flex items-center justify-between gap-2 text-xs font-bold text-nv-on-dark">
                <span>{busyLabel || "Import läuft …"}</span>
                {#if progress && progressPercent !== null}
                  <span class="nv-num text-nv-primary">
                    {progress.current.toLocaleString("de-DE")} / {progress.total.toLocaleString("de-DE")} ({progressPercent}%)
                  </span>
                {/if}
              </div>
              <div class="h-2 w-full overflow-hidden rounded-[1px] bg-white/10">
                {#if progressPercent !== null}
                  <div
                    class="h-full bg-nv-primary transition-all"
                    style="width: {Math.max(4, progressPercent)}%">
                  </div>
                {:else}
                  <div class="h-full w-1/2 animate-pulse bg-nv-primary"></div>
                {/if}
              </div>
            </div>
          {/if}

          <!-- Paket 1: FM27 HD-Spielerbilder -->
          <section
            class="nv-subpanel space-y-4 p-4"
            data-testid="dlc-pack-player-faces">
            <div class="flex flex-wrap items-start justify-between gap-3">
              <div class="min-w-0 space-y-1">
                <div class="flex flex-wrap items-center gap-2">
                  <h3 class="text-base font-bold text-nv-on-dark">{playerFacesPack.name}</h3>
                  <span class="nv-badge border border-white/15 bg-[#141414] font-mono text-[10px] text-nv-ash">
                    player-faces
                  </span>
                </div>
                <p class="text-xs text-nv-ash">
                  Originalgetreue HD-Spielerporträts für bis zu {expectedFacesCount.toLocaleString("de-DE")} aktuelle
                  Kader-Spieler in Kader, Aufstellung, Transfermarkt, Statistiken & Editor.
                </p>
              </div>
              {#if playerFacesPack.installed}
                <span
                  class="nv-badge nv-num shrink-0 border border-nv-primary/60 bg-nv-primary/15 px-2.5 py-1 text-xs font-bold text-nv-primary"
                  data-testid="dlc-status-badge">
                  Installiert · {playerFacesPack.file_count.toLocaleString("de-DE")} Bilder · {formatBytesMiB(playerFacesPack.total_bytes)}
                </span>
              {:else}
                <span
                  class="nv-badge shrink-0 border border-white/15 bg-[#181818] px-2.5 py-1 text-xs font-bold text-nv-ash"
                  data-testid="dlc-status-badge">
                  Nicht installiert · Standard-Cartoons aktiv
                </span>
              {/if}
            </div>

            {#if playerFacesPack.installed}
              <div class="flex flex-wrap items-center gap-x-4 gap-y-1 border-t border-white/10 pt-2.5 text-xs text-nv-ash">
                {#if playerFacesPack.version}
                  <span>Version: <strong class="nv-num text-nv-on-dark">{playerFacesPack.version}</strong></span>
                {/if}
                {#if playerFacesPack.installed_at}
                  <span>Installiert: <strong class="nv-num text-nv-on-dark">{formatTimestamp(playerFacesPack.installed_at)}</strong></span>
                {/if}
              </div>
            {/if}

            <div class="flex flex-wrap items-center gap-2 pt-1">
              <button
                type="button"
                class="nv-btn-primary px-4 text-sm"
                data-testid="dlc-import-zip-btn"
                disabled={busy}
                onclick={handleImportZipClick}>
                {playerFacesPack.installed ? "DLC-ZIP aktualisieren" : "DLC-ZIP importieren"}
              </button>

              {#if isTauri}
                <button
                  type="button"
                  class="nv-btn-outline px-4 text-sm"
                  data-testid="dlc-import-folder-btn"
                  disabled={busy}
                  onclick={() => handleImportFolderClick(PACK_PLAYER_FACES)}>
                  Lokalen Ordner importieren
                </button>
              {/if}

              {#if playerFacesPack.installed}
                {#if confirmRemoveId === PACK_PLAYER_FACES}
                  <button
                    type="button"
                    class="nv-btn-danger px-4 text-sm"
                    data-testid="dlc-remove-confirm-btn"
                    disabled={busy}
                    onclick={() => handleRemovePack(PACK_PLAYER_FACES)}>
                    Wirklich entfernen
                  </button>
                  <button
                    type="button"
                    class="nv-btn-neutral px-3 text-sm"
                    disabled={busy}
                    onclick={() => (confirmRemoveId = null)}>
                    Abbrechen
                  </button>
                {:else}
                  <button
                    type="button"
                    class="nv-btn-neutral px-4 text-sm text-nv-ash hover:text-nv-on-dark"
                    data-testid="dlc-remove-btn"
                    disabled={busy}
                    onclick={() => (confirmRemoveId = PACK_PLAYER_FACES)}>
                    Entfernen
                  </button>
                {/if}
              {/if}
            </div>

            <input
              bind:this={fileInput}
              type="file"
              accept=".zip,application/zip"
              class="hidden"
              onchange={handleBrowserFileSelected}
            />
          </section>

          <!-- Paket 2: FM27 HD-Trikots -->
          <section
            class="nv-subpanel space-y-4 p-4"
            data-testid="dlc-pack-club-kits">
            <div class="flex flex-wrap items-start justify-between gap-3">
              <div class="min-w-0 space-y-1">
                <div class="flex flex-wrap items-center gap-2">
                  <h3 class="text-base font-bold text-nv-on-dark">{clubKitsPack.name}</h3>
                  <span class="nv-badge border border-white/15 bg-[#141414] font-mono text-[10px] text-nv-ash">
                    club-kits
                  </span>
                </div>
                <p class="text-xs text-nv-ash">
                  Originalgetreue HD-Heim- & Auswärtstrikots ({expectedKits.kits.toLocaleString("de-DE")} Trikots
                  für {expectedKits.clubs.toLocaleString("de-DE")} Klubs) im Kader-Modal und Spielbericht-Header.
                </p>
              </div>
              {#if clubKitsPack.installed}
                <span
                  class="nv-badge nv-num shrink-0 border border-nv-primary/60 bg-nv-primary/15 px-2.5 py-1 text-xs font-bold text-nv-primary"
                  data-testid="dlc-kits-status-badge">
                  Installiert · {clubKitsPack.file_count.toLocaleString("de-DE")} Trikots · {formatBytesMiB(clubKitsPack.total_bytes)}
                </span>
              {:else}
                <span
                  class="nv-badge shrink-0 border border-white/15 bg-[#181818] px-2.5 py-1 text-xs font-bold text-nv-ash"
                  data-testid="dlc-kits-status-badge">
                  Nicht installiert · Ausgeblendet
                </span>
              {/if}
            </div>

            {#if clubKitsPack.installed}
              <div class="flex flex-wrap items-center gap-x-4 gap-y-1 border-t border-white/10 pt-2.5 text-xs text-nv-ash">
                {#if clubKitsPack.version}
                  <span>Version: <strong class="nv-num text-nv-on-dark">{clubKitsPack.version}</strong></span>
                {/if}
                {#if clubKitsPack.installed_at}
                  <span>Installiert: <strong class="nv-num text-nv-on-dark">{formatTimestamp(clubKitsPack.installed_at)}</strong></span>
                {/if}
              </div>
            {/if}

            <div class="flex flex-wrap items-center gap-2 pt-1">
              <button
                type="button"
                class="nv-btn-primary px-4 text-sm"
                data-testid="dlc-kits-import-zip-btn"
                disabled={busy}
                onclick={handleImportZipClick}>
                {clubKitsPack.installed ? "DLC-ZIP aktualisieren" : "DLC-ZIP importieren"}
              </button>

              {#if isTauri}
                <button
                  type="button"
                  class="nv-btn-outline px-4 text-sm"
                  data-testid="dlc-kits-import-folder-btn"
                  disabled={busy}
                  onclick={() => handleImportFolderClick(PACK_CLUB_KITS)}>
                  Lokalen Ordner importieren
                </button>
              {/if}

              {#if clubKitsPack.installed}
                {#if confirmRemoveId === PACK_CLUB_KITS}
                  <button
                    type="button"
                    class="nv-btn-danger px-4 text-sm"
                    data-testid="dlc-kits-remove-confirm-btn"
                    disabled={busy}
                    onclick={() => handleRemovePack(PACK_CLUB_KITS)}>
                    Wirklich entfernen
                  </button>
                  <button
                    type="button"
                    class="nv-btn-neutral px-3 text-sm"
                    disabled={busy}
                    onclick={() => (confirmRemoveId = null)}>
                    Abbrechen
                  </button>
                {:else}
                  <button
                    type="button"
                    class="nv-btn-neutral px-4 text-sm text-nv-ash hover:text-nv-on-dark"
                    data-testid="dlc-kits-remove-btn"
                    disabled={busy}
                    onclick={() => (confirmRemoveId = PACK_CLUB_KITS)}>
                    Entfernen
                  </button>
                {/if}
              {/if}
            </div>
          </section>
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
