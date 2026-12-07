import { expect, test } from '@playwright/test'
import { unlock } from '../helpers/unlock'

test('UX-DESIGN-SYSTEM-AC4: dark on first paint, light after the OS switches', async ({ page }) => {
  // Records the theme as the document finishes parsing, before the app's bundle runs.
  await page.addInitScript(() => {
    document.addEventListener('DOMContentLoaded', () => {
      ;(window as unknown as { firstTheme?: string }).firstTheme =
        document.documentElement.dataset.theme
    })
  })
  await page.emulateMedia({ colorScheme: 'dark' })
  await unlock(page)
  expect(await page.evaluate(() => (window as unknown as { firstTheme?: string }).firstTheme)).toBe(
    'dark',
  )
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  const url = page.url()
  await page.emulateMedia({ colorScheme: 'light' })
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'light')
  expect(page.url()).toBe(url)
})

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
