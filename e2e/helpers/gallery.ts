import type { Page } from '@playwright/test'

export type Theme = 'light' | 'dark'
export type Density = 'comfortable' | 'compact'

/** Opens /_design and applies a theme and density through the root attributes. */
export async function openGallery(
  page: Page,
  { theme = 'light', density = 'comfortable' }: { theme?: Theme; density?: Density } = {},
): Promise<void> {
  await page.goto('/_design')
  await page.locator('[data-gallery-root]').waitFor()
  await page.evaluate(
    ([t, d]) => {
      document.documentElement.dataset.theme = t
      document.documentElement.dataset.density = d
    },
    [theme, density] as const,
  )
  await page.evaluate(() => document.fonts.ready)
}
