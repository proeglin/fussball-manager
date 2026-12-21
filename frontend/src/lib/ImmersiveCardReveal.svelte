<script lang="ts">
  import { onMount, tick } from "svelte";
  import { get } from "svelte/store";
  import TradingCard from "./TradingCard.svelte";
  import {
    extractHistoricalBadge,
    resolveCardAssetUrl,
    type ImmersiveRevealRequest,
  } from "./cardAssets";
  import { audioMuted, audioVolume } from "./matchAudio";

  type RevealPhase = "intro" | "dive" | "footage" | "emerge" | "showcase";

  let {
    request,
    onclose,
  }: {
    request: ImmersiveRevealRequest;
    onclose: () => void;
  } = $props();

  let phase = $state<RevealPhase>("intro");
  let videoEl = $state<HTMLVideoElement | null>(null);
  let closeBtnEl = $state<HTMLButtonElement | null>(null);

  // Audio-Zustand für die Video-Phase (startet aus App-Einstellungen)
  let muted = $state(get(audioMuted));
  let autoplayMutedFallback = $state(false);
  let videoError = $state(false);
  let runUserInitiated = $state(false);

  const videoUrl = $derived(resolveCardAssetUrl(request.card.reveal_video_path));
  const historicalBadge = $derived(
    request.historicalBadge ?? extractHistoricalBadge(request.card),
  );

  // Funkel-Partikel rund um die Karte in Phase 1 & 4 (deterministisch, 60fps CSS-only)
  const sparkles = [
    { x: "14%", y: "18%", size: 8, delay: "0s", dur: "1.6s" },
    { x: "84%", y: "15%", size: 10, delay: "0.25s", dur: "1.8s" },
    { x: "8%", y: "48%", size: 7, delay: "0.5s", dur: "1.5s" },
    { x: "91%", y: "44%", size: 9, delay: "0.15s", dur: "1.9s" },
    { x: "20%", y: "82%", size: 9, delay: "0.35s", dur: "1.7s" },
    { x: "80%", y: "84%", size: 8, delay: "0.6s", dur: "1.6s" },
    { x: "50%", y: "8%", size: 11, delay: "0.1s", dur: "1.8s" },
    { x: "48%", y: "92%", size: 8, delay: "0.45s", dur: "1.7s" },
    { x: "28%", y: "30%", size: 6, delay: "0.7s", dur: "1.4s" },
    { x: "72%", y: "66%", size: 7, delay: "0.2s", dur: "1.5s" },
  ];

  let timers: ReturnType<typeof setTimeout>[] = [];

  function clearTimers() {
    for (const id of timers) clearTimeout(id);
    timers = [];
  }

  function schedule(fn: () => void, ms: number) {
    const id = setTimeout(fn, ms);
    timers.push(id);
  }

  function prefersReducedMotion(): boolean {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  }

  function applyVideoVolume() {
    if (!videoEl) return;
    const vol = Math.min(1, Math.max(0, get(audioVolume) / 100));
    videoEl.volume = vol;
    videoEl.muted = muted;
  }

  async function startVideoPlayback() {
    if (!videoEl || !videoUrl) {
      triggerEmerge();
      return;
    }
    videoError = false;
    autoplayMutedFallback = false;

    const appMuted = get(audioMuted);
    const vol = Math.min(1, Math.max(0, get(audioVolume) / 100));
    videoEl.volume = vol;

    try {
      videoEl.currentTime = 0;
    } catch {
      // Ignorieren, falls Seek vor Metadata noch nicht bereit
    }

    // Bei User-Geste (Vorschau/Replay) und aktivem App-Ton direkt mit Ton abspielen.
    // Bei automatischem Erst-Unlock probieren wir mit Ton und fallen sauber auf muted zurück.
    if (appMuted) {
      muted = true;
      videoEl.muted = true;
      try {
        await videoEl.play();
      } catch {
        // Fallback: falls selbst muted blockiert wäre, direkt in Showcase wechseln
        triggerEmerge();
      }
      return;
    }

    muted = false;
    videoEl.muted = false;
    try {
      await videoEl.play();
    } catch {
      // Browser blockiert Autoplay mit Ton -> zuverlässig muted starten + "Ton an"-Button zeigen
      muted = true;
      autoplayMutedFallback = true;
      if (videoEl) {
        videoEl.muted = true;
        try {
          await videoEl.play();
        } catch {
          triggerEmerge();
        }
      }
    }
  }

  function toggleMute() {
    if (!videoEl) return;
    muted = !muted;
    autoplayMutedFallback = false;
    applyVideoVolume();
    if (!muted && videoEl.paused && phase === "footage") {
      void videoEl.play().catch(() => {});
    }
  }

  function triggerEmerge() {
    if (phase === "emerge" || phase === "showcase") return;
    clearTimers();
    if (videoEl && !videoEl.paused) {
      videoEl.pause();
    }
    phase = "emerge";
    const emergeDuration = prefersReducedMotion() ? 450 : 1200;
    schedule(() => {
      phase = "showcase";
      tick().then(() => {
        closeBtnEl?.focus({ preventScroll: true });
      });
    }, emergeDuration);
  }

  function startSequence(userGesture: boolean) {
    clearTimers();
    runUserInitiated = userGesture;
    muted = get(audioMuted);
    autoplayMutedFallback = false;
    videoError = false;
    phase = "intro";

    if (videoEl) {
      videoEl.pause();
      try {
        videoEl.currentTime = 0;
      } catch {
        // ignorieren
      }
      videoEl.load();
    }

    const reduced = prefersReducedMotion();
    const introMs = reduced ? 900 : 2000;
    const diveMs = reduced ? 450 : 1000;

    // Phase 2: Dive IN die Karte (ab 2,0 s)
    schedule(() => {
      phase = "dive";
      // Kurz vor Ende des Dives Video anlaufen lassen, damit der Schnitt butterweich sitzt
      schedule(() => {
        if (videoUrl) {
          void startVideoPlayback();
        }
      }, Math.max(120, diveMs - 260));

      // Phase 3: Historische Aufnahme (ab 3,0 s)
      schedule(() => {
        if (videoUrl && !videoError) {
          phase = "footage";
        } else {
          triggerEmerge();
        }
      }, diveMs);
    }, introMs);
  }

  function handleVideoEnded() {
    triggerEmerge();
  }

  function handleVideoError() {
    videoError = true;
    if (phase === "footage" || phase === "dive") {
      triggerEmerge();
    }
  }

  function handleReplay() {
    startSequence(true);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      if (phase === "showcase") {
        onclose();
      } else {
        triggerEmerge();
      }
    }
  }

  onMount(() => {
    if (videoEl) {
      videoEl.setAttribute("webkit-playsinline", "true");
    }
    window.addEventListener("keydown", handleKeydown, true);
    startSequence(Boolean(request.userInitiated));
    return () => {
      window.removeEventListener("keydown", handleKeydown, true);
      clearTimers();
      if (videoEl && !videoEl.paused) {
        videoEl.pause();
      }
    };
  });
