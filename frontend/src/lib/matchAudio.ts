// Leckfreier Web-Audio-3-Kanal-Live-Mixer für Stadion-Atmosphäre, Fangesänge & Effekte.
//
// Kanalarchitektur:
//   - Kanal 1 (Stadion-Grundbett): nahtloser Crossfade-Loop aus `default/match_crowd_*.m4a`
//   - Kanal 2 (Fangesänge): zufälliger Scheduler (~75 % Heim, ~25 % Gast leiser) mit Fade-in/-out
//   - Kanal 3 (Effekte & Hymnen): Pre-Match-Vereinshymne, Torhymne, Pfiffe, Jubel, Buh-Rufe, Tackles
//   - Auto-Ducking: Kanal 1 & 2 laufen gemeinsam über `duckGain`, das bei Toren/Karten sanft absenkt
//   - Master-`GainNode`: live gesteuert über `audioVolume` (0–100 %) & `audioMuted` (persistent in localStorage)

import { get, writable } from "svelte/store";
import type { MatchEvent } from "./api/types";
import {
  clubAnthemsInstalled,
  clubChantsInstalled,
  dlcRevision,
  getDefaultAudioPaths,
  loadDlcAudioBuffer,
  PACK_CLUB_ANTHEMS,
  PACK_CLUB_CHANTS,
  resolveClubAudioInfo,
  type DlcPackId,
} from "./dlc";
import { clampAudioVolume, loadSettings, saveSettings } from "./settings";

const initialSettings = loadSettings();

export const audioVolume = writable<number>(initialSettings.audioVolume);
export const audioMuted = writable<boolean>(initialSettings.audioMuted);
export const soundChantsEnabled = writable<boolean>(initialSettings.soundChantsEnabled);
export const soundAtmosphereEnabled = writable<boolean>(initialSettings.soundAtmosphereEnabled);
export const soundGoalAnthemsEnabled = writable<boolean>(initialSettings.soundGoalAnthemsEnabled);
export const preMatchAnthemPlaying = writable<boolean>(false);

let ctx: AudioContext | null = null;
let masterGain: GainNode | null = null;
let duckGain: GainNode | null = null;
let bedGain: GainNode | null = null;
let chantGain: GainNode | null = null;
let sfxGain: GainNode | null = null;

// Begrenzter LRU-Cache für dekodierte AudioBuffer
const MAX_BUFFER_CACHE = 24;
const bufferCache = new Map<string, AudioBuffer>();
const inflightDecodes = new Map<string, Promise<AudioBuffer | null>>();

dlcRevision.subscribe(() => {
  bufferCache.clear();
  inflightDecodes.clear();
});

interface ActiveVoice {
  source: AudioBufferSourceNode;
  gain: GainNode;
  stopTimer: ReturnType<typeof setTimeout> | null;
}

let preMatchVoice: ActiveVoice | null = null;
let goalAnthemVoice: ActiveVoice | null = null;
let activeBedVoices = new Set<ActiveVoice>();
let activeChantVoice: ActiveVoice | null = null;
let activeSfxVoices = new Set<ActiveVoice>();

let bedLoopTimer: ReturnType<typeof setTimeout> | null = null;
let chantSchedulerTimer: ReturnType<typeof setTimeout> | null = null;
let duckRestoreTimer: ReturnType<typeof setTimeout> | null = null;

let liveSessionId = 0;
let liveActive = false;
let liveHomeClub = "";
let liveAwayClub = "";
let lastChantPath = "";
let lastCrowdIndex = -1;

function getMasterGainValue(): number {
  if (get(audioMuted)) return 0;
  return clampAudioVolume(get(audioVolume)) / 100;
}

function applyMasterGain(immediate = false): void {
  if (!ctx || !masterGain) return;
  const now = ctx.currentTime;
  const target = getMasterGainValue();
  masterGain.gain.cancelScheduledValues(now);
  if (immediate) {
    masterGain.gain.setValueAtTime(target, now);
  } else {
    masterGain.gain.setTargetAtTime(target, now, 0.04);
  }
}

export function setAudioVolume(volume: number): void {
  const clamped = clampAudioVolume(volume);
  audioVolume.set(clamped);
  saveSettings({ audioVolume: clamped });
  applyMasterGain();
}

