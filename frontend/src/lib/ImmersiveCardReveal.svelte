<script lang="ts">
  import { onDestroy, tick } from "svelte";
  import { get } from "svelte/store";
  import { Dialog, Portal } from "@skeletonlabs/skeleton-svelte";
  import TradingCard from "./TradingCard.svelte";
  import {
    buildSubtitleCues,
    resolveCardAssetUrl,
    type ImmersiveRevealRequest,
    type OriginRect,
  } from "./cardAssets";
  import { audioMuted, audioVolume } from "./matchAudio";

  type RevealPhase = "footage" | "hold" | "zoom" | "morph" | "showcase";
  type ExpandState = "from-origin" | "expanding" | "done";

  interface ChoreographyGeometry {
    stageW: number;
    stageH: number;
    vLeft: number;
    vTop: number;
    vW: number;
    vH: number;
    vRight: number;
    vBottom: number;
    cLeft: number;
    cTop: number;
    cW: number;
    cH: number;
    cRight: number;
    cBottom: number;
    focusXPercent: number;
    focusYPercent: number;
    zoomScale: number;
    finalTx: number;
    finalTy: number;
  }

  const HOLD_DURATION_MS = 1200;
  const ZOOM_DURATION_MS = 2500;
  const MORPH_DURATION_MS = 2600;
  const REDUCED_MOTION_MORPH_MS = 520;
  const EXPAND_DURATION_MS = 460;
  const AUDIO_FADE_LEAD_SEC = 1.4;

  let {
    request,
    originRect = null,
    onclose,
  }: {
    request: ImmersiveRevealRequest;
    originRect?: OriginRect | null;
    onclose: () => void;
  } = $props();

  let phase = $state<RevealPhase>("footage");
  let stageEl = $state<HTMLDivElement | null>(null);
  let expandShellEl = $state<HTMLDivElement | null>(null);
  let videoEl = $state<HTMLVideoElement | null>(null);
  let cinemaFrameEl = $state<HTMLDivElement | null>(null);
  let cardRigEl = $state<HTMLDivElement | null>(null);
  let closeBtnEl = $state<HTMLButtonElement | null>(null);

  // FLIP-Expand-Animation vom Top-Right-Popup ins Vollbild
  let expandStarted = $state(false);
  let expandFinished = $state(false);
  let expandRafId: number | null = null;
  let expandTimerId: ReturnType<typeof setTimeout> | null = null;

  // Audio-Zustand für die Video-Phase (startet aus App-Einstellungen)
  let muted = $state(get(audioMuted));
  let autoplayMutedFallback = $state(false);
  let videoError = $state(false);
  let runUserInitiated = $state(false);

  // Getimte Kino-Untertitel
  let videoDurationSec = $state<number | null>(null);
  let activeCueIndex = $state(-1);
  let displayedSubtitleText = $state("");
  let subtitleVisible = $state(false);

  // rAF-gesteuerte 5-Phasen-Geometrie & Fortschritt (60 fps, WebView2 & iPad Safari kompatibel)
  let geo = $state<ChoreographyGeometry | null>(null);
  let holdProgress = $state(0);
  let zoomProgress = $state(0);
  let morphProgress = $state(0);

  const videoUrl = $derived(resolveCardAssetUrl(request.card.reveal_video_path));
  const subtitleText = $derived((request.card.flavor_text ?? "").trim());
  const freezeAtSec = $derived.by(() => {
    const raw = request.card.reveal_freeze_at_sec;
    return typeof raw === "number" && Number.isFinite(raw) && raw > 0 ? raw : null;
  });
  const effectiveSubtitleDurationSec = $derived(
    freezeAtSec ?? (videoDurationSec && videoDurationSec > 1 ? videoDurationSec : 10.2),
  );
  const subtitleCues = $derived(
    buildSubtitleCues(subtitleText, effectiveSubtitleDurationSec),
  );
  const zoomOrigin = $derived<[number, number]>(
    request.card.reveal_zoom_origin && request.card.reveal_zoom_origin.length === 2
      ? request.card.reveal_zoom_origin
      : [0.5, 0.45],
  );

  // Funkel-Partikel rund um die kristallisierte Karte am Ende des Morphs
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

  function clamp(v: number, min: number, max: number): number {
    return Math.min(max, Math.max(min, v));
  }

  function lerp(a: number, b: number, t: number): number {
    return a + (b - a) * t;
  }

  function smoothstep(t: number): number {
    const x = clamp(t, 0, 1);
    return x * x * (3 - 2 * x);
  }

  function easeOutCubic(t: number): number {
    const x = clamp(t, 0, 1);
    return 1 - (1 - x) * (1 - x) * (1 - x);
  }

  /**
   * Exakte kubische Bézier-Kurve (hier für sanftes Kamera-Easing `cubic-bezier(0.37, 0.0, 0.22, 1.0)`).
   */
  function cubicBezier(x1: number, y1: number, x2: number, y2: number, t: number): number {
    const clamped = clamp(t, 0, 1);
    if (clamped === 0 || clamped === 1) return clamped;

    const sampleX = (u: number) =>
      ((1 - 3 * x2 + 3 * x1) * u + (3 * x2 - 6 * x1)) * u * u + 3 * x1 * u;
    const sampleDX = (u: number) =>
      (3 * (1 - 3 * x2 + 3 * x1) * u + 2 * (3 * x2 - 6 * x1)) * u + 3 * x1;
    const sampleY = (u: number) =>
      ((1 - 3 * y2 + 3 * y1) * u + (3 * y2 - 6 * y1)) * u * u + 3 * y1 * u;

    let u = clamped;
    for (let i = 0; i < 6; i++) {
      const err = sampleX(u) - clamped;
      if (Math.abs(err) < 1e-5) break;
      const d = sampleDX(u);
      if (Math.abs(d) < 1e-6) break;
      u = clamp(u - err / d, 0, 1);
    }
    return sampleY(u);
  }

  function easeZoomCamera(t: number): number {
    return cubicBezier(0.37, 0.0, 0.22, 1.0, t);
  }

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

  function updateSubtitleForTime(currentTimeSec: number) {
    const cues = subtitleCues;
    if (cues.length === 0) {
      activeCueIndex = -1;
      subtitleVisible = false;
      return;
    }

    let foundIdx = -1;
    for (let i = 0; i < cues.length; i++) {
      if (currentTimeSec >= cues[i].startSec && currentTimeSec <= cues[i].endSec) {
        foundIdx = i;
        break;
      }
    }

    if (foundIdx >= 0) {
      const cue = cues[foundIdx];
      if (displayedSubtitleText !== cue.text) {
        displayedSubtitleText = cue.text;
      }
      activeCueIndex = foundIdx;
      subtitleVisible = true;
    } else {
      activeCueIndex = -1;
      subtitleVisible = false;
    }
  }

  function computeChoreographyGeometry(): ChoreographyGeometry | null {
    if (!stageEl || !cinemaFrameEl || !cardRigEl) return null;

    const sRect = stageEl.getBoundingClientRect();
    const vRect = cinemaFrameEl.getBoundingClientRect();
    const cRect = cardRigEl.getBoundingClientRect();

    if (
      sRect.width <= 0 ||
      sRect.height <= 0 ||
      vRect.width <= 0 ||
      vRect.height <= 0 ||
      cRect.width <= 0 ||
      cRect.height <= 0
    ) {
      return null;
    }

    const vLeft = vRect.left - sRect.left;
    const vTop = vRect.top - sRect.top;
    const cLeft = cRect.left - sRect.left;
    const cTop = cRect.top - sRect.top;

    const vx = vLeft + vRect.width / 2;
    const vy = vTop + vRect.height / 2;
    const cx = cLeft + cRect.width / 2;
    const cy = cTop + cRect.height / 2;

    const [ox, oy] = zoomOrigin;

    // Skaliert Maradona + Ball (~25,5 % Videohöhe) passgenau auf die Karten-Silhouette (~70 % Kartenhöhe)
    const desiredScale = (0.7 * cRect.height) / (0.255 * vRect.height);
    const zoomScale = prefersReducedMotion()
      ? 1.06
      : clamp(desiredScale, 2.5, 3.5);

    const dx = (ox - 0.5) * vRect.width;
    const dy = (oy - 0.5) * vRect.height;

    // Zielzentrum exakt auf Maradonas Karten-Silhouette (minimal oberhalb 50 %, da Banner unten)
    const targetX = cx;
    const targetY = cy - 0.035 * cRect.height;

    const finalTx = targetX - vx - zoomScale * dx;
    const finalTy = targetY - vy - zoomScale * dy;

    return {
      stageW: sRect.width,
      stageH: sRect.height,
      vLeft,
      vTop,
      vW: vRect.width,
      vH: vRect.height,
      vRight: Math.max(0, sRect.width - (vLeft + vRect.width)),
      vBottom: Math.max(0, sRect.height - (vTop + vRect.height)),
      cLeft,
      cTop,
      cW: cRect.width,
      cH: cRect.height,
      cRight: Math.max(0, sRect.width - (cLeft + cRect.width)),
      cBottom: Math.max(0, sRect.height - (cTop + cRect.height)),
      focusXPercent: ox * 100,
      focusYPercent: oy * 100,
      zoomScale,
      finalTx,
      finalTy,
    };
  }

  function startFootageWatcher() {
    stopRaf();
    const targetSec = freezeAtSec;

    const tickWatch = () => {
      if (phase !== "footage" || !videoEl) {
        rafId = null;
        return;
      }

      const t = videoEl.currentTime;
      updateSubtitleForTime(t);

      // Sanftes Audio-Fade-out über ~1,4 s vor dem Freeze-Punkt (kein harter Cut)
      if (targetSec !== null) {
        if (!muted && t >= targetSec - AUDIO_FADE_LEAD_SEC && t < targetSec) {
          const remainingRatio = clamp((targetSec - t) / AUDIO_FADE_LEAD_SEC, 0, 1);
          videoEl.volume = targetAudioVolume() * remainingRatio * remainingRatio;
        } else if (!muted && t < targetSec - AUDIO_FADE_LEAD_SEC) {
          const targetVol = targetAudioVolume();
          if (Math.abs(videoEl.volume - targetVol) > 0.02) {
            videoEl.volume = targetVol;
          }
        }

        if (t >= targetSec) {
          rafId = null;
          enterHoldPhase(targetSec);
          return;
        }
      }

      rafId = requestAnimationFrame(tickWatch);
    };

    rafId = requestAnimationFrame(tickWatch);
  }

  function enterShowcaseImmediate() {
    stopRaf();
    clearTimers();
    subtitleVisible = false;
    activeCueIndex = -1;
    holdProgress = 1;
    zoomProgress = 1;
    morphProgress = 1;
    if (videoEl && !videoEl.paused) {
      videoEl.pause();
    }
    phase = "showcase";
    tick().then(() => {
      closeBtnEl?.focus({ preventScroll: true });
    });
  }

  function enterHoldPhase(clampToSec?: number) {
    if (phase !== "footage") return;
    stopRaf();
    clearTimers();
    subtitleVisible = false;
    activeCueIndex = -1;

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

    geo = computeChoreographyGeometry();

    if (prefersReducedMotion() || !geo) {
      // Barrierefreier ruhiger Crossfade direkt in das Showcase
      holdProgress = 1;
      zoomProgress = 1;
      morphProgress = 0;
      phase = "morph";
      const startTs = performance.now();
      const tickReduced = (now: number) => {
        if (phase !== "morph") return;
        const p = clamp((now - startTs) / REDUCED_MOTION_MORPH_MS, 0, 1);
        morphProgress = p;
        if (p >= 1) {
          rafId = null;
          enterShowcaseImmediate();
          return;
        }
        rafId = requestAnimationFrame(tickReduced);
      };
      rafId = requestAnimationFrame(tickReduced);
      return;
    }

    holdProgress = 0;
    zoomProgress = 0;
    morphProgress = 0;
    phase = "hold";

    const startTs = performance.now();
    const tickHold = (now: number) => {
      if (phase !== "hold") return;
      const p = clamp((now - startTs) / HOLD_DURATION_MS, 0, 1);
      holdProgress = p;
      if (p >= 1) {
        rafId = null;
        enterZoomPhase();
        return;
      }
      rafId = requestAnimationFrame(tickHold);
    };
    rafId = requestAnimationFrame(tickHold);
  }

  function enterZoomPhase() {
    if (phase !== "hold") return;
    stopRaf();
    zoomProgress = 0;
    phase = "zoom";

    const startTs = performance.now();
    const tickZoom = (now: number) => {
      if (phase !== "zoom") return;
      const p = clamp((now - startTs) / ZOOM_DURATION_MS, 0, 1);
      zoomProgress = p;
      if (p >= 1) {
        rafId = null;
        enterMorphPhase();
        return;
      }
      rafId = requestAnimationFrame(tickZoom);
    };
    rafId = requestAnimationFrame(tickZoom);
  }

  function enterMorphPhase() {
    if (phase !== "zoom") return;
    stopRaf();
    zoomProgress = 1;
    morphProgress = 0;
    phase = "morph";

    const startTs = performance.now();
    const tickMorph = (now: number) => {
      if (phase !== "morph") return;
      const p = clamp((now - startTs) / MORPH_DURATION_MS, 0, 1);
      morphProgress = p;
      if (p >= 1) {
        rafId = null;
        enterShowcaseImmediate();
        return;
      }
      rafId = requestAnimationFrame(tickMorph);
    };
    rafId = requestAnimationFrame(tickMorph);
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
        startFootageWatcher();
      } catch {
        enterShowcaseImmediate();
      }
      return;
    }

    muted = false;
    videoEl.muted = false;
    try {
      await videoEl.play();
      startFootageWatcher();
    } catch {
      // Browser blockiert Autoplay mit Ton -> zuverlässig muted starten + "Ton an"-Button zeigen
      muted = true;
      autoplayMutedFallback = true;
      if (videoEl) {
        videoEl.muted = true;
        try {
          await videoEl.play();
          startFootageWatcher();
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
    activeCueIndex = -1;
    displayedSubtitleText = "";
    geo = null;
    holdProgress = 0;
    zoomProgress = 0;
    morphProgress = 0;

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

    // Sofortiger Filmstart ohne Karten-Intro
    void startVideoPlayback();
  }

  function handleVideoLoadedMetadata() {
    if (videoEl && Number.isFinite(videoEl.duration) && videoEl.duration > 0) {
      videoDurationSec = videoEl.duration;
    }
  }

  function handleVideoEnded() {
    if (phase === "footage") {
      enterHoldPhase();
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

  // ---- Abgeleitete GPU-Styles für die Phasen `hold`, `zoom` & `morph` ----

  const isChoreographedVideo = $derived(
    (phase === "hold" || phase === "zoom" || phase === "morph") && geo !== null,
  );

  // Kamera-Easing (0..1) während `zoom`, 1 während `morph`, 0 während `hold`
  const cameraEased = $derived.by(() => {
    if (phase === "hold") return 0;
    if (phase === "zoom") return easeZoomCamera(zoomProgress);
    if (phase === "morph" || phase === "showcase") return 1;
    return 0;
  });

  // 16:9 -> 2:3 Rahmenkontur erst im letzten Drittel der Kamerafahrt (65 % -> 100 %)
  const cropProgress = $derived.by(() => {
    if (phase === "hold") return 0;
    if (phase === "zoom") return smoothstep(clamp((zoomProgress - 0.65) / 0.35, 0, 1));
    if (phase === "morph" || phase === "showcase") return 1;
    return 0;
  });

  // Phase 4A: Farb- & Licht-Transformation des herangezoomten Fotos (0 % -> 75 %)
  const photoWarmP = $derived(
    phase === "morph" ? smoothstep(clamp(morphProgress / 0.75, 0, 1)) : 0,
  );
  const photoOpacity = $derived.by(() => {
    if (phase === "showcase") return 0;
    if (phase !== "morph") return 1;
    if (prefersReducedMotion()) return 1 - morphProgress;
    return 1 - smoothstep(clamp((morphProgress - 0.56) / 0.36, 0, 1));
  });

  // Phase 4B: Radialer organischer Morph-Reveal der Karte (15 % -> 90 %, sanfte S-Kurve)
  const cardRevealP = $derived.by(() => {
    if (phase === "showcase") return 1;
    if (phase !== "morph") return 0;
    if (prefersReducedMotion()) return morphProgress;
    return smoothstep(clamp((morphProgress - 0.15) / 0.75, 0, 1));
  });

  // Phase 4C: Diagonale Foil-Kristallisation & Abschlussglanz (70 % -> 100 %)
  const foilSheenP = $derived(
    phase === "morph" && !prefersReducedMotion()
      ? clamp((morphProgress - 0.7) / 0.3, 0, 1)
      : 0,
  );

  // Clip-Path für den Video-Container (16:9 -> 2:3 Karten-Silhouette, 100 % GPU-kompositiert)
  const cinemaClipStyle = $derived.by(() => {
    if (!isChoreographedVideo || !geo) return "";
    const top = lerp(geo.vTop, geo.cTop, cropProgress);
    const right = lerp(geo.vRight, geo.cRight, cropProgress);
    const bottom = lerp(geo.vBottom, geo.cBottom, cropProgress);
    const left = lerp(geo.vLeft, geo.cLeft, cropProgress);
    const radius = lerp(6, 18, cropProgress);
    const clip = `inset(${top.toFixed(1)}px ${right.toFixed(1)}px ${bottom.toFixed(1)}px ${left.toFixed(1)}px round ${radius.toFixed(1)}px)`;
    return `clip-path: ${clip}; -webkit-clip-path: ${clip}; opacity: ${photoOpacity.toFixed(4)};`;
  });

  // Video-Transform & Gold-Auflösungsfilter
  const choreographedVideoStyle = $derived.by(() => {
    if (!isChoreographedVideo || !geo) return "";
    const scale = lerp(1, geo.zoomScale, cameraEased);
    const tx = geo.finalTx * cameraEased;
    const ty = geo.finalTy * cameraEased;

    const parts = [
      `left: ${geo.vLeft.toFixed(1)}px`,
      `top: ${geo.vTop.toFixed(1)}px`,
      `width: ${geo.vW.toFixed(1)}px`,
      `height: ${geo.vH.toFixed(1)}px`,
      `transform: translate3d(${tx.toFixed(2)}px, ${ty.toFixed(2)}px, 0) scale(${scale.toFixed(4)})`,
    ];

    if (phase === "morph" && photoWarmP > 0.001 && !prefersReducedMotion()) {
      const sepia = (0.58 * photoWarmP).toFixed(3);
      const saturate = (1 + 0.5 * photoWarmP).toFixed(3);
      const contrast = (1 + 0.2 * photoWarmP).toFixed(3);
      const brightness = (1 + 0.18 * photoWarmP).toFixed(3);
      const blur = (2.4 * photoWarmP).toFixed(2);
      parts.push(
        `filter: sepia(${sepia}) saturate(${saturate}) contrast(${contrast}) brightness(${brightness}) blur(${blur}px)`,
      );
    }

    return parts.join("; ");
  });

  // Dezenter goldener Spotlight-Schimmer in `hold` rund um Maradona [0.498, 0.378]
  const holdSpotlightStyle = $derived.by(() => {
    if (!geo || (phase !== "hold" && phase !== "zoom")) return "";
    const intensity =
      phase === "hold"
        ? smoothstep(holdProgress) * 0.72
        : (1 - cropProgress) * 0.55;
    const fx = geo.vLeft + (geo.focusXPercent / 100) * geo.vW;
    const fy = geo.vTop + (geo.focusYPercent / 100) * geo.vH;
    return [
      `opacity: ${intensity.toFixed(3)}`,
      `background: radial-gradient(circle at ${fx.toFixed(1)}px ${fy.toFixed(1)}px, rgba(254, 240, 138, 0.24) 0%, rgba(245, 185, 50, 0.10) 18%, rgba(4, 4, 6, 0.0) 42%, rgba(4, 4, 6, 0.52) 100%)`,
    ].join("; ");
  });

  // 16:9 Cinema-Rahmen (blendet aus, sobald die 2:3-Kartenkontur übernimmt)
  const cinemaBorderOverlayStyle = $derived.by(() => {
    if (!geo || !isChoreographedVideo) return "";
    const op = Math.max(0, 1 - cropProgress * 1.4);
    if (op <= 0.005) return "opacity: 0;";
    return [
      `left: ${geo.vLeft.toFixed(1)}px`,
      `top: ${geo.vTop.toFixed(1)}px`,
      `width: ${geo.vW.toFixed(1)}px`,
      `height: ${geo.vH.toFixed(1)}px`,
      `opacity: ${op.toFixed(3)}`,
    ].join("; ");
  });

  // 2:3 Gold-Rahmenkontur der Karte (erscheint im letzten Drittel des Zooms, begleitet den Morph)
  const cardContourStyle = $derived.by(() => {
    if (!geo || (phase !== "zoom" && phase !== "morph")) return "";
    const op =
      phase === "zoom"
        ? cropProgress * 0.95
        : Math.max(0, 1 - smoothstep(clamp((morphProgress - 0.78) / 0.22, 0, 1)));
    if (op <= 0.005) return "opacity: 0;";
    const glowAlpha = phase === "morph" ? 0.55 + Math.sin(morphProgress * Math.PI) * 0.25 : 0.4 * cropProgress;
    return [
      `left: ${geo.cLeft.toFixed(1)}px`,
      `top: ${geo.cTop.toFixed(1)}px`,
      `width: ${geo.cW.toFixed(1)}px`,
      `height: ${geo.cH.toFixed(1)}px`,
      `opacity: ${op.toFixed(3)}`,
      `box-shadow: 0 0 52px rgba(250, 204, 21, ${glowAlpha.toFixed(3)}), inset 0 0 0 1.5px rgba(254, 240, 138, 0.85)`,
    ].join("; ");
  });

  // Phase 4B: Inline Radial-Mask, Filter & Micro-Scale auf der Ziel-Sammelkarte (WebView2 & Safari)
  const cardMorphStyle = $derived.by(() => {
    if (phase === "footage" || phase === "hold" || phase === "zoom") {
      return "opacity: 0; pointer-events: none;";
    }
    if (phase === "showcase") {
      return "opacity: 1; transform: scale(1);";
    }
    if (prefersReducedMotion()) {
      return `opacity: ${cardRevealP.toFixed(4)}; transform: scale(1);`;
    }
    if (cardRevealP <= 0.001) {
      return "opacity: 0; transform: scale(1.035); pointer-events: none;";
    }

    const filterFade = 1 - easeOutCubic(clamp((morphProgress - 0.15) / 0.75, 0, 1));
    const scale = 1 + 0.035 * filterFade;
    const parts = [
      `opacity: 1`,
      `transform: scale(${scale.toFixed(4)})`,
    ];

    if (filterFade > 0.005) {
      const bright = (1 + 0.38 * filterFade).toFixed(3);
      const blur = (2.5 * filterFade).toFixed(2);
      parts.push(`filter: brightness(${bright}) blur(${blur}px)`);
    }

    // Radiale weich gefederte Licht-Maske ab Maradona (50 % 45 %) nach außen
    if (morphProgress < 0.96) {
      const rInner = lerp(-24, 110, cardRevealP);
      const rOuter = rInner + 24;
      const maskVal = `radial-gradient(circle at 50% 45%, #000 ${rInner.toFixed(1)}%, transparent ${rOuter.toFixed(1)}%)`;
      parts.push(`mask-image: ${maskVal}`);
      parts.push(`-webkit-mask-image: ${maskVal}`);
    }

    return parts.join("; ");
  });

  // Goldener Energie-Ring / Morph-Saum genau an der radialen Übergangskante
  const morphEnergyRingStyle = $derived.by(() => {
    if (phase !== "morph" || prefersReducedMotion()) return "opacity: 0;";
    const ringEnv = Math.sin(clamp(cardRevealP, 0, 1) * Math.PI);
    const op = ringEnv * 0.95;
    if (op <= 0.01) return "opacity: 0;";
    const rCenter = lerp(-12, 122, cardRevealP);
    const r0 = Math.max(0, rCenter - 15);
    const r1 = Math.max(0, rCenter - 3);
    const r2 = Math.max(0, rCenter + 3);
    const r3 = Math.max(0, rCenter + 16);
    return [
      `opacity: ${op.toFixed(3)}`,
      `background: radial-gradient(circle at 50% 45%, transparent ${r0.toFixed(1)}%, rgba(255, 248, 214, 0.82) ${r1.toFixed(1)}%, rgba(250, 204, 21, 0.92) ${r2.toFixed(1)}%, transparent ${r3.toFixed(1)}%)`,
    ].join("; ");
  });

  // Goldener Strahlen-Glanz hinter Maradona während Morph (Phase 4A/B)
  const morphBackGlowStyle = $derived.by(() => {
    if (phase !== "morph" || prefersReducedMotion()) return "opacity: 0;";
    const op = Math.sin(clamp(morphProgress, 0, 1) * Math.PI) * 0.92;
    return `opacity: ${op.toFixed(3)};`;
  });

  // Diagonale Foil-Kristallisation (Phase 4C: 70 % -> 100 %)
  const foilSheenStyle = $derived.by(() => {
    if (phase !== "morph" || foilSheenP <= 0.001) return "opacity: 0;";
    const op = Math.sin(foilSheenP * Math.PI) * 0.92;
    const tx = lerp(-130, 130, foilSheenP);
    return `opacity: ${op.toFixed(3)}; transform: translate3d(${tx.toFixed(1)}%, 0, 0);`;
  });

  // Funkel-Partikel in Phase 4C
  const sparklesOpacity = $derived.by(() => {
    if (phase !== "morph" || prefersReducedMotion()) return 0;
    const rampIn = smoothstep(clamp((morphProgress - 0.66) / 0.2, 0, 1));
    const settleOut = 1 - smoothstep(clamp((morphProgress - 0.92) / 0.08, 0, 1)) * 0.45;
    return rampIn * settleOut;
  });

  const effectiveOriginRect = $derived<OriginRect | null>(
    originRect ?? request.originRect ?? null,
  );
  const shouldAnimateExpand = $derived(
    Boolean(effectiveOriginRect) && !prefersReducedMotion(),
  );
  const expandState = $derived.by<ExpandState>(() => {
    if (!shouldAnimateExpand || expandFinished) return "done";
    return expandStarted ? "expanding" : "from-origin";
  });

  function computeInitialExpandStyle(rect: OriginRect): string {
    if (typeof window === "undefined") return "";
    const vw = Math.max(1, window.innerWidth);
    const vh = Math.max(1, window.innerHeight);
    const originCx = rect.left + rect.width / 2;
    const originCy = rect.top + rect.height / 2;
    const dx = originCx - vw / 2;
    const dy = originCy - vh / 2;
    const sx = clamp(rect.width / vw, 0.1, 1);
    const sy = clamp(rect.height / vh, 0.06, 1);
    return [
      `transform: translate3d(${dx.toFixed(1)}px, ${dy.toFixed(1)}px, 0) scale(${sx.toFixed(4)}, ${sy.toFixed(4)})`,
      `border-radius: 16px`,
      `opacity: 0.78`,
      `box-shadow: 0 0 0 1px rgba(250, 204, 21, 0.65), 0 18px 48px rgba(0, 0, 0, 0.75)`,
    ].join("; ");
  }

  const expandShellStyle = $derived.by(() => {
    if (expandState === "from-origin" && effectiveOriginRect) {
      return computeInitialExpandStyle(effectiveOriginRect);
    }
    if (expandState === "expanding") {
      return "transform: translate3d(0, 0, 0) scale(1, 1); border-radius: 0px; opacity: 1; box-shadow: 0 0 0 0 rgba(250, 204, 21, 0), 0 0 0 rgba(0, 0, 0, 0);";
    }
    return "";
  });

  let sequenceInitialized = false;

  $effect(() => {
    if (sequenceInitialized) return;
    if (!stageEl || !expandShellEl) return;
    if (videoUrl && !videoEl) return;
    sequenceInitialized = true;

    if (videoEl) {
      videoEl.setAttribute("webkit-playsinline", "true");
    }

    // Video direkt im Klick-/Mount-Kontext starten, damit Ton-Autoplay erhalten bleibt
    startSequence(Boolean(request.userInitiated));

    if (shouldAnimateExpand) {
      void expandShellEl.getBoundingClientRect();
      expandRafId = requestAnimationFrame(() => {
        expandRafId = null;
        expandStarted = true;
        expandTimerId = setTimeout(() => {
          expandTimerId = null;
          expandFinished = true;
        }, EXPAND_DURATION_MS + 40);
      });
    } else {
      expandFinished = true;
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
    stopRaf();
    clearTimers();
    if (videoEl && !videoEl.paused) {
      videoEl.pause();
    }
  });
</script>

<Dialog
  open
  closeOnInteractOutside={false}
  closeOnEscape={true}
  onEscapeKeyDown={(e) => {
    if (phase !== "showcase") {
      e.preventDefault();
      enterShowcaseImmediate();
    }
  }}
  onOpenChange={(d) => {
    if (!d.open) {
      if (phase === "showcase") {
        onclose();
      } else {
        enterShowcaseImmediate();
      }
    }
  }}>
  <Portal>
    <Dialog.Positioner class="pointer-events-auto fixed inset-0 z-[100]">
      <Dialog.Content
        class="pointer-events-auto h-full w-full outline-none"
        aria-label="Sammelkarten-Enthüllung: {request.card.title}">
<div
  bind:this={stageEl}
  class="reveal-stage relative h-full w-full overflow-hidden text-nv-on-dark"
  class:reveal-centered-enter={!shouldAnimateExpand}
  data-testid="immersive-card-reveal"
  data-phase={phase}
  data-expand-state={expandState}
  data-has-origin-rect={effectiveOriginRect ? "true" : "false"}
  data-zoom-progress={zoomProgress.toFixed(3)}
  data-morph-progress={morphProgress.toFixed(3)}
  data-preview={request.isPreview ? "true" : "false"}
  data-user-initiated={runUserInitiated ? "true" : "false"}>
  <!-- Kino-Backdrop (blendet während Expand weich ein) -->
  <div
    class="reveal-backdrop pointer-events-none absolute inset-0 bg-[#040406]"
    class:is-dimmed={expandState === "from-origin"}
    aria-hidden="true"></div>

  <!-- Expand-Shell: vergrößert sich bei Klick auf Top-Right-Popup flüssig ins Vollbild -->
  <div
    bind:this={expandShellEl}
    class="reveal-expand-shell relative flex h-full w-full flex-col items-center justify-center overflow-hidden bg-[#040406]"
    class:is-expanding={expandState === "expanding"}
    style={expandShellStyle}>
  <!-- Warme goldene Bühnen-Aura -->
  <div
    class="reveal-aura pointer-events-none absolute inset-0"
    class:reveal-aura-strong={phase === "zoom" || phase === "morph"}
    aria-hidden="true"></div>

  <!-- Subtile Vignette -->
  <div
    class="pointer-events-none absolute inset-0 bg-[radial-gradient(circle_at_center,transparent_38%,rgba(0,0,0,0.88)_100%)]"
    aria-hidden="true"></div>

  <!-- Top-Bar: Badge oben links, Ton-Button & Überspringen oben rechts (in footage, hold, zoom, morph) -->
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
  {:else}
    <!-- Schließen-Button (X) oben rechts in der Showcase-Phase -->
    <button
      type="button"
      class="pointer-events-auto fixed top-[max(1rem,env(safe-area-inset-top))] right-4 z-30 flex size-10 cursor-pointer items-center justify-center rounded-[8px] border border-white/20 bg-black/65 text-nv-ash backdrop-blur-sm transition-colors hover:border-white/50 hover:bg-black/85 hover:text-white focus:outline-none focus-visible:ring-2 focus-visible:ring-amber-300 md:right-6"
      aria-label="Kartenansicht schließen"
      data-testid="reveal-top-close-btn"
      onclick={onclose}>
      <svg viewBox="0 0 16 16" class="size-4" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M3 3l10 10M13 3L3 13" stroke-linecap="square" />
      </svg>
    </button>
  {/if}

  <!-- PHASE 1–4a: Kino-Video + Standbild (hold) + Kamera-Zoom (zoom) + Gold-Auflösung (morph) -->
  {#if videoUrl}
    <div
      class="reveal-footage-layer absolute inset-0 z-15 flex items-center justify-center px-3 py-14 md:px-10"
      class:is-choreographed={isChoreographedVideo}
      class:is-showcase={phase === "showcase"}
      aria-hidden={phase === "showcase"}>
      <div
        bind:this={cinemaFrameEl}
        class="reveal-cinema-frame relative aspect-video w-full max-w-5xl overflow-hidden rounded-[6px] border border-amber-300/45 bg-black shadow-[0_0_70px_rgba(245,185,50,0.28)]"
        class:frame-choreographed={isChoreographedVideo}
        style={isChoreographedVideo ? cinemaClipStyle : undefined}>
        <!-- svelte-ignore a11y_media_has_caption -->
        <video
          bind:this={videoEl}
          src={videoUrl}
          class="reveal-video-el h-full w-full object-cover"
          class:video-choreographed={isChoreographedVideo}
          style={isChoreographedVideo ? choreographedVideoStyle : undefined}
          playsinline
          preload="auto"
          data-testid="reveal-video"
          onloadedmetadata={handleVideoLoadedMetadata}
          onended={handleVideoEnded}
          onerror={handleVideoError}></video>

        <!-- Kino-Vignette & feine Goldkante während Footage -->
        {#if phase === "footage"}
          <div
            class="pointer-events-none absolute inset-0 bg-[radial-gradient(ellipse_at_center,transparent_58%,rgba(0,0,0,0.68)_100%)]"
            aria-hidden="true"></div>
          <div
            class="pointer-events-none absolute inset-0 ring-1 ring-inset ring-amber-200/30"
            aria-hidden="true"></div>
        {/if}

        <!-- Phase 2 (hold): Dezenter goldener Spotlight-Schimmer rund um Maradona -->
        {#if (phase === "hold" || phase === "zoom") && geo}
          <div
            class="pointer-events-none absolute inset-0 z-10"
            style={holdSpotlightStyle}
            aria-hidden="true"></div>
        {/if}

        <!-- Getimte Kino-Untertitel unten zentriert (Satz-Cues aus card.flavor_text) -->
        {#if subtitleText}
          <div
            class="reveal-subtitle-wrap pointer-events-none absolute right-3 bottom-3 left-3 z-20 flex justify-center md:right-8 md:bottom-5 md:left-8"
            class:is-visible={phase === "footage" && subtitleVisible}
            data-testid="reveal-subtitle"
            data-subtitle-cue={activeCueIndex}>
            <p
              class="reveal-subtitle-pill max-w-[92%] rounded-[6px] border border-white/15 bg-black/74 px-4 py-2 text-center text-xs leading-snug font-medium text-white shadow-[0_6px_24px_rgba(0,0,0,0.68)] backdrop-blur-md sm:max-w-[84%] sm:px-5 sm:py-2.5 sm:text-sm md:text-[15px]">
              {displayedSubtitleText}
            </p>
          </div>
        {/if}
      </div>

      <!-- 16:9 Außenrahmen während hold & erstem Teil des Zooms -->
      {#if isChoreographedVideo && geo}
        <div
          class="pointer-events-none fixed z-16 rounded-[6px] border border-amber-300/45 shadow-[0_0_70px_rgba(245,185,50,0.28)]"
          style={cinemaBorderOverlayStyle}
          aria-hidden="true"></div>
      {/if}

      <!-- 2:3 Gold-Rahmenkontur der Karte (ab letztem Drittel des Zooms & während Morph) -->
      {#if (phase === "zoom" || phase === "morph") && geo}
        <div
          class="pointer-events-none fixed z-22 rounded-[18px]"
          style={cardContourStyle}
          aria-hidden="true"></div>
      {/if}
    </div>
  {/if}

  <!-- PHASE 4b & 5: Ziel-Sammelkarte (radialer organischer Morph -> Interaktiver 3D-Showcase) -->
  <div
    class="relative z-20 flex w-full max-w-md flex-col items-center justify-center px-4 py-6"
    class:pointer-events-none={phase !== "showcase"}>
    <div
      bind:this={cardRigEl}
      class="reveal-card-rig relative w-[min(68vw,280px)] sm:w-[min(44vw,300px)]">
      <!-- Goldener Strahlen-Glanz hinter Maradona während Morph -->
      {#if phase === "morph"}
        <div
          class="reveal-morph-backglow pointer-events-none absolute -inset-10 -z-10 rounded-full"
          style={morphBackGlowStyle}
          aria-hidden="true"></div>
      {/if}

      <!-- Funkelnde goldene Lichtpartikel in Phase 4C (Foil-Kristallisation) -->
      {#if phase === "morph" && sparklesOpacity > 0.01}
        <div
          class="pointer-events-none absolute -inset-12 z-30"
          style="opacity: {sparklesOpacity.toFixed(3)};"
          aria-hidden="true">
          {#each sparkles as sp, idx (idx)}
            <span
              class="reveal-sparkle"
              style="left: {sp.x}; top: {sp.y}; width: {sp.size}px; height: {sp.size}px; animation-delay: {sp.delay}; animation-duration: {sp.dur};"></span>
          {/each}
        </div>
      {/if}

      <!-- Ziel-Karte mit radialer Licht-Maske, Filter & Micro-Scale während Morph -->
      <div class="reveal-card-morph-shell relative" style={cardMorphStyle}>
        <TradingCard
          card={request.card}
          rarity={request.rarity}
          rarityLabel={request.rarityLabel}
          size="showcase"
          interactive={phase === "showcase"}
          foilBoost={phase === "morph"} />

        <!-- Phase 4C: Langsamer diagonaler Gold-Refractor-Schimmer über die kristallisierte Karte -->
        {#if phase === "morph" && foilSheenP > 0.001}
          <div class="pointer-events-none absolute inset-0 z-20 overflow-hidden rounded-[18px]" aria-hidden="true">
            <div class="reveal-foil-sheen h-full w-full" style={foilSheenStyle}></div>
          </div>
        {/if}
      </div>

      <!-- Phase 4B: Goldener Energie-Ring / Morph-Saum genau an der Übergangskante -->
      {#if phase === "morph"}
        <div
          class="reveal-morph-energy-ring pointer-events-none absolute inset-0 z-25 rounded-[18px]"
          style={morphEnergyRingStyle}
          aria-hidden="true"></div>
      {/if}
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
            {#if videoUrl}
              <button
                type="button"
                class="nv-btn-outline min-h-11 px-4 text-sm font-bold"
                data-testid="reveal-replay-btn"
                onclick={handleReplay}>
                Erneut abspielen
              </button>
            {/if}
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
  </div>
</div>
      </Dialog.Content>
    </Dialog.Positioner>
  </Portal>
</Dialog>

<style>
  .reveal-backdrop {
    opacity: 1;
    transition: opacity 420ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .reveal-backdrop.is-dimmed {
    opacity: 0;
  }

  .reveal-expand-shell {
    transform-origin: center center;
  }

  .reveal-expand-shell.is-expanding {
    will-change: transform, border-radius, opacity;
    transition:
      transform 460ms cubic-bezier(0.22, 1, 0.36, 1),
      border-radius 460ms cubic-bezier(0.22, 1, 0.36, 1),
      opacity 300ms ease-out,
      box-shadow 460ms ease-out;
  }

  .reveal-centered-enter {
    animation: reveal-calm-fade 220ms ease-out forwards;
  }

  @keyframes reveal-calm-fade {
    from {
      opacity: 0;
    }
    to {
      opacity: 1;
    }
  }

  .reveal-aura {
    background:
      radial-gradient(circle at 50% 48%, rgba(245, 190, 66, 0.2) 0%, rgba(190, 120, 20, 0.08) 32%, transparent 66%);
    opacity: 0.72;
    transition: opacity 700ms ease, transform 900ms ease;
  }

  .reveal-aura.reveal-aura-strong {
    opacity: 0.96;
    transform: scale(1.06);
  }

  /* Video-Ebene */
  .reveal-footage-layer {
    opacity: 1;
    pointer-events: auto;
    transition: opacity 320ms ease;
  }

  .reveal-footage-layer.is-choreographed {
    padding: 0;
    pointer-events: none;
  }

  .reveal-footage-layer.is-showcase {
    opacity: 0;
    pointer-events: none;
  }

  /* 16:9 Kino-Frame -> nahtlos GPU-geclippt auf 2:3 Karten-Silhouette */
  .reveal-cinema-frame {
    will-change: clip-path, opacity;
  }

  .reveal-cinema-frame.frame-choreographed {
    position: fixed;
    inset: 0;
    width: 100%;
    height: 100%;
    max-width: none;
    aspect-ratio: auto;
    border: none;
    border-radius: 0;
    background: transparent;
    box-shadow: none;
  }

  .reveal-video-el {
    will-change: transform, filter;
  }

  .reveal-video-el.video-choreographed {
    position: absolute;
    max-width: none;
    max-height: none;
    transform-origin: center center;
  }

  /* Kino-Untertitel (weicher ~300ms Crossfade zwischen Satz-Cues) */
  .reveal-subtitle-wrap {
    opacity: 0;
    transform: translateY(6px);
    transition:
      opacity 300ms cubic-bezier(0.22, 0.8, 0.25, 1),
      transform 300ms cubic-bezier(0.22, 0.8, 0.25, 1);
  }

  .reveal-subtitle-wrap.is-visible {
    opacity: 1;
    transform: translateY(0);
  }

  .reveal-subtitle-pill {
    text-wrap: balance;
    text-shadow: 0 1px 4px rgba(0, 0, 0, 0.92);
  }

  /* Ziel-Sammelkarte & Morph-Ebenen */
  .reveal-card-morph-shell {
    will-change: transform, opacity, filter, mask-image, -webkit-mask-image;
  }

  .reveal-morph-energy-ring {
    mix-blend-mode: screen;
    will-change: opacity, background;
  }

  .reveal-morph-backglow {
    background: radial-gradient(
      circle at 50% 45%,
      rgba(255, 246, 200, 0.62) 0%,
      rgba(250, 204, 21, 0.32) 34%,
      rgba(245, 158, 11, 0.08) 58%,
      transparent 76%
    );
    filter: blur(18px);
    will-change: opacity;
  }

  .reveal-foil-sheen {
    background: linear-gradient(
      118deg,
      transparent 20%,
      rgba(255, 248, 220, 0.26) 40%,
      rgba(255, 232, 138, 0.72) 50%,
      rgba(255, 248, 220, 0.24) 60%,
      transparent 80%
    );
    mix-blend-mode: screen;
    will-change: transform, opacity;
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
    .reveal-sparkle {
      animation: none !important;
      opacity: 0 !important;
    }
  }
</style>
