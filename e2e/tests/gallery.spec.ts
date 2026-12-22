import { expect, test, type Page } from "@playwright/test";
import { expectNoAxeViolations } from "../helpers/axe";
import { layoutProblems, motionProblems } from "../helpers/checks";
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
  await page.emulateMedia({ forcedColors: "active" });
  await openGallery(page);
  // Every control keeps a border or an outline, its own or its field frame's (an input or an
  // icon button inside a combobox or amount field is framed by the field).
  const bare = await page.evaluate(() => {
    const framed = (el: HTMLElement) => {
      const cs = getComputedStyle(el);
      return (
        cs.borderStyle.split(" ").some((s) => s !== "none") ||
        cs.outlineStyle !== "none"
      );
    };
    return [
      ...document.querySelectorAll<HTMLElement>(
        "[data-section] :is(button, input, [role=combobox], [role=checkbox], [role=radio], [role=switch])",
      ),
    ]
      .filter((el) => {
        const r = el.getBoundingClientRect();
        return r.width > 2 && r.height > 2;
      })
      .filter((el) => {
        const r = el.getBoundingClientRect();
        for (let p: HTMLElement | null = el; p; p = p.parentElement) {
          const pr = p.getBoundingClientRect();
          // A frame fits the control: no more than 16 px taller.
          if (pr.height > r.height + 16) return true;
          if (framed(p)) return false;
        }
        return true;
      })
      .map((el) => el.outerHTML.slice(0, 100));
  });
  expect(bare).toEqual([]);
  // The focus outline is at least 2 px wide.
  for (const name of ["Fields", "Selection", "Data"]) {
    const section = page.locator(`[data-section="${name}"]`);
    await section.locator("h2").click();
    await page.keyboard.press("Tab");
    const width = await page.evaluate(() =>
      Number.parseFloat(
        getComputedStyle(document.activeElement as HTMLElement).outlineWidth,
      ),
    );
    expect(width, name).toBeGreaterThanOrEqual(2);
  }
  // A selected or checked element stands out from its section: by its background, or by a
  // border in another colour (the active tab's Highlight underline).
  const unmarked = await page.evaluate(() =>
    [
      ...document.querySelectorAll<HTMLElement>(
        "[data-section] :is([aria-selected=true], [aria-checked=true])",
      ),
    ]
      .filter((el) => el.getBoundingClientRect().width > 2)
      .filter((el) => {
        const section = el.closest("[data-section]") as HTMLElement;
        const ground = getComputedStyle(section).backgroundColor;
        const cs = getComputedStyle(el);
        const border = (["Top", "Right", "Bottom", "Left"] as const).some(
          (side) =>
            cs.getPropertyValue(`border-${side.toLowerCase()}-style`) !==
              "none" &&
            Number.parseFloat(
              cs.getPropertyValue(`border-${side.toLowerCase()}-width`),
            ) > 0 &&
            cs.getPropertyValue(`border-${side.toLowerCase()}-color`) !==
              ground,
        );
        return cs.backgroundColor === ground && !border;
      })
      .map((el) => el.outerHTML.slice(0, 100)),
  );
  expect(unmarked).toEqual([]);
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

test("UX-PRINCIPLES-AC9: reduced motion in the shell section: palette, drawer and book menu fade ≤ 100 ms only", async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await openGallery(page);
  const shell = page.locator('[data-section="Shell"]');
  await shell.getByRole("button", { name: "Open palette" }).click();
  await page.getByRole("dialog").waitFor();
  expect(await motionProblems(page), "palette").toEqual([]);
  await page.keyboard.press("Escape");
  // The palette returns focus to its button as it closes, which would close a drawer opened
  // before that: wait until it is gone and the focus is back on its button.
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(
    shell.getByRole("button", { name: "Open palette" }),
  ).toBeFocused();
  await shell.getByRole("button", { name: "Open drawer" }).click();
  const drawer = page.getByRole("dialog");
  await drawer.waitFor();
  expect(await motionProblems(page), "drawer").toEqual([]);
  await drawer.getByRole("button", { name: "Household" }).click();
  await page.getByRole("menu").waitFor();
  expect(await motionProblems(page), "book menu").toEqual([]);
});

test("UX-PRINCIPLES-AC4: account tree balances are right-aligned with tabular numerals", async ({
  page,
}) => {
  await openGallery(page);
  const amounts = page.locator(
    '[data-section="Shell"] [role=treeitem] [data-amount]',
  );
  await amounts.first().waitFor();
  const wrong = await amounts.evaluateAll((els) =>
    els
      .filter((el) => el.getBoundingClientRect().width > 0)
      .map((el) => {
        const box = el.closest("[role=treeitem]") as HTMLElement;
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
  expect(await amounts.count()).toBeGreaterThan(0);
  expect(wrong).toEqual([]);
});

test("UX-DESIGN-SYSTEM-AC5: compact makes controls and tree rows 28 px, keeping focus and scroll", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 500 });
  await openGallery(page);
  const theme = page.getByRole("combobox", { name: "Theme" });
  const row = page
    .locator('[data-section="Shell"]')
    .getByRole("treeitem")
    .first();
  await row.waitFor();
  expect((await theme.boundingBox())?.height).toBe(36);
  expect((await row.boundingBox())?.height).toBe(36);

  // The gallery scrolls the document.
  await page.evaluate(() => {
    window.scrollTo(0, 80);
  });
  const density = page.getByRole("combobox", { name: "Density" });
  // Focused without scrolling it into view, so the scroll position is the page's own.
  await density.evaluate((el) => {
    el.focus({ preventScroll: true });
  });
  expect(await page.evaluate(() => window.scrollY)).toBe(80);
  // What the user sees stays put: the element at the top of the window keeps its place
  // (Chrome's scroll anchoring adjusts scrollY for the shorter controls above it).
  await page.evaluate(() => {
    const el = document.elementFromPoint(640, 120) as HTMLElement;
    el.dataset.anchor = "";
  });
  const anchor = page.locator("[data-anchor]");
  const before = (await anchor.boundingBox())?.y ?? Number.NaN;
  // The closed select's typeahead picks Compact without opening the list.
  await page.keyboard.press("c");
  await expect(page.locator("html")).toHaveAttribute("data-density", "compact");
  expect((await theme.boundingBox())?.height).toBe(28);
  expect((await row.boundingBox())?.height).toBe(28);
  await expect(density).toBeFocused();
  expect(
    Math.abs(((await anchor.boundingBox())?.y ?? Number.NaN) - before),
  ).toBeLessThanOrEqual(1);
});

test("UX-DESIGN-SYSTEM: a code text area with more lines than rows keeps its height", async ({
  page,
}) => {
  await openGallery(page);
  const area = page
    .locator('[data-component="KTextarea"]')
    .getByRole("textbox", { name: "Script" });
  const height = () =>
    area.evaluate((el) =>
      Math.round(el.closest(".k-textarea")!.getBoundingClientRect().height),
    );
  const before = await height();
  await area.fill("-- line\n".repeat(40));
  expect(await height()).toBe(before);
});
