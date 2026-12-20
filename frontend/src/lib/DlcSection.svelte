<script lang="ts">
  import { isTauri } from "./api";
  import {
    getDlcAssetForPack,
    type GithubReleaseInfo,
  } from "./appUpdate";
  import {
    dlcPacks,
    downloadDlcLatest,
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
    type DlcDownloadProgress,
    type DlcImportProgress,
    type DlcPackStatus,
  } from "./dlc";
  import { formatTimestamp } from "./storage";

  let {
    release = null,
    onBusyChange,
  }: {
    release?: GithubReleaseInfo | null;
    onBusyChange?: (busy: boolean) => void;
  } = $props();

  let busy = $state(false);
  let busyPackId = $state<string | null>(null);
  let busyLabel = $state("");
  let importProgress = $state<DlcImportProgress | null>(null);
  let downloadProgress = $state<DlcDownloadProgress | null>(null);
  let confirmRemoveId = $state<string | null>(null);
  let message = $state("");
  let error = $state("");
  let fileInput = $state<HTMLInputElement | null>(null);

  const expectedFacesCount = getExpectedPlayerFaceCount();
  const expectedKits = getExpectedClubKitCounts();

  const playerFacesPack = $derived<DlcPackStatus>(
    $dlcPacks.find((p) => p.pack_id === PACK_PLAYER_FACES) ?? {
      pack_id: PACK_PLAYER_FACES,
      name: "FM27 HD-Spielerbilder",
      installed: false,
      version: null,
      release_tag: null,
      file_count: 0,
      total_bytes: 0,
      installed_at: null,
    },
  );
  const clubKitsPack = $derived<DlcPackStatus>(
    $dlcPacks.find((p) => p.pack_id === PACK_CLUB_KITS) ?? {
      pack_id: PACK_CLUB_KITS,
      name: "FM27 HD-Trikots",
      installed: false,
      version: null,
      release_tag: null,
      file_count: 0,
      total_bytes: 0,
      installed_at: null,
    },
  );

  const facesAsset = $derived(getDlcAssetForPack(release, PACK_PLAYER_FACES));
  const kitsAsset = $derived(getDlcAssetForPack(release, PACK_CLUB_KITS));
  const latestTag = $derived(release?.tagName ?? null);

  function setBusyState(next: boolean, packId: string | null = null, label = "") {
    busy = next;
    busyPackId = next ? packId : null;
    busyLabel = next ? label : "";
    onBusyChange?.(next);
  }

  function hasDlcUpdate(pack: DlcPackStatus): boolean {
    if (!pack.installed || !latestTag) return false;
    return pack.release_tag !== latestTag;
  }

  const progressPercent = $derived.by(() => {
    if (downloadProgress) {
      if (downloadProgress.phase === "extracting") return null;
      return downloadProgress.percent;
    }
    if (importProgress && importProgress.total > 0) {
      return Math.min(100, Math.round((importProgress.current / importProgress.total) * 100));
    }
    return null;
  });

  const progressDetailText = $derived.by(() => {
    if (downloadProgress) {
      if (downloadProgress.phase === "extracting") {
        return "Entpacke Original-PNGs verlustfrei …";
      }
      const dl = formatBytesMiB(downloadProgress.downloaded_bytes);
      if (downloadProgress.total_bytes && downloadProgress.total_bytes > 0) {
        const tot = formatBytesMiB(downloadProgress.total_bytes);
        return `${dl} / ${tot}${downloadProgress.percent !== null ? ` (${downloadProgress.percent}%)` : ""}`;
      }
      return `${dl} geladen`;
    }
    if (importProgress && importProgress.total > 0 && progressPercent !== null) {
      return `${importProgress.current.toLocaleString("de-DE")} / ${importProgress.total.toLocaleString("de-DE")} (${progressPercent}%)`;
    }
    return "";
  });

  refreshDlcStatus();

  async function handleDownloadLatestClick(packId: string) {
    if (!isTauri || busy) return;
    error = "";
    message = "";
    confirmRemoveId = null;
    const asset = getDlcAssetForPack(release, packId);
    const labelName = packId === PACK_CLUB_KITS ? "FM27 HD-Trikots" : "FM27 HD-Spielerbilder";
    setBusyState(true, packId, `Lade ${labelName} von GitHub herunter …`);
    importProgress = null;
    downloadProgress = {
      pack_id: packId,
      phase: "downloading",
      downloaded_bytes: 0,
      total_bytes: asset.size || null,
      percent: 0,
    };
    try {
      const status = await downloadDlcLatest(packId, asset.downloadUrl, latestTag, (p) => {
        downloadProgress = p;
        if (p.phase === "extracting") {
          busyLabel = `Installiere ${labelName} verlustfrei …`;
        }
      });
      const tagNote = status.release_tag ? ` (${status.release_tag})` : "";
      message = `${status.name}${tagNote} installiert: ${status.file_count.toLocaleString("de-DE")} Original-PNGs (${formatBytesMiB(status.total_bytes)}).`;
    } catch (err) {
      error = String(err);
    } finally {
      setBusyState(false);
      downloadProgress = null;
      importProgress = null;
    }
  }

  async function handleImportZipClick() {
    if (busy) return;
    error = "";
    message = "";
    confirmRemoveId = null;

    if (isTauri) {
      try {
        const picked = await pickDlcZipPath();
        if (!picked) return;
        setBusyState(true, null, "Entpacke DLC-ZIP verlustfrei …");
        importProgress = null;
        downloadProgress = null;
        const status = await importDlcZipPath(picked, latestTag);
        message = `${status.name} installiert: ${status.file_count.toLocaleString("de-DE")} Original-PNGs (${formatBytesMiB(status.total_bytes)}).`;
      } catch (err) {
        error = String(err);
      } finally {
        setBusyState(false);
        importProgress = null;
        downloadProgress = null;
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
    setBusyState(true, null, `Importiere „${file.name}“ in IndexedDB …`);
    downloadProgress = null;
    importProgress = { phase: "reading", current: 0, total: 1 };
    try {
      const status = await importDlcZipFile(
        file,
        (p) => {
          importProgress = p;
        },
        latestTag,
      );
      const tagNote = status.release_tag ? ` (${status.release_tag})` : "";
      message = `${status.name}${tagNote} installiert: ${status.file_count.toLocaleString("de-DE")} Original-PNGs (${formatBytesMiB(status.total_bytes)}).`;
    } catch (err) {
      error = String(err);
    } finally {
      setBusyState(false);
      importProgress = null;
      downloadProgress = null;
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
      setBusyState(
        true,
        packId,
        packId === PACK_CLUB_KITS
          ? "Kopiere passende Original-Trikot-PNGs aus lokalem Ordner …"
          : "Kopiere passende Original-PNGs aus lokalem Ordner …",
      );
      importProgress = null;
      downloadProgress = null;
      const status = await importDlcLocalFolder(packId, picked);
      const unit = packId === PACK_CLUB_KITS ? "Trikots" : "Bilder";
      message = `${status.name} aus lokalem Ordner importiert: ${status.file_count.toLocaleString("de-DE")} ${unit} (${formatBytesMiB(status.total_bytes)}).`;
    } catch (err) {
      error = String(err);
    } finally {
      setBusyState(false);
      importProgress = null;
      downloadProgress = null;
    }
  }

  async function handleRemovePack(packId: string) {
    if (busy) return;
    error = "";
    message = "";
    setBusyState(true, packId, "Entferne Grafik-DLC …");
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
      setBusyState(false);
    }
  }
</script>

<div class="space-y-4">
  {#if !isTauri}
    <p
      class="rounded-[2px] border border-nv-primary/35 bg-nv-primary/10 px-3.5 py-2.5 text-xs leading-relaxed text-nv-on-dark"
      data-testid="dlc-ipad-hint">
      Auf dem iPad zuerst die ZIP über Safari laden, danach hier direkt importieren – Spielstände bleiben erhalten.
    </p>
  {:else}
    <p class="rounded-[2px] border border-white/10 bg-[#111111] px-3.5 py-2.5 text-xs leading-relaxed text-nv-ash">
      Grafik-DLCs sind vollständig optional und werden getrennt im App-Datenordner gespeichert (bleiben bei
      App-Updates erhalten). Ohne installiertes Paket nutzt das Spiel automatisch Cartoons und Initialen.
    </p>
  {/if}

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
    <div class="nv-subpanel space-y-2 p-4" role="status" aria-live="polite" data-testid="dlc-progress">
      <div class="flex flex-wrap items-center justify-between gap-2 text-xs font-bold text-nv-on-dark">
        <span>{busyLabel || "Vorgang läuft …"}</span>
        {#if progressDetailText}
          <span class="nv-num text-nv-primary">{progressDetailText}</span>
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
  <section class="nv-subpanel space-y-3.5 p-4" data-testid="dlc-pack-player-faces">
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div class="min-w-0 space-y-1">
        <div class="flex flex-wrap items-center gap-2">
          <h3 class="text-base font-bold text-nv-on-dark">{playerFacesPack.name}</h3>
          <span class="nv-badge border border-white/15 bg-[#141414] font-mono text-[10px] text-nv-ash">
            player-faces
          </span>
          {#if hasDlcUpdate(playerFacesPack)}
            <span class="nv-badge border border-nv-primary/60 bg-nv-primary/15 text-[10px] font-bold text-nv-primary">
              Update {latestTag} verfügbar
            </span>
          {/if}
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
          Nicht installiert · Cartoons aktiv
        </span>
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 border-t border-white/10 pt-2.5 text-xs text-nv-ash">
      <span>
        GitHub-Stand:
        <strong class="nv-num text-nv-on-dark">
          {latestTag ?? "neuestes Release"} (~{formatBytesMiB(facesAsset.size)})
        </strong>
      </span>
      {#if playerFacesPack.installed}
        <span>
          Installierter Stand:
          <strong class="nv-num text-nv-on-dark">
            {playerFacesPack.release_tag ?? (playerFacesPack.version ? `v${playerFacesPack.version} (ohne Release-Tag)` : "lokal")}
          </strong>
        </span>
        {#if playerFacesPack.installed_at}
          <span>Datum: <strong class="nv-num text-nv-on-dark">{formatTimestamp(playerFacesPack.installed_at)}</strong></span>
        {/if}
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-2 pt-0.5">
      {#if isTauri}
        <button
          type="button"
          class="nv-btn-primary px-4 text-sm"
          data-testid="dlc-download-faces-btn"
          disabled={busy}
          onclick={() => handleDownloadLatestClick(PACK_PLAYER_FACES)}>
          {busy && busyPackId === PACK_PLAYER_FACES
            ? "Wird geladen …"
            : playerFacesPack.installed
              ? `DLC aktualisieren (~${formatBytesMiB(facesAsset.size)})`
              : `Neuestes DLC laden (~${formatBytesMiB(facesAsset.size)})`}
        </button>
        <button
          type="button"
          class="nv-btn-outline px-3.5 text-sm"
          data-testid="dlc-import-zip-btn"
          disabled={busy}
          onclick={handleImportZipClick}>
          Lokale ZIP importieren
        </button>
        <button
          type="button"
          class="nv-btn-outline px-3.5 text-sm"
          data-testid="dlc-import-folder-btn"
          disabled={busy}
          onclick={() => handleImportFolderClick(PACK_PLAYER_FACES)}>
          Lokalen Ordner importieren
        </button>
      {:else}
        <a
          href={facesAsset.downloadUrl}
          target="_blank"
          rel="noopener noreferrer"
          class="nv-btn-primary inline-flex items-center px-4 text-sm no-underline"
          data-testid="dlc-download-faces-link">
          DLC herunterladen (~{formatBytesMiB(facesAsset.size)})
        </a>
        <button
          type="button"
          class="nv-btn-outline px-4 text-sm"
          data-testid="dlc-import-zip-btn"
          disabled={busy}
          onclick={handleImportZipClick}>
          {playerFacesPack.installed ? "ZIP importieren / aktualisieren" : "ZIP importieren"}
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
            class="nv-btn-neutral px-3.5 text-sm text-nv-ash hover:text-nv-on-dark"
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
      tabindex="-1"
      onchange={handleBrowserFileSelected}
    />
  </section>

  <!-- Paket 2: FM27 HD-Trikots -->
  <section class="nv-subpanel space-y-3.5 p-4" data-testid="dlc-pack-club-kits">
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div class="min-w-0 space-y-1">
        <div class="flex flex-wrap items-center gap-2">
          <h3 class="text-base font-bold text-nv-on-dark">{clubKitsPack.name}</h3>
          <span class="nv-badge border border-white/15 bg-[#141414] font-mono text-[10px] text-nv-ash">
            club-kits
          </span>
          {#if hasDlcUpdate(clubKitsPack)}
            <span class="nv-badge border border-nv-primary/60 bg-nv-primary/15 text-[10px] font-bold text-nv-primary">
              Update {latestTag} verfügbar
            </span>
          {/if}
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

    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 border-t border-white/10 pt-2.5 text-xs text-nv-ash">
      <span>
        GitHub-Stand:
        <strong class="nv-num text-nv-on-dark">
          {latestTag ?? "neuestes Release"} (~{formatBytesMiB(kitsAsset.size)})
        </strong>
      </span>
      {#if clubKitsPack.installed}
        <span>
          Installierter Stand:
          <strong class="nv-num text-nv-on-dark">
            {clubKitsPack.release_tag ?? (clubKitsPack.version ? `v${clubKitsPack.version} (ohne Release-Tag)` : "lokal")}
          </strong>
        </span>
        {#if clubKitsPack.installed_at}
          <span>Datum: <strong class="nv-num text-nv-on-dark">{formatTimestamp(clubKitsPack.installed_at)}</strong></span>
        {/if}
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-2 pt-0.5">
      {#if isTauri}
        <button
          type="button"
          class="nv-btn-primary px-4 text-sm"
          data-testid="dlc-download-kits-btn"
          disabled={busy}
          onclick={() => handleDownloadLatestClick(PACK_CLUB_KITS)}>
          {busy && busyPackId === PACK_CLUB_KITS
            ? "Wird geladen …"
            : clubKitsPack.installed
              ? `DLC aktualisieren (~${formatBytesMiB(kitsAsset.size)})`
              : `Neuestes DLC laden (~${formatBytesMiB(kitsAsset.size)})`}
        </button>
        <button
          type="button"
          class="nv-btn-outline px-3.5 text-sm"
          data-testid="dlc-kits-import-zip-btn"
          disabled={busy}
          onclick={handleImportZipClick}>
          Lokale ZIP importieren
        </button>
        <button
          type="button"
          class="nv-btn-outline px-3.5 text-sm"
          data-testid="dlc-kits-import-folder-btn"
          disabled={busy}
          onclick={() => handleImportFolderClick(PACK_CLUB_KITS)}>
          Lokalen Ordner importieren
        </button>
      {:else}
        <a
          href={kitsAsset.downloadUrl}
          target="_blank"
          rel="noopener noreferrer"
          class="nv-btn-primary inline-flex items-center px-4 text-sm no-underline"
          data-testid="dlc-download-kits-link">
          DLC herunterladen (~{formatBytesMiB(kitsAsset.size)})
        </a>
        <button
          type="button"
          class="nv-btn-outline px-4 text-sm"
          data-testid="dlc-kits-import-zip-btn"
          disabled={busy}
          onclick={handleImportZipClick}>
          {clubKitsPack.installed ? "ZIP importieren / aktualisieren" : "ZIP importieren"}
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
            class="nv-btn-neutral px-3.5 text-sm text-nv-ash hover:text-nv-on-dark"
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
