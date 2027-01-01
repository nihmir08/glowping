import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig, type Plugin } from 'vite';

/** Puts all CSS of the program into one cascade layer. Rules of a theme lie outside, so they win with any selector. */
const layered: Plugin = {
  name: 'layered',
  apply: 'build',
  enforce: 'post',
  generateBundle(_, bundle) {
    for (const file of Object.values(bundle)) {
      if (file.type === 'asset' && file.fileName.endsWith('.css')) file.source = `@layer app{${file.source}}`;
    }
  },
};

// Fixed address, because Tauri loads exactly this one in development mode.
export default defineConfig({
  plugins: [svelte(), layered],
  clearScreen: false,
  server: { host: '127.0.0.1', port: 1430, strictPort: true, watch: { ignored: ['**/target/**', '**/src-tauri/**'] } },
  // The small icon font goes into the styles, so that it is there with the first picture.
  build: { assetsInlineLimit: 8192, target: 'chrome120', outDir: 'dist', emptyOutDir: true },
});
