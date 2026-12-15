import type { Page } from "@playwright/test";

/** Interactive elements that are visible and could be overlapped or clipped. */
const INTERACTIVE =
  ':is(button, a[href], input, select, textarea, [role=combobox], [role=checkbox], [role=switch], [role=radio], [role=tab], [role=spinbutton], [role=treeitem], [tabindex="0"])';

/** Clipped and overlapping interactive elements under `scope` (UX-DESIGN-SYSTEM-AC16, NFR-I18N-AC16). */
export async function layoutProblems(
  page: Page,
  scope = "body",
): Promise<string[]> {
  return await page.evaluate(
    ([scopeSel, sel]) => {
      const out: string[] = [];
      const root = document.querySelector(scopeSel) ?? document.body;
      const visible = (el: HTMLElement) => {
        const r = el.getBoundingClientRect();
        if (
          r.width <= 2 ||
          r.height <= 2 ||
          getComputedStyle(el).visibility === "hidden"
        )
          return false;
        // Elements scrolled out of their container are reachable by scrolling, not overlapping.
        for (let p = el.parentElement; p; p = p.parentElement) {
          if (/(auto|scroll|hidden)/.test(getComputedStyle(p).overflow)) {
            const pr = p.getBoundingClientRect();
            if (
              r.bottom <= pr.top ||
              r.top >= pr.bottom ||
              r.right <= pr.left ||
              r.left >= pr.right
            )
              return false;
          }
        }
        return !el.closest('[aria-hidden="true"], [inert], .k-visually-hidden');
      };
      const interactive = [...root.querySelectorAll<HTMLElement>(sel)].filter(
        visible,
      );
      const name = (el: Element) =>
        `${el.tagName}${el.getAttribute("aria-label") ? `[${el.getAttribute("aria-label") ?? ""}]` : ""}:${(
          el.textContent ?? ""
        )
          .trim()
          .slice(0, 24)}`;
      for (const el of interactive) {
        const cs = getComputedStyle(el);
        if (
          !/(auto|scroll)/.test(cs.overflowX) &&
          el.tagName !== "INPUT" &&
          el.scrollWidth > el.clientWidth + 1
        ) {
          out.push(
            `clipped ${name(el)} ${String(el.scrollWidth)}>${String(el.clientWidth)}`,
          );
        }
      }
      // Text that ellipsises or is cut off by overflow: hidden.
      for (const el of root.querySelectorAll<HTMLElement>("*")) {
        if (
          !visible(el) ||
          el.children.length > 0 ||
          !(el.textContent ?? "").trim()
        )
          continue;
        const cs = getComputedStyle(el);
        if (cs.overflowX === "hidden" && el.scrollWidth > el.clientWidth + 1) {
          out.push(
            `cut ${name(el)} ${String(el.scrollWidth)}>${String(el.clientWidth)}`,
          );
        }
      }
      // What is visible of an element: its box clipped by every scrolling or clipping ancestor.
      const shown = (el: HTMLElement) => {
        const r = el.getBoundingClientRect();
        let box = {
          left: r.left,
          top: r.top,
          right: r.right,
          bottom: r.bottom,
        };
        for (let p = el.parentElement; p; p = p.parentElement) {
          if (/(auto|scroll|hidden)/.test(getComputedStyle(p).overflow)) {
            const pr = p.getBoundingClientRect();
            box = {
              left: Math.max(box.left, pr.left),
              top: Math.max(box.top, pr.top),
              right: Math.min(box.right, pr.right),
              bottom: Math.min(box.bottom, pr.bottom),
            };
          }
        }
        return box;
      };
      for (let i = 0; i < interactive.length; i++) {
        for (let j = i + 1; j < interactive.length; j++) {
          const a = interactive[i] as HTMLElement;
          const b = interactive[j] as HTMLElement;
          if (a.contains(b) || b.contains(a)) continue;
          const ra = shown(a);
          const rb = shown(b);
          const w = Math.min(ra.right, rb.right) - Math.max(ra.left, rb.left);
          const h = Math.min(ra.bottom, rb.bottom) - Math.max(ra.top, rb.top);
          if (w > 1 && h > 1) out.push(`overlap ${name(a)} × ${name(b)}`);
        }
      }
      return out;
    },
    [scope, INTERACTIVE] as const,
  );
}

