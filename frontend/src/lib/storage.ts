// Einheitliche Spielstand-Persistenz: Tauri-Dateisystem (Desktop) oder IndexedDB (Browser/PWA).
// IndexedDB wird im Browser/iPad-PWA direkt genutzt, da volle 13-Wettbewerbe-Spielstände > 1,3 MB groß sind.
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

const DB_NAME = "fussball-saison-saves";
const DB_VERSION = 4;
const STORE_AUTOSAVE = "autosave";
const STORE_SLOTS = "slots";
const STORE_CUSTOM_DB = "custom_db";
const STORE_TOURNAMENT = "tournament_autosave";
const STORE_ACHIEVEMENTS = "achievements";
const AUTOSAVE_KEY = "current";
const CUSTOM_DB_KEY = "current";
const TOURNAMENT_KEY = "tournament_autosave";
const ACHIEVEMENTS_KEY = "profile";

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

function makeBrowserSlotId(name: string, savedAt: string): string {
  const ts = savedAt.replace(/[^a-zA-Z0-9]/g, "").slice(0, 15);
  const slug = name
    .toLowerCase()
    .replace(/ä/g, "ae")
    .replace(/ö/g, "oe")
    .replace(/ü/g, "ue")
    .replace(/ß/g, "ss")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 36);
  const rand = Math.random().toString(36).slice(2, 6);
  return `${ts}_${slug || "spielstand"}_${rand}`;
}

async function idbPut(storeName: string, rec: StoredRecord): Promise<void> {
  const db = await openDb();
  const tx = db.transaction(storeName, "readwrite");
  tx.objectStore(storeName).put(rec);
  await new Promise<void>((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error("Speichern in IndexedDB fehlgeschlagen."));
    tx.onabort = () => reject(tx.error ?? new Error("IndexedDB-Transaktion abgebrochen."));
  });
}

async function idbGet(storeName: string, key: string): Promise<StoredRecord | undefined> {
  const db = await openDb();
  const tx = db.transaction(storeName, "readonly");
  return idbReq<StoredRecord | undefined>(tx.objectStore(storeName).get(key));
}

