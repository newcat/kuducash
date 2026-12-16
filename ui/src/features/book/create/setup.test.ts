// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { currencyOptions } from './currencies'
import { beforeCreation, canGoBack, next, previous, stepNumber, type SetupContext } from './setup'

const ctx = (over: Partial<SetupContext> = {}): SetupContext => ({
  recoveryKey: false,
  accountsCreated: false,
  ...over,
})

describe('setup steps', () => {
  it('FEAT-BOOK-CREATE-AC4: a protected book goes through the recovery-key step, an unprotected one skips it', () => {
    expect(next('book', ctx())).toBe('protection')
    expect(next('protection', ctx({ recoveryKey: true }))).toBe('recovery')
    expect(next('protection', ctx())).toBe('accounts')
    expect(next('recovery', ctx())).toBe('accounts')
    expect(next('accounts', ctx())).toBe('categories')
    expect(next('categories', ctx())).toBeNull()
  })

  it('decision 12: no Back across creation or created accounts', () => {
    expect(canGoBack('book', ctx())).toBe(false)
    expect(canGoBack('protection', ctx())).toBe(true)
    expect(previous('protection')).toBe('book')
    expect(canGoBack('recovery', ctx())).toBe(false)
    expect(canGoBack('accounts', ctx())).toBe(false)
    expect(canGoBack('categories', ctx())).toBe(true)
    expect(canGoBack('categories', ctx({ accountsCreated: true }))).toBe(false)
  })

  it('numbers the steps of four; recovery counts as step 2', () => {
    expect(
      ['book', 'protection', 'recovery', 'accounts', 'categories'].map((s) =>
        stepNumber(s as never),
      ),
    ).toEqual([1, 2, 2, 3, 4])
    expect(beforeCreation('protection')).toBe(true)
    expect(beforeCreation('recovery')).toBe(false)
  })

  it('currency options show code and name in the UI language, sorted by name', () => {
    const de = currencyOptions('de')
    expect(de.find((o) => o.value === 'EUR')?.label).toBe('EUR — Euro')
    expect(de.find((o) => o.value === 'USD')?.label).toBe('USD — US-Dollar')
    const names = de.map((o) => o.label.split(' — ')[1] ?? o.label)
    expect(names).toEqual([...names].sort(new Intl.Collator('de').compare))
  })
})
