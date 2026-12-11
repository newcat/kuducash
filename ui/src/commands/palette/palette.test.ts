import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { PreviewDto, SearchPageRequest } from '@/api/generated/types'
import type { Platform } from '@/platform/platform'
import { useShellStore } from '@/stores/shell'
import { resultRow, searchHandlers } from '@/features/search/testing'
import { flushDebounced } from '@/test/debounce'
import { EUR, openBookHandlers, mountShell, settle, stubLayout } from '@/test/shell'
import { shortcutText, useCommandRegistry } from '../registry'

const current: { platform: Platform } = { platform: undefined as unknown as Platform }
const PATHS = { overview: '/overview', account: '/accounts/checking', settings: '/settings' }

async function openPalette() {
  await userEvent.keyboard('{Control>}k{/Control}')
  await settle()
  return screen.getByRole('dialog', { name: 'Command palette' })
}
const input = () =>
  screen.getByRole('combobox', { name: 'Search commands, accounts and categories' })
const groupItems = (dialog: HTMLElement, group: string) =>
  [...dialog.querySelectorAll<HTMLElement>(`[data-group="${group}"] [data-palette-id]`)].map(
    (el) => el.dataset.paletteId,
  )

/** label and shortcut per command id, as a surface shows them. */
function read(
  rows: Iterable<Element>,
  idAttr: string,
  labelSel: string,
): Map<string, { label: string; shortcut: string | null }> {
  const out = new Map<string, { label: string; shortcut: string | null }>()
  for (const row of rows) {
    const id = (row.getAttribute(idAttr) ?? '').replace(/^command:/, '')
    out.set(id, {
      label: row.querySelector(labelSel)?.textContent.trim() ?? '',
      shortcut: row.querySelector('[data-shortcut]')?.getAttribute('data-shortcut') ?? null,
    })
  }
  return out
}
function expected(ids: Iterable<string>, t: (k: string, p?: Record<string, string>) => string) {
  const registry = useCommandRegistry()
  const platform = current.platform
  return new Map(
    [...ids].map((id) => {
      const c = registry.byId(id)
      if (!c) throw new Error(id)
      return [
        id,
        {
          label: t(c.label, c.labelParams?.() ?? {}),
          shortcut: shortcutText(c.shortcut, platform),
        },
      ]
    }),
  )
}

