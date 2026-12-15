import { fileURLToPath } from 'node:url'
import vue from '@vitejs/plugin-vue'
import { kuducashVersion } from './scripts/version.mjs'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [vue()],
  define: { __KUDUCASH_VERSION__: JSON.stringify(kuducashVersion()) },
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  test: {
    environment: 'jsdom',
    setupFiles: ['src/test/setup.ts'],
    include: ['src/**/*.test.ts', 'scripts/**/*.test.ts'],
    exclude: ['**/*.perf.ts', 'node_modules/**'],
    // Only a guard against a hang, far above any test's normal time: no test passes or fails
    // by how fast the machine is (NFR-PERFORMANCE 4.1).
    testTimeout: 60_000,
  },
})
