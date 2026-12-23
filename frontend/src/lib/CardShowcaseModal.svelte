<script lang="ts">
  import { onDestroy } from "svelte";
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import type { CardRarity } from "./api";
  import {
    rarityLabelFor,
    type CardShowcaseRequest,
    type OriginRect,
  } from "./cardAssets";
  import { formatDateTimeDMY } from "./format";
  import TradingCard from "./TradingCard.svelte";

  type ExpandState = "from-origin" | "expanding" | "done";
  const EXPAND_DURATION_MS = 430;

  let {
    request,
    onclose,
  }: {
    request: CardShowcaseRequest;
    onclose: () => void;
  } = $props();

  let panelEl = $state<HTMLDivElement | null>(null);
  let closeBtnEl = $state<HTMLButtonElement | null>(null);

  let expandState = $state<ExpandState>("done");
  let initialTransformStyle = $state("");
  let expandRafId: number | null = null;
  let expandTimerId: ReturnType<typeof setTimeout> | null = null;

  const rarityLabel = $derived(
    (request.rarityLabel || rarityLabelFor(request.rarity)).toUpperCase(),
  );
  const categoryLabel = $derived(request.categoryLabel || request.card.subtitle || "Saison");
  const primaryButtonLabel = $derived(
    request.isPreview || request.fromAlbum ? "Schließen" : "Ins Album legen",
  );
  const conditionPrefix = $derived(
    request.isPreview ? "Bedingung" : "Freigeschaltet durch",
  );

  function prefersReducedMotion(): boolean {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  }

  function clamp(v: number, min: number, max: number): number {
    return Math.min(max, Math.max(min, v));
  }

  function formatTimestamp(iso?: string | null): string {
    return formatDateTimeDMY(iso, "");
  }

  function themeFor(rarity: CardRarity): {
    border: string;
    topBar: string;
    badgeBorder: string;
    badgeBg: string;
    badgeText: string;
    flavorBorder: string;
    numberText: string;
    shadowGlow: string;
  } {
    switch (rarity) {
      case "legend":
        return {
          border: "rgba(250, 204, 21, 0.55)",
          topBar: "linear-gradient(90deg, transparent, #facc15 35%, #fef08a 50%, #facc15 65%, transparent)",
          badgeBorder: "rgba(250, 204, 21, 0.55)",
          badgeBg: "rgba(250, 204, 21, 0.14)",
          badgeText: "#fde047",
          flavorBorder: "#facc15",
          numberText: "#fde047",
          shadowGlow: "rgba(250, 204, 21, 0.16)",
        };
      case "epic":
        return {
          border: "rgba(192, 132, 252, 0.55)",
          topBar: "linear-gradient(90deg, transparent, #c084fc 35%, #e9d5ff 50%, #c084fc 65%, transparent)",
          badgeBorder: "rgba(192, 132, 252, 0.55)",
          badgeBg: "rgba(192, 132, 252, 0.14)",
          badgeText: "#d8b4fe",
          flavorBorder: "#c084fc",
          numberText: "#d8b4fe",
          shadowGlow: "rgba(192, 132, 252, 0.16)",
        };
      case "rare":
        return {
          border: "rgba(245, 196, 81, 0.55)",
          topBar: "linear-gradient(90deg, transparent, #f5c451 35%, #93c5fd 55%, #f5c451 75%, transparent)",
          badgeBorder: "rgba(96, 165, 250, 0.55)",
          badgeBg: "rgba(96, 165, 250, 0.14)",
          badgeText: "#93c5fd",
          flavorBorder: "#f5c451",
          numberText: "#fcd34d",
          shadowGlow: "rgba(96, 165, 250, 0.16)",
        };
      default:
        return {
          border: "rgba(186, 158, 98, 0.62)",
          topBar: "linear-gradient(90deg, transparent, #c8a96a 30%, #86efac 52%, #c8a96a 74%, transparent)",
          badgeBorder: "rgba(134, 239, 172, 0.48)",
          badgeBg: "rgba(134, 239, 172, 0.13)",
          badgeText: "#86efac",
          flavorBorder: "#86efac",
          numberText: "#86efac",
          shadowGlow: "rgba(134, 239, 172, 0.12)",
        };
    }
  }

  const theme = $derived(themeFor(request.rarity));

  function computeOriginTransform(origin: OriginRect, target: DOMRect): string {
    const originCx = origin.left + origin.width / 2;
    const originCy = origin.top + origin.height / 2;
    const targetCx = target.left + target.width / 2;
    const targetCy = target.top + target.height / 2;
    const dx = originCx - targetCx;
    const dy = originCy - targetCy;
    const sx = clamp(origin.width / Math.max(1, target.width), 0.18, 1);
    const sy = clamp(origin.height / Math.max(1, target.height), 0.12, 1);
    return `transform: translate3d(${dx.toFixed(1)}px, ${dy.toFixed(1)}px, 0) scale(${sx.toFixed(4)}, ${sy.toFixed(4)}); opacity: 0.45;`;
  }

  const panelInlineStyle = $derived.by(() => {
    const base = `border-color: ${theme.border}; box-shadow: 0 28px 80px rgba(0, 0, 0, 0.82), 0 0 42px ${theme.shadowGlow};`;
    if (expandState === "from-origin" && initialTransformStyle) {
      return `${base} ${initialTransformStyle}`;
    }
    if (expandState === "expanding") {
      return `${base} transform: translate3d(0, 0, 0) scale(1, 1); opacity: 1;`;
    }
    return base;
  });

  let expandInitialized = false;

  $effect(() => {
    const el = panelEl;
    if (!el || expandInitialized) return;
    expandInitialized = true;

    const origin = request.originRect ?? null;
    if (origin && !prefersReducedMotion()) {
      const targetRect = el.getBoundingClientRect();
      initialTransformStyle = computeOriginTransform(origin, targetRect);
      expandState = "from-origin";
      void el.getBoundingClientRect();
      expandRafId = requestAnimationFrame(() => {
        expandRafId = null;
        expandState = "expanding";
        expandTimerId = setTimeout(() => {
          expandTimerId = null;
          expandState = "done";
          initialTransformStyle = "";
          closeBtnEl?.focus({ preventScroll: true });
        }, EXPAND_DURATION_MS + 30);
      });
    } else {
      expandState = "done";
      closeBtnEl?.focus({ preventScroll: true });
    }
  });

  onDestroy(() => {
    if (expandRafId !== null) {
      cancelAnimationFrame(expandRafId);
      expandRafId = null;
    }
    if (expandTimerId !== null) {
      clearTimeout(expandTimerId);
      expandTimerId = null;
    }
  });
