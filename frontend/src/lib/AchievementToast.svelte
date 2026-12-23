<script lang="ts">
  import { Portal } from "@skeletonlabs/skeleton-svelte";
  import type { CardRarity } from "./api";
  import {
    rarityLabelFor,
    resolveCardAssetUrl,
    type OriginRect,
    type UnlockToastNotice,
  } from "./cardAssets";

  const AUTO_DISMISS_MS = 12000;

  let {
    notice,
    remainingCount = 0,
    onopen,
    ondismiss,
  }: {
    notice: UnlockToastNotice | null;
    remainingCount?: number;
    onopen: (notice: UnlockToastNotice, originRect: OriginRect | null) => void;
    ondismiss: (achievementId: string) => void;
  } = $props();

  let cardEl = $state<HTMLDivElement | null>(null);
  let thumbFailed = $state(false);
  let paused = $state(false);

  const artworkUrl = $derived(
    notice ? resolveCardAssetUrl(notice.card.artwork_path) : null,
  );
  const hasRevealVideo = $derived(
    Boolean(notice?.card.reveal_video_path) && notice?.rarity !== "common",
  );
  const rarityLabel = $derived(
    notice ? notice.rarityLabel || rarityLabelFor(notice.rarity) : "",
  );

  // Reset thumbnail error state whenever notice changes
  $effect(() => {
    const _id = notice?.id;
    const _art = notice?.card.artwork_path;
    void _id;
    void _art;
    thumbFailed = false;
  });

  // 12-Sekunden-Timer mit sauberem Pause/Resume bei Hover & Focus
  let timerId: ReturnType<typeof setTimeout> | null = null;
  let remainingMs = AUTO_DISMISS_MS;
  let startedAt = 0;
  let activeNoticeKey = "";

  function clearTimer() {
    if (timerId !== null) {
      clearTimeout(timerId);
      timerId = null;
    }
  }

  function startTimer(noticeId: string, durationMs: number) {
    clearTimer();
    if (durationMs <= 0) {
      ondismiss(noticeId);
      return;
    }
    startedAt = Date.now();
    timerId = setTimeout(() => {
      timerId = null;
      ondismiss(noticeId);
    }, durationMs);
  }

  $effect(() => {
    const current = notice;
    if (!current) {
      clearTimer();
      activeNoticeKey = "";
      remainingMs = AUTO_DISMISS_MS;
      paused = false;
      return;
    }

    const key = `${current.id}|${current.isPreview ? "p" : "r"}`;
    if (key !== activeNoticeKey) {
      activeNoticeKey = key;
      remainingMs = AUTO_DISMISS_MS;
    }

    if (paused) {
      if (timerId !== null) {
        const elapsed = Date.now() - startedAt;
        remainingMs = Math.max(800, remainingMs - elapsed);
        clearTimer();
      }
      return;
    }

    startTimer(current.id, remainingMs);
    return () => clearTimer();
  });

  function handlePointerEnter() {
    paused = true;
  }

  function handlePointerLeave() {
    paused = false;
  }

  function handleFocusIn() {
    paused = true;
  }

  function handleFocusOut(e: FocusEvent) {
    const next = e.relatedTarget as Node | null;
    if (cardEl && next && cardEl.contains(next)) return;
    paused = false;
  }

  function handleOpen() {
    if (!notice) return;
    clearTimer();
    const rect = cardEl?.getBoundingClientRect();
    const originRect: OriginRect | null = rect
      ? {
          left: rect.left,
          top: rect.top,
          width: rect.width,
          height: rect.height,
        }
      : null;
    onopen(notice, originRect);
  }

  function handleDismiss(e: MouseEvent) {
    e.stopPropagation();
    if (!notice) return;
    clearTimer();
    ondismiss(notice.id);
  }

  function rarityTheme(rarity: CardRarity): {
    border: string;
    glow: string;
    badgeBg: string;
    badgeText: string;
    accent: string;
  } {
    switch (rarity) {
      case "legend":
        return {
          border: "rgba(250, 204, 21, 0.78)",
          glow: "rgba(250, 204, 21, 0.30)",
          badgeBg: "rgba(250, 204, 21, 0.16)",
          badgeText: "#fde047",
          accent: "#facc15",
        };
      case "epic":
        return {
          border: "rgba(192, 132, 252, 0.72)",
          glow: "rgba(192, 132, 252, 0.26)",
          badgeBg: "rgba(192, 132, 252, 0.16)",
          badgeText: "#d8b4fe",
          accent: "#c084fc",
        };
      case "rare":
        return {
          border: "rgba(245, 196, 81, 0.74)",
          glow: "rgba(96, 165, 250, 0.24)",
          badgeBg: "rgba(96, 165, 250, 0.16)",
          badgeText: "#93c5fd",
          accent: "#f5c451",
        };
      default:
        return {
          border: "rgba(186, 158, 98, 0.68)",
          glow: "rgba(134, 239, 172, 0.22)",
          badgeBg: "rgba(134, 239, 172, 0.14)",
          badgeText: "#86efac",
          accent: "#c8a96a",
        };
    }
  }
