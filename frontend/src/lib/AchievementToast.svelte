<script lang="ts">
  import type { UnlockedAchievementNotice } from "./api";

  let {
    notices,
    onopen,
    ondismiss,
  }: {
    notices: UnlockedAchievementNotice[];
    onopen: (achievementId: string) => void;
    ondismiss: (achievementId: string) => void;
  } = $props();

  function pad2(n: number): string {
    return String(n).padStart(2, "0");
  }
</script>

{#if notices.length > 0}
  <div
    class="pointer-events-none fixed right-4 bottom-4 z-50 flex w-[calc(100vw-2rem)] max-w-sm flex-col gap-2.5 pb-[env(safe-area-inset-bottom)]"
    role="status"
    aria-live="polite"
    data-testid="achievement-toast-stack">
    {#each notices as notice (notice.id)}
      <div
        class="pointer-events-auto relative flex items-stretch gap-3 rounded-[2px] border border-nv-primary bg-[#111111] p-3 text-nv-on-dark shadow-[0_6px_24px_rgba(0,0,0,0.65)]">
        <span class="absolute top-0 left-0 size-2.5 bg-nv-primary" aria-hidden="true"></span>

        <button
          type="button"
          class="flex min-w-0 flex-1 items-center gap-3 text-left"
          onclick={() => onopen(notice.id)}>
          <!-- Karten-Miniatur -->
          <div
            class="flex h-14 w-10 shrink-0 flex-col items-center justify-between rounded-[2px] border border-nv-primary bg-[#1a1a1a] p-1">
            <span class="nv-num text-[9px] font-bold text-nv-primary">#{pad2(notice.number)}</span>
            <svg
              viewBox="0 0 20 20"
              class="size-4 text-nv-primary"
              fill="none"
              stroke="currentColor"
              stroke-width="1.8"
              aria-hidden="true">
              <path d="M6 3h8v4a4 4 0 0 1-8 0V3zM10 11v4M7 17h6" stroke-linejoin="miter" />
            </svg>
            <span class="nv-num text-[8px] font-bold text-nv-ash">{notice.card.card_number}</span>
          </div>

          <div class="min-w-0 flex-1">
            <p class="text-[11px] font-bold tracking-wider uppercase text-nv-primary">
              Achievement entdeckt!
            </p>
            <p class="truncate text-sm font-bold text-nv-on-dark">
              Neue Sammelkarte #{pad2(notice.number)} erhalten
            </p>
            <p class="truncate text-xs text-nv-ash">{notice.card.title}</p>
          </div>
        </button>

        <button
          type="button"
          class="nv-btn-neutral size-11 shrink-0 p-0"
          aria-label="Benachrichtigung schließen"
          onclick={() => ondismiss(notice.id)}>
          <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
          </svg>
        </button>
      </div>
    {/each}
  </div>
{/if}
