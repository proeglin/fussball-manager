// App-Update- & GitHub-Release-Service für Windows Desktop (Tauri) und iPad / Web-PWA.
// - Liest eigene App-Version (`__APP_VERSION__`) und Build-ID (`__APP_BUILD_ID__`).
// - Prüft GitHub Releases API (`releases/latest`, CORS-fähig) für Version, Release-Notes und Asset-URLs.
// - Auf iPad / Web-PWA zusätzlich `./version.json` (`cache: "no-store"`) + Service-Worker-Update.
// - Beim PWA-Update werden ausschließlich `saison-pwa-*`-Caches geleert; IndexedDB (Spielstände,
//   Sammelkarten, Grafik-DLCs) und `localStorage` bleiben garantiert unangetastet.

import { isTauri, tauriInvoke } from "./api/transport";
import {
  PACK_CLUB_ANTHEMS,
  PACK_CLUB_CHANTS,
  PACK_CLUB_KITS,
  PACK_PLAYER_FACES,
} from "./dlc";

export const GITHUB_REPO = "proeglin/fussball-manager";
export const GITHUB_RELEASES_API_URL = `https://api.github.com/repos/${GITHUB_REPO}/releases/latest`;
export const GITHUB_RELEASES_PAGE_URL = `https://github.com/${GITHUB_REPO}/releases/latest`;
export const DLC_RELEASE_TAG = "v0.5.0";

export const FALLBACK_DLC_ASSETS = {
  [PACK_PLAYER_FACES]: {
    name: "fussball-saison-player-faces-dlc.zip",
    downloadUrl: `https://github.com/${GITHUB_REPO}/releases/download/${DLC_RELEASE_TAG}/fussball-saison-player-faces-dlc.zip`,
    size: 287_338_113, // ~274 MiB Fallback
    releaseTag: DLC_RELEASE_TAG,
  },
  [PACK_CLUB_KITS]: {
    name: "fussball-saison-club-kits-dlc.zip",
    downloadUrl: `https://github.com/${GITHUB_REPO}/releases/download/${DLC_RELEASE_TAG}/fussball-saison-club-kits-dlc.zip`,
    size: 143_551_679, // ~137 MiB Fallback
    releaseTag: DLC_RELEASE_TAG,
  },
  [PACK_CLUB_ANTHEMS]: {
    name: "fussball-saison-club-anthems-dlc.zip",
    downloadUrl: `https://github.com/${GITHUB_REPO}/releases/download/${DLC_RELEASE_TAG}/fussball-saison-club-anthems-dlc.zip`,
    size: 490_224_507, // ~467,5 MiB Fallback
    releaseTag: DLC_RELEASE_TAG,
  },
  [PACK_CLUB_CHANTS]: {
    name: "fussball-saison-club-chants-dlc.zip",
    downloadUrl: `https://github.com/${GITHUB_REPO}/releases/download/${DLC_RELEASE_TAG}/fussball-saison-club-chants-dlc.zip`,
    size: 748_791_564, // ~714,1 MiB Fallback
    releaseTag: DLC_RELEASE_TAG,
  },
} as const;

export const APP_VERSION: string =
  typeof __APP_VERSION__ === "string" && __APP_VERSION__.length > 0 ? __APP_VERSION__ : "0.8.15";

export const APP_BUILD_ID: string =
  typeof __APP_BUILD_ID__ === "string" && __APP_BUILD_ID__.length > 0 ? __APP_BUILD_ID__ : "dev";

export interface ReleaseAssetInfo {
  name: string;
  downloadUrl: string;
  size: number;
  releaseTag?: string;
}

export interface GithubReleaseInfo {
  tagName: string;
  version: string;
  htmlUrl: string;
  publishedAt: string | null;
  windowsUpdateZip: ReleaseAssetInfo | null;
  windowsSetupExe: ReleaseAssetInfo | null;
  windowsMsi: ReleaseAssetInfo | null;
  playerFacesDlc: ReleaseAssetInfo;
  clubKitsDlc: ReleaseAssetInfo;
  clubAnthemsDlc: ReleaseAssetInfo;
  clubChantsDlc: ReleaseAssetInfo;
}

export interface PwaVersionMetadata {
  version: string;
  buildId: string;
  builtAt?: string;
}

export interface UpdateCheckResult {
  checkedAt: string;
  installedVersion: string;
  installedBuildId: string;
  release: GithubReleaseInfo | null;
  pwaRemote: PwaVersionMetadata | null;
  waitingServiceWorker: boolean;
  hasAppUpdate: boolean;
  hasPwaBuildUpdate: boolean;
  error: string | null;
}

