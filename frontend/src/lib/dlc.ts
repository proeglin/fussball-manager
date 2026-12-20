// Einheitlicher DLC-Service für Tauri Desktop (`dlc://`-Protokoll + Dateisystem)
// und Browser/iPad-PWA (IndexedDB `fussball_saison_dlc` + ObjectURL-Cache).
//
// Wenn ein DLC-Paket nicht installiert ist, liefern die URL-Helfer sauber `null`,
// sodass `PlayerAvatar.svelte` nahtlos auf Cartoons / Initialen zurückfällt (0 404s).

import { derived, get, writable } from "svelte/store";
import { isTauri, tauriInvoke } from "./api/transport";
import {
  getBrowserDlcStatuses,
  getCachedBrowserAssetUrl,
  importBrowserDlcZip,
  loadBrowserAssetUrl,
  removeBrowserDlcPack,
  type DlcImportProgress,
  type DlcPackStatus,
} from "./dlcStorage";
import clubKitsRaw from "./clubKits.json";
import playerFmIdsRaw from "./playerFmIds.json";

export type { DlcImportProgress, DlcPackStatus };

interface PlayerFmIdMap {
  byApiId: Record<string, string>;
  byNameDob: Record<string, string>;
}

export interface ClubKitEntry {
  fm_id: number;
  home: boolean;
  away: boolean;
}

export type KitVariant = "home" | "away";

const playerFmIds = playerFmIdsRaw as PlayerFmIdMap;
const clubKits = clubKitsRaw as Record<string, ClubKitEntry>;

export const PACK_PLAYER_FACES = "player-faces";
export const PACK_CLUB_KITS = "club-kits";

export const dlcPacks = writable<DlcPackStatus[]>([
  {
    pack_id: PACK_PLAYER_FACES,
    name: "FM27 HD-Spielerbilder",
    installed: false,
    version: null,
    release_tag: null,
    file_count: 0,
    total_bytes: 0,
    installed_at: null,
  },
  {
    pack_id: PACK_CLUB_KITS,
    name: "FM27 HD-Trikots",
    installed: false,
    version: null,
    release_tag: null,
    file_count: 0,
    total_bytes: 0,
    installed_at: null,
  },
]);

/** Monoton steigende Revision, damit Komponenten nach Import/Remove sofort neu rendern. */
export const dlcRevision = writable<number>(0);

export const playerFacesInstalled = derived(dlcPacks, ($packs) =>
  $packs.some((p) => p.pack_id === PACK_PLAYER_FACES && p.installed),
);

export const clubKitsInstalled = derived(dlcPacks, ($packs) =>
  $packs.some((p) => p.pack_id === PACK_CLUB_KITS && p.installed),
);

let initialized = false;

function buildTauriDlcUrl(packId: string, relPath: string, rev: number): string {
  const isWindows =
    typeof navigator !== "undefined" && /windows/i.test(navigator.userAgent ?? "");
  const origin = isWindows ? "http://dlc.localhost" : "dlc://localhost";
  return `${origin}/${packId}/${relPath}?r=${rev}`;
}

