import type { Page } from '@playwright/test'
import { IDS } from './ids'
import { unlock } from './unlock'

/** "Every view" of M5 (plan Task 16): the shell's screens and its overlays. */
export interface ShellView {
  name: string
  open: (page: Page) => Promise<void>
}

async function settle(page: Page) {
  await page.evaluate(() => document.fonts.ready)
  // Let enter animations finish so measurements and contrast see the final state.
  await page.waitForTimeout(300)
}

export const SHELL_VIEWS: ShellView[] = [
  {
    name: 'start',
    open: async (page) => {
      await page.goto('/')
      await page.getByRole('heading', { level: 1 }).waitFor()
      await settle(page)
    },
  },
  {
    name: 'overview',
    open: async (page) => {
      await unlock(page)
      await settle(page)
    },
  },
  {
    name: 'account',
    open: async (page) => {
      await unlock(page)
      await page.goto(`/accounts/${IDS.checking}`)
      await page.getByRole('heading', { level: 1, name: 'Checking' }).waitFor()
      await settle(page)
    },
  },
  {
    name: 'settings',
    open: async (page) => {
      await unlock(page)
      await page.goto('/settings/preferences')
      await page.getByRole('heading', { level: 1 }).waitFor()
      await settle(page)
    },
  },
  {
    name: 'palette',
    open: async (page) => {
      await unlock(page)
      await page.locator('main').focus()
      await page.keyboard.press('ControlOrMeta+K')
      // Waited for by role alone: the checks also run with the German UI.
      await page.getByRole('dialog').waitFor()
      await settle(page)
    },
  },
  {
    name: 'shortcut help',
    open: async (page) => {
      await unlock(page)
      await page.locator('main').focus()
      await page.keyboard.press('?')
      await page.getByRole('dialog').waitFor()
      await settle(page)
    },
  },
  {
    name: 'drawer at 768 px',
    open: async (page) => {
      await page.setViewportSize({ width: 768, height: 900 })
      await unlock(page)
      await page.locator('[data-sidebar-toggle]').click()
      await page.getByRole('dialog').waitFor()
      await settle(page)
    },
  },
]
