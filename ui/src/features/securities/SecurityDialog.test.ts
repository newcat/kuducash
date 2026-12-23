import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it } from 'vitest'
import type { CommodityDto, CreatedSecurityDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { usePrefsStore } from '@/stores/prefs'
import { KuduCashError } from '@/api/errors'
import { failWith } from '@/test/book'
import { held, settle } from '@/test/dom'
import { mountComponent } from '@/test/mount'
import { expectNoForbiddenTerm } from '@/test/terms'
import SecurityDialog from './SecurityDialog.vue'
import { commodity, ISIN_ONLY, securityHandlers, VWCE } from './testing'

afterEach(() => {
  cleanup()
  localStorage.clear()
})

const NEW = commodity({ id: 'c-new', symbol: 'NEW', name: 'New fund' })
const created: CreatedSecurityDto = { security: NEW, account: null }
const createOk: MockHandlers = { create_security: () => ({ value: created, seq: 1 }) }
const updateOk: MockHandlers = { update_security: () => ({ seq: 1, security: NEW }) }

async function open(
  over: MockHandlers = {},
  props: { security?: CommodityDto; withAccount?: boolean } = {},
  securities?: CommodityDto[],
) {
  return await mountComponent(SecurityDialog, {
    props: { withAccount: true, ...props },
    handlers: securityHandlers({ ...createOk, ...updateOk, ...over }, securities),
  })
}

const dialog = () => screen.getByRole('dialog')
const field = (label: string) => within(dialog()).getByLabelText<HTMLInputElement>(label)
const queryField = (label: string) => within(dialog()).queryByLabelText(label)
const button = (name: string) => within(dialog()).getByRole('button', { name })
async function type(label: string, text: string) {
  await userEvent.clear(field(label))
  if (text !== '') await userEvent.type(field(label), text)
  await settle()
}
async function click(el: Element) {
  await userEvent.click(el)
  await settle()
}
const save = () => click(button('Add security'))
type Client = Awaited<ReturnType<typeof open>>['client']
const requests = (client: Client, name: string) =>
  client.calls.filter((c) => c.name === name).map((c) => c.request)
/** The messages of the field `label`, through its description. */
const describedBy = (label: string) =>
  (field(label).getAttribute('aria-describedby') ?? '')
    .split(' ')
    .map((id) => document.getElementById(id)?.textContent.trim() ?? '')
    .join(' ')

describe('adding a security', () => {
  it('FEAT-COMMODITIES-AC4: a name and an ISIN are enough, and Enter saves', async () => {
    const view = await open()
    await type('Name', 'Vanguard FTSE All-World')
    await userEvent.type(field('ISIN'), 'ie00 bk5b qt80{Enter}')
    await settle()
    expect(requests(view.client, 'create_security')).toEqual([
      {
        draft: {
          name: 'Vanguard FTSE All-World',
          isin: 'ie00 bk5b qt80',
          symbol: null,
          namespace: null,
          scale: 4,
        },
        account: { name: 'Vanguard FTSE All-World', parent: 'a-broker' },
      },
    ])
    expect(view.emitted().created).toEqual([[created]])
  })

  it('explains the fields in plain language', async () => {
    await open()
    expect(describedBy('ISIN')).toContain('12 characters, on your broker statement')
    expect(describedBy('Symbol')).toContain('The short trading code, such as VWCE')
    expect(dialog().textContent).toContain(
      "Each security needs its own account, so that the account's balance is a number of shares.",
    )
    expectNoForbiddenTerm(dialog().textContent)
  })

  it('FEAT-COMMODITIES-AC5: errors show at the fields, and nothing is sent', async () => {
    const { client } = await open()
    await save()
    expect(describedBy('Name')).toContain('Enter a name.')
    expect(describedBy('ISIN')).toContain('Enter an ISIN or a symbol.')
    expect(document.activeElement).toBe(field('Name'))
    expect(requests(client, 'create_security')).toEqual([])
  })

  it('FEAT-COMMODITIES-AC5: a wrong check digit shows at ISIN until it is changed', async () => {
    await open({ create_security: failWith('price_lookup.invalid_isin') })
    await type('Name', 'Acme')
    await type('ISIN', 'IE00BK5BQT81')
    await save()
    expect(describedBy('ISIN')).toContain("That isn't a valid ISIN.")
    expect(document.activeElement).toBe(field('ISIN'))
    await type('ISIN', 'IE00BK5BQT80')
    expect(describedBy('ISIN')).not.toContain("That isn't a valid ISIN.")
  })

  it('FEAT-COMMODITIES-AC7: an ISIN already in use warns, and saving still works', async () => {
    const { client } = await open()
    await type('Name', 'Acme')
    await type('ISIN', 'ie00bk5bqt80')
    const warning = within(dialog()).getByText(
      'You already have Vanguard FTSE All-World with this ISIN.',
    )
    expect(warning.closest('[aria-live="polite"]')).not.toBeNull()
    await save()
    expect(requests(client, 'create_security')).toHaveLength(1)
  })

  it('FEAT-COMMODITIES-AC7: a duplicate symbol names the security at Symbol', async () => {
    await open({ create_security: failWith('money.duplicate_commodity') })
    await type('Name', 'Acme')
    await type('Symbol', 'vwce')
    await click(button('More'))
    await type('Exchange', 'Xetra')
    await save()
    expect(describedBy('Symbol')).toContain(
      'You already have Vanguard FTSE All-World with the symbol VWCE. Use another symbol or exchange.',
    )
    expect(document.activeElement).toBe(field('Symbol'))
  })

  it('FEAT-COMMODITIES-AC9: a taken account name shows at Account name', async () => {
    const view = await open({ create_security: failWith('account.duplicate_name') })
    await type('Name', 'World')
    await type('Symbol', 'W')
    await save()
    expect(describedBy('Account name')).toContain("There's already an account called 'World' here.")
    expect(document.activeElement).toBe(field('Account name'))
    expect(view.emitted().created).toBeUndefined()
  })

  it('FEAT-COMMODITIES-AC9: the account name is checked while typing', async () => {
    const { client } = await open({ account_name_free: () => false })
    await type('Name', 'World')
    expect(describedBy('Account name')).toContain("There's already an account called 'World' here.")
    expect(requests(client, 'account_name_free').at(-1)).toEqual({
      name: 'World',
      parent: 'a-broker',
      except: null,
    })
  })

  it('FEAT-COMMODITIES-AC9: without the tick, only the security is created', async () => {
    const { client } = await open()
    await type('Name', 'Acme')
    await type('Symbol', 'ACME')
    await click(field('Create an account to track what you own'))
    expect(queryField('Account name')).toBeNull()
    expect(queryField('Inside')).toBeNull()
    await save()
    expect(requests(client, 'create_security')).toMatchObject([{ account: null }])
  })

  it('FEAT-COMMODITIES-AC9: an emptied Account name is asked for, and nothing is sent', async () => {
    const { client } = await open()
    await type('Name', 'Acme')
    await type('Symbol', 'ACME')
    await type('Account name', '')
    await save()
    expect(describedBy('Account name')).toContain('Enter a name.')
    expect(document.activeElement).toBe(field('Account name'))
    expect(requests(client, 'create_security')).toEqual([])
  })

  it('shows an error about the account at the form while the box is unticked', async () => {
    await open({ create_security: failWith('account.duplicate_name') })
    await type('Name', 'Acme')
    await type('Symbol', 'ACME')
    await click(field('Create an account to track what you own'))
    await save()
    expect(
      within(dialog()).getByText("There's already an account called 'Acme' here."),
    ).toBeTruthy()
  })

  it('the account name follows Name until it is edited', async () => {
    await open()
    await type('Name', 'Acme')
    expect(field('Account name').value).toBe('Acme')
    await type('Account name', 'My Acme')
    await type('Name', 'Acme Corp')
    expect(field('Account name').value).toBe('My Acme')
  })

  it('FEAT-COMMODITIES-AC10: Inside starts with the parent of most Investment accounts', async () => {
    await open()
    expect(field('Inside').value).toBe('My broker')
  })

  it('FEAT-COMMODITIES-AC11: from another dialog there is no account section', async () => {
    const { client } = await open({}, { withAccount: false })
    expect(queryField('Create an account to track what you own')).toBeNull()
    expect(queryField('Account name')).toBeNull()
    await type('Name', 'Acme')
    await type('Symbol', 'ACME')
    await save()
    expect(requests(client, 'create_security')).toMatchObject([{ account: null }])
  })

  it('keeps More closed in plain mode, and opens it for an error inside', async () => {
    await open()
    expect(button('More').getAttribute('aria-expanded')).toBe('false')
    expect(queryField('Exchange')).toBeNull()
    await type('Name', 'Acme')
    await type('Symbol', 'ACME')
    await click(button('More'))
    await type('Exchange', 'currency')
    await click(button('More'))
    await save()
    expect(describedBy('Exchange')).toContain(
      'This name is reserved for currencies. Choose another one.',
    )
    expect(document.activeElement).toBe(field('Exchange'))
  })

  it('opens More for an error at Decimal places from the core', async () => {
    await open({ create_security: failWith('money.invalid_scale') })
    await type('Name', 'Acme')
    await type('Symbol', 'ACME')
    await save()
    expect(describedBy('Decimal places')).toContain("That number of decimal places isn't possible.")
  })

  it('shows the fields of More in expert mode', async () => {
    await open()
    usePrefsStore().set('expert', true)
    await settle()
    expect(field('Exchange')).toBeTruthy()
    expect(field('Decimal places').value).toBe('4')
  })

  it('keeps everything typed when saving fails', async () => {
    const view = await open({ create_security: failWith('client.network') })
    await type('Name', 'Acme')
    await type('Symbol', 'ACME')
    await save()
    expect(dialog().textContent).toContain("KuduCash can't reach its server.")
    expect(field('Name').value).toBe('Acme')
    expect(field('Symbol').value).toBe('ACME')
    expect(view.emitted().close).toBeUndefined()
  })
})

describe('closing while it saves', () => {
  const tryToClose = async () => {
    await userEvent.keyboard('{Escape}')
    await click(button('Cancel'))
    await click(button('Close'))
  }

  it('is ignored, so the new security still arrives', async () => {
    const answer = held<{ value: CreatedSecurityDto; seq: number }>()
    const view = await open({ create_security: () => answer.promise })
    await type('Name', 'Acme')
    await type('Symbol', 'ACME')
    await save()
    await tryToClose()
    expect(view.emitted().close).toBeUndefined()
    answer.resolve({ value: created, seq: 1 })
    await settle()
    expect(view.emitted().created).toEqual([[created]])
  })

  it('works again after a failed save', async () => {
    const answer = held<never>()
    const view = await open({ create_security: () => answer.promise })
    await type('Name', 'Acme')
    await type('Symbol', 'ACME')
    await save()
    await tryToClose()
    answer.reject(new KuduCashError('client.network'))
    await settle()
    expect(view.emitted().close).toBeUndefined()
    await click(button('Cancel'))
    expect(view.emitted().close).toHaveLength(1)
  })
})

describe('editing a security', () => {
  const submit = () => click(button('Save'))

  it('FEAT-COMMODITIES-AC13: the symbol keeps following the ISIN', async () => {
    const view = await open({}, { security: ISIN_ONLY })
    expect(screen.getByRole('dialog', { name: 'Edit security' })).toBeTruthy()
    expect(queryField('Create an account to track what you own')).toBeNull()
    expect(field('Symbol').value).toBe('')
    await type('ISIN', 'IE00B3RBWM25')
    await submit()
    expect(requests(view.client, 'update_security')).toEqual([
      {
        id: ISIN_ONLY.id,
        draft: {
          name: ISIN_ONLY.name,
          isin: 'IE00B3RBWM25',
          symbol: null,
          namespace: null,
          scale: 4,
        },
      },
    ])
    expect(view.emitted().saved).toEqual([[NEW]])
  })

  it('closes without sending anything when nothing changed', async () => {
    const view = await open({}, { security: VWCE })
    await submit()
    expect(requests(view.client, 'update_security')).toEqual([])
    expect(view.emitted().close).toHaveLength(1)
  })

  it('FEAT-COMMODITIES-AC14: names the transactions that need more decimal places', async () => {
    const dates = ['2026-01-05', '2026-02-05', '2026-03-05', '2026-04-05', '2026-05-05']
    const { client } = await open(
      {
        update_security: failWith('money.scale_decrease_blocked'),
        security_scale_check: () => ({
          transactions: 7,
          first: dates.map((date, i) => ({ date, description: `Buy ${String(i + 1)}` })),
        }),
      },
      { security: VWCE },
    )
    await click(button('More'))
    await type('Decimal places', '2')
    await submit()
    expect(requests(client, 'security_scale_check')).toEqual([{ id: VWCE.id, scale: 2 }])
    expect(describedBy('Decimal places')).toContain('7 transactions need more decimal places.')
    const rows = within(dialog()).getAllByRole('listitem')
    expect(rows).toHaveLength(5)
    expect(rows[0]?.querySelector('time')?.getAttribute('datetime')).toBe('2026-01-05')
    expect(rows[4]?.textContent).toContain('Buy 5')
    expect(rows[0]?.closest('[aria-live="polite"]')).not.toBeNull()
    await type('Decimal places', '4')
    expect(within(dialog()).queryAllByRole('listitem')).toEqual([])
  })

  it('FEAT-COMMODITIES-AC22: names the account whose statement balance does not fit', async () => {
    await open(
      {
        update_security: failWith('security.statement_needs_places', { account: 'a-world' }),
      },
      { security: VWCE },
    )
    await click(button('More'))
    await type('Decimal places', '2')
    await submit()
    expect(describedBy('Decimal places')).toContain(
      'The statement balance of World needs more decimal places.',
    )
  })
})
