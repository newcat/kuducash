// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { AccountDto } from '@/api/generated/types'
import { createKuduCashI18n } from '@/i18n'
import { ACCOUNTS } from '@/test/shell'
import {
  openPath,
  otherAccounts,
  otherSide,
  searchColumns,
  sideCell,
  sideNames,
  sideSpeech,
  totalDirection,
  totalMarker,
  notesPreview,
} from './present'
import { eur, resultRow, seg } from './testing'

const i18n = createKuduCashI18n('en')
const t = (key: string, params?: Record<string, unknown>): string =>
  i18n.global.t(key, params ?? {})
const accounts = new Map<string, AccountDto>(ACCOUNTS.map((a) => [a.id, a]))

describe('search presentation', () => {
  it('FEAT-SEARCH 4.2: From and To without an account filter, the register columns with one', () => {
    expect(searchColumns({ filtered: false, category: false })).toEqual([
      'date',
      'description',
      'from',
      'to',
      'amount',
    ])
    expect(searchColumns({ filtered: true, category: false })).toEqual([
      'date',
      'description',
      'other',
      'status',
      'amount',
    ])
    expect(searchColumns({ filtered: true, category: true })).not.toContain('status')
  })

  it('FEAT-SEARCH 4.2: several accounts read "Several (3)" with the full list', () => {
    const cell = sideCell(['Groceries', 'Food', 'Cash'], t)
    expect(cell).toEqual({ text: 'Several (3)', list: ['Groceries', 'Food', 'Cash'] })
    expect(sideSpeech(cell)).toBe('Several (3): Groceries, Food, Cash')
    expect(sideCell(['Checking'], t)).toEqual({ text: 'Checking', list: null })
    expect(sideSpeech({ text: 'Checking', list: null })).toBe('Checking')
    expect(sideCell([], t)).toEqual({ text: '', list: null })
  })

  it('FEAT-SEARCH 4.2: own names in plain mode, full paths in expert mode', () => {
    expect(sideNames(['groceries'], accounts, false)).toEqual(['Groceries'])
    expect(sideNames(['groceries'], accounts, true)).toEqual(['Food › Groceries'])
    expect(sideNames(['nobody'], accounts, false)).toEqual([])
  })

  it('FEAT-SEARCH 4.4: the other side leaves out the filter account and its sub-accounts', () => {
    const row = resultRow('t', 'x', { from: ['checking'], to: ['groceries', 'cash'] })
    expect(otherSide(row, new Set(['checking']))).toEqual(['groceries', 'cash'])
    expect(otherSide(row, new Set(['checking', 'groceries', 'cash']))).toEqual([])
  })

  it('FEAT-SEARCH 4.7: Open in register and Go to other account', () => {
    const row = resultRow('t9', 'x', { from: ['checking'], to: ['groceries'] })
    expect(openPath(row)).toBe('/accounts/checking/transactions/t9')
    expect(openPath(row, 'groceries')).toBe('/accounts/groceries/transactions/t9')
    expect(otherAccounts(row)).toEqual(['groceries'])
  })

  it('FEAT-SEARCH 5.2: the direction word of a category total', () => {
    expect(totalDirection(accounts.get('groceries'), false)).toBe('register.direction.spent')
    expect(totalDirection(accounts.get('groceries'), true)).toBe('register.direction.refund')
    expect(totalDirection(accounts.get('salary'), false)).toBe('register.direction.received')
    expect(totalDirection(accounts.get('checking'), false)).toBeNull()
  })

  it('FEAT-SEARCH-AC6: only an incomplete or stale aggregate gets a marker', () => {
    expect(totalMarker(eur('1.00'))).toBeNull()
    expect(totalMarker(eur('1.00', 'converted'))).toBeNull()
    expect(totalMarker(eur('1.00', 'missing'))).toBe('incomplete')
    expect(totalMarker(eur('1.00', 'stale'))).toBe('stale')
  })

  it('FEAT-SEARCH 4.2: the notes preview is the first non-blank line, trimmed, marks kept', () => {
    expect(notesPreview([seg(' \n  Weekly '), seg('shop', true), seg(' \nmore')])).toEqual({
      first: [seg('Weekly '), seg('shop', true)],
      more: true,
      text: ' \n  Weekly shop \nmore',
    })
    expect(notesPreview([seg('one line ')])).toEqual({
      first: [seg('one line')],
      more: false,
      text: 'one line ',
    })
    expect(notesPreview([seg('a'), seg('b', true), seg('\n \n')])).toEqual({
      first: [seg('a'), seg('b', true)],
      more: false,
      text: 'ab\n \n',
    })
    expect(notesPreview([seg(' \n ')])).toBeNull()
    expect(notesPreview(null)).toBeNull()
  })
})
