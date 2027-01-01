import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Relative URLs, so the same build works from `gp serve`, Tauri and a static host.
export default defineConfig({ base: "./", plugins: [react()], build: { chunkSizeWarningLimit: 1200 } });
