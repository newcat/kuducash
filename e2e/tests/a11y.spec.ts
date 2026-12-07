import { expect, test } from '@playwright/test'
import { expectNoAxeViolations } from '../helpers/axe'
import { layoutProblems, motionProblems, tabWalk } from '../helpers/checks'
import { unlock } from '../helpers/unlock'
import { SHELL_VIEWS } from '../helpers/views'

for (const theme of ['light', 'dark'] as const) {
  for (const view of SHELL_VIEWS) {
    test(`UX-PRINCIPLES-AC7: no contrast or other axe violations in ${view.name} (${theme})`, async ({
      page,
    }) => {
      await page.emulateMedia({ colorScheme: theme })
      await view.open(page)
      await expect(page.locator('html')).toHaveAttribute('data-theme', theme)
      await expectNoAxeViolations(page)
    })
  }
}

for (const view of SHELL_VIEWS) {
  test(`UX-PRINCIPLES-AC2: ${view.name} is fully keyboard traversable with visible focus`, async ({
    page,
  }) => {
    await view.open(page)
    const walk = await tabWalk(page)
    expect(walk.missed, 'never reached by Tab').toEqual([])
    expect(walk.thinRing, 'focus ring under 2 px').toEqual([])
    expect(walk.backward, 'Shift+Tab reaches the same elements').toEqual(walk.forward)
  })
}

test('UX-PRINCIPLES-AC4: amounts in the tree are right-aligned with tabular numerals', async ({
  page,
}) => {
  await unlock(page)
  const check = () =>
    page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>('[data-amount]')]
        .filter((el) => el.getBoundingClientRect().width > 0)
        .map((el) => {
          const cs = getComputedStyle(el)
          // Right-aligned: the amount's right edge sits at its container's content edge.
          const box = (el.closest('td, [role=gridcell], [role=treeitem]') ??
            el.parentElement) as HTMLElement
          const pad = Number.parseFloat(getComputedStyle(box).paddingRight)
          const gap = box.getBoundingClientRect().right - pad - el.getBoundingClientRect().right
          return {
            text: el.textContent?.trim(),
            tabular: cs.fontVariantNumeric.includes('tabular-nums'),
            aligned: gap < 1.5,
          }
        })
        .filter((a) => !a.tabular || !a.aligned),
    )
  expect(await page.locator('[data-amount]').count()).toBeGreaterThan(0)
  expect(await check()).toEqual([])
  // The gallery's OTable is checked in gallery.spec.ts (the gallery is its own build).
})

test('UX-PRINCIPLES-AC9: reduced motion in the shell: palette, menu, drawer animate opacity ≤ 100 ms only', async ({
  page,
}) => {
  await page.emulateMedia({ reducedMotion: 'reduce' })
  await page.setViewportSize({ width: 768, height: 900 })
  await unlock(page)
  await page.locator('main').focus()
  await page.keyboard.press('ControlOrMeta+K')
  expect(await motionProblems(page), 'palette').toEqual([])
  await page.keyboard.press('Escape')
  await page.locator('[data-sidebar-toggle]').click()
  expect(await motionProblems(page), 'drawer').toEqual([])
  await page.getByRole('button', { name: 'Household' }).click()
  expect(await motionProblems(page), 'book menu').toEqual([])
})

for (const view of SHELL_VIEWS.filter((v) => !v.name.startsWith('drawer'))) {
  test(`UX-PRINCIPLES-AC10: 200 % zoom at 1024×640: ${view.name} keeps every control reachable without overlap`, async ({
    page,
  }) => {
    // The CSS viewport of a 1024×640 window at 200 % zoom.
    await page.setViewportSize({ width: 512, height: 320 })
    await view.open(page)
    expect(await layoutProblems(page)).toEqual([])
    // The sidebar stays reachable through its toggle.
    if (view.name !== 'start' && !['palette', 'shortcut help'].includes(view.name)) {
      await expect(page.locator('[data-sidebar-toggle]')).toBeVisible()
    }
  })
}
