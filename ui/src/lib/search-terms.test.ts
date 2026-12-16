// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { SearchTermDto } from '@/api/generated/types'
import { searchTerms } from './search-terms'

const w = (text: string): SearchTermDto => ({ kind: 'word', text, amount: null })
const p = (text: string): SearchTermDto => ({ kind: 'phrase', text, amount: null })
const a = (text: string, amount: string): SearchTermDto => ({ kind: 'word', text, amount })

describe('searchTerms', () => {
  it('FEAT-SEARCH-AC21: words, phrases, open and typographic quotes', () => {
    expect(searchTerms('rewe 42', 'en-US')).toEqual([w('rewe'), a('42', '42')])
    expect(searchTerms('"rewe 42', 'en-US')).toEqual([p('rewe 42')])
    expect(searchTerms('„rewe 42“', 'de-DE')).toEqual([p('rewe 42')])
    expect(searchTerms('«rewe 42»', 'en-US')).toEqual([p('rewe 42')])
    expect(searchTerms('"rewe markt" 42', 'en-US')).toEqual([p('rewe markt'), a('42', '42')])
  })

  it('FEAT-SEARCH-AC2: 210,00 is an amount in de-DE', () => {
    expect(searchTerms('210,00', 'de-DE')).toEqual([a('210,00', '210.00')])
    expect(searchTerms('1.234,50', 'de-DE')).toEqual([a('1.234,50', '1234.50')])
  })

  it('drops one leading minus before the amount parse', () => {
    expect(searchTerms('-42.50', 'en-US')).toEqual([a('-42.50', '42.50')])
    expect(searchTerms('−42,50', 'de-DE')).toEqual([a('−42,50', '42.50')])
    expect(searchTerms('--42', 'en-US')).toEqual([w('--42')])
  })

  it('only_empty_quotes_give_no_terms', () => {
    expect(searchTerms('""  „“ " ', 'en-US')).toEqual([])
    expect(searchTerms('   ', 'en-US')).toEqual([])
    expect(searchTerms('', 'en-US')).toEqual([])
  })

  it('21O is a word, not an amount', () => {
    expect(searchTerms('21O', 'en-US')).toEqual([w('21O')])
  })

  it('a quote ends the word before it', () => {
    expect(searchTerms('abc"d e"f', 'en-US')).toEqual([w('abc'), p('d e'), w('f')])
  })
})