/** Running animations that move, last over 100 ms or repeat (UX-PRINCIPLES-AC9, UX-DESIGN-SYSTEM-AC11). */
export async function motionProblems(page: Page): Promise<unknown[]> {
  const animations = await page.evaluate(() =>
    document.getAnimations().map((a) => {
      const effect = a.effect as KeyframeEffect | null;
      const timing = effect?.getComputedTiming();
      const props = new Set<string>();
      for (const k of effect?.getKeyframes() ?? []) {
        for (const p of Object.keys(k)) {
          if (!["offset", "easing", "composite", "computedOffset"].includes(p))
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
  return animations.filter(
    (a) =>
      a.duration > 0 &&
      (a.duration > 100 ||
        a.iterations !== 1 ||
        a.props.some((p) => p !== "opacity")),
  );
}

export interface TabWalk {
  /** Interactive elements Tab never reached. */
  missed: string[];
  /** Reached elements whose focus outline is under 2 px. */
  thinRing: string[];
  forward: string[];
  backward: string[];
}

/**
 * Walks Tab until focus comes back to where it started, then Shift+Tab the same way, and
 * compares with every tabbable interactive element on the page (UX-PRINCIPLES-AC2).
 */
export async function tabWalk(page: Page): Promise<TabWalk> {
  await page.evaluate(() => {
    let n = 0;
    for (const el of document.querySelectorAll("*"))
      el.removeAttribute("data-e2e-id");
    for (const el of document.querySelectorAll("*"))
      el.setAttribute("data-e2e-id", String(n++));
  });
  const walk = async (key: "Tab" | "Shift+Tab") => {
    const order: string[] = [];
    const thin: string[] = [];
    for (let i = 0; i < 300; i++) {
      await page.keyboard.press(key);
      const info = await page.evaluate(() => {
        const el = document.activeElement as HTMLElement | null;
        if (!el || el === document.body) return null;
        const r = el.getBoundingClientRect();
        const cs = getComputedStyle(el);
        return {
          id: el.getAttribute("data-e2e-id") ?? el.outerHTML.slice(0, 60),
          label: `${el.tagName}:${(el.getAttribute("aria-label") ?? el.textContent ?? "").trim().slice(0, 30)}`,
          guard: r.width <= 2 || r.height <= 2,
          ring:
            cs.outlineStyle === "none" ? 0 : Number.parseFloat(cs.outlineWidth),
        };
      });
      if (!info || info.guard) continue;
      if (order.includes(info.id)) break;
      order.push(info.id);
      if (info.ring < 2) thin.push(info.label);
    }
    return { order, thin };
  };
  const forward = await walk("Tab");
  const backward = await walk("Shift+Tab");
  const missed = await page.evaluate((reached: string[]) => {
    const modal = document.querySelector(
      "[role=dialog][aria-modal=true], [role=alertdialog]",
    );
    const root = modal ?? document.body;
    const candidates = root.querySelectorAll<HTMLElement>(
      'button, a[href], input, select, textarea, [role=treeitem][tabindex="0"], [role=tab], [role=radio], [role=switch]',
    );
    return [...candidates]
      .filter((el) => {
        const r = el.getBoundingClientRect();
        if (r.width <= 2 || r.height <= 2) return false;
        if (
          (el as HTMLButtonElement).disabled ||
          el.getAttribute("aria-disabled") === "true"
        )
          return false;
        // Roving groups (tabs, radios, tree) have one tabbable member; the rest are -1.
        if (el.getAttribute("tabindex") === "-1") return false;
        if (el.closest('[aria-hidden="true"], [inert]')) return false;
        return getComputedStyle(el).visibility !== "hidden";
      })
      .filter((el) => !reached.includes(el.getAttribute("data-e2e-id") ?? ""))
      .map(
        (el) =>
          `${el.tagName}:${(el.getAttribute("aria-label") ?? el.textContent ?? "").trim().slice(0, 30)}`,
      );
  }, forward.order);
  return {
    missed,
    thinRing: forward.thin,
    forward: [...forward.order].sort(),
    backward: [...backward.order].sort(),
  };
}
