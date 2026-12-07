import { expect, test } from '@playwright/test'
import { collectCspViolations } from '../helpers/csp'
import { SHELL_VIEWS } from '../helpers/views'

const ORIGIN = 'http://127.0.0.1:7343'

test('UX-PRINCIPLES-AC17 / UX-DESIGN-SYSTEM-AC6: no request leaves the origin; Inter comes from the bundle', async ({
  page,
}) => {
  const foreign: string[] = []
  const fonts: { url: string; status: number }[] = []
  page.on('request', (r) => {
    const url = new URL(r.url())
    if (!['data:', 'blob:'].includes(url.protocol) && url.origin !== ORIGIN) foreign.push(r.url())
  })
  page.on('response', (r) => {
    if (/inter.*\.woff2/i.test(r.url()))
      fonts.push({ url: new URL(r.url()).pathname, status: r.status() })
  })
  for (const view of SHELL_VIEWS) await view.open(page)
  expect(foreign).toEqual([])
  expect(fonts.some((f) => f.url.startsWith('/assets/') && f.status === 200)).toBe(true)
  expect(await page.evaluate(() => document.fonts.check('14px "Inter Variable"'))).toBe(true)
})

test('NFR-SECURITY-AC16: the built UI runs without CSP violations', async ({ page }) => {
  const violations = collectCspViolations(page)
  for (const view of SHELL_VIEWS) await view.open(page)
  // A menu and a toast as well.
  await page.setViewportSize({ width: 1280, height: 900 })
  await page.goto('/settings/preferences')
  await page.getByRole('button', { name: 'Household' }).click()
  await page.getByRole('menu').waitFor()
  await page.keyboard.press('Escape')
  await page.getByRole('radio', { name: 'Compact' }).click()
  expect(violations()).toEqual([])
})
