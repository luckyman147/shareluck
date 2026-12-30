import { defineConfig } from "vite";

// GitHub Pages serves this repository under /shareluck/. Netlify serves it at the root: see netlify.toml.
export default defineConfig({ base: process.env.SITE_BASE ?? "/shareluck/", build: { chunkSizeWarningLimit: 700 } });
