import { expect, test, type Page } from "@playwright/test";
import { expectNoAxeViolations } from "../helpers/axe";
import { layoutProblems } from "../helpers/checks";
import { openGallery, type Density, type Theme } from "../helpers/gallery";

// Each theme and each density once: contrast depends on the theme, target sizes on the density.
for (const [theme, density] of [
  ["light", "comfortable"],
  ["dark", "compact"],
] as [Theme, Density][]) {
  test(`UX-DESIGN-SYSTEM-AC9: no axe violations (${theme}, ${density})`, async ({
    page,
  }) => {
    await openGallery(page, { theme, density });
    await expectNoAxeViolations(page);
  });
}

/** Every element the Tab key reaches, as described by the browser after each press. */
async function tabThrough(page: Page) {
  await page.locator("body").click({ position: { x: 1, y: 1 } });
  const seen = new Set<string>();
  const results: {
    id: string;
    width: number;
    style: string;
    contrast: number;
  }[] = [];
  for (let i = 0; i < 400; i++) {
    await page.keyboard.press("Tab");
    const info = await page.evaluate(() => {
      const el = document.activeElement as HTMLElement | null;
      if (!el || el === document.body) return null;
      const r = el.getBoundingClientRect();
      // Focus guards of portals and toasts are 1 px and never visible.
      if (r.width <= 2 || r.height <= 2)
        return { skip: true, id: el.outerHTML.slice(0, 80) };
      const cs = getComputedStyle(el);
      const parse = (c: string) => {
        const m =
          /rgba?\(([\d.]+),? ([\d.]+),? ([\d.]+)(?:,? \/? ?([\d.]+))?\)/.exec(
            c,
          );
        return m
          ? {
              rgb: [m[1], m[2], m[3]].map(Number),
              a: m[4] === undefined ? 1 : Number(m[4]),
            }
          : null;
      };
      const lum = (rgb: number[]) => {
        const [r2, g, b] = rgb.map((v) => {
          const s = v / 255;
          return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
        }) as [number, number, number];
        return 0.2126 * r2 + 0.7152 * g + 0.0722 * b;
      };
      let bg: number[] = [255, 255, 255];
      for (
        let p: HTMLElement | null = el.parentElement;
        p;
        p = p.parentElement
      ) {
        const c = parse(getComputedStyle(p).backgroundColor);
        if (c && c.a >= 1) {
          bg = c.rgb;
          break;
        }
      }
      const fg = parse(cs.outlineColor)?.rgb ?? [0, 0, 0];
      const [hi, lo] = [lum(fg), lum(bg)].sort((a, b) => b - a) as [
        number,
        number,
      ];
      const path = el.id || `${el.tagName}.${el.className}`.slice(0, 80);
      return {
        skip: false,
        id: `${path}@${String(Math.round(r.x))},${String(Math.round(r.y))}`,
        width: Number.parseFloat(cs.outlineWidth),
        style: cs.outlineStyle,
        contrast: (hi + 0.05) / (lo + 0.05),
      };
    });
    if (!info) continue;
    if (seen.has(info.id)) break;
    seen.add(info.id);
    if (!info.skip && "width" in info)
      results.push(info as (typeof results)[number]);
  }
  return results;
}

test("UX-DESIGN-SYSTEM-AC10: every focusable gallery element shows a ≥ 2 px focus ring with ≥ 3:1 contrast", async ({
  page,
}) => {
  for (const theme of ["light", "dark"] as Theme[]) {
    await openGallery(page, { theme });
    const results = await tabThrough(page);
    expect(results.length).toBeGreaterThan(20);
    const bad = results.filter(
      (r) => r.style === "none" || r.width < 2 || r.contrast < 3,
    );
    expect(bad, theme).toEqual([]);
  }
  await page.emulateMedia({ forcedColors: "active" });
  await openGallery(page);
  const forced = await tabThrough(page);
  expect(forced.filter((r) => r.style === "none")).toEqual([]);
});

test("UX-DESIGN-SYSTEM-AC11: reduced motion leaves only short opacity fades and a still pending indicator", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await openGallery(page);
  const check = async (what: string) => {
    const animations = await page.evaluate(() =>
      document.getAnimations().map((a) => {
        const effect = a.effect as KeyframeEffect | null;
        const timing = effect?.getComputedTiming();
        const props = new Set<string>();
        for (const k of effect?.getKeyframes() ?? []) {
          for (const p of Object.keys(k)) {
            if (
              !["offset", "easing", "composite", "computedOffset"].includes(p)
            )
              props.add(p);
          }
        }
        return {
          name:
            (a as CSSAnimation).animationName ??
            (a as CSSTransition).transitionProperty,
          props: [...props],
          duration: Number(timing?.duration ?? 0),
          iterations: Number(timing?.iterations ?? 1),
        };
      }),
    );
    const moving = animations.filter((a) => a.duration > 0);
    expect(
      moving.filter(
        (a) =>
          a.duration > 100 ||
          a.iterations !== 1 ||
          a.props.some((p) => p !== "opacity"),
      ),
      what,
    ).toEqual([]);
  };
  await page.getByRole("button", { name: "Open dialog" }).click();
  await check("dialog");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Actions menu" }).click();
  await check("menu");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Open popover" }).click();
  await check("popover");
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "Show toast" }).click();
  await check("toast");
  const spinner = page
    .locator('[data-component="KPending"] .k-pending__spinner')
    .first();
  expect(await spinner.evaluate((el) => el.getAnimations().length)).toBe(0);
});

