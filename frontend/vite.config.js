import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';

export default defineConfig({
  plugins: [svelte()],
  // relative base so prod assets resolve under a custom URI scheme later
  base: './',
  server: { port: 5173, strictPort: true },
  build: { outDir: 'dist', assetsDir: 'assets', emptyOutDir: true },
});
