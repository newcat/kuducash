import { expect, test, type Page } from "@playwright/test";

const PASSPHRASE = "copper willow saddle beacon";

/** A book of its own, so the journey's accounts can't affect other tests. */
async function createBook(page: Page): Promise<void> {
  await page.goto("/");
  await page.evaluate(async (passphrase) => {
    const r = await fetch("/api/v1/create_book", {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-Ocash-Request": "1" },
      body: JSON.stringify({
        folder: null,
        name: "Accounts journey",
        default_currency: "EUR",
        protection: { kind: "passphrase", passphrase },
        remember: false,
      }),
    });
    const body = (await r.json()) as { file_name?: string; code?: string };
    if (!body.file_name)
      throw new Error(`create_book failed: ${body.code ?? String(r.status)}`);
  }, PASSPHRASE);
  await page.goto("/overview");
  await page.getByRole("heading", { level: 1 }).waitFor();
}

async function runCommand(page: Page, label: string): Promise<void> {
  await page.locator("main").focus();
  await page.keyboard.press("ControlOrMeta+K");
  await page.getByRole("dialog").waitFor();
  await page.keyboard.type(label);
  await page.keyboard.press("Enter");
}

async function addCategory(page: Page, name: string): Promise<void> {
  await runCommand(page, "Add category");
  const dialog = page.getByRole("dialog", { name: "Add category" });
  await dialog.getByLabel("Name").fill(name);
  await dialog.getByRole("button", { name: "Add category" }).click();
  await expect(dialog).toBeHidden();
}

const tree = (page: Page) => page.getByRole("tree");
const row = (page: Page, name: string) =>
  tree(page).getByRole("treeitem", { name: new RegExp(`^${name}`) });
const toast = (page: Page, text: string) =>
  page.locator(".o-toast").filter({ hasText: text });

// Native drag and drop, toasts with Undo and the tree's focus need a real browser; the rules
// behind each step are covered by unit, component and integration tests (FEAT-ACCOUNTS).
test("FEAT-ACCOUNTS journey: add with a starting balance, categories, drag, rename, delete, undo", async ({
  browser,
}) => {
  test.slow();
  const page = await (await browser.newContext()).newPage();
  await createBook(page);

  // AC2: the empty tree's Add account, with a starting balance; the new account opens.
  await page.getByRole("button", { name: "Add account" }).click();
  const add = page.getByRole("dialog", { name: "Add account" });
  await add.getByLabel("Name").fill("Checking");
  await add.getByLabel("Starting balance").fill("1,250.00");
  await add.getByRole("button", { name: "Add account" }).click();
  await expect(page).toHaveURL(/\/accounts\/[0-9a-f-]+$/);
  await expect(row(page, "Checking")).toContainText("€1,250.00");

  await addCategory(page, "Food");
  await addCategory(page, "Coffee");

  // AC12: drag Coffee onto Food, undo, drag again.
  await row(page, "Coffee").dragTo(row(page, "Food"));
  const moved = toast(page, "Moved 'Coffee' into Food");
  await expect(moved).toBeVisible();
  await moved.getByRole("button", { name: "Undo" }).click();
  await expect(row(page, "Coffee")).toHaveAttribute("aria-level", "2");
  await row(page, "Coffee").dragTo(row(page, "Food"));
  await expect(toast(page, "Moved 'Coffee' into Food").last()).toBeVisible();
  await expect(row(page, "Food")).toHaveAttribute("aria-expanded", "false");

  // AC21: F2 renames the focused row.
  await row(page, "Food").locator(".account-tree__chevron").click();
  await expect(row(page, "Coffee")).toHaveAttribute("aria-level", "3");
  await row(page, "Coffee").click();
  await expect(tree(page)).toBeFocused();
  await page.keyboard.press("F2");
  const field = tree(page).getByRole("textbox", { name: "Name" });
  await expect(field).toBeFocused();
  await field.fill("Café");
  await field.press("Enter");
  await expect(row(page, "Café")).toBeVisible();
  await expect(tree(page)).toBeFocused();

  // AC16: Delete removes an empty account at once; Undo brings it back.
  await page.keyboard.press("Delete");
  const deleted = toast(page, "Deleted 'Café'");
  await expect(deleted).toBeVisible();
  await expect(tree(page).getByRole("treeitem", { name: /^Café/ })).toHaveCount(
    0,
  );
  await expect(row(page, "Food")).toBeVisible();
  await deleted.getByRole("button", { name: "Undo" }).click();
  await expect(row(page, "Café")).toBeVisible();
});
