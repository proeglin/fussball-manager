<script lang="ts">
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import { api, isTauri, type LoadedSave, type Overview, type SaveMeta, type SaveSlotInfo } from "./api";
  import { keepDialogOpenForCardOverlays } from "./cardAssets";
  import { formatBytes, formatTimestamp, saveStorage } from "./storage";

  let {
    overview,
    hasActiveSeason,
    autosaveInfo,
    onclose,
    onloaded,
    onautosaveupdate,
  }: {
    overview: Overview | null;
    hasActiveSeason: boolean;
    autosaveInfo: SaveSlotInfo | null;
    onclose: () => void;
    onloaded: (loaded: LoadedSave) => void;
    onautosaveupdate: (info: SaveSlotInfo | null) => void;
  } = $props();

  let slots = $state<SaveSlotInfo[]>([]);
  let currentMeta = $state<SaveMeta | null>(null);
  let slotName = $state("");
  let loadingList = $state(true);
  let busy = $state(false);
  let confirmDeleteId = $state<string | null>(null);
  let message = $state("");
  let error = $state("");
  let fileInput = $state<HTMLInputElement | null>(null);

  function defaultSlotName(meta: SaveMeta | null, ov: Overview | null): string {
    const season = meta?.season_label ?? ov?.season_label ?? ov?.leagues[0]?.season ?? ov?.competitions[0]?.season ?? "2026/27";
    if (meta?.season_over ?? ov?.season_over) {
      return `Saison ${season} – Beendet`;
    }
    const day = meta?.matchday ?? ov?.current_matchday ?? 1;
    return `Saison ${season} – Spieltag ${day}`;
  }

  async function loadModalData() {
    loadingList = true;
    try {
      const [list, auto, meta] = await Promise.all([
        saveStorage.listSlots(),
        saveStorage.getAutosaveInfo().catch(() => autosaveInfo),
        hasActiveSeason ? api.saveMeta().catch(() => null) : Promise.resolve(null),
      ]);
      slots = list;
      currentMeta = meta;
      onautosaveupdate(auto);
      if (!slotName.trim()) {
        slotName = defaultSlotName(meta, overview);
      }
    } catch (e) {
      error = String(e);
    } finally {
      loadingList = false;
    }
  }

  loadModalData();

  async function handleSaveSlot(e: SubmitEvent) {
    e.preventDefault();
    if (!hasActiveSeason || busy) return;
    error = "";
    message = "";
    busy = true;
    try {
      const created = await saveStorage.saveSlot(slotName);
      slots = [created, ...slots.filter((s) => s.id !== created.id)];
      message = `Spielstand „${created.name}“ gespeichert (${formatBytes(created.size_bytes)}).`;
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  async function handleLoadSlot(slot: SaveSlotInfo) {
    if (busy) return;
    error = "";
    message = "";
    busy = true;
    try {
      const loaded = await saveStorage.loadSlot(slot.id);
      const auto = await saveStorage.saveAutosave().catch(() => null);
      if (auto) onautosaveupdate(auto);
      onloaded(loaded);
      currentMeta = loaded.meta;
      slotName = defaultSlotName(loaded.meta, loaded.overview);
      message = `Spielstand „${slot.name}“ geladen.`;
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  async function handleLoadAutosave() {
    if (busy) return;
    error = "";
    message = "";
    busy = true;
    try {
      const loaded = await saveStorage.loadAutosave();
      if (!loaded) {
        error = "Kein Auto-Save vorhanden.";
        return;
      }
      onloaded(loaded);
      currentMeta = loaded.meta;
      slotName = defaultSlotName(loaded.meta, loaded.overview);
      message = "Auto-Save wiederhergestellt.";
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  async function handleDeleteSlot(id: string) {
    if (busy) return;
    error = "";
    message = "";
    busy = true;
    try {
      const target = slots.find((s) => s.id === id);
      await saveStorage.deleteSlot(id);
      slots = slots.filter((s) => s.id !== id);
      confirmDeleteId = null;
      message = target ? `Spielstand „${target.name}“ gelöscht.` : "Spielstand gelöscht.";
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  async function handleExportJson() {
    if (!hasActiveSeason || busy) return;
    error = "";
    message = "";
    busy = true;
    try {
      const day = currentMeta?.matchday ?? overview?.current_matchday ?? 1;
      const result = await saveStorage.exportToFile(day, slotName.trim() || undefined);
      message = `Exportiert als „${result.filename}“ (${formatBytes(result.sizeBytes)}).`;
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }

  async function handleFileSelected(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (!file || busy) return;
    error = "";
    message = "";
    busy = true;
    try {
      const text = await file.text();
      const loaded = await saveStorage.importFromJson(text);
      const auto = await saveStorage.getAutosaveInfo().catch(() => null);
      if (auto) onautosaveupdate(auto);
      onloaded(loaded);
      currentMeta = loaded.meta;
      slotName = defaultSlotName(loaded.meta, loaded.overview);
      message = `Spielstand aus „${file.name}“ importiert (Spieltag ${loaded.meta.matchday}/${loaded.meta.total_steps}).`;
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }
</script>

<Dialog open onInteractOutside={keepDialogOpenForCardOverlays} onOpenChange={(d) => !d.open && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-full w-full max-w-3xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

        <header class="flex items-center justify-between gap-3 border-b border-white/15 bg-[#111111] p-4">
          <div class="min-w-0">
            <Dialog.Title class="text-xl font-bold text-nv-on-dark">Spielstand verwalten</Dialog.Title>
            <Dialog.Description class="mt-0.5 text-xs text-nv-ash">
              Speicherort: {isTauri ? "Lokales App-Verzeichnis (Tauri)" : "IndexedDB (Browser / iPad-PWA)"}
            </Dialog.Description>
          </div>
          <Dialog.CloseTrigger class="nv-btn-neutral size-11 shrink-0 p-0 text-lg" aria-label="Schließen">
            <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
            </svg>
          </Dialog.CloseTrigger>
        </header>

        <div class="scroll-y flex-1 space-y-6 p-4 md:p-5">
          {#if message}
            <p class="rounded-[2px] border border-nv-primary bg-nv-primary/15 px-3.5 py-3 text-sm font-bold text-nv-on-dark">
              {message}
            </p>
          {/if}
          {#if error}
            <p class="rounded-[2px] border border-nv-error bg-nv-error/15 px-3.5 py-3 text-sm font-bold text-nv-on-dark">
              {error}
            </p>
          {/if}

          <!-- Auto-Save-Status -->
          <section class="space-y-2.5">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <h3 class="text-base font-bold text-nv-on-dark">Auto-Save</h3>
              <span class="nv-badge border border-nv-primary/50 bg-nv-primary/15 text-nv-primary">
                {autosaveInfo ? "Aktiv" : "Bereit"}
              </span>
            </div>

            <div class="nv-subpanel flex flex-col gap-3 p-4 sm:flex-row sm:items-center sm:justify-between">
              {#if hasActiveSeason && (currentMeta || overview)}
                {@const md = currentMeta?.matchday ?? overview?.current_matchday ?? 1}
                {@const total = currentMeta?.total_steps ?? overview?.max_matchday ?? 0}
                {@const played = currentMeta?.matches_played ?? autosaveInfo?.meta.matches_played ?? 0}
                {@const comps =
                  currentMeta?.competitions_count ??
                  ((overview?.leagues.length ?? 0) + (overview?.competitions.length ?? 0))}
                {@const over = currentMeta?.season_over ?? overview?.season_over ?? false}
                <div class="space-y-1">
                  <div class="nv-num flex flex-wrap items-center gap-2 text-sm font-bold text-nv-on-dark">
                    <span class="inline-block size-2 bg-nv-primary" aria-hidden="true"></span>
                    <span>{over ? "Saison beendet" : `Spieltag ${md} / ${total}`}</span>
                    <span class="text-nv-stone">·</span>
                    <span>{played} {played === 1 ? "gespielte Partie" : "gespielte Partien"}</span>
                    <span class="text-nv-stone">·</span>
                    <span>{comps} {comps === 1 ? "Wettbewerb" : "Wettbewerbe"}</span>
                  </div>
                  <p class="nv-num text-xs text-nv-ash">
                    Letzter Auto-Save: {autosaveInfo ? formatTimestamp(autosaveInfo.saved_at) : "Wird automatisch erstellt"}
                    {#if autosaveInfo}
                      <span> ({formatBytes(autosaveInfo.size_bytes)})</span>
                    {/if}
                  </p>
                </div>
              {:else if autosaveInfo}
                <div class="space-y-1">
                  <div class="nv-num text-sm font-bold text-nv-on-dark">
                    Spieltag {autosaveInfo.meta.matchday} / {autosaveInfo.meta.total_steps} ·
                    {autosaveInfo.meta.matches_played} Partien
                  </div>
                  <p class="nv-num text-xs text-nv-ash">
                    Gespeichert am {formatTimestamp(autosaveInfo.saved_at)} ({formatBytes(autosaveInfo.size_bytes)})
                  </p>
                </div>
                <button type="button" class="nv-btn-outline shrink-0 text-sm" onclick={handleLoadAutosave} disabled={busy}>
                  Auto-Save laden
                </button>
              {:else}
                <p class="text-sm text-nv-ash">
                  Noch kein Auto-Save vorhanden. Sobald eine Saison gestartet wird, speichert die App nach jeder Aktion automatisch.
                </p>
              {/if}
            </div>
          </section>

          <!-- Lokale Speicherstände (Slots) -->
          <section class="space-y-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <h3 class="text-base font-bold text-nv-on-dark">Lokale Speicherstände</h3>
              <span class="nv-badge nv-num border border-white/15 bg-[#111111] text-nv-ash">{slots.length}</span>
            </div>

            {#if hasActiveSeason}
              <form class="flex flex-col gap-2 sm:flex-row" onsubmit={handleSaveSlot}>
                <input
                  class="nv-field flex-1"
                  type="text"
                  maxlength="80"
                  placeholder="Name des Spielstands …"
                  aria-label="Name des Spielstands"
                  bind:value={slotName}
                  disabled={busy} />
                <button
                  type="submit"
                  class="nv-btn-primary shrink-0 px-6"
                  disabled={busy || !slotName.trim()}>
                  Speichern
                </button>
              </form>
            {/if}

            {#if loadingList}
              <p class="text-sm text-nv-ash">Lade Speicherstände …</p>
            {:else if slots.length === 0}
              <div class="nv-subpanel p-4 text-sm text-nv-ash">
                Noch keine benannten Speicherstände vorhanden.
              </div>
            {:else}
              <ul class="space-y-2">
                {#each slots as slot (slot.id)}
                  <li class="nv-subpanel flex flex-col gap-3 p-3.5 sm:flex-row sm:items-center sm:justify-between">
                    <div class="min-w-0 space-y-1">
                      <div class="truncate text-sm font-bold text-nv-on-dark">{slot.name}</div>
                      <div class="nv-num flex flex-wrap items-center gap-x-3 gap-y-0.5 text-xs text-nv-ash">
                        <span class="whitespace-nowrap">{formatTimestamp(slot.saved_at)}</span>
                        <span class="whitespace-nowrap">
                          {slot.meta.season_over
                            ? "Saison beendet"
                            : `Spieltag ${slot.meta.matchday} / ${slot.meta.total_steps}`}
                        </span>
                        <span class="whitespace-nowrap">{slot.meta.competitions_count} {slot.meta.competitions_count === 1 ? "Wettbewerb" : "Wettbewerbe"}</span>
                        <span class="whitespace-nowrap">{slot.meta.matches_played} {slot.meta.matches_played === 1 ? "Partie" : "Partien"}</span>
                        <span class="whitespace-nowrap">{formatBytes(slot.size_bytes)}</span>
                      </div>
                    </div>

                    <div class="flex shrink-0 flex-wrap items-center gap-2">
                      {#if confirmDeleteId === slot.id}
                        <span class="text-xs font-bold text-nv-warning-bright">Löschen?</span>
                        <button
                          type="button"
                          class="nv-btn-danger text-xs"
                          onclick={() => handleDeleteSlot(slot.id)}
                          disabled={busy}>
                          Bestätigen
                        </button>
                        <button
                          type="button"
                          class="nv-btn-neutral text-xs"
                          onclick={() => (confirmDeleteId = null)}
                          disabled={busy}>
                          Abbrechen
                        </button>
                      {:else}
                        <button
                          type="button"
                          class="nv-btn-outline text-sm"
                          onclick={() => handleLoadSlot(slot)}
                          disabled={busy}>
                          Laden
                        </button>
                        <button
                          type="button"
                          class="nv-btn-danger text-sm"
                          onclick={() => (confirmDeleteId = slot.id)}
                          disabled={busy}>
                          Löschen
                        </button>
                      {/if}
                    </div>
                  </li>
                {/each}
              </ul>
            {/if}
          </section>

          <!-- Datei-Export & -Import (.json) -->
          <section class="space-y-3 border-t border-white/12 pt-5">
            <h3 class="text-base font-bold text-nv-on-dark">Datei-Export &amp; -Import (.json)</h3>
            <p class="text-sm text-nv-on-dark-mute">
              Spielstände als portables JSON sichern oder zwischen Desktop-App und iPad-PWA übertragen.
            </p>
            <div class="grid gap-2.5 sm:grid-cols-2">
              <button
                type="button"
                class="nv-btn-outline w-full"
                onclick={handleExportJson}
                disabled={busy || !hasActiveSeason}>
                <svg viewBox="0 0 20 20" class="size-4 shrink-0" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                  <path d="M10 3v9m0 0l-3.5-3.5M10 12l3.5-3.5M4 15.5h12" stroke-linecap="square" />
                </svg>
                Als JSON exportieren
              </button>

              <button
                type="button"
                class="nv-btn-neutral w-full"
                onclick={() => fileInput?.click()}
                disabled={busy}>
                <svg viewBox="0 0 20 20" class="size-4 shrink-0" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                  <path d="M10 12V3m0 0L6.5 6.5M10 3l3.5 3.5M4 15.5h12" stroke-linecap="square" />
                </svg>
                Aus JSON importieren
              </button>
              <input
                bind:this={fileInput}
                type="file"
                accept=".json,application/json"
                class="hidden"
                tabindex="-1"
                aria-hidden="true"
                onchange={handleFileSelected} />
            </div>
          </section>
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
