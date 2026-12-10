import { cleanup, fireEvent, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { OcashError } from '@/api/errors'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import { anInfo, review, statementHandlers } from './testing'

const PATH = '/home/me/Kontoauszug.xml'

let restore: () => void = () => undefined
beforeEach(() => {
  localStorage.clear()
  restore = stubLayout()
})
afterEach(() => {
  vi.useRealTimers()
  cleanup()
  restore()
})

/** The import view of `account` in a desktop window whose dialog returns PATH. */
async function desktop(
  over: Parameters<typeof statementHandlers>[0] = {},
  account = 'checking',
  extra: Parameters<typeof openBookHandlers>[0] = {},
) {
  const m = await mountShell({
    mode: 'desktop',
    path: `/accounts/${account}/import`,
    handlers: openBookHandlers({ ...statementHandlers(over), ...extra }),
    platform: { chooseStatementFile: () => Promise.resolve(PATH) },
  })
  await settle()
  return m
}

const choose = async () => {
  await userEvent.click(screen.getByRole('button', { name: 'Choose file…' }))
  await settle()
}
const fail = (code: string) => () => {
  throw new OcashError(code)
}

describe('the statement import view', () => {
  it('FEAT-IMPORT-BANK-AC1: web shows an upload field, desktop a Choose file button', async () => {
    const web = await mountShell({
      path: '/accounts/checking/import',
      handlers: openBookHandlers(statementHandlers()),
    })
    await settle()
    expect(screen.getByLabelText('Statement file')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Choose file…' })).toBeNull()
    web.unmount()
    cleanup()
    await desktop()
    expect(screen.getByRole('button', { name: 'Choose file…' })).toBeTruthy()
    expect(screen.queryByLabelText('Statement file')).toBeNull()
  })

  it('FEAT-IMPORT-BANK-AC3: a file that is not a statement says what to choose, with no review', async () => {
    await desktop({ statement_source_from_path: fail('import.not_a_statement') })
    await choose()
    expect(
      screen.getByText(/ocash can't read this file\. Choose an OFX, QFX or CAMT\.053/),
    ).toBeTruthy()
    expect(screen.queryByText(/Ready to import/)).toBeNull()
  })

  it('FEAT-IMPORT-BANK-AC3: an unreadable statement says it may be damaged', async () => {
    await desktop({ statement_open: fail('import.unreadable') })
    await choose()
    expect(screen.getByText("This statement couldn't be read. It may be damaged.")).toBeTruthy()
    expect(screen.queryByText(/Ready to import/)).toBeNull()
    // Choose another file goes back to the choice.
    await userEvent.click(screen.getByRole('button', { name: 'Choose another file' }))
    expect(screen.getByRole('button', { name: 'Choose file…' })).toBeTruthy()
  })

  it('a file that is too large says to choose a smaller statement', async () => {
    await desktop({ statement_open: fail('import.too_large') })
    await choose()
    expect(screen.getByText(/too large to import\. Choose a smaller statement/)).toBeTruthy()
  })

  it('a readable statement opens its review for the target account', async () => {
    const m = await desktop({ statement_open: () => review({ ready: 3 }) })
    await choose()
    expect(screen.getByText('Ready to import: 3')).toBeTruthy()
    const open = m.client.calls.find((c) => c.name === 'statement_open')
    expect(open?.request).toMatchObject({
      source: 's1',
      account: 'checking',
      statement: null,
      keep_account: false,
    })
  })

  it('FEAT-IMPORT-BANK-AC9: the wrong currency message names both currencies and offers another account', async () => {
    await desktop({
      statement_open: () => ({ kind: 'wrong_currency', statement: 'USD', account: 'EUR' }),
    })
    await choose()
    expect(
      screen.getByText(
        'This statement is in USD, but Checking is in EUR. Choose an account in USD.',
      ),
    ).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Choose another account' }))
    await settle()
    // No account in the book is in USD, so the dialog says so instead of listing any.
    expect(document.querySelector('[role="dialog"]')?.textContent).toContain('Import a statement')
  })

  it('FEAT-IMPORT-BANK-AC10: the picker lists identifier, currency, dates and lines; picking reads that statement', async () => {
    const calls: unknown[] = []
    const m = await desktop({
      statement_open: (r) => {
        calls.push(r)
        return r.statement === null
          ? {
              kind: 'choose',
              statements: [
                anInfo(),
                anInfo({ index: 1, account_ref: 'DE02120300000000202051', lines: 1 }),
              ],
            }
          : review()
      },
    })
    await choose()
    const list = screen.getByRole('list', { name: 'Statements in this file' })
    const items = within(list).getAllByRole('listitem')
    expect(items).toHaveLength(2)
    expect(items[0]?.textContent).toContain('DE89370400440532013000')
    expect(items[0]?.textContent).toContain('EUR')
    expect(items[0]?.textContent).toContain('12 lines')
    expect(items[1]?.textContent).toContain('1 line')
    await userEvent.click(within(items[1]!).getByRole('button', { name: 'Choose' }))
    await settle()
    expect(calls[1]).toMatchObject({ source: 's1', statement: 1 })
    expect(m.client.calls.some((c) => c.name === 'discard_statement_source')).toBe(false)
  })

  it('FEAT-IMPORT-BANK-AC11: a remembered account is proposed with Use and Keep', async () => {
    const calls: { account: string; keep_account: boolean }[] = []
    await desktop(
      {
        statement_open: (r) => {
          calls.push({ account: r.account, keep_account: r.keep_account })
          return calls.length === 1 ? { kind: 'propose_account', account: 'checking' } : review()
        },
      },
      'savings',
    )
    await choose()
    expect(screen.getByText('This statement is for Checking.')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Use Checking' })).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Keep Savings' }))
    await settle()
    expect(calls[1]).toEqual({ account: 'savings', keep_account: true })
  })

  it('FEAT-IMPORT-BANK-AC11: Use switches the target to the proposed account', async () => {
    const calls: { account: string; keep_account: boolean }[] = []
    await desktop(
      {
        statement_open: (r) => {
          calls.push({ account: r.account, keep_account: r.keep_account })
          return calls.length === 1 ? { kind: 'propose_account', account: 'checking' } : review()
        },
      },
      'savings',
    )
    await choose()
    await userEvent.click(screen.getByRole('button', { name: 'Use Checking' }))
    await settle()
    expect(calls[1]).toEqual({ account: 'checking', keep_account: false })
  })

  it('an empty statement and one that is all imported say so', async () => {
    await desktop({ statement_open: () => review({ lines: 0, new: 0, matches: 0 }) })
    await choose()
    expect(screen.getByText('This statement has no transactions.')).toBeTruthy()
    cleanup()
    await desktop({
      statement_open: () => review({ lines: 4, new: 0, matches: 0, already_imported: 4 }),
    })
    await choose()
    expect(screen.getByText('Everything in this statement is already in Checking.')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Choose another file' })).toBeTruthy()
  })

  it('progress_after_300ms_with_cancel', async () => {
    let finish: (v: ReturnType<typeof review>) => void = () => undefined
    const m = await desktop({
      statement_open: () =>
        new Promise((resolve) => {
          finish = resolve
        }),
    })
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
    await fireEvent.click(screen.getByRole('button', { name: 'Choose file…' }))
    await vi.advanceTimersByTimeAsync(0)
    expect(screen.queryByRole('progressbar')).toBeNull()
    await vi.advanceTimersByTimeAsync(299)
    expect(screen.queryByRole('progressbar')).toBeNull()
    await vi.advanceTimersByTimeAsync(2)
    expect(screen.getByRole('progressbar')).toBeTruthy()
    expect(screen.getByText('Reading the statement')).toBeTruthy()
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(m.client.calls.some((c) => c.name === 'cancel_statement')).toBe(true)
    finish(review({ ready: 1 }))
    await vi.advanceTimersByTimeAsync(0)
  })

  it('leaving the view discards the statement source', async () => {
    const m = await desktop()
    await choose()
    expect(screen.getByText(/Ready to import/)).toBeTruthy()
    await m.router.push('/overview')
    await settle()
    expect(
      m.client.calls.filter((c) => c.name === 'discard_statement_source').map((c) => c.request),
    ).toEqual([{ source: 's1' }])
  })

  it('a dropped file in the query is read right away', async () => {
    const direct = await mountShell({
      mode: 'desktop',
      path: '/accounts/checking/import?source=s9',
      handlers: openBookHandlers(statementHandlers({ statement_open: () => review({ ready: 2 }) })),
    })
    await settle()
    expect(screen.getByText('Ready to import: 2')).toBeTruthy()
    expect(direct.client.calls.find((c) => c.name === 'statement_open')?.request).toMatchObject({
      source: 's9',
    })
  })
})
