import { fileURLToPath } from 'node:url'
import vue from '@vitejs/plugin-vue'
import { ocashVersion } from './scripts/version.mjs'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [vue()],
  define: { __OCASH_VERSION__: JSON.stringify(ocashVersion()) },
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  test: {
    environment: 'jsdom',
    setupFiles: ['src/test/setup.ts'],
    include: ['src/**/*.test.ts', 'scripts/**/*.test.ts'],
    exclude: ['**/*.perf.ts', 'node_modules/**'],
  },
})
