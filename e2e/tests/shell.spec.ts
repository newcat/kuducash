import { expect, test } from '@playwright/test'
import { IDS } from '../helpers/ids'
import { unlock } from '../helpers/unlock'

test('UX-APP-SHELL-AC3: plain sidebar in the real app', async ({ page }) => {
  await unlock(page)
  const nav = page.getByRole('navigation', { name: 'Sidebar' })
  const tree = nav.getByRole('tree')
  for (const group of ['Accounts', 'Categories', 'Other']) {
    await expect(tree.getByRole('treeitem', { name: new RegExp(`^${group}`) })).toBeVisible()
  }
  await expect(tree.getByRole('treeitem', { name: /Opening balances/ })).toHaveCount(0)
  await expect(nav.getByRole('link', { name: 'Overview' })).toBeVisible()
  await expect(nav.getByRole('button', { name: 'Reports' })).toBeVisible()
  await expect(nav.getByRole('button', { name: 'Import' })).toBeVisible()
  await expect(nav.getByRole('link', { name: 'Settings' })).toBeVisible()
  await expect(page).toHaveTitle('Overview · Household — ocash')
})

test('UX-APP-SHELL-AC18: at 768 px the sidebar is a drawer; Esc closes it and returns focus to its toggle', async ({
  page,
}) => {
  await page.setViewportSize({ width: 768, height: 900 })
  await unlock(page)
  const nav = page.getByRole('navigation', { name: 'Sidebar' })
  await expect(nav).toHaveCount(0)
  const toggle = page.getByRole('button', { name: 'Toggle sidebar' })
  await toggle.click()
  await expect(page.getByRole('dialog').getByRole('navigation', { name: 'Sidebar' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(nav).toHaveCount(0)
  await expect(toggle).toBeFocused()
})

test('UX-APP-SHELL-AC7: reload keeps the view', async ({ page }) => {
  await unlock(page)
  await page.goto(`/accounts/${IDS.checking}`)
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Checking')
  await page.reload()
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Checking')
})

test('UX-APP-SHELL-AC7: without a session a deep link goes to unlock with next', async ({
  page,
}) => {
  await page.goto(`/accounts/${IDS.checking}`)
  await expect(page).toHaveURL(/\/unlock\?/)
  expect(new URL(page.url()).searchParams.get('next')).toBe(`/accounts/${IDS.checking}`)
})

test('UX-DESIGN-SYSTEM-AC17: /_design is not served by the production build', async ({ page }) => {
  await unlock(page)
  await page.goto('/_design')
  await expect(page.getByRole('heading', { level: 1 })).toHaveText('Not found')
  await expect(page.locator('[data-gallery-root]')).toHaveCount(0)
})

test('NFR-I18N-AC15: the sidebar orders Ärzte, Auto, Bank 2, Bank 10 in German', async ({
  page,
}) => {
  await page.addInitScript(() => {
    localStorage.setItem('ocash.prefs.v1', JSON.stringify({ language: 'de' }))
  })
  await unlock(page)
  const names = await page
    .getByRole('tree')
    .locator('[role="treeitem"] .account-tree__name')
    .allTextContents()
  const order = ['Ärzte', 'Auto', 'Bank 2', 'Bank 10'].map((n) => names.indexOf(n))
  expect(order.every((i) => i >= 0)).toBe(true)
  expect([...order].sort((a, b) => a - b)).toEqual(order)
  await expect(page.getByRole('treeitem', { name: /^Konten/ })).toBeVisible()
})
