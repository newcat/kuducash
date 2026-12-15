import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import type { MatchDetailsDto, MatchOptionDto } from '@/api/generated/types'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import { aLine, fakeStatement, statementHandlers, type FakeLine } from './testing'

let restore: () => void = () => undefined
beforeEach(() => {
  localStorage.clear()
  restore = stubLayout()
})
afterEach(() => {
  cleanup()
  restore()
})

const option = (split: string, over: Partial<MatchOptionDto> = {}): MatchOptionDto => ({
  comparison: {
    split,
    score: { matching: 2, available: 4 },
    verdicts: ['matches', 'does_not_match', 'matches', 'does_not_match'],
    days_apart: -2,
    shared: { in_file: { start: 0, end: 4 }, in_book: { start: 0, end: 4 } },
  },
  date: '2026-11-05',
  description: 'REWE Markt',
  category: { kind: 'account', account: 'groceries' },
  number: '1044',
  amount: '-42.50',
  ...over,
})

function matchLine(over: Partial<FakeLine> = {}, others: MatchOptionDto[] = []): FakeLine {
  const match: MatchDetailsDto = { line: 0, chosen: 'sp1', options: [option('sp1'), ...others] }
  return aLine({
    id: 0,
    description: 'REWE SAGT DANKE 4711',
    number: '1043',
    date: '2026-11-03',
    amount: '-42.50',
    status: 'match',
    base: 'match',
    choice: 'keep_mine',
    score: { matching: 2, available: 4 },
    match,
    ...over,
  })
}

async function review(lines: FakeLine[]) {
  const fake = fakeStatement(lines)
  const m = await mountShell({
    mode: 'desktop',
    path: '/accounts/checking/import',
    handlers: openBookHandlers(
      statementHandlers({
        statement_open: () => ({ kind: 'review', summary: fake.summary(), csv: null }),
        ...fake.handlers,
      }),
    ),
    platform: { chooseStatementFile: () => Promise.resolve('/home/me/k.xml') },
  })
  await settle()
  await userEvent.click(screen.getByRole('button', { name: 'Choose file…' }))
  await settle()
  return { ...m, fake }
}
const badge = () => screen.getByRole('button', { name: '2 of 4 criteria match' })
const choices = (m: Awaited<ReturnType<typeof review>>) =>
  m.client.calls.filter((c) => c.name === 'statement_set_choice').map((c) => c.request)

describe('the match popover', () => {
  it('FEAT-IMPORT-BANK-AC15: the popover lists the transaction, each criterion and the shared word', async () => {
    await review([matchLine()])
    expect(badge().textContent).toContain('2 of 4')
    badge().focus()
    await userEvent.keyboard(' ')
    await settle()
    const pop = await screen.findByRole('dialog')
    const text = pop.textContent
    expect(text).toContain('Nov 5, 2026 · REWE Markt · Groceries')
    expect(text).toContain('Same amount: −€42.50')
    expect(text).toContain('2 days apart: Nov 3, 2026 in the file, Nov 5, 2026 in KuduCash')
    expect(text).toContain('1043 in the file, 1044 in KuduCash')
    expect(text).toContain("'REWE SAGT DANKE 4711' in the file, 'REWE Markt' in KuduCash")
    expect(pop.querySelectorAll('mark')).toHaveLength(2)
    expect([...pop.querySelectorAll('mark')].map((m) => m.textContent)).toEqual(['REWE', 'REWE'])
    // Each criterion has an icon and a word.
    const items = within(pop).getAllByRole('listitem').slice(0, 4)
    expect(
      items.map((i) => /matches|doesn't match|not available/.exec(i.textContent)?.[0]),
    ).toEqual(['matches', "doesn't match", 'matches', "doesn't match"])
    expect(items.every((i) => i.querySelector('svg') !== null)).toBe(true)
  })

  it('FEAT-IMPORT-BANK-AC17: another possible match can be chosen', async () => {
    const m = await review([matchLine({}, [option('sp2', { description: 'REWE City' })])])
    badge().focus()
    await userEvent.keyboard(' ')
    await settle()
    const pop = await screen.findByRole('dialog')
    expect(within(pop).getByText('Other possible matches (1)')).toBeTruthy()
    await userEvent.click(within(pop).getByRole('button', { name: /REWE City/ }))
    await settle()
    expect(choices(m)).toEqual([{ source: 's1', line: 0, choice: 'keep_mine', split: 'sp2' }])
  })

  it('FEAT-IMPORT-BANK-AC20: a reconciled match offers Keep mine and Not a match only', async () => {
    await review([matchLine({ reconciled_match: true })])
    badge().focus()
    await userEvent.keyboard(' ')
    await settle()
    const pop = await screen.findByRole('dialog')
    expect(within(pop).getByRole('button', { name: 'Keep mine' })).toBeTruthy()
    expect(within(pop).getByRole('button', { name: 'Not a match' })).toBeTruthy()
    expect(within(pop).queryByRole('button', { name: "Use the bank's" })).toBeNull()
  })

  it('escape_returns_focus_to_badge (FEAT-IMPORT-BANK-AC30)', async () => {
    await review([matchLine()])
    badge().focus()
    await userEvent.keyboard(' ')
    await screen.findByRole('dialog')
    await userEvent.keyboard('{Escape}')
    await settle()
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(document.activeElement).toBe(badge())
  })

  it('keys_1_2_3_choose (FEAT-IMPORT-BANK-AC16)', async () => {
    const m = await review([matchLine()])
    const row = within(screen.getByRole('grid', { name: 'Statement lines' }))
      .getAllByRole('row')
      .find((r) => r.textContent.includes('REWE SAGT'))!
    await userEvent.click(within(row).getAllByRole('gridcell')[1]!)
    await userEvent.keyboard('2')
    await settle()
    await userEvent.keyboard('1')
    await settle()
    await userEvent.keyboard('3')
    await settle()
    expect(choices(m).map((c) => (c as { choice: string }).choice)).toEqual([
      'use_bank',
      'keep_mine',
      'not_a_match',
    ])
    // Not a match turned the line into a New line: the badge is gone.
    expect(screen.queryByRole('button', { name: /criteria match/ })).toBeNull()
  })
})
