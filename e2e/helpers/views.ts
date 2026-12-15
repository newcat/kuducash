import type { Page } from "@playwright/test";
import { IDS } from "./ids";
import { unlock } from "./unlock";

/**
 * "Every view": the shell's screens and its overlays (M5), plus the unlock screen and the
 * setup flow's first two steps (M6a), and the GnuCash import's first step (M8;
 * step 2 needs an upload, and the server keeps only two, so the import journey checks it). Views without a session come first: once a view has
 * unlocked the book, the start-state screens redirect to it.
 */
export interface ShellView {
  name: string;
  open: (page: Page) => Promise<void>;
}

async function settle(page: Page) {
  await page.evaluate(() => document.fonts.ready);
  // Let enter animations finish so measurements and contrast see the final state.
  await page.waitForTimeout(300);
}

export const SHELL_VIEWS: ShellView[] = [
  {
    name: "start",
    open: async (page) => {
      await page.goto("/");
      await page.getByRole("heading", { level: 1 }).waitFor();
      await settle(page);
    },
  },
  {
    name: "unlock",
    open: async (page) => {
      await page.goto("/unlock?file=Household.kuducash");
      await page.getByRole("heading", { level: 1 }).waitFor();
      await settle(page);
    },
  },
  {
    name: "setup step 1",
    open: async (page) => {
      await page.goto("/start/create");
      await page.getByRole("heading", { level: 1 }).waitFor();
      await settle(page);
    },
  },
  {
    name: "setup step 2",
    open: async (page) => {
      await page.goto("/start/create");
      await page.getByRole("heading", { level: 1 }).waitFor();
      // Enter continues from step 1, in any UI language.
      await page.locator("form input").first().press("Enter");
      await page
        .locator('input[autocomplete="new-password"]')
        .first()
        .waitFor();
      await settle(page);
    },
  },
  {
    name: "import step 1",
    open: async (page) => {
      await page.goto("/start/import");
      await page.locator('input[type="file"]').waitFor({ state: "attached" });
      await settle(page);
    },
  },
  {
    name: "overview",
    open: async (page) => {
      await unlock(page);
      await settle(page);
    },
  },
  {
    // The account view is its register (FEAT-REGISTER): rows, divider, summary and filters.
    name: "register",
    open: async (page) => {
      await unlock(page);
      await page.goto(`/accounts/${IDS.checking}`);
      await page.getByRole("heading", { level: 1, name: "Checking" }).waitFor();
      await page.getByRole("grid").getByRole("row").nth(1).waitFor();
      await settle(page);
    },
  },
  {
    // FEAT-RECONCILE: the statement dialog the first time, then the view with its summary.
    // It leaves Household's Checking with a pending statement, which only adds the register's
    // "Reconciliation in progress" badge.
    name: "reconcile",
    open: async (page) => {
      await unlock(page);
      await page.goto(`/accounts/${IDS.checking}/reconcile`);
      // Locators without text: this view is also toured in German (NFR-I18N-AC16).
      const dialog = page.getByRole("dialog");
      const summary = page.locator(".reconcile-summary");
      await dialog.or(summary).first().waitFor();
      if (await dialog.isVisible()) {
        // The default statement date (the end of last month) and any balance will do; a
        // whole number reads the same in every locale.
        await dialog.getByRole("textbox").fill("5457");
        await dialog.locator('button[type="submit"]').click();
      }
      await summary.waitFor();
      await page.getByRole("grid").getByRole("row").nth(1).waitFor();
      await settle(page);
    },
  },
  {
    // FEAT-IMPORT-BANK: the first step. The review needs an upload (the server keeps only two),
    // so the journey in import-bank.spec.ts checks that with axe.
    name: "statement import",
    open: async (page) => {
      await unlock(page);
      await page.goto(`/accounts/${IDS.checking}/import`);
      await page.locator('input[type="file"]').waitFor({ state: "attached" });
      await settle(page);
    },
  },
  {
    name: "history",
    open: async (page) => {
      await unlock(page);
      await page.goto("/history");
      await page.getByRole("grid").getByRole("row").nth(1).waitFor();
      await settle(page);
    },
  },
  {
    name: "history entry",
    open: async (page) => {
      await unlock(page);
      await page.goto("/history");
      await page.getByRole("grid").getByRole("row").nth(1).waitFor();
      // The newest entry, whatever its number (the first row is its day's divider).
      await page.getByRole("grid").getByRole("gridcell").nth(1).dblclick();
      await page.waitForURL(/\/history\/entries\/\d+$/);
      await page.getByRole("heading", { level: 1 }).waitFor();
      await settle(page);
    },
  },
  {
    name: "account history",
    open: async (page) => {
      await unlock(page);
      await page.goto(`/history/accounts/${IDS.checking}`);
      await page.locator(".item-entry").first().waitFor();
      await settle(page);
    },
  },
  {
    name: "settings",
    open: async (page) => {
      await unlock(page);
      await page.goto("/settings/preferences");
      await page.getByRole("heading", { level: 1 }).waitFor();
      await settle(page);
    },
  },
  {
    name: "palette",
    open: async (page) => {
      await unlock(page);
      await page.locator("main").focus();
      await page.keyboard.press("ControlOrMeta+K");
      // Waited for by role alone: the checks also run with the German UI.
      await page.getByRole("dialog").waitFor();
      await settle(page);
    },
  },
  {
    name: "add account dialog",
    open: async (page) => {
      await unlock(page);
      await page.locator("main").focus();
      await page.keyboard.press("ControlOrMeta+K");
      await page.getByRole("dialog").waitFor();
      // The palette searches labels in the UI language; the checks also run in German.
      const german = (await page.locator("html").getAttribute("lang")) === "de";
      await page.keyboard.type(german ? "Konto hinzufügen" : "Add account");
      await page.keyboard.press("Enter");
      await page.locator("form input").first().waitFor();
      await settle(page);
    },
  },
  {
    name: "shortcut help",
    open: async (page) => {
      await unlock(page);
      await page.locator("main").focus();
      await page.keyboard.press("?");
      await page.getByRole("dialog").waitFor();
      await settle(page);
    },
  },
  {
    name: "drawer at 768 px",
    open: async (page) => {
      await page.setViewportSize({ width: 768, height: 900 });
      await unlock(page);
      await page.locator("[data-sidebar-toggle]").click();
      await page.getByRole("dialog").waitFor();
      await settle(page);
    },
  },
];

/**
 * Opens each view in turn on one page (one unlock for all) and runs `check` there. Returns the
 * problems by view name, only for views that have any, so `toEqual({})` names what failed.
 */
export async function tour<T>(
  page: Page,
  views: ShellView[],
  check: (view: ShellView) => Promise<T[]>,
): Promise<Record<string, T[]>> {
  const problems: Record<string, T[]> = {};
  for (const view of views) {
    await view.open(page);
    const found = await check(view);
    if (found.length > 0) problems[view.name] = found;
  }
  return problems;
}

/** The views at a fixed window size (the drawer view sets its own, narrower size). */
export const WIDE_VIEWS = SHELL_VIEWS.filter(
  (v) => !v.name.startsWith("drawer"),
);
