import { expect, test } from "@playwright/test";
import { IDS } from "../helpers/ids";
import { unlock } from "../helpers/unlock";

// A book of its own (global-setup.ts), so deleting and clearing can't affect other tests.
const BOOK = "Register.kuducash";

// Virtualised rows, real keyboard focus, history navigation and toasts need a browser; every
// rule behind these steps is covered by unit, component and integration tests (FEAT-REGISTER).
test("FEAT-REGISTER journey: summary, upcoming, filter, C, J and Back, delete and Undo", async ({
  page,
}) => {
  test.slow();
  await unlock(page, BOOK);
  await page.goto(`/accounts/${IDS.checking}`);
  const grid = page.getByRole("grid");
  const rows = grid.getByRole("row");
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();

  // §1.3 and §2.4: the summary strip and the Upcoming divider above the future payment.
  const summary = page.getByRole("region", { name: "Summary" });
  await expect(summary.getByText("Balance", { exact: true })).toBeVisible();
  await expect(summary.getByText("Including upcoming")).toBeVisible();
  await expect(rows.nth(1)).toContainText("Card payment");
  await expect(
    grid.getByRole("columnheader", { name: "Upcoming" }),
  ).toBeVisible();

  // AC22: filter "rewe", then clear it.
  await page.getByRole("searchbox", { name: "Search" }).fill("rewe");
  await expect(page.getByText("Showing 1 of 4 transactions")).toBeVisible();
  await expect(rows).toHaveCount(2);
  await page.getByRole("button", { name: "Clear filters" }).click();
  await expect(page.getByText(/^Showing/)).toBeHidden();

  // AC15: select REWE Markt and press C.
  const rewe = rows.filter({ hasText: "REWE Markt" });
  await rewe.getByRole("gridcell").nth(1).click();
  await expect(page).toHaveURL(/\/transactions\/[0-9a-f-]+$/);
  const selected = page.url();
  await grid.focus();
  await page.keyboard.press("c");
  await expect(rewe.getByLabel("Cleared")).toBeVisible();

  // AC19: J opens Groceries with the row selected; Back returns with the same selection.
  await page.keyboard.press("j");
  await expect(
    page.getByRole("heading", { level: 1, name: "Groceries" }),
  ).toBeVisible();
  await expect(grid.locator('[aria-selected="true"]')).toContainText(
    "REWE Markt",
  );
  await page.goBack();
  await expect(page).toHaveURL(selected);
  await expect(grid.locator('[aria-selected="true"]')).toContainText(
    "REWE Markt",
  );

  // AC13: Delete, then Undo from the toast.
  await grid.focus();
  await page.keyboard.press("Delete");
  const toast = page
    .locator(".k-toast")
    .filter({ hasText: "Deleted transaction 'REWE Markt'" });
  await expect(toast).toBeVisible();
  await expect(rows.filter({ hasText: "REWE Markt" })).toHaveCount(0);
  await toast.getByRole("button", { name: "Undo" }).click();
  await expect(rows.filter({ hasText: "REWE Markt" })).toHaveCount(1);
});

// Focus across the virtualised table, the toast's Undo and the sidebar's Draft badge need a
// browser; the rules behind each step are covered lower (FEAT-REGISTER AC1–AC30).
test("FEAT-REGISTER journey: enter with QuickFill, edit, Esc and Undo, a draft and Discard draft", async ({
  page,
}) => {
  test.slow();
  await unlock(page, BOOK);
  await page.goto(`/accounts/${IDS.checking}`);
  const grid = page.getByRole("grid");
  const rows = grid.getByRole("row");
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();
  await expect(rows.filter({ hasText: "REWE Markt" })).toHaveCount(1);

  // AC1, AC5: N, a QuickFill suggestion, a new amount, Enter.
  await page.locator("body").click({ position: { x: 1, y: 1 } });
  await page.keyboard.press("n");
  const entry = page.getByRole("group", { name: "New transaction" });
  await expect(
    entry.getByRole("combobox", { name: "Description" }),
  ).toBeFocused();
  await page.keyboard.type("REWE");
  await expect(page.getByRole("option", { name: "REWE Markt" })).toBeVisible();
  await page.keyboard.press("Tab");
  // QuickFill fills the amount and selects it; typing replaces it (a real keystroke, AC6).
  await expect(entry.getByLabel("Amount")).toHaveValue("−42.50");
  await expect(entry.getByLabel("Amount")).toBeFocused();
  await entry.getByLabel("Amount").fill("20.00");
  await page.keyboard.press("Enter");
  await expect(rows.filter({ hasText: "REWE Markt" })).toHaveCount(2);

  // AC16: Enter edits the selected row; Esc discards, and Undo brings the changes back.
  const row = rows.filter({ hasText: "20.00" }).first();
  await row.getByRole("gridcell").nth(1).click();
  await grid.focus();
  await page.keyboard.press("Enter");
  const edit = page.getByRole("group", { name: "Edit transaction" });
  await expect(edit).toBeVisible();
  // AC33: each field starts inside its column, in the edit row and in the entry row.
  for (const row of [edit, entry]) {
    for (const [header, field] of [
      ["Date", row.locator('[data-field="date"]')],
      ["Description", row.getByRole("combobox", { name: "Description" })],
      ["Category", row.getByRole("combobox", { name: "Category" })],
      ["Amount", row.getByLabel("Amount")],
    ] as const) {
      const head = await grid
        .getByRole("columnheader", { name: header })
        .boundingBox();
      const box = await field.boundingBox();
      if (!head || !box) throw new Error(`no box for ${header}`);
      expect(box.x, header).toBeGreaterThanOrEqual(head.x);
      expect(box.x, header).toBeLessThan(head.x + head.width);
    }
  }
  await edit.getByLabel("Amount").fill("21.00");
  await page.keyboard.press("Escape");
  await expect(edit).toBeHidden();
  await expect(grid).toBeFocused();
  const toast = page
    .locator(".k-toast")
    .filter({ hasText: "Changes discarded" });
  await toast.getByRole("button", { name: "Undo" }).click();
  await expect(edit.getByLabel("Amount")).toHaveValue(/21/);
  await edit.getByLabel("Amount").press("Enter");
  await expect(edit).toBeHidden();
  await expect(rows.filter({ hasText: "21.00" })).toHaveCount(1);

  // AC17: an unbalanced split left by clicking another row stays as a draft.
  await rows.filter({ hasText: "21.00" }).getByRole("gridcell").nth(1).click();
  await grid.focus();
  await page.keyboard.press("Enter");
  await edit.getByRole("button", { name: "Split" }).click();
  await edit
    .getByRole("group", { name: "Line 1" })
    .getByLabel("Amount")
    .fill("5.00");
  await rows
    .filter({ hasText: "Card payment" })
    .getByRole("gridcell")
    .nth(1)
    .click();
  await expect(edit.getByText("Draft", { exact: true })).toBeVisible();
  const sidebarChecking = page.getByRole("treeitem", { name: /Checking/ });
  await expect(
    sidebarChecking.getByText("Draft", { exact: true }),
  ).toBeVisible();

  // A new entry while the draft exists offers Go to draft and Discard draft.
  await grid.focus();
  await page.keyboard.press("n");
  await edit.getByRole("button", { name: "Discard draft" }).click();
  await expect(edit).toBeHidden();
  await expect(
    sidebarChecking.getByText("Draft", { exact: true }),
  ).toBeHidden();
  await expect(rows.filter({ hasText: "21.00" })).toHaveCount(1);
});
