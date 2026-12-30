import { defineConfig } from "vite";

// GitHub Pages serves this repository under /shareluck/.
export default defineConfig({ base: "/shareluck/", build: { chunkSizeWarningLimit: 700 } });
