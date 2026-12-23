// Einheitliche Spielstand-Persistenz: Tauri-Dateisystem (Desktop) oder IndexedDB (Browser/PWA).
// IndexedDB wird im Browser/iPad-PWA strikt pro angemeldetem Benutzer (`user:<slug>:`) getrennt.
import {
  api,
  type AchievementEvent,
  type AchievementRecordResult,
  type AchievementsOverview,
  type LoadedSave,
  type SaveMeta,
  type SaveSlotInfo,
  type TournamentView,
} from "./api";
import { isTauri, tauriInvoke } from "./api/transport";
import { getActiveUserSlug, registerLegacyIndexedDbMigrator } from "./auth";
import { formatDateTimeDMY } from "./format";

const DB_NAME = "fussball-saison-saves";
const DB_VERSION = 4;
const STORE_AUTOSAVE = "autosave";
const STORE_SLOTS = "slots";
const STORE_CUSTOM_DB = "custom_db";
const STORE_TOURNAMENT = "tournament_autosave";
const STORE_ACHIEVEMENTS = "achievements";
const LEGACY_AUTOSAVE_KEY = "current";
const LEGACY_CUSTOM_DB_KEY = "current";
const LEGACY_TOURNAMENT_KEY = "tournament_autosave";
const LEGACY_ACHIEVEMENTS_KEY = "profile";

interface StoredRecord {
  id: string;
  name: string;
  saved_at: string;
  meta: SaveMeta;
  size_bytes: number;
  json: string;
}

interface StoredCustomDbRecord {
  id: string;
  updated_at: string;
  json: string;
}

function requireActiveSlug(): string {
  const slug = getActiveUserSlug();
  if (!slug) {
    throw new Error("Nicht angemeldet. Bitte zuerst einloggen.");
  }
  return slug;
}

function userPrefix(slug: string): string {
  return `user:${slug}:`;
}

function scopedKey(slug: string, key: string): string {
  return `${userPrefix(slug)}${key}`;
}

let dbPromise: Promise<IDBDatabase> | null = null;

function openDb(): Promise<IDBDatabase> {
  if (typeof indexedDB === "undefined") {
    return Promise.reject(new Error("IndexedDB ist in diesem Browser nicht verfügbar."));
  }
  dbPromise ??= new Promise<IDBDatabase>((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(STORE_AUTOSAVE)) {
        db.createObjectStore(STORE_AUTOSAVE, { keyPath: "id" });
      }
      if (!db.objectStoreNames.contains(STORE_SLOTS)) {
        db.createObjectStore(STORE_SLOTS, { keyPath: "id" });
      }
      if (!db.objectStoreNames.contains(STORE_CUSTOM_DB)) {
        db.createObjectStore(STORE_CUSTOM_DB, { keyPath: "id" });
      }
      if (!db.objectStoreNames.contains(STORE_TOURNAMENT)) {
        db.createObjectStore(STORE_TOURNAMENT, { keyPath: "id" });
      }
      if (!db.objectStoreNames.contains(STORE_ACHIEVEMENTS)) {
        db.createObjectStore(STORE_ACHIEVEMENTS, { keyPath: "id" });
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => {
      dbPromise = null;
      reject(req.error ?? new Error("IndexedDB konnte nicht geöffnet werden."));
    };
  });
  return dbPromise;
}

function idbReq<T>(req: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error("IndexedDB-Fehler"));
  });
}

function toSlotInfo(rec: StoredRecord): SaveSlotInfo {
  return {
    id: rec.id,
    name: rec.name,
    saved_at: rec.saved_at,
    meta: rec.meta,
    size_bytes: rec.size_bytes,
  };
}

function makeBrowserSlotId(slug: string, name: string, savedAt: string): string {
  const ts = savedAt.replace(/[^a-zA-Z0-9]/g, "").slice(0, 15);
  const slugName = name
    .toLowerCase()
    .replace(/ä/g, "ae")
    .replace(/ö/g, "oe")
    .replace(/ü/g, "ue")
    .replace(/ß/g, "ss")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 36);
  const rand = Math.random().toString(36).slice(2, 6);
  return scopedKey(slug, `${ts}_${slugName || "spielstand"}_${rand}`);
}

async function idbPut<T extends { id: string }>(storeName: string, rec: T): Promise<void> {
  const db = await openDb();
  const tx = db.transaction(storeName, "readwrite");
  tx.objectStore(storeName).put(rec);
  await new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error("Speichern in IndexedDB fehlgeschlagen."));
    tx.onabort = () => reject(tx.error ?? new Error("IndexedDB-Transaktion abgebrochen."));
  });
}

async function idbGet<T>(storeName: string, key: string): Promise<T | undefined> {
  const db = await openDb();
  const tx = db.transaction(storeName, "readonly");
  return idbReq<T | undefined>(tx.objectStore(storeName).get(key));
}

