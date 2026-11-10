import { svelte, vitePreprocess } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vite'

// One classic script: a sandboxed page has an opaque origin, so ES modules (CORS) would not load.
export default defineConfig({
  plugins: [svelte({ preprocess: vitePreprocess() })],
  build: {
    outDir: '../panel/dist',
    emptyOutDir: true,
    lib: { entry: 'src/main.ts', formats: ['iife'], name: 'GitView', fileName: () => 'app.js', cssFileName: 'app' },
  },
})
