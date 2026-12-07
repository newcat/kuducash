import { expect, test, type Page } from '@playwright/test'
import { E2E_PASSPHRASE, unlock } from '../helpers/unlock'

const KEY_PATTERN = /[0-9A-Z]{4}(?:-[0-9A-Z]{4}){13}/

async function lock(page: Page): Promise<void> {
  await page.locator('main').focus()
  await page.keyboard.press('ControlOrMeta+Shift+L')
  await expect(page).toHaveURL(/\/unlock/)
}

/** The unlock screen, used as a person would. */
async function unlockByScreen(page: Page, passphrase = E2E_PASSPHRASE): Promise<void> {
  await page.getByLabel('Passphrase', { exact: true }).fill(passphrase)
  await page.keyboard.press('Enter')
}

// The real unlock endpoint and session: wrong keys and recovery-key unlock against the server.
test('FEAT-UNLOCK-AC3 / AC5: wrong passphrase, then recovery key unlock, banner', async ({ page }) => {
  test.slow()
  // The book's recovery key, read the way a user would (FEAT-BOOK-ENCRYPTION 6).
  await unlock(page)
  await page.goto('/settings/book')
  await page.getByRole('button', { name: 'Show recovery key…' }).click()
  await page.getByLabel('Current passphrase', { exact: true }).fill(E2E_PASSPHRASE)
  await page.getByRole('button', { name: 'Show recovery key' }).click()
  const dialog = page.getByRole('dialog', { name: 'Save your recovery key' })
  await expect(dialog).toContainText(KEY_PATTERN, { timeout: 30_000 })
  const key = KEY_PATTERN.exec((await dialog.textContent()) ?? '')?.[0] ?? ''
  await dialog.getByRole('checkbox', { name: "I've saved my recovery key" }).click()
  await dialog.getByRole('button', { name: 'Continue' }).click()
  await lock(page)

  await unlockByScreen(page, 'not the passphrase')
  await expect(page.getByText("That passphrase doesn't unlock this book.")).toBeVisible({
    timeout: 30_000,
  })
  await expect(page.getByLabel('Passphrase', { exact: true })).toHaveValue('')

  await page.getByRole('button', { name: 'Use recovery key instead' }).click()
  await page.getByLabel('Recovery key').fill(key.toLowerCase().replaceAll('-', ''))
  await page.getByRole('button', { name: 'Unlock' }).click()
  await expect(page).toHaveURL(/\/(overview|settings)/, { timeout: 30_000 })
  await expect(page.getByText(/You unlocked with your recovery key/)).toBeVisible()
  // The failed attempt is reported once (FEAT-UNLOCK-AC16).
  await expect(page.getByText(/There was 1 failed unlock attempt/)).toBeVisible()
})

// Needs a real BroadcastChannel across pages and real cookies.
test('FEAT-UNLOCK-AC13 / AC17: two tabs follow a lock and an unlock within 1 second; Lock everywhere', async ({
  context,
}) => {
  test.slow()
  const first = await context.newPage()
  const second = await context.newPage()
  await unlock(first)
  await second.goto('/overview')
  await expect(second.getByRole('heading', { level: 1 })).toBeVisible()

  await lock(first)
  await expect(second).toHaveURL(/\/unlock/, { timeout: 1000 })

  await unlockByScreen(first)
  await expect(first).toHaveURL(/\/overview/, { timeout: 30_000 })
  await expect(second).toHaveURL(/\/overview/, { timeout: 1000 })

  await first.getByRole('button', { name: /Household/ }).first().click()
  await first.getByRole('menuitem', { name: 'Lock everywhere' }).click()
  await expect(first).toHaveURL(/\/unlock/)
  await expect(second).toHaveURL(/\/unlock/, { timeout: 1000 })
  // Status 6 of FEAT-UNLOCK 2.3 belongs to Lock everywhere, not to a plain Lock.
  await expect(second.getByText('Locked on another device or tab.')).toBeVisible()
})