async function idbGetAll<T>(storeName: string): Promise<T[]> {
  const db = await openDb();
  const tx = db.transaction(storeName, "readonly");
  return idbReq<T[]>(tx.objectStore(storeName).getAll());
}

async function idbDelete(storeName: string, key: string): Promise<void> {
  const db = await openDb();
  const tx = db.transaction(storeName, "readwrite");
  tx.objectStore(storeName).delete(key);
  await new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error("Löschen aus IndexedDB fehlgeschlagen."));
  });
}

async function migrateSingleRecord<T extends { id: string }>(
  storeName: string,
  legacyKey: string,
  targetKey: string,
): Promise<void> {
  const legacy = await idbGet<T>(storeName, legacyKey);
  if (!legacy) return;
  const existing = await idbGet<T>(storeName, targetKey);
  if (!existing) {
    await idbPut(storeName, { ...legacy, id: targetKey });
  }
  await idbDelete(storeName, legacyKey);
}

/**
 * Migriert un-gescopte Legacy-IndexedDB-Daten einmalig und verlustfrei in den Bereich von `admin`.
 * Globale DLCs (`fussball-saison-dlc`) bleiben unberührt.
 */
export async function migrateLegacyIndexedDbToUser(slug: string): Promise<void> {
  if (isTauri || typeof indexedDB === "undefined") return;
  await migrateSingleRecord<StoredRecord>(
    STORE_AUTOSAVE,
    LEGACY_AUTOSAVE_KEY,
    scopedKey(slug, LEGACY_AUTOSAVE_KEY),
  );
  await migrateSingleRecord<StoredCustomDbRecord>(
    STORE_CUSTOM_DB,
    LEGACY_CUSTOM_DB_KEY,
    scopedKey(slug, LEGACY_CUSTOM_DB_KEY),
  );
  await migrateSingleRecord<StoredCustomDbRecord>(
    STORE_TOURNAMENT,
    LEGACY_TOURNAMENT_KEY,
    scopedKey(slug, LEGACY_TOURNAMENT_KEY),
  );
  await migrateSingleRecord<StoredCustomDbRecord>(
    STORE_ACHIEVEMENTS,
    LEGACY_ACHIEVEMENTS_KEY,
    scopedKey(slug, LEGACY_ACHIEVEMENTS_KEY),
  );

  const allSlots = await idbGetAll<StoredRecord>(STORE_SLOTS);
  for (const rec of allSlots) {
    if (!rec.id.startsWith("user:")) {
      const targetId = scopedKey(slug, rec.id);
      const existing = await idbGet<StoredRecord>(STORE_SLOTS, targetId);
      if (!existing) {
        await idbPut(STORE_SLOTS, { ...rec, id: targetId });
      }
      await idbDelete(STORE_SLOTS, rec.id);
    }
  }
}

registerLegacyIndexedDbMigrator(migrateLegacyIndexedDbToUser);

