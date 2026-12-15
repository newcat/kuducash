import type { Page } from "@playwright/test";

export const E2E_PASSPHRASE = "e2e-passphrase-1";

/**
 * Unlocks a book through the API, then opens Overview: a shortcut for tests about something
 * else (the unlock screen's own journeys are in unlock.spec.ts).
 * A page whose session is already unlocked skips the unlock (key derivation is slow).
 */
export async function unlock(
  page: Page,
  file = "Household.kuducash",
  passphrase = E2E_PASSPHRASE,
): Promise<void> {
  await page.goto("/");
  const status = await page.evaluate(
    async ([file_name, passphrase]) => {
      const headers = {
        "Content-Type": "application/json",
        "X-KuduCash-Request": "1",
      };
      const current = await fetch("/api/v1/session_status", {
        method: "POST",
        headers,
        body: "{}",
      });
      if (current.ok) return "unlocked";
      const response = await fetch("/api/v1/unlock", {
        method: "POST",
        headers: {
          "Content-Type": "application/json",
          "X-KuduCash-Request": "1",
        },
        body: JSON.stringify({
          file_name,
          key: { kind: "passphrase", passphrase },
        }),
      });
      const body = (await response.json()) as { kind?: string };
      return body.kind ?? `http ${String(response.status)}`;
    },
    [file, passphrase] as const,
  );
  if (status !== "unlocked") throw new Error(`unlock failed: ${status}`);
  await page.goto("/overview");
  await page.getByRole("heading", { level: 1 }).waitFor();
}