export function normalizeVersion(raw: string | null | undefined): string {
  return (raw ?? "").trim().replace(/^v/i, "");
}

/** Vergleicht zwei Semver-Strings (`a > b` -> `1`, `a < b` -> `-1`, gleich -> `0`). */
export function compareSemver(a: string, b: string): number {
  const pa = normalizeVersion(a)
    .split("-")[0]
    .split(".")
    .map((n) => Number.parseInt(n, 10) || 0);
  const pb = normalizeVersion(b)
    .split("-")[0]
    .split(".")
    .map((n) => Number.parseInt(n, 10) || 0);
  const len = Math.max(pa.length, pb.length, 3);
  for (let i = 0; i < len; i++) {
    const va = pa[i] ?? 0;
    const vb = pb[i] ?? 0;
    if (va > vb) return 1;
    if (va < vb) return -1;
  }
  return 0;
}

export function detectPlatformLabel(): string {
  return isTauri ? "Windows Desktop (Tauri)" : "iPad / Web-PWA";
}

export function getDlcAssetForPack(
  release: GithubReleaseInfo | null,
  packId: string,
): ReleaseAssetInfo {
  if (packId === PACK_PLAYER_FACES) {
    return release?.playerFacesDlc ?? FALLBACK_DLC_ASSETS[PACK_PLAYER_FACES];
  }
  if (packId === PACK_CLUB_KITS) {
    return release?.clubKitsDlc ?? FALLBACK_DLC_ASSETS[PACK_CLUB_KITS];
  }
  if (packId === PACK_CLUB_ANTHEMS) {
    return release?.clubAnthemsDlc ?? FALLBACK_DLC_ASSETS[PACK_CLUB_ANTHEMS];
  }
  if (packId === PACK_CLUB_CHANTS) {
    return release?.clubChantsDlc ?? FALLBACK_DLC_ASSETS[PACK_CLUB_CHANTS];
  }
  return {
    name: `${packId}.zip`,
    downloadUrl: GITHUB_RELEASES_PAGE_URL,
    size: 0,
  };
}

export async function openExternalUrl(url: string): Promise<void> {
  if (isTauri) {
    await tauriInvoke("open_external_url", { url });
    return;
  }
  if (typeof window !== "undefined") {
    window.open(url, "_blank", "noopener,noreferrer");
  }
}

interface RawGithubAsset {
  name?: string;
  browser_download_url?: string;
  size?: number;
}

interface RawGithubRelease {
  tag_name?: string;
  html_url?: string;
  published_at?: string;
  assets?: RawGithubAsset[];
}

function toAssetInfo(
  raw: RawGithubAsset | undefined,
  releaseTag?: string,
): ReleaseAssetInfo | null {
  if (!raw?.name || !raw.browser_download_url) return null;
  return {
    name: raw.name,
    downloadUrl: raw.browser_download_url,
    size: typeof raw.size === "number" ? raw.size : 0,
    ...(releaseTag ? { releaseTag } : {}),
  };
}

export async function fetchGithubLatestRelease(): Promise<GithubReleaseInfo> {
  const res = await fetch(GITHUB_RELEASES_API_URL, {
    cache: "no-store",
    headers: {
      Accept: "application/vnd.github+json",
    },
  });
  if (!res.ok) {
    throw new Error(`GitHub-Abfrage fehlgeschlagen (HTTP ${res.status}).`);
  }
  const data = (await res.json()) as RawGithubRelease;
  const tagName = (data.tag_name ?? "").trim() || `v${APP_VERSION}`;
  const assets = Array.isArray(data.assets) ? data.assets : [];

  const findAsset = (pred: (a: RawGithubAsset) => boolean): ReleaseAssetInfo | null =>
    toAssetInfo(assets.find(pred), tagName);

  const windowsUpdateZip = findAsset(
    (a) => typeof a.name === "string" && /windows-update\.zip$/i.test(a.name),
  );
  const windowsSetupExe = findAsset(
    (a) => typeof a.name === "string" && /setup\.exe$/i.test(a.name),
  );
  const windowsMsi = findAsset((a) => typeof a.name === "string" && /\.msi$/i.test(a.name));
  const playerFacesDlc =
    findAsset((a) => typeof a.name === "string" && /player-faces-dlc\.zip$/i.test(a.name)) ??
    FALLBACK_DLC_ASSETS[PACK_PLAYER_FACES];
  const clubKitsDlc =
    findAsset((a) => typeof a.name === "string" && /club-kits-dlc\.zip$/i.test(a.name)) ??
    FALLBACK_DLC_ASSETS[PACK_CLUB_KITS];
  const clubAnthemsDlc =
    findAsset((a) => typeof a.name === "string" && /club-anthems-dlc\.zip$/i.test(a.name)) ??
    FALLBACK_DLC_ASSETS[PACK_CLUB_ANTHEMS];
  const clubChantsDlc =
    findAsset((a) => typeof a.name === "string" && /club-chants-dlc\.zip$/i.test(a.name)) ??
    FALLBACK_DLC_ASSETS[PACK_CLUB_CHANTS];

  return {
    tagName,
    version: normalizeVersion(tagName),
    htmlUrl: data.html_url || GITHUB_RELEASES_PAGE_URL,
    publishedAt: data.published_at ?? null,
    windowsUpdateZip,
    windowsSetupExe,
    windowsMsi,
    playerFacesDlc,
    clubKitsDlc,
    clubAnthemsDlc,
    clubChantsDlc,
  };
}