export const saveStorage = {
  async saveAutosave(): Promise<SaveSlotInfo> {
    const savedAt = new Date().toISOString();
    if (isTauri) {
      return tauriInvoke<SaveSlotInfo>("save_autosave", { savedAt });
    }
    const slug = requireActiveSlug();
    const [json, meta] = await Promise.all([api.exportSaveJson("Auto-Save", savedAt), api.saveMeta()]);
    const rec: StoredRecord = {
      id: scopedKey(slug, LEGACY_AUTOSAVE_KEY),
      name: "Auto-Save",
      saved_at: savedAt,
      meta: { ...meta, name: "Auto-Save" },
      size_bytes: new Blob([json]).size,
      json,
    };
    await idbPut(STORE_AUTOSAVE, rec);
    return toSlotInfo(rec);
  },

  async getAutosaveInfo(): Promise<SaveSlotInfo | null> {
    if (isTauri) {
      return tauriInvoke<SaveSlotInfo | null>("get_autosave_info");
    }
    const slug = requireActiveSlug();
    const rec = await idbGet<StoredRecord>(STORE_AUTOSAVE, scopedKey(slug, LEGACY_AUTOSAVE_KEY));
    return rec ? toSlotInfo(rec) : null;
  },

  async loadAutosave(): Promise<LoadedSave | null> {
    if (isTauri) {
      return tauriInvoke<LoadedSave | null>("load_autosave");
    }
    const slug = requireActiveSlug();
    const rec = await idbGet<StoredRecord>(STORE_AUTOSAVE, scopedKey(slug, LEGACY_AUTOSAVE_KEY));
    if (!rec) return null;
    const overview = await api.importSaveJson(rec.json);
    const meta = await api.saveMeta();
    return { overview, saved_at: rec.saved_at, meta };
  },

  async listSlots(): Promise<SaveSlotInfo[]> {
    if (isTauri) {
      return tauriInvoke<SaveSlotInfo[]>("list_save_slots");
    }
    const slug = requireActiveSlug();
    const prefix = userPrefix(slug);
    const all = await idbGetAll<StoredRecord>(STORE_SLOTS);
    return all
      .filter((rec) => rec.id.startsWith(prefix))
      .map(toSlotInfo)
      .sort((a, b) => b.saved_at.localeCompare(a.saved_at) || a.name.localeCompare(b.name));
  },

  async saveSlot(name: string): Promise<SaveSlotInfo> {
    const trimmed = name.trim();
    if (!trimmed) {
      throw new Error("Bitte einen Namen für den Spielstand eingeben.");
    }
    const savedAt = new Date().toISOString();
    if (isTauri) {
      return tauriInvoke<SaveSlotInfo>("save_slot", { name: trimmed, savedAt });
    }
    const slug = requireActiveSlug();
    const [json, meta] = await Promise.all([api.exportSaveJson(trimmed, savedAt), api.saveMeta()]);
    const rec: StoredRecord = {
      id: makeBrowserSlotId(slug, trimmed, savedAt),
      name: trimmed,
      saved_at: savedAt,
      meta: { ...meta, name: trimmed },
      size_bytes: new Blob([json]).size,
      json,
    };
    await idbPut(STORE_SLOTS, rec);
    return toSlotInfo(rec);
  },

  async loadSlot(id: string): Promise<LoadedSave> {
    if (isTauri) {
      return tauriInvoke<LoadedSave>("load_slot", { id });
    }
    const slug = requireActiveSlug();
    if (!id.startsWith(userPrefix(slug))) {
      throw new Error("Speicherstand nicht gefunden.");
    }
    const rec = await idbGet<StoredRecord>(STORE_SLOTS, id);
    if (!rec) {
      throw new Error("Speicherstand nicht gefunden.");
    }
    const overview = await api.importSaveJson(rec.json);
    const meta = await api.saveMeta();
    return { overview, saved_at: rec.saved_at, meta };
  },

  async deleteSlot(id: string): Promise<void> {
    if (isTauri) {
      await tauriInvoke<void>("delete_slot", { id });
      return;
    }
    const slug = requireActiveSlug();
    if (!id.startsWith(userPrefix(slug))) {
      throw new Error("Speicherstand nicht gefunden.");
    }
    await idbDelete(STORE_SLOTS, id);
  },

  async exportToFile(matchday: number, name?: string): Promise<{ filename: string; sizeBytes: number }> {
    const savedAt = new Date().toISOString();
    const json = await api.exportSaveJson(name, savedAt);
    const blob = new Blob([json], { type: "application/json;charset=utf-8" });
    const filename = `fussball-saison-st${matchday}.json`;
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement("a");
    anchor.href = url;
    anchor.download = filename;
    anchor.style.display = "none";
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    setTimeout(() => URL.revokeObjectURL(url), 4000);
    return { filename, sizeBytes: blob.size };
  },

  async importFromJson(json: string): Promise<LoadedSave> {
    const overview = await api.importSaveJson(json);
    const auto = await this.saveAutosave();
    return { overview, saved_at: auto.saved_at, meta: auto.meta };
  },
};

/** Dauerhafte Custom-Datenbank-Persistenz: Tauri schreibt pro User auf Platte; Browser/PWA nutzt IndexedDB `user:<slug>:current`. */
export const customDbStorage = {
  async loadIntoCore(): Promise<void> {
    if (isTauri) return;
    const slug = requireActiveSlug();
    const rec = await idbGet<StoredCustomDbRecord>(
      STORE_CUSTOM_DB,
      scopedKey(slug, LEGACY_CUSTOM_DB_KEY),
    );
    if (rec?.json) {
      await api.importCustomDb(rec.json);
    }
  },

  async persistFromCore(): Promise<void> {
    if (isTauri) return;
    const slug = requireActiveSlug();
    const json = await api.exportCustomDb();
    const rec: StoredCustomDbRecord = {
      id: scopedKey(slug, LEGACY_CUSTOM_DB_KEY),
      updated_at: new Date().toISOString(),
      json,
    };
    await idbPut(STORE_CUSTOM_DB, rec);
  },
};

/**
 * Strikt getrennte Auto-Save-Persistenz für Historische Turniere pro Benutzer:
 * - Tauri: `<app_data_dir>/users/<slug>/saves/tournament-autosave.json`
 * - Browser/PWA: IndexedDB-Key `user:<slug>:tournament_autosave`
 */
