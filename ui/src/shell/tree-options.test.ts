// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { AccountDto } from '@/api/generated/types'
import { buildTree } from './tree'
import { treeComboOptions } from './tree-options'

function acct(id: string, over: Partial<AccountDto> = {}): AccountDto {
  return {
    id,
    name: id,
    class: 'expense',
    kind: 'category',
    commodity: 'eur',
    parent: null,
    placeholder: false,
    hidden: false,
    code: null,
    description: null,
    notes: null,
    last_statement: null,
    pending_statement: null,
    statement_ref: null,
    csv_layout_saved: false,
    forget_csv_layout: false,
    ...over,
  }
}

const treeOf = (accounts: AccountDto[]) =>
  buildTree(accounts, { expert: false, showHidden: true, language: 'en' })
const pick = (o: { label: string; path?: string; depth?: number; heading?: boolean }) => ({
  label: o.label,
  path: o.path,
  depth: o.depth,
  heading: o.heading,
})

describe('treeComboOptions', () => {
  it('placeholders and the parents of kept accounts become headings', () => {
    const tree = treeOf([
      acct('Food', { placeholder: true }),
      acct('Groceries', { parent: 'Food' }),
      acct('Salary', { class: 'income' }),
    ])
    const opts = treeComboOptions(tree, (n) => !n.placeholder, { hiddenHint: 'hidden' })
    expect(opts.map(pick)).toEqual([
      { label: 'Food', path: '', depth: 0, heading: true },
      { label: 'Groceries', path: 'Food', depth: 1, heading: undefined },
      { label: 'Salary', path: '', depth: 0, heading: undefined },
    ])
  })

  it('a placeholder whose children are all hidden yields no heading', () => {
    const tree = treeOf([
      acct('Old', { placeholder: true }),
      acct('Gone', { parent: 'Old', hidden: true }),
    ])
    const opts = treeComboOptions(tree, (n) => !n.placeholder, { hiddenHint: 'hidden' })
    expect(opts.map((o) => o.label)).toEqual(['Gone'])
    expect(opts[0]?.untilTyped).toBe(true)
    expect(opts[0]?.hint).toBe('hidden')
  })

  it("the register's own account with a child becomes a heading", () => {
    const tree = treeOf([
      acct('Checking', { class: 'asset', kind: 'bank' }),
      acct('Pocket', { class: 'asset', kind: 'bank', parent: 'Checking' }),
    ])
    const opts = treeComboOptions(tree, (n) => n.id !== 'Checking', { hiddenHint: 'hidden' })
    expect(opts.map(pick)).toEqual([
      { label: 'Checking', path: '', depth: 0, heading: true },
      { label: 'Pocket', path: 'Checking', depth: 1, heading: undefined },
    ])
  })

  it('labels groups when asked', () => {
    const tree = treeOf([acct('Salary', { class: 'income' })])
    const opts = treeComboOptions(tree, () => true, {
      hiddenHint: 'hidden',
      groupLabel: (g) => `group:${g}`,
    })
    expect(opts[0]?.group).toBe('group:categories')
  })
})
