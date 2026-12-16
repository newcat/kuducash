import { cleanup, fireEvent, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { HistoryRowDto, HistoryQueryDto } from '@/api/generated/types'
import { localToday } from '@/api/queries'
import { useConnectionStore } from '@/stores/connection'
import { PREFS_KEY } from '@/stores/prefs'
import { setClock } from '@/test/dom'
import { failWith, mountShell, settle, stubLayout } from '@/test/shell'
import { addDays } from './filters'
import { useShortenHistory } from './shorten'
import { ago, creation, historyHandlers, historyRow } from './testing'

const grid = () => screen.getByRole('grid')
const rowTexts = () =>
  within(grid())
    .getAllByRole('row')
    .slice(1)
    .map((r) => r.textContent.replace(/\s+/g, ' ').trim())
const historyCalls = (client: { calls: { name: string; request: unknown }[] }) =>
  client.calls.filter((c) => c.name === 'history').map((c) => c.request as HistoryQueryDto)

const BASIC = (): HistoryRowDto[] => [
  historyRow(3, {
    recorded_at: ago(5),
    command: 'update_transaction',
    summary: { key: 'history.update_transaction', params: { description: 'REWE Markt' } },
  }),
  historyRow(2, {
    recorded_at: ago(6),
    summary: { key: 'history.create_transaction', params: { description: 'REWE Markt' } },
  }),
  creation(1),
]

async function open(path: string, rows: () => HistoryRowDto[], over = {}) {
  const mounted = await mountShell({ path, handlers: historyHandlers(rows, over) })
  await settle()
  return mounted
}

describe('BookHistoryView', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    // The rows are minutes or days before now: at noon, "5 minutes ago" is today whenever the
    // tests run (just after midnight it was yesterday).
    setClock(new Date(2026, 11, 16, 12, 0, 0))
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
    vi.useRealTimers()
  })

  it('FEAT-HISTORY-AC1: rows under Today, newest first; the last row is the creation', async () => {
    const rows = () => [...BASIC().slice(0, 2), { ...creation(1), recorded_at: ago(60 * 24 * 3) }]
    await open('/history', rows)
    expect(screen.getByRole('heading', { level: 1 }).textContent).toBe('History')
    const texts = rowTexts()
    expect(texts[0]).toBe('Today')
    expect(texts[1]).toContain("Changed transaction 'REWE Markt'")
    expect(texts[1]).toContain('5 minutes ago')
    expect(texts[2]).toContain("Added transaction 'REWE Markt'")
    expect(texts.at(-1)).toContain("Created the book 'Household'")
  })

  it('FEAT-HISTORY-AC4: an undone entry shows the Undone badge', async () => {
    const rows = () => [
      historyRow(3, {
        kind: 'undo',
        command: 'undo',
        target: 2,
        summary: {
          key: 'history.undo',
          params: { description: 'REWE Markt', target_key: 'history.delete_transaction' },
        },
      }),
      historyRow(2, {
        command: 'delete_transaction',
        undone: true,
        summary: { key: 'history.delete_transaction', params: { description: 'REWE Markt' } },
      }),
      creation(1),
    ]
    await open('/history', rows)
    const texts = rowTexts()
    expect(texts[1]).toContain("Undid: Deleted transaction 'REWE Markt'")
    expect(texts[1]).not.toContain('Undone')
    expect(texts[2]).toContain('Undone')
  })

  it('FEAT-HISTORY-AC5: setting the period and type writes the URL, and a reload shows the same filters', async () => {
    const { router, client } = await open('/history', BASIC)
    const user = userEvent.setup()
    await user.click(screen.getByRole('combobox', { name: 'Period' }))
    await user.click(await screen.findByRole('option', { name: 'Last 7 days' }))
    await user.click(screen.getByRole('combobox', { name: 'Type' }))
    await user.click(await screen.findByRole('option', { name: 'Accounts and categories' }))
    await settle()
    const today = localToday()
    expect(router.currentRoute.value.query).toEqual({
      from: addDays(today, -6),
      to: today,
      type: 'accounts',
    })
    const last = historyCalls(client).at(-1)
    expect(last?.filter.entity_type).toBe('accounts')
    expect(last?.filter.from).not.toBeNull()
    expect(last?.limit).toBe(100)

    const url = router.currentRoute.value.fullPath
    cleanup()
    const reloaded = await open(url, BASIC)
    expect(screen.getByRole('combobox', { name: 'Period' }).textContent).toContain('Last 7 days')
    expect(screen.getByRole('combobox', { name: 'Type' }).textContent).toContain(
      'Accounts and categories',
    )
    expect(historyCalls(reloaded.client)[0]?.filter.entity_type).toBe('accounts')
  })

  it('FEAT-HISTORY-AC6: the Account filter sends account', async () => {
    const { client, router } = await open('/history', BASIC)
    const user = userEvent.setup()
    await user.click(screen.getByRole('combobox', { name: 'Account or category' }))
    await user.click(await screen.findByRole('option', { name: 'Checking' }))
    await settle()
    expect(router.currentRoute.value.query).toEqual({ account: 'checking' })
    expect(historyCalls(client).at(-1)?.filter.account).toBe('checking')
  })

  it('FEAT-HISTORY-AC7: no matches shows the empty state with Clear filters, which restores the list', async () => {
    const rows = (): HistoryRowDto[] => BASIC()
    const { router } = await open('/history?type=prices', rows, {
      history: (r: HistoryQueryDto) => (r.filter.entity_type === 'prices' ? [] : rows()),
    })
    expect(screen.getByText('No changes match these filters.')).toBeTruthy()
    const clear = screen.getAllByRole('button', { name: 'Clear filters' })
    await userEvent.click(clear.at(-1) as HTMLElement)
    await settle()
    expect(router.currentRoute.value.query).toEqual({})
    expect(rowTexts().at(-1)).toContain("Created the book 'Household'")
  })

  it("FEAT-HISTORY-AC12: an audit row shows Can't be undone", async () => {
    const rows = () => [
      historyRow(2, {
        kind: 'audit',
        command: 'change_passphrase',
        summary: { key: 'history.change_passphrase', params: {} },
      }),
      creation(1),
    ]
    await open('/history', rows)
    expect(rowTexts()[1]).toContain("Can't be undone")
  })

  it('FEAT-HISTORY-AC13: with reconciled_since the chip names the account and the statement date; removing it keeps the account filter', async () => {
    const { client, router } = await open('/history?account=checking&reconciled_since=2', BASIC, {
      last_reconciliation: () => ({ since: 2, statement_date: '2026-11-30', shortened: false }),
    })
    const chip = screen.getByText(
      'Reconciled transactions in Checking changed since your last reconciliation on Nov 30, 2026',
    )
    expect(historyCalls(client)[0]?.filter).toMatchObject({
      account: 'checking',
      reconciled_since: 2,
    })
    await userEvent.click(within(chip.closest('.history-chip') as HTMLElement).getByRole('button'))
    await settle()
    expect(router.currentRoute.value.query).toEqual({ account: 'checking' })
  })

  it('the chip adds (older changes were removed) when shortened', async () => {
    await open('/history?account=checking&reconciled_since=2', BASIC, {
      last_reconciliation: () => ({ since: 2, statement_date: '2026-11-30', shortened: true }),
    })
    expect(
      screen.getByText(
        'Reconciled transactions in Checking changed since your last reconciliation on Nov 30, 2026 (older changes were removed)',
      ),
    ).toBeTruthy()
  })

  it('FEAT-HISTORY-AC14: the end row names the floor', async () => {
    const rows = () => [
      historyRow(5, {
        kind: 'audit',
        command: 'compact_history',
        summary: { key: 'history.compact_history', params: { before: '2025-12-01' } },
      }),
    ]
    await open('/history', rows, {
      history_floor: () => ({ before: '2025-12-01', removed_at: '2026-12-09T10:00:00Z' }),
    })
    expect(rowTexts().at(-1)).toBe('Changes before Dec 1, 2025 were removed on Dec 9, 2026.')
  })

  it("FEAT-HISTORY-AC17: on focus with newer entries, the line '1 newer change. Show them.' appears, the rows don't move, and activating it shows the entry on top", async () => {
    let all = BASIC()
    await open('/history', () => all)
    const before = rowTexts()
    all = [
      historyRow(4, {
        recorded_at: ago(1),
        summary: { key: 'history.create_transaction', params: { description: 'From tab 2' } },
      }),
      ...all,
    ]
    window.dispatchEvent(new Event('focus'))
    await settle()
    expect(screen.getByText('1 newer change.')).toBeTruthy()
    expect(rowTexts()).toEqual(before)
    await userEvent.click(screen.getByRole('button', { name: 'Show them' }))
    await settle()
    expect(rowTexts()[1]).toContain("Added transaction 'From tab 2'")
    expect(screen.queryByText('1 newer change.')).toBeNull()
  })

  it('a shortening in another tab shows its end row after Show them', async () => {
    let all = BASIC()
    let floor: { before: string; removed_at: string } | null = null
    await open('/history', () => all, { history_floor: () => floor })
    // Tab 2 shortened the history: the oldest entry is gone, and an audit entry is newer.
    all = [
      historyRow(4, {
        recorded_at: ago(1),
        summary: { key: 'history.compact_history', params: { before: '2025-12-01' } },
      }),
      ...all.slice(0, -1),
    ]
    floor = { before: '2025-12-01', removed_at: '2026-12-09T10:00:00Z' }
    window.dispatchEvent(new Event('focus'))
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Show them' }))
    await settle()
    expect(rowTexts().at(-1)).toBe('Changes before Dec 1, 2025 were removed on Dec 9, 2026.')
  })

  it('loads the next page when scrolled to the sentinel, with each request ≤ 100', async () => {
    const all = [
      ...Array.from({ length: 150 }, (_, i) => historyRow(151 - i, { recorded_at: ago(90) })),
      creation(1),
    ]
    restore()
    restore = stubLayout(100_000)
    const { client } = await open('/history', () => all)
    await settle()
    const calls = historyCalls(client)
    expect(calls.length).toBeGreaterThanOrEqual(2)
    expect(calls.every((c) => c.limit <= 100)).toBe(true)
    expect(calls[1]?.before_seq).toBe(52)
    // The second page was short: the list is complete, and nothing more is asked for.
    expect(calls).toHaveLength(2)
  })

  it('a failed query shows Try again', async () => {
    let fail = true
    await open('/history', BASIC, {
      history: () => {
        if (fail) failWith('storage.io')()
        return BASIC()
      },
    })
    expect(
      screen.getByText("The history couldn't be loaded. Check the connection and try again."),
    ).toBeTruthy()
    fail = false
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await settle()
    expect(rowTexts().at(-1)).toContain("Created the book 'Household'")
  })

  it('FEAT-HISTORY-AC20: arrow keys and Enter open the entry, and Back restores the selection', async () => {
    const { router } = await open('/history', BASIC)
    grid().focus()
    await userEvent.keyboard('{ArrowDown}{ArrowDown}')
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(router.currentRoute.value.path).toBe('/history/entries/2')
    router.back()
    await settle()
    expect(router.currentRoute.value.path).toBe('/history')
    const selected = within(grid())
      .getAllByRole('row')
      .find((r) => r.getAttribute('aria-selected') === 'true')
    expect(selected?.textContent).toContain("Added transaction 'REWE Markt'")
  })

  it('FEAT-HISTORY-AC18: no seq or command in plain mode', async () => {
    await open('/history', BASIC)
    expect(rowTexts().join(' ')).not.toMatch(/#\d|create_transaction/)
    cleanup()
    localStorage.setItem(PREFS_KEY, JSON.stringify({ expert: true }))
    await open('/history', BASIC)
    expect(rowTexts()[2]).toContain('#2 · create_transaction · Desktop app')
  })

  it('Enter on a day heading does nothing', async () => {
    const { router } = await open('/history', BASIC)
    grid().focus()
    await fireEvent.keyDown(grid(), { key: 'Enter' })
    await settle()
    expect(router.currentRoute.value.path).toBe('/history')
  })

  it('Shorten history… is unavailable while the connection is lost', async () => {
    await open('/history', () => [creation(1)])
    useConnectionStore().online = false
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await settle()
    const item = screen.getByRole('menuitem', { name: 'Shorten history…' })
    expect(item.getAttribute('aria-disabled') ?? item.getAttribute('data-disabled')).not.toBeNull()
  })

  it('FEAT-HISTORY-AC15: a failed shortening shows its message inline in the view', async () => {
    await open('/history', () => [creation(1)])
    useShortenHistory().error =
      "The history wasn't shortened, because the backup couldn't be saved."
    await settle()
    expect(
      screen.getByText("The history wasn't shortened, because the backup couldn't be saved."),
    ).toBeTruthy()
  })
})
