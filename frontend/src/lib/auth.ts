// Einheitliche Authentifizierungs-Schnittstelle für Desktop (Tauri) und Browser/iPad-PWA (WASM + localStorage).
// Kein automatisches stilles Einloggen: beim App-Start ist activeUser stets null.
import type { AuthStatus, AuthUser } from "./api/types";
import {
  isTauri,
  resetWasmSession,
  tauriInvoke,
  wasmHashPassword,
  wasmVerifyPassword,
} from "./api/transport";

const WEB_USERS_STORAGE_KEY = "fussball_saison_auth_users_v1";
const WEB_USERS_BACKUP_KEY = "fussball_saison_auth_users_v1_backup";
const WEB_USERS_CORRUPT_PREFIX = "fussball_saison_auth_users_v1_corrupt_";
const WEB_AUTH_IDB_NAME = "fussball-saison-auth";
const WEB_AUTH_IDB_VERSION = 1;
const WEB_AUTH_IDB_STORE = "registry";
const WEB_AUTH_IDB_KEY = "current";
const WEB_PBKDF2_ITERATIONS = 50_000;
const DEFAULT_ADMIN_USERNAME = "admin";
const DEFAULT_ADMIN_PASSWORD = "123";

interface WebUserRecord {
  slug: string;
  username: string;
  password_hash: string;
  created_at: string;
  updated_at?: string;
}

interface WebUserRegistry {
  schema_version: number;
  users: WebUserRecord[];
}

interface StoredIdbRegistryRecord {
  id: string;
  registry: WebUserRegistry;
}

let activeUser: AuthUser | null = null;
let legacyMigrationHandler: ((slug: string) => Promise<void>) | null = null;
let authDbPromise: Promise<IDBDatabase | null> | null = null;

function openAuthIdb(): Promise<IDBDatabase | null> {
  if (typeof indexedDB === "undefined") {
    return Promise.resolve(null);
  }
  authDbPromise ??= new Promise<IDBDatabase | null>((resolve) => {
    try {
      const req = indexedDB.open(WEB_AUTH_IDB_NAME, WEB_AUTH_IDB_VERSION);
      req.onupgradeneeded = () => {
        const db = req.result;
        if (!db.objectStoreNames.contains(WEB_AUTH_IDB_STORE)) {
          db.createObjectStore(WEB_AUTH_IDB_STORE, { keyPath: "id" });
        }
      };
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => {
        authDbPromise = null;
        resolve(null);
      };
    } catch {
      authDbPromise = null;
      resolve(null);
    }
  });
  return authDbPromise;
}

function normalizeWebRegistry(input: unknown): WebUserRegistry | null {
  if (!input || typeof input !== "object") return null;
  const raw = input as { schema_version?: unknown; users?: unknown };
  if (!Array.isArray(raw.users) || raw.users.length === 0) return null;

  const seen = new Set<string>();
  const users: WebUserRecord[] = [];
  for (const item of raw.users) {
    if (!item || typeof item !== "object") return null;
    const rec = item as Record<string, unknown>;
    const username = typeof rec.username === "string" ? rec.username.trim() : "";
    const password_hash = typeof rec.password_hash === "string" ? rec.password_hash.trim() : "";
    if (!username || !password_hash) return null;
    const rawSlug = typeof rec.slug === "string" && rec.slug.trim() ? rec.slug.trim() : username;
    const slug = rawSlug.toLowerCase();
    if (!/^[a-z0-9_-]{2,32}$/.test(slug)) return null;
    if (seen.has(slug)) continue;
    seen.add(slug);
    const created_at = typeof rec.created_at === "string" ? rec.created_at : "";
    const updated_at = typeof rec.updated_at === "string" ? rec.updated_at : undefined;
    users.push({
      slug,
      username,
      password_hash,
      created_at,
      ...(updated_at ? { updated_at } : {}),
    });
  }
  if (users.length === 0) return null;

  const schemaVersion =
    typeof raw.schema_version === "number" && Number.isFinite(raw.schema_version) && raw.schema_version >= 1
      ? Math.floor(raw.schema_version)
      : 1;
  return { schema_version: schemaVersion, users };
}

function parseRegistryJson(raw: string): WebUserRegistry | null {
  try {
    return normalizeWebRegistry(JSON.parse(raw));
  } catch {
    return null;
  }
}

async function readWebRegistryFromIdb(): Promise<WebUserRegistry | null> {
  const db = await openAuthIdb();
  if (!db) return null;
  return new Promise<WebUserRegistry | null>((resolve) => {
    try {
      const tx = db.transaction(WEB_AUTH_IDB_STORE, "readonly");
      const req = tx.objectStore(WEB_AUTH_IDB_STORE).get(WEB_AUTH_IDB_KEY);
      req.onsuccess = () => {
        const rec = req.result as StoredIdbRegistryRecord | undefined;
        resolve(rec ? normalizeWebRegistry(rec.registry) : null);
      };
      req.onerror = () => resolve(null);
    } catch {
      resolve(null);
    }
  });
}

