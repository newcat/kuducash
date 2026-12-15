import { fileURLToPath } from "node:url";
import { expect, test, type Page } from "@playwright/test";
import { expectNoAxeViolations } from "../helpers/axe";
import { IDS } from "../helpers/ids";
import { unlock } from "../helpers/unlock";

// The server keeps two pending statement uploads per session: one test after the other.
test.describe.configure({ mode: "serial" });

const fixture = (name: string) =>
  fileURLToPath(
    new URL(
      `../../tests/fixtures/import/statements/csv/${name}`,
      import.meta.url,
    ),
  );

/** A palette command by its English label, by keyboard (the journey runs in English). */
async function command(page: Page, label: string): Promise<void> {
  await page.locator("main").focus();
  await page.keyboard.press("ControlOrMeta+K");
  await page.getByRole("dialog").waitFor();
  await page.keyboard.type(label);
  await page.keyboard.press("Enter");
}

/** Chooses `role` in the picker of `column` with the keyboard: Enter opens, arrows move. */
async function chooseRole(
  page: Page,
  column: string,
  role: string,
): Promise<void> {
  await page.getByRole("combobox", { name: `Role of ${column}` }).focus();
  await page.keyboard.press("Enter");
  await page.getByRole("option", { name: role, exact: true }).waitFor();
  // The list opens on the current role; the roles go Ignore, Date, Amount, … Description.
  const order = [
    "Ignore",
    "Date",
    "Amount",
    "Money in",
    "Money out",
    "Direction",
    "Description",
  ];
  for (let i = 1; i <= order.indexOf(role); i++) {
    await page.keyboard.press("ArrowDown");
    // Wait for the highlight to arrive before the next key, so no key is lost.
    await expect(
      page.getByRole("option", { name: order[i], exact: true }),
    ).toHaveAttribute("data-highlighted", "");
  }
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("combobox", { name: `Role of ${column}` }),
  ).toContainText(role);
}

async function categoriseAll(page: Page, lines: number): Promise<void> {
  const grid = page.getByRole("grid", { name: "Statement lines" });
  await grid.focus();
  for (let i = 1; i < lines; i++) await page.keyboard.press("Shift+ArrowDown");
  await expect(page.getByText(`${String(lines)} selected`)).toBeVisible();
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
}

// The critical journey of FEAT-IMPORT-CSV in web mode, keyboard only: a real upload, the
// Columns step with its guesses, the import that saves the layout, and the next file from
// the same bank that skips the Columns step and recognises the overlap (the rules are
// covered by unit and integration tests against the core).
test("FEAT-IMPORT-CSV-AC16: keyboard-only CSV import, then the next file with the saved layout", async ({
  page,
}) => {
  test.slow();
  // Its own book: the journey imports ten lines and saves a layout, which other journeys
  // must not see.
  await unlock(page, "Import.kuducash");
  await page.goto(`/accounts/${IDS.checking}`);
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();

  await command(page, "Import statement");
  await expect(page).toHaveURL(new RegExp(`/accounts/${IDS.checking}/import$`));
  // FEAT-IMPORT-CSV-AC20, coarsely: upload, guesses and the first preview within 1 s (the
  // budgets of each step are measured on the reference book in statement_perf.rs).
  const started = Date.now();
  await page
    .getByLabel("Statement file")
    .setInputFiles(fixture("days-1-10.csv"));
  const columns = page.getByRole("region", { name: "Columns" });
  await expect(columns).toBeVisible();
  expect(Date.now() - started).toBeLessThan(1000);
  await expect(
    columns.getByRole("table", { name: "File preview" }),
  ).toBeVisible();
  const next = page.getByRole("button", { name: "Continue" });
  await expect(next).toBeDisabled();
  await expect(
    page.getByText("Choose the column with the date."),
  ).toBeVisible();
  await expectNoAxeViolations(page);

  await chooseRole(page, "Date", "Date");
  await expect(
    page.getByText(
      "Choose the column with the amount, or the columns for money in and money out.",
    ),
  ).toBeVisible();
  await chooseRole(page, "Description", "Description");
  await chooseRole(page, "Amount", "Amount");
  await expect(next).toBeEnabled();
  await expectNoAxeViolations(page);
  await next.focus();
  await page.keyboard.press("Enter");

  // The review: ten new lines, a category for all, import.
  await expect(
    page.getByRole("grid", { name: "Statement lines" }),
  ).toBeVisible();
  await categoriseAll(page, 10);
  await expect(page.getByText("Ready to import: 10")).toBeVisible();
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(
    page
      .getByText("Import finished: 10 transactions added, 0 matched.")
      .first(),
  ).toBeVisible();
  await page.getByRole("button", { name: "Show in register" }).focus();
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();

  // The next file from the same bank: no Columns step, and days 6 to 10 are known.
  await command(page, "Import statement");
  await page
    .getByLabel("Statement file")
    .setInputFiles(fixture("days-6-15.csv"));
  await expect(
    page.getByText("Read with the saved layout for Checking."),
  ).toBeVisible({
    timeout: 30_000,
  });
  await expect(
    page.getByRole("button", { name: /^Already imported\s*5$/ }),
  ).toBeVisible();
  await expectNoAxeViolations(page);

  // Change columns opens the step with the saved layout, without the "different" notice.
  await page.getByRole("button", { name: "Change columns…" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("region", { name: "Columns" })).toBeVisible();
  await expect(
    page.getByRole("combobox", { name: "Role of Amount" }),
  ).toContainText("Amount");
  await expect(page.getByText(/looks different/)).toHaveCount(0);
});
