// Browser / iPad-PWA DLC-Speicher auf dedizierter IndexedDB (`fussball_saison_dlc`).
// Eigene Datenbank vermeidet jedes Schema-Upgrade-Risiko an der Spielstand-DB.

export interface DlcPackStatus {
  pack_id: string;
  name: string;
  installed: boolean;
  version: string | null;
  release_tag?: string | null;
  file_count: number;
  total_bytes: number;
  installed_at: string | null;
}

export interface DlcImportProgress {
  phase: "reading" | "extracting" | "saving" | "downloading";
  current: number;
  total: number;
}

interface StoredPackRecord {
  pack_id: string;
  name: string;
  version: string;
  release_tag?: string | null;
  file_count: number;
  total_bytes: number;
  installed_at: string;
}

interface StoredAssetRecord {
  key: string; // `${pack_id}/${rel_path}`
  pack_id: string;
  blob: Blob;
}

const DLC_DB_NAME = "fussball_saison_dlc";
const DLC_DB_VERSION = 1;
const STORE_PACKS = "packs";
const STORE_ASSETS = "assets";

const KNOWN_PACKS: ReadonlyArray<{ pack_id: string; name: string }> = [
  { pack_id: "player-faces", name: "FM27 HD-Spielerbilder" },
  { pack_id: "club-kits", name: "FM27 HD-Trikots" },
  { pack_id: "club-anthems", name: "Stadion-Hymnen & SFX" },
  { pack_id: "club-chants", name: "Stadion-Fangesänge" },
];

let dbPromise: Promise<IDBDatabase> | null = null;
const objectUrlCache = new Map<string, string>();
const inflightAssetLoads = new Map<string, Promise<string | null>>();

