import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { fileURLToPath } from "node:url";

const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: {
      "@shared": fileURLToPath(new URL("../../shared", import.meta.url)),
    },
  },
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    fs: {
      allow: [fileURLToPath(new URL("../..", import.meta.url))],
    },
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    // WebView2 Evergreen é Chromium; alvo conservador para máquinas com runtime mais antigo.
    target: "chrome110",
    sourcemap: false,
  },
});
