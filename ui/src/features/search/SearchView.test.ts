import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { SearchPageRequest, SearchTotalRequest } from '@/api/generated/types'
import { useConnectionStore } from '@/stores/connection'
import { PREFS_KEY } from '@/stores/prefs'
import { EUR, mountShell, settle, stubLayout } from '@/test/shell'
import { expectNoForbiddenTerm } from '@/test/terms'
import { matching, resultRow, searchHandlers, seg, flows, eur } from './testing'

type Calls = { calls: { name: string; request: unknown }[] }
const pageCalls = (c: Calls) =>
  c.calls.filter((x) => x.name === 'search_page').map((x) => x.request as SearchPageRequest)
const totalCalls = (c: Calls) =>
  c.calls.filter((x) => x.name === 'search_total').map((x) => x.request as SearchTotalRequest)

const grid = () => screen.getByRole('grid')
const squash = (s: string | null) => (s ?? '').replace(/\s+/g, ' ').trim()
/** The text a sighted user reads: without the screen-reader duplicates. */
const visible = (el: Element): string => {
  const clone = el.cloneNode(true) as Element
  for (const hidden of clone.querySelectorAll('.k-visually-hidden')) hidden.remove()
  return squash(clone.textContent)
}
const rowTexts = () =>
  within(grid())
    .getAllByRole('row')
    .slice(1)
    .map((r) => visible(r))
const countText = () => squash(document.querySelector('.search-view__count')?.textContent ?? null)
const searchBox = () => screen.getByRole('searchbox', { name: 'Search transactions' })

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
const BOOK = () => [IKEA, IKEA_FOOD]

async function open(path: string, rows: () => ReturnType<typeof BOOK>, over = {}) {
  const mounted = await mountShell({ path, handlers: searchHandlers(rows, over) })
  await settle()
  return mounted
}

