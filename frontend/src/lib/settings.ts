export const SETTINGS_STORAGE_KEY = "fussball_sim_settings";
export const DEFAULT_SIM_HALF_DURATION_SECONDS = 30;
export const MIN_SIM_HALF_DURATION_SECONDS = 1;
export const MAX_SIM_HALF_DURATION_SECONDS = 120;
export const DEFAULT_AUDIO_VOLUME = 80;

export interface AppSettings {
  /** Dauer einer simulierten Halbzeit in der Live-Konferenz (Sekunden, Standard: 30). */
  simHalfDurationSeconds: number;
  /** Master-Lautstärke des Stadion-Audio-Mixers (0–100 %, Standard: 80). */
  audioVolume: number;
  /** Stadion-Audio stummgeschaltet (Standard: false). */
  audioMuted: boolean;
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

export function loadSettings(): AppSettings {
  const defaults: AppSettings = {
    simHalfDurationSeconds: DEFAULT_SIM_HALF_DURATION_SECONDS,
    audioVolume: DEFAULT_AUDIO_VOLUME,
    audioMuted: false,
  };
  try {
    if (typeof window === "undefined" || !window.localStorage) {
      return defaults;
    }
    const raw = window.localStorage.getItem(SETTINGS_STORAGE_KEY);
    if (!raw) {
      return defaults;
    }
    const parsed = JSON.parse(raw) as Partial<AppSettings> | null;
    return {
      simHalfDurationSeconds: clampSimHalfDuration(parsed?.simHalfDurationSeconds),
      audioVolume: clampAudioVolume(parsed?.audioVolume),
      audioMuted: Boolean(parsed?.audioMuted),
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
    audioVolume:
      partial.audioVolume !== undefined
        ? clampAudioVolume(partial.audioVolume)
        : current.audioVolume,
    audioMuted:
      partial.audioMuted !== undefined ? Boolean(partial.audioMuted) : current.audioMuted,
  };
  try {
    if (typeof window !== "undefined" && window.localStorage) {
      window.localStorage.setItem(SETTINGS_STORAGE_KEY, JSON.stringify(next));
    }
  } catch {
    // localStorage kann im privaten Modus oder restriktiven WebViews blockiert sein.
  }
  return next;
}

export function getSimHalfDurationSeconds(): number {
  return loadSettings().simHalfDurationSeconds;
}
