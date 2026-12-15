import { expect, test } from "@playwright/test";

const PASSPHRASE = "harbor lantern pebble orchid";

// The critical journey of FEAT-BOOK-CREATE in web mode: a real cookie session from creation,
// real key derivation and real SQLite (unit tests cover each step against a mock client).
test("FEAT-BOOK-CREATE-AC4 / AC6 / AC8 / AC11: create a protected book in web mode, save the key, add accounts and categories, land on Overview", async ({
  page,
}) => {
  test.slow();
  await page.goto("/start");
  await page.getByRole("button", { name: "Create a book" }).first().click();
  await expect(page.getByText("Step 1 of 4: Your book")).toBeVisible();
  await page.getByLabel("Name").fill("Journey book");
  await page.getByRole("button", { name: "Continue" }).click();

  await expect(page.getByText("Step 2 of 4: Protection")).toBeVisible();
  await expect(
    page.getByRole("radio", { name: "Don't protect this book" }),
  ).toHaveCount(0);
  await page.getByLabel("Passphrase", { exact: true }).fill(PASSPHRASE);
  await page.getByLabel("Repeat passphrase").fill(PASSPHRASE);
  await page.getByRole("button", { name: "Create book" }).click();

  await expect(
    page.getByRole("heading", { name: "Save your recovery key" }),
  ).toBeVisible({
    timeout: 30_000,
  });
  await page
    .getByRole("checkbox", { name: "I've saved my recovery key" })
    .click();
  await page.getByRole("button", { name: "Continue" }).click();

  await expect(page.getByText("Step 3 of 4: Your accounts")).toBeVisible();
  await page.getByLabel("Balance today").first().fill("1,250.00");
  await page.getByRole("button", { name: "Continue" }).click();

  await expect(page.getByText("Step 4 of 4: Categories")).toBeVisible();
  await page.getByRole("treeitem", { name: "Education" }).click();
  await page.getByRole("button", { name: "Finish" }).click();

  await expect(page).toHaveURL(/\/overview$/);
  await expect(
    page.getByText("Your book is ready.", { exact: true }),
  ).toBeVisible();
  await expect(page).toHaveTitle(/Journey book — KuduCash/);
  await expect(page.getByRole("treeitem", { name: /Checking/ })).toBeVisible();
  await expect(page.getByRole("treeitem", { name: /Food/ })).toBeVisible();
  await expect(page.getByRole("treeitem", { name: /Education/ })).toHaveCount(
    0,
  );

  // The next test starts without this book's session.
  await page.locator("main").focus();
  await page.keyboard.press("ControlOrMeta+Shift+L");
  await expect(page).toHaveURL(/\/unlock/);
});
