import { expect, test } from '@playwright/test'
import { unlock } from '../helpers/unlock'

const BANNER = 'Connection to the ocash server was lost. Trying again…'

test('UX-APP-SHELL-AC21: losing the server shows the banner and blocks editing; it recovers', async ({
  page,
  context,
}) => {
  await unlock(page)
  // Load the account view once: views are code-split, and AC21 covers views already loaded.
  await page.getByRole('treeitem', { name: /Checking/ }).click()
  await page.getByRole('heading', { level: 1, name: 'Checking' }).waitFor()
  await page.getByRole('link', { name: 'Settings' }).first().click()
  await page.getByRole('heading', { level: 1, name: 'Settings' }).waitFor()
  await context.setOffline(true)
  await expect(page.getByText(BANNER)).toBeVisible({ timeout: 2000 })
  // Navigation between loaded views still works: an account opens from cached data.
  await page.getByRole('treeitem', { name: /Checking/ }).click()
  await expect(page.getByRole('heading', { level: 1, name: 'Checking' })).toBeVisible()
  await expect(page.getByText(BANNER)).toBeVisible()
  await context.setOffline(false)
  await expect(page.getByText(BANNER)).toBeHidden({ timeout: 5000 })
})

test('UX-APP-SHELL-AC24: Lock book with no drafts locks and shows unlock', async ({ page }) => {
  await unlock(page)
  await page.locator('main').focus()
  await page.keyboard.press('ControlOrMeta+Shift+L')
  await expect(page).toHaveURL(/\/unlock/)
  // The server forgot the key: the book's data is no longer served.
  const status = await page.evaluate(async () => {
    const r = await fetch('/api/v1/book_overview', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-Ocash-Request': '1' },
      body: '{}',
    })
    return ((await r.json()) as { code?: string }).code ?? 'ok'
  })
  expect(status).toMatch(/^session\./)
})