async function fetchPwaVersionJson(): Promise<PwaVersionMetadata | null> {
  if (isTauri || typeof window === "undefined") return null;
  try {
    const res = await fetch(`./version.json?t=${Date.now()}`, { cache: "no-store" });
    if (!res.ok) return null;
    const data = (await res.json()) as Partial<PwaVersionMetadata> | null;
    if (!data?.version || !data?.buildId) return null;
    return {
      version: String(data.version),
      buildId: String(data.buildId),
      builtAt: data.builtAt ? String(data.builtAt) : undefined,
    };
  } catch {
    return null;
  }
}

async function probeServiceWorkerUpdate(): Promise<boolean> {
  if (isTauri || typeof navigator === "undefined" || !("serviceWorker" in navigator)) {
    return false;
  }
  try {
    const reg = await navigator.serviceWorker.getRegistration();
    if (!reg) return false;
    await reg.update().catch(() => {});
    return Boolean(reg.waiting);
  } catch {
    return false;
  }
}

export async function checkForUpdates(): Promise<UpdateCheckResult> {
  const checkedAt = new Date().toISOString();
  let release: GithubReleaseInfo | null = null;
  let error: string | null = null;

  const [releaseRes, pwaRemote, waitingServiceWorker] = await Promise.all([
    fetchGithubLatestRelease().catch((e) => {
      error = e instanceof Error ? e.message : String(e);
      return null;
    }),
    fetchPwaVersionJson(),
    probeServiceWorkerUpdate(),
  ]);
  release = releaseRes;

  const githubNewer = release ? compareSemver(release.version, APP_VERSION) > 0 : false;
  const pwaVersionNewer = pwaRemote ? compareSemver(pwaRemote.version, APP_VERSION) > 0 : false;
  const pwaBuildNewer =
    Boolean(pwaRemote) &&
    APP_BUILD_ID !== "dev" &&
    pwaRemote!.buildId !== APP_BUILD_ID;

  return {
    checkedAt,
    installedVersion: APP_VERSION,
    installedBuildId: APP_BUILD_ID,
    release,
    pwaRemote,
    waitingServiceWorker,
    hasAppUpdate: githubNewer || pwaVersionNewer,
    hasPwaBuildUpdate: pwaVersionNewer || pwaBuildNewer || waitingServiceWorker,
    error,
  };
}

/**
 * Aktualisiert die iPad- / Web-PWA sauber:
 * - Prüft und aktiviert einen wartenden Service Worker (`SKIP_WAITING`).
 * - Löscht ausschließlich `saison-pwa-*`-App-Shell-/WASM-Caches.
 * - Tastet NIEMALS `IndexedDB` (`fussball_saison_dlc`, Spielstände, Sammelkarten) oder `localStorage` an.
 * - Lädt die Seite neu.
 */
export async function applyPwaUpdateAndReload(): Promise<void> {
  if (isTauri || typeof window === "undefined") return;

  try {
    if ("serviceWorker" in navigator) {
      const reg = await navigator.serviceWorker.getRegistration();
      if (reg) {
        await reg.update().catch(() => {});
        if (reg.waiting) {
          reg.waiting.postMessage({ type: "SKIP_WAITING" });
        }
      }
    }
  } catch {
    // SW-Aktivierung darf Reload nicht verhindern.
  }

  try {
    if ("caches" in window) {
      const keys = await caches.keys();
      await Promise.all(
        keys
          .filter((key) => key.startsWith("saison-pwa-"))
          .map((key) => caches.delete(key)),
      );
    }
  } catch {
    // Cache-Löschung darf Reload nicht verhindern.
  }

  window.location.reload();
}
