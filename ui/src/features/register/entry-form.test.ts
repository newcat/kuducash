// @vitest-environment node
import { describe, expect, it } from 'vitest'
import type { EntryFormDto } from '@/api/generated/types'
import {
  applyQuickfill,
  emptyLine,
  expertDraft,
  imbalance,
  isSplit,
  openSplit,
  putRest,
  removeLine,
  toExpert,
  withSpare,
  directionFromInput,
  fromDto,
  isDirty,
  leftToAssign,
  newForm,
  toDto,
  touch,
  touchesReconciled,
  validate,
  type EntryFormState,
} from './entry-form'

function simple(over: Partial<EntryFormState> = {}): EntryFormState {
  const f = newForm({ account: 'checking', date: '2026-03-01', defaultDirection: 'minus' })
  return { ...f, ...over }
}

const plainOpts = { sign: 'plain' as const, ownConverted: false, needsConverted: () => false }

describe('entry form', () => {
  it('FEAT-REGISTER-AC2: 42,50 with the default Money out becomes total -42.50 and a Groceries line -42.50', () => {
    const f = simple({ description: 'REWE Markt' })
    f.total = { magnitude: '42.50', direction: 'minus' }
    f.lines = [{ ...f.lines[0]!, account: 'groceries' }]
    const dto = toDto(f, plainOpts)
    expect(dto).toEqual<EntryFormDto>({
      transaction: null,
      account: 'checking',
      currency: null,
      sign: 'plain',
      post_date: '2026-03-01',
      number: null,
      description: 'REWE Markt',
      total: { value: '-42.50', amount: null },
      memo: '',
      notes: '',
      lines: [
        {
          split: null,
          account: 'groceries',
          memo: '',
          portion: { value: '-42.50', amount: null },
        },
      ],
    })
  })

  it('FEAT-REGISTER-AC3: "+2400" sets plus and magnitude 2400', () => {
    expect(
      directionFromInput(
        '+2400',
        { ok: true, value: '2400', rounded: false, expression: false },
        'minus',
      ),
    ).toEqual({ direction: 'plus', magnitude: '2400' })
  })

  it('a leading "-" or "−" sets minus; "10-20" sets minus with magnitude 10', () => {
    const p = (v: string, expression = false) => ({
      ok: true as const,
      value: v,
      rounded: false,
      expression,
    })
    expect(directionFromInput('-5', p('-5'), 'plus')).toEqual({
      direction: 'minus',
      magnitude: '5',
    })
    expect(directionFromInput('−5', p('-5'), 'plus')).toEqual({
      direction: 'minus',
      magnitude: '5',
    })
    expect(directionFromInput('10-20', p('-10', true), 'plus')).toEqual({
      direction: 'minus',
      magnitude: '10',
    })
    expect(directionFromInput('42.50', p('42.50'), 'minus')).toEqual({
      direction: 'minus',
      magnitude: '42.50',
    })
    expect(directionFromInput('x', { ok: false, error: 'invalid' }, 'minus')).toEqual({
      direction: 'minus',
      magnitude: null,
    })
  })

  it('a converted line and a security total carry signed amounts', () => {
    const f = simple()
    f.total = { magnitude: '920.00', direction: 'minus' }
    f.lines = [{ ...f.lines[0]!, account: 'usd', converted: '1000.00' }]
    const dto = toDto(f, { ...plainOpts, needsConverted: (a) => a === 'usd' })
    expect(dto.lines[0]?.portion).toEqual({ value: '-920.00', amount: '-1000.00' })
    const s = simple({ account: 'vwce' })
    s.total = { magnitude: '5.0000', direction: 'plus' }
    s.totalConverted = '1000.00'
    s.lines = [{ ...s.lines[0]!, account: 'cash' }]
    const sdto = toDto(s, { ...plainOpts, ownConverted: true })
    expect(sdto.total).toEqual({ value: '1000.00', amount: '5.0000' })
    expect(sdto.lines[0]?.portion).toEqual({ value: '1000.00', amount: null })
  })

  it('fromDto(toDto(s)) keeps every field', () => {
    const f = simple({ transaction: 't1', number: '17', description: 'IKEA', memo: 'note' })
    f.total = { magnitude: '100.00', direction: 'minus' }
    f.lines = [
      {
        key: 'a',
        split: 's1',
        account: 'groceries',
        portion: { magnitude: '70.00', direction: 'minus' },
        converted: null,
        convertedTouched: false,
        memo: 'm',
      },
      {
        key: 'b',
        split: null,
        account: 'usd',
        portion: { magnitude: '30.00', direction: 'minus' },
        converted: '32.61',
        convertedTouched: false,
        memo: '',
      },
    ]
    const opts = { ...plainOpts, needsConverted: (a: string) => a === 'usd' }
    const back = fromDto(toDto(f, opts), { defaultDirection: 'minus' })
    expect(toDto(back, opts)).toEqual(toDto(f, opts))
    expect(back.touched).toEqual([])
  })

  /** QuickFill's source: note "weekly", Checking memo "card", Groceries memo "milk". */
  const weekly = (f: EntryFormState): EntryFormDto => ({
    ...toDto(f, plainOpts),
    post_date: '2020-01-01',
    number: '9',
    memo: 'card',
    notes: 'weekly',
    total: { value: '-42.50', amount: null },
    lines: [
      {
        split: null,
        account: 'groceries',
        memo: 'milk',
        portion: { value: '-42.50', amount: null },
      },
    ],
  })

  it('FEAT-REGISTER-AC38: applyQuickfill fills category, amount, direction, the note and the memos, not date', () => {
    const f = simple({ description: 'REWE Markt' })
    const g = applyQuickfill(f, weekly(f), { defaultDirection: 'minus' })
    expect(g.date).toBe('2026-03-01')
    expect(g.number).toBe('')
    expect(g.total).toEqual({ magnitude: '42.50', direction: 'minus' })
    expect(g.notes).toBe('weekly')
    expect(g.memo).toBe('card')
    expect(g.lines.map((l) => [l.account, l.memo])).toEqual([['groceries', 'milk']])
  })

  it('FEAT-REGISTER-AC38: applyQuickfill keeps a touched note', () => {
    const f = touch(simple({ notes: 'mine' }), 'notes')
    const g = applyQuickfill(f, weekly(f), { defaultDirection: 'minus' })
    expect(g.notes).toBe('mine')
    expect(g.memo).toBe('card')
  })

  it('FEAT-REGISTER-AC38: applyQuickfill keeps the memos and lines once Split was touched', () => {
    const f = touch(simple({ memo: 'own' }), 'split')
    const g = applyQuickfill(f, weekly(f), { defaultDirection: 'minus' })
    expect(g.memo).toBe('own')
    expect(g.lines.map((l) => l.memo)).toEqual([''])
    expect(g.notes).toBe('weekly')
  })

  it('toDto sends the notes as typed, and fromDto reads them back', () => {
    const f = simple({ notes: 'a\nb' })
    expect(toDto(f, plainOpts).notes).toBe('a\nb')
    expect(fromDto(toDto(f, plainOpts), { defaultDirection: 'minus' }).notes).toBe('a\nb')
  })

  it('FEAT-REGISTER-AC38: applyQuickfill keeps a touched amount', () => {
    let f = simple()
    f.total = { magnitude: '10.00', direction: 'minus' }
    f = touch(f, 'amount')
    const qf: EntryFormDto = {
      ...toDto(f, plainOpts),
      total: { value: '-42.50', amount: null },
      lines: [
        { split: null, account: 'groceries', memo: '', portion: { value: '-42.50', amount: null } },
      ],
    }
    const g = applyQuickfill(f, qf, { defaultDirection: 'minus' })
    expect(g.total.magnitude).toBe('10.00')
    expect(g.lines[0]?.account).toBe('groceries')
  })

  it("a touched-then-cleared amount isn't overwritten", () => {
    let f = simple()
    f = touch(f, 'amount')
    f.total = { magnitude: null, direction: 'minus' }
    const qf: EntryFormDto = {
      ...toDto({ ...f, total: { magnitude: '0', direction: 'minus' } }, plainOpts),
      total: { value: '-42.50', amount: null },
    }
    expect(applyQuickfill(f, qf, { defaultDirection: 'minus' }).total.magnitude).toBe(null)
  })

  it('FEAT-REGISTER-AC7: applyQuickfill with three splits gives two lines -70.00 and -30.00', () => {
    const f = simple()
    const qf: EntryFormDto = {
      ...toDto({ ...f, total: { magnitude: '0', direction: 'minus' } }, plainOpts),
      total: { value: '-100.00', amount: null },
      lines: [
        { split: null, account: 'groceries', memo: '', portion: { value: '-70.00', amount: null } },
        { split: null, account: 'household', memo: '', portion: { value: '-30.00', amount: null } },
      ],
    }
    const g = applyQuickfill(f, qf, { defaultDirection: 'minus' })
    expect(g.lines.map((l) => [l.account, l.portion.magnitude, l.portion.direction])).toEqual([
      ['groceries', '70.00', 'minus'],
      ['household', '30.00', 'minus'],
    ])
  })

  it('FEAT-REGISTER-AC8: lines 70 and 18 of 100 leave 12.00 to assign', () => {
    const f = simple()
    f.total = { magnitude: '100.00', direction: 'minus' }
    f.lines = [
      {
        ...f.lines[0]!,
        key: 'a',
        account: 'groceries',
        portion: { magnitude: '70.00', direction: 'minus' },
      },
      {
        ...f.lines[0]!,
        key: 'b',
        account: 'household',
        portion: { magnitude: '18.00', direction: 'minus' },
      },
    ]
    expect(leftToAssign(f)).toEqual({ amount: '12', kind: 'left', direction: 'minus' })
  })

  it('70 and 40 of 100 is 10.00 too much', () => {
    const f = simple()
    f.total = { magnitude: '100.00', direction: 'minus' }
    f.lines = [
      {
        ...f.lines[0]!,
        key: 'a',
        account: 'groceries',
        portion: { magnitude: '70.00', direction: 'minus' },
      },
      {
        ...f.lines[0]!,
        key: 'b',
        account: 'household',
        portion: { magnitude: '40.00', direction: 'minus' },
      },
    ]
    expect(leftToAssign(f)).toEqual({ amount: '10', kind: 'too_much', direction: 'plus' })
    f.lines[1]!.portion.magnitude = '30.00'
    expect(leftToAssign(f).kind).toBe('none')
  })

  it('validate: missing amount, missing category, missing converted amount, zero warning', () => {
    const opts = { needsAccount: false, ownConverted: false, convertedCommodity: () => null }
    const empty = validate(simple(), opts)
    expect(empty.errors.amount?.key).toBe('register.entry.error.amount_missing')
    expect(empty.errors.category?.key).toBe('register.entry.error.category_missing')
    const f = simple()
    f.total = { magnitude: '920.00', direction: 'minus' }
    f.lines = [{ ...f.lines[0]!, account: 'usd' }]
    const conv = validate(f, { ...opts, convertedCommodity: (a) => (a === 'usd' ? 'USD' : null) })
    expect(conv.errors[`converted:${f.lines[0]!.key}`]).toEqual({
      key: 'register.entry.error.converted_missing',
      params: { code: 'USD' },
    })
    const z = simple()
    z.total = { magnitude: '0', direction: 'minus' }
    z.lines = [{ ...z.lines[0]!, account: 'groceries' }]
    const zero = validate(z, opts)
    expect(zero.errors).toEqual({})
    expect(zero.warning).toBe('register.entry.warning.zero_amount')
    expect(
      validate(simple({ account: null }), { ...opts, needsAccount: true }).errors.account?.key,
    ).toBe('register.entry.error.account_missing')
  })

  it('touchesReconciled: amount and date yes; memo and description no', () => {
    const a = simple()
    a.total = { magnitude: '10.00', direction: 'minus' }
    a.lines = [{ ...a.lines[0]!, account: 'groceries' }]
    expect(touchesReconciled(a, { ...a, memo: 'x', description: 'y', number: '3' })).toBe(false)
    expect(touchesReconciled(a, { ...a, date: '2026-03-02' })).toBe(true)
    expect(touchesReconciled(a, { ...a, total: { magnitude: '11.00', direction: 'minus' } })).toBe(
      true,
    )
    expect(touchesReconciled(a, { ...a, lines: [{ ...a.lines[0]!, account: 'household' }] })).toBe(
      true,
    )
    expect(isDirty(a, { ...a })).toBe(false)
    expect(isDirty(a, { ...a, memo: 'x' })).toBe(true)
  })
})

