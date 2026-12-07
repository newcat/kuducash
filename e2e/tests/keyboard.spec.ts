import { expect, test, type Page } from '@playwright/test'
import { unlock } from '../helpers/unlock'

/** Records, in the bubble phase after ocash's capture handler, whether each keydown was prevented. */
async function recordPrevented(page: Page): Promise<void> {
  await page.evaluate(() => {
    const w = window as unknown as { prevented: { key: string; prevented: boolean }[] }
    w.prevented = []
    window.addEventListener('keydown', (e) => {
      w.prevented.push({
        key: `${e.ctrlKey ? 'Ctrl+' : ''}${e.metaKey ? 'Meta+' : ''}${e.key}`,
        prevented: e.defaultPrevented,
      })
    })
  })
}
const prevented = (page: Page) =>
  page.evaluate(
    () => (window as unknown as { prevented: { key: string; prevented: boolean }[] }).prevented,
  )

const region = (page: Page) =>
  page.evaluate(
    () => document.activeElement?.closest('[data-region]')?.getAttribute('data-region') ?? null,
  )

test('UX-APP-SHELL-AC14: reserved shortcuts are left to the browser in the real app', async ({
  page,
}) => {
  await unlock(page)
  await recordPrevented(page)
  // Guard against a real reload: the test fails if the page unloads.
  let unloaded = false
  page.on('framenavigated', () => {
    unloaded = true
  })
  await page.keyboard.press('ControlOrMeta+L')
  await page.keyboard.press('ControlOrMeta+F')
  // Mod+R is dispatched in the page so the browser can't act on it.
  await page.evaluate(() => {
    window.dispatchEvent(
      new KeyboardEvent('keydown', { key: 'r', ctrlKey: true, bubbles: true, cancelable: true }),
    )
  })
  const events = await prevented(page)
  expect(events.length).toBeGreaterThanOrEqual(3)
  expect(events.filter((e) => e.prevented)).toEqual([])
  expect(unloaded).toBe(false)
  // Mod+K is the one exception (UX-APP-SHELL 7.4 note).
  await page.keyboard.press('ControlOrMeta+K')
  expect((await prevented(page)).at(-1)?.prevented).toBe(true)
})

test('UX-APP-SHELL-AC16: F6 cycles regions', async ({ page }) => {
  await unlock(page)
  await page.evaluate(() => {
    ;(document.activeElement as HTMLElement | null)?.blur()
  })
  await page.keyboard.press('F6')
  expect(await region(page)).toBe('sidebar')
  await page.keyboard.press('F6')
  expect(await region(page)).toBe('main')
  await page.keyboard.press('Shift+F6')
  expect(await region(page)).toBe('sidebar')
  // Main is the last region without toasts: web mode leaves this press to the browser.
  await page.keyboard.press('F6')
  await recordPrevented(page)
  await page.keyboard.press('F6')
  expect((await prevented(page)).at(-1)?.prevented).toBe(false)
})
