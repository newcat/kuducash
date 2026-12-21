import axe from 'axe-core'
import { expect } from 'vitest'

/**
 * Asserts that axe finds no accessibility violations inside `root` (UX-DESIGN-SYSTEM, AC15 of
 * FEAT-PRICE-PROVIDERS). Scoped to the component's root, not the document, to stay fast.
 *
 * Rules jsdom can't evaluate are off: `color-contrast` (no layout or computed colours),
 * `region` (a component test has no page landmarks) and `scrollable-region-focusable`
 * (no layout, so nothing scrolls). The gallery's browser axe run covers contrast.
 */
export async function expectNoAxeViolations(root: Element): Promise<void> {
  const result = await axe.run(root, {
    rules: {
      'color-contrast': { enabled: false },
      region: { enabled: false },
      'scrollable-region-focusable': { enabled: false },
    },
  })
  const report = result.violations.map(
    (v) => `${v.id}: ${v.help}\n${v.nodes.map((n) => `  ${n.html}`).join('\n')}`,
  )
  expect(report).toEqual([])
}
