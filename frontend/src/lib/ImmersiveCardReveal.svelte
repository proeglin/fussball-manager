<script lang="ts">
  import { onMount, tick } from "svelte";
  import { get } from "svelte/store";
  import TradingCard from "./TradingCard.svelte";
  import {
    resolveCardAssetUrl,
    type ImmersiveRevealRequest,
  } from "./cardAssets";
  import { audioMuted, audioVolume } from "./matchAudio";

  type RevealPhase = "footage" | "morph" | "showcase";

  let {
    request,
    onclose,
  }: {
    request: ImmersiveRevealRequest;
    onclose: () => void;
  } = $props();

  let phase = $state<RevealPhase>("footage");
  let videoEl = $state<HTMLVideoElement | null>(null);
  let cinemaFrameEl = $state<HTMLDivElement | null>(null);
  let cardRigEl = $state<HTMLDivElement | null>(null);
  let closeBtnEl = $state<HTMLButtonElement | null>(null);

  // Audio-Zustand für die Video-Phase (startet aus App-Einstellungen)
  let muted = $state(get(audioMuted));
  let autoplayMutedFallback = $state(false);
  let videoError = $state(false);
  let runUserInitiated = $state(false);
  let subtitleVisible = $state(false);

  // Dynamisch gemessene Morph-Geometrie (16:9 Kino-Frame -> 2:3 Karten-Silhouette)
  let morphStyle = $state("");
  let morphVideoStyle = $state("");
  let morphActive = $state(false);

  const videoUrl = $derived(resolveCardAssetUrl(request.card.reveal_video_path));
  const subtitleText = $derived((request.card.flavor_text ?? "").trim());
  const freezeAtSec = $derived.by(() => {
    const raw = request.card.reveal_freeze_at_sec;
    return typeof raw === "number" && Number.isFinite(raw) && raw > 0 ? raw : null;
  });
  const zoomOrigin = $derived<[number, number]>(
    request.card.reveal_zoom_origin && request.card.reveal_zoom_origin.length === 2
      ? request.card.reveal_zoom_origin
      : [0.5, 0.45],
  );

  // Funkel-Partikel rund um die eingerastete Karte am Ende des Morphs
  const sparkles = [
    { x: "14%", y: "18%", size: 8, delay: "0s", dur: "1.6s" },
    { x: "84%", y: "15%", size: 10, delay: "0.25s", dur: "1.8s" },
    { x: "8%", y: "48%", size: 7, delay: "0.5s", dur: "1.5s" },
    { x: "91%", y: "44%", size: 9, delay: "0.15s", dur: "1.9s" },
    { x: "20%", y: "82%", size: 9, delay: "0.35s", dur: "1.7s" },
    { x: "80%", y: "84%", size: 8, delay: "0.6s", dur: "1.6s" },
    { x: "50%", y: "8%", size: 11, delay: "0.1s", dur: "1.8s" },
    { x: "48%", y: "92%", size: 8, delay: "0.45s", dur: "1.7s" },
  ];

  let timers: ReturnType<typeof setTimeout>[] = [];
  let rafId: number | null = null;

  function clearTimers() {
    for (const id of timers) clearTimeout(id);
    timers = [];
  }

  function stopRaf() {
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
  }

  function schedule(fn: () => void, ms: number) {
    const id = setTimeout(fn, ms);
    timers.push(id);
  }

  function prefersReducedMotion(): boolean {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
    return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  }

  function targetAudioVolume(): number {
    return Math.min(1, Math.max(0, get(audioVolume) / 100));
  }

  function applyVideoVolume() {
    if (!videoEl) return;
    videoEl.volume = targetAudioVolume();
    videoEl.muted = muted;
  }

  function startFreezeWatcher() {
    stopRaf();
    const targetSec = freezeAtSec;
    if (targetSec === null) return;

    const fadeLeadSec = 0.6;
    const tickWatch = () => {
      if (phase !== "footage" || !videoEl) {
        rafId = null;
        return;
      }

      const t = videoEl.currentTime;

      // Sanftes Audio-Fade-out in den letzten 0,6 s vor dem Freeze-Punkt (kein harter Cut)
      if (!muted && t >= targetSec - fadeLeadSec && t < targetSec) {
        const remainingRatio = Math.max(0, (targetSec - t) / fadeLeadSec);
        videoEl.volume = targetAudioVolume() * remainingRatio * remainingRatio;
      } else if (!muted && t < targetSec - fadeLeadSec) {
        const targetVol = targetAudioVolume();
        if (Math.abs(videoEl.volume - targetVol) > 0.02) {
          videoEl.volume = targetVol;
        }
      }

      if (t >= targetSec) {
        rafId = null;
        triggerMorph(targetSec);
        return;
      }

      rafId = requestAnimationFrame(tickWatch);
    };

    rafId = requestAnimationFrame(tickWatch);
  }

  function computeMorphGeometry() {
    if (!cinemaFrameEl || !cardRigEl) {
      morphStyle = "";
      morphVideoStyle = "";
      return;
    }

    const vRect = cinemaFrameEl.getBoundingClientRect();
    const cRect = cardRigEl.getBoundingClientRect();
    if (vRect.width <= 0 || vRect.height <= 0 || cRect.width <= 0 || cRect.height <= 0) {
      morphStyle = "";
      morphVideoStyle = "";
      return;
    }

    const [ox, oy] = zoomOrigin;
    const cxV = vRect.left + vRect.width / 2;
    const cyV = vRect.top + vRect.height / 2;
    const cxC = cRect.left + cRect.width / 2;
    const cyC = cRect.top + cRect.height / 2;

    const frameDx = cxC - cxV;
    const frameDy = cyC - cyV;

    // Skaliert das Motiv (ca. 25,5 % Videohöhe) passgenau auf die Kartenhöhe (ca. 72 % von card_04.webp)
    const desiredScale = (0.72 * cRect.height) / (0.255 * vRect.height);
    const zoomScale = prefersReducedMotion()
      ? 1.08
      : Math.min(3.6, Math.max(2.6, desiredScale));

    // Verschiebt den Fokuspunkt [ox, oy] exakt auf das Zentrum des Kartenmotivs
    const focusDx = (ox - 0.5) * vRect.width;
    const focusDy = (oy - 0.5) * vRect.height;
    const videoTx = -zoomScale * focusDx;
    const videoTy = -zoomScale * focusDy - 0.04 * cRect.height;

    morphStyle = [
      `--v-w: ${vRect.width.toFixed(1)}px`,
      `--v-h: ${vRect.height.toFixed(1)}px`,
      `--c-w: ${cRect.width.toFixed(1)}px`,
      `--c-h: ${cRect.height.toFixed(1)}px`,
      `--frame-dx: ${frameDx.toFixed(1)}px`,
      `--frame-dy: ${frameDy.toFixed(1)}px`,
    ].join("; ");

    morphVideoStyle = [
      `--v-w: ${vRect.width.toFixed(1)}px`,
      `--v-h: ${vRect.height.toFixed(1)}px`,
      `--zoom-scale: ${zoomScale.toFixed(3)}`,
      `--video-tx: ${videoTx.toFixed(1)}px`,
      `--video-ty: ${videoTy.toFixed(1)}px`,
    ].join("; ");
  }

  function enterShowcaseImmediate() {
    stopRaf();
    clearTimers();
    subtitleVisible = false;
    morphActive = false;
    if (videoEl && !videoEl.paused) {
      videoEl.pause();
    }
    phase = "showcase";
    tick().then(() => {
      closeBtnEl?.focus({ preventScroll: true });
    });
  }

  function triggerMorph(clampToSec?: number) {
    if (phase === "morph" || phase === "showcase") return;
    stopRaf();
    clearTimers();
    subtitleVisible = false;

    if (videoEl) {
      videoEl.volume = 0;
      if (!videoEl.paused) {
        videoEl.pause();
      }
      if (
        typeof clampToSec === "number" &&
        Number.isFinite(clampToSec) &&
        videoEl.currentTime > clampToSec + 0.08
      ) {
        try {
          videoEl.currentTime = clampToSec;
        } catch {
          // Seek-Fehler auf unverfügbarem Frame ignorieren
        }
      }
    }

    computeMorphGeometry();
    morphActive = false;
    phase = "morph";

    // Ein Frame Pause, damit die Start-Dimensionen (--v-w / --v-h) committet sind, dann sanft morphen
    requestAnimationFrame(() => {
      if (phase !== "morph") return;
      morphActive = true;
    });

    const morphDuration = prefersReducedMotion() ? 550 : 1850;
    schedule(() => {
      phase = "showcase";
      morphActive = false;
      tick().then(() => {
        closeBtnEl?.focus({ preventScroll: true });
      });
    }, morphDuration);
  }

  async function startVideoPlayback() {
    if (!videoEl || !videoUrl) {
      enterShowcaseImmediate();
      return;
    }
    videoError = false;
    autoplayMutedFallback = false;

    const appMuted = get(audioMuted);
    videoEl.volume = targetAudioVolume();

    try {
      videoEl.currentTime = 0;
    } catch {
      // Ignorieren, falls Seek vor Metadata noch nicht bereit
    }

    if (appMuted) {
      muted = true;
      videoEl.muted = true;
      try {
        await videoEl.play();
        startFreezeWatcher();
      } catch {
        enterShowcaseImmediate();
      }
      return;
    }

    muted = false;
    videoEl.muted = false;
    try {
      await videoEl.play();
      startFreezeWatcher();
    } catch {
      // Browser blockiert Autoplay mit Ton -> zuverlässig muted starten + "Ton an"-Button zeigen
      muted = true;
      autoplayMutedFallback = true;
      if (videoEl) {
        videoEl.muted = true;
        try {
          await videoEl.play();
          startFreezeWatcher();
        } catch {
          enterShowcaseImmediate();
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

  function startSequence(userGesture: boolean) {
    stopRaf();
    clearTimers();
    runUserInitiated = userGesture;
    muted = get(audioMuted);
    autoplayMutedFallback = false;
    videoError = false;
    subtitleVisible = false;
    morphActive = false;
    morphStyle = "";
    morphVideoStyle = "";

    if (!videoUrl) {
      enterShowcaseImmediate();
      return;
    }

    phase = "footage";

    if (videoEl) {
      videoEl.pause();
      try {
        videoEl.currentTime = 0;
      } catch {
        // ignorieren
      }
    }

    // Untertitel blendet ca. 0,25 s nach Filmstart weich ein
    schedule(() => {
      if (phase === "footage") {
        subtitleVisible = true;
      }
    }, 250);

    // Sofortiger Filmstart ohne Karten-Intro
    void startVideoPlayback();
  }

  function handleVideoEnded() {
    if (phase === "footage") {
      triggerMorph();
    }
  }

  function handleVideoError() {
    videoError = true;
    if (phase === "footage") {
      enterShowcaseImmediate();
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
        enterShowcaseImmediate();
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
      stopRaf();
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
  <!-- Warme goldene Bühnen-Aura -->
  <div
    class="reveal-aura pointer-events-none absolute inset-0"
    class:reveal-aura-strong={phase === "morph"}
    aria-hidden="true"></div>

  <!-- Subtile Vignette -->
  <div
    class="pointer-events-none absolute inset-0 bg-[radial-gradient(circle_at_center,transparent_38%,rgba(0,0,0,0.88)_100%)]"
    aria-hidden="true"></div>

  <!-- Top-Bar: Badge oben links, Ton-Button & Überspringen oben rechts (während Footage & Morph) -->
  {#if phase !== "showcase"}
    <div
      class="pointer-events-none fixed top-0 right-0 left-0 z-30 flex items-center justify-between gap-3 px-4 pt-[max(1rem,env(safe-area-inset-top))] md:px-6">
      <div class="pointer-events-auto flex min-w-0 items-center gap-2">
        {#if request.isPreview}
          <span
            class="nv-badge truncate border border-amber-300/40 bg-black/65 px-2.5 py-1 text-[11px] font-bold tracking-wider uppercase text-amber-200 backdrop-blur-sm">
            Vorschau · {request.card.card_number} · {request.card.title}
          </span>
        {:else}
          <span
            class="nv-badge truncate border border-nv-primary/50 bg-black/65 px-2.5 py-1 text-[11px] font-bold tracking-wider uppercase text-nv-primary backdrop-blur-sm">
            {request.card.card_number} · {request.card.title}
          </span>
        {/if}
      </div>

      <div class="pointer-events-auto flex shrink-0 items-center gap-2">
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
          onclick={enterShowcaseImmediate}>
          Überspringen
        </button>
      </div>
    </div>
  {/if}

  <!-- PHASE 1 & 2a: Kino-Video + Zoom-Morph-Ebene (16:9 -> 2:3 Karten-Silhouette) -->
  {#if videoUrl}
    <div
      class="reveal-footage-layer absolute inset-0 z-15 flex items-center justify-center px-3 py-14 md:px-10"
      class:is-footage={phase === "footage"}
      class:is-morph={phase === "morph"}
      class:is-morph-active={phase === "morph" && morphActive}
      class:is-showcase={phase === "showcase"}
      aria-hidden={phase === "showcase"}>
      <div
        bind:this={cinemaFrameEl}
        class="reveal-cinema-frame relative aspect-video w-full max-w-5xl overflow-hidden rounded-[6px] border border-amber-300/45 bg-black shadow-[0_0_70px_rgba(245,185,50,0.28)]"
        class:frame-morph={phase === "morph"}
        class:frame-morph-active={phase === "morph" && morphActive}
        style={phase === "morph" ? morphStyle : undefined}>
        <!-- svelte-ignore a11y_media_has_caption -->
        <video
          bind:this={videoEl}
          src={videoUrl}
          class="reveal-video-el h-full w-full object-cover"
          class:video-morph={phase === "morph"}
          class:video-morph-active={phase === "morph" && morphActive}
          style={phase === "morph" ? morphVideoStyle : undefined}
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

        <!-- Goldener Refractor-Lichtschleier beim Überblenden in die Karte -->
        {#if phase === "morph"}
          <div class="reveal-morph-sheen pointer-events-none absolute inset-0 z-10" aria-hidden="true"></div>
        {/if}

        <!-- Kino-Untertitel unten zentriert (card.flavor_text) -->
        {#if subtitleText}
          <div
            class="reveal-subtitle-wrap pointer-events-none absolute right-3 bottom-3 left-3 z-20 flex justify-center md:right-8 md:bottom-5 md:left-8"
            class:is-visible={phase === "footage" && subtitleVisible}
            data-testid="reveal-subtitle">
            <p
              class="reveal-subtitle-pill max-w-[92%] rounded-[6px] border border-white/15 bg-black/72 px-4 py-2 text-center text-xs leading-snug font-medium text-white shadow-[0_6px_24px_rgba(0,0,0,0.65)] backdrop-blur-md sm:max-w-[84%] sm:px-5 sm:py-2.5 sm:text-sm md:text-[15px]">
              {subtitleText}
            </p>
          </div>
        {/if}
      </div>
    </div>
  {/if}

  <!-- PHASE 2b & 3: Ziel-Sammelkarte (exakt deckungsgleich zur Morph-Zielbox -> Interaktiver 3D-Showcase) -->
  <div
    class="relative z-20 flex w-full max-w-md flex-col items-center justify-center px-4 py-6"
    class:pointer-events-none={phase !== "showcase"}>
    <div
      bind:this={cardRigEl}
      class="reveal-card-rig relative w-[min(68vw,280px)] sm:w-[min(44vw,300px)]"
      class:phase-footage={phase === "footage"}
      class:phase-morph={phase === "morph"}
      class:phase-showcase={phase === "showcase"}>
      <!-- Funkelnde goldene Lichtpartikel beim Einrasten -->
      {#if phase === "morph"}
        <div class="reveal-morph-sparkles pointer-events-none absolute -inset-12 z-20" aria-hidden="true">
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
        foilBoost={phase === "morph"} />
    </div>

    <!-- Reservierter Bereich für Showcase-Info & Aktionen (verhindert vertikalen Sprung bei morph -> showcase) -->
    <div class="mt-5 flex min-h-[116px] w-full max-w-sm flex-col items-center justify-start">
      {#if phase === "showcase"}
        <div
          class="reveal-showcase-meta flex w-full flex-col items-center gap-3 text-center"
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
  </div>

  <!-- Goldener Refractor-Lichtschimmer beim Überblenden -->
  {#if phase === "morph"}
    <div class="reveal-morph-glow pointer-events-none absolute inset-0 z-25" aria-hidden="true"></div>
  {/if}
</div>

<style>
  .reveal-aura {
    background:
      radial-gradient(circle at 50% 48%, rgba(245, 190, 66, 0.2) 0%, rgba(190, 120, 20, 0.08) 32%, transparent 66%);
    opacity: 0.72;
    transition: opacity 500ms ease;
  }

  .reveal-aura.reveal-aura-strong {
    opacity: 1;
    animation: aura-pulse 1.85s ease-in-out forwards;
  }

  @keyframes aura-pulse {
    0% {
      transform: scale(1);
      opacity: 0.75;
    }
    55% {
      transform: scale(1.1);
      opacity: 1;
    }
    100% {
      transform: scale(1.02);
      opacity: 0.85;
    }
  }

  /* Video-Ebene */
  .reveal-footage-layer {
    opacity: 1;
    pointer-events: auto;
    transition: opacity 320ms ease;
  }

  .reveal-footage-layer.is-morph {
    pointer-events: none;
    animation: footage-crossfade-out 1.85s cubic-bezier(0.32, 0, 0.22, 1) forwards;
  }

  @keyframes footage-crossfade-out {
    0% {
      opacity: 1;
    }
    42% {
      opacity: 1;
    }
    82% {
      opacity: 0;
    }
    100% {
      opacity: 0;
    }
  }

  .reveal-footage-layer.is-showcase {
    opacity: 0;
    pointer-events: none;
  }

  /* 16:9 Kino-Frame -> 2:3 Karten-Silhouette */
  .reveal-cinema-frame {
    will-change: width, height, transform, border-radius, box-shadow;
  }

  .reveal-cinema-frame.frame-morph {
    aspect-ratio: auto;
    max-width: none;
    width: var(--v-w);
    height: var(--v-h);
    transform: translate3d(0, 0, 0);
    border-radius: 6px;
    transition:
      width 920ms cubic-bezier(0.22, 1, 0.36, 1),
      height 920ms cubic-bezier(0.22, 1, 0.36, 1),
      transform 920ms cubic-bezier(0.22, 1, 0.36, 1),
      border-radius 920ms cubic-bezier(0.22, 1, 0.36, 1),
      border-color 720ms ease,
      box-shadow 720ms ease;
  }

  .reveal-cinema-frame.frame-morph.frame-morph-active {
    width: var(--c-w);
    height: var(--c-h);
    transform: translate3d(var(--frame-dx, 0px), var(--frame-dy, 0px), 0);
    border-radius: 18px;
    border-color: rgba(253, 224, 71, 0.85);
    box-shadow:
      0 0 60px rgba(250, 204, 21, 0.55),
      0 18px 44px rgba(0, 0, 0, 0.72);
  }

  /* Eingefrorener 10,2-s-Frame zoomt exakt auf Maradona + Ball */
  .reveal-video-el {
    will-change: transform;
  }

  .reveal-video-el.video-morph {
    position: absolute;
    left: 50%;
    top: 50%;
    width: var(--v-w);
    height: var(--v-h);
    max-width: none;
    max-height: none;
    transform-origin: center center;
    transform: translate3d(-50%, -50%, 0) scale(1);
    transition: transform 980ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .reveal-video-el.video-morph.video-morph-active {
    transform: translate3d(
        calc(-50% + var(--video-tx, 0px)),
        calc(-50% + var(--video-ty, 0px)),
        0
      )
      scale(var(--zoom-scale, 3));
  }

  /* Kino-Untertitel */
  .reveal-subtitle-wrap {
    opacity: 0;
    transform: translateY(8px);
    transition:
      opacity 380ms cubic-bezier(0.2, 0.8, 0.2, 1),
      transform 380ms cubic-bezier(0.2, 0.8, 0.2, 1);
  }

  .reveal-subtitle-wrap.is-visible {
    opacity: 1;
    transform: translateY(0);
  }

  .reveal-subtitle-pill {
    text-wrap: balance;
    text-shadow: 0 1px 4px rgba(0, 0, 0, 0.9);
  }

  /* Ziel-Sammelkarte (crossfadet exakt ab 0,65 s in das herangezoomte Motiv) */
  .reveal-card-rig {
    will-change: transform, opacity;
  }

  .reveal-card-rig.phase-footage {
    opacity: 0;
    transform: none;
    pointer-events: none;
  }

  .reveal-card-rig.phase-morph {
    animation: card-morph-reveal 1.85s cubic-bezier(0.22, 1, 0.36, 1) forwards;
  }

  @keyframes card-morph-reveal {
    0% {
      opacity: 0;
      transform: scale(1.06);
    }
    34% {
      opacity: 0;
      transform: scale(1.06);
    }
    76% {
      opacity: 1;
      transform: scale(1.01);
    }
    100% {
      opacity: 1;
      transform: scale(1);
    }
  }

  .reveal-card-rig.phase-showcase {
    opacity: 1;
    transform: scale(1);
  }

  /* Goldener Refractor-Lichtschimmer beim Crossfade */
  .reveal-morph-sheen {
    background: linear-gradient(
      125deg,
      transparent 10%,
      rgba(255, 244, 196, 0.38) 46%,
      rgba(255, 224, 118, 0.72) 52%,
      rgba(255, 248, 220, 0.25) 60%,
      transparent 85%
    );
    mix-blend-mode: screen;
    opacity: 0;
    animation: morph-sheen-pass 1.85s ease-in-out forwards;
  }

  @keyframes morph-sheen-pass {
    0%,
    25% {
      opacity: 0;
    }
    55% {
      opacity: 0.9;
    }
    90%,
    100% {
      opacity: 0;
    }
  }

  .reveal-morph-glow {
    background: radial-gradient(
      circle at 50% 45%,
      rgba(255, 244, 196, 0.55) 0%,
      rgba(250, 204, 21, 0.26) 28%,
      rgba(245, 158, 11, 0.06) 54%,
      transparent 75%
    );
    opacity: 0;
    animation: morph-glow-pulse 1.85s ease-out forwards;
  }

  @keyframes morph-glow-pulse {
    0%,
    30% {
      opacity: 0;
    }
    58% {
      opacity: 0.9;
    }
    100% {
      opacity: 0;
    }
  }

  /* Funkel-Partikel erst in der Einrast-Phase (ab ca. 1,1 s) */
  .reveal-morph-sparkles {
    opacity: 0;
    animation: sparkles-window 1.85s ease-out forwards;
  }

  @keyframes sparkles-window {
    0%,
    55% {
      opacity: 0;
    }
    78% {
      opacity: 1;
    }
    100% {
      opacity: 0.4;
    }
  }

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
    animation: meta-fade-up 340ms cubic-bezier(0.2, 0.9, 0.3, 1) forwards;
  }

  @keyframes meta-fade-up {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .reveal-aura.reveal-aura-strong,
    .reveal-sparkle,
    .reveal-morph-sparkles,
    .reveal-morph-sheen,
    .reveal-morph-glow {
      animation: none !important;
      opacity: 0 !important;
    }
    .reveal-footage-layer.is-morph {
      animation: none !important;
      opacity: 0;
      transition: opacity 420ms ease;
    }
    .reveal-cinema-frame.frame-morph,
    .reveal-video-el.video-morph {
      transition: opacity 420ms ease !important;
    }
    .reveal-card-rig.phase-morph {
      animation: none !important;
      opacity: 1;
      transform: scale(1);
      transition: opacity 420ms ease;
    }
  }
</style>
