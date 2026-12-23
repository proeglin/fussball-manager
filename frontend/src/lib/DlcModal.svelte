<script lang="ts">
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import { isTauri } from "./api";
  import { keepDialogOpenForCardOverlays } from "./cardAssets";
  import { fetchGithubLatestRelease, type GithubReleaseInfo } from "./appUpdate";
  import DlcSection from "./DlcSection.svelte";

  let {
    onclose,
  }: {
    onclose: () => void;
  } = $props();

  let busy = $state(false);
  let release = $state<GithubReleaseInfo | null>(null);

  fetchGithubLatestRelease()
    .then((info) => {
      release = info;
    })
    .catch(() => {
      // Offline-Fallback: DlcSection nutzt automatisch bekannte releases/latest/download-URLs
    });
</script>

<Dialog open onInteractOutside={keepDialogOpenForCardOverlays} onOpenChange={(d) => !d.open && !busy && onclose()}>
  <Portal>
    <Dialog.Backdrop class="fixed inset-0 z-40 bg-black/80" />
    <Dialog.Positioner class="fixed inset-0 z-50 flex items-center justify-center p-2 md:p-6">
      <Dialog.Content
        class="relative flex max-h-full w-full max-w-3xl flex-col rounded-[2px] border border-nv-hairline-strong bg-nv-surface-elevated text-nv-on-dark"
        data-testid="dlc-modal">
        <span class="absolute top-0 left-0 size-3 bg-nv-primary" aria-hidden="true"></span>

        <header class="flex items-center justify-between gap-3 border-b border-white/15 bg-[#111111] p-4">
          <div class="min-w-0">
            <Dialog.Title class="text-xl font-bold text-nv-on-dark">DLC-Pakete verwalten</Dialog.Title>
            <Dialog.Description class="mt-0.5 text-xs text-nv-ash">
              Optionale Grafik- &amp; Stadion-Audio-DLCs · Speicherort: {isTauri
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

        <div class="scroll-y flex-1 p-4 md:p-5">
          <DlcSection {release} onBusyChange={(b) => (busy = b)} />
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>