describe('split editing (FEAT-REGISTER 7)', () => {
  const opts = { sign: 'plain' as const, ownConverted: false, needsConverted: () => false }
  function receipt(): EntryFormState {
    const f = newForm({ account: 'checking', date: '2026-03-01', defaultDirection: 'minus' })
    f.total = { magnitude: '100.00', direction: 'minus' }
    f.lines = [{ ...f.lines[0]!, account: 'groceries' }]
    return f
  }

  it('openSplit gives the single line the whole total and adds an empty line', () => {
    const s = openSplit(receipt())
    expect(s.lines.map((l) => [l.account, l.portion.magnitude, l.portion.direction])).toEqual([
      ['groceries', '100.00', 'minus'],
      [null, null, 'minus'],
    ])
    expect(toDto(s, opts).lines).toHaveLength(1)
  })

  it('withSpare keeps exactly one empty line at the end', () => {
    let s = openSplit(receipt())
    s = { ...s, lines: [...s.lines.slice(0, 1), { ...s.lines[1]!, account: 'household' }] }
    s = withSpare(s)
    expect(s.lines).toHaveLength(3)
    expect(s.lines[2]?.account).toBeNull()
    expect(withSpare(s).lines).toHaveLength(3)
  })

  it('removeLine down to one line collapses back to the simple row (§7.5)', () => {
    let s = openSplit(receipt())
    s = withSpare({
      ...s,
      lines: [
        s.lines[0]!,
        {
          ...s.lines[1]!,
          account: 'household',
          portion: { magnitude: '30.00', direction: 'minus' },
        },
      ],
    })
    s = removeLine(s, s.lines[0]!.key)
    expect(s.lines).toHaveLength(1)
    expect(s.lines[0]?.account).toBe('household')
    expect(s.lines[0]?.portion.magnitude).toBeNull()
    expect(isSplit(s)).toBe(false)
  })

  it('putRest fills the empty line with what is left to assign and returns its key', () => {
    let s = openSplit(receipt())
    s = withSpare({
      ...s,
      lines: [
        { ...s.lines[0]!, portion: { magnitude: '70.00', direction: 'minus' } },
        {
          ...s.lines[1]!,
          account: 'household',
          portion: { magnitude: '18.00', direction: 'minus' },
        },
      ],
    })
    const { form, key } = putRest(s)
    const line = form.lines.find((l) => l.key === key)
    expect(line?.portion).toEqual({ magnitude: '12', direction: 'minus' })
    expect(line?.account).toBeNull()
    expect(leftToAssign(form).kind).toBe('none')
  })
})

