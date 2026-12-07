import { expect, test, type Page } from '@playwright/test'
import { unlock } from '../helpers/unlock'

const OLD = 'quartz meadow falcon ribbon'
const NEW = 'harbor lantern pebble orchid'

/** Creates a protected book of its own, so the passphrase change can't affect other tests. */
async function createBook(page: Page): Promise<string> {
  await page.goto('/')
  return await page.evaluate(async (passphrase) => {
    const r = await fetch('/api/v1/create_book', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-Ocash-Request': '1' },
      body: JSON.stringify({
        folder: null,
        name: 'Protection journey',
        default_currency: 'EUR',
        protection: { kind: 'passphrase', passphrase },
        remember: false,
      }),
    })
    const body = (await r.json()) as { file_name?: string; code?: string }
    if (!body.file_name) throw new Error(`create_book failed: ${body.code ?? r.status}`)
    return body.file_name
  }, OLD)
}

// Two real sessions on the server: a passphrase change in one ends the other.
test('FEAT-BOOK-ENCRYPTION-AC7 / AC10: change passphrase ends the other context\'s session; the new passphrase unlocks after lock', async ({
  browser,
}) => {
  test.slow()
  const a = await (await browser.newContext()).newPage()
  const b = await (await browser.newContext()).newPage()
  const file = await createBook(a)
  await unlock(b, file, OLD)

  await a.goto('/settings/book')
  await a.getByRole('button', { name: 'Change passphrase…' }).click()
  await a.getByLabel('Current passphrase or recovery key').fill(OLD)
  await a.getByLabel('Passphrase', { exact: true }).fill(NEW)
  await a.getByLabel('Repeat passphrase').fill(NEW)
  await a.getByRole('button', { name: 'Continue' }).click()
  const confirm = a.getByRole('alertdialog', { name: 'Change passphrase?' })
  await expect(confirm.getByRole('button', { name: 'Cancel' })).toBeFocused({ timeout: 30_000 })
  await confirm.getByRole('button', { name: 'Change passphrase' }).click()
  await expect(a.getByRole('dialog', { name: 'Save your recovery key' })).toBeVisible({
    timeout: 60_000,
  })
  await a.getByRole('checkbox', { name: "I've saved my recovery key" }).click()
  await a.getByRole('button', { name: 'Continue' }).click()
  await expect(a.getByText('Passphrase changed.')).toBeVisible()

  // Session A goes on; session B was ended (NFR-SECURITY 4).
  await a.goto('/overview')
  await expect(a.getByRole('heading', { level: 1 })).toBeVisible()
  await b.reload()
  await expect(b).toHaveURL(/\/unlock|\/start/)

  // After a lock, only the new passphrase unlocks.
  await a.locator('main').focus()
  await a.keyboard.press('ControlOrMeta+Shift+L')
  await expect(a).toHaveURL(/\/unlock/)
  await a.getByLabel('Passphrase', { exact: true }).fill(OLD)
  await a.keyboard.press('Enter')
  await expect(a.getByText("That passphrase doesn't unlock this book.")).toBeVisible({
    timeout: 30_000,
  })
  await a.getByLabel('Passphrase', { exact: true }).fill(NEW)
  await a.keyboard.press('Enter')
  await expect(a).toHaveURL(/\/overview/, { timeout: 30_000 })
  await a.locator('main').focus()
  await a.keyboard.press('ControlOrMeta+Shift+L')
  await expect(a).toHaveURL(/\/unlock/)
})
