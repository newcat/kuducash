import { fileURLToPath } from 'node:url'
import vue from '@vitejs/plugin-vue'
import { defineConfig } from 'vitest/config'

/** Hot-path tests (NFR-PERFORMANCE 4): run by `just perf`, never by `just check`. */
export default defineConfig({
  plugins: [vue()],
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  test: {
    environment: 'node',
    // The timings are the point of these tests: always print them.
    silent: false,
    reporters: ['verbose'],
    include: ['src/**/*.perf.ts'],
    // The scale checks mount components (jsdom, per file) with the suite's test setup.
    setupFiles: ['src/test/setup.ts'],
    testTimeout: 60_000,
  },
})
