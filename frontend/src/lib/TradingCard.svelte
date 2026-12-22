<script lang="ts">
  import type { AchievementCardView, CardRarity } from "./api";
  import { rarityLabelFor, resolveCardAssetUrl } from "./cardAssets";

  let {
    card,
    rarity,
    rarityLabel,
    categoryLabel = "",
    interactive = true,
    size = "detail",
    foilBoost = false,
  }: {
    card: AchievementCardView;
    rarity: CardRarity;
    rarityLabel?: string;
    categoryLabel?: string;
    interactive?: boolean;
    size?: "grid" | "detail" | "showcase";
    foilBoost?: boolean;
  } = $props();

  let cardEl = $state<HTMLDivElement | null>(null);
  let rotateX = $state(0);
  let rotateY = $state(0);
  let glareX = $state(50);
  let glareY = $state(50);
  let hovering = $state(false);

  const artUrl = $derived(resolveCardAssetUrl(card.artwork_path));
  const resolvedRarityLabel = $derived(rarityLabel ?? rarityLabelFor(rarity));

  function prefersReducedMotion(): boolean {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  }

  function updateTilt(clientX: number, clientY: number) {
    if (!interactive || !cardEl || prefersReducedMotion()) return;
    const rect = cardEl.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;

    const px = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    const py = Math.min(1, Math.max(0, (clientY - rect.top) / rect.height));

    const maxTilt = size === "grid" ? 9 : 16;
    rotateY = (px - 0.5) * 2 * maxTilt;
    rotateX = (0.5 - py) * 2 * maxTilt;
    glareX = Math.round(px * 100);
    glareY = Math.round(py * 100);
    hovering = true;
  }

  function handlePointerMove(e: PointerEvent) {
    updateTilt(e.clientX, e.clientY);
  }

  function handlePointerDown(e: PointerEvent) {
    updateTilt(e.clientX, e.clientY);
  }

  function resetTilt() {
    hovering = false;
    rotateX = 0;
    rotateY = 0;
    glareX = 50;
    glareY = 50;
  }

  const rarityTheme = $derived.by(() => {
    switch (rarity) {
      case "legend":
        return {
          frame: "from-[#9be622] via-[#76b900] to-[#d9f99d]",
          glow: "rgba(118, 185, 0, 0.45)",
          badge: "border-nv-primary/60 bg-nv-primary/15 text-nv-primary",
          ring: "ring-[#76b900]/70",
        };
      case "epic":
        return {
          frame: "from-[#fde68a] via-[#f59e0b] to-[#fbbf24]",
          glow: "rgba(245, 158, 11, 0.45)",
          badge: "border-nv-warning-bright/60 bg-nv-warning-bright/15 text-nv-warning-bright",
          ring: "ring-[#f59e0b]/70",
        };
      case "rare":
        return {
          frame: "from-[#fde68a] via-[#eab308] to-[#93c5fd]",
          glow: "rgba(234, 179, 8, 0.42)",
          badge: "border-[#60a5fa]/60 bg-[#60a5fa]/15 text-[#93c5fd]",
          ring: "ring-[#facc15]/70",
        };
      default:
        return {
          frame: "from-[#b89b62] via-[#8d7648] to-[#5a4a2c]",
          glow: "rgba(184, 155, 98, 0.30)",
          badge: "border-[#86efac]/45 bg-[#86efac]/10 text-[#86efac]",
          ring: "ring-[#b89b62]/45",
        };
    }
  });

  const radiusClass = $derived(
    size === "showcase"
      ? "rounded-[18px]"
      : size === "detail"
        ? "rounded-[14px]"
        : "rounded-[10px]",
  );

  const innerRadiusClass = $derived(
    size === "showcase"
      ? "rounded-[15px]"
      : size === "detail"
        ? "rounded-[11px]"
        : "rounded-[8px]",
  );
</script>