export function setAudioMuted(muted: boolean): void {
  audioMuted.set(muted);
  saveSettings({ audioMuted: muted });
  applyMasterGain();
}

export function toggleAudioMuted(): void {
  setAudioMuted(!get(audioMuted));
}

export function syncAudioSettingsFromStorage(): void {
  const s = loadSettings();
  audioVolume.set(s.audioVolume);
  audioMuted.set(s.audioMuted);
  soundChantsEnabled.set(s.soundChantsEnabled);
  soundAtmosphereEnabled.set(s.soundAtmosphereEnabled);
  soundGoalAnthemsEnabled.set(s.soundGoalAnthemsEnabled);
  applyMasterGain(true);
}

export function setSoundChantsEnabled(enabled: boolean): void {
  soundChantsEnabled.set(enabled);
  saveSettings({ soundChantsEnabled: enabled });
  if (ctx && chantGain) {
    chantGain.gain.setTargetAtTime(enabled ? 0.58 : 0, ctx.currentTime, 0.04);
  }
  if (!enabled) {
    if (chantSchedulerTimer !== null) {
      clearTimeout(chantSchedulerTimer);
      chantSchedulerTimer = null;
    }
    if (activeChantVoice) {
      stopVoice(activeChantVoice, 0.25);
      activeChantVoice = null;
    }
  } else if (liveActive && get(clubChantsInstalled) && !activeChantVoice && !chantSchedulerTimer) {
    scheduleNextChant(liveSessionId, 800);
  }
}

export function setSoundAtmosphereEnabled(enabled: boolean): void {
  soundAtmosphereEnabled.set(enabled);
  saveSettings({ soundAtmosphereEnabled: enabled });
  if (ctx && bedGain) {
    bedGain.gain.setTargetAtTime(enabled ? 0.28 : 0, ctx.currentTime, 0.04);
  }
  if (!enabled) {
    if (bedLoopTimer !== null) {
      clearTimeout(bedLoopTimer);
      bedLoopTimer = null;
    }
    for (const voice of activeBedVoices) {
      stopVoice(voice, 0.25);
    }
    activeBedVoices.clear();
    for (const voice of activeSfxVoices) {
      stopVoice(voice, 0.2);
    }
    activeSfxVoices.clear();
  } else if (liveActive && activeBedVoices.size === 0 && !bedLoopTimer) {
    void scheduleCrowdBedLoop(liveSessionId);
  }
}

export function setSoundGoalAnthemsEnabled(enabled: boolean): void {
  soundGoalAnthemsEnabled.set(enabled);
  saveSettings({ soundGoalAnthemsEnabled: enabled });
  if (!enabled) {
    if (goalAnthemVoice) {
      stopVoice(goalAnthemVoice, 0.25);
      goalAnthemVoice = null;
    }
    stopPreMatchAnthem(0.25);
  }
}

