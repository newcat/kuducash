import { expect, test, type Locator, type Page } from "@playwright/test";
import { IDS } from "../helpers/ids";
import { unlock } from "../helpers/unlock";

// A book of its own (global-setup.ts), so the reconciliations made here don't show elsewhere.
// Checking holds, unreconciled: Opening balance +3,000.00 (1 Nov 2026), Salary +2,500.00
// (2 Nov), REWE Markt −42.50 (4 Nov) and a card payment in 2090 (e2e_book.rs).
const BOOK = "Reconcile.kuducash";
const mod = process.platform === "darwin" ? "Meta" : "Control";

/** Types a date into a segmented date field (month, day, year in en-US). */
async function typeDate(
  page: Page,
  field: Locator,
  digits: string,
): Promise<void> {
  await field.getByRole("spinbutton").first().click();
  await page.keyboard.type(digits);
}

/** Opens Reconcile… from the register's overflow menu and enters the statement. */
async function startFromRegister(page: Page, balance: string): Promise<void> {
  await page.goto(`/accounts/${IDS.checking}`);
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();
  await page.getByRole("button", { name: "More actions" }).click();
  await page
    .getByRole("menuitem", { name: /^(Reconcile…|Continue reconciling)/ })
    .click();
  const dialog = page.getByRole("dialog", { name: "Reconcile Checking" });
  await typeDate(page, dialog, "11302026");
  await dialog
    .getByRole("textbox", { name: "Balance on statement" })
    .fill(balance);
  await dialog.getByRole("button", { name: "Continue" }).click();
  await expect(page).toHaveURL(/\/reconcile$/);
}

// Virtualised rows, real keyboard focus, the toast and Undo need a browser; the rules behind
// these steps are covered by component and integration tests (FEAT-RECONCILE).
test("FEAT-RECONCILE journey: Reconcile… from the menu, tick with Space, add a missing transaction, Finish with Mod+Enter, Undo", async ({
  page,
}) => {
  test.slow();
  await unlock(page, BOOK);
  // 3,000.00 + 2,500.00 − 42.50 − a 10.00 fee the book doesn't know yet.
  await startFromRegister(page, "5447.50");
  const grid = page.getByRole("grid");
  const summary = page.getByRole("region", { name: "Reconciliation summary" });
  await expect(grid.getByRole("row")).toHaveCount(4);

  // Tick the three rows with the keyboard.
  await grid.focus();
  await page.keyboard.press("Space");
  for (let i = 0; i < 2; i++) {
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Space");
  }
  for (const name of ["Opening balance", "Salary", "REWE Markt"])
    await expect(grid.getByRole("checkbox", { name })).toHaveAttribute(
      "aria-checked",
      "true",
    );
  await expect(summary).toContainText("€10.00");
  await expect(
    page.getByRole("button", { name: "Finish", exact: true }),
  ).toBeDisabled();

  // The missing fee, from the entry row: it's ticked as it's saved.
  await page.getByRole("button", { name: "Add transaction" }).click();
  const entry = page.getByRole("group", { name: "New transaction" });
  await typeDate(page, entry.locator('[data-field="date"]'), "11202026");
  await entry
    .getByRole("combobox", { name: "Description" })
    .fill("Account fee");
  await entry.getByRole("combobox", { name: "Category" }).fill("Groceries");
  await page.keyboard.press("Tab");
  await entry.getByLabel("Amount").fill("10.00");
  await page.keyboard.press("Enter");
  await expect(
    grid.getByRole("checkbox", { name: "Account fee" }),
  ).toHaveAttribute("aria-checked", "true");
  await expect(summary).toContainText("Balanced");

  // Out of the entry row, Mod+Enter finishes.
  await page.keyboard.press("Escape");
  await expect(entry).toBeHidden();
  await page.keyboard.press(`${mod}+Enter`);
  await expect(page).toHaveURL(new RegExp(`/accounts/${IDS.checking}$`));
  // Exact: the toast library also announces the text, after "Notifications", for a moment.
  await expect(
    page.getByText("Reconciled Checking to Nov 30, 2026.", { exact: true }),
  ).toBeVisible();
  await expect(page.getByText("Reconciliation in progress")).toBeHidden();

  // Undo brings the statement back as pending.
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByText("Reconciliation in progress")).toBeVisible();
});

// Two tabs on one server session (ADR 0007): the second reads what the first kept.
test("FEAT-RECONCILE-AC7: ticks and the pending statement made in one context are pre-filled in another (web mode)", async ({
  context,
}) => {
  const one = await context.newPage();
  await unlock(one, BOOK);
  await startFromRegister(one, "3000.00");
  const grid = one.getByRole("grid");
  // The journey above may have left ticks behind: start from none.
  await one.getByRole("button", { name: "Untick all shown" }).click();
  await expect(grid.getByRole("checkbox", { checked: true })).toHaveCount(0);
  await grid.getByRole("checkbox", { name: "Opening balance" }).click();
  await expect(
    grid.getByRole("checkbox", { name: "Opening balance" }),
  ).toHaveAttribute("aria-checked", "true");
  await one.getByRole("button", { name: "Finish later" }).click();
  await expect(one.getByText("Reconciliation in progress")).toBeVisible();

  const two = await context.newPage();
  await two.goto(`/accounts/${IDS.checking}`);
  await expect(two.getByText("Reconciliation in progress")).toBeVisible();
  await two.getByRole("button", { name: "More actions" }).click();
  await two.getByRole("menuitem", { name: "Continue reconciling" }).click();
  const dialog = two.getByRole("dialog", { name: "Reconcile Checking" });
  await expect(
    dialog.getByRole("textbox", { name: "Balance on statement" }),
  ).toHaveValue("3,000.00");
  await dialog.getByRole("button", { name: "Continue" }).click();
  await expect(
    two.getByRole("grid").getByRole("checkbox", { name: "Opening balance" }),
  ).toHaveAttribute("aria-checked", "true");
  await expect(
    two.getByRole("region", { name: "Reconciliation summary" }),
  ).toContainText("Balanced");
});
