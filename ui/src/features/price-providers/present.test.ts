// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { createKuduCashI18n } from '@/i18n'
import { deleteMessage, usedByText, type Translate } from './present'

const i18n = createKuduCashI18n('en')
const t: Translate = (key, params, plural) => i18n.global.t(key, params, plural)

describe('usedByText', () => {
  it('names securities and currencies, singular and plural', () => {
    expect(usedByText({ securities: 3, currencies: 0 }, t)).toBe('3 securities')
    expect(usedByText({ securities: 0, currencies: 1 }, t)).toBe('1 currency')
    expect(usedByText({ securities: 1, currencies: 2 }, t)).toBe('1 security and 2 currencies')
  })
  it('says "Not used" for none', () => {
    expect(usedByText({ securities: 0, currencies: 0 }, t)).toBe('Not used')
  })
})

describe('deleteMessage', () => {
  it('names the users and the consequences', () => {
    expect(deleteMessage('My bank', 3, 0, t)).toEqual({
      title: 'Delete the provider "My bank"?',
      consequence:
        "3 securities use it. Their prices stay. They'll have no provider until you choose another one. This can't be undone.",
    })
  })
  it('agrees with one user', () => {
    expect(deleteMessage('My bank', 0, 1, t).consequence.startsWith('1 currency uses it.')).toBe(
      true,
    )
  })
  it('leaves the users sentence out when nothing uses the provider', () => {
    expect(deleteMessage('My bank', 0, 0, t)).toEqual({
      title: 'Delete the provider "My bank"?',
      consequence: "This can't be undone.",
    })
  })
})