</script>

{#if notice}
  {@const theme = rarityTheme(notice.rarity)}
  <Portal>
  <div
    class="toast-anchor pointer-events-none fixed z-[80] w-[min(calc(100vw-2rem),24.5rem)]"
    role="status"
    aria-live="polite"
    data-testid="achievement-toast-stack">
    {#key `${notice.id}-${notice.isPreview ? "preview" : "real"}`}
      <div
        bind:this={cardEl}
        class="toast-card pointer-events-auto relative overflow-hidden rounded-[10px] text-nv-on-dark"
        style="--toast-border: {theme.border}; --toast-glow: {theme.glow}; --toast-accent: {theme.accent};"
        role="region"
        aria-label="Sammelkarten-Benachrichtigung"
        data-testid="achievement-toast-item"
        data-preview={notice.isPreview ? "true" : "false"}
        data-has-video={hasRevealVideo ? "true" : "false"}
        data-paused={paused ? "true" : "false"}
        onmouseenter={handlePointerEnter}
        onmouseleave={handlePointerLeave}
        onfocusin={handleFocusIn}
        onfocusout={handleFocusOut}>
        <!-- Edler Foil-Schimmer oben -->
        <div class="toast-top-foil pointer-events-none absolute inset-x-0 top-0 h-[2px]" aria-hidden="true"></div>

        <!-- Klickbare Hauptfläche (echtes <button>-Element für Tastatur & Touch) -->
        <button
          type="button"
          class="toast-open-btn group flex w-full cursor-pointer items-center gap-3.5 py-3 pr-11 pl-3.5 text-left focus:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-amber-300"
          data-testid="achievement-toast-open-btn"
          onclick={handleOpen}>
          <!-- Mini-Karten-Thumbnail oder edles goldenes Karten-Icon -->
          <div
            class="toast-thumb relative flex h-[66px] w-[46px] shrink-0 items-center justify-center overflow-hidden rounded-[6px] border bg-[#15171d] shadow-[0_4px_14px_rgba(0,0,0,0.55)]"
            style="border-color: {theme.border};"
            aria-hidden="true">
            {#if artworkUrl && !thumbFailed}
              <img
                src={artworkUrl}
                alt=""
                class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-105"
                onerror={() => (thumbFailed = true)} />
              <div
                class="pointer-events-none absolute inset-0 bg-gradient-to-t from-black/55 via-transparent to-amber-200/10"></div>
              <span
                class="nv-num absolute right-0.5 bottom-0.5 rounded-[3px] bg-black/80 px-1 py-0.5 text-[8px] font-bold leading-none text-amber-200">
                {notice.card.card_number}
              </span>
            {:else}
              <div class="flex flex-col items-center justify-center gap-1 px-1 text-center">
                <svg
                  viewBox="0 0 24 24"
                  class="size-5 text-amber-300"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.7">
                  <rect x="5" y="2.5" width="14" height="19" rx="2" />
                  <path d="M12 7.5l1.3 2.6 2.9.4-2.1 2 .5 2.9-2.6-1.4-2.6 1.4.5-2.9-2.1-2 2.9-.4L12 7.5Z" />
                </svg>
                <span class="nv-num text-[9px] font-bold leading-none text-amber-200/95">
                  {notice.card.card_number}
                </span>
              </div>
            {/if}
          </div>

          <!-- Textblock -->
          <div class="min-w-0 flex-1 space-y-1">
            <div class="flex items-center gap-1.5">
              <span
                class="inline-block size-1.5 shrink-0 rounded-full"
                style="background: {theme.accent}; box-shadow: 0 0 8px {theme.accent};"
                aria-hidden="true"></span>
              <p class="truncate text-[11px] font-bold tracking-wider uppercase text-amber-200">
                {notice.isPreview ? "Vorschau · Neue Sammelkarte" : "Neue Sammelkarte erhalten!"}
              </p>
            </div>

            <p class="truncate text-sm font-bold leading-snug text-white">
              <span class="nv-num text-amber-300/90">{notice.card.card_number}</span>
              <span class="mx-1 text-white/30">·</span>
              <span>{notice.card.title}</span>
            </p>

            <div class="flex flex-wrap items-center gap-1.5 pt-0.5 text-[11px]">
              <span
                class="inline-flex shrink-0 items-center rounded-[4px] border border-white/15 bg-white/[0.06] px-1.5 py-0.5 text-[10px] font-bold tracking-wide uppercase"
                style="color: {theme.badgeText}; border-color: {theme.border};"
                data-testid="achievement-toast-rarity">
                {rarityLabel}
              </span>
              <span
                class="inline-flex shrink-0 items-center gap-1.5 rounded-[4px] border px-2 py-0.5 font-bold transition-colors"
                style="border-color: {theme.border}; background: {theme.badgeBg}; color: {theme.badgeText};">
                {#if hasRevealVideo}
                  <svg viewBox="0 0 16 16" class="size-3 shrink-0 fill-current" aria-hidden="true">
                    <path d="M4.2 3.1a.6.6 0 0 1 .9-.52l7.8 4.9a.6.6 0 0 1 0 1.04l-7.8 4.9a.6.6 0 0 1-.9-.52V3.1Z" />
                  </svg>
                  <span>Klicken für Video-Reveal</span>
                {:else}
                  <svg viewBox="0 0 16 16" class="size-3 shrink-0" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                    <path d="M6 3.5L10.5 8 6 12.5" stroke-linecap="square" />
                  </svg>
                  <span>Klicken zum Ansehen</span>
                {/if}
              </span>

              {#if remainingCount > 0}
                <span class="nv-num text-[11px] font-medium text-nv-ash">
                  +{remainingCount} weitere
                </span>
              {/if}
            </div>
          </div>
        </button>

        <!-- Klar getrennter Schließen-Button oben rechts -->
        <button
          type="button"
          class="toast-close-btn absolute top-2 right-2 z-10 flex size-8 cursor-pointer items-center justify-center rounded-[6px] border border-white/15 bg-black/55 text-nv-ash transition-colors hover:border-white/40 hover:bg-black/80 hover:text-white focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-300"
          aria-label="Benachrichtigung schließen"
          data-testid="achievement-toast-dismiss-btn"
          onclick={handleDismiss}>
          <svg viewBox="0 0 16 16" class="size-3.5" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
            <path d="M3.5 3.5l9 9M12.5 3.5l-9 9" stroke-linecap="square" />
          </svg>
        </button>
      </div>
    {/key}
  </div>
  </Portal>
{/if}

<style>
  .toast-anchor {
    top: max(1rem, env(safe-area-inset-top));
    right: max(1rem, env(safe-area-inset-right));
  }

  .toast-card {
    background:
      radial-gradient(circle at 12% 0%, rgba(250, 204, 21, 0.14), transparent 55%),
      linear-gradient(145deg, rgba(22, 24, 30, 0.97) 0%, rgba(11, 12, 16, 0.98) 100%);
    border: 1px solid var(--toast-border);
    box-shadow:
      0 14px 36px rgba(0, 0, 0, 0.68),
      0 0 26px var(--toast-glow),
      inset 0 1px 0 rgba(255, 248, 220, 0.14);
    backdrop-filter: blur(10px);
    animation: toast-slide-in 340ms cubic-bezier(0.22, 1, 0.36, 1) forwards;
    transition:
      transform 180ms cubic-bezier(0.22, 1, 0.36, 1),
      box-shadow 180ms ease,
      border-color 180ms ease;
  }

  .toast-card:hover {
    transform: translateY(-2px);
    box-shadow:
      0 18px 42px rgba(0, 0, 0, 0.76),
      0 0 34px var(--toast-glow),
      inset 0 1px 0 rgba(255, 248, 220, 0.24);
  }

  .toast-top-foil {
    background: linear-gradient(
      90deg,
      transparent 0%,
      var(--toast-accent) 30%,
      #fef08a 50%,
      var(--toast-accent) 70%,
      transparent 100%
    );
    opacity: 0.9;
  }

  @keyframes toast-slide-in {
    from {
      opacity: 0;
      transform: translate3d(28px, -10px, 0) scale(0.95);
    }
    to {
      opacity: 1;
      transform: translate3d(0, 0, 0) scale(1);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .toast-card {
      animation: toast-fade-in 180ms ease forwards;
      transition: none;
    }

    .toast-card:hover {
      transform: none;
    }

    @keyframes toast-fade-in {
      from {
        opacity: 0;
      }
      to {
        opacity: 1;
      }
    }
  }
</style>
