import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test, type Locator, type Page } from "@playwright/test";
import { collectCspViolations } from "../helpers/csp";
import { checkScreen } from "../helpers/screen";

// The one end-to-end test (AGENTS.md 4.2): the happy path through the most important
// features, against the real server and a book of its own. Every rule behind a step is
// tested at a lower layer; this proves the UI and the server work together in a browser.

const ORIGIN = "http://127.0.0.1:7343";
const PASSPHRASE = "harbor lantern pebble orchid";
const WRONG = "not the passphrase";
const BOOK = "Journey book";
const KEY_PATTERN = /[0-9A-Z]{4}(?:-[0-9A-Z]{4}){13}/;
const STATEMENT = fileURLToPath(
  new URL(
    "../../tests/fixtures/import/statements/twelve/camt053-08.xml",
    import.meta.url,
  ),
);
const LOG = fileURLToPath(
  new URL("../.logs/kuducash-server.log", import.meta.url),
);

/** Types a date into a date field, as digits in the en-US order (MMDDYYYY). */
async function typeDate(
  page: Page,
  field: Locator,
  digits: string,
): Promise<void> {
  await field.getByRole("spinbutton").first().click();
  await page.keyboard.type(digits);
}

/** Runs a palette command by its English label, by keyboard. */
async function command(page: Page, label: string): Promise<void> {
  await page.locator("main").focus();
  await page.keyboard.press("ControlOrMeta+K");
  await page.getByRole("dialog").waitFor();
  await page.keyboard.type(label);
  await page.keyboard.press("Enter");
}

