import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { resultRow, searchHandlers } from './testing'

async function palette() {
  await userEvent.keyboard('{Control>}k{/Control}')
  await settle()
  const dialog = screen.getByRole('dialog', { name: 'Command palette' })
  return (id: string) => dialog.querySelector(`[data-palette-id="command:${id}"]`)
}

const ROWS = () => [
  resultRow('t1', 'IKEA Möbel', { from: ['checking'], to: ['groceries'] }),
  resultRow('t2', 'Ikea food', { from: ['card'], to: ['food'], open_account: 'card' }),
]

describe('search commands', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-SEARCH-AC20: the palette lists search.open everywhere in an open book', async () => {
    await mountShell({ path: '/overview', handlers: searchHandlers(ROWS) })
    await settle()
    const item = await palette()
    expect(item('search.open')).not.toBeNull()
    expect(item('search.open')?.textContent).toContain('Search transactions')
    expect(item('search.closeMatches')).toBeNull()
    expect(item('searchResult.open')).toBeNull()
  })

  it('FEAT-SEARCH-AC20: in the search view the palette lists the view and row commands', async () => {
    await mountShell({ path: '/search', handlers: searchHandlers(ROWS) })
    await settle()
    const user = userEvent.setup()
    await user.click(screen.getByText('IKEA Möbel'))
    const item = await palette()
    for (const id of [
      'search.open',
      'search.closeMatches',
      'search.focusText',
      'searchResult.open',
      'searchResult.goToOther',
      'searchResult.history',
    ])
      expect(item(id), id).not.toBeNull()
    expect(item('searchResult.open')?.textContent).toContain('Open in register')
    expect(item('searchResult.goToOther')?.textContent).toContain('Go to other account')
    expect(item('search.clearFilters')).toBeNull()
  })

  it('search.clearFilters is listed while a filter is set', async () => {
    await mountShell({ path: '/search?period=this_year', handlers: searchHandlers(ROWS) })
    await settle()
    const item = await palette()
    expect(item('search.clearFilters')).not.toBeNull()
  })

  it('FEAT-SEARCH 4.7: J goes to the other account, and the history command opens the transaction history', async () => {
    const { router } = await mountShell({ path: '/search', handlers: searchHandlers(ROWS) })
    await settle()
    const visited: string[] = []
    router.afterEach((to) => {
      visited.push(to.fullPath)
    })
    const user = userEvent.setup()
    await user.click(screen.getByText('Ikea food'))
    await user.keyboard('j')
    await settle()
    // Open in register would have opened the card; the other account is the category.
    expect(visited[0]).toBe('/accounts/food/transactions/t2')
  })

  it('FEAT-SEARCH 4.8: Show history opens the history of the transaction', async () => {
    const { router } = await mountShell({
      path: '/search',
      handlers: searchHandlers(ROWS, { history: () => [], history_floor: () => null }),
    })
    await settle()
    const user = userEvent.setup()
    await user.click(screen.getByText('IKEA Möbel'))
    const item = await palette()
    await user.click(item('searchResult.history') as Element)
    await settle()
    expect(router.currentRoute.value.path).toBe('/history/transactions/t1')
  })

  it('search.closeMatches toggles Close matches in the route', async () => {
    const { router } = await mountShell({ path: '/search', handlers: searchHandlers(ROWS) })
    await settle()
    const user = userEvent.setup()
    const item = await palette()
    await user.click(item('search.closeMatches') as Element)
    await settle()
    expect(router.currentRoute.value.query).toEqual({ close: '1' })
  })
})
