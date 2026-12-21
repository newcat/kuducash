import axe from 'axe-core'
import { expect } from 'vitest'

/**
 * Asserts that axe finds no accessibility violations inside `root` (UX-DESIGN-SYSTEM, AC15 of
 * FEAT-PRICE-PROVIDERS). Scoped to the component's root, not the document, to stay fast.
 *
 * Rules jsdom can't evaluate are off: `color-contrast` (no layout or computed colours),
 * `region` (a component test has no page landmarks) and `scrollable-region-focusable`
 * (no layout, so nothing scrolls). Colour contrast is therefore NOT checked for feature views
 * by any jsdom run; the gallery's browser axe run checks it for design-system components only.
 *
 * It also fails on an `aria-describedby` or `aria-labelledby` that names an id missing in
 * `root`, which axe reports only as "needs review".
 */
export async function expectNoAxeViolations(root: Element): Promise<void> {
  const result = await axe.run(root, {
    rules: {
      'color-contrast': { enabled: false },
      region: { enabled: false },
      'scrollable-region-focusable': { enabled: false },
    },
  })
  const dangling = [...root.querySelectorAll('[aria-describedby], [aria-labelledby]')].flatMap(
    (el) =>
      ['aria-describedby', 'aria-labelledby'].flatMap((attr) =>
        (el.getAttribute(attr) ?? '')
          .split(/\s+/)
          .filter((id) => id !== '' && root.ownerDocument.getElementById(id) === null)
          .map((id) => `dangling ${attr}="${id}" on <${el.localName}>`),
      ),
  )
  const report = [
    ...dangling,
    ...result.violations.map(
      (v) => `${v.id}: ${v.help}\n${v.nodes.map((n) => `  ${n.html}`).join('\n')}`,
    ),
  ]
  expect(report).toEqual([])
}