describe('command palette', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('UX-APP-SHELL-AC9: Mod+K opens Recent, view commands and global commands; Esc returns focus', async () => {
    const { router } = await mountShell({ path: '/settings' })
    // Use one destination so Recent has an entry.
    let dialog = await openPalette()
    expect(document.activeElement).toBe(input())
    await userEvent.type(input(), 'groc')
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/groceries')
    // Navigation moves focus to the new view's heading once it has loaded.
    await vi.waitFor(() => {
      expect(document.activeElement?.tagName).toBe('H1')
    })
    expect(screen.queryByRole('dialog', { name: 'Command palette' })).toBeNull()

    const heading = document.activeElement
    dialog = await openPalette()
    expect(
      within(dialog).getByText(
        'Type > for commands, @ for accounts and categories, # for transactions',
      ),
    ).toBeTruthy()
    expect(within(dialog).getByText('Recent')).toBeTruthy()
    expect(groupItems(dialog, 'recent')).toEqual(['account:groceries'])
    expect(within(dialog).getByText('Commands')).toBeTruthy()
    expect(groupItems(dialog, 'commands')).toContain('command:go.overview')
    // The register has commands of its own (FEAT-REGISTER): "Commands in this view".
    expect(groupItems(dialog, 'view')).toContain('command:register.reverseOrder')
    await userEvent.keyboard('{Escape}')
    await settle()
    expect(screen.queryByRole('dialog', { name: 'Command palette' })).toBeNull()
    expect(document.activeElement).toBe(heading)
  })

  it('UX-APP-SHELL-AC9: Mod+K opens the palette while typing in a field', async () => {
    await mountShell({ path: '/settings' })
    const field = document.createElement('input')
    document.body.appendChild(field)
    field.focus()
    await openPalette()
    expect(document.activeElement).toBe(input())
    field.remove()
  })

  it('UX-APP-SHELL-AC10: "ccard" lists Credit card first, @cash lists only accounts and categories', async () => {
    await mountShell({ path: '/settings' })
    const dialog = await openPalette()
    await userEvent.type(input(), 'ccard')
    expect(groupItems(dialog, 'goto')[0]).toBe('account:card')
    await userEvent.clear(input())
    await userEvent.type(input(), '@cash')
    expect(dialog.querySelector('[data-group="commands"]')).toBeNull()
    const found = groupItems(dialog, 'goto')
    expect(found[0]).toBe('account:cash')
    expect(found.every((id) => id?.startsWith('account:'))).toBe(true)
    await userEvent.clear(input())
    await userEvent.type(input(), '>overview')
    expect(dialog.querySelector('[data-group="goto"]')).toBeNull()
    expect(groupItems(dialog, 'commands')).toContain('command:go.overview')
  })

  it('a single character without a match shows the empty text', async () => {
    await mountShell({ path: '/settings' })
    const dialog = await openPalette()
    await userEvent.type(input(), 'q')
    expect(
      within(dialog).getByText("No results for 'q'. Try another word, or search all transactions."),
    ).toBeTruthy()
  })

  describe('the Transactions group (FEAT-SEARCH 7)', () => {
    const IKEA = resultRow('t1', 'IKEA Möbel', {
      post_date: '2026-04-12',
      amount: { amount: '210.00', commodity: EUR },
    })
    const IKEA_FOOD = resultRow('t2', 'Ikea food', {
      post_date: '2026-06-01',
      from: ['card'],
      to: ['food'],
      amount: { amount: '8.50', commodity: EUR },
      open_account: 'card',
    })
    const rows = () => [IKEA, IKEA_FOOD]
    const pages = (c: { calls: { name: string; request: unknown }[] }) =>
      c.calls.filter((x) => x.name === 'search_page').map((x) => x.request as SearchPageRequest)
    async function open(path = '/settings') {
      const mounted = await mountShell({ path, handlers: searchHandlers(rows) })
      await settle()
      return mounted
    }

    it('FEAT-SEARCH-AC14: #ikea shows only Transactions with both results and Search all transactions for "ikea"', async () => {
      const { router } = await open()
      const dialog = await openPalette()
      await userEvent.type(input(), '#ikea')
      await settle()
      const groups = [...dialog.querySelectorAll('[data-group]')].map((g) =>
        g.getAttribute('data-group'),
      )
      expect(groups).toEqual(['transactions'])
      const items = [...dialog.querySelectorAll<HTMLElement>('[data-palette-id]')]
      expect(items.map((i) => i.dataset.paletteId)).toEqual([
        'transaction:t2',
        'transaction:t1',
        'search:all',
      ])
      const text = (el: HTMLElement) => el.textContent.replace(/\s+/g, ' ')
      expect(text(items[0] as HTMLElement)).toContain('Ikea food')
      expect(text(items[0] as HTMLElement)).toContain('€8.50')
      expect(text(items[0] as HTMLElement)).toContain('Credit card → Food')
      expect(text(items[2] as HTMLElement)).toContain('Search all transactions for "ikea"')
      await userEvent.click(items[2] as HTMLElement)
      await settle()
      expect(router.currentRoute.value.path).toBe('/search')
      expect(screen.getByRole('searchbox', { name: 'Search transactions' })).toHaveProperty(
        'value',
        'ikea',
      )
    })

    it('FEAT-SEARCH-AC14: without a prefix the group follows Commands and Go to, from 2 characters', async () => {
      await open()
      const dialog = await openPalette()
      await userEvent.type(input(), 'i')
      await settle()
      expect(dialog.querySelector('[data-group="transactions"]')).toBeNull()
      await userEvent.type(input(), 'kea')
      await settle()
      const groups = [...dialog.querySelectorAll('[data-group]')].map((g) =>
        g.getAttribute('data-group'),
      )
      expect(groups.at(-1)).toBe('transactions')
      expect(groups.indexOf('transactions')).toBeGreaterThan(groups.indexOf('commands'))
    })

    it('FEAT-SEARCH-AC14: choosing a result opens it as in 4.7 and closes the palette', async () => {
      const { router } = await open()
      const dialog = await openPalette()
      await userEvent.type(input(), '#ikea')
      await settle()
      const visited: string[] = []
      router.afterEach((to) => {
        visited.push(to.fullPath)
      })
      await userEvent.click(
        dialog.querySelector<HTMLElement>('[data-palette-id="transaction:t1"]') as HTMLElement,
      )
      await settle()
      // The register may tidy the address once it has looked the transaction up.
      expect(visited[0]).toBe('/accounts/checking/transactions/t1')
      expect(screen.queryByRole('dialog', { name: 'Command palette' })).toBeNull()
    })

    it('FEAT-SEARCH-AC25: the palette never sends close_matches', async () => {
      const { client } = await open('/search?close=1')
      // The precondition: the search view itself sends Close matches.
      expect(pages(client).some((r) => r.criteria.close_matches)).toBe(true)
      const before = pages(client).length
      await openPalette()
      await userEvent.type(input(), '#reew')
      await settle()
      const sent = pages(client)
        .slice(before)
        .filter((r) => r.limit === 5)
      expect(sent.length).toBeGreaterThan(0)
      for (const r of sent) {
        expect(r.criteria.close_matches).toBe(false)
        expect(r.criteria.account).toBeNull()
      }
    })

    const txIds = (dialog: HTMLElement) =>
      [...dialog.querySelectorAll<HTMLElement>('[data-palette-id]')].map((i) => i.dataset.paletteId)

    it('FEAT-SEARCH-AC14: right after the query changes, no rows of the older query are shown', async () => {
      await open()
      const dialog = await openPalette()
      await userEvent.type(input(), '#ikea')
      await settle()
      expect(txIds(dialog)).toEqual(['transaction:t2', 'transaction:t1', 'search:all'])
      // The last keystroke leaves its pause pending: the new query hasn't been sent yet.
      await userEvent.type(input(), 's')
      expect(txIds(dialog)).toEqual(['search:all'])
      await settle()
      expect(txIds(dialog)).toEqual(['search:all'])
    })

    it('FEAT-SEARCH-AC14: a response that arrives after the query changed never shows', async () => {
      const gate: { release: () => void } = { release: () => undefined }
      const slow = new Promise<void>((resolve) => {
        gate.release = resolve
      })
      const base = searchHandlers(rows)
      const handlers = {
        ...base,
        search_page: async (r: SearchPageRequest) => {
          if (r.criteria.terms[0]?.text === 'ikea') await slow
          return (base.search_page as (r: SearchPageRequest) => unknown)(r)
        },
      } as typeof base
      await mountShell({ path: '/settings', handlers })
      await settle()
      const dialog = await openPalette()
      await userEvent.type(input(), '#ikea')
      flushDebounced()
      await userEvent.clear(input())
      await userEvent.type(input(), '#food')
      await settle()
      expect(txIds(dialog)).toEqual(['transaction:t2', 'search:all'])
      gate.release()
      await settle()
      expect(txIds(dialog)).toEqual(['transaction:t2', 'search:all'])
    })
  })

  it('UX-APP-SHELL-AC4: a hidden account is found by the palette and marked hidden', async () => {
    await mountShell({ path: '/settings' })
    const dialog = await openPalette()
    await userEvent.type(input(), 'old sav')
    const row = dialog.querySelector('[data-palette-id="account:old"]')
    expect(row).not.toBeNull()
    expect(row?.textContent).toContain('Hidden')
    // The path shows the parent: Food › Groceries.
    await userEvent.clear(input())
    await userEvent.type(input(), 'groceries')
    expect(dialog.querySelector('[data-palette-id="account:groceries"]')?.textContent).toContain(
      'Food › Groceries',
    )
  })

  for (const [view, path] of Object.entries(PATHS)) {
    it(`UX-PRINCIPLES-AC1: every command available in the ${view} view is listed with its shortcut`, async () => {
      const { i18n, platform } = await mountShell({ path })
      current.platform = platform
      const dialog = await openPalette()
      const listed = read(
        dialog.querySelectorAll(
          '[data-group="commands"] [data-palette-id], [data-group="view"] [data-palette-id]',
        ),
        'data-palette-id',
        '.palette__label',
      )
      const available = useCommandRegistry()
        .inContext(path.startsWith('/accounts/') ? 'register' : null)
        .filter((c) => c.available())
        .map((c) => c.id)
      expect(listed).toEqual(expected(available, (k, p) => i18n.global.t(k, p ?? {})))
    })
  }

  it('UX-APP-SHELL-AC12: palette, book menu and shortcut help show the same label and shortcut per command', async () => {
    const { i18n, platform } = await mountShell({ path: '/settings' })
    current.platform = platform
    const t = (k: string, p?: Record<string, string>) => i18n.global.t(k, p ?? {})
    const palette = read(
      (await openPalette()).querySelectorAll('[data-palette-id^="command:"]'),
      'data-palette-id',
      '.palette__label',
    )
    expect(palette).toEqual(expected(palette.keys(), t))
    await userEvent.keyboard('{Escape}')
    await settle()

    const trigger = document.querySelector<HTMLElement>('.sidebar__book-menu')
    if (!trigger) throw new Error('no book menu')
    await userEvent.click(trigger)
    await settle()
    const menu = read(
      screen.getByRole('menu').querySelectorAll('[data-item-id]'),
      'data-item-id',
      'span',
    )
    expect(menu.size).toBeGreaterThan(0)
    expect(menu).toEqual(expected(menu.keys(), t))
    await userEvent.keyboard('{Escape}')
    await settle()

    useShellStore().helpOpen = true
    await settle()
    const help = read(
      screen
        .getByRole('dialog', { name: 'Keyboard shortcuts' })
        .querySelectorAll('[data-command-id]'),
      'data-command-id',
      'dt',
    )
    expect(help.size).toBeGreaterThan(0)
    // The help lists every shortcut, the primary one first.
    for (const [id, row] of help) expect(row).toEqual(expected([id], t).get(id))
  })

  it("UX-APP-SHELL-AC11: the palette's Undo reads the preview", async () => {
    const rewe: PreviewDto = {
      seq: 7,
      command: 'delete_transaction',
      summary: { key: 'history.delete_transaction', params: { description: 'REWE Markt' } },
    }
    await mountShell({
      path: '/settings',
      handlers: openBookHandlers({ peek_undo: () => rewe, peek_redo: () => null }),
    })
    const dialog = await openPalette()
    expect(
      dialog.querySelector('[data-palette-id="command:history.undo"] .palette__label')?.textContent,
    ).toBe("Undo: Deleted transaction 'REWE Markt'")
    // Nothing to redo: Redo isn't listed.
    expect(dialog.querySelector('[data-palette-id="command:history.redo"]')).toBeNull()
  })
})
