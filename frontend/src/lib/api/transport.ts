// Transport-Schicht: Tauri-Commands (Desktop) oder WASM (Browser/PWA). Beide sprechen `sim_core::api::dispatch`.
export type Transport = (cmd: string, args: Record<string, unknown>) => Promise<unknown>;

export const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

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
    const url = new URL("wasm/sim_wasm.js", baseUrl).href;
    const mod = await import(/* @vite-ignore */ url);
    await mod.default();
    return mod.call as (cmd: string, args: string) => string;
  })().catch((e) => {
    wasmCall = null;
    throw new Error(`WASM-Kern nicht verfügbar (npm run wasm ausführen?): ${e}`);
  });
  const call = await wasmCall;
  return JSON.parse(call(cmd, JSON.stringify(args)));
};

export const transport: Transport = isTauri ? tauriTransport : wasmTransport;
export const backendName = isTauri ? "tauri" : "wasm";
