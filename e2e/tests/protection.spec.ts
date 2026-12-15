import { expect, test } from "@playwright/test";
import { E2E_PASSPHRASE, unlock } from "../helpers/unlock";

const OLD = E2E_PASSPHRASE;
const NEW = "harbor lantern pebble orchid";

// A book of its own, built by global-setup.ts, so the passphrase change can't affect other
// tests. Creating it through the API would count against the unlock rate limit
// (FEAT-BOOK-CREATE 6) and slow down the wrong-passphrase tests after it.
const BOOK = "Protection.kuducash";

// Two real sessions on the server: a passphrase change in one ends the other.
test("FEAT-BOOK-ENCRYPTION-AC7 / AC10: change passphrase ends the other context's session; the new passphrase unlocks after lock", async ({
  browser,
}) => {
  test.slow();
  const a = await (await browser.newContext()).newPage();
  const b = await (await browser.newContext()).newPage();
  await unlock(a, BOOK, OLD);
  await unlock(b, BOOK, OLD);

  await a.goto("/settings/book");
  await a.getByRole("button", { name: "Change passphrase…" }).click();
  await a.getByLabel("Current passphrase or recovery key").fill(OLD);
  await a.getByLabel("Passphrase", { exact: true }).fill(NEW);
  await a.getByLabel("Repeat passphrase").fill(NEW);
  await a.getByRole("button", { name: "Continue" }).click();
  const confirm = a.getByRole("alertdialog", { name: "Change passphrase?" });
  await expect(confirm.getByRole("button", { name: "Cancel" })).toBeFocused({
    timeout: 30_000,
  });
  await confirm.getByRole("button", { name: "Change passphrase" }).click();
  await expect(
    a.getByRole("dialog", { name: "Save your recovery key" }),
  ).toBeVisible({
    timeout: 60_000,
  });
  await a.getByRole("checkbox", { name: "I've saved my recovery key" }).click();
  await a.getByRole("button", { name: "Continue" }).click();
  // Exact: the toast library also announces the text, after "Notifications", for a moment.
  await expect(
    a.getByText("Passphrase changed.", { exact: true }),
  ).toBeVisible();

  // Session A goes on; session B was ended (NFR-SECURITY 4).
  await a.goto("/overview");
  await expect(a.getByRole("heading", { level: 1 })).toBeVisible();
  await b.reload();
  await expect(b).toHaveURL(/\/unlock|\/start/);

  // After a lock, only the new passphrase unlocks.
  await a.locator("main").focus();
  await a.keyboard.press("ControlOrMeta+Shift+L");
  await expect(a).toHaveURL(/\/unlock/);
  await a.getByLabel("Passphrase", { exact: true }).fill(OLD);
  await a.keyboard.press("Enter");
  await expect(
    a.getByText("That passphrase doesn't unlock this book."),
  ).toBeVisible({
    timeout: 30_000,
  });
  await a.getByLabel("Passphrase", { exact: true }).fill(NEW);
  await a.keyboard.press("Enter");
  await expect(a).toHaveURL(/\/overview/, { timeout: 30_000 });
  await a.locator("main").focus();
  await a.keyboard.press("ControlOrMeta+Shift+L");
  await expect(a).toHaveURL(/\/unlock/);
});
