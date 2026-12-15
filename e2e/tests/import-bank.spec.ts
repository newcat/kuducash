import { readdirSync } from "node:fs";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";
import { expectNoAxeViolations } from "../helpers/axe";
import { IDS } from "../helpers/ids";
import { unlock } from "../helpers/unlock";

// The server keeps two pending statement uploads per session: one test after the other.
test.describe.configure({ mode: "serial" });

const fixture = fileURLToPath(
  new URL(
    "../../tests/fixtures/import/statements/twelve/camt053-08.xml",
    import.meta.url,
  ),
);

/**
 * The server's pending uploads: the web transport stores each upload in the system temp
 * folder as `.kuducash-upload-<hex>.tmp` until it is discarded (FEAT-IMPORT-BANK 9), and the
 * server runs on this machine with this environment.
 */
const pendingUploads = (): number =>
  readdirSync(tmpdir()).filter((f) =>
    /^\.kuducash-upload-[0-9a-f]{32}\.tmp$/.test(f),
  ).length;

/** A palette command by its English label, by keyboard (the journey runs in English). */
async function command(page: Page, label: string): Promise<void> {
  await page.locator("main").focus();
  await page.keyboard.press("ControlOrMeta+K");
  await page.getByRole("dialog").waitFor();
  await page.keyboard.type(label);
  await page.keyboard.press("Enter");
}

async function uploadStatement(page: Page): Promise<void> {
  // Choosing the file is the browser's own dialog; Playwright fills the input instead.
  await page.getByLabel("Statement file").setInputFiles(fixture);
  await expect(page.getByRole("grid", { name: "Statement lines" })).toBeVisible(
    { timeout: 30_000 },
  );
}

// The critical journey of FEAT-IMPORT-BANK in web mode, keyboard only: a real upload, the
// core's matching, decisions, the import and its undo, and the discard of a second review
// (unit and integration tests cover each rule against a mock client and the core).
test("FEAT-IMPORT-BANK-AC30: keyboard-only statement import with Undo, and Discard removes the upload", async ({
  page,
}) => {
  test.slow();
  const before = pendingUploads();
  await unlock(page);
  await page.goto(`/accounts/${IDS.checking}`);
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();

  await command(page, "Import statement");
  await expect(page).toHaveURL(new RegExp(`/accounts/${IDS.checking}/import$`));
  await uploadStatement(page);
  expect(pendingUploads()).toBe(before + 1);

  // The file's first line repeats the book's "REWE Markt" 42.50, so it is proposed as a
  // match and is ready; the other eleven lines need a category.
  await expect(page.getByText("Ready to import: 1")).toBeVisible();
  await expect(page.getByText(/^The statement says .*1,234\.56/)).toBeVisible();
  await expectNoAxeViolations(page);

  // Two New lines: ArrowDown leaves the match, Shift+ArrowDown extends; K sets a category.
  const grid = page.getByRole("grid", { name: "Statement lines" });
  await grid.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Shift+ArrowDown");
  await expect(page.getByText("2 selected")).toBeVisible();
  await page.keyboard.press("k");
  const dialog = page.getByRole("dialog");
  await expect(
    dialog.getByRole("combobox", { name: "Category" }),
  ).toBeFocused();
  await page.keyboard.type("Groceries");
  await page
    .getByRole("option", { name: /Groceries/ })
    .first()
    .waitFor();
  await page.keyboard.press("Enter");
  await dialog.getByRole("button", { name: "Set category" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Ready to import: 3")).toBeVisible();

  // The match's details open with Space on its badge, and Esc returns focus to it.
  const badge = page.getByRole("button", { name: /criteria match$/ }).first();
  await badge.focus();
  await page.keyboard.press("Space");
  const details = page.getByRole("dialog");
  await expect(details).toContainText("REWE Markt");
  await expect(details).toContainText("Same amount");
  await expectNoAxeViolations(page);
  await page.keyboard.press("Escape");
  await expect(details).toHaveCount(0);
  await expect(badge).toBeFocused();

  // Skip a line that has no category: 4th row, Delete.
  await grid.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Delete");
  await expect(
    page.getByRole("button", { name: /^Skipped\s*1$/ }),
  ).toBeVisible();
  await expect(page.getByText("Ready to import: 3")).toBeVisible();

  // Mod+Enter imports the ready lines; the toast offers Undo.
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(
    page.getByText("Import finished: 2 transactions added, 1 matched.").first(),
  ).toBeVisible();
  await expect(
    page.getByRole("button", { name: /^Continue reviewing \(\d+ left\)$/ }),
  ).toBeVisible();
  // The toast's enter animation ends before its contrast is measured.
  await page.waitForTimeout(500);
  await expectNoAxeViolations(page);
  const undo = page.locator(".k-toast").getByRole("button", { name: "Undo" });
  await undo.focus();
  await page.keyboard.press("Enter");
  await expect(
    page.locator(".k-toast").getByRole("button", { name: "Undo" }),
  ).toHaveCount(0);

  // The undo took the new transactions out again. Show in register leaves in the app (a
  // reload would leave the first upload behind until the session ends). The skipped line
  // is a decision not imported yet, so leaving asks first (2.5).
  await page.getByRole("button", { name: "Show in register" }).focus();
  await page.keyboard.press("Enter");
  const leave = page.getByRole("dialog", { name: "Discard this import?" });
  await leave.getByRole("button", { name: "Discard" }).focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();
  await expect(
    page.getByRole("grid").getByRole("row").filter({ hasText: "Streaming" }),
  ).toHaveCount(0);
  await expect.poll(pendingUploads).toBe(before);

  // A second review: a decision, then leaving asks first; Keep working stays, Discard leaves.
  await command(page, "Import statement");
  await uploadStatement(page);
  expect(pendingUploads()).toBeGreaterThan(before);
  await page.getByRole("grid", { name: "Statement lines" }).focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("k");
  await page.keyboard.type("Groceries");
  await page
    .getByRole("option", { name: /Groceries/ })
    .first()
    .waitFor();
  await page.keyboard.press("Enter");
  await page
    .getByRole("dialog")
    .getByRole("button", { name: "Set category" })
    .focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Ready to import: 2")).toBeVisible();

  await command(page, "Overview");
  const ask = page.getByRole("dialog");
  await expect(ask).toContainText("Discard this import?");
  await expectNoAxeViolations(page);
  await expect(ask.getByRole("button", { name: "Keep working" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(new RegExp(`/accounts/${IDS.checking}/import$`));

  await command(page, "Overview");
  await ask.getByRole("button", { name: "Discard" }).focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/overview$/);
  // AC26: after Discard the uploaded file no longer exists on the server.
  await expect.poll(pendingUploads).toBe(before);
});
