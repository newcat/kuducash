import { expect, test } from '@playwright/test'
import { IDS } from '../helpers/ids'
import { unlock } from '../helpers/unlock'

// A book of its own (global-setup.ts), so deleting and clearing can't affect other tests.
const BOOK = 'Register.ocash'

// Virtualised rows, real keyboard focus, history navigation and toasts need a browser; every
// rule behind these steps is covered by unit, component and integration tests (FEAT-REGISTER).
test('FEAT-REGISTER journey: summary, upcoming, filter, C, J and Back, delete and Undo', async ({
  page,
}) => {
  test.slow()
  await unlock(page, BOOK)
  await page.goto(`/accounts/${IDS.checking}`)
  const grid = page.getByRole('grid')
  const rows = grid.getByRole('row')
  await expect(page.getByRole('heading', { level: 1, name: 'Checking' })).toBeVisible()

  // §1.3 and §2.4: the summary strip and the Upcoming divider above the future payment.
  const summary = page.getByRole('region', { name: 'Summary' })
  await expect(summary.getByText('Balance', { exact: true })).toBeVisible()
  await expect(summary.getByText('Including upcoming')).toBeVisible()
  await expect(rows.nth(1)).toContainText('Card payment')
  await expect(grid.getByRole('columnheader', { name: 'Upcoming' })).toBeVisible()

  // AC22: filter "rewe", then clear it.
  await page.getByRole('searchbox', { name: 'Search' }).fill('rewe')
  await expect(page.getByText('Showing 1 of 4 transactions')).toBeVisible()
  await expect(rows).toHaveCount(2)
  await page.getByRole('button', { name: 'Clear filters' }).click()
  await expect(page.getByText(/^Showing/)).toBeHidden()

  // AC15: select REWE Markt and press C.
  const rewe = rows.filter({ hasText: 'REWE Markt' })
  await rewe.getByRole('gridcell').nth(1).click()
  await expect(page).toHaveURL(/\/transactions\/[0-9a-f-]+$/)
  const selected = page.url()
  await grid.focus()
  await page.keyboard.press('c')
  await expect(rewe.getByLabel('Cleared')).toBeVisible()

  // AC19: J opens Groceries with the row selected; Back returns with the same selection.
  await page.keyboard.press('j')
  await expect(page.getByRole('heading', { level: 1, name: 'Groceries' })).toBeVisible()
  await expect(grid.locator('[aria-selected="true"]')).toContainText('REWE Markt')
  await page.goBack()
  await expect(page).toHaveURL(selected)
  await expect(grid.locator('[aria-selected="true"]')).toContainText('REWE Markt')

  // AC13: Delete, then Undo from the toast.
  await grid.focus()
  await page.keyboard.press('Delete')
  const toast = page.locator('.o-toast').filter({ hasText: "Deleted transaction 'REWE Markt'" })
  await expect(toast).toBeVisible()
  await expect(rows.filter({ hasText: 'REWE Markt' })).toHaveCount(0)
  await toast.getByRole('button', { name: 'Undo' }).click()
  await expect(rows.filter({ hasText: 'REWE Markt' })).toHaveCount(1)
})
