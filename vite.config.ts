import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vite';

// Port 5173 is the devUrl in src-tauri/tauri.conf.json; strictPort makes
// Vite fail instead of moving to another port the window would not find.
export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 5173,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**', '**/target/**'] },
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    // Source maps let the licence check see which packages are inside the
    // bundle (S001-R17). "hidden" writes them without linking them from the
    // code.
    sourcemap: 'hidden',
    // WebView2 preloads modules natively. Without this, Vite would add its
    // own polyfill, code that no source map lists, so the licence check could
    // not see it.
    modulePreload: { polyfill: false },
  },
});
