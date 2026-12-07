import { expect, test } from '@playwright/test'
import { layoutProblems } from '../helpers/checks'
import { SHELL_VIEWS } from '../helpers/views'

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.setItem('ocash.prefs.v1', JSON.stringify({ language: 'de' }))
  })
  await page.setViewportSize({ width: 1024, height: 640 })
})

for (const view of SHELL_VIEWS.filter((v) => !v.name.startsWith('drawer'))) {
  test(`NFR-I18N-AC16: German UI at the minimum window size clips nothing: ${view.name}`, async ({
    page,
  }) => {
    await view.open(page)
    await expect(page.locator('html')).toHaveAttribute('lang', 'de')
    expect(await layoutProblems(page)).toEqual([])
  })
}
