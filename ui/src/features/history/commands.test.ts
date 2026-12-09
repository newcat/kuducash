import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { entry } from '@/features/register/testing'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import { creation, historyHandlers } from './testing'

async function palette() {
  await userEvent.keyboard('{Control>}k{/Control}')
  await settle()
  const dialog = screen.getByRole('dialog', { name: 'Command palette' })
  return (id: string) => dialog.querySelector(`[data-palette-id="command:${id}"]`)
}

describe('history commands', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('FEAT-HISTORY-AC20: the palette lists history.open, account.history, transaction.history and history.compact where they apply', async () => {
    const row = entry('t1')
    await mountShell({
      path: '/accounts/checking/transactions/t1',
      handlers: historyHandlers(() => [creation(1)], {
        register_page: (r) => ({
          total: 1,
          matched: 1,
          offset: r.offset,
          rows: r.offset === 0 ? [row] : [],
        }),
        register_position_of: () => 0,
      }),
    })
    await settle()
    const item = await palette()
    for (const id of ['history.open', 'account.history', 'transaction.history', 'history.compact'])
      expect(item(id), id).not.toBeNull()
    expect(item('history.open')?.textContent).toContain('Show book history')
    expect(item('history.open')?.textContent).toContain('G then H')
    expect(item('history.clearFilters')).toBeNull()
  })

  it('history.clearFilters is listed in the book-wide history while a filter is set', async () => {
    const { router } = await mountShell({
      path: '/history?type=book',
      handlers: historyHandlers(() => [creation(1)]),
    })
    await settle()
    const item = await palette()
    expect(item('history.clearFilters')).not.toBeNull()
    await userEvent.click(item('history.clearFilters') as HTMLElement)
    await settle()
    expect(router.currentRoute.value.fullPath).toBe('/history')
  })

  it('G then H opens /history', async () => {
    const { router } = await mountShell({
      path: '/overview',
      handlers: historyHandlers(() => [creation(1)]),
    })
    ;(document.activeElement as HTMLElement | null)?.blur()
    await userEvent.keyboard('gh')
    await settle()
    expect(router.currentRoute.value.path).toBe('/history')
  })

  it('history.compact from another view opens the history with the shorten dialog', async () => {
    const { router } = await mountShell({
      path: '/overview',
      handlers: openBookHandlers({
        ...historyHandlers(() => [creation(1)]),
        history_count_before: () => 0,
      }),
    })
    await settle()
    const item = await palette()
    await userEvent.click(item('history.compact') as HTMLElement)
    await settle()
    expect(router.currentRoute.value.path).toBe('/history')
    expect(screen.getByRole('dialog', { name: 'Shorten history' })).toBeTruthy()
  })
})