async function writeWebRegistryToIdb(registry: WebUserRegistry): Promise<void> {
  const db = await openAuthIdb();
  if (!db) return;
  await new Promise<void>((resolve) => {
    try {
      const tx = db.transaction(WEB_AUTH_IDB_STORE, "readwrite");
      tx.objectStore(WEB_AUTH_IDB_STORE).put({
        id: WEB_AUTH_IDB_KEY,
        registry,
      } satisfies StoredIdbRegistryRecord);
      tx.oncomplete = () => resolve();
      tx.onerror = () => resolve();
      tx.onabort = () => resolve();
    } catch {
      resolve();
    }
  });
}

function quarantineCorruptLocalStorage(raw: string): string | null {
  if (typeof window === "undefined" || !window.localStorage) return null;
  const key = `${WEB_USERS_CORRUPT_PREFIX}${Date.now()}`;
  try {
    window.localStorage.setItem(key, raw);
    return key;
  } catch {
    return null;
  }
}

export function registerLegacyIndexedDbMigrator(handler: (slug: string) => Promise<void>): void {
  legacyMigrationHandler = handler;
}

export function getActiveUser(): AuthUser | null {
  return activeUser;
}

export function getActiveUserSlug(): string | null {
  return activeUser?.slug ?? null;
}

export function validateUsernameClient(raw: string): { username: string; slug: string } {
  const trimmed = raw.trim();
  if (trimmed.length < 2) {
    throw new Error("Der Benutzername muss mindestens 2 Zeichen lang sein.");
  }
  if (trimmed.length > 32) {
    throw new Error("Der Benutzername darf höchstens 32 Zeichen lang sein.");
  }
  if (!/^[a-zA-Z0-9_-]+$/.test(trimmed)) {
    throw new Error(
      "Der Benutzername darf nur Buchstaben (A–Z), Ziffern (0–9), Unterstrich (_) und Bindestrich (-) enthalten.",
    );
  }
  return { username: trimmed, slug: trimmed.toLowerCase() };
}

