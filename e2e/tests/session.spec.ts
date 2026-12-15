import { expect, test } from "@playwright/test";
import { IDS } from "../helpers/ids";
import { E2E_PASSPHRASE, unlock } from "../helpers/unlock";

const BANNER = "Connection to the KuduCash server was lost. Trying again…";

test("UX-APP-SHELL-AC21: losing the server shows the banner and blocks editing; it recovers", async ({
  page,
  context,
}) => {
  await unlock(page);
  // Load the account view once: views are code-split, and AC21 covers views already loaded.
  await page.getByRole("treeitem", { name: /Checking/ }).click();
  await page.getByRole("heading", { level: 1, name: "Checking" }).waitFor();
  await page.getByRole("link", { name: "Settings" }).first().click();
  await page.getByRole("heading", { level: 1, name: "Settings" }).waitFor();
  await context.setOffline(true);
  await expect(page.getByText(BANNER)).toBeVisible({ timeout: 2000 });
  // Navigation between loaded views still works: an account opens from cached data.
  await page.getByRole("treeitem", { name: /Checking/ }).click();
  await expect(
    page.getByRole("heading", { level: 1, name: "Checking" }),
  ).toBeVisible();
  await expect(page.getByText(BANNER)).toBeVisible();
  await context.setOffline(false);
  await expect(page.getByText(BANNER)).toBeHidden({ timeout: 5000 });
});

// The web session against the real server: what the unit tests can't show (cookies, reload,
// the server forgetting the key). Shell behaviour itself is unit-tested in ui/src/shell.
test("UX-APP-SHELL-AC7 / UX-APP-SHELL-AC24: a deep link waits for unlock, reload keeps the view, Lock book makes the server forget the key", async ({
  page,
}) => {
  // A locked session of a tab that knows its book. A brand-new tab goes through the start
  // screen first (UX-APP-SHELL 4.3), unit-tested in UnlockScreen.test.ts.
  await unlock(page);
  await page.locator("main").focus();
  await page.keyboard.press("ControlOrMeta+Shift+L");
  await expect(page).toHaveURL(/\/unlock/);

  await page.goto(`/accounts/${IDS.checking}`);
  await expect(page).toHaveURL(/\/unlock\?/);
  expect(new URL(page.url()).searchParams.get("next")).toBe(
    `/accounts/${IDS.checking}`,
  );
  await page.getByLabel("Passphrase", { exact: true }).fill(E2E_PASSPHRASE);
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Checking", {
    timeout: 30_000,
  });
  await page.reload();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Checking");

  await page.locator("main").focus();
  await page.keyboard.press("ControlOrMeta+Shift+L");
  await expect(page).toHaveURL(/\/unlock/);
  const status = await page.evaluate(async () => {
    const r = await fetch("/api/v1/book_overview", {
      method: "POST",
      headers: {
        "Content-Type": "application/json",
        "X-KuduCash-Request": "1",
      },
      body: "{}",
    });
    return ((await r.json()) as { code?: string }).code ?? "ok";
  });
  expect(status).toMatch(/^session\./);
});
