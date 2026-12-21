import { fileURLToPath } from 'node:url'
import vue from '@vitejs/plugin-vue'
import { kuducashVersion } from './scripts/version.mjs'
import { guidePlugin } from './vite.guide'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [guidePlugin(), vue()],
  define: { __KUDUCASH_VERSION__: JSON.stringify(kuducashVersion()) },
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  build: { target: 'es2022', sourcemap: false },
  server: {
    proxy: {
      // The server's CSRF check compares Origin with its own address (NFR-SECURITY 5.5).
      '/api': {
        target: 'http://127.0.0.1:7342',
        changeOrigin: true,
        headers: { origin: 'http://127.0.0.1:7342' },
      },
    },
  },
})
