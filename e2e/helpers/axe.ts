import AxeBuilder from '@axe-core/playwright'
import { expect, type Page } from '@playwright/test'

export interface AxeProblem {
  rule: string
  impact: string | null | undefined
  nodes: string[]
}

/** WCAG 2.2 AA violations through axe (NFR-ACCESSIBILITY; UX-DESIGN-SYSTEM-AC9). */
export async function axeViolations(page: Page, include?: string): Promise<AxeProblem[]> {
  let builder = new AxeBuilder({ page }).withTags([
    'wcag2a',
    'wcag2aa',
    'wcag21a',
    'wcag21aa',
    'wcag22aa',
  ])
  if (include) builder = builder.include(include)
  const { violations } = await builder.analyze()
  return violations.map((v) => ({
    rule: v.id,
    impact: v.impact,
    nodes: v.nodes.slice(0, 5).map((n) => n.target.join(' ')),
  }))
}

export async function expectNoAxeViolations(page: Page, include?: string): Promise<void> {
  expect(await axeViolations(page, include)).toEqual([])
}
