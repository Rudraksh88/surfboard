import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import { resolve } from 'node:path';

export default defineConfig({
  plugins: [tailwindcss(), svelte()],
  // relative base so prod assets resolve under a custom URI scheme later
  base: './',
  // pin one address so a stray second `pnpm dev` fails on strictPort instead of
  // silently binding the other IP stack (localhost -> 127.0.0.1 vs ::1 roulette,
  // which served a stale bundle to the WebView)
  server: { host: '127.0.0.1', port: 5173, strictPort: true },
  build: {
    outDir: 'dist',
    assetsDir: 'assets',
    emptyOutDir: true,
    rollupOptions: {
      input: {
        dock: resolve(process.cwd(), 'index.html'),
        settings: resolve(process.cwd(), 'settings.html'),
      },
    },
  },
});
