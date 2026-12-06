import { defineConfig, devices } from '@playwright/test'

/** End-to-end tests (ADR 0009): the dev-only gallery, and the app against ocash-server. */
export default defineConfig({
  testDir: './tests',
  globalSetup: './global-setup.ts',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? 'github' : 'list',
  expect: { toHaveScreenshot: { maxDiffPixelRatio: 0.01 } },
  use: { trace: 'retain-on-failure', ...devices['Desktop Chrome'] },
  projects: [
    {
      name: 'gallery',
      testMatch: /gallery\.spec\.ts/,
      use: { baseURL: 'http://127.0.0.1:4174' },
    },
    {
      name: 'app',
      testIgnore: /gallery\.spec\.ts/,
      // A single-user server holds one session (ADR 0007): app tests unlock one at a time.
      workers: 1,
      fullyParallel: false,
      use: { baseURL: 'http://127.0.0.1:7343' },
    },
  ],
  webServer: [
    {
      command: 'pnpm -C ../ui preview:gallery --host 127.0.0.1',
      url: 'http://127.0.0.1:4174/_design',
      reuseExistingServer: !process.env.CI,
      timeout: 60_000,
    },
    {
      // Serves ../ui/dist and the API; the first run compiles the server.
      command: 'cargo run -q -p ocash-server -- --config ocash-e2e.toml',
      url: 'http://127.0.0.1:7343/',
      reuseExistingServer: !process.env.CI,
      timeout: 600_000,
    },
  ],
})
