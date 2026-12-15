import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { MockHandlers } from '@/api/mock'
import type { ImportCheckDto, ProblemDto } from '@/api/generated/types'
import { resetToasts } from '@/design-system/components/toast'
import type { Platform } from '@/platform/platform'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { AC19_PROBLEMS, aCheck, aProblem, aReport, blockedCheck } from './testing'

/** A desktop window on the import flow; `check` answers `import_check`. */
async function flow(
  opts: {
    check?: () => ImportCheckDto
    problems?: readonly ProblemDto[]
    handlers?: MockHandlers
    platform?: Partial<Platform>
    path?: string
  } = {},
) {
  const problems = opts.problems ?? []
  const saved: { name: string; contents: string }[] = []
  const m = await mountShell({
    mode: 'desktop',
    path: opts.path ?? '/start/import?source=s1',
    handlers: {
      book_overview: () => {
        throw new KuduCashError('session.missing')
      },
      book_files_exist: (r) => ({ exists: r.paths.map(() => true) }),
      import_check: () => (opts.check ?? (() => aCheck()))(),
      import_progress: () => ({ phase: 'checking', done: 1, total: 2 }),
      discard_import_source: () => ({}),
      import_items: (r) => ({
        total: problems.length,
        items: problems
          .slice(r.offset, r.offset + r.limit)
          .map((problem) => ({ type: 'problem' as const, problem })),
      }),
      ...opts.handlers,
    },
    platform: {
      saveTextFile: (name, contents) => {
        saved.push({ name, contents })
        return Promise.resolve(true)
      },
      ...opts.platform,
    },
  })
  await settle()
  return { ...m, saved }
}

const text = (s: string) => s.replaceAll(' ', ' ')