async function idbGetAll(storeName: string): Promise<StoredRecord[]> {
  const db = await openDb();
  const tx = db.transaction(storeName, "readonly");
  return idbReq<StoredRecord[]>(tx.objectStore(storeName).getAll());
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

export const saveStorage = {
  async saveAutosave(): Promise<SaveSlotInfo> {
    const savedAt = new Date().toISOString();
    if (isTauri) {
      return tauriInvoke<SaveSlotInfo>("save_autosave", { savedAt });
    }
    const [json, meta] = await Promise.all([api.exportSaveJson("Auto-Save", savedAt), api.saveMeta()]);
    const rec: StoredRecord = {
      id: AUTOSAVE_KEY,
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
    const rec = await idbGet(STORE_AUTOSAVE, AUTOSAVE_KEY);
    return rec ? toSlotInfo(rec) : null;
  },

  async loadAutosave(): Promise<LoadedSave | null> {
    if (isTauri) {
      return tauriInvoke<LoadedSave | null>("load_autosave");
    }
    const rec = await idbGet(STORE_AUTOSAVE, AUTOSAVE_KEY);
    if (!rec) return null;
    const overview = await api.importSaveJson(rec.json);
    const meta = await api.saveMeta();
    return { overview, saved_at: rec.saved_at, meta };
  },

  async listSlots(): Promise<SaveSlotInfo[]> {
    if (isTauri) {
      return tauriInvoke<SaveSlotInfo[]>("list_save_slots");
    }
    const all = await idbGetAll(STORE_SLOTS);
    return all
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
    const [json, meta] = await Promise.all([api.exportSaveJson(trimmed, savedAt), api.saveMeta()]);
    const rec: StoredRecord = {
      id: makeBrowserSlotId(trimmed, savedAt),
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
    const rec = await idbGet(STORE_SLOTS, id);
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

/** Dauerhafte Custom-Datenbank-Persistenz: Tauri schreibt automatisch auf Platte; Browser/PWA nutzt IndexedDB `custom_db`. */
export const customDbStorage = {
  async loadIntoCore(): Promise<void> {
    if (isTauri) return;
    const db = await openDb();
    const tx = db.transaction(STORE_CUSTOM_DB, "readonly");
    const rec = await idbReq<StoredCustomDbRecord | undefined>(
      tx.objectStore(STORE_CUSTOM_DB).get(CUSTOM_DB_KEY),
    );
    if (rec?.json) {
      await api.importCustomDb(rec.json);
    }
  },

  async persistFromCore(): Promise<void> {
    if (isTauri) return;
    const json = await api.exportCustomDb();
    const rec: StoredCustomDbRecord = {
      id: CUSTOM_DB_KEY,
      updated_at: new Date().toISOString(),
      json,
    };
    const db = await openDb();
    const tx = db.transaction(STORE_CUSTOM_DB, "readwrite");
    tx.objectStore(STORE_CUSTOM_DB).put(rec);
    await new Promise<void>((resolve, reject) => {
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error ?? new Error("Custom-Datenbank konnte nicht in IndexedDB gespeichert werden."));
      tx.onabort = () => reject(tx.error ?? new Error("IndexedDB-Transaktion abgebrochen."));
    });
  },
};

/**
 * Strikt getrennte Auto-Save-Persistenz für Historische Turniere:
 * - Tauri: `<app_data_dir>/saves/tournament-autosave.json`
 * - Browser/PWA: eigener IndexedDB-Key `tournament_autosave`
 * Berührt den Liga-Auto-Save niemals!
 */
export const tournamentStorage = {
  async loadIntoCore(): Promise<TournamentView | null> {
    if (isTauri) {
      return tauriInvoke<TournamentView | null>("load_tournament_autosave");
    }
    const db = await openDb();
    const tx = db.transaction(STORE_TOURNAMENT, "readonly");
    const rec = await idbReq<StoredCustomDbRecord | undefined>(
      tx.objectStore(STORE_TOURNAMENT).get(TOURNAMENT_KEY),
    );
    if (!rec?.json) return null;
    return api.tournamentImportJson(rec.json);
  },

  async persistFromCore(): Promise<void> {
    if (isTauri) {
      await tauriInvoke<boolean>("save_tournament_autosave");
      return;
    }
    const json = await api.tournamentExportJson();
    const rec: StoredCustomDbRecord = {
      id: TOURNAMENT_KEY,
      updated_at: new Date().toISOString(),
      json,
    };
    const db = await openDb();
    const tx = db.transaction(STORE_TOURNAMENT, "readwrite");
    tx.objectStore(STORE_TOURNAMENT).put(rec);
    await new Promise<void>((resolve, reject) => {
      tx.oncomplete = () => resolve();
      tx.onerror = () => reject(tx.error ?? new Error("Turnierstand konnte nicht in IndexedDB gespeichert werden."));
      tx.onabort = () => reject(tx.error ?? new Error("IndexedDB-Transaktion abgebrochen."));
    });
  },

  async clear(): Promise<void> {
    if (isTauri) {
      await tauriInvoke<void>("clear_tournament_autosave");
      return;
    }
    await idbDelete(STORE_TOURNAMENT, TOURNAMENT_KEY);
  },
};

/**
 * Spielstandübergreifende Achievement- & Sammelkarten-Persistenz (Profil-Ebene):
 * - Tauri: automatisch atomar unter `<app_data_dir>/profile/achievements.json`
 * - Browser/PWA: eigener IndexedDB-Store `achievements` (bleibt bei Spielstand-Wechsel erhalten)
 */
export const achievementsStorage = {
  async loadIntoCore(): Promise<AchievementsOverview> {
    if (!isTauri) {
      try {
        const db = await openDb();
        const tx = db.transaction(STORE_ACHIEVEMENTS, "readonly");
        const rec = await idbReq<StoredCustomDbRecord | undefined>(
          tx.objectStore(STORE_ACHIEVEMENTS).get(ACHIEVEMENTS_KEY),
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
    const json = await api.achievementsExportProfile();
    const rec: StoredCustomDbRecord = {
      id: ACHIEVEMENTS_KEY,
      updated_at: new Date().toISOString(),
      json,
    };
    const db = await openDb();
    const tx = db.transaction(STORE_ACHIEVEMENTS, "readwrite");
    tx.objectStore(STORE_ACHIEVEMENTS).put(rec);
    await new Promise<void>((resolve, reject) => {
      tx.oncomplete = () => resolve();
      tx.onerror = () =>
        reject(tx.error ?? new Error("Achievement-Profil konnte nicht in IndexedDB gespeichert werden."));
      tx.onabort = () => reject(tx.error ?? new Error("IndexedDB-Transaktion abgebrochen."));
    });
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
  if (!iso) return "–";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("de-DE", {
    day: "2-digit",
    month: "2-digit",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}
