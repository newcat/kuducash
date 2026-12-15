import { expect, test } from "@playwright/test";
import { axeViolations } from "../helpers/axe";
import { layoutProblems, motionProblems, tabWalk } from "../helpers/checks";
import { unlock } from "../helpers/unlock";
import { SHELL_VIEWS, tour, WIDE_VIEWS } from "../helpers/views";

// Each check visits every shell view on one page (helpers/views.ts tour).
for (const theme of ["light", "dark"] as const) {
  test(`UX-PRINCIPLES-AC7: no contrast or other axe violations in any shell view (${theme})`, async ({
    page,
  }) => {
    await page.emulateMedia({ colorScheme: theme });
    const problems = await tour(page, SHELL_VIEWS, async () => {
      const themed =
        (await page.locator("html").getAttribute("data-theme")) === theme;
      return [
        ...(themed
          ? []
          : [{ rule: "theme not applied", impact: null, nodes: [] }]),
        ...(await axeViolations(page)),
      ];
    });
    expect(problems).toEqual({});
  });
}

test("UX-PRINCIPLES-AC2: every shell view is fully keyboard traversable with visible focus", async ({
  page,
}) => {
  const problems = await tour(page, SHELL_VIEWS, async () => {
    const walk = await tabWalk(page);
    return [
      ...walk.missed.map((el) => `never reached by Tab: ${el}`),
      ...walk.thinRing.map((el) => `focus ring under 2 px: ${el}`),
      ...(JSON.stringify(walk.backward) === JSON.stringify(walk.forward)
        ? []
        : ["Shift+Tab reaches other elements than Tab"]),
    ];
  });
  expect(problems).toEqual({});
});

test("UX-PRINCIPLES-AC4: amounts in the tree are right-aligned with tabular numerals", async ({
  page,
}) => {
  await unlock(page);
  const check = () =>
    page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>("[data-amount]")]
        .filter((el) => el.getBoundingClientRect().width > 0)
        .map((el) => {
          const cs = getComputedStyle(el);
          // Right-aligned: the amount's right edge sits at its container's content edge.
          const box = (el.closest("td, [role=gridcell], [role=treeitem]") ??
            el.parentElement) as HTMLElement;
          const pad = Number.parseFloat(getComputedStyle(box).paddingRight);
          const gap =
            box.getBoundingClientRect().right -
            pad -
            el.getBoundingClientRect().right;
          return {
            text: el.textContent?.trim(),
            tabular: cs.fontVariantNumeric.includes("tabular-nums"),
            aligned: gap < 1.5,
          };
        })
        .filter((a) => !a.tabular || !a.aligned),
    );
  expect(await page.locator("[data-amount]").count()).toBeGreaterThan(0);
  expect(await check()).toEqual([]);
  // The gallery's KTable is checked in gallery.spec.ts (the gallery is its own build).
});

test("UX-PRINCIPLES-AC9: reduced motion in the shell: palette, menu, drawer animate opacity ≤ 100 ms only", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.setViewportSize({ width: 768, height: 900 });
  await unlock(page);
  await page.locator("main").focus();
  await page.keyboard.press("ControlOrMeta+K");
  expect(await motionProblems(page), "palette").toEqual([]);
  await page.keyboard.press("Escape");
  await page.locator("[data-sidebar-toggle]").click();
  expect(await motionProblems(page), "drawer").toEqual([]);
  await page.getByRole("button", { name: "Household" }).click();
  expect(await motionProblems(page), "book menu").toEqual([]);
});

test("UX-PRINCIPLES-AC10: 200 % zoom at 1024×640 keeps every control of every view reachable without overlap", async ({
  page,
}) => {
  // The CSS viewport of a 1024×640 window at 200 % zoom.
  await page.setViewportSize({ width: 512, height: 320 });
  const problems = await tour(page, WIDE_VIEWS, async (view) => {
    const found: unknown[] = await layoutProblems(page);
    // The sidebar stays reachable through its toggle; screens without a book have none.
    const withSidebar = ![
      "start",
      "unlock",
      "setup step 1",
      "setup step 2",
      "import step 1",
      "palette",
      "shortcut help",
    ].includes(view.name);
    if (
      withSidebar &&
      !(await page.locator("[data-sidebar-toggle]").isVisible())
    )
      found.push("sidebar toggle not visible");
    return found;
  });
  expect(problems).toEqual({});
});
