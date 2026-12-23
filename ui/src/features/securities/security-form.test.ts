// @vitest-environment node
import { describe, expect, it } from 'vitest'
import {
  defaultParent,
  emptyForm,
  fieldOfError,
  formErrors,
  formOf,
  sameIsin,
  sameSymbol,
  toDraft,
  type SecurityForm,
} from './security-form'
import { account, EURO, ISIN_ONLY, VWCE } from './testing'

const valid: SecurityForm = { ...emptyForm(), name: 'Acme', symbol: 'ACME' }
const errorsOf = (over: Partial<SecurityForm>) => formErrors({ ...valid, ...over })

describe('formErrors', () => {
  it('accepts a name with a symbol or an ISIN', () => {
    expect(errorsOf({})).toEqual({})
    expect(errorsOf({ symbol: '', isin: 'IE00BK5BQT80' })).toEqual({})
    expect(emptyForm().places).toBe('4')
  })

  it('FEAT-COMMODITIES-AC5: a name and a code are needed', () => {
    expect(errorsOf({ name: '  ' })).toEqual({ name: 'securities.form.name_missing' })
    expect(errorsOf({ symbol: ' ' })).toEqual({ isin: 'error.security.isin_or_symbol_required' })
  })

  it.each(['', '1.5', '19', '-1'])(
    'wants whole decimal places from 0 to 18, not "%s"',
    (places) => {
      expect(errorsOf({ places })).toEqual({ places: 'securities.form.places_invalid' })
    },
  )

  it('FEAT-COMMODITIES-AC6: refuses "currency" as an exchange', () => {
    expect(errorsOf({ exchange: ' currency ' })).toEqual({
      exchange: 'error.security.reserved_exchange',
    })
  })
})

describe('duplicates', () => {
  const all = [EURO, VWCE, ISIN_ONLY]

  it('FEAT-COMMODITIES-AC7: finds the security with the same ISIN', () => {
    expect(sameIsin('ie00 bk5b qt80', all, null)).toBe(VWCE)
    expect(sameIsin('ie00 bk5b qt80', all, VWCE.id)).toBeNull()
    expect(sameIsin('', all, null)).toBeNull()
  })

  it('FEAT-COMMODITIES-AC7: finds the security with the same symbol and exchange', () => {
    const form = { ...emptyForm(), symbol: ' vwce ', exchange: 'Xetra' }
    expect(sameSymbol(form, all, null)).toBe(VWCE)
    expect(sameSymbol(form, all, VWCE.id)).toBeNull()
    expect(sameSymbol({ ...form, exchange: 'NYSE' }, all, null)).toBeNull()
    // Without a symbol the ISIN is it, and without an exchange the namespace is OTHER.
    expect(sameSymbol({ ...emptyForm(), isin: 'ie00 b4l5 y983' }, all, null)).toBe(ISIN_ONLY)
  })
})

describe('formOf and toDraft', () => {
  it('FEAT-COMMODITIES-AC13: a symbol equal to the ISIN and no exchange stay empty', () => {
    expect(toDraft(formOf(ISIN_ONLY))).toEqual({
      name: ISIN_ONLY.name,
      isin: ISIN_ONLY.isin,
      symbol: null,
      namespace: null,
      scale: 4,
    })
  })

  it('keeps a symbol and an exchange of their own', () => {
    expect(formOf(VWCE)).toEqual({
      name: VWCE.name,
      isin: 'IE00BK5BQT80',
      symbol: 'VWCE',
      exchange: 'XETRA',
      places: '4',
    })
  })

  it('trims, and sends empty fields as null', () => {
    expect(toDraft({ name: ' A ', isin: ' ', symbol: ' B ', exchange: '', places: ' 8 ' })).toEqual(
      {
        name: 'A',
        isin: null,
        symbol: 'B',
        namespace: null,
        scale: 8,
      },
    )
  })
})

describe('fieldOfError', () => {
  it.each([
    ['money.invalid_name', 'name'],
    ['money.invalid_symbol', 'symbol'],
    ['money.duplicate_commodity', 'symbol'],
    ['money.invalid_namespace', 'exchange'],
    ['security.reserved_exchange', 'exchange'],
    ['money.invalid_scale', 'places'],
    ['money.scale_decrease_blocked', 'places'],
    ['security.statement_needs_places', 'places'],
    ['price_lookup.invalid_isin', 'isin'],
    ['security.isin_or_symbol_required', 'isin'],
    ['account.duplicate_name', 'accountName'],
    ['account.invalid_name', 'accountName'],
    ['client.network', null],
  ])('%s belongs to %s', (code, field) => {
    expect(fieldOfError(code)).toBe(field)
  })
})

describe('defaultParent', () => {
  const inv = (id: string, parent: string | null) => account(id, id, { kind: 'investment', parent })
  const order = ['broker', 'old']

  it('FEAT-COMMODITIES-AC10: the parent of most Investment accounts', () => {
    const accounts = [inv('a', 'old'), inv('b', 'broker'), inv('c', 'broker')]
    expect(defaultParent(accounts, order)).toBe('broker')
  })

  it('FEAT-COMMODITIES-AC10: Top level without Investment accounts, or when most are there', () => {
    expect(defaultParent([account('a', 'a', { parent: 'broker' })], order)).toBeNull()
    expect(defaultParent([inv('a', null), inv('b', null), inv('c', 'old')], order)).toBeNull()
  })

  it('FEAT-COMMODITIES-AC10: a tie goes to the first in sidebar order, before Top level', () => {
    expect(defaultParent([inv('a', 'old'), inv('b', 'broker')], order)).toBe('broker')
    expect(defaultParent([inv('a', null), inv('b', 'broker')], order)).toBe('broker')
  })

  it('FEAT-COMMODITIES-AC10: ignores a parent that the picker does not offer', () => {
    const accounts = [inv('a', 'hidden'), inv('b', 'hidden'), inv('c', 'old')]
    expect(defaultParent(accounts, order)).toBe('old')
  })
})
