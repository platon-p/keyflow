import { defineConfig } from "vite";
import react, { reactCompilerPreset } from "@vitejs/plugin-react";
import babel from "@rolldown/plugin-babel";
import process from "node:process";
import { fileURLToPath } from "node:url";

const host = process.env.TAURI_DEV_HOST;
// Keep the Vite port in sync with the Tauri dev URL in scripts/dev.
const port = Number(process.env.KEYFLOW_DEV_PORT ?? 1420);

export default defineConfig(() => ({
  plugins: [react(), babel({ presets: [reactCompilerPreset()] })],

  // Keep Rust errors visible in `tauri dev`.
  clearScreen: false,
  server: {
    port,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: port + 1 } : undefined,
    watch: { ignored: ["**/src-tauri/**"] },
  },
  // Pages: the launcher panel, the drag alignment guides window, the Settings window, toasts and
  // the Notes window.
  build: {
    rolldownOptions: {
      input: {
        main: fileURLToPath(new URL("index.html", import.meta.url)),
        guides: fileURLToPath(new URL("guides.html", import.meta.url)),
        settings: fileURLToPath(new URL("settings.html", import.meta.url)),
        toast: fileURLToPath(new URL("toast.html", import.meta.url)),
        notes: fileURLToPath(new URL("notes.html", import.meta.url)),
      },
    },
  },
}));
