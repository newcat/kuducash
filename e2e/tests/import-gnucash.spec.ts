import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";
import { expectNoAxeViolations } from "../helpers/axe";

// The server keeps two pending uploads at a time (ADR 0012): one test after the other.
test.describe.configure({ mode: "serial" });

const PASSPHRASE = "quarry meadow lantern ember";
const fixture = (name: string) =>
  fileURLToPath(
    new URL(`../../tests/fixtures/import/gnucash/${name}`, import.meta.url),
  );

/** Step 1 in web mode: the import flow from the start screen, then the uploaded file. */
async function upload(page: Page, file: string): Promise<void> {
  await page.goto("/start");
  const entry = page
    .getByRole("button", { name: "Import from GnuCash…" })
    .first();
  await entry.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Step 1 of 4: Choose file")).toBeVisible();
  // Choosing the file is the browser's own dialog; Playwright fills the input instead.
  await page.getByLabel("GnuCash file").setInputFiles(fixture(file));
}

// The critical journey of FEAT-IMPORT-GNUCASH in web mode, keyboard only: a real upload,
// check, key derivation, import and balance check against real SQLite (unit and
// integration tests cover each step against a mock client and the core).
test("FEAT-IMPORT-GNUCASH-AC21 / AC25 / AC26 / AC31: import a GnuCash book in web mode with the keyboard and open it", async ({
  page,
}) => {
  test.slow();
  await upload(page, "household.gnucash");

  await expect(page.getByText("Step 2 of 4: Check")).toBeVisible({
    timeout: 30_000,
  });
  await expect(page.getByText("household.gnucash")).toBeVisible();
  // Step 2 isn't in the shell tour (it needs an upload): axe checks it here.
  await expectNoAxeViolations(page);
  await page.getByRole("button", { name: "Continue" }).focus();
  await page.keyboard.press("Enter");

  await expect(page.getByText("Step 3 of 4: Your book")).toBeVisible();
  const name = page.getByLabel("Name");
  await name.focus();
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.type("Imported household");
  await page.keyboard.press("Enter");

  await expect(page.getByText("Step 4 of 4: Protection")).toBeVisible();
  await expect(
    page.getByRole("radio", { name: "Don't protect this book" }),
  ).toHaveCount(0);
  await page.getByLabel("Passphrase", { exact: true }).focus();
  await page.keyboard.type(PASSPHRASE);
  await page.getByLabel("Repeat passphrase").focus();
  await page.keyboard.type(PASSPHRASE);
  await page.getByRole("button", { name: "Import", exact: true }).focus();
  await page.keyboard.press("Enter");

  await expect(
    page.getByRole("heading", { name: "Save your recovery key" }),
  ).toBeVisible({
    timeout: 60_000,
  });
  await page
    .getByRole("checkbox", { name: "I've saved my recovery key" })
    .focus();
  await page.keyboard.press("Space");
  await page.getByRole("button", { name: "Continue" }).focus();
  await page.keyboard.press("Enter");

  await expect(
    page.getByText(
      /^Import finished: \d+ transactions added\. All \d+ account balances match GnuCash\.$/,
    ),
  ).toBeVisible();
  await expectNoAxeViolations(page);
  // Open book has the focus.
  await expect(page.getByRole("button", { name: "Open book" })).toBeFocused();
  await page.keyboard.press("Enter");

  await expect(page).toHaveURL(/\/overview$/);
  await expect(page).toHaveTitle(/Imported household — KuduCash/);
  await expect(page.getByRole("treeitem", { name: /Checking/ })).toBeVisible();

  await page.goto("/history");
  const entry = page.getByRole("row", {
    name: /Imported from GnuCash: \d+ accounts, /,
  });
  await expect(entry).toBeVisible();
  // The grid has one tab stop: the newest entry is under the day's divider.
  await page.getByRole("grid").focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/\/history\/entries\/\d+$/);
  await expect(
    page.getByRole("button", { name: "Save import report…" }),
  ).toBeVisible();

  // The next test starts without this book's session.
  await page.locator("main").focus();
  await page.keyboard.press("ControlOrMeta+Shift+L");
  await expect(page).toHaveURL(/\/unlock/);
});

test("FEAT-IMPORT-GNUCASH-AC19: an unbalanced book is blocked with its problems; Esc leaves the flow", async ({
  page,
}) => {
  await upload(page, "unbalanced.gnucash");
  await expect(
    page.getByText("This book can't be imported yet. Nothing was changed."),
  ).toBeVisible({ timeout: 30_000 });
  await expect(
    page.getByRole("list", { name: "Problems by kind" }),
  ).toBeVisible();
  await expect(page.getByRole("button", { name: "Continue" })).toHaveCount(0);
  await expectNoAxeViolations(page);
  await page.getByRole("button", { name: "Save list…" }).focus();
  await page.keyboard.press("Escape");
  await expect(page).toHaveURL(/\/start$/);
});
