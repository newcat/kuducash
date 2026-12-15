import { defineConfig, devices } from "@playwright/test";

/** End-to-end tests (ADR 0009): the dev-only gallery, and the app against kuducash-server. */
export default defineConfig({
  testDir: "./tests",
  globalSetup: "./global-setup.ts",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  reporter: process.env.CI ? "github" : "list",
  expect: { toHaveScreenshot: { maxDiffPixelRatio: 0.01 } },
  use: { trace: "retain-on-failure", ...devices["Desktop Chrome"] },
  projects: [
    {
      name: "gallery",
      testMatch: /gallery\.spec\.ts/,
      use: { baseURL: "http://127.0.0.1:4174" },
    },
    {
      name: "app",
      testIgnore: /gallery\.spec\.ts/,
      // A single-user server holds one session (ADR 0007): app tests unlock one at a time.
      workers: 1,
      fullyParallel: false,
      use: { baseURL: "http://127.0.0.1:7343" },
    },
  ],
  // The servers are started by global-setup.ts (helpers/servers.ts explains why not webServer).
});