test("Journey: create a book, enter, import, reconcile, undo, reload, lock and unlock (UX-PRINCIPLES-AC2, AC7, AC17; UX-DESIGN-SYSTEM-AC6; NFR-SECURITY-AC16, AC18)", async ({
  page,
}) => {
  test.setTimeout(300_000);
  const foreign: string[] = [];
  const fonts: { url: string; status: number }[] = [];
  page.on("request", (r) => {
    const url = new URL(r.url());
    if (!["data:", "blob:"].includes(url.protocol) && url.origin !== ORIGIN)
      foreign.push(r.url());
  });
  page.on("response", (r) => {
    if (/inter.*\.woff2/i.test(r.url()))
      fonts.push({ url: new URL(r.url()).pathname, status: r.status() });
  });
  const violations = collectCspViolations(page);
  const problems: Record<string, string[]> = {};
  const check = async (name: string) => {
    const found = await checkScreen(page, name);
    if (found.length > 0) problems[name] = found;
  };

  // 1. Create a protected book in web mode (FEAT-BOOK-CREATE).
  await page.goto("/start");
  await page.getByRole("button", { name: "Create a book" }).first().click();
  await expect(page.getByText("Step 1 of 4: Your book")).toBeVisible();
  await check("setup");
  await page.getByLabel("Name").fill(BOOK);
  // In euros, as the statement is: the browser's en-US region would suggest US dollars.
  await page.getByRole("combobox", { name: "Main currency" }).fill("EUR");
  await page.getByRole("option", { name: /^EUR — / }).click();
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByText("Step 2 of 4: Protection")).toBeVisible();
  await page.getByLabel("Passphrase", { exact: true }).fill(PASSPHRASE);
  await page.getByLabel("Repeat passphrase").fill(PASSPHRASE);
  await page.getByRole("button", { name: "Create book" }).click();
  // The recovery key is a step of its own in the setup flow.
  await expect(
    page.getByRole("heading", { name: "Save your recovery key" }),
  ).toBeVisible({ timeout: 30_000 });
  await check("recovery key");
  const recoveryKey =
    KEY_PATTERN.exec((await page.locator("main").textContent()) ?? "")?.[0] ??
    "";
  expect(recoveryKey).not.toBe("");
  await page
    .getByRole("checkbox", { name: "I've saved my recovery key" })
    .click();
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByText("Step 3 of 4: Your accounts")).toBeVisible();
  await page.getByLabel("Balance today").first().fill("1,250.00");
  await page.getByRole("button", { name: "Continue" }).click();
  await expect(page.getByText("Step 4 of 4: Categories")).toBeVisible();
  await page.getByRole("button", { name: "Finish" }).click();
  await expect(page).toHaveURL(/\/overview$/);
  await expect(
    page.getByText("Your book is ready.", { exact: true }),
  ).toBeVisible();
  await check("overview");

  // 2. Enter a transaction in the register (FEAT-REGISTER).
  await page.getByRole("treeitem", { name: /Checking/ }).click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();
  const grid = page.getByRole("grid");
  await page.locator("body").click({ position: { x: 1, y: 1 } });
  await page.keyboard.press("n");
  const entry = page.getByRole("group", { name: "New transaction" });
  await typeDate(page, entry.locator('[data-field="date"]'), "11022026");
  await entry.getByRole("combobox", { name: "Description" }).fill("REWE Markt");
  // Picked from the list once it shows the match: Tab before then would leave it empty.
  await entry.getByRole("combobox", { name: "Category" }).fill("Groceries");
  await page
    .getByRole("option", { name: /Groceries/ })
    .first()
    .waitFor();
  await page.keyboard.press("Enter");
  await expect(entry.getByRole("radio", { name: "Money out" })).toBeChecked();
  await entry.getByLabel("Amount").fill("42.50");
  await page.keyboard.press("Enter");
  await expect(
    grid.getByRole("row").filter({ hasText: "REWE Markt" }),
  ).toHaveCount(1);
  // The register's screen checks run on a freshly opened register.
  await page.getByRole("link", { name: "Overview" }).click();
  await page.getByRole("treeitem", { name: /Checking/ }).click();
  await expect(
    grid.getByRole("row").filter({ hasText: "REWE Markt" }),
  ).toHaveCount(1);
  await check("register");

  // 3. Import a bank statement: line 1 matches the entry above (FEAT-IMPORT-BANK).
  await command(page, "Import statement");
  await page.getByLabel("Statement file").setInputFiles(STATEMENT);
  const lines = page.getByRole("grid", { name: "Statement lines" });
  await expect(lines).toBeVisible({ timeout: 30_000 });
  await expect(page.getByText("Ready to import: 1")).toBeVisible();
  await check("import review");
  await lines.focus();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("k");
  const categoryDialog = page.getByRole("dialog");
  await expect(
    categoryDialog.getByRole("combobox", { name: "Category" }),
  ).toBeFocused();
  await page.keyboard.type("Salary");
  await page
    .getByRole("option", { name: /Salary/ })
    .first()
    .waitFor();
  await page.keyboard.press("Enter");
  await categoryDialog.getByRole("button", { name: "Set category" }).focus();
  await page.keyboard.press("Enter");
  await expect(page.getByText("Ready to import: 2")).toBeVisible();
  await page.keyboard.press("ControlOrMeta+Enter");
  await expect(
    page.getByText("Import finished: 1 transaction added, 1 matched.").first(),
  ).toBeVisible();
  // The ten lines left are undecided, not decisions, so the register opens without asking.
  await page.getByRole("button", { name: "Show in register" }).click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();
  await expect(
    grid.getByRole("row").filter({ hasText: "Acme Corp" }),
  ).toHaveCount(1);

  // 4. Reconcile against the statement, then undo (FEAT-RECONCILE). The opening balance is
  // dated today, after 30 Nov, so only the two November transactions are listed:
  // −42.50 + 1,200.00 = 1,157.50.
  await page.getByRole("button", { name: "More actions" }).click();
  await page.getByRole("menuitem", { name: "Reconcile…" }).click();
  const statement = page.getByRole("dialog", { name: "Reconcile Checking" });
  await typeDate(page, statement, "11302026");
  await statement
    .getByRole("textbox", { name: "Balance on statement" })
    .fill("1157.50");
  await statement.getByRole("button", { name: "Continue" }).click();
  await expect(page).toHaveURL(/\/reconcile$/);
  await expect(grid.getByRole("row")).toHaveCount(3);
  await check("reconcile");
  // Both lines came from the bank statement, so the import already ticked them.
  await expect(
    grid.getByRole("checkbox", { name: "REWE Markt" }),
  ).toBeChecked();
  await expect(grid.getByRole("checkbox", { name: "Acme Corp" })).toBeChecked();
  await expect(
    page.getByRole("region", { name: "Reconciliation summary" }),
  ).toContainText("Balanced");
  await page.getByRole("button", { name: "Finish", exact: true }).click();
  await expect(
    page.getByText("Reconciled Checking to Nov 30, 2026.", { exact: true }),
  ).toBeVisible();
  await expect(page.getByText("Reconciliation in progress")).toBeHidden();
  await page
    .locator(".k-toast")
    .filter({ hasText: "Reconciled Checking" })
    .getByRole("button", { name: "Undo" })
    .click();
  await expect(page.getByText("Reconciliation in progress")).toBeVisible();

  // 5. History shows the reconciliation and its undo (FEAT-HISTORY).
  await command(page, "History");
  const history = page.getByRole("grid");
  await expect(
    history.getByText("Undid: Reconciled 'Checking' to 2026-11-30"),
  ).toBeVisible();
  await check("history");

  // 6. A reload keeps the session and the view (UX-APP-SHELL).
  await page.getByRole("treeitem", { name: /Checking/ }).click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();
  await page.reload();
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();
  await expect(page.getByText("Reconciliation in progress")).toBeVisible();

  // 7. Lock, a wrong passphrase, then the right one (FEAT-UNLOCK).
  await page.locator("main").focus();
  await page.keyboard.press("ControlOrMeta+Shift+L");
  await expect(page).toHaveURL(/\/unlock/);
  await check("unlock");
  const passphrase = page.getByLabel("Passphrase", { exact: true });
  await passphrase.fill(WRONG);
  await page.keyboard.press("Enter");
  await expect(
    page.getByText("That passphrase doesn't unlock this book."),
  ).toBeVisible({ timeout: 30_000 });
  await passphrase.fill(PASSPHRASE);
  await page.keyboard.press("Enter");
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible({ timeout: 30_000 });
  await expect(
    grid.getByRole("row").filter({ hasText: "REWE Markt" }),
  ).toHaveCount(1);
  await expect(
    grid.getByRole("row").filter({ hasText: "Acme Corp" }),
  ).toHaveCount(1);

  // Browser-only checks of every screen above, and of the whole run.
  expect(problems).toEqual({});
  // UX-PRINCIPLES-AC17, UX-DESIGN-SYSTEM-AC6: nothing leaves the origin; Inter is bundled.
  expect(foreign).toEqual([]);
  expect(
    fonts.some((f) => f.url.startsWith("/assets/") && f.status === 200),
  ).toBe(true);
  expect(
    await page.evaluate(() => document.fonts.check('14px "Inter Variable"')),
  ).toBe(true);
  // NFR-SECURITY-AC16: the built UI runs without CSP violations.
  expect(violations()).toEqual([]);
  // NFR-SECURITY-AC18: the server log holds no secrets and none of the book's data.
  const log = readFileSync(LOG, "utf8");
  for (const text of [
    PASSPHRASE,
    WRONG,
    recoveryKey,
    BOOK,
    "Checking",
    "REWE Markt",
    "Acme Corp",
    "1250.00",
    "1,250",
    "42.50",
    "1157.50",
    "DE89370400440532013000",
  ])
    expect(log, text).not.toContain(text);
  expect(log).not.toMatch(KEY_PATTERN);
  // Session ids travel in the cookie; neither its name with a value nor a bearer token is logged.
  expect(log).not.toMatch(
    /kuducash_session=|session[_-]?id["'=:\s]+[A-Za-z0-9_-]{16,}/i,
  );
});
