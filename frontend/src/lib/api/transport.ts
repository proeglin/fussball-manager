// Transport-Schicht: Tauri-Commands (Desktop) oder WASM (Browser/PWA). Beide sprechen `sim_core::api::dispatch`.
export type Transport = (cmd: string, args: Record<string, unknown>) => Promise<unknown>;

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

const APP_BUILD_ID =
  typeof __APP_BUILD_ID__ === "string" && __APP_BUILD_ID__.length > 0 ? __APP_BUILD_ID__ : "dev";
const SELF_HEAL_STORAGE_KEY = "saison_wasm_self_heal_build";

let selfHealStarted = false;

async function triggerStaleWasmSelfHeal(): Promise<void> {
  if (selfHealStarted || typeof window === "undefined") return;
  try {
    if (window.sessionStorage.getItem(SELF_HEAL_STORAGE_KEY) === APP_BUILD_ID) {
      return;
    }
    window.sessionStorage.setItem(SELF_HEAL_STORAGE_KEY, APP_BUILD_ID);
  } catch {
    // sessionStorage kann im privaten Modus blockiert sein -> trotzdem genau einmal in dieser Laufzeit versuchen.
  }
  selfHealStarted = true;
  try {
    if ("caches" in window) {
      const keys = await caches.keys();
      await Promise.all(keys.map((key) => caches.delete(key)));
    }
    if ("serviceWorker" in navigator) {
      const regs = await navigator.serviceWorker.getRegistrations();
      await Promise.all(regs.map((reg) => reg.unregister()));
    }
  } catch {
    // Ignorieren, wir laden die Seite trotzdem einmal sauber neu.
  }
  window.location.reload();
}

export async function tauriInvoke<R>(command: string, args: Record<string, unknown> = {}): Promise<R> {
  const { invoke } = await import("@tauri-apps/api/core");
  return invoke<R>(command, args);
}

const tauriTransport: Transport = async (cmd, args) => tauriInvoke("sim_call", { cmd, args });

let wasmCall: Promise<(cmd: string, args: string) => string> | null = null;

const wasmTransport: Transport = async (cmd, args) => {
  // Wird per `npm run wasm` (wasm-pack) nach public/wasm/ gebaut.
  wasmCall ??= (async () => {
    const baseUrl = new URL(import.meta.env.BASE_URL, document.baseURI);
    const versionQuery = `?v=${encodeURIComponent(APP_BUILD_ID)}`;
    const jsUrl = new URL(`wasm/sim_wasm.js${versionQuery}`, baseUrl).href;
    const wasmUrl = new URL(`wasm/sim_wasm_bg.wasm${versionQuery}`, baseUrl).href;
    const mod = await import(/* @vite-ignore */ jsUrl);
    await mod.default({ module_or_path: wasmUrl });
    return mod.call as (cmd: string, args: string) => string;
  })().catch((e) => {
    wasmCall = null;
    throw new Error(`WASM-Kern nicht verfügbar (npm run wasm ausführen?): ${e}`);
  });
  const call = await wasmCall;
  try {
    return JSON.parse(call(cmd, JSON.stringify(args)));
  } catch (err) {
    const msg = String(err);
    if (msg.includes("Unbekannter Befehl")) {
      void triggerStaleWasmSelfHeal();
    }
    throw err;
  }
};

export const transport: Transport = isTauri ? tauriTransport : wasmTransport;
export const backendName = isTauri ? "tauri" : "wasm";