export const tournamentStorage = {
  async loadIntoCore(): Promise<TournamentView | null> {
    if (isTauri) {
      return tauriInvoke<TournamentView | null>("load_tournament_autosave");
    }
    const slug = requireActiveSlug();
    const rec = await idbGet<StoredCustomDbRecord>(
      STORE_TOURNAMENT,
      scopedKey(slug, LEGACY_TOURNAMENT_KEY),
    );
    if (!rec?.json) return null;
    return api.tournamentImportJson(rec.json);
  },

  async persistFromCore(): Promise<void> {
    if (isTauri) {
      await tauriInvoke<boolean>("save_tournament_autosave");
      return;
    }
    const slug = requireActiveSlug();
    const json = await api.tournamentExportJson();
    const rec: StoredCustomDbRecord = {
      id: scopedKey(slug, LEGACY_TOURNAMENT_KEY),
      updated_at: new Date().toISOString(),
      json,
    };
    await idbPut(STORE_TOURNAMENT, rec);
  },

  async clear(): Promise<void> {
    if (isTauri) {
      await tauriInvoke<void>("clear_tournament_autosave");
      return;
    }
    const slug = requireActiveSlug();
    await idbDelete(STORE_TOURNAMENT, scopedKey(slug, LEGACY_TOURNAMENT_KEY));
  },
};

/**
 * Spielstandübergreifende Achievement- & Sammelkarten-Persistenz pro Benutzer:
 * - Tauri: automatisch atomar unter `<app_data_dir>/users/<slug>/profile/achievements.json`
 * - Browser/PWA: IndexedDB-Store `achievements`, Key `user:<slug>:profile`
 */
export const achievementsStorage = {
  async loadIntoCore(): Promise<AchievementsOverview> {
    if (!isTauri) {
      try {
        const slug = requireActiveSlug();
        const rec = await idbGet<StoredCustomDbRecord>(
          STORE_ACHIEVEMENTS,
          scopedKey(slug, LEGACY_ACHIEVEMENTS_KEY),
        );
        if (rec?.json) {
          return await api.achievementsImportProfile(rec.json);
        }
      } catch {
        // Fallback: leeres Profil im Core belassen (z. B. ohne IndexedDB)
      }
    }
    return api.achievementsOverview();
  },

  async persistFromCore(): Promise<void> {
    if (isTauri) return;
    const slug = requireActiveSlug();
    const json = await api.achievementsExportProfile();
    const rec: StoredCustomDbRecord = {
      id: scopedKey(slug, LEGACY_ACHIEVEMENTS_KEY),
      updated_at: new Date().toISOString(),
      json,
    };
    await idbPut(STORE_ACHIEVEMENTS, rec);
  },

  async recordEvent(event: AchievementEvent): Promise<AchievementRecordResult> {
    const result = await api.achievementsRecordEvent(event);
    await this.persistFromCore().catch(() => {});
    return result;
  },
};

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(0)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function formatTimestamp(iso?: string | null): string {
  return formatDateTimeDMY(iso, "–");
}

const WEB_AVATAR_STORAGE_PREFIX = "fussball_saison_avatar_v1:";

/**
 * Benutzer-isolierte Avatar-Persistenz:
 * - Tauri Desktop: atomar unter `<app_data_dir>/users/<slug>/profile/avatar.json`
 * - Web / iPad-PWA: localStorage-Schlüssel `fussball_saison_avatar_v1:<slug>`
 */
export const userProfileStorage = {
  async getAvatar(): Promise<string | null> {
    if (isTauri) {
      return tauriInvoke<string | null>("user_get_avatar");
    }
    const slug = getActiveUserSlug();
    if (!slug || typeof window === "undefined" || !window.localStorage) {
      return null;
    }
    try {
      const val = window.localStorage.getItem(`${WEB_AVATAR_STORAGE_PREFIX}${slug}`);
      if (val && val.startsWith("data:image/")) {
        return val;
      }
      return null;
    } catch {
      return null;
    }
  },

  async setAvatar(dataUrl: string): Promise<void> {
    const trimmed = dataUrl.trim();
    if (!trimmed.startsWith("data:image/") || !trimmed.includes(";base64,")) {
      throw new Error("Ungültiges Bildformat für den Benutzer-Avatar.");
    }
    if (isTauri) {
      await tauriInvoke<void>("user_set_avatar", { dataUrl: trimmed });
      return;
    }
    const slug = requireActiveSlug();
    if (typeof window === "undefined" || !window.localStorage) {
      throw new Error("localStorage ist in diesem Browser nicht verfügbar.");
    }
    window.localStorage.setItem(`${WEB_AVATAR_STORAGE_PREFIX}${slug}`, trimmed);
  },

  async deleteAvatar(): Promise<void> {
    if (isTauri) {
      await tauriInvoke<void>("user_delete_avatar");
      return;
    }
    const slug = requireActiveSlug();
    if (typeof window !== "undefined" && window.localStorage) {
      window.localStorage.removeItem(`${WEB_AVATAR_STORAGE_PREFIX}${slug}`);
    }
  },
};
