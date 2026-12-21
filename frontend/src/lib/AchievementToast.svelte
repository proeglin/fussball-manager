<script lang="ts">
  import type { CardRarity, UnlockedAchievementNotice } from "./api";

  let {
    notice,
    remainingCount = 0,
    onopen,
    ondismiss,
  }: {
    notice: UnlockedAchievementNotice | null;
    remainingCount?: number;
    onopen: (achievementId: string) => void;
    ondismiss: (achievementId: string) => void;
  } = $props();

  function rarityLabel(rarity: CardRarity): string {
    switch (rarity) {
      case "legend":
        return "Legendär";
      case "epic":
        return "Episch";
      case "rare":
        return "Selten";
      default:
        return "Gewöhnlich";
    }
  }
</script>

{#if notice}
  <div
    class="pointer-events-none fixed right-4 bottom-4 z-50 w-[calc(100vw-2rem)] max-w-sm pb-[env(safe-area-inset-bottom)]"
    role="status"
    aria-live="polite"
    data-testid="achievement-toast-stack">
    <div
      class="pointer-events-auto flex items-center gap-3 rounded-[2px] border border-white/25 bg-[#121212] px-3 py-2.5 text-nv-on-dark shadow-[0_6px_20px_rgba(0,0,0,0.55)]"
      data-testid="achievement-toast-item">
      <button
        type="button"
        class="flex min-w-0 flex-1 items-center gap-3 text-left"
        onclick={() => onopen(notice.id)}>
        <!-- Spartanischer Karten-Platzhalter-Rahmen -->
        <div
          class="flex h-12 w-9 shrink-0 flex-col items-center justify-center rounded-[2px] border border-dashed border-white/35 bg-[#181818] px-1 text-center"
          aria-hidden="true">
          <span class="nv-num text-[9px] font-bold leading-none text-nv-on-dark">
            {notice.card.card_number}
          </span>
        </div>

        <div class="min-w-0 flex-1">
          <p class="text-[11px] font-bold tracking-wide text-nv-primary">
            Neue Sammelkarte erhalten
          </p>
          <p class="mt-0.5 truncate text-sm font-bold text-nv-on-dark">
            <span class="nv-num text-nv-ash">{notice.card.card_number}</span>
            <span class="mx-1 text-white/30">·</span>
            <span>{notice.card.title}</span>
          </p>
          <div class="mt-0.5 flex items-center gap-2 text-[11px] text-nv-ash">
            <span>{rarityLabel(notice.rarity)}</span>
            {#if remainingCount > 0}
              <span class="nv-num text-nv-stone">+{remainingCount} weitere</span>
            {/if}
          </div>
        </div>
      </button>

      <button
        type="button"
        class="nv-btn-neutral size-10 shrink-0 p-0"
        aria-label="Hinweis schließen"
        onclick={() => ondismiss(notice.id)}>
        <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
        </svg>
      </button>
    </div>
  </div>
{/if}