function generateSaltHex(byteLength = 16): string {
  const bytes = new Uint8Array(byteLength);
  if (typeof globalThis !== "undefined" && globalThis.crypto?.getRandomValues) {
    globalThis.crypto.getRandomValues(bytes);
  } else {
    for (let i = 0; i < byteLength; i += 1) {
      bytes[i] = Math.floor(Math.random() * 256);
    }
  }
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

function readLocalStorageKey(key: string): string | null {
  if (typeof window === "undefined" || !window.localStorage) {
    return null;
  }
  try {
    return window.localStorage.getItem(key);
  } catch {
    return null;
  }
}

async function writeWebRegistry(registry: WebUserRegistry): Promise<void> {
  const serialized = JSON.stringify(registry);
  if (typeof window !== "undefined" && window.localStorage) {
    window.localStorage.setItem(WEB_USERS_STORAGE_KEY, serialized);
    try {
      window.localStorage.setItem(WEB_USERS_BACKUP_KEY, serialized);
    } catch {
      // Backup-Schlüssel ist best-effort bei knapper Quota
    }
  } else if (typeof indexedDB === "undefined") {
    throw new Error("Browser-Speicher ist nicht verfügbar.");
  }
  await writeWebRegistryToIdb(registry);
}

async function ensureWebRegistryInitialized(): Promise<WebUserRegistry> {
  const rawPrimary = readLocalStorageKey(WEB_USERS_STORAGE_KEY);
  if (rawPrimary !== null) {
    const parsedPrimary = parseRegistryJson(rawPrimary);
    if (parsedPrimary) {
      // Backup & IndexedDB-Spiegel still nachziehen, ohne Passwörter anzutasten
      if (!readLocalStorageKey(WEB_USERS_BACKUP_KEY)) {
        try {
          window.localStorage.setItem(WEB_USERS_BACKUP_KEY, JSON.stringify(parsedPrimary));
        } catch {
          // ignore
        }
      }
      void writeWebRegistryToIdb(parsedPrimary);
      return parsedPrimary;
    }

    // Beschädigte Registry NIEMALS still mit admin/123 überschreiben:
    // Erst Rohdaten sichern, dann aus Backup oder IndexedDB wiederherstellen.
    const backupKey = quarantineCorruptLocalStorage(rawPrimary);
    const rawBackup = readLocalStorageKey(WEB_USERS_BACKUP_KEY);
    const recoveredFromLs = rawBackup ? parseRegistryJson(rawBackup) : null;
    if (recoveredFromLs) {
      await writeWebRegistry(recoveredFromLs);
      return recoveredFromLs;
    }
    const recoveredFromIdb = await readWebRegistryFromIdb();
    if (recoveredFromIdb) {
      await writeWebRegistry(recoveredFromIdb);
      return recoveredFromIdb;
    }
    throw new Error(
      `Gespeicherte Benutzerdaten sind beschädigt${backupKey ? ` (Sicherung: ${backupKey})` : ""} und wurden zum Schutz nicht auf Standardwerte zurückgesetzt.`,
    );
  }

  // Falls localStorage geleert wurde (z. B. Safari-Cache-Eviction), zuerst Backup & IndexedDB prüfen!
  const rawBackup = readLocalStorageKey(WEB_USERS_BACKUP_KEY);
  const fromBackup = rawBackup ? parseRegistryJson(rawBackup) : null;
  if (fromBackup) {
    await writeWebRegistry(fromBackup);
    return fromBackup;
  }
  const fromIdb = await readWebRegistryFromIdb();
  if (fromIdb) {
    await writeWebRegistry(fromIdb);
    return fromIdb;
  }

  // Erststart auf diesem Gerät: Legacy-Daten migrieren und admin/123 anlegen
  if (legacyMigrationHandler) {
    await legacyMigrationHandler(DEFAULT_ADMIN_USERNAME).catch(() => {});
  }
  const password_hash = await wasmHashPassword(
    DEFAULT_ADMIN_PASSWORD,
    generateSaltHex(),
    WEB_PBKDF2_ITERATIONS,
  );
  const registry: WebUserRegistry = {
    schema_version: 1,
    users: [
      {
        slug: DEFAULT_ADMIN_USERNAME,
        username: DEFAULT_ADMIN_USERNAME,
        password_hash,
        created_at: new Date().toISOString(),
      },
    ],
  };
  await writeWebRegistry(registry);
  return registry;
}

export const authApi = {
  async status(): Promise<AuthStatus> {
    if (isTauri) {
      const st = await tauriInvoke<AuthStatus>("auth_status");
      activeUser = st.user ?? null;
      return st;
    }
    const registry = await ensureWebRegistryInitialized();
    return {
      authenticated: activeUser !== null,
      user: activeUser,
      has_users: registry.users.length > 0,
    };
  },

  async login(username: string, password: string): Promise<AuthUser> {
    if (isTauri) {
      const user = await tauriInvoke<AuthUser>("auth_login", { username, password });
      activeUser = user;
      return user;
    }
    const trimmed = username.trim();
    if (!trimmed || !password) {
      throw new Error("Bitte Benutzername und Passwort eingeben.");
    }
    const registry = await ensureWebRegistryInitialized();
    const lookup = trimmed.toLowerCase();
    const record = registry.users.find((u) => u.slug === lookup);
    if (!record) {
      throw new Error("Benutzername oder Passwort ist falsch.");
    }
    const ok = await wasmVerifyPassword(password, record.password_hash);
    if (!ok) {
      throw new Error("Benutzername oder Passwort ist falsch.");
    }
    await resetWasmSession();
    activeUser = { slug: record.slug, username: record.username };
    return activeUser;
  },

  async register(username: string, password: string): Promise<AuthUser> {
    if (isTauri) {
      const user = await tauriInvoke<AuthUser>("auth_register", { username, password });
      activeUser = user;
      return user;
    }
    const { username: cleanName, slug } = validateUsernameClient(username);
    if (!password) {
      throw new Error("Bitte ein Passwort eingeben.");
    }
    if (password.length > 256) {
      throw new Error("Das Passwort darf höchstens 256 Zeichen lang sein.");
    }
    const registry = await ensureWebRegistryInitialized();
    if (registry.users.some((u) => u.slug === slug)) {
      throw new Error(`Der Benutzername „${cleanName}“ ist bereits vergeben.`);
    }
    const password_hash = await wasmHashPassword(password, generateSaltHex(), WEB_PBKDF2_ITERATIONS);
    registry.users.push({
      slug,
      username: cleanName,
      password_hash,
      created_at: new Date().toISOString(),
    });
    await writeWebRegistry(registry);
    await resetWasmSession();
    activeUser = { slug, username: cleanName };
    return activeUser;
  },

  async changePassword(currentPassword: string, newPassword: string): Promise<void> {
    if (isTauri) {
      await tauriInvoke<void>("auth_change_password", {
        currentPassword,
        newPassword,
      });
      return;
    }
    if (!activeUser) {
      throw new Error("Nicht angemeldet. Bitte zuerst einloggen.");
    }
    if (!currentPassword || !newPassword) {
      throw new Error("Bitte aktuelles und neues Passwort eingeben.");
    }
    if (newPassword.length > 256) {
      throw new Error("Das Passwort darf höchstens 256 Zeichen lang sein.");
    }
    const registry = await ensureWebRegistryInitialized();
    const record = registry.users.find((u) => u.slug === activeUser?.slug);
    if (!record) {
      throw new Error("Benutzerkonto wurde nicht gefunden.");
    }
    const ok = await wasmVerifyPassword(currentPassword, record.password_hash);
    if (!ok) {
      throw new Error("Das aktuelle Passwort ist nicht korrekt.");
    }
    record.password_hash = await wasmHashPassword(
      newPassword,
      generateSaltHex(),
      WEB_PBKDF2_ITERATIONS,
    );
    record.updated_at = new Date().toISOString();
    await writeWebRegistry(registry);
  },

  async logout(): Promise<void> {
    if (isTauri) {
      await tauriInvoke<void>("auth_logout");
      activeUser = null;
      return;
    }
    await resetWasmSession();
    activeUser = null;
  },
};