test("UX-DESIGN-SYSTEM-AC15: forced colours keep borders, outlines, focus and selection visible", async ({
  page,
}) => {
  // Chromium paints a capture beyond the viewport without the forced-colours emulation, so each
  // section is shot inside a viewport tall enough to hold it.
  await page.setViewportSize({ width: 1280, height: 1000 });
  await page.emulateMedia({ forcedColors: "active" });
  await openGallery(page);
  for (const name of ["Fields", "Selection", "Data"]) {
    const section = page.locator(`[data-section="${name}"]`);
    await section.evaluate((el) => {
      el.scrollIntoView({ block: "start" });
    });
    await expect(section).toHaveScreenshot(`forced-${name}.png`);
  }
});

test("UX-DESIGN-SYSTEM-AC16: 1024×640 at 200 % zoom has no clipped or overlapping controls", async ({
  page,
}) => {
  // The CSS viewport a 1024×640 window has at 200 % zoom.
  await page.setViewportSize({ width: 512, height: 320 });
  await openGallery(page);
  const problems = await page.evaluate(() => {
    const out: string[] = [];
    const interactive = [
      ...document.querySelectorAll<HTMLElement>(
        '[data-component] :is(button, a[href], input, select, textarea, [role=combobox], [role=checkbox], [role=switch], [role=radio], [role=tab], [role=spinbutton], [tabindex="0"])',
      ),
    ].filter((el) => {
      const r = el.getBoundingClientRect();
      return (
        r.width > 2 &&
        r.height > 2 &&
        getComputedStyle(el).visibility !== "hidden"
      );
    });
    const name = (el: Element) =>
      `${el.closest("[data-component]")?.getAttribute("data-component") ?? "?"}:${el.tagName}${
        el.getAttribute("aria-label")
          ? `[${el.getAttribute("aria-label") ?? ""}]`
          : ""
      }:${(el.textContent ?? "").trim().slice(0, 20)}`;
    for (const el of interactive) {
      const cs = getComputedStyle(el);
      const scrolls = /(auto|scroll)/.test(cs.overflowX);
      if (
        !scrolls &&
        el.tagName !== "INPUT" &&
        el.scrollWidth > el.clientWidth + 1
      ) {
        out.push(
          `clipped ${name(el)} ${String(el.scrollWidth)}>${String(el.clientWidth)}`,
        );
      }
    }
    for (let i = 0; i < interactive.length; i++) {
      for (let j = i + 1; j < interactive.length; j++) {
        const a = interactive[i] as HTMLElement;
        const b = interactive[j] as HTMLElement;
        if (a.contains(b) || b.contains(a)) continue;
        const ra = a.getBoundingClientRect();
        const rb = b.getBoundingClientRect();
        const w = Math.min(ra.right, rb.right) - Math.max(ra.left, rb.left);
        const h = Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top);
        if (w > 1 && h > 1) out.push(`overlap ${name(a)} × ${name(b)}`);
      }
    }
    return out;
  });
  expect(problems).toEqual([]);
});

test("UX-PRINCIPLES-AC4: KTable amounts are right-aligned with tabular numerals", async ({
  page,
}) => {
  await openGallery(page);
  const wrong = await page.evaluate(() =>
    // Amounts in table cells; the section's loose KAmount samples aren't aligned to anything.
    [
      ...document.querySelectorAll<HTMLElement>(
        '[data-section="Data"] :is(td, [role=gridcell]) [data-amount]',
      ),
    ]
      .filter((el) => el.getBoundingClientRect().width > 0)
      .map((el) => {
        const box = (el.closest("td, [role=gridcell]") ??
          el.parentElement) as HTMLElement;
        const pad = Number.parseFloat(getComputedStyle(box).paddingRight);
        const gap =
          box.getBoundingClientRect().right -
          pad -
          el.getBoundingClientRect().right;
        return {
          text: el.textContent?.trim(),
          tabular:
            getComputedStyle(el).fontVariantNumeric.includes("tabular-nums"),
          aligned: gap < 1.5,
        };
      })
      .filter((a) => !a.tabular || !a.aligned),
  );
  expect(
    await page
      .locator('[data-section="Data"] :is(td, [role=gridcell]) [data-amount]')
      .count(),
  ).toBeGreaterThan(0);
  expect(wrong).toEqual([]);
});

test("NFR-I18N-AC16: German UI at the minimum window size clips nothing in any gallery section", async ({
  page,
}) => {
  await page.addInitScript(() => {
    localStorage.setItem(
      "kuducash.prefs.v1",
      JSON.stringify({ language: "de" }),
    );
  });
  await page.setViewportSize({ width: 1024, height: 640 });
  await openGallery(page);
  await expect(page.locator("html")).toHaveAttribute("lang", "de");
  const sections = await page
    .locator("[data-section]")
    .evaluateAll((els) => els.map((e) => e.getAttribute("data-section")));
  for (const name of sections) {
    const section = page.locator(`[data-section="${String(name)}"]`);
    await section.evaluate((el) => {
      el.scrollIntoView({ block: "start" });
    });
    expect(
      await layoutProblems(page, `[data-section="${String(name)}"]`),
      String(name),
    ).toEqual([]);
  }
});