function normalizeNameForLookup(raw: string): string {
  return raw
    .replace(/[øØ]/g, "o")
    .replace(/[łŁ]/g, "l")
    .replace(/[đĐðÐ]/g, "d")
    .replace(/ß/g, "ss")
    .replace(/[æÆ]/g, "ae")
    .replace(/[œŒ]/g, "oe")
    .replace(/[ıİ]/g, "i")
    .normalize("NFKD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
}

/** Ermittelt die FM27-UID eines Spielers über `api_id` oder Fallback `name|dob`. */
export function resolvePlayerFmUid(
  apiId?: string | null,
  name?: string | null,
  born?: string | null,
): string | null {
  if (apiId) {
    const uid = playerFmIds.byApiId[apiId];
    if (uid) return uid;
  }
  if (name && born) {
    const key = `${normalizeNameForLookup(name)}|${born}`;
    const uid = playerFmIds.byNameDob[key];
    if (uid) return uid;
  }
  return null;
}

/** Liefert alle bekannten FM27-Spieler-UIDs (für den Desktop-Ordner-Import). */
export function getAllExpectedPlayerFmUids(): string[] {
  return Array.from(
    new Set([
      ...Object.values(playerFmIds.byApiId),
      ...Object.values(playerFmIds.byNameDob),
    ]),
  );
}

export function getExpectedPlayerFaceCount(): number {
  return Object.keys(playerFmIds.byApiId).length;
}

/** Ermittelt die FM27-Trikot-Metadaten für einen Verein anhand des internen Vereinsnamens. */
export function resolveClubKitInfo(clubName?: string | null): ClubKitEntry | null {
  if (!clubName) return null;
  return clubKits[clubName] ?? null;
}

/** Prüft, ob für einen Verein ein Heim- oder Auswärtstrikot im DLC existiert. */
export function hasClubKit(clubName?: string | null, variant?: KitVariant): boolean {
  const entry = resolveClubKitInfo(clubName);
  if (!entry) return false;
  if (!variant) return entry.home || entry.away;
  return variant === "home" ? entry.home : entry.away;
}

/** Liefert alle FM27-Club-IDs mit verfügbaren Trikots (für den Desktop-Ordner-Import). */
export function getAllExpectedClubKitFmIds(): string[] {
  const ids = new Set<string>();
  for (const entry of Object.values(clubKits)) {
    if (entry.home || entry.away) {
      ids.add(String(entry.fm_id));
    }
  }
  return Array.from(ids);
}

export function getExpectedClubKitCounts(): { clubs: number; kits: number; home: number; away: number } {
  let clubs = 0;
  let home = 0;
  let away = 0;
  for (const entry of Object.values(clubKits)) {
    if (entry.home) home += 1;
    if (entry.away) away += 1;
    if (entry.home || entry.away) clubs += 1;
  }
  return { clubs, kits: home + away, home, away };
}

function clubKitRelPath(clubName: string | null | undefined, variant: KitVariant): string | null {
  const entry = resolveClubKitInfo(clubName);
  if (!entry) return null;
  if (variant === "home" && !entry.home) return null;
  if (variant === "away" && !entry.away) return null;
  return `kits/${entry.fm_id}_${variant}.png`;
}

/** Synchroner URL-Check für Vereins-Trikots (Tauri sofort, Browser aus ObjectURL-Cache). */
export function getClubKitUrlSync(
  clubName: string | null | undefined,
  variant: KitVariant,
  installed: boolean,
  rev: number,
): string | null {
  if (!installed) return null;
  const relPath = clubKitRelPath(clubName, variant);
  if (!relPath) return null;
  if (isTauri) {
    return buildTauriDlcUrl(PACK_CLUB_KITS, relPath, rev);
  }
  return getCachedBrowserAssetUrl(PACK_CLUB_KITS, relPath);
}

/** Lädt im Browser/PWA-Modus die Trikot-PNG-ObjectURL aus IndexedDB; in Tauri sofortige Protokoll-URL. */
export async function getClubKitUrl(
  clubName: string | null | undefined,
  variant: KitVariant,
): Promise<string | null> {
  const installed = get(clubKitsInstalled);
  const rev = get(dlcRevision);
  if (!installed) return null;
  const relPath = clubKitRelPath(clubName, variant);
  if (!relPath) return null;
  if (isTauri) {
    return buildTauriDlcUrl(PACK_CLUB_KITS, relPath, rev);
  }
  return loadBrowserAssetUrl(PACK_CLUB_KITS, relPath);
}

/** Synchroner URL-Check für Tauri (sofort) oder bereits gecachte Browser-ObjectURLs. */
export function getPlayerFaceUrlSync(fmUid: string | null, installed: boolean, rev: number): string | null {
  if (!installed || !fmUid) return null;
  const relPath = `players/${fmUid}.png`;
  if (isTauri) {
    return buildTauriDlcUrl(PACK_PLAYER_FACES, relPath, rev);
  }
  return getCachedBrowserAssetUrl(PACK_PLAYER_FACES, relPath);
}

/** Lädt im Browser/PWA-Modus die PNG-ObjectURL aus IndexedDB; in Tauri sofortige Protokoll-URL. */
export async function getPlayerFaceUrl(fmUid: string | null): Promise<string | null> {
  const installed = get(playerFacesInstalled);
  const rev = get(dlcRevision);
  if (!installed || !fmUid) return null;
  const relPath = `players/${fmUid}.png`;
  if (isTauri) {
    return buildTauriDlcUrl(PACK_PLAYER_FACES, relPath, rev);
  }
  return loadBrowserAssetUrl(PACK_PLAYER_FACES, relPath);
}

export async function refreshDlcStatus(): Promise<DlcPackStatus[]> {
  try {
    const packs = isTauri
      ? await tauriInvoke<DlcPackStatus[]>("dlc_status")
      : await getBrowserDlcStatuses();
    dlcPacks.set(packs);
    dlcRevision.update((n) => n + 1);
    initialized = true;
    return packs;
  } catch {
    initialized = true;
    return get(dlcPacks);
  }
}

export async function initDlc(): Promise<void> {
  if (initialized) return;
  await refreshDlcStatus();
}

export async function pickDlcZipPath(): Promise<string | null> {
  if (!isTauri) return null;
  return tauriInvoke<string | null>("dlc_pick_zip_file");
}

export async function pickDlcFolderPath(): Promise<string | null> {
  if (!isTauri) return null;
  return tauriInvoke<string | null>("dlc_pick_folder");
}

export interface DlcDownloadProgress {
  pack_id: string;
  phase: "downloading" | "extracting";
  downloaded_bytes: number;
  total_bytes: number | null;
  percent: number | null;
}

export async function importDlcZipPath(
  zipPath: string,
  releaseTag?: string | null,
): Promise<DlcPackStatus> {
  if (!isTauri) {
    throw new Error("Pfad-Import ist nur in der Desktop-App verfügbar.");
  }
  const status = await tauriInvoke<DlcPackStatus>("dlc_import_zip", {
    zipPath,
    releaseTag: releaseTag ?? null,
  });
  await refreshDlcStatus();
  return status;
}

export async function downloadDlcLatest(
  packId: string,
  downloadUrl: string,
  releaseTag: string | null,
  onProgress?: (p: DlcDownloadProgress) => void,
): Promise<DlcPackStatus> {
  if (!isTauri) {
    throw new Error("Direkter DLC-Download ist nur in der Desktop-App verfügbar.");
  }
  let unlisten: (() => void) | null = null;
  try {
    if (onProgress) {
      const { listen } = await import("@tauri-apps/api/event");
      unlisten = await listen<DlcDownloadProgress>("dlc-download-progress", (event) => {
        if (event.payload && event.payload.pack_id === packId) {
          onProgress(event.payload);
        }
      });
    }
    const status = await tauriInvoke<DlcPackStatus>("dlc_download_latest", {
      packId,
      downloadUrl,
      releaseTag: releaseTag ?? null,
    });
    await refreshDlcStatus();
    return status;
  } finally {
    if (unlisten) {
      unlisten();
    }
  }
}

export async function importDlcZipFile(
  file: File,
  onProgress?: (p: DlcImportProgress) => void,
  releaseTag?: string | null,
): Promise<DlcPackStatus> {
  const status = await importBrowserDlcZip(file, onProgress, releaseTag);
  await refreshDlcStatus();
  return status;
}

export async function importDlcLocalFolder(
  packId: string,
  sourceDir: string,
): Promise<DlcPackStatus> {
  if (!isTauri) {
    throw new Error("Lokaler Ordner-Import ist nur in der Desktop-App verfügbar.");
  }
  const expectedIds =
    packId === PACK_PLAYER_FACES
      ? getAllExpectedPlayerFmUids()
      : packId === PACK_CLUB_KITS
        ? getAllExpectedClubKitFmIds()
        : [];
  const status = await tauriInvoke<DlcPackStatus>("dlc_import_local_dir", {
    packId,
    sourceDir,
    expectedIds,
  });
  await refreshDlcStatus();
  return status;
}

export async function removeDlcPack(packId: string): Promise<DlcPackStatus[]> {
  const packs = isTauri
    ? await tauriInvoke<DlcPackStatus[]>("dlc_remove", { packId })
    : await removeBrowserDlcPack(packId);
  dlcPacks.set(packs);
  dlcRevision.update((n) => n + 1);
  return packs;
}

export function formatBytesMiB(bytes: number): string {
  if (!bytes || bytes <= 0) return "0 MiB";
  const mib = bytes / (1024 * 1024);
  return mib >= 10 ? `${mib.toFixed(1).replace(".", ",")} MiB` : `${mib.toFixed(2).replace(".", ",")} MiB`;
}