function ensureAudioGraph(): AudioContext | null {
  if (typeof window === "undefined") return null;
  if (!ctx) {
    const AudioCtx =
      window.AudioContext ??
      (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return null;
    try {
      ctx = new AudioCtx();
      masterGain = ctx.createGain();
      masterGain.gain.setValueAtTime(getMasterGainValue(), ctx.currentTime);
      masterGain.connect(ctx.destination);

      duckGain = ctx.createGain();
      duckGain.gain.setValueAtTime(1.0, ctx.currentTime);
      duckGain.connect(masterGain);

      bedGain = ctx.createGain();
      bedGain.gain.setValueAtTime(get(soundAtmosphereEnabled) ? 0.28 : 0, ctx.currentTime);
      bedGain.connect(duckGain);

      chantGain = ctx.createGain();
      chantGain.gain.setValueAtTime(get(soundChantsEnabled) ? 0.58 : 0, ctx.currentTime);
      chantGain.connect(duckGain);

      sfxGain = ctx.createGain();
      sfxGain.gain.setValueAtTime(0.95, ctx.currentTime);
      sfxGain.connect(masterGain);
    } catch {
      ctx = null;
      return null;
    }
  }
  return ctx;
}

/**
 * Synchron im Click-Handler (z. B. `Anpfiff` oder `Vereinshymne`) aufrufen,
 * damit iPadOS Safari & Desktop-Browser den AudioContext sofort entsperren.
 */
export function unlockAudio(): void {
  const audioCtx = ensureAudioGraph();
  if (!audioCtx) return;
  if (audioCtx.state === "suspended") {
    void audioCtx.resume().catch(() => {});
  }
  applyMasterGain(true);
}

function resolveDefaultPackId(): DlcPackId | null {
  if (get(clubAnthemsInstalled)) return PACK_CLUB_ANTHEMS;
  if (get(clubChantsInstalled)) return PACK_CLUB_CHANTS;
  return null;
}

function pickRandom<T>(items: T[], avoid?: T): T | null {
  if (items.length === 0) return null;
  if (items.length === 1) return items[0];
  const filtered = avoid !== undefined ? items.filter((x) => x !== avoid) : items;
  const pool = filtered.length > 0 ? filtered : items;
  return pool[Math.floor(Math.random() * pool.length)];
}

async function decodeDlcAudio(packId: DlcPackId, relPath: string): Promise<AudioBuffer | null> {
  const audioCtx = ensureAudioGraph();
  if (!audioCtx) return null;

  const key = `${packId}/${relPath}`;
  const cached = bufferCache.get(key);
  if (cached) {
    // LRU auffrischen
    bufferCache.delete(key);
    bufferCache.set(key, cached);
    return cached;
  }

  const inflight = inflightDecodes.get(key);
  if (inflight) return inflight;

  const task = (async () => {
    try {
      const raw = await loadDlcAudioBuffer(packId, relPath);
      if (!raw || raw.byteLength === 0) return null;
      const decoded = await audioCtx.decodeAudioData(raw.slice(0));
      if (bufferCache.size >= MAX_BUFFER_CACHE) {
        const oldestKey = bufferCache.keys().next().value;
        if (oldestKey) bufferCache.delete(oldestKey);
      }
      bufferCache.set(key, decoded);
      return decoded;
    } catch {
      return null;
    } finally {
      inflightDecodes.delete(key);
    }
  })();

  inflightDecodes.set(key, task);
  return task;
}

function stopVoice(voice: ActiveVoice | null, fadeSeconds = 0.25): void {
  if (!voice) return;
  if (voice.stopTimer !== null) {
    clearTimeout(voice.stopTimer);
    voice.stopTimer = null;
  }
  const audioCtx = ctx;
  if (!audioCtx) {
    try {
      voice.source.stop();
      voice.source.disconnect();
      voice.gain.disconnect();
    } catch {
      // bereits beendet
    }
    return;
  }
  const now = audioCtx.currentTime;
  try {
    voice.gain.gain.cancelScheduledValues(now);
    const current = Math.max(0.0001, voice.gain.gain.value);
    voice.gain.gain.setValueAtTime(current, now);
    if (fadeSeconds > 0.01) {
      voice.gain.gain.linearRampToValueAtTime(0, now + fadeSeconds);
      voice.source.stop(now + fadeSeconds + 0.05);
    } else {
      voice.gain.gain.setValueAtTime(0, now);
      voice.source.stop(now);
    }
  } catch {
    // bereits beendet
  }
}

function duckBedAndChants(duckLevel: number, holdSeconds: number): void {
  if (!ctx || !duckGain) return;
  if (duckRestoreTimer !== null) {
    clearTimeout(duckRestoreTimer);
    duckRestoreTimer = null;
  }
  const now = ctx.currentTime;
  duckGain.gain.cancelScheduledValues(now);
  duckGain.gain.setValueAtTime(duckGain.gain.value, now);
  duckGain.gain.linearRampToValueAtTime(duckLevel, now + 0.22);

  duckRestoreTimer = setTimeout(() => {
    duckRestoreTimer = null;
    if (!ctx || !duckGain) return;
    const t = ctx.currentTime;
    duckGain.gain.cancelScheduledValues(t);
    duckGain.gain.setValueAtTime(duckGain.gain.value, t);
    duckGain.gain.linearRampToValueAtTime(1.0, t + 1.2);
  }, Math.max(250, Math.round(holdSeconds * 1000)));
}

function startBufferOnChannel(
  buffer: AudioBuffer,
  channel: GainNode,
  opts: {
    gain?: number;
    fadeIn?: number;
    fadeOut?: number;
    maxDuration?: number;
    delay?: number;
    onEnded?: (voice: ActiveVoice) => void;
  } = {},
): ActiveVoice | null {
  if (!ctx) return null;
  const source = ctx.createBufferSource();
  source.buffer = buffer;
  const gain = ctx.createGain();
  source.connect(gain);
  gain.connect(channel);

  const targetGain = opts.gain ?? 1.0;
  const fadeIn = Math.max(0, opts.fadeIn ?? 0);
  const fadeOut = Math.max(0, opts.fadeOut ?? 0);
  const delay = Math.max(0, opts.delay ?? 0);
  const startAt = ctx.currentTime + delay;
  const playDuration =
    opts.maxDuration !== undefined ? Math.min(buffer.duration, opts.maxDuration) : buffer.duration;

  if (fadeIn > 0.01) {
    gain.gain.setValueAtTime(0.0001, startAt);
    gain.gain.linearRampToValueAtTime(targetGain, startAt + Math.min(fadeIn, playDuration * 0.4));
  } else {
    gain.gain.setValueAtTime(targetGain, startAt);
  }

  if (fadeOut > 0.01 && playDuration > fadeOut) {
    const fadeStart = startAt + playDuration - fadeOut;
    gain.gain.setValueAtTime(targetGain, fadeStart);
    gain.gain.linearRampToValueAtTime(0.0001, startAt + playDuration);
  }

  const voice: ActiveVoice = { source, gain, stopTimer: null };

  source.onended = () => {
    if (voice.stopTimer !== null) {
      clearTimeout(voice.stopTimer);
      voice.stopTimer = null;
    }
    try {
      source.disconnect();
      gain.disconnect();
    } catch {
      // ignore
    }
    opts.onEnded?.(voice);
  };

  source.start(startAt);
  if (opts.maxDuration !== undefined && opts.maxDuration < buffer.duration) {
    source.stop(startAt + playDuration + 0.04);
  }

  return voice;
}

async function playDefaultCategory(
  category: string,
  opts: {
    gain?: number;
    fadeIn?: number;
    fadeOut?: number;
    maxDuration?: number;
    delay?: number;
    ignoreAtmosphereToggle?: boolean;
  } = {},
): Promise<boolean> {
  if (!opts.ignoreAtmosphereToggle && !get(soundAtmosphereEnabled)) return false;
  const packId = resolveDefaultPackId();
  if (!packId) return false;
  const paths = getDefaultAudioPaths(category);
  const relPath = pickRandom(paths);
  if (!relPath) return false;
  const buffer = await decodeDlcAudio(packId, relPath);
  if (!buffer || !sfxGain) return false;

  const voice = startBufferOnChannel(buffer, sfxGain, {
    ...opts,
    onEnded: (v) => activeSfxVoices.delete(v),
  });
  if (voice) {
    activeSfxVoices.add(voice);
    return true;
  }
  return false;
}

// ---------------------------------------------------------------------------
// Pre-Match Vereinshymne (Spieltag-Tab vor Anpfiff)
// ---------------------------------------------------------------------------

export function stopPreMatchAnthem(fadeSeconds = 0.8): void {
  if (preMatchVoice) {
    const v = preMatchVoice;
    preMatchVoice = null;
    stopVoice(v, fadeSeconds);
  }
  preMatchAnthemPlaying.set(false);
}

export async function togglePreMatchAnthem(homeClubName: string): Promise<void> {
  unlockAudio();
  if (preMatchVoice) {
    stopPreMatchAnthem(0.5);
    return;
  }
  if (!get(soundGoalAnthemsEnabled)) return;
  if (!get(clubAnthemsInstalled)) return;
  const info = resolveClubAudioInfo(homeClubName);
  if (!info?.hymne) return;

  preMatchAnthemPlaying.set(true);
  const buffer = await decodeDlcAudio(PACK_CLUB_ANTHEMS, info.hymne);
  // Falls Benutzer während des Ladens gestoppt hat
  if (!get(preMatchAnthemPlaying)) return;
  if (!buffer || !sfxGain) {
    preMatchAnthemPlaying.set(false);
    return;
  }

  const voice = startBufferOnChannel(buffer, sfxGain, {
    gain: 0.9,
    fadeIn: 0.6,
    fadeOut: 1.5,
    onEnded: (v) => {
      if (preMatchVoice === v) {
        preMatchVoice = null;
        preMatchAnthemPlaying.set(false);
      }
    },
  });
  if (voice) {
    preMatchVoice = voice;
  } else {
    preMatchAnthemPlaying.set(false);
  }
}

// ---------------------------------------------------------------------------
// Kanal 1: Stadion-Grundbett (nahtloser Crossfade-Loop)
// ---------------------------------------------------------------------------

async function scheduleCrowdBedLoop(sessionId: number): Promise<void> {
  if (!liveActive || sessionId !== liveSessionId) return;
  if (!get(soundAtmosphereEnabled)) return;
  const packId = resolveDefaultPackId();
  if (!packId) return;
  const crowdPaths = getDefaultAudioPaths("crowd");
  if (crowdPaths.length === 0) return;

  // Bevorzuge den längeren Track, wechsle bei mehreren Tracks sanft ab
  lastCrowdIndex = (lastCrowdIndex + 1) % crowdPaths.length;
  const relPath = crowdPaths[crowdPaths.length - 1 - lastCrowdIndex] ?? crowdPaths[0];
  const buffer = await decodeDlcAudio(packId, relPath);
  if (!buffer || !liveActive || sessionId !== liveSessionId || !bedGain) return;

  const crossfade = Math.min(2.5, buffer.duration * 0.2);
  const voice = startBufferOnChannel(buffer, bedGain, {
    gain: 1.0,
    fadeIn: crossfade,
    fadeOut: crossfade,
    onEnded: (v) => activeBedVoices.delete(v),
  });
  if (voice) {
    activeBedVoices.add(voice);
  }

  const nextDelayMs = Math.max(1500, Math.round((buffer.duration - crossfade) * 1000));
  bedLoopTimer = setTimeout(() => {
    bedLoopTimer = null;
    void scheduleCrowdBedLoop(sessionId);
  }, nextDelayMs);
}

// ---------------------------------------------------------------------------
// Kanal 2: Fangesänge-Scheduler (~75 % Heimteam, ~25 % Gastteam)
// ---------------------------------------------------------------------------

function scheduleNextChant(sessionId: number, delayMs: number): void {
  if (!liveActive || sessionId !== liveSessionId) return;
  if (chantSchedulerTimer !== null) {
    clearTimeout(chantSchedulerTimer);
  }
  chantSchedulerTimer = setTimeout(() => {
    chantSchedulerTimer = null;
    void playScheduledChant(sessionId);
  }, delayMs);
}

async function playScheduledChant(sessionId: number): Promise<void> {
  if (!liveActive || sessionId !== liveSessionId) return;
  if (!get(soundChantsEnabled)) return;
  if (!get(clubChantsInstalled)) return;

  const homeChants = resolveClubAudioInfo(liveHomeClub)?.chants ?? [];
  const awayChants = resolveClubAudioInfo(liveAwayClub)?.chants ?? [];
  if (homeChants.length === 0 && awayChants.length === 0) return;

  let isHome = true;
  if (homeChants.length > 0 && awayChants.length > 0) {
    isHome = Math.random() < 0.75;
  } else {
    isHome = homeChants.length > 0;
  }

  const pool = isHome ? homeChants : awayChants;
  const relPath = pickRandom(pool, lastChantPath);
  if (!relPath) return;
  lastChantPath = relPath;

  const buffer = await decodeDlcAudio(PACK_CLUB_CHANTS, relPath);
  if (!buffer || !liveActive || sessionId !== liveSessionId || !chantGain) {
    if (liveActive && sessionId === liveSessionId) {
      scheduleNextChant(sessionId, 3000);
    }
    return;
  }

  if (activeChantVoice) {
    stopVoice(activeChantVoice, 0.5);
    activeChantVoice = null;
  }

  const maxChantSec = Math.min(buffer.duration, 24);
  const voice = startBufferOnChannel(buffer, chantGain, {
    gain: isHome ? 1.0 : 0.65,
    fadeIn: 1.0,
    fadeOut: 1.4,
    maxDuration: maxChantSec,
    onEnded: (v) => {
      if (activeChantVoice === v) {
        activeChantVoice = null;
      }
      if (liveActive && sessionId === liveSessionId) {
        const pauseMs = 2500 + Math.floor(Math.random() * 3500);
        scheduleNextChant(sessionId, pauseMs);
      }
    },
  });
  if (voice) {
    activeChantVoice = voice;
  }
}

// ---------------------------------------------------------------------------
// Live-Match Lifecycle: Anpfiff, Ereignisse, Abpfiff
// ---------------------------------------------------------------------------

export function startLiveMatchAudio(homeClubName: string, awayClubName: string): void {
  unlockAudio();
  stopPreMatchAnthem(0.8);

  // Eventuelle alte Session sauber beenden
  stopLiveMatchAudio(false);

  if (!resolveDefaultPackId()) return;

  liveSessionId += 1;
  const sessionId = liveSessionId;
  liveActive = true;
  liveHomeClub = homeClubName;
  liveAwayClub = awayClubName;
  lastChantPath = "";

  // Anpfiff-Pfiff auf Kanal 3 (Stimmung)
  if (get(soundAtmosphereEnabled)) {
    void playDefaultCategory("kickoff", { gain: 1.0 });
    // Kanal 1: Stadion-Grundbett starten
    void scheduleCrowdBedLoop(sessionId);
  }

  // Kanal 2: Fangesänge-Scheduler mit kurzer natürlicher Verzögerung nach Anpfiff
  if (get(soundChantsEnabled) && get(clubChantsInstalled)) {
    scheduleNextChant(sessionId, 2200);
  }
}

async function playHomeGoalAnthem(homeClubName: string): Promise<void> {
  // Laufende vorherige Torhymne sanft ausblenden (kein Überlappungs-Brei)
  if (goalAnthemVoice) {
    stopVoice(goalAnthemVoice, 0.35);
    goalAnthemVoice = null;
  }

  const anthemsAllowed = get(soundGoalAnthemsEnabled);
  const hasAnthems = get(clubAnthemsInstalled);
  const torPath = anthemsAllowed && hasAnthems ? resolveClubAudioInfo(homeClubName)?.tor : undefined;

  if (torPath) {
    duckBedAndChants(0.2, 20);
    // Kurzer Torjubel als Layer beim Einschlag (nur wenn Stimmung aktiv)
    if (get(soundAtmosphereEnabled)) {
      void playDefaultCategory("cheer", {
        gain: 0.45,
        fadeIn: 0.15,
        fadeOut: 2.0,
        maxDuration: 7.5,
      });
    }

    const buffer = await decodeDlcAudio(PACK_CLUB_ANTHEMS, torPath);
    if (!buffer || !sfxGain || !liveActive || !get(soundGoalAnthemsEnabled)) return;

    const maxDur = Math.min(buffer.duration, 22);
    duckBedAndChants(0.2, Math.max(4, maxDur - 1.5));
    const voice = startBufferOnChannel(buffer, sfxGain, {
      gain: 0.95,
      fadeIn: 0.15,
      fadeOut: 2.0,
      maxDuration: maxDur,
      onEnded: (v) => {
        if (goalAnthemVoice === v) {
          goalAnthemVoice = null;
        }
      },
    });
    if (voice) {
      goalAnthemVoice = voice;
    }
  } else if (get(soundAtmosphereEnabled)) {
    // Fallback wenn Torhymnen aus oder kein Klub-Tor-Song existiert (nur wenn Stimmung aktiv)
    duckBedAndChants(0.3, 8);
    void playDefaultCategory("cheer", {
      gain: 0.9,
      fadeIn: 0.1,
      fadeOut: 2.0,
      maxDuration: 10,
    });
  }
}

export function playLiveMatchEvent(
  event: MatchEvent,
  homeId: number,
  homeClubName: string,
  _awayClubName: string,
): void {
  if (!resolveDefaultPackId()) return;
  unlockAudio();

  const isHomeClubEvent = event.club_id === homeId;

  switch (event.type) {
    case "goal": {
      const isHomeGoal = isHomeClubEvent !== Boolean(event.own_goal);
      if (isHomeGoal) {
        void playHomeGoalAnthem(homeClubName);
      } else {
        if (goalAnthemVoice) {
          stopVoice(goalAnthemVoice, 0.35);
          goalAnthemVoice = null;
        }
        duckBedAndChants(0.35, 5.5);
        void playDefaultCategory("boo", {
          gain: 0.7,
          fadeIn: 0.25,
          fadeOut: 1.8,
          maxDuration: 6.5,
        });
      }
      break;
    }
    case "yellow_card": {
      duckBedAndChants(0.55, 3.0);
      void playDefaultCategory("tackle", { gain: 0.55 });
      void playDefaultCategory("whistle", { gain: 0.95, delay: 0.15 });
      if (isHomeClubEvent) {
        void playDefaultCategory("boo", {
          gain: 0.45,
          fadeIn: 0.2,
          fadeOut: 1.2,
          maxDuration: 4.0,
          delay: 0.5,
        });
      }
      break;
    }
    case "red_card": {
      duckBedAndChants(0.3, 6.0);
      void playDefaultCategory("collision", { gain: 0.65 });
      void playDefaultCategory("whistle", { gain: 1.0, delay: 0.12 });
      void playDefaultCategory("boo", {
        gain: 0.8,
        fadeIn: 0.25,
        fadeOut: 1.8,
        maxDuration: 7.0,
        delay: 0.45,
      });
      break;
    }
    case "penalty_missed": {
      duckBedAndChants(0.35, 5.5);
      void playDefaultCategory("penalty_whistle", { gain: 0.95 });
      void playDefaultCategory("near_miss", {
        gain: 0.8,
        fadeIn: 0.1,
        fadeOut: 1.5,
        maxDuration: 5.5,
        delay: 0.25,
      });
      if (isHomeClubEvent) {
        void playDefaultCategory("boo", {
          gain: 0.55,
          fadeIn: 0.3,
          fadeOut: 1.5,
          maxDuration: 5.0,
          delay: 1.2,
        });
      } else {
        void playDefaultCategory("cheer", {
          gain: 0.7,
          fadeIn: 0.2,
          fadeOut: 1.5,
          maxDuration: 5.5,
          delay: 0.9,
        });
      }
      break;
    }
    case "injury": {
      duckBedAndChants(0.55, 3.5);
      void playDefaultCategory("injury", { gain: 0.75 });
      void playDefaultCategory("whistle", { gain: 0.9, delay: 0.25 });
      if (isHomeClubEvent) {
        void playDefaultCategory("boo", {
          gain: 0.4,
          fadeIn: 0.25,
          fadeOut: 1.2,
          maxDuration: 4.0,
          delay: 0.7,
        });
      }
      break;
    }
    case "substitution": {
      void playDefaultCategory("cheer", {
        gain: 0.35,
        fadeIn: 0.4,
        fadeOut: 1.2,
        maxDuration: 3.5,
      });
      break;
    }
  }
}

export function stopLiveMatchAudio(playFulltimeWhistle = false): void {
  liveActive = false;
  liveSessionId += 1;

  if (bedLoopTimer !== null) {
    clearTimeout(bedLoopTimer);
    bedLoopTimer = null;
  }
  if (chantSchedulerTimer !== null) {
    clearTimeout(chantSchedulerTimer);
    chantSchedulerTimer = null;
  }
  if (duckRestoreTimer !== null) {
    clearTimeout(duckRestoreTimer);
    duckRestoreTimer = null;
  }

  for (const voice of activeBedVoices) {
    stopVoice(voice, 0.6);
  }
  activeBedVoices.clear();

  if (activeChantVoice) {
    stopVoice(activeChantVoice, 0.5);
    activeChantVoice = null;
  }

  if (goalAnthemVoice) {
    stopVoice(goalAnthemVoice, 0.5);
    goalAnthemVoice = null;
  }

  for (const voice of activeSfxVoices) {
    stopVoice(voice, 0.25);
  }
  activeSfxVoices.clear();

  if (ctx && duckGain) {
    const now = ctx.currentTime;
    duckGain.gain.cancelScheduledValues(now);
    duckGain.gain.setValueAtTime(1.0, now);
  }

  if (playFulltimeWhistle && resolveDefaultPackId()) {
    void playDefaultCategory("fulltime", { gain: 1.0 });
  }
}

/** Spielt einen kurzen Test-Pfiff (für den Audio-Test-Button in den Einstellungen). */
export async function playTestSound(): Promise<boolean> {
  unlockAudio();
  return playDefaultCategory("kickoff", { gain: 0.95, ignoreAtmosphereToggle: true });
}