</script>

<Dialog
  open
  closeOnInteractOutside={true}
  closeOnEscape={true}
  initialFocusEl={() => closeBtnEl}
  onOpenChange={(d) => {
    if (!d.open) onclose();
  }}>
  <Portal>
    <Dialog.Backdrop
      class="pointer-events-auto fixed inset-0 z-[94] bg-black/82 backdrop-blur-md transition-opacity duration-[380ms] ease-[cubic-bezier(0.22,1,0.36,1)] {expandState === 'from-origin'
        ? 'opacity-0'
        : 'opacity-100'}" />
    <Dialog.Positioner
      class="pointer-events-auto fixed inset-0 z-[95] flex items-center justify-center overflow-y-auto p-4 sm:p-6"
      data-testid="card-showcase-modal"
      data-card-id={request.card.card_id}
      data-rarity={request.rarity}
      data-preview={request.isPreview ? "true" : "false"}
      data-expand-state={expandState}>
      <Dialog.Content
        class="pointer-events-auto my-auto w-full max-w-[760px] outline-none"
        aria-label="Sammelkarten-Ansicht: {request.card.title}">
        <div
          bind:this={panelEl}
          class="showcase-panel relative w-full overflow-hidden rounded-[14px] border bg-gradient-to-br from-[#16181e] via-[#111318] to-[#0b0c10] text-nv-on-dark"
          class:is-expanding={expandState === "expanding"}
          style={panelInlineStyle}
          data-testid="card-showcase-panel">
          <!-- Edle Akzent-Lichtkante oben -->
          <div
            class="pointer-events-none absolute inset-x-0 top-0 h-[2px]"
            style="background: {theme.topBar};"
            aria-hidden="true"></div>

          <!-- Schließen-Button oben rechts -->
          <button
            bind:this={closeBtnEl}
            type="button"
            class="absolute top-3.5 right-3.5 z-10 flex size-10 cursor-pointer items-center justify-center rounded-[8px] border border-white/15 bg-black/55 text-nv-ash transition-colors hover:border-white/40 hover:bg-black/80 hover:text-white focus:outline-none focus-visible:ring-2 focus-visible:ring-[#86efac]"
            aria-label="Kartenansicht schließen"
            data-testid="card-showcase-close-btn"
            onclick={onclose}>
            <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
            </svg>
          </button>

          <!-- Nebeneinander-Layout ab sm (640px — inkl. iPad 768×1024 & Desktop), darunter sauber gestapelt -->
          <div class="grid items-center gap-6 p-5 sm:grid-cols-[248px_1fr] sm:gap-7 sm:p-7 md:grid-cols-[276px_1fr] md:gap-8 md:p-8">
            <!-- Links: Interaktive 3D-Sammelkarte -->
            <div class="mx-auto flex w-full max-w-[248px] flex-col items-center gap-3 sm:max-w-none">
              <div class="w-full" data-testid="card-showcase-3d-wrap">
                <TradingCard
                  card={request.card}
                  rarity={request.rarity}
                  rarityLabel={request.rarityLabel}
                  categoryLabel={categoryLabel}
                  size="showcase"
                  interactive={true} />
              </div>
              <p class="text-center text-[11px] font-medium tracking-wide text-nv-ash">
                Bewege die Karte leicht für 3D-Effekt
              </p>
            </div>

            <!-- Rechts direkt neben der Karte: Kopfzeile, Titel, Beschreibung & Bedingung -->
            <div class="flex min-w-0 flex-col justify-between gap-5 sm:pr-4">
              <div class="space-y-4">
                <!-- Kopfzeile: Kartennummer · Seltenheit · Bereich (+ optional Vorschau) -->
                <div class="flex flex-wrap items-center gap-2 pr-10 sm:pr-6">
                  <span
                    class="nv-num text-xs font-extrabold tracking-widest"
                    style="color: {theme.numberText};">
                    {request.card.card_number}
                  </span>
                  <span class="text-white/25" aria-hidden="true">·</span>
                  <span
                    class="inline-flex items-center rounded-[4px] border px-2 py-0.5 text-[10px] font-bold tracking-wider uppercase"
                    style="border-color: {theme.badgeBorder}; background: {theme.badgeBg}; color: {theme.badgeText};">
                    {rarityLabel}
                  </span>
                  <span class="text-white/25" aria-hidden="true">·</span>
                  <span class="rounded-[4px] border border-white/15 bg-white/[0.04] px-2 py-0.5 text-[10px] font-semibold tracking-wider uppercase text-nv-ash">
                    {categoryLabel}
                  </span>
                  {#if request.isPreview}
                    <span
                      class="rounded-[4px] border border-amber-300/40 bg-amber-300/10 px-2 py-0.5 text-[10px] font-bold tracking-wider uppercase text-amber-200"
                      data-testid="card-showcase-preview-badge">
                      Vorschau
                    </span>
                  {/if}
                </div>

                <!-- Großer Kartentitel -->
                <Dialog.Title class="text-2xl font-extrabold leading-tight tracking-tight text-white sm:text-[26px]">
                  {request.card.title}
                </Dialog.Title>

                <!-- Beschreibung (flavor_text aus catalog.json) -->
                {#if request.card.flavor_text}
                  <div class="space-y-1.5">
                    <p class="text-[11px] font-bold tracking-widest uppercase text-nv-ash">
                      Beschreibung
                    </p>
                    <div
                      class="rounded-[8px] border border-white/10 bg-black/35 px-4 py-3.5"
                      style="border-left: 3px solid {theme.flavorBorder};"
                      data-testid="card-showcase-flavor">
                      <p class="text-[15px] leading-[1.65] text-[#eef0f3]">
                        {request.card.flavor_text}
                      </p>
                    </div>
                  </div>
                {/if}
              </div>

              <!-- Kompakte Fußzeile: Bedingung + Aktions-Button -->
              <div class="space-y-4 border-t border-white/10 pt-4">
                {#if request.description}
                  <p class="text-xs leading-relaxed text-nv-ash" data-testid="card-showcase-condition">
                    <span class="font-semibold text-white/80">{conditionPrefix}:</span>
                    {" "}{request.description}
                  </p>
                {/if}

                {#if request.unlockedAtIso && !request.isPreview}
                  <p class="nv-num text-[11px] text-nv-stone">
                    Entdeckt am {formatTimestamp(request.unlockedAtIso)}
                    {#if request.contextNote}
                      · {request.contextNote}
                    {/if}
                  </p>
                {/if}

                <div class="flex flex-wrap items-center justify-end gap-2.5">
                  <button
                    type="button"
                    class="nv-btn-primary min-h-11 px-5 text-sm font-bold"
                    data-testid="card-showcase-primary-btn"
                    onclick={onclose}>
                    {primaryButtonLabel}
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>

<style>
  .showcase-panel {
    transform-origin: center center;
  }

  .showcase-panel.is-expanding {
    will-change: transform, opacity;
    transition:
      transform 430ms cubic-bezier(0.22, 1, 0.36, 1),
      opacity 280ms ease-out;
  }
</style>
