import { getActiveUserSlug } from "./auth";

export const SETTINGS_STORAGE_KEY = "fussball_sim_settings";
export const DEFAULT_SIM_HALF_DURATION_SECONDS = 30;
export const MIN_SIM_HALF_DURATION_SECONDS = 15;
export const MAX_SIM_HALF_DURATION_SECONDS = 300;
export const DEFAULT_AUDIO_VOLUME = 80;

export interface AppSettings {
  /** Dauer einer simulierten Halbzeit in der Live-Konferenz (Sekunden, 15–300, Standard: 30). */
  simHalfDurationSeconds: number;
  /** Spiele mit frischem Live-Ereignis während der KI-Simulation nach oben verschieben (Standard: false). */
  simMoveEventMatchesToTop: boolean;
  /** Master-Lautstärke des Stadion-Audio-Mixers (0–100 %, Standard: 80). */
  audioVolume: number;
  /** Stadion-Audio stummgeschaltet (Standard: false). */
  audioMuted: boolean;
  /** Fangesänge während der Simulation aktiv (Standard: true). */
  soundChantsEnabled: boolean;
  /** Stadion-Stimmung / Crowd / Pfiffe / Buh-Rufe während der Simulation aktiv (Standard: true). */
  soundAtmosphereEnabled: boolean;
  /** Torhymnen & Vereinshymnen während der Simulation aktiv (Standard: true). */
  soundGoalAnthemsEnabled: boolean;
}

function resolveStorageKey(): string {
  const slug = getActiveUserSlug();
  return slug ? `${SETTINGS_STORAGE_KEY}:${slug}` : SETTINGS_STORAGE_KEY;
}

export function clampSimHalfDuration(value: unknown): number {
  const num = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(num)) return DEFAULT_SIM_HALF_DURATION_SECONDS;
  return Math.min(
    MAX_SIM_HALF_DURATION_SECONDS,
    Math.max(MIN_SIM_HALF_DURATION_SECONDS, Math.round(num)),
  );
}

export function clampAudioVolume(value: unknown): number {
  const num = typeof value === "number" ? value : Number(value);
  if (!Number.isFinite(num)) return DEFAULT_AUDIO_VOLUME;
  return Math.min(100, Math.max(0, Math.round(num)));
}

/**
 * Formatiert eine Halbzeitdauer in Sekunden menschenlesbar:
 * z. B. `15 Sek.`, `30 Sek.`, `1 Min. 30 Sek.`, `5 Min. 00 Sek.`.
 */
export function formatHalfDuration(seconds: number): string {
  const clamped = clampSimHalfDuration(seconds);
  if (clamped < 60) {
    return `${clamped} Sek.`;
  }
  const mins = Math.floor(clamped / 60);
  const secs = clamped % 60;
  return `${mins} Min. ${String(secs).padStart(2, "0")} Sek.`;
}

function defaultSettings(): AppSettings {
  return {
    simHalfDurationSeconds: DEFAULT_SIM_HALF_DURATION_SECONDS,
    simMoveEventMatchesToTop: false,
    audioVolume: DEFAULT_AUDIO_VOLUME,
    audioMuted: false,
    soundChantsEnabled: true,
    soundAtmosphereEnabled: true,
    soundGoalAnthemsEnabled: true,
  };
}

export function loadSettings(): AppSettings {
  const defaults = defaultSettings();
  try {
    if (typeof window === "undefined" || !window.localStorage) {
      return defaults;
    }
    const scopedKey = resolveStorageKey();
    const raw =
      window.localStorage.getItem(scopedKey) ??
      (scopedKey !== SETTINGS_STORAGE_KEY
        ? window.localStorage.getItem(SETTINGS_STORAGE_KEY)
        : null);
    if (!raw) {
      return defaults;
    }
    const parsed = JSON.parse(raw) as Partial<AppSettings> | null;
    return {
      simHalfDurationSeconds: clampSimHalfDuration(parsed?.simHalfDurationSeconds),
      simMoveEventMatchesToTop: Boolean(parsed?.simMoveEventMatchesToTop),
      audioVolume: clampAudioVolume(parsed?.audioVolume),
      audioMuted: Boolean(parsed?.audioMuted),
      soundChantsEnabled:
        parsed?.soundChantsEnabled !== undefined ? Boolean(parsed.soundChantsEnabled) : true,
      soundAtmosphereEnabled:
        parsed?.soundAtmosphereEnabled !== undefined
          ? Boolean(parsed.soundAtmosphereEnabled)
          : true,
      soundGoalAnthemsEnabled:
        parsed?.soundGoalAnthemsEnabled !== undefined
          ? Boolean(parsed.soundGoalAnthemsEnabled)
          : true,
    };
  } catch {
    return defaults;
  }
}

export function saveSettings(partial: Partial<AppSettings>): AppSettings {
  const current = loadSettings();
  const next: AppSettings = {
    simHalfDurationSeconds:
      partial.simHalfDurationSeconds !== undefined
        ? clampSimHalfDuration(partial.simHalfDurationSeconds)
        : current.simHalfDurationSeconds,
    simMoveEventMatchesToTop:
      partial.simMoveEventMatchesToTop !== undefined
        ? Boolean(partial.simMoveEventMatchesToTop)
        : current.simMoveEventMatchesToTop,
    audioVolume:
      partial.audioVolume !== undefined
        ? clampAudioVolume(partial.audioVolume)
        : current.audioVolume,
    audioMuted:
      partial.audioMuted !== undefined ? Boolean(partial.audioMuted) : current.audioMuted,
    soundChantsEnabled:
      partial.soundChantsEnabled !== undefined
        ? Boolean(partial.soundChantsEnabled)
        : current.soundChantsEnabled,
    soundAtmosphereEnabled:
      partial.soundAtmosphereEnabled !== undefined
        ? Boolean(partial.soundAtmosphereEnabled)
        : current.soundAtmosphereEnabled,
    soundGoalAnthemsEnabled:
      partial.soundGoalAnthemsEnabled !== undefined
        ? Boolean(partial.soundGoalAnthemsEnabled)
        : current.soundGoalAnthemsEnabled,
  };
  try {
    if (typeof window !== "undefined" && window.localStorage) {
      window.localStorage.setItem(resolveStorageKey(), JSON.stringify(next));
    }
  } catch {
    // localStorage kann im privaten Modus oder restriktiven WebViews blockiert sein.
  }
  return next;
}

export function getSimHalfDurationSeconds(): number {
  return loadSettings().simHalfDurationSeconds;
}

export function getSimMoveEventMatchesToTop(): boolean {
  return loadSettings().simMoveEventMatchesToTop;
}