</script>

<div
  class="reveal-stage fixed inset-0 z-[100] flex flex-col items-center justify-center overflow-hidden bg-[#040406] text-nv-on-dark"
  role="dialog"
  aria-modal="true"
  aria-label="Sammelkarten-Enthüllung: {request.card.title}"
  data-testid="immersive-card-reveal"
  data-phase={phase}
  data-preview={request.isPreview ? "true" : "false"}
  data-user-initiated={runUserInitiated ? "true" : "false"}>
  <!-- Pulsierende goldene Bühnen-Aura -->
  <div
    class="reveal-aura pointer-events-none absolute inset-0"
    class:reveal-aura-strong={phase === "intro" || phase === "dive" || phase === "emerge"}
    aria-hidden="true"></div>

  <!-- Subtile Vignette -->
  <div
    class="pointer-events-none absolute inset-0 bg-[radial-gradient(circle_at_center,transparent_38%,rgba(0,0,0,0.88)_100%)]"
    aria-hidden="true"></div>

  <!-- Top-Bar: Überspringen & Mute-Toggle (während Intro / Dive / Footage) -->
  {#if phase !== "showcase"}
    <div
      class="pointer-events-none fixed top-0 right-0 left-0 z-30 flex items-center justify-between gap-3 px-4 pt-[max(1rem,env(safe-area-inset-top))] md:px-6">
      <div class="pointer-events-auto flex items-center gap-2">
        {#if request.isPreview}
          <span
            class="nv-badge border border-amber-300/40 bg-black/65 px-2.5 py-1 text-[11px] font-bold tracking-wider uppercase text-amber-200 backdrop-blur-sm">
            Vorschau · {request.card.card_number}
          </span>
        {:else}
          <span
            class="nv-badge border border-nv-primary/50 bg-black/65 px-2.5 py-1 text-[11px] font-bold tracking-wider uppercase text-nv-primary backdrop-blur-sm">
            Neue Sammelkarte · {request.card.card_number}
          </span>
        {/if}
      </div>

      <div class="pointer-events-auto flex items-center gap-2">
        {#if phase === "footage" && videoUrl}
          <button
            type="button"
            class="touch inline-flex min-h-10 items-center gap-2 rounded-[2px] border px-3 py-1.5 text-xs font-bold backdrop-blur-sm transition-colors {autoplayMutedFallback
              ? 'border-amber-300 bg-amber-400/25 text-amber-100 hover:bg-amber-400/35'
              : 'border-white/25 bg-black/65 text-nv-on-dark hover:border-white/50'}"
            data-testid="reveal-mute-btn"
            aria-pressed={muted}
            onclick={toggleMute}>
            {#if muted}
              <svg viewBox="0 0 20 20" class="size-4" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                <path d="M3 7.5h3.5L11 4v12l-4.5-3.5H3v-5Z" />
                <path d="m14 8 4 4m0-4-4 4" stroke-linecap="square" />
              </svg>
              <span>{autoplayMutedFallback ? "Ton an" : "Stumm"}</span>
            {:else}
              <svg viewBox="0 0 20 20" class="size-4" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
                <path d="M3 7.5h3.5L11 4v12l-4.5-3.5H3v-5Z" />
                <path d="M14 7a4 4 0 0 1 0 6M16.5 4.5a7.5 7.5 0 0 1 0 11" stroke-linecap="round" />
              </svg>
              <span>Ton aktiv</span>
            {/if}
          </button>
        {/if}

        <button
          type="button"
          class="touch inline-flex min-h-10 items-center rounded-[2px] border border-white/25 bg-black/65 px-3.5 py-1.5 text-xs font-bold text-nv-on-dark backdrop-blur-sm transition-colors hover:border-amber-300/70 hover:text-amber-100"
          data-testid="reveal-skip-btn"
          onclick={triggerEmerge}>
          Überspringen
        </button>
      </div>
    </div>
  {/if}

  <!-- PHASE 3: Historisches Video im zentralen Kino-Rahmen (immer gemountet für nahtloses Preload!) -->
  {#if videoUrl}
    <div
      class="reveal-footage-layer absolute inset-0 z-10 flex items-center justify-center px-3 py-14 md:px-10"
      class:is-visible={phase === "footage"}
      class:is-emerging={phase === "emerge"}
      aria-hidden={phase !== "footage"}>
      <div
        class="reveal-cinema-frame relative aspect-video w-full max-w-5xl overflow-hidden rounded-[6px] border border-amber-300/45 bg-black shadow-[0_0_70px_rgba(245,185,50,0.28)]">
        <!-- svelte-ignore a11y_media_has_caption -->
        <video
          bind:this={videoEl}
          src={videoUrl}
          class="h-full w-full object-cover"
          playsinline
          preload="auto"
          data-testid="reveal-video"
          onended={handleVideoEnded}
          onerror={handleVideoError}></video>

        <!-- Kino-Vignette & feine Goldkante -->
        <div
          class="pointer-events-none absolute inset-0 bg-[radial-gradient(ellipse_at_center,transparent_58%,rgba(0,0,0,0.68)_100%)]"
          aria-hidden="true"></div>
        <div
          class="pointer-events-none absolute inset-0 ring-1 ring-inset ring-amber-200/30"
          aria-hidden="true"></div>

        <!-- Dezente historische Bauchbinde unten links -->
        <div
          class="pointer-events-none absolute bottom-3 left-3 z-10 max-w-[85%] rounded-[2px] border-l-2 border-amber-300 bg-black/72 px-3.5 py-2 backdrop-blur-sm md:bottom-5 md:left-5"
          data-testid="reveal-lower-third">
          <p class="nv-num text-xs font-extrabold tracking-wider uppercase text-white md:text-sm">
            {request.card.card_number} · {request.card.title}
          </p>
          <p class="mt-0.5 text-[11px] font-bold tracking-widest uppercase text-amber-300/95">
            {historicalBadge}
          </p>
        </div>
      </div>
    </div>
  {/if}

  <!-- PHASE 1, 2, 4: Die 3D-Sammelkarte (Intro -> Dive IN -> Emerge AUS -> Interaktiver Showcase) -->
  <div
    class="relative z-20 flex w-full max-w-md flex-col items-center justify-center px-4 py-6"
    class:pointer-events-none={phase === "footage"}>
    <div
      class="reveal-card-rig relative w-[min(70vw,285px)] sm:w-[min(46vw,310px)]"
      class:phase-intro={phase === "intro"}
      class:phase-dive={phase === "dive"}
      class:phase-footage={phase === "footage"}
      class:phase-emerge={phase === "emerge"}
      class:phase-showcase={phase === "showcase"}>
      <!-- Funkelnde goldene Lichtpartikel / Star-Flares in Intro & Emerge -->
      {#if phase === "intro" || phase === "emerge"}
        <div class="pointer-events-none absolute -inset-12 z-20" aria-hidden="true">
          {#each sparkles as sp, idx (idx)}
            <span
              class="reveal-sparkle"
              style="left: {sp.x}; top: {sp.y}; width: {sp.size}px; height: {sp.size}px; animation-delay: {sp.delay}; animation-duration: {sp.dur};"></span>
          {/each}
        </div>
      {/if}

      <TradingCard
        card={request.card}
        rarity={request.rarity}
        rarityLabel={request.rarityLabel}
        size="showcase"
        interactive={phase === "showcase"}
        foilBoost={phase === "intro" || phase === "emerge"} />
    </div>

    <!-- Showcase-Info & Aktionen (Phase 4 Ende) -->
    {#if phase === "showcase"}
      <div
        class="reveal-showcase-meta mt-5 flex w-full max-w-sm flex-col items-center gap-3 text-center"
        data-testid="reveal-showcase-panel">
        <div class="space-y-1">
          <div class="flex flex-wrap items-center justify-center gap-2">
            <span class="nv-num text-xs font-bold tracking-widest uppercase text-amber-300">
              {request.card.card_number}
            </span>
            <span class="text-white/30">·</span>
            <span class="text-sm font-bold text-white">{request.card.title}</span>
            <span class="text-white/30">·</span>
            <span class="nv-badge border border-[#60a5fa]/60 bg-[#60a5fa]/15 px-2 py-0.5 text-[10px] uppercase text-[#93c5fd]">
              {request.rarityLabel}
            </span>
          </div>
          <p class="text-[11px] text-nv-ash">
            {request.isPreview
              ? "Vorschau-Modus (Karte wird nicht freigeschaltet) · Bewege die Karte für 3D-Hologramm"
              : "Bewege oder neige die Karte für den 3D-Hologramm-Effekt"}
          </p>
        </div>

        <div class="flex w-full flex-wrap items-center justify-center gap-2.5 pt-1">
          <button
            type="button"
            class="nv-btn-outline min-h-11 px-4 text-sm font-bold"
            data-testid="reveal-replay-btn"
            onclick={handleReplay}>
            Erneut abspielen
          </button>
          <button
            bind:this={closeBtnEl}
            type="button"
            class="nv-btn-primary min-h-11 px-5 text-sm font-bold"
            data-testid="reveal-close-btn"
            onclick={onclose}>
            {request.isPreview ? "Schließen" : "Ins Album legen"}
          </button>
        </div>
      </div>
    {/if}
  </div>

  <!-- Goldener Lichtblitz-Übergang beim Hinein- & Herausfliegen (Dive / Emerge) -->
  {#if phase === "dive" || phase === "emerge"}
    <div
      class="reveal-flash pointer-events-none absolute inset-0 z-25"
      class:flash-dive={phase === "dive"}
      class:flash-emerge={phase === "emerge"}
      aria-hidden="true"></div>
  {/if}
</div>

<style>
  .reveal-aura {
    background:
      radial-gradient(circle at 50% 48%, rgba(245, 190, 66, 0.22) 0%, rgba(190, 120, 20, 0.08) 32%, transparent 66%);
    opacity: 0.7;
    transition: opacity 500ms ease;
  }

  .reveal-aura.reveal-aura-strong {
    opacity: 1;
    animation: aura-pulse 2.2s ease-in-out infinite;
  }

  @keyframes aura-pulse {
    0%,
    100% {
      transform: scale(1);
      opacity: 0.85;
    }
    50% {
      transform: scale(1.08);
      opacity: 1;
    }
  }

  /* Phase 1: Foil-Auftritt */
  .reveal-card-rig {
    will-change: transform, opacity;
  }

  .reveal-card-rig.phase-intro {
    animation: card-intro-float 2s cubic-bezier(0.2, 0.9, 0.25, 1) forwards;
  }

  @keyframes card-intro-float {
    0% {
      opacity: 0;
      transform: translateY(36px) scale(0.76) rotateY(-18deg);
    }
    38% {
      opacity: 1;
      transform: translateY(-4px) scale(1.03) rotateY(8deg);
    }
    72% {
      opacity: 1;
      transform: translateY(2px) scale(1) rotateY(-5deg);
    }
    100% {
      opacity: 1;
      transform: translateY(0) scale(1) rotateY(0deg);
    }
  }

  /* Phase 2: Kurzes Zurückziehen (Spannung), dann rasanter 3D-Zoom IN die Karte */
  .reveal-card-rig.phase-dive {
    animation: card-dive-in 1s cubic-bezier(0.55, 0.05, 0.85, 0.2) forwards;
  }

  @keyframes card-dive-in {
    0% {
      opacity: 1;
      transform: scale(1) rotateX(0deg);
    }
    28% {
      opacity: 1;
      transform: scale(0.94) rotateX(6deg);
    }
    82% {
      opacity: 0.92;
      transform: scale(3.2) rotateX(-3deg);
    }
    100% {
      opacity: 0;
      transform: scale(3.8) rotateX(0deg);
    }
  }

  /* Phase 3: Karte ausgeblendet, Video sichtbar */
  .reveal-card-rig.phase-footage {
    opacity: 0;
    transform: scale(3.5);
    pointer-events: none;
  }

  /* Phase 4a: Kamera-Fahrt AUS der Szene zurück in den Kartenrahmen */
  .reveal-card-rig.phase-emerge {
    animation: card-emerge-out 1.2s cubic-bezier(0.16, 1, 0.3, 1) forwards;
  }

  @keyframes card-emerge-out {
    0% {
      opacity: 0;
      transform: scale(2.9) rotateY(10deg);
    }
    30% {
      opacity: 1;
      transform: scale(1.12) rotateY(-4deg);
    }
    75% {
      opacity: 1;
      transform: scale(0.985) rotateY(2deg);
    }
    100% {
      opacity: 1;
      transform: scale(1) rotateY(0deg);
    }
  }

  /* Phase 4b: Interaktiver Showcase */
  .reveal-card-rig.phase-showcase {
    opacity: 1;
    transform: scale(1);
  }

  /* Video-Ebene */
  .reveal-footage-layer {
    opacity: 0;
    transform: scale(1.06);
    pointer-events: none;
    transition: opacity 380ms ease, transform 520ms cubic-bezier(0.2, 0.9, 0.25, 1);
  }

  .reveal-footage-layer.is-visible {
    opacity: 1;
    transform: scale(1);
    pointer-events: auto;
  }

  .reveal-footage-layer.is-emerging {
    opacity: 0;
    transform: scale(0.72);
    transition: opacity 420ms ease, transform 520ms cubic-bezier(0.4, 0, 0.2, 1);
  }

  /* Goldener Lichtblitz-Übergang */
  .reveal-flash {
    background: radial-gradient(
      circle at center,
      rgba(255, 250, 224, 0.95) 0%,
      rgba(255, 212, 92, 0.65) 36%,
      rgba(255, 175, 40, 0.15) 68%,
      transparent 100%
    );
    opacity: 0;
  }

  .reveal-flash.flash-dive {
    animation: gold-flash-dive 1s ease-out forwards;
  }

  @keyframes gold-flash-dive {
    0%,
    48% {
      opacity: 0;
    }
    78% {
      opacity: 0.92;
    }
    100% {
      opacity: 0;
    }
  }

  .reveal-flash.flash-emerge {
    animation: gold-flash-emerge 1.1s ease-out forwards;
  }

  @keyframes gold-flash-emerge {
    0% {
      opacity: 0.85;
    }
    45% {
      opacity: 0.28;
    }
    100% {
      opacity: 0;
    }
  }

  /* Glitzernde Star-Flares */
  .reveal-sparkle {
    position: absolute;
    border-radius: 9999px;
    background: radial-gradient(circle, #ffffff 0%, #fde68a 45%, transparent 72%);
    box-shadow: 0 0 12px rgba(253, 224, 71, 0.9);
    opacity: 0;
    animation: sparkle-twinkle 1.6s ease-in-out infinite;
  }

  @keyframes sparkle-twinkle {
    0%,
    100% {
      opacity: 0;
      transform: scale(0.4) rotate(0deg);
    }
    50% {
      opacity: 1;
      transform: scale(1.25) rotate(45deg);
    }
  }

  .reveal-showcase-meta {
    animation: meta-fade-up 360ms cubic-bezier(0.2, 0.9, 0.3, 1) forwards;
  }

  @keyframes meta-fade-up {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .reveal-aura.reveal-aura-strong,
    .reveal-sparkle {
      animation: none !important;
    }
    .reveal-card-rig.phase-intro,
    .reveal-card-rig.phase-dive,
    .reveal-card-rig.phase-emerge {
      animation: none !important;
      transition: opacity 250ms ease !important;
    }
    .reveal-card-rig.phase-dive {
      opacity: 0;
      transform: scale(1.05);
    }
    .reveal-flash {
      animation: none !important;
      opacity: 0 !important;
    }
  }
</style>
