import { expect, type Page } from "@playwright/test";
import { axeViolations } from "./axe";
import { layoutProblems, tabWalk } from "./checks";

/**
 * Waits until the screen is still: fonts loaded and no finite animation running. Endless
 * ones (a pending spinner) never end, so they don't count.
 */
async function settled(page: Page): Promise<void> {
  await page.evaluate(() => document.fonts.ready);
  await page.waitForFunction(() =>
    document
      .getAnimations()
      .every(
        (a) =>
          a.playState !== "running" ||
          a.effect?.getComputedTiming().iterations === Infinity,
      ),
  );
}

/**
 * The browser-only checks of one journey screen (UX-PRINCIPLES-AC2, AC7; UX-DESIGN-SYSTEM-AC16):
 * axe, clipped or overlapping controls, and a Tab walk with visible focus. Returns the
 * problems, each prefixed with its check; an empty list when there are none.
 */
export async function checkScreen(page: Page, name: string): Promise<string[]> {
  // A toast leaves on its own timer, which would change the screen mid-check: dismiss them.
  // A toast may leave by itself before its button is clicked; the count below decides.
  const dismiss = page
    .locator(".k-toast")
    .getByRole("button", { name: "Dismiss" });
  for (const button of await dismiss.all()) {
    await button.click({ timeout: 1_000 }).catch(() => undefined);
  }
  await expect(page.locator(".k-toast")).toHaveCount(0);
  await settled(page);
  const problems = [
    ...(await axeViolations(page)).map(
      (v) => `axe: ${v.rule} (${String(v.impact)}) ${v.nodes.join(", ")}`,
    ),
    ...(await layoutProblems(page)).map((p) => `layout: ${p}`),
  ];
  const walk = await tabWalk(page);
  problems.push(
    ...walk.missed.map((el) => `tab: never reached: ${el}`),
    ...walk.thinRing.map((el) => `tab: focus ring under 2 px: ${el}`),
    ...(JSON.stringify(walk.backward) === JSON.stringify(walk.forward)
      ? []
      : ["tab: Shift+Tab reaches other elements than Tab"]),
  );
  return problems.map((p) => `${name}: ${p}`);
}
