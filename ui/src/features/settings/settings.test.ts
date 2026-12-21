import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useCommandRegistry } from '@/commands/registry'
import { installPrefsEffects, usePrefsStore } from '@/stores/prefs'
import { stubColorScheme } from '@/test/media'
import { mountShell, settle, stubLayout } from '@/test/shell'

const READS = new Set([
  'book_overview',
  'list_accounts',
  'list_commodities',
  'peek_undo',
  'peek_redo',
  'sidebar_balances',
  'account_balances',
])

describe('Settings → Preferences', () => {
  let restore: () => void = () => undefined
  let stop: () => void = () => undefined
  let media: ReturnType<typeof stubColorScheme>
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
    media = stubColorScheme(false)
  })
  afterEach(() => {
    stop()
    cleanup()
    restore()
    media.restore()
    vi.useRealTimers()
    vi.restoreAllMocks()
  })

  async function open(path = '/settings') {
    const mounted = await mountShell({ path })
    stop = installPrefsEffects(usePrefsStore())
    await settle()
    return mounted
  }

  it('FEAT-ACCOUNTS 3.4: Category totals preference has This month, This year, None and is stored', async () => {
    await open()
    const group = screen.getByRole('radiogroup', { name: 'Category totals' })
    const options = within(group)
      .getAllByRole('radio')
      .map(
        (r) =>
          r.getAttribute('aria-label') ??
          document.querySelector(`label[for="${r.id}"]`)?.textContent,
      )
    expect(options).toEqual(['This month', 'This year', 'None'])
    await userEvent.click(within(group).getByRole('radio', { name: 'This year' }))
    await settle()
    expect(usePrefsStore().prefs.categoryTotals).toBe('this_year')
    const stored = JSON.parse(localStorage.getItem('kuducash.prefs.v1') ?? '{}') as Record<
      string,
      unknown
    >
    expect(stored.categoryTotals).toBe('this_year')
  })

  it('FEAT-OVERVIEW-AC17: the None option says Overview shows this month', async () => {
    await open()
    const group = screen.getByRole('radiogroup', { name: 'Category totals' })
    const none = within(group).getByRole('radio', { name: 'None' })
    expect(none.getAttribute('aria-describedby')).toBeTruthy()
    expect(
      within(group).getByText('No totals in the sidebar. Overview shows this month.'),
    ).toBeTruthy()
  })

  it('UX-APP-SHELL-AC22: density changes immediately without Save, and the palette has the command', async () => {
    await open()
    const registry = useCommandRegistry()
    expect(registry.byId('prefs.density.compact')?.available()).toBe(true)
    expect(registry.byId('prefs.density.comfortable')?.available()).toBe(false)
    await userEvent.click(screen.getByRole('radio', { name: 'Compact' }))
    await settle()
    expect(document.documentElement.dataset.density).toBe('compact')
    expect(screen.queryByRole('button', { name: /save/i })).toBeNull()
    expect(registry.byId('prefs.density.comfortable')?.available()).toBe(true)
    expect(registry.byId('prefs.density.compact')?.available()).toBe(false)
    // The command applies the same change.
    await registry.byId('prefs.density.comfortable')?.run()
    await settle()
    expect(document.documentElement.dataset.density).toBe('comfortable')
    expect(screen.getByRole('radio', { name: 'Comfortable' }).getAttribute('aria-checked')).toBe(
      'true',
    )
  })

  it('UX-DESIGN-SYSTEM-AC5: switching density keeps focus and scroll position', async () => {
    await open()
    const main = document.querySelector('main') as HTMLElement
    main.scrollTop = 120
    const compact = screen.getByRole('radio', { name: 'Compact' })
    await userEvent.click(compact)
    await settle()
    expect(document.documentElement.dataset.density).toBe('compact')
    expect(main.scrollTop).toBe(120)
    expect(document.activeElement).toBe(compact)
  })

  it('FEAT-REGISTER 6.4: the QuickFill preference toggles Prefs.quickFill', async () => {
    await open()
    const toggle = screen.getByRole('switch', { name: 'Suggest from previous transactions' })
    expect(usePrefsStore().prefs.quickFill).toBe(true)
    await userEvent.click(toggle)
    expect(usePrefsStore().prefs.quickFill).toBe(false)
  })

  it('theme radio and commands switch the theme; the expert switch toggles plain mode', async () => {
    await open()
    await userEvent.click(screen.getByRole('radio', { name: 'Dark' }))
    expect(document.documentElement.dataset.theme).toBe('dark')
    const registry = useCommandRegistry()
    expect(registry.byId('prefs.theme.dark')?.available()).toBe(false)
    await registry.byId('prefs.theme.system')?.run()
    expect(document.documentElement.dataset.theme).toBe('light')
    await userEvent.click(screen.getByRole('switch', { name: 'Show accounting details' }))
    expect(usePrefsStore().prefs.expert).toBe(true)
    expect(registry.byId('prefs.expert.on')?.available()).toBe(false)
    expect(registry.byId('prefs.expert.off')?.available()).toBe(true)
  })

  it('NFR-I18N-AC11: English UI with de-DE formats, then en-GB updates without reload', async () => {
    usePrefsStoreBefore({ language: 'en', formats: 'de-DE' })
    vi.useFakeTimers({ toFake: ['Date'], now: new Date(2026, 10, 28, 12) })
    const { client } = await open()
    // Intl separates amount and symbol with a no-break space.
    const example = () =>
      screen
        .getByTestId('formats-example')
        .textContent.trim()
        .replace(/[\u00a0\u202f]/g, ' ')
    expect(screen.getByRole('heading', { level: 1 }).textContent).toContain('Settings')
    expect(example()).toBe('1.234,50 € · 28.11.2026 · Samstag')
    usePrefsStore().set('formats', 'en-GB')
    await settle()
    expect(example()).toBe('€1,234.50 · 28/11/2026 · Saturday')
    // Only reads reached the book: formats live on this device.
    expect(client.calls.filter((c) => !READS.has(c.name)).map((c) => c.name)).toEqual([])
  })

  it('NFR-I18N-AC17: switching language to German sets lang="de"', async () => {
    await open()
    expect(document.documentElement.lang).toBe('en')
    usePrefsStore().set('language', 'de')
    await settle()
    expect(document.documentElement.lang).toBe('de')
    expect(screen.getByRole('heading', { level: 1 }).textContent).toContain('Einstellungen')
  })

  it('Preferences, Book and Price providers are the sections, and lock-after shows on desktop only', async () => {
    await open('/settings/preferences')
    const nav = screen.getByRole('navigation', { name: 'Settings sections' })
    expect(
      within(nav)
        .getAllByRole('link')
        .map((l) => l.textContent.trim()),
    ).toEqual(['Preferences', 'Book', 'Price providers'])
    expect(screen.queryByText('Lock after inactivity')).toBeNull()
    cleanup()
    await mountShell({ path: '/settings', mode: 'desktop' })
    await settle()
    expect(screen.getByText('Lock after inactivity')).toBeTruthy()
    expect(
      screen.getByText(
        "Applies to encrypted books. If the book's key is remembered on this device, unlocking again takes one click, so a lock mostly discards unfinished transactions.",
      ),
    ).toBeTruthy()
  })
})

function usePrefsStoreBefore(stored: Record<string, unknown>) {
  localStorage.setItem('kuducash.prefs.v1', JSON.stringify(stored))
}