describe('SearchView', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-SEARCH-AC1: / opens search with focus in the text, results and count', async () => {
    const mounted = await open('/overview', BOOK, { total: () => flows('218.50') })
    const user = userEvent.setup()
    await user.keyboard('/')
    await settle()
    expect(mounted.router.currentRoute.value.path).toBe('/search')
    expect(document.activeElement).toBe(searchBox())
    await user.keyboard('ikea')
    await settle()
    // One request for the whole word, not one per key.
    const asked = pageCalls(mounted.client).filter((r) => r.criteria.terms.length > 0)
    expect(asked).toHaveLength(1)
    expect(asked[0]?.criteria.terms).toEqual([{ kind: 'word', text: 'ikea', amount: null }])
    expect(asked[0]?.limit).toBe(100)
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('Search')
    expect(countText()).toBe('2 transactions')
    const texts = rowTexts()
    expect(texts).toHaveLength(2)
    // Newest first: From, To and the amount with its currency.
    expect(texts[0]).toContain('Ikea food')
    expect(texts[0]).toContain('Credit card')
    expect(texts[0]).toContain('Food')
    expect(texts[0]).toContain('€8.50')
    expect(texts[1]).toContain('IKEA Möbel')
    expect(texts[1]).toContain('Checking')
    expect(texts[1]).toContain('Groceries')
    expect(texts[1]).toContain('€210.00')
  })

  it("FEAT-SEARCH 1.1: / again keeps this session's search with its text selected", async () => {
    const mounted = await open('/search', BOOK)
    const user = userEvent.setup()
    await user.click(searchBox())
    await user.keyboard('rewe')
    await settle()
    await mounted.router.push('/overview')
    await settle()
    expect(screen.queryByRole('searchbox')).toBeNull()
    await user.keyboard('/')
    await settle()
    const box = searchBox() as HTMLInputElement
    expect(box.value).toBe('rewe')
    expect(document.activeElement).toBe(box)
    expect([box.selectionStart, box.selectionEnd]).toEqual([0, 4])
  })

  it('FEAT-SEARCH 3.6: Clear filters resets every criterion but the text and Close matches', async () => {
    const mounted = await open('/search', BOOK)
    const user = userEvent.setup()
    await user.click(searchBox())
    await user.keyboard('ikea')
    await user.click(screen.getByRole('checkbox', { name: 'Close matches' }))
    await user.click(screen.getByRole('combobox', { name: 'Period' }))
    await user.click(await screen.findByRole('option', { name: 'This year' }))
    await user.type(screen.getByLabelText('Amount from'), '5')
    await settle()
    expect(mounted.router.currentRoute.value.query).toEqual({ period: 'this_year', close: '1' })
    await user.click(screen.getByRole('button', { name: 'Clear filters' }))
    await settle()
    expect(mounted.router.currentRoute.value.query).toEqual({ close: '1' })
    expect((searchBox() as HTMLInputElement).value).toBe('ikea')
    expect(screen.getByLabelText<HTMLInputElement>('Amount from').value).toBe('')
    const last = pageCalls(mounted.client).at(-1)?.criteria
    expect(last?.from).toBeNull()
    expect(last?.amount_from).toBeNull()
    expect(last?.terms).toHaveLength(1)
    expect(last?.close_matches).toBe(true)
    expect(screen.queryByRole('button', { name: 'Clear filters' })).toBeNull()
  })

  it('FEAT-SEARCH-AC3: the note is shown beneath with the match in <mark>', async () => {
    const amazon = resultRow('t3', 'Amazon', {
      notes: [seg('a '), seg('birthday', true), seg(' present')],
    })
    await open('/search', () => [amazon])
    const row = within(grid()).getAllByRole('row')[1] as HTMLElement
    const mark = row.querySelector('mark')
    expect(mark?.textContent).toBe('birthday')
    expect(visible(row)).toContain('Amazon')
    expect(visible(row)).toContain('a birthday present')
    // The note follows the description, in the same cell.
    const cellOf = mark?.closest('[role="gridcell"]')
    expect(cellOf?.textContent).toContain('Amazon')
  })

  it('FEAT-SEARCH-AC26: the notes show their first line with "…", a hidden match follows them', async () => {
    const rewe = resultRow('t26', 'REWE Markt', {
      notes: [seg('Weekly '), seg('shop', true), seg('\nReceipt in drawer')],
      matched_line: [seg('milk', true)],
    })
    await open('/search', () => [rewe])
    const row = within(grid()).getAllByRole('row')[1] as HTMLElement
    const cell = row.querySelectorAll('[role="gridcell"]')[1] as HTMLElement
    expect(visible(cell.querySelector('.search-view__line') as Element)).toBe('REWE Markt')
    expect([...cell.querySelectorAll('mark')].map((m) => m.textContent)).toEqual(['shop', 'milk'])
    // The full notes are in the cell's accessible text (and its tooltip).
    expect(squash(cell.querySelector('.k-visually-hidden')?.textContent ?? null)).toBe(
      'Weekly shop Receipt in drawer',
    )
    // The notes line comes before the matched memo.
    const lines = [...cell.querySelectorAll('.search-view__note')].map((l) => visible(l))
    expect(lines).toEqual(['Weekly shop…', 'milk'])
  })

  it('FEAT-SEARCH-AC26: a one-line note has no "…" and no hidden duplicate', async () => {
    await open('/search', () => [
      resultRow('t27', 'REWE Markt', { notes: [seg('  Weekly shop ')] }),
    ])
    const row = within(grid()).getAllByRole('row')[1] as HTMLElement
    const cell = row.querySelectorAll('[role="gridcell"]')[1] as HTMLElement
    const lines = [...cell.querySelectorAll('.search-view__note')].map((l) => visible(l))
    expect(lines).toEqual(['Weekly shop'])
    expect(cell.querySelector('.k-visually-hidden')).toBeNull()
  })

  it('FEAT-SEARCH-AC4: Spent · Received without an account; choosing Groceries sends it and shows Total … spent with its signed amounts', async () => {
    const rewe = resultRow('t4', 'REWE Markt')
    const mounted = await open('/search', () => [rewe], {
      // The core answers per account filter: Groceries' own split is +42.50.
      search_page: (r: SearchPageRequest) => ({
        total: 1,
        offset: 0,
        rows: [
          r.criteria.account === null
            ? rewe
            : { ...rewe, account_amounts: [{ amount: '42.50', commodity: EUR }] },
        ],
      }),
      search_total: (r: SearchTotalRequest) =>
        r.criteria.account === null ? flows('412.80') : { kind: 'account', total: eur('412.80') },
    })
    const strip = () => visible(document.querySelector('.search-total') as Element)
    expect(strip()).toBe('Spent €412.80 · Received €0.00')
    expect(rowTexts()[0]).not.toContain('+€42.50')
    const user = userEvent.setup()
    await user.click(screen.getByRole('combobox', { name: 'Account or category' }))
    await user.click(await screen.findByRole('option', { name: 'Groceries' }))
    await settle()
    expect(totalCalls(mounted.client).at(-1)?.criteria.account).toEqual({
      account: 'groceries',
      include_subaccounts: false,
    })
    expect(strip()).toBe('Total: €412.80 spent')
    expect(rowTexts()[0]).toContain('+€42.50')
  })

  it('FEAT-SEARCH-AC4: a negative total beside a direction word shows its magnitude, Total: €12.00 refund', async () => {
    await open('/search', () => [resultRow('t4', 'REWE Markt')], {
      search_total: (r: SearchTotalRequest) =>
        r.criteria.account === null ? flows('412.80') : { kind: 'account', total: eur('-12.00') },
    })
    const user = userEvent.setup()
    await user.click(screen.getByRole('combobox', { name: 'Account or category' }))
    await user.click(await screen.findByRole('option', { name: 'Groceries' }))
    await settle()
    expect(visible(document.querySelector('.search-total') as Element)).toBe('Total: €12.00 refund')
  })

  it('FEAT-SEARCH 4.8: Shift+F10 on a selected row opens the context menu with the row commands', async () => {
    await open('/search', BOOK)
    const user = userEvent.setup()
    await user.click(within(grid()).getByText('IKEA Möbel'))
    await user.keyboard('{Shift>}{F10}{/Shift}')
    const menu = await screen.findByRole('menu')
    const labels = within(menu)
      .getAllByRole('menuitem')
      .map((i) => squash(i.textContent))
    expect(labels.some((l) => l.startsWith('Open in register'))).toBe(true)
    expect(labels.some((l) => l.startsWith('Go to other account…'))).toBe(true)
    expect(labels.some((l) => l.startsWith('Show history'))).toBe(true)
  })

  it('FEAT-SEARCH-AC6: incomplete total shows the warning icon and Add a price in the tooltip', async () => {
    await open('/search', () => [resultRow('t5', 'REWE Markt')], {
      total: () => ({
        kind: 'flows',
        spent: {
          status: 'missing',
          known: { amount: '100.00', commodity: EUR },
          unconverted: [{ amount: '50.00', commodity: 'c-usd' }],
          prices_used: [],
        },
        received: eur('0.00'),
      }),
      list_commodities: () => ({
        total: 2,
        offset: 0,
        rows: [
          {
            id: EUR,
            namespace: 'CURRENCY',
            symbol: 'EUR',
            name: 'Euro',
            scale: 2,
            is_currency: true,
          },
          {
            id: 'c-usd',
            namespace: 'CURRENCY',
            symbol: 'USD',
            name: 'US Dollar',
            scale: 2,
            is_currency: true,
          },
        ],
      }),
    })
    const strip = document.querySelector('.search-total') as HTMLElement
    expect(visible(strip)).toContain('€100.00')
    const icon = within(strip).getByRole('img')
    expect(icon.getAttribute('aria-label')).toContain('USD')
    expect(icon.getAttribute('aria-label')).toContain('50.00')
    expect(icon.getAttribute('aria-label')).toContain('Add a price')
    // The icon leads to Update prices for the missing currency.
    expect(icon.closest('a')?.getAttribute('href')).toBe('/prices?focus=c-usd')
  })

  it('FEAT-SEARCH-AC8: from above to shows the inline error and sends no request', async () => {
    const mounted = await open('/search', BOOK)
    const user = userEvent.setup()
    await user.type(screen.getByLabelText('Amount from'), '100')
    await user.type(screen.getByLabelText('Amount up to'), '250')
    await settle()
    const ranged = pageCalls(mounted.client).at(-1)?.criteria
    expect(ranged?.amount_from).toBe('100.00')
    expect(ranged?.amount_to).toBe('250.00')
    expect(screen.queryByText("The lower amount can't be larger than the upper amount.")).toBeNull()
    await user.clear(screen.getByLabelText('Amount from'))
    await settle()
    const before = pageCalls(mounted.client).length
    await user.click(screen.getByLabelText('Amount from'))
    await user.paste('300')
    await settle()
    expect(screen.getByText("The lower amount can't be larger than the upper amount.")).toBeTruthy()
    expect(pageCalls(mounted.client)).toHaveLength(before)
    // The results of the last valid range stay.
    expect(rowTexts()).toHaveLength(2)
  })

  it('FEAT-SEARCH-AC9: Status is offered only for an account', async () => {
    const mounted = await open('/search', BOOK)
    const user = userEvent.setup()
    expect(screen.queryByRole('combobox', { name: 'Status' })).toBeNull()
    await user.click(screen.getByRole('combobox', { name: 'Account or category' }))
    await user.click(await screen.findByRole('option', { name: 'Checking' }))
    await settle()
    await user.click(screen.getByRole('combobox', { name: 'Status' }))
    await user.click(await screen.findByRole('option', { name: 'Cleared' }))
    await settle()
    expect(pageCalls(mounted.client).at(-1)?.criteria.status).toBe('cleared')
    expect(mounted.router.currentRoute.value.query['status']).toBe('cleared')
    await user.click(screen.getByRole('combobox', { name: 'Account or category' }))
    await user.click(await screen.findByRole('option', { name: 'Groceries' }))
    await settle()
    expect(screen.queryByRole('combobox', { name: 'Status' })).toBeNull()
    expect(pageCalls(mounted.client).at(-1)?.criteria.status).toBeNull()
    expect(mounted.router.currentRoute.value.query['status']).toBeUndefined()
  })

  it('FEAT-SEARCH-AC10: activating Amount twice sends sort amount descending', async () => {
    const mounted = await open('/search', BOOK)
    const user = userEvent.setup()
    expect(pageCalls(mounted.client).at(-1)?.criteria.sort).toEqual({
      key: 'date',
      descending: true,
    })
    const header = () => screen.getByRole('columnheader', { name: /Amount/ })
    await user.click(within(header()).getByRole('button'))
    await settle()
    expect(pageCalls(mounted.client).at(-1)?.criteria.sort).toEqual({
      key: 'amount',
      descending: false,
    })
    expect(header().getAttribute('aria-sort')).toBe('ascending')
    await user.click(within(header()).getByRole('button'))
    await settle()
    expect(pageCalls(mounted.client).at(-1)?.criteria.sort).toEqual({
      key: 'amount',
      descending: true,
    })
    expect(header().getAttribute('aria-sort')).toBe('descending')
    expect(mounted.router.currentRoute.value.query).toEqual({ sort: 'amount', dir: 'desc' })
    // The core sorts all results: the largest is first.
    expect(rowTexts()[0]).toContain('IKEA Möbel')
  })

  it('FEAT-SEARCH-AC11: Enter opens /accounts/<open_account>/transactions/<id>; Back restores text, criteria and selection', async () => {
    const mounted = await open('/search?period=this_year', BOOK)
    const user = userEvent.setup()
    await user.click(searchBox())
    await user.keyboard('ikea')
    await settle()
    const visited: string[] = []
    mounted.router.afterEach((to) => {
      visited.push(to.fullPath)
    })
    await user.click(within(grid()).getByText('IKEA Möbel'))
    await user.keyboard('{Enter}')
    await settle()
    // The register may tidy the address once it has looked the transaction up.
    expect(visited[0]).toBe('/accounts/checking/transactions/t1')
    mounted.router.back()
    await settle()
    expect(mounted.router.currentRoute.value.fullPath).toBe('/search?period=this_year')
    expect((searchBox() as HTMLInputElement).value).toBe('ikea')
    const selected = within(grid())
      .getAllByRole('row')
      .filter((r) => r.getAttribute('aria-selected') === 'true')
    expect(selected).toHaveLength(1)
    expect(visible(selected[0] as Element)).toContain('IKEA Möbel')
    expect(pageCalls(mounted.client).at(-1)?.criteria.from).not.toBeNull()
  })

  it('FEAT-SEARCH-AC13: no criteria lists every transaction newest first', async () => {
    await open('/search', BOOK)
    expect(rowTexts().map((t) => t.slice(0, 12))).toHaveLength(2)
    expect(rowTexts()[0]).toContain('Ikea food')
    expect(countText()).toBe('2 transactions')
  })

  it('FEAT-SEARCH-AC13: an empty book shows No transactions yet. and Add transaction', async () => {
    await open('/search', () => [])
    expect(screen.getByText('No transactions yet.')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Add transaction' })).toBeTruthy()
    expect(screen.queryByRole('grid')).toBeNull()
  })

  it('FEAT-SEARCH-AC13: text that matches nothing shows the message, the hint and no total', async () => {
    await open('/search', BOOK)
    const user = userEvent.setup()
    await user.click(searchBox())
    await user.keyboard('xyz')
    await settle()
    expect(screen.getByText('No transactions match "xyz".')).toBeTruthy()
    expect(
      screen.getByText(
        'Try fewer words or a longer period. Turn on Close matches to allow for typos.',
      ),
    ).toBeTruthy()
    expect(document.querySelector('.search-total')).toBeNull()
    expect(document.querySelector('.search-view__count')).toBeNull()
    // With Close matches on, the hint no longer offers it.
    await user.click(screen.getByRole('checkbox', { name: 'Close matches' }))
    await settle()
    expect(screen.getByText('Try fewer words or a longer period.')).toBeTruthy()
  })

  it('FEAT-SEARCH-AC13: filters without text say "these filters" and offer Clear filters', async () => {
    await open('/search?period=last_year', () => [])
    expect(screen.getByText('No transactions match these filters.')).toBeTruthy()
    expect(screen.getAllByRole('button', { name: 'Clear filters' }).length).toBeGreaterThan(0)
  })

  it('FEAT-SEARCH-AC16: a late response for an older query never replaces the newer one', async () => {
    const all = [resultRow('r1', 'Re only'), resultRow('r2', 'Rew only')]
    let release: () => void = () => undefined
    const gate = new Promise<void>((resolve) => {
      release = resolve
    })
    const base = searchHandlers(() => all)
    const mounted = await mountShell({
      path: '/search',
      handlers: {
        ...base,
        search_page: async (r) => {
          const words = r.criteria.terms.map((t) => t.text)
          // "re" is slow; "rew" answers at once.
          if (words[0] === 're') await gate
          const found = words.length === 0 ? all : matching(all, r.criteria)
          const rows = words[0] === 're' ? [all[0]!] : words[0] === 'rew' ? [all[1]!] : found
          return { total: rows.length, offset: r.offset, rows }
        },
      },
    })
    await settle()
    const user = userEvent.setup()
    await user.click(searchBox())
    await user.keyboard('re')
    await settle()
    await user.keyboard('w')
    await settle()
    expect(rowTexts()).toEqual([expect.stringContaining('Rew only')])
    release()
    await settle()
    expect(rowTexts()).toEqual([expect.stringContaining('Rew only')])
    expect(pageCalls(mounted.client).map((r) => r.criteria.terms[0]?.text)).toContain('re')
  })

  it('FEAT-SEARCH-AC17: voided badge and struck amount, upcoming muted', async () => {
    const voided = resultRow('v1', 'Voided buy', { voided: true })
    const upcoming = resultRow('u1', 'Rent next month', { upcoming: true, post_date: '2099-01-01' })
    await open('/search', () => [voided, upcoming])
    const rows = within(grid()).getAllByRole('row').slice(1)
    const v = rows.find((r) => r.textContent.includes('Voided buy')) as HTMLElement
    expect(within(v).getByText('Voided')).toBeTruthy()
    expect(v.querySelector('s')?.textContent).toBe('€42.50')
    expect(v.textContent).toContain('voided, was')
    const u = rows.find((r) => r.textContent.includes('Rent next month')) as HTMLElement
    expect(u.className).toContain('k-table__row--muted')
    expect(v.className).not.toContain('k-table__row--muted')
  })

  it('FEAT-SEARCH-AC20: the count is announced politely, and the From and To columns are labelled in plain mode', async () => {
    await open('/search', BOOK)
    const live = document.querySelector('[aria-live="polite"].k-visually-hidden') as HTMLElement
    await waitFor(() => {
      expect(live.textContent).toBe('2 transactions')
    })
    const headers = within(grid())
      .getAllByRole('columnheader')
      .map((h) => squash(h.textContent))
    expect(headers).toEqual(expect.arrayContaining(['From', 'To']))
    expectNoForbiddenTerm(squash(document.querySelector('.search-view')?.textContent ?? ''))
  })

  it('FEAT-SEARCH-AC20: expert mode labels the columns Credit and Debit', async () => {
    localStorage.setItem(PREFS_KEY, JSON.stringify({ expert: true }))
    await open('/search', BOOK)
    const headers = within(grid())
      .getAllByRole('columnheader')
      .map((h) => squash(h.textContent))
    expect(headers).toEqual(expect.arrayContaining(['Credit', 'Debit']))
    expect(headers).not.toContain('From')
  })

  it('FEAT-SEARCH-AC20: F focuses the text from the results, and Enter works without the pointer', async () => {
    const mounted = await open('/search', BOOK)
    const user = userEvent.setup()
    await user.click(within(grid()).getByText('IKEA Möbel'))
    await user.keyboard('f')
    expect(document.activeElement).toBe(searchBox())
    // Back in the grid, Down and Enter open the next result.
    const visited: string[] = []
    mounted.router.afterEach((to) => {
      visited.push(to.fullPath)
    })
    await user.click(within(grid()).getByText('Ikea food'))
    await user.keyboard('{Enter}')
    await settle()
    expect(visited[0]).toBe('/accounts/card/transactions/t2')
  })

  it('FEAT-SEARCH-AC22: Close matches puts close=1 in the route', async () => {
    const mounted = await open('/search', BOOK)
    const user = userEvent.setup()
    await user.click(screen.getByRole('checkbox', { name: 'Close matches' }))
    await settle()
    expect(mounted.router.currentRoute.value.query).toEqual({ close: '1' })
    expect(pageCalls(mounted.client).at(-1)?.criteria.close_matches).toBe(true)
    await user.click(screen.getByRole('checkbox', { name: 'Close matches' }))
    await settle()
    expect(mounted.router.currentRoute.value.query).toEqual({})
  })

  it('FEAT-SEARCH-AC22: the matched word is marked in the description', async () => {
    const rewe = resultRow('t6', 'REWE Markt', { description: [seg('REWE', true), seg(' Markt')] })
    await open('/search?close=1', () => [rewe])
    expect(within(grid()).getAllByRole('row')[1]?.querySelector('mark')?.textContent).toBe('REWE')
    expect(screen.getByRole('checkbox', { name: 'Close matches' }).getAttribute('data-state')).toBe(
      'checked',
    )
  })

  it('disconnected keeps results and sends no new queries', async () => {
    const mounted = await open('/search', BOOK, {
      session_status: () => {
        throw new KuduCashError('client.network')
      },
    })
    const before = mounted.client.calls.filter((c) => c.name.startsWith('search_')).length
    useConnectionStore().down()
    await settle()
    expect(rowTexts()).toHaveLength(2)
    expect(searchBox().matches(':disabled')).toBe(true)
    expect(mounted.client.calls.filter((c) => c.name.startsWith('search_'))).toHaveLength(before)
    useConnectionStore().up()
    await settle()
    expect(searchBox().matches(':disabled')).toBe(false)
  })

  it('error shows KInlineMessage with Try again and keeps the criteria', async () => {
    let broken = true
    const mounted = await open('/search?period=this_year', BOOK, {
      search_page: (r: SearchPageRequest) => {
        if (broken) throw new KuduCashError('app.failed')
        const found = matching(BOOK(), r.criteria)
        return { total: found.length, offset: r.offset, rows: found }
      },
    })
    expect(
      screen.getByText("The search couldn't be completed. Check the connection and try again."),
    ).toBeTruthy()
    expect(screen.getByRole('combobox', { name: 'Period' }).textContent).toContain('This year')
    broken = false
    await fireEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await settle()
    expect(rowTexts()).toHaveLength(2)
    expect(mounted.router.currentRoute.value.query).toEqual({ period: 'this_year' })
  })
})
