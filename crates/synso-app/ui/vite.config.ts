import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";

// Tauri-tailored Vite options (same shape as the official template):
// no clearScreen so Rust errors stay visible, and a fixed port because
// tauri.conf.json's devUrl expects one. Multi-page build: the main
// dashboard (index.html) and the quick search window (quick.html, the
// "quick" webview in tauri.conf.json) build as separate entries.
export default defineConfig({
  plugins: [svelte()],
  // vitest 下把 `svelte` 解析到客户端入口(node 条件默认给 server 版,
  // mount() 不可用)——svelte 官方测试文档的推荐配置
  resolve: process.env.VITEST
    ? {
        conditions: ["browser"],
      }
    : undefined,
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: "127.0.0.1",
  },
  watch: {
    // Never watch the Rust side or the build output.
    ignored: ["**/target/**", "**/src/**.rs"],
  },
  build: {
    rollupOptions: {
      input: {
        main: fileURLToPath(new URL("./index.html", import.meta.url)),
        quick: fileURLToPath(new URL("./quick.html", import.meta.url)),
      },
    },
  },
  // dev-only: the mocked-backend page for renderer debugging (never
  // bundled; the build inputs above don't include it)
  optimizeDeps: {
    exclude: [],
  },
  test: {
    environment: "jsdom",
  },
});
