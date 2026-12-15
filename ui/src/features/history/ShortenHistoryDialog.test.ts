import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { HistoryRowDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { localToday } from '@/api/queries'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { useConnectionStore } from '@/stores/connection'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { addDays, zonedMidnight } from './filters'
import { defaultShortenDate } from './shorten'
import { creation, historyHandlers, historyRow } from './testing'

async function open(rows: () => HistoryRowDto[], over: MockHandlers = {}) {
  const mounted = await mountShell({ path: '/history', handlers: historyHandlers(rows, over) })
  await settle()
  return mounted
}

async function openDialog() {
  await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
  await settle()
  await userEvent.click(screen.getByRole('menuitem', { name: 'Shorten history…' }))
  await settle()
  return screen.getByRole('dialog', { name: 'Shorten history' })
}

function pasteDate(dialog: HTMLElement, date: string) {
  const paste = new Event('paste', { bubbles: true, cancelable: true }) as Event & {
    clipboardData: { getData: () => string }
  }
  paste.clipboardData = { getData: () => date }
  ;(dialog.querySelector('[data-reka-date-field-segment="day"]') as Element).dispatchEvent(paste)
}

const countCalls = (client: { calls: { name: string; request: unknown }[] }) =>
  client.calls.filter((c) => c.name === 'history_count_before').map((c) => c.request)

describe('ShortenHistoryDialog', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    resetToasts()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restore()
  })

  it('the default date is the first day of the month one year ago', () => {
    expect(defaultShortenDate('2026-12-09')).toBe('2025-12-01')
    expect(defaultShortenDate('2028-02-29')).toBe('2027-02-01')
  })

  it('FEAT-HISTORY-AC14: the count reads "1,240 changes will be removed.", Continue opens the confirmation with Cancel focused, and Remove history runs compaction and shows the toast without Undo', async () => {
    let rows = [historyRow(3), creation(1)]
    let floor: { before: string; removed_at: string } | null = null
    const before = defaultShortenDate(localToday())
    const { client } = await open(() => rows, {
      history_count_before: () => 1240,
      history_floor: () => floor,
      compact_history: () => {
        rows = [
          historyRow(9, {
            kind: 'audit',
            command: 'compact_history',
            summary: { key: 'history.compact_history', params: { before } },
          }),
          historyRow(3),
        ]
        floor = { before, removed_at: new Date().toISOString().replace(/\.\d{3}Z$/, 'Z') }
        return { value: { backup: 'b.kuducash', removed: 1240 }, seq: 9 }
      },
    })
    const dialog = await openDialog()
    // The cutoff is the date's local midnight (FEAT-HISTORY 7.2; NFR-I18N 5.3).
    const cutoff = zonedMidnight(before)
    expect(countCalls(client).at(-1)).toEqual({ before, cutoff })
    expect(within(dialog).getByText('1,240 changes will be removed.')).toBeTruthy()
    await userEvent.click(within(dialog).getByRole('button', { name: 'Continue' }))
    await settle()
    expect(screen.queryByRole('dialog', { name: 'Shorten history' })).toBeNull()
    const confirm = screen.getByRole('alertdialog')
    expect(within(confirm).getByRole('heading').textContent).toMatch(/^Remove history before .+\?$/)
    expect(document.activeElement?.textContent).toContain('Cancel')
    await userEvent.click(within(confirm).getByRole('button', { name: 'Remove history' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'compact_history')?.request).toEqual({
      before,
      cutoff,
    })
    const toast = useToast().toasts.value.at(-1)
    expect(toast?.text).toBe('Removed 1,240 changes from the history. A backup was saved first.')
    expect(toast?.action).toBeUndefined()
    // The list and its end line are fetched again.
    const texts = screen.getAllByRole('row').map((r) => r.textContent)
    expect(texts.some((t) => t.includes('Shortened the history before'))).toBe(true)
    expect(texts.at(-1)).toMatch(/^Changes before .+ were removed on .+\.$/)
  })

  it('FEAT-HISTORY-AC15: a zero count reads "There are no changes before this date." and disables Continue', async () => {
    await open(() => [creation(1)], { history_count_before: () => 0 })
    const dialog = await openDialog()
    expect(within(dialog).getByText('There are no changes before this date.')).toBeTruthy()
    expect(
      within(dialog).getByRole<HTMLButtonElement>('button', { name: 'Continue' }).disabled,
    ).toBe(true)
  })

  it('FEAT-HISTORY-AC15: app.backup_failed shows the inline message in the history view, and no toast', async () => {
    await open(() => [historyRow(3), creation(1)], {
      history_count_before: () => 5,
      compact_history: () => {
        throw new KuduCashError('app.backup_failed')
      },
    })
    const dialog = await openDialog()
    await userEvent.click(within(dialog).getByRole('button', { name: 'Continue' }))
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Remove history' }))
    await settle()
    expect(
      screen.getByText(
        "The history wasn't shortened, because the backup couldn't be saved. Check that there's enough free space, then try again.",
      ),
    ).toBeTruthy()
    expect(useToast().toasts.value).toHaveLength(0)
  })

  it('a date after today is refused by the field', async () => {
    const { client } = await open(() => [creation(1)], { history_count_before: () => 3 })
    const dialog = await openDialog()
    const asked = countCalls(client).length
    pasteDate(dialog, addDays(localToday(), 1))
    await settle()
    expect(within(dialog).getByText('Choose today or an earlier date.')).toBeTruthy()
    expect(
      within(dialog).getByRole<HTMLButtonElement>('button', { name: 'Continue' }).disabled,
    ).toBe(true)
    expect(countCalls(client)).toHaveLength(asked)
  })

  it('unavailable while the connection is lost', async () => {
    await open(() => [creation(1)], { history_count_before: () => 3 })
    useConnectionStore().online = false
    await userEvent.click(screen.getByRole('button', { name: 'More actions' }))
    await settle()
    const item = screen.getByRole('menuitem', { name: 'Shorten history…' })
    expect(item.getAttribute('aria-disabled') ?? item.getAttribute('data-disabled')).not.toBeNull()
  })
})
