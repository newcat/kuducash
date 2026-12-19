import { defineConfig, devices } from "@playwright/test";

/** End-to-end tests (ADR 0009): the dev-only gallery, and one journey against kuducash-server. */
export default defineConfig({
  testDir: "./tests",
  globalSetup: "./global-setup.ts",
  fullyParallel: true,
  forbidOnly: !!process.env.CI,
  // A flaky test must not exist: no retries hide one.
  retries: 0,
  reporter: process.env.CI ? "github" : "list",
  use: { trace: "retain-on-failure", ...devices["Desktop Chrome"] },
  projects: [
    {
      name: "gallery",
      testMatch: /gallery\.spec\.ts/,
      use: { baseURL: "http://127.0.0.1:4174" },
    },
    {
      // One happy-path journey through the real browser and server (AGENTS.md 4.2).
      name: "journey",
      testMatch: /journey\.spec\.ts/,
      use: {
        baseURL: "http://127.0.0.1:7343",
        viewport: { width: 1280, height: 800 },
      },
    },
  ],
  // The servers are started by global-setup.ts (helpers/servers.ts explains why not webServer).
});
