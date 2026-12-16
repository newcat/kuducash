// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { AccountDto, AccountClassDto, AccountKindDto } from '@/api/generated/types'
import { buildTree, flattenVisible } from './tree'

let seq = 0
function acct(
  name: string,
  cls: AccountClassDto = 'asset',
  kind: AccountKindDto = 'bank',
  extra: Partial<AccountDto> = {},
): AccountDto {
  seq += 1
  return {
    id: extra.id ?? `id-${String(seq)}`,
    name,
    class: cls,
    kind,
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
    ...extra,
  }
}
const accts = (names: string[]) => names.map((n) => acct(n))
const opts = { expert: false, showHidden: false, language: 'en' as const }
const groupsOf = (t: ReturnType<typeof buildTree>) => t.groups.map((g) => g.group)
const names = (t: ReturnType<typeof buildTree>) =>
  t.groups.flatMap((g) => g.roots.map((r) => r.name))

const book = [
  acct('Checking'),
  acct('Credit card', 'liability', 'credit_card'),
  acct('Salary', 'income', 'category'),
  acct('Food', 'expense', 'category'),
  acct('Opening balances', 'equity', 'opening_balance'),
]

describe('buildTree', () => {
  it('UX-APP-SHELL-AC3: plain mode has Accounts and Categories, no equity; expert mode has five class groups', () => {
    const plain = buildTree(book, opts)
    expect(groupsOf(plain)).toEqual(['accounts', 'categories'])
    expect(plain.groups[0]?.roots.map((r) => r.name)).toEqual(['Checking', 'Credit card'])
    expect(plain.groups[1]?.roots.map((r) => r.name)).toEqual(['Food', 'Salary'])
    const expert = buildTree(book, { ...opts, expert: true })
    expect(groupsOf(expert)).toEqual(['asset', 'liability', 'equity', 'income', 'expense'])
    expect(expert.groups[2]?.roots.map((r) => r.name)).toEqual(['Opening balances'])
  })

  it('UX-APP-SHELL-AC25: Other appears after Categories only when an equity account of kind other exists', () => {
    expect(groupsOf(buildTree(book, opts))).not.toContain('other')
    const t = buildTree([...book, acct('Adjustments', 'equity', 'other')], opts)
    expect(groupsOf(t)).toEqual(['accounts', 'categories', 'other'])
    expect(t.groups[2]?.roots.map((r) => r.name)).toEqual(['Adjustments'])
  })

  it('UX-APP-SHELL-AC4: hidden accounts only with showHidden', () => {
    const parent = acct('Old savings', 'asset', 'bank', { hidden: true })
    const child = acct('Old sub', 'asset', 'bank', { parent: parent.id })
    const list = [acct('Checking'), parent, child]
    expect(names(buildTree(list, opts))).toEqual(['Checking'])
    const shown = buildTree(list, { ...opts, showHidden: true })
    expect(names(shown)).toEqual(['Checking', 'Old savings'])
    expect(shown.byId.get(parent.id)?.childIds).toEqual([child.id])
    expect(shown.byId.get(parent.id)?.hidden).toBe(true)
  })

  it('NFR-I18N-AC15: German collation orders Ärzte, Auto, Bank 2, Bank 10', () => {
    expect(
      names(
        buildTree(accts(['Bank 10', 'Auto', 'Bank 2', 'Ärzte']), {
          expert: false,
          showHidden: false,
          language: 'de',
        }),
      ),
    ).toEqual(['Ärzte', 'Auto', 'Bank 2', 'Bank 10'])
  })

  it('opening balance accounts never appear in plain mode', () => {
    const t = buildTree(book, opts)
    expect([...t.byId.values()].map((n) => n.name)).not.toContain('Opening balances')
  })

  it('children carry depth and path; flattenVisible follows expansion', () => {
    const food = acct('Food', 'expense', 'category', { placeholder: true })
    const groceries = acct('Groceries', 'expense', 'category', { parent: food.id })
    const t = buildTree([food, groceries], opts)
    const g = t.byId.get(groceries.id)
    expect(g).toMatchObject({ depth: 1, path: 'Food', group: 'categories' })
    expect(t.byId.get(food.id)?.placeholder).toBe(true)
    expect(flattenVisible(t, new Set()).map((n) => n.name)).toEqual(['Food'])
    expect(flattenVisible(t, new Set([food.id])).map((n) => n.name)).toEqual(['Food', 'Groceries'])
  })
})

describe('sibling order (FEAT-ACCOUNTS 3.1)', () => {
  it('FEAT-ACCOUNTS-AC7: numbered siblings first by number, then names by German collation', () => {
    const t = buildTree(
      [
        acct('Groceries'),
        acct('Rent', 'asset', 'bank', { code: '1000' }),
        acct('Zoo', 'asset', 'bank', { code: '200' }),
        acct('Ärzte'),
      ],
      { ...opts, language: 'de' },
    )
    expect(names(t)).toEqual(['Zoo', 'Rent', 'Ärzte', 'Groceries'])
  })

  it('tree nodes carry class, kind and account number', () => {
    const t = buildTree([acct('Card', 'liability', 'credit_card', { code: '42' })], opts)
    const node = t.groups[0]?.roots[0]
    expect(node?.class).toBe('liability')
    expect(node?.kind).toBe('credit_card')
    expect(node?.code).toBe('42')
  })
})