function openDlcDb(): Promise<IDBDatabase> {
  if (typeof indexedDB === "undefined") {
    return Promise.reject(new Error("IndexedDB ist in diesem Browser nicht verfügbar."));
  }
  dbPromise ??= new Promise<IDBDatabase>((resolve, reject) => {
    const req = indexedDB.open(DLC_DB_NAME, DLC_DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(STORE_PACKS)) {
        db.createObjectStore(STORE_PACKS, { keyPath: "pack_id" });
      }
      if (!db.objectStoreNames.contains(STORE_ASSETS)) {
        const store = db.createObjectStore(STORE_ASSETS, { keyPath: "key" });
        store.createIndex("by_pack", "pack_id", { unique: false });
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => {
      dbPromise = null;
      reject(req.error ?? new Error("DLC-IndexedDB konnte nicht geöffnet werden."));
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

function txDone(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error("IndexedDB-Transaktion fehlgeschlagen"));
    tx.onabort = () => reject(tx.error ?? new Error("IndexedDB-Transaktion abgebrochen"));
  });
}

function isValidIdent(s: string): boolean {
  return /^[a-z0-9_-]{1,64}$/.test(s);
}

const ALLOWED_ASSET_EXTS = [".png", ".m4a", ".mp3"] as const;

function mimeTypeForAssetPath(relPath: string): string {
  if (relPath.endsWith(".png")) return "image/png";
  if (relPath.endsWith(".m4a")) return "audio/mp4";
  if (relPath.endsWith(".mp3")) return "audio/mpeg";
  return "application/octet-stream";
}

function validateRelativeAssetPath(relPath: string): string {
  if (!relPath || relPath.startsWith("/") || relPath.includes("\\")) {
    throw new Error(`Ungültiger DLC-Asset-Pfad: ${relPath}`);
  }
  const segs = relPath.split("/");
  if (segs.length === 0 || segs.length > 4) {
    throw new Error(`Ungültige Pfadtiefe im DLC-Asset: ${relPath}`);
  }
  for (let i = 0; i < segs.length; i++) {
    const seg = segs[i];
    if (!seg || seg === "." || seg === "..") {
      throw new Error(`Path-Traversal im DLC-Asset erkannt: ${relPath}`);
    }
    if (i === segs.length - 1) {
      const matchedExt = ALLOWED_ASSET_EXTS.find((ext) => seg.endsWith(ext));
      if (!matchedExt) {
        throw new Error(`Nur .png-, .m4a- und .mp3-Dateien im DLC erlaubt: ${relPath}`);
      }
      const stem = seg.slice(0, -matchedExt.length);
      if (!isValidIdent(stem)) {
        throw new Error(`Ungültiger Asset-Dateiname: ${relPath}`);
      }
    } else if (!isValidIdent(seg)) {
      throw new Error(`Ungültiger Verzeichnisname im DLC-Asset: ${relPath}`);
    }
  }
  return relPath;
}

// ---------------------------------------------------------------------------
// Leichtgewichtiger ZIP-Parser (ZIP_STORED = 0 + DEFLATE = 8 via DecompressionStream)
// ---------------------------------------------------------------------------

interface ZipEntry {
  name: string;
  method: number;
  compressedSize: number;
  uncompressedSize: number;
  localHeaderOffset: number;
}

function parseZipCentralDirectory(bytes: Uint8Array): ZipEntry[] {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (bytes.byteLength < 22) {
    throw new Error("Ungültiges ZIP-Archiv (Datei zu klein).");
  }
  const minPos = Math.max(0, bytes.byteLength - 65557);
  let eocdPos = -1;
  for (let i = bytes.byteLength - 22; i >= minPos; i--) {
    if (
      bytes[i] === 0x50 &&
      bytes[i + 1] === 0x4b &&
      bytes[i + 2] === 0x05 &&
      bytes[i + 3] === 0x06
    ) {
      const commentLen = view.getUint16(i + 20, true);
      if (i + 22 + commentLen === bytes.byteLength) {
        eocdPos = i;
        break;
      }
    }
  }
  if (eocdPos < 0) {
    throw new Error("ZIP End-of-Central-Directory nicht gefunden.");
  }
  const cdSize = view.getUint32(eocdPos + 12, true);
  const cdOffset = view.getUint32(eocdPos + 16, true);
  if (cdOffset + cdSize > bytes.byteLength) {
    throw new Error("ZIP Central Directory außerhalb der Dateigrenzen.");
  }

  const decoder = new TextDecoder("utf-8");
  const entries: ZipEntry[] = [];
  let pos = cdOffset;
  const cdEnd = cdOffset + cdSize;
  while (pos + 46 <= cdEnd) {
    if (
      bytes[pos] !== 0x50 ||
      bytes[pos + 1] !== 0x4b ||
      bytes[pos + 2] !== 0x01 ||
      bytes[pos + 3] !== 0x02
    ) {
      break;
    }
    const method = view.getUint16(pos + 10, true);
    const compressedSize = view.getUint32(pos + 20, true);
    const uncompressedSize = view.getUint32(pos + 24, true);
    const nameLen = view.getUint16(pos + 28, true);
    const extraLen = view.getUint16(pos + 30, true);
    const commentLen = view.getUint16(pos + 32, true);
    const localHeaderOffset = view.getUint32(pos + 42, true);
    const name = decoder.decode(bytes.subarray(pos + 46, pos + 46 + nameLen));
    entries.push({
      name,
      method,
      compressedSize,
      uncompressedSize,
      localHeaderOffset,
    });
    pos += 46 + nameLen + extraLen + commentLen;
  }
  return entries;
}

async function readZipEntryData(bytes: Uint8Array, entry: ZipEntry): Promise<Uint8Array> {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const off = entry.localHeaderOffset;
  if (
    off + 30 > bytes.byteLength ||
    bytes[off] !== 0x50 ||
    bytes[off + 1] !== 0x4b ||
    bytes[off + 2] !== 0x03 ||
    bytes[off + 3] !== 0x04
  ) {
    throw new Error(`Ungültiger ZIP Local Header für ${entry.name}`);
  }
  const nameLen = view.getUint16(off + 26, true);
  const extraLen = view.getUint16(off + 28, true);
  const dataStart = off + 30 + nameLen + extraLen;
  const slice = bytes.subarray(dataStart, dataStart + entry.compressedSize);

  if (entry.method === 0) {
    return slice;
  }
  if (entry.method === 8) {
    if (typeof DecompressionStream === "undefined") {
      throw new Error("DEFLATE-ZIP wird von diesem Browser nicht unterstützt (DecompressionStream fehlt).");
    }
    const ds = new DecompressionStream("deflate-raw");
    const writer = ds.writable.getWriter();
    await writer.write(new Uint8Array(slice));
    await writer.close();
    const outBuf = await new Response(ds.readable).arrayBuffer();
    return new Uint8Array(outBuf);
  }
  throw new Error(`Nicht unterstützte ZIP-Kompression (${entry.method}) für ${entry.name}`);
}

export async function getBrowserDlcStatuses(): Promise<DlcPackStatus[]> {
  try {
    const db = await openDlcDb();
    const tx = db.transaction(STORE_PACKS, "readonly");
    const stored = (await idbReq(tx.objectStore(STORE_PACKS).getAll())) as StoredPackRecord[];
    const byId = new Map(stored.map((p) => [p.pack_id, p]));
    return KNOWN_PACKS.map(({ pack_id, name }) => {
      const rec = byId.get(pack_id);
      if (!rec) {
        return {
          pack_id,
          name,
          installed: false,
          version: null,
          release_tag: null,
          file_count: 0,
          total_bytes: 0,
          installed_at: null,
        };
      }
      return {
        pack_id,
        name: rec.name || name,
        installed: true,
        version: rec.version,
        release_tag: rec.release_tag ?? null,
        file_count: rec.file_count,
        total_bytes: rec.total_bytes,
        installed_at: rec.installed_at,
      };
    });
  } catch {
    return KNOWN_PACKS.map(({ pack_id, name }) => ({
      pack_id,
      name,
      installed: false,
      version: null,
      release_tag: null,
      file_count: 0,
      total_bytes: 0,
      installed_at: null,
    }));
  }
}

export async function removeBrowserDlcPack(packId: string): Promise<DlcPackStatus[]> {
  if (!isValidIdent(packId)) {
    throw new Error(`Ungültige DLC-Pack-ID: ${packId}`);
  }
  // ObjectURLs für dieses Pack freigeben
  const prefix = `${packId}/`;
  for (const [key, url] of objectUrlCache.entries()) {
    if (key.startsWith(prefix)) {
      URL.revokeObjectURL(url);
      objectUrlCache.delete(key);
    }
  }
  const db = await openDlcDb();
  const tx = db.transaction([STORE_PACKS, STORE_ASSETS], "readwrite");
  tx.objectStore(STORE_PACKS).delete(packId);
  const idx = tx.objectStore(STORE_ASSETS).index("by_pack");
  const keys = (await idbReq(idx.getAllKeys(packId))) as IDBValidKey[];
  const assetsStore = tx.objectStore(STORE_ASSETS);
  for (const k of keys) {
    assetsStore.delete(k);
  }
  await txDone(tx);
  return getBrowserDlcStatuses();
}

export async function importBrowserDlcZip(
  file: File,
  onProgress?: (p: DlcImportProgress) => void,
  releaseTag?: string | null,
): Promise<DlcPackStatus> {
  onProgress?.({ phase: "reading", current: 0, total: 1 });
  const buf = await file.arrayBuffer();
  const bytes = new Uint8Array(buf);
  const entries = parseZipCentralDirectory(bytes);

  const manifestEntry = entries.find((e) => e.name === "manifest.json");
  if (!manifestEntry) {
    throw new Error("DLC-ZIP enthält keine manifest.json.");
  }
  const manifestRaw = await readZipEntryData(bytes, manifestEntry);
  const manifest = JSON.parse(new TextDecoder("utf-8").decode(manifestRaw)) as {
    pack_id?: string;
    name?: string;
    version?: string;
    release_tag?: string | null;
  };
  const packId = manifest.pack_id ?? "";
  if (!isValidIdent(packId)) {
    throw new Error(`Ungültige pack_id in manifest.json: ${packId}`);
  }

  const assetEntries = entries.filter((e) => e.name !== "manifest.json" && !e.name.endsWith("/"));
  if (assetEntries.length === 0) {
    throw new Error("DLC-ZIP enthält keine gültigen DLC-Assets.");
  }
  // Pfade vorab komplett validieren
  for (const entry of assetEntries) {
    validateRelativeAssetPath(entry.name);
  }

  // Vorherige Assets dieses Pakets entfernen
  await removeBrowserDlcPack(packId);

  const db = await openDlcDb();
  const BATCH_SIZE = 200;
  let written = 0;
  let totalBytes = 0;

  for (let start = 0; start < assetEntries.length; start += BATCH_SIZE) {
    const batch = assetEntries.slice(start, start + BATCH_SIZE);
    const decoded: StoredAssetRecord[] = [];
    for (const entry of batch) {
      const data = await readZipEntryData(bytes, entry);
      totalBytes += data.byteLength;
      const copy = new Uint8Array(data.byteLength);
      copy.set(data);
      decoded.push({
        key: `${packId}/${entry.name}`,
        pack_id: packId,
        blob: new Blob([copy], { type: mimeTypeForAssetPath(entry.name) }),
      });
    }
    const tx = db.transaction(STORE_ASSETS, "readwrite");
    const store = tx.objectStore(STORE_ASSETS);
    for (const rec of decoded) {
      store.put(rec);
    }
    await txDone(tx);
    written += decoded.length;
    onProgress?.({ phase: "saving", current: written, total: assetEntries.length });
  }

  const installedAt = new Date().toISOString();
  const resolvedTag = (releaseTag?.trim() || manifest.release_tag?.trim() || null) as string | null;
  const packRecord: StoredPackRecord = {
    pack_id: packId,
    name: manifest.name || KNOWN_PACKS.find((p) => p.pack_id === packId)?.name || packId,
    version: manifest.version || "1.0.0",
    release_tag: resolvedTag,
    file_count: written,
    total_bytes: totalBytes,
    installed_at: installedAt,
  };
  const tx = db.transaction(STORE_PACKS, "readwrite");
  tx.objectStore(STORE_PACKS).put(packRecord);
  await txDone(tx);

  return {
    pack_id: packRecord.pack_id,
    name: packRecord.name,
    installed: true,
    version: packRecord.version,
    release_tag: packRecord.release_tag ?? null,
    file_count: packRecord.file_count,
    total_bytes: packRecord.total_bytes,
    installed_at: packRecord.installed_at,
  };
}

export function getCachedBrowserAssetUrl(packId: string, relPath: string): string | null {
  return objectUrlCache.get(`${packId}/${relPath}`) ?? null;
}

export async function loadBrowserAssetUrl(packId: string, relPath: string): Promise<string | null> {
  const key = `${packId}/${relPath}`;
  const cached = objectUrlCache.get(key);
  if (cached) return cached;
  const pending = inflightAssetLoads.get(key);
  if (pending) return pending;

  const task = (async () => {
    try {
      const db = await openDlcDb();
      const tx = db.transaction(STORE_ASSETS, "readonly");
      const rec = (await idbReq(tx.objectStore(STORE_ASSETS).get(key))) as
        | StoredAssetRecord
        | undefined;
      if (!rec?.blob) return null;
      const url = URL.createObjectURL(rec.blob);
      objectUrlCache.set(key, url);
      return url;
    } catch {
      return null;
    } finally {
      inflightAssetLoads.delete(key);
    }
  })();
  inflightAssetLoads.set(key, task);
  return task;
}

/** Lädt im Browser/PWA-Modus ein DLC-Asset direkt als ArrayBuffer aus IndexedDB (ohne Blob-URL-Leak). */
export async function loadBrowserAssetArrayBuffer(
  packId: string,
  relPath: string,
): Promise<ArrayBuffer | null> {
  const key = `${packId}/${relPath}`;
  try {
    const db = await openDlcDb();
    const tx = db.transaction(STORE_ASSETS, "readonly");
    const rec = (await idbReq(tx.objectStore(STORE_ASSETS).get(key))) as
      | StoredAssetRecord
      | undefined;
    if (!rec?.blob) return null;
    return await rec.blob.arrayBuffer();
  } catch {
    return null;
  }
}
