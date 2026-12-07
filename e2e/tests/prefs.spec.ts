import { expect, test } from '@playwright/test'
import { unlock } from '../helpers/unlock'

// Theme boot and OS following are unit-tested (ui/src/stores/boot.test.ts, prefs-effects.test.ts).
// Density needs real layout: jsdom can't show focus and scroll surviving the height change.
test('UX-DESIGN-SYSTEM-AC5: compact makes controls and rows 28 px, keeping focus and scroll', async ({
  page,
}) => {
  await page.setViewportSize({ width: 1280, height: 500 })
  await unlock(page)
  await page.goto('/settings/preferences')
  const select = page.getByRole('combobox', { name: 'Language' })
  const row = page.getByRole('treeitem').first()
  await expect(select).toBeVisible()
  expect((await select.boundingBox())?.height).toBe(36)
  expect((await row.boundingBox())?.height).toBe(36)

  const main = page.locator('main')
  await main.evaluate((el) => {
    el.scrollTop = 80
  })
  const compact = page.getByRole('radio', { name: 'Compact' })
  await compact.focus()
  const before = await main.evaluate((el) => el.scrollTop)
  await page.keyboard.press('Space')
  await expect(page.locator('html')).toHaveAttribute('data-density', 'compact')
  expect((await select.boundingBox())?.height).toBe(28)
  expect((await row.boundingBox())?.height).toBe(28)
  await expect(compact).toBeFocused()
  expect(await main.evaluate((el) => el.scrollTop)).toBe(before)
})
