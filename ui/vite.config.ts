import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// https://vite.dev/config/  —  settings below follow the Tauri 2 + Vite guide
export default defineConfig({
  plugins: [svelte()],
  // keep Rust compiler output visible in the terminal
  clearScreen: false,
  server: {
    port: 5173,
    // Tauri expects a fixed port (see devUrl in src-tauri/tauri.conf.json)
    strictPort: true,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_'],
  build: {
    // WebView2 on Windows is Chromium-based
    target: 'chrome120',
    minify: !process.env.TAURI_ENV_DEBUG,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
})
