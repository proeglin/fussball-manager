<script lang="ts">
  import { isTauri } from "./api";
  import {
    DLC_RELEASE_TAG,
    getDlcAssetForPack,
    type GithubReleaseInfo,
    type ReleaseAssetInfo,
  } from "./appUpdate";
  import {
    dlcPacks,
    downloadDlcLatest,
    formatBytesMiB,
    getExpectedClubAudioCounts,
    getExpectedClubKitCounts,
    getExpectedPlayerFaceCount,
    importDlcLocalFolder,
    importDlcZipFile,
    importDlcZipPath,
    PACK_CLUB_ANTHEMS,
    PACK_CLUB_CHANTS,
    PACK_CLUB_KITS,
    PACK_PLAYER_FACES,
    pickDlcFolderPath,
    pickDlcZipPath,
    refreshDlcStatus,
    removeDlcPack,
    type DlcDownloadProgress,
    type DlcImportProgress,
    type DlcPackId,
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
  const expectedAudio = getExpectedClubAudioCounts();

  function getPackStatus(packId: DlcPackId, fallbackName: string): DlcPackStatus {
    return (
      $dlcPacks.find((p) => p.pack_id === packId) ?? {
        pack_id: packId,
        name: fallbackName,
        installed: false,
        version: null,
        release_tag: null,
        file_count: 0,
        total_bytes: 0,
        installed_at: null,
      }
    );
  }

  interface PackCardMeta {
    id: DlcPackId;
    fallbackName: string;
    description: string;
    unitPlural: string;
    notInstalledLabel: string;
    removeDoneMessage: string;
    downloadBtnTestId: string;
    downloadLinkTestId: string;
    importZipTestId: string;
    importFolderTestId: string;
    statusBadgeTestId: string;
    removeBtnTestId: string;
    removeConfirmTestId: string;
  }

  const graphicsPackMetas: PackCardMeta[] = [
    {
      id: PACK_PLAYER_FACES,
      fallbackName: "FM27 HD-Spielerbilder",
      description: `Originalgetreue HD-Spielerporträts für bis zu ${expectedFacesCount.toLocaleString("de-DE")} aktuelle Kader-Spieler in Kader, Aufstellung, Transfermarkt, Statistiken & Editor.`,
      unitPlural: "Bilder",
      notInstalledLabel: "Nicht installiert · Cartoons aktiv",
      removeDoneMessage:
        "FM27 HD-Spielerbilder entfernt. Standard-Cartoons und Initialen sind wieder aktiv.",
      downloadBtnTestId: "dlc-download-faces-btn",
      downloadLinkTestId: "dlc-download-faces-link",
      importZipTestId: "dlc-import-zip-btn",
      importFolderTestId: "dlc-import-folder-btn",
      statusBadgeTestId: "dlc-status-badge",
      removeBtnTestId: "dlc-remove-btn",
      removeConfirmTestId: "dlc-remove-confirm-btn",
    },
    {
      id: PACK_CLUB_KITS,
      fallbackName: "FM27 HD-Trikots",
      description: `Originalgetreue HD-Heim- & Auswärtstrikots (${expectedKits.kits.toLocaleString("de-DE")} Trikots für ${expectedKits.clubs.toLocaleString("de-DE")} Klubs) im Kader-Modal und Spielbericht-Header.`,
      unitPlural: "Trikots",
      notInstalledLabel: "Nicht installiert · Ausgeblendet",
      removeDoneMessage: "FM27 HD-Trikots entfernt. Trikot-Slots wurden sauber ausgeblendet.",
      downloadBtnTestId: "dlc-download-kits-btn",
      downloadLinkTestId: "dlc-download-kits-link",
      importZipTestId: "dlc-kits-import-zip-btn",
      importFolderTestId: "dlc-kits-import-folder-btn",
      statusBadgeTestId: "dlc-kits-status-badge",
      removeBtnTestId: "dlc-kits-remove-btn",
      removeConfirmTestId: "dlc-kits-remove-confirm-btn",
    },
  ];

  const audioPackMetas: PackCardMeta[] = [
    {
      id: PACK_CLUB_ANTHEMS,
      fallbackName: "Stadion-Hymnen & SFX",
      description: `Vereins- & Torhymnen für ${expectedAudio.anthemClubs.toLocaleString("de-DE")} Klubs plus ${expectedAudio.defaults} normalisierte Stadion-SFX (Anpfiff-/Abpfiff-Pfiffe, Foul-Pfiffe, Buh-Rufe, Jubel & Stadion-Grundrauschen).`,
      unitPlural: "Audio-Clips",
      notInstalledLabel: "Nicht installiert · Stumm",
      removeDoneMessage: "Stadion-Hymnen & SFX entfernt.",
      downloadBtnTestId: "dlc-download-anthems-btn",
      downloadLinkTestId: "dlc-download-anthems-link",
      importZipTestId: "dlc-anthems-import-zip-btn",
      importFolderTestId: "dlc-anthems-import-folder-btn",
      statusBadgeTestId: "dlc-anthems-status-badge",
      removeBtnTestId: "dlc-anthems-remove-btn",
      removeConfirmTestId: "dlc-anthems-remove-confirm-btn",
    },
    {
      id: PACK_CLUB_CHANTS,
      fallbackName: "Stadion-Fangesänge",
      description: `${expectedAudio.chants.toLocaleString("de-DE")} authentische Fangesänge für ${expectedAudio.chantClubs.toLocaleString("de-DE")} Klubs (inkl. Stadion-SFX) für den dynamischen Live-Match-Mixer.`,
      unitPlural: "Audio-Clips",
      notInstalledLabel: "Nicht installiert · Ausgeblendet",
      removeDoneMessage: "Stadion-Fangesänge entfernt.",
      downloadBtnTestId: "dlc-download-chants-btn",
      downloadLinkTestId: "dlc-download-chants-link",
      importZipTestId: "dlc-chants-import-zip-btn",
      importFolderTestId: "dlc-chants-import-folder-btn",
      statusBadgeTestId: "dlc-chants-status-badge",
      removeBtnTestId: "dlc-chants-remove-btn",
      removeConfirmTestId: "dlc-chants-remove-confirm-btn",
    },
  ];

  const allPackMetas = [...graphicsPackMetas, ...audioPackMetas];
  const metaById = new Map<string, PackCardMeta>(allPackMetas.map((m) => [m.id, m]));

  const latestTag = $derived(release?.tagName ?? null);

  function getDlcTag(asset: ReleaseAssetInfo): string {
    return asset.releaseTag ?? latestTag ?? DLC_RELEASE_TAG;
  }

  function setBusyState(next: boolean, packId: string | null = null, label = "") {
    busy = next;
    busyPackId = next ? packId : null;
    busyLabel = next ? label : "";
    onBusyChange?.(next);
  }

  function hasDlcUpdate(pack: DlcPackStatus, dlcTag: string | null): boolean {
    if (!pack.installed || !dlcTag) return false;
    return pack.release_tag !== dlcTag;
  }

  function unitForPack(packId: string): string {
    return metaById.get(packId)?.unitPlural ?? "Dateien";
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
        return "Entpacke DLC-Assets …";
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

  async function handleDownloadLatestClick(packId: DlcPackId) {
    if (!isTauri || busy) return;
    error = "";
    message = "";
    confirmRemoveId = null;
    const asset = getDlcAssetForPack(release, packId);
    const dlcTag = getDlcTag(asset);
    const labelName = metaById.get(packId)?.fallbackName ?? packId;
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
      const status = await downloadDlcLatest(packId, asset.downloadUrl, dlcTag, (p) => {
        downloadProgress = p;
        if (p.phase === "extracting") {
          busyLabel = `Installiere ${labelName} …`;
        }
      });
      const tagNote = status.release_tag ? ` (${status.release_tag})` : "";
      message = `${status.name}${tagNote} installiert: ${status.file_count.toLocaleString("de-DE")} ${unitForPack(status.pack_id)} (${formatBytesMiB(status.total_bytes)}).`;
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
        setBusyState(true, null, "Entpacke DLC-ZIP …");
        importProgress = null;
        downloadProgress = null;
        const defaultDlcTag = release?.playerFacesDlc.releaseTag ?? DLC_RELEASE_TAG;
        const status = await importDlcZipPath(picked, defaultDlcTag);
        message = `${status.name} installiert: ${status.file_count.toLocaleString("de-DE")} ${unitForPack(status.pack_id)} (${formatBytesMiB(status.total_bytes)}).`;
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
      const defaultDlcTag = release?.playerFacesDlc.releaseTag ?? DLC_RELEASE_TAG;
      const status = await importDlcZipFile(
        file,
        (p) => {
          importProgress = p;
        },
        defaultDlcTag,
      );
      const tagNote = status.release_tag ? ` (${status.release_tag})` : "";
      message = `${status.name}${tagNote} installiert: ${status.file_count.toLocaleString("de-DE")} ${unitForPack(status.pack_id)} (${formatBytesMiB(status.total_bytes)}).`;
    } catch (err) {
      error = String(err);
    } finally {
      setBusyState(false);
      importProgress = null;
      downloadProgress = null;
    }
  }

  async function handleImportFolderClick(packId: DlcPackId) {
    if (!isTauri || busy) return;
    error = "";
    message = "";
    confirmRemoveId = null;
    try {
      const picked = await pickDlcFolderPath();
      if (!picked) return;
      const labelName = metaById.get(packId)?.fallbackName ?? packId;
      setBusyState(true, packId, `Kopiere ${labelName} aus lokalem Ordner …`);
      importProgress = null;
      downloadProgress = null;
      const status = await importDlcLocalFolder(packId, picked);
      message = `${status.name} aus lokalem Ordner importiert: ${status.file_count.toLocaleString("de-DE")} ${unitForPack(status.pack_id)} (${formatBytesMiB(status.total_bytes)}).`;
    } catch (err) {
      error = String(err);
    } finally {
      setBusyState(false);
      importProgress = null;
      downloadProgress = null;
    }
  }

  async function handleRemovePack(packId: DlcPackId) {
    if (busy) return;
    error = "";
    message = "";
    setBusyState(true, packId, "Entferne DLC-Paket …");
    try {
      await removeDlcPack(packId);
      confirmRemoveId = null;
      message = metaById.get(packId)?.removeDoneMessage ?? "DLC-Paket entfernt.";
    } catch (err) {
      error = String(err);
    } finally {
      setBusyState(false);
    }
  }
</script>

{#snippet packCard(meta: PackCardMeta)}
  {@const pack = getPackStatus(meta.id, meta.fallbackName)}
  {@const asset = getDlcAssetForPack(release, meta.id)}
  {@const dlcTag = getDlcTag(asset)}
  <section class="nv-subpanel space-y-3.5 p-4" data-testid="dlc-pack-{meta.id}">
    <div class="flex flex-wrap items-start justify-between gap-3">
      <div class="min-w-0 space-y-1">
        <div class="flex flex-wrap items-center gap-2">
          <h4 class="text-base font-bold text-nv-on-dark">{pack.name}</h4>
          <span class="nv-badge border border-white/15 bg-[#141414] font-mono text-[10px] text-nv-ash">
            {meta.id}
          </span>
          {#if hasDlcUpdate(pack, dlcTag)}
            <span class="nv-badge border border-nv-primary/60 bg-nv-primary/15 text-[10px] font-bold text-nv-primary">
              Update {dlcTag} verfügbar
            </span>
          {/if}
        </div>
        <p class="text-xs text-nv-ash">{meta.description}</p>
      </div>
      {#if pack.installed}
        <span
          class="nv-badge nv-num shrink-0 border border-nv-primary/60 bg-nv-primary/15 px-2.5 py-1 text-xs font-bold text-nv-primary"
          data-testid={meta.statusBadgeTestId}>
          Installiert · {pack.file_count.toLocaleString("de-DE")} {meta.unitPlural} · {formatBytesMiB(pack.total_bytes)}
        </span>
      {:else}
        <span
          class="nv-badge shrink-0 border border-white/15 bg-[#181818] px-2.5 py-1 text-xs font-bold text-nv-ash"
          data-testid={meta.statusBadgeTestId}>
          {meta.notInstalledLabel}
        </span>
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-x-4 gap-y-1 border-t border-white/10 pt-2.5 text-xs text-nv-ash">
      <span>
        GitHub-Stand:
        <strong class="nv-num text-nv-on-dark">
          {dlcTag} (~{formatBytesMiB(asset.size)})
        </strong>
      </span>
      {#if pack.installed}
        <span>
          Installierter Stand:
          <strong class="nv-num text-nv-on-dark">
            {pack.release_tag ?? (pack.version ? `v${pack.version} (ohne Release-Tag)` : "lokal")}
          </strong>
        </span>
        {#if pack.installed_at}
          <span>Datum: <strong class="nv-num text-nv-on-dark">{formatTimestamp(pack.installed_at)}</strong></span>
        {/if}
      {/if}
    </div>

    <div class="flex flex-wrap items-center gap-2 pt-0.5">
      {#if isTauri}
        <button
          type="button"
          class="nv-btn-primary px-4 text-sm"
          data-testid={meta.downloadBtnTestId}
          disabled={busy}
          onclick={() => handleDownloadLatestClick(meta.id)}>
          {busy && busyPackId === meta.id
            ? "Wird geladen …"
            : pack.installed
              ? `DLC aktualisieren (~${formatBytesMiB(asset.size)})`
              : `Neuestes DLC laden (~${formatBytesMiB(asset.size)})`}
        </button>
        <button
          type="button"
          class="nv-btn-outline px-3.5 text-sm"
          data-testid={meta.importZipTestId}
          disabled={busy}
          onclick={handleImportZipClick}>
          Lokale ZIP importieren
        </button>
        <button
          type="button"
          class="nv-btn-outline px-3.5 text-sm"
          data-testid={meta.importFolderTestId}
          disabled={busy}
          onclick={() => handleImportFolderClick(meta.id)}>
          Lokalen Ordner importieren
        </button>
      {:else}
        <a
          href={asset.downloadUrl}
          target="_blank"
          rel="noopener noreferrer"
          class="nv-btn-primary inline-flex items-center px-4 text-sm no-underline"
          data-testid={meta.downloadLinkTestId}>
          DLC herunterladen (~{formatBytesMiB(asset.size)})
        </a>
        <button
          type="button"
          class="nv-btn-outline px-4 text-sm"
          data-testid={meta.importZipTestId}
          disabled={busy}
          onclick={handleImportZipClick}>
          {pack.installed ? "ZIP importieren / aktualisieren" : "ZIP importieren"}
        </button>
      {/if}

      {#if pack.installed}
        {#if confirmRemoveId === meta.id}
          <button
            type="button"
            class="nv-btn-danger px-4 text-sm"
            data-testid={meta.removeConfirmTestId}
            disabled={busy}
            onclick={() => handleRemovePack(meta.id)}>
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
            data-testid={meta.removeBtnTestId}
            disabled={busy}
            onclick={() => (confirmRemoveId = meta.id)}>
            Entfernen
          </button>
        {/if}
      {/if}
    </div>
  </section>
{/snippet}

<div class="space-y-5">
  {#if !isTauri}
    <p
      class="rounded-[2px] border border-nv-primary/35 bg-nv-primary/10 px-3.5 py-2.5 text-xs leading-relaxed text-nv-on-dark"
      data-testid="dlc-ipad-hint">
      Auf dem iPad zuerst die gewünschte ZIP über Safari laden, danach hier direkt importieren – Spielstände bleiben erhalten.
    </p>
  {:else}
    <p class="rounded-[2px] border border-white/10 bg-[#111111] px-3.5 py-2.5 text-xs leading-relaxed text-nv-ash">
      Alle Grafik- und Stadion-Audio-DLCs sind vollständig optional und werden getrennt im App-Datenordner gespeichert
      (bleiben bei App-Updates erhalten).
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

  <div class="space-y-3" data-testid="dlc-group-graphics">
    <h3 class="text-xs font-bold uppercase tracking-wider text-nv-ash">Grafik-DLCs</h3>
    {#each graphicsPackMetas as meta (meta.id)}
      {@render packCard(meta)}
    {/each}
  </div>

  <div class="space-y-3" data-testid="dlc-group-audio">
    <h3 class="text-xs font-bold uppercase tracking-wider text-nv-ash">Stadion-Audio-DLCs</h3>
    {#each audioPackMetas as meta (meta.id)}
      {@render packCard(meta)}
    {/each}
  </div>

  <input
    bind:this={fileInput}
    type="file"
    accept=".zip,application/zip"
    class="hidden"
    tabindex="-1"
    onchange={handleBrowserFileSelected}
  />
</div>
