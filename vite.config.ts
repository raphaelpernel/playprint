import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [
    react(),
    {
      // A cover that never answers, for the preview only.
      name: "silent-cover",
      configureServer: (server) => void server.middlewares.use("/never-answers", () => undefined),
    },
  ],
  clearScreen: false,
  // The contrast test reads the real colours.
  test: { css: true },
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"] },
  },
});
