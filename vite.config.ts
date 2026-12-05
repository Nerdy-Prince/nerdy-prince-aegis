import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri recommends a fixed dev port so the shell can point at it reliably.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
  },
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    target: "es2021",
    minify: "esbuild",
    sourcemap: false,
    chunkSizeWarningLimit: 900,
    rollupOptions: {
      output: {
        manualChunks: {
          three: ["three"],
          motion: ["gsap"],
        },
      },
    },
  },
});
