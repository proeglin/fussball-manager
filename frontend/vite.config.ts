import { defineConfig, loadEnv } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import tailwindcss from "@tailwindcss/vite";

// Relative Basis "./" funktioniert fuer Tauri, Root-Hosting ("/") und Subpath-Hosting (z. B. GitHub Pages "/<repo>/").
// Optional ueber VITE_BASE_PATH ueberschreibbar.
export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, ".", "VITE_");
  const base = env.VITE_BASE_PATH || "./";

  return {
    base,
    plugins: [tailwindcss(), svelte()],
    clearScreen: false,
    server: { port: 1420, strictPort: true },
  };
});
