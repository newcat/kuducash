import { availableParallelism } from 'node:os'
import { fileURLToPath } from 'node:url'
import vue from '@vitejs/plugin-vue'
import { kuducashVersion } from './scripts/version.mjs'
import { guidePlugin } from './vite.guide'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [guidePlugin(), vue()],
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
    // Vitest's default is one worker per core minus one, which is a single worker on a 2-core
    // CI runner. Test files spend about a third of their time waiting on timers and promises,
    // so one worker per core keeps the cores busy (2 cores: about 370 s down to 240 s). Capped
    // at 8, as each jsdom worker takes several hundred MB.
    maxWorkers: Math.min(availableParallelism(), 8),
    // Each test file starts with a fresh module graph, so every file loaded these libraries'
    // hundreds of modules again. Bundled into one file each, the suite's import time halves.
    deps: {
      optimizer: {
        client: {
          enabled: true,
          include: [
            '@internationalized/date',
            '@lucide/vue',
            '@tanstack/vue-query',
            '@tanstack/vue-table',
            '@tanstack/vue-virtual',
            'decimal.js',
            'pinia',
            'reka-ui',
            'vue-i18n',
            'vue-router',
          ],
        },
      },
    },
  },
})
