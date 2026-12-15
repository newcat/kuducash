import { expect, test, type Page } from "@playwright/test";
import { IDS } from "../helpers/ids";
import { unlock } from "../helpers/unlock";

// A book of its own (global-setup.ts), so the changes made here don't show elsewhere.
const BOOK = "History.kuducash";

/** Adds a transaction through the API, as another tab would. */
async function addTransaction(page: Page, description: string): Promise<void> {
  const status = await page.evaluate(
    async ([checking, groceries, description]) => {
      const headers = {
        "Content-Type": "application/json",
        "X-KuduCash-Request": "1",
      };
      const post = (name: string, body: unknown) =>
        fetch(`/api/v1/${name}`, {
          method: "POST",
          headers,
          body: JSON.stringify(body),
        });
      const accounts = (await (
        await post("list_accounts", { offset: 0, limit: 500 })
      ).json()) as {
        rows: { id: string; commodity: string }[];
      };
      const currency =
        accounts.rows.find((a) => a.id === checking)?.commodity ?? "";
      const split = (account: string, value: string) => ({
        id: null,
        account,
        value,
        amount: value,
        memo: "",
        action: null,
        reconcile: { kind: "not_reconciled" },
      });
      const response = await post("create_transaction", {
        draft: {
          currency,
          post_date: new Date().toISOString().slice(0, 10),
          number: null,
          description,
          notes: null,
          splits: [split(checking, "-9.99"), split(groceries, "9.99")],
        },
      });
      return response.status;
    },
    [IDS.checking, IDS.groceries, description] as const,
  );
  expect(status).toBe(200);
}

// Focus events between two real tabs need a browser and the server.
test('FEAT-HISTORY-AC17: a change in tab 2 shows "1 newer change" in tab 1 on focus (web mode)', async ({
  context,
}) => {
  const one = await context.newPage();
  await unlock(one, BOOK);
  await one.goto("/history");
  const grid = one.getByRole("grid");
  await grid.getByRole("row").nth(1).waitFor();
  const top = await grid.getByRole("row").nth(1).textContent();

  const two = await context.newPage();
  await two.goto("/overview");
  await addTransaction(two, "Corner shop");

  await one.bringToFront();
  await one.evaluate(() => window.dispatchEvent(new Event("focus")));
  await expect(one.getByText("1 newer change.")).toBeVisible();
  // The rows stay where they were until the user asks for the newer ones.
  await expect(grid.getByRole("row").nth(1)).toHaveText(top ?? "");
  await one.getByRole("button", { name: "Show them" }).click();
  await expect(
    grid.getByRole("row").filter({ hasText: "Corner shop" }).first(),
  ).toBeVisible();
});

// Virtualised rows, the context menu and history navigation need a browser; the rules behind
// these steps are covered by component and integration tests (FEAT-HISTORY).
test("FEAT-HISTORY-AC2 journey: add, edit, Show history on the row, the entry, and Back", async ({
  page,
}) => {
  test.slow();
  await unlock(page, BOOK);
  await addTransaction(page, "Bakery Krume");
  await page.goto(`/accounts/${IDS.checking}`);
  const grid = page.getByRole("grid");
  const row = grid.getByRole("row").filter({ hasText: "Bakery Krume" });
  await row.getByRole("gridcell").nth(1).click();

  // Edit the amount.
  await grid.focus();
  await page.keyboard.press("Enter");
  const edit = page.getByRole("group", { name: "Edit transaction" });
  await edit.getByLabel("Amount").fill("12.50");
  await edit.getByLabel("Amount").press("Enter");
  await expect(edit).toBeHidden();
  await expect(row).toContainText("12.50");

  // Show history on the row.
  await row.getByRole("gridcell").nth(1).click({ button: "right" });
  await page.getByRole("menuitem", { name: "Show history" }).click();
  await expect(page).toHaveURL(/\/history\/transactions\/[0-9a-f-]+$/);
  await expect(page.getByRole("heading", { level: 1 })).toContainText(
    "Bakery Krume",
  );
  const entries = page.locator(".item-entry");
  await expect(entries).toHaveCount(2);

  // The newest entry, the edit, shows the amount before and after.
  await entries.first().getByRole("link").first().click();
  await expect(page).toHaveURL(/\/history\/entries\/\d+$/);
  await expect(page.locator("main")).toContainText("9.99");
  await expect(page.locator("main")).toContainText("12.50");

  // Back twice returns to the register with the row still selected.
  await page.goBack();
  await page.goBack();
  await expect(page).toHaveURL(/\/accounts\/.+\/transactions\/[0-9a-f-]+$/);
  await expect(grid.locator('[aria-selected="true"]')).toContainText(
    "Bakery Krume",
  );
});