describe('import steps 1 and 2', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    resetToasts()
    restore()
  })

  it('FEAT-IMPORT-GNUCASH-AC3: not a GnuCash book and unreadable messages; nothing is created', async () => {
    let path = '/home/anna/Old.kuducash'
    const { client } = await flow({
      path: '/start/import',
      platform: { chooseImportFile: () => Promise.resolve(path) },
      handlers: {
        import_source_from_path: (r) => {
          if (r.path.endsWith('.kuducash')) throw new KuduCashError('import.not_a_gnucash_book')
          return { source: 's2', file_name: 'Broken.gnucash', format: 'gnucash_xml' }
        },
        import_check: () => {
          throw new KuduCashError('import.unreadable')
        },
      },
    })
    await userEvent.click(screen.getByRole('button', { name: 'Choose file…' }))
    await settle()
    expect(
      screen.getByText("This isn't a GnuCash book. Choose a file saved by GnuCash."),
    ).toBeTruthy()
    path = '/home/anna/Broken.gnucash'
    await userEvent.click(screen.getByRole('button', { name: 'Choose file…' }))
    await settle()
    expect(screen.getByText("This GnuCash file couldn't be read. It may be damaged.")).toBeTruthy()
    expect(screen.getByText('Step 1 of 4: Choose file')).toBeTruthy()
    expect(client.calls.some((c) => c.name === 'import_gnucash')).toBe(false)
    // The unusable source was dropped.
    expect(client.calls.find((c) => c.name === 'discard_import_source')?.request).toEqual({
      source: 's2',
    })
  })

  it('FEAT-IMPORT-GNUCASH-AC4: ready shows file name, date range and counts in the locale', async () => {
    const report = aReport({
      counts: {
        accounts: 60,
        categories: 27,
        transactions: 12412,
        prices: 3210,
        securities: 4,
        first_date: '1998-03-01',
        last_date: '2026-11-30',
      },
    })
    await flow({ check: () => aCheck({ report }) })
    expect(screen.getByText('Step 2 of 4: Check')).toBeTruthy()
    expect(screen.getByText('Household.gnucash')).toBeTruthy()
    expect(screen.getByText('Transactions from Mar 1, 1998 to Nov 30, 2026')).toBeTruthy()
    for (const n of ['60', '27', '12,412', '3,210', '4']) expect(screen.getByText(n)).toBeTruthy()
    expect(screen.queryByText(/may still have this book open/)).toBeNull()
  })

  it('FEAT-IMPORT-GNUCASH-AC18: the unsupported currencies message blocks the import', async () => {
    const problems = [
      aProblem({
        kind: 'unsupported_currencies',
        item: { type: 'book' },
        codes: ['DEM'],
        account: null,
        off: null,
      }),
    ]
    await flow({ check: () => blockedCheck(problems), problems })
    expect(screen.getByText("This book can't be imported yet. Nothing was changed.")).toBeTruthy()
    expect(
      screen.getByText("This book uses currencies KuduCash doesn't support yet: DEM."),
    ).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Continue' })).toBeNull()
  })

  it('FEAT-IMPORT-GNUCASH-AC19: blocked lists six problems grouped by kind, first "off by 0.50 EUR"; Save list contains all six', async () => {
    const { saved } = await flow({
      check: () => blockedCheck(AC19_PROBLEMS),
      problems: AC19_PROBLEMS,
    })
    const counts = screen.getByRole('list', { name: 'Problems by kind' })
    expect(within(counts).getAllByRole('listitem')).toHaveLength(5)
    expect(within(counts).getByText("Transactions that don't balance")).toBeTruthy()
    const rows = screen
      .getByRole('region', { name: 'Problems by kind' })
      .querySelectorAll('li:not(.items__row--heading)')
    expect(text(rows[0]?.textContent ?? '')).toContain('off by EUR 0.50')
    const save = screen.getByRole('button', { name: 'Save list…' })
    // The plaintext notice describes the button (section 13.3).
    const note = document.getElementById(save.getAttribute('aria-describedby') ?? '')
    expect(note?.textContent).toBe(
      "The saved list contains names and descriptions from your book and isn't protected.",
    )
    await userEvent.click(save)
    await settle()
    expect(saved).toHaveLength(1)
    expect(saved[0]?.name).toBe('Household-problems.txt')
    expect(saved[0]?.contents.split('\n').filter((l) => l.startsWith('- '))).toHaveLength(6)
  })

  it('FEAT-IMPORT-GNUCASH-AC23: the may-be-open warning allows Continue', async () => {
    await flow({ check: () => aCheck({ report: aReport({ may_be_open: true }) }) })
    expect(
      screen.getByText(
        "GnuCash may still have this book open. Changes not yet saved in GnuCash won't be imported.",
      ),
    ).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    expect(screen.getByText('Step 3 of 4: Your book')).toBeTruthy()
  })

  it('FEAT-IMPORT-GNUCASH-AC30: 5,000 problems show counts per kind and a virtualised list; Save list has 5,000 lines', async () => {
    const problems = Array.from({ length: 5000 }, (_, i) =>
      aProblem({
        kind: i % 2 === 0 ? 'unbalanced' : 'inexact',
        item: { type: 'transaction', date: '2010-01-01', description: `Item ${String(i)}` },
      }),
    )
    const { saved } = await flow({ check: () => blockedCheck(problems), problems })
    const counts = screen.getByRole('list', { name: 'Problems by kind' })
    expect(within(counts).getAllByText('2,500')).toHaveLength(2)
    const region = screen.getByRole('region', { name: 'Problems by kind' })
    expect(region.querySelectorAll('li').length).toBeLessThanOrEqual(100)
    await userEvent.click(screen.getByRole('button', { name: 'Save list…' }))
    await settle()
    expect(saved[0]?.contents.split('\n').filter((l) => l.startsWith('- '))).toHaveLength(5000)
  })

  it('Esc leaves the flow and discards the source', async () => {
    const { client, router } = await flow()
    screen.getByRole('button', { name: 'Continue' }).focus()
    await userEvent.keyboard('{Escape}')
    await settle()
    expect(router.currentRoute.value.path).toBe('/start')
    expect(client.calls.find((c) => c.name === 'discard_import_source')?.request).toEqual({
      source: 's1',
    })
  })
})
