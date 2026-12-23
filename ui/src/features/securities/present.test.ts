// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { buildTree } from '@/shell/tree'
import { codeLine, detailValues, usageRows, withGroups } from './present'
import { account, ACME, ISIN_ONLY, OLDF, securityRow, VWCE } from './testing'

describe('codeLine', () => {
  it('shows the symbol and the ISIN', () => {
    expect(codeLine(VWCE, false)).toBe('VWCE · IE00BK5BQT80')
  })
  it('leaves out an ISIN equal to the symbol, or a missing one', () => {
    expect(codeLine(ISIN_ONLY, false)).toBe('IE00B4L5Y983')
    expect(codeLine(ACME, false)).toBe('ACME')
  })
  it('puts the namespace before the symbol in expert mode', () => {
    expect(codeLine(VWCE, true)).toBe('XETRA:VWCE · IE00BK5BQT80')
  })
})

describe('withGroups', () => {
  const held = securityRow(ACME)
  const sold = securityRow(OLDF, { held: false })
  const kinds = (rows: ReturnType<typeof withGroups>) =>
    rows.map((r) => (r.kind === 'heading' ? r.group : r.row.price.commodity))

  it('puts a heading before each group', () => {
    expect(kinds(withGroups([held, sold], 1))).toEqual(['held', 'c-acme', 'not_held', 'c-oldf'])
  })
  it('gives a group without rows no heading', () => {
    expect(kinds(withGroups([held], 1))).toEqual(['held', 'c-acme'])
    expect(kinds(withGroups([sold], 0))).toEqual(['not_held', 'c-oldf'])
    expect(withGroups([], 0)).toEqual([])
  })
})

describe('detailValues', () => {
  it('has no value for the exchange OTHER, a missing ISIN and a symbol equal to the ISIN', () => {
    expect(detailValues(ISIN_ONLY)).toMatchObject({ symbol: null, exchange: null })
    expect(detailValues(ACME)).toMatchObject({ symbol: 'ACME', isin: null, exchange: null })
    expect(detailValues(VWCE)).toEqual({
      name: VWCE.name,
      symbol: 'VWCE',
      isin: 'IE00BK5BQT80',
      exchange: 'XETRA',
      places: '4',
    })
  })
})

describe('usageRows', () => {
  it('orders the accounts by full name and marks hidden ones', () => {
    const tree = buildTree(
      [
        account('a-z', 'Zulu broker'),
        account('a-b', 'Broker'),
        account('a-1', 'Fund', { parent: 'a-z' }),
        account('a-2', 'Old fund', { parent: 'a-b', hidden: true }),
      ],
      { expert: true, showHidden: true, language: 'en' },
    )
    const balance = { amount: '1', commodity: VWCE.id }
    const rows = usageRows(
      [
        { account: 'a-1', balance },
        { account: 'a-2', balance },
      ],
      tree.byId,
      'en',
    )
    expect(rows.map((r) => [r.name, r.hidden])).toEqual([
      ['Broker › Old fund', true],
      ['Zulu broker › Fund', false],
    ])
  })
})
