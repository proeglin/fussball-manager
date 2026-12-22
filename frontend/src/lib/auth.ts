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
const WEB_PBKDF2_ITERATIONS = 50_000;
const DEFAULT_ADMIN_USERNAME = "admin";
const DEFAULT_ADMIN_PASSWORD = "123";

interface WebUserRecord {
  slug: string;
  username: string;
  password_hash: string;
  created_at: string;
}

interface WebUserRegistry {
  schema_version: number;
  users: WebUserRecord[];
}

let activeUser: AuthUser | null = null;
let legacyMigrationHandler: ((slug: string) => Promise<void>) | null = null;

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

function readWebRegistry(): WebUserRegistry | null {
  if (typeof window === "undefined" || !window.localStorage) {
    return null;
  }
  const raw = window.localStorage.getItem(WEB_USERS_STORAGE_KEY);
  if (!raw) return null;
  try {
    const parsed = JSON.parse(raw) as WebUserRegistry;
    if (parsed && Array.isArray(parsed.users) && parsed.users.length > 0) {
      return parsed;
    }
  } catch {
    // Beschädigter Eintrag -> wird neu initialisiert
  }
  return null;
}

function writeWebRegistry(registry: WebUserRegistry): void {
  if (typeof window === "undefined" || !window.localStorage) {
    throw new Error("localStorage ist in diesem Browser nicht verfügbar.");
  }
  window.localStorage.setItem(WEB_USERS_STORAGE_KEY, JSON.stringify(registry));
}

async function ensureWebRegistryInitialized(): Promise<WebUserRegistry> {
  const existing = readWebRegistry();
  if (existing) {
    return existing;
  }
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
  writeWebRegistry(registry);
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
    writeWebRegistry(registry);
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
    writeWebRegistry(registry);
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