describe('expert split editor model (FEAT-REGISTER 7.3)', () => {
  it('lists this account first, then the other splits on the opposite side, and builds a draft', () => {
    const f = newForm({ account: 'checking', date: '2026-03-01', defaultDirection: 'minus' })
    f.description = 'IKEA'
    f.total = { magnitude: '100.00', direction: 'minus' }
    f.lines = [
      { ...f.lines[0]!, account: 'groceries', portion: { magnitude: '70.00', direction: 'minus' } },
      {
        ...emptyLine('minus'),
        account: 'household',
        portion: { magnitude: '30.00', direction: 'minus' },
      },
    ]
    const e = toExpert(f, 'c-eur')
    expect(e.lines.map((l) => [l.account, l.side, l.value])).toEqual([
      ['checking', 'credit', '100.00'],
      ['groceries', 'debit', '70.00'],
      ['household', 'debit', '30.00'],
    ])
    expect(imbalance(e)).toBe('0')
    const draft = expertDraft(e, f, () => false)
    expect(draft.splits.map((s) => [s.account, s.value, s.amount])).toEqual([
      ['checking', '-100.00', '-100.00'],
      ['groceries', '70.00', '70.00'],
      ['household', '30.00', '30.00'],
    ])
    expect(draft).toMatchObject({ currency: 'c-eur', post_date: '2026-03-01', description: 'IKEA' })
  })

  it('expertDraft takes the notes from the form; blank notes are none', () => {
    const f = newForm({ account: 'checking', date: '2026-03-01', defaultDirection: 'minus' })
    f.total = { magnitude: '10.00', direction: 'minus' }
    f.lines = [{ ...f.lines[0]!, account: 'groceries' }]
    const e = toExpert(f, 'c-eur')
    expect(expertDraft(e, { ...f, notes: 'Weekly\nshop' }, () => false).notes).toBe('Weekly\nshop')
    expect(expertDraft(e, { ...f, notes: ' \n' }, () => false).notes).toBeNull()
  })

  it('a split in another commodity carries its own amount; the imbalance is a preview', () => {
    const f = newForm({ account: 'checking', date: '2026-03-01', defaultDirection: 'minus' })
    f.total = { magnitude: '920.00', direction: 'minus' }
    f.lines = [{ ...f.lines[0]!, account: 'usd', converted: '1000.00' }]
    const e = toExpert(f, 'c-eur')
    expect(e.lines[1]).toMatchObject({
      account: 'usd',
      side: 'debit',
      value: '920.00',
      amount: '1000.00',
    })
    const draft = expertDraft(e, f, (a) => a === 'usd')
    expect(draft.splits[1]).toMatchObject({ value: '920.00', amount: '1000.00' })
    const off = { ...e, lines: [e.lines[0]!, { ...e.lines[1]!, value: '900.00' }] }
    expect(imbalance(off)).toBe('-20')
  })
})
