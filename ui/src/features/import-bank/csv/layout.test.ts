// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { CsvLayoutDto, CsvRoleDto } from '@/api/generated/types'
import type { FormatContext } from '@/i18n/context'
import { csvHints, withRole } from './layout'

const layout = (roles: CsvRoleDto[]): CsvLayoutDto => ({
  encoding: 'utf8',
  separator: 'comma',
  skip_top: 0,
  skip_bottom: 0,
  header: true,
  roles,
  header_texts: roles.map((_, i) => `H${String(i)}`),
  reverse_signs: false,
  direction_in: '',
  direction_out: '',
  date_format: 'ymd',
  decimal: 'point',
})

describe('withRole', () => {
  it('FEAT-IMPORT-CSV-AC1: an exclusive role moves to the new column', () => {
    const l = withRole(layout(['date', 'ignore', 'amount']), 1, 'date')
    expect(l.roles).toEqual(['ignore', 'date', 'amount'])
  })

  it('Description is added to the columns that already have it', () => {
    const l = withRole(layout(['date', 'description', 'ignore']), 2, 'description')
    expect(l.roles).toEqual(['date', 'description', 'description'])
  })

  it('Payment text and Ignore may sit on several columns', () => {
    const l = withRole(layout(['payment_text', 'ignore', 'ignore']), 1, 'payment_text')
    expect(l.roles).toEqual(['payment_text', 'payment_text', 'ignore'])
    expect(withRole(l, 0, 'ignore').roles).toEqual(['ignore', 'payment_text', 'ignore'])
  })

  it('FEAT-IMPORT-CSV-AC5: Money in removes Amount and Direction', () => {
    const l = withRole(layout(['date', 'amount', 'direction', 'ignore']), 3, 'money_in')
    expect(l.roles).toEqual(['date', 'ignore', 'ignore', 'money_in'])
  })

  it('Money out removes Amount too, and keeps Money in', () => {
    const l = withRole(layout(['money_in', 'amount', 'ignore']), 2, 'money_out')
    expect(l.roles).toEqual(['money_in', 'ignore', 'money_out'])
  })

  it('FEAT-IMPORT-CSV-AC6: Direction removes Money in and Money out', () => {
    const l = withRole(layout(['money_in', 'money_out', 'amount', 'ignore']), 3, 'direction')
    expect(l.roles).toEqual(['ignore', 'ignore', 'amount', 'direction'])
  })

  it('Amount removes Money in and Money out but keeps Direction', () => {
    const l = withRole(layout(['money_in', 'money_out', 'direction', 'ignore']), 3, 'amount')
    expect(l.roles).toEqual(['ignore', 'ignore', 'direction', 'amount'])
  })

  it('leaves the other settings and the original untouched', () => {
    const before = layout(['date', 'ignore'])
    const after = withRole(before, 1, 'amount')
    expect(before.roles).toEqual(['date', 'ignore'])
    expect(after.header_texts).toEqual(before.header_texts)
    expect(after.date_format).toBe('ymd')
  })
})

describe('csvHints', () => {
  const ctx = (formats: string, dateFormat: FormatContext['dateFormat'] = 'region') =>
    ({
      language: 'en',
      formats,
      dateFormat,
      firstDay: 'region',
      defaultCurrency: 'EUR',
    }) satisfies FormatContext

  it('takes the decimal separator and the date order of the locale', () => {
    expect(csvHints(ctx('de-DE'), '2026-12-10')).toEqual({
      today: '2026-12-10',
      date_format: 'dmy_dot',
      decimal: 'comma',
    })
    expect(csvHints(ctx('en-US'), '2026-12-10')).toMatchObject({
      date_format: 'mdy_slash',
      decimal: 'point',
    })
    expect(csvHints(ctx('en-GB'), '2026-12-10')).toMatchObject({ date_format: 'dmy_slash' })
  })

  it('an ISO date preference is year-month-day', () => {
    expect(csvHints(ctx('de-DE', 'iso'), '2026-12-10')).toMatchObject({
      date_format: 'ymd',
      decimal: 'comma',
    })
  })

  it('a locale whose format is not one of the nine gives null', () => {
    expect(csvHints(ctx('sv-SE'), '2026-12-10').date_format).toBe('ymd')
    expect(csvHints(ctx('ja-JP'), '2026-12-10').date_format).toBe(null)
    expect(csvHints(ctx('hu-HU'), '2026-12-10').date_format).toBe(null)
  })
})
