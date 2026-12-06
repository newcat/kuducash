import { defineConfig, devices } from '@playwright/test'

/** End-to-end tests (ADR 0009): the dev-only gallery here; the app shell from Task 11. */
export default defineConfig({
  testDir: './tests',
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
  ],
  webServer: [
    {
      command: 'pnpm -C ../ui preview:gallery --host 127.0.0.1',
      url: 'http://127.0.0.1:4174/_design',
      reuseExistingServer: !process.env.CI,
      timeout: 60_000,
    },
  ],
})
