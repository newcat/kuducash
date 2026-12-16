// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { HistoryRowDto } from '@/api/generated/types'
import { createKuduCashI18n } from '@/i18n'
import type { FormatContext, Translate } from '@/i18n/context'
import {
  dayLabel,
  isDivider,
  originLabel,
  summaryText,
  timeLabel,
  withDayDividers,
} from './present'

const i18n = createKuduCashI18n('en')
const t: Translate = (key, params) => i18n.global.t(key, params ?? {})
const ctx: FormatContext = {
  language: 'en',
  formats: 'en-US',
  dateFormat: 'region',
  firstDay: 'region',
  defaultCurrency: 'EUR',
}
const TZ = 'Europe/Berlin'

function row(seq: number, recorded_at: string, o: Partial<HistoryRowDto> = {}): HistoryRowDto {
  return {
    seq,
    recorded_at,
    kind: 'command',
    command: 'create_transaction',
    origin: 'desktop',
    summary: { key: 'history.create_transaction', params: { description: 'REWE Markt' } },
    target: null,
    change_count: 1,
    undone: false,
    has_details: false,
    ...o,
  }
}

describe('history row presentation', () => {
  it('FEAT-HISTORY-AC1: rows from today get the heading Today', () => {
    const now = new Date('2026-12-09T15:00:00Z')
    const rows = [
      row(3, '2026-12-09T09:00:00Z'),
      row(2, '2026-12-08T22:30:00Z'), // 23:30 in Berlin
      row(1, '2026-12-01T12:00:00Z'),
    ]
    const list = withDayDividers(rows, TZ)
    expect(list.map((r) => (isDivider(r) ? r.date : r.seq))).toEqual([
      '2026-12-09',
      3,
      '2026-12-08',
      2,
      '2026-12-01',
      1,
    ])
    expect(dayLabel('2026-12-09', now, ctx, t, TZ)).toBe('Today')
    expect(dayLabel('2026-12-08', now, ctx, t, TZ)).toBe('Yesterday')
    expect(dayLabel('2026-12-01', now, ctx, t, TZ)).toBe('Dec 1, 2026')
  })

  it('within an hour the time is relative', () => {
    const now = new Date('2026-12-09T15:00:00Z')
    expect(timeLabel('2026-12-09T14:55:00Z', now, ctx, TZ)).toBe('5 minutes ago')
    expect(timeLabel('2026-12-09T14:59:40Z', now, ctx, TZ)).toBe('now')
    expect(timeLabel('2026-12-09T09:00:00Z', now, ctx, TZ)).toBe('10:00 AM')
  })

  it('undo rows read Undid:', () => {
    const undo = row(4, '2026-12-09T09:00:00Z', {
      kind: 'undo',
      command: 'undo',
      summary: {
        key: 'history.undo',
        params: { description: 'REWE Markt', target_key: 'history.create_transaction' },
      },
    })
    expect(summaryText(undo.summary, t)).toBe("Undid: Added transaction 'REWE Markt'")
    expect(summaryText(row(1, '2026-12-09T09:00:00Z').summary, t)).toBe(
      "Added transaction 'REWE Markt'",
    )
  })

  it('FEAT-IMPORT-GNUCASH-AC26: counts in a summary follow the locale; other params stay as they are', () => {
    const imported = {
      key: 'history.import_gnucash',
      params: { accounts: '87', transactions: '12412', prices: '3210' },
    }
    expect(summaryText(imported, t, ctx)).toBe(
      'Imported from GnuCash: 87 accounts, 12,412 transactions, 3,210 prices',
    )
    const described = { key: 'history.create_transaction', params: { description: '12345' } }
    expect(summaryText(described, t, ctx)).toBe("Added transaction '12345'")
  })

  it('FEAT-IMPORT-BANK-AC22: a bank import reads "Imported 180 transactions into Checking, matched 25"', () => {
    const imported = {
      key: 'history.import_bank_file',
      params: { count: '180', account: 'Checking', matched: '25' },
    }
    expect(summaryText(imported, t, ctx)).toBe(
      'Imported 180 transactions into Checking, matched 25',
    )
  })

  it('FEAT-HISTORY-AC18: plain mode hides non-import origins, and expert mode shows #seq and the command', () => {
    const desktop = row(1234, '2026-12-09T09:00:00Z')
    const imported = row(7, '2026-12-09T09:00:00Z', { origin: 'import:gnucash' })
    expect(originLabel(desktop, false, t)).toBeNull()
    expect(originLabel(imported, false, t)).toBe('Imported from gnucash')
    expect(originLabel(desktop, true, t)).toBe('#1234 · create_transaction · Desktop app')
    expect(originLabel(imported, true, t)).toBe('#7 · create_transaction · Imported from gnucash')
  })
})