<div
  bind:this={cardEl}
  role="presentation"
  class="tcg-perspective relative aspect-[2/3] w-full select-none"
  data-testid="trading-card-{card.card_id}"
  data-has-artwork={artUrl ? "true" : "false"}
  onpointermove={handlePointerMove}
  onpointerdown={handlePointerDown}
  onpointerleave={resetTilt}
  onpointercancel={resetTilt}>
  <div
    class="tcg-card relative h-full w-full p-[3px] bg-gradient-to-br {rarityTheme.frame} {radiusClass} {interactive
      ? 'cursor-grab active:cursor-grabbing'
      : ''}"
    class:tcg-common={rarity === "common"}
    class:tcg-hovering={hovering}
    class:tcg-foil-boost={foilBoost}
    style="--rx: {rotateX.toFixed(2)}deg; --ry: {rotateY.toFixed(2)}deg; --gx: {glareX}%; --gy: {glareY}%; --glow: {rarityTheme.glow};">
    <div
      class="relative flex h-full w-full flex-col overflow-hidden bg-[#0c0c0e] {innerRadiusClass}">
      {#if artUrl}
        <!-- Echtes Hochglanz-Artwork im 2:3-Sammlerkartenformat -->
        <img
          src={artUrl}
          alt={card.title}
          class="h-full w-full object-cover"
          draggable="false"
          loading={size === "grid" ? "lazy" : "eager"} />

        <!-- Feine innere Foil-Lichtkante -->
        <div
          class="pointer-events-none absolute inset-0 ring-1 ring-inset ring-white/25 {innerRadiusClass}"
          aria-hidden="true"></div>

        <!-- Interaktiver Hologramm- & Refractor-Glanz -->
        <div class="tcg-holo pointer-events-none absolute inset-0 {innerRadiusClass}" aria-hidden="true"></div>
        <div class="tcg-glare pointer-events-none absolute inset-0 {innerRadiusClass}" aria-hidden="true"></div>

        {#if foilBoost}
          <!-- Kinoreifer diagonaler Licht-Sweep während Reveal-Phase 1 & 4 -->
          <div class="tcg-sweep pointer-events-none absolute inset-0 {innerRadiusClass}" aria-hidden="true"></div>
        {/if}

        {#if size === "grid"}
          <!-- Dezenter Video-Badge im Album-Grid für Karten mit Reveal-Animation -->
          {#if card.reveal_video_path}
            <span
              class="pointer-events-none absolute top-1.5 right-1.5 inline-flex items-center gap-1 rounded-[4px] border border-amber-300/60 bg-black/75 px-1.5 py-0.5 text-[9px] font-bold tracking-wider uppercase text-amber-200 backdrop-blur-xs">
              <span class="size-1.5 rounded-full bg-amber-300"></span>
              3D
            </span>
          {/if}
        {/if}
      {:else}
        <!-- Sauberer Platzhalter-Rahmen für Karten ohne Artwork -->
        <div class="flex h-full w-full flex-col justify-between bg-[#111111] {size === 'grid' ? 'p-2' : 'p-3'}">
          <div class="flex items-center justify-between gap-1 text-[11px] font-bold">
            <span class="nv-num text-nv-ash">{card.card_number}</span>
            <span class="nv-badge border px-1.5 py-0.5 text-[10px] uppercase {rarityTheme.badge}">
              {resolvedRarityLabel}
            </span>
          </div>

          <div
            class="my-2 flex flex-1 flex-col items-center justify-center gap-1.5 rounded-[4px] border border-dashed border-white/15 bg-[#0a0a0a] p-2 text-center">
            <span class="nv-num text-xs font-bold tracking-widest text-nv-primary">
              {card.card_number}
            </span>
            <span class="text-[10px] uppercase tracking-wider text-nv-stone">
              {size === "grid" ? "Artwork-Platzhalter" : "Artwork / Video folgt"}
            </span>
          </div>

          <div class="space-y-0.5">
            <p class="line-clamp-2 font-bold leading-snug text-nv-on-dark {size === 'grid' ? 'text-xs' : 'text-sm'}">
              {card.title}
            </p>
            <p class="truncate text-[11px] text-nv-ash">{card.subtitle}</p>
            {#if categoryLabel && size === "grid"}
              <div class="flex items-center justify-between gap-1 pt-0.5 text-[10px] text-nv-stone">
                <span class="truncate uppercase">{categoryLabel}</span>
                <span class="nv-num shrink-0">{card.card_number}</span>
              </div>
            {/if}
          </div>
        </div>
      {/if}
    </div>
  </div>
</div>

<style>
  .tcg-perspective {
    perspective: 1000px;
  }

  .tcg-card {
    transform-style: preserve-3d;
    transform: rotateX(var(--rx, 0deg)) rotateY(var(--ry, 0deg));
    transition: transform 280ms cubic-bezier(0.22, 1, 0.36, 1), box-shadow 280ms ease;
    box-shadow:
      0 14px 36px rgba(0, 0, 0, 0.58),
      0 0 22px var(--glow, rgba(234, 179, 8, 0.28));
    will-change: transform;
  }

  .tcg-card.tcg-hovering {
    transition: transform 60ms linear, box-shadow 180ms ease;
    box-shadow:
      0 22px 48px rgba(0, 0, 0, 0.68),
      0 0 34px var(--glow, rgba(234, 179, 8, 0.45));
  }

  /* Holografischer Refractor-Schimmer */
  .tcg-holo {
    opacity: 0.16;
    mix-blend-mode: color-dodge;
    background:
      linear-gradient(
        118deg,
        transparent 15%,
        rgba(255, 226, 130, 0.55) 36%,
        rgba(120, 220, 255, 0.45) 50%,
        rgba(255, 200, 90, 0.6) 64%,
        transparent 85%
      );
    background-size: 220% 220%;
    background-position: var(--gx, 50%) var(--gy, 50%);
    transition: opacity 220ms ease;
  }

  .tcg-card.tcg-hovering .tcg-holo,
  .tcg-card.tcg-foil-boost .tcg-holo {
    opacity: 0.52;
  }

  /* Dezenter, edler Bronze-/Mint-Lichtglanz für Gewöhnlich-Karten */
  .tcg-card.tcg-common .tcg-holo {
    opacity: 0.08;
    background: linear-gradient(
      118deg,
      transparent 18%,
      rgba(210, 184, 126, 0.36) 38%,
      rgba(134, 239, 172, 0.24) 52%,
      rgba(210, 184, 126, 0.32) 66%,
      transparent 84%
    );
  }

  .tcg-card.tcg-common.tcg-hovering .tcg-holo {
    opacity: 0.28;
  }

  .tcg-card.tcg-common.tcg-hovering .tcg-glare {
    opacity: 0.52;
  }

  /* Spekularer Lichtpunkt folgt Maus / Touch */
  .tcg-glare {
    opacity: 0;
    mix-blend-mode: overlay;
    background: radial-gradient(
      circle at var(--gx, 50%) var(--gy, 50%),
      rgba(255, 255, 255, 0.85) 0%,
      rgba(255, 232, 160, 0.35) 28%,
      transparent 66%
    );
    transition: opacity 220ms ease;
  }

  .tcg-card.tcg-hovering .tcg-glare {
    opacity: 0.85;
  }

  /* Kinoreifer diagonaler Foil-Licht-Sweep */
  .tcg-sweep {
    background: linear-gradient(
      115deg,
      transparent 0%,
      transparent 34%,
      rgba(255, 246, 200, 0.08) 42%,
      rgba(255, 238, 160, 0.82) 50%,
      rgba(255, 255, 255, 0.92) 52%,
      rgba(255, 215, 100, 0.35) 58%,
      transparent 68%,
      transparent 100%
    );
    background-size: 260% 100%;
    mix-blend-mode: screen;
    animation: tcg-foil-sweep 1.85s cubic-bezier(0.32, 0.02, 0.25, 1) infinite;
  }

  @keyframes tcg-foil-sweep {
    0% {
      background-position: 140% 0%;
      opacity: 0.2;
    }
    35% {
      opacity: 1;
    }
    100% {
      background-position: -140% 0%;
      opacity: 0.15;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .tcg-card,
    .tcg-card.tcg-hovering {
      transform: none !important;
      transition: none !important;
    }
    .tcg-sweep {
      animation: none !important;
      opacity: 0 !important;
    }
  }
</style>
