import { defineConfig, loadEnv, type Plugin } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";
import { computeBuildId, stampServiceWorker } from "./scripts/sw-build.mjs";

function swVersionPlugin(buildId: string): Plugin {
  let outDir = "dist";
  return {
    name: "stamp-service-worker",
    configResolved(config) {
      outDir = config.build.outDir;
    },
    closeBundle() {
      stampServiceWorker(outDir, buildId);
    },
  };
}

// Relative Basis "./" funktioniert fuer Tauri, Root-Hosting ("/") und Subpath-Hosting (z. B. GitHub Pages "/<repo>/").
// Optional ueber VITE_BASE_PATH ueberschreibbar.
export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, ".", "VITE_");
  const base = env.VITE_BASE_PATH || "./";
  const buildId = computeBuildId();

  return {
    base,
    define: {
      __APP_BUILD_ID__: JSON.stringify(buildId),
    },
    plugins: [tailwindcss(), svelte(), swVersionPlugin(buildId)],
    clearScreen: false,
    server: { port: 1420, strictPort: true },
  };
});
