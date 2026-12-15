import { expect, test, type Page } from "@playwright/test";
import { unlock } from "../helpers/unlock";

// The journey works in a book of its own, built by global-setup.ts like Household, so its
// changes can't affect other tests. Creating a book through the API would count against the
// unlock rate limit (FEAT-BOOK-CREATE 6) and slow down the wrong-passphrase tests after it.
const BOOK = "Accounts.kuducash";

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
  page.locator(".k-toast").filter({ hasText: text });

// Native drag and drop, toasts with Undo and the tree's focus need a real browser; the rules
// behind each step are covered by unit, component and integration tests (FEAT-ACCOUNTS).
test("FEAT-ACCOUNTS journey: add with a starting balance, categories, drag, rename, delete, undo", async ({
  browser,
}) => {
  test.slow();
  // Tall enough that the tree shows every row: a drag that scrolls moves the pointer.
  const page = await (
    await browser.newContext({ viewport: { width: 1280, height: 1000 } })
  ).newPage();
  await unlock(page, BOOK);

  // AC2: Add account with a starting balance; the new account opens.
  await runCommand(page, "Add account");
  const add = page.getByRole("dialog", { name: "Add account" });
  await add.getByLabel("Name").fill("Travel fund");
  await add.getByLabel("Starting balance").fill("1,250.00");
  await add.getByRole("button", { name: "Add account" }).click();
  await expect(page).toHaveURL(/\/accounts\/[0-9a-f-]+$/);
  await expect(row(page, "Travel fund")).toContainText("€1,250.00");

  await addCategory(page, "Hobbies");
  await addCategory(page, "Books");

  // AC12: drag Books onto Hobbies, undo, drag again.
  await row(page, "Books").dragTo(row(page, "Hobbies"));
  const moved = toast(page, "Moved 'Books' into Hobbies");
  await expect(moved).toBeVisible();
  await moved.getByRole("button", { name: "Undo" }).click();
  await expect(row(page, "Books")).toHaveAttribute("aria-level", "2");
  await row(page, "Books").dragTo(row(page, "Hobbies"));
  await expect(toast(page, "Moved 'Books' into Hobbies").last()).toBeVisible();
  await expect(row(page, "Hobbies")).toHaveAttribute("aria-expanded", "false");

  // AC21: F2 renames the focused row.
  await row(page, "Hobbies").locator(".account-tree__chevron").click();
  await expect(row(page, "Books")).toHaveAttribute("aria-level", "3");
  await row(page, "Books").click();
  await expect(tree(page)).toBeFocused();
  await page.keyboard.press("F2");
  const field = tree(page).getByRole("textbox", { name: "Name" });
  await expect(field).toBeFocused();
  await field.fill("Novels");
  await field.press("Enter");
  await expect(row(page, "Novels")).toBeVisible();
  await expect(tree(page)).toBeFocused();

  // AC16: Delete removes an empty account at once; Undo brings it back.
  await page.keyboard.press("Delete");
  const deleted = toast(page, "Deleted 'Novels'");
  await expect(deleted).toBeVisible();
  await expect(
    tree(page).getByRole("treeitem", { name: /^Novels/ }),
  ).toHaveCount(0);
  await expect(row(page, "Hobbies")).toBeVisible();
  await deleted.getByRole("button", { name: "Undo" }).click();
  await expect(row(page, "Novels")).toBeVisible();
});
