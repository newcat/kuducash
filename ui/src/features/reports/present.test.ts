// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { BucketDto, MissingPriceDto } from '@/api/generated/types'
import type { FormatContext } from '@/i18n/context'
import { createKuduCashI18n } from '@/i18n'
import { bucketLabel, missingMessage, searchLink, thinLabels } from './present'

const en: FormatContext = {
  language: 'en',
  formats: 'en-US',
  dateFormat: 'region',
  firstDay: 'region',
  defaultCurrency: 'EUR',
}
const de: FormatContext = { ...en, language: 'de', formats: 'de-DE' }
const tr = (lang: 'en' | 'de') => {
  const i18n = createKuduCashI18n(lang)
  return (key: string, params?: Record<string, string>) => i18n.global.t(key, params ?? {})
}

const bucket = (first: string, last: string, o: Partial<BucketDto> = {}): BucketDto => ({
  first,
  last,
  so_far: false,
  whole: true,
  ...o,
})

describe('bucketLabel', () => {
  it('names a month with its year', () => {
    const b = bucket('2026-11-01', '2026-11-30')
    expect(bucketLabel(b, 'month', en, tr('en'))).toBe('Nov 2026')
    expect(bucketLabel(b, 'month', de, tr('de'))).toBe('Nov. 2026')
  })

  it('names a whole year by its number', () => {
    const b = bucket('2006-01-01', '2006-12-31')
    expect(bucketLabel(b, 'year', en, tr('en'))).toBe('2006')
    expect(bucketLabel(b, 'year', de, tr('de'))).toBe('2006')
  })

  it('names the months of a partial first year', () => {
    const b = bucket('2006-03-01', '2006-12-31', { whole: false })
    expect(bucketLabel(b, 'year', en, tr('en'))).toBe('Mar–Dec 2006')
    expect(bucketLabel(b, 'year', de, tr('de'))).toBe('März–Dez. 2006')
  })

  it('marks the running year "so far"', () => {
    const b = bucket('2026-01-01', '2026-12-09', { so_far: true, whole: false })
    expect(bucketLabel(b, 'year', en, tr('en'))).toBe('2026 so far')
    expect(bucketLabel(b, 'year', de, tr('de'))).toBe('2026 bisher')
  })
})

describe('missingMessage', () => {
  const buckets = ['01', '02', '03', '04', '05', '06'].map((m) =>
    bucket(`2026-${m}-01`, `2026-${m}-28`),
  )
  const vwce: MissingPriceDto = {
    commodity: 'c1',
    code: 'VWCE',
    ranges: [
      { first_bucket: 0, last_bucket: 2 },
      { first_bucket: 5, last_bucket: 5 },
    ],
  }

  it('FEAT-REPORTS-BASIC-AC2: missing_message_lists_every_range', () => {
    expect(missingMessage([vwce], buckets, 'month', en)).toBe('VWCE (Jan–Mar 2026, Jun 2026)')
  })

  it('lists every commodity', () => {
    const btc: MissingPriceDto = {
      commodity: 'c2',
      code: 'BTC',
      ranges: [{ first_bucket: 1, last_bucket: 1 }],
    }
    expect(missingMessage([vwce, btc], buckets, 'month', en)).toBe(
      'VWCE (Jan–Mar 2026, Jun 2026); BTC (Feb 2026)',
    )
  })

  it('names year ranges and ranges across years', () => {
    const years = [2006, 2007, 2008].map((y) => bucket(String(y) + '-01-01', String(y) + '-12-31'))
    const m: MissingPriceDto = {
      commodity: 'c',
      code: 'X',
      ranges: [{ first_bucket: 0, last_bucket: 2 }],
    }
    expect(missingMessage([m], years, 'year', en)).toBe('X (2006–2008)')
    const two = [bucket('2025-11-01', '2025-11-30'), bucket('2026-02-01', '2026-02-28')]
    const across = { ...m, ranges: [{ first_bucket: 0, last_bucket: 1 }] }
    expect(missingMessage([across], two, 'month', en)).toBe('X (Nov 2025–Feb 2026)')
  })
})

describe('thinLabels', () => {
  it('shows every label of 12 buckets at 900 px', () => {
    expect(thinLabels(12, 900)).toBe(1)
  })
  it('shows every second label of 36 buckets at 900 px', () => {
    expect(thinLabels(36, 900)).toBe(2)
  })
  it('shows every third label of 36 buckets at 480 px', () => {
    expect(thinLabels(36, 480)).toBe(3)
  })
})

describe('searchLink', () => {
  it('opens Search for the bucket', () => {
    expect(searchLink(bucket('2026-11-01', '2026-11-30'))).toEqual({
      path: '/search',
      query: { period: 'custom', from: '2026-11-01', to: '2026-11-30' },
    })
  })

  it('adds the category and whether sub-categories are included', () => {
    const b = bucket('2026-11-01', '2026-11-30')
    expect((searchLink(b, { id: 'a1', sub: true }) as { query: object }).query).toMatchObject({
      account: 'a1',
      sub: '1',
    })
    expect((searchLink(b, { id: 'a1', sub: false }) as { query: object }).query).toMatchObject({
      account: 'a1',
      sub: '0',
    })
  })
})
