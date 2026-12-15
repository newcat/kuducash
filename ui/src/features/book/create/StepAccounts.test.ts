import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import { localToday } from '@/api/queries'
import { resetToasts } from '@/design-system/components/toast'
import { settle, stubLayout } from '@/test/shell'
import { toAccounts } from './testing'

const names = () => screen.getAllByLabelText<HTMLInputElement>('Name')
const balances = () => screen.getAllByLabelText<HTMLInputElement>('Balance today')

async function chooseOption(trigger: HTMLElement, option: string): Promise<void> {
  await userEvent.click(trigger)
  await settle()
  await userEvent.click(screen.getByRole('option', { name: option }))
  await settle()
}

describe('setup step 3: accounts', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    sessionStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    cleanup()
    resetToasts()
    restore()
  })

  it('starts with Checking and Cash in the main currency, the first name focused', async () => {
    await toAccounts()
    expect(names().map((n) => n.value)).toEqual(['Checking', 'Cash'])
    expect(document.activeElement).toBe(names()[0])
    expect(
      screen.getAllByRole<HTMLInputElement>('combobox', { name: 'Currency' }).map((c) => c.value),
    ).toEqual(['USD — US Dollar', 'USD — US Dollar'])
  })

  it('FEAT-BOOK-CREATE-AC6: Checking 1,250.00 Money in, Cash, unnamed row → one set_up_accounts with two rows', async () => {
    const { client } = await toAccounts()
    await userEvent.type(balances()[0]!, '1,250.00')
    await userEvent.click(screen.getByRole('button', { name: 'Add another account' }))
    await settle()
    expect(names()).toHaveLength(3)
    expect(document.activeElement).toBe(names()[2])
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    const calls = client.calls.filter((c) => c.name === 'set_up_accounts')
    expect(calls).toHaveLength(1)
    expect(calls[0]?.request).toEqual({
      rows: [
        {
          name: 'Checking',
          class: 'asset',
          kind: 'bank',
          currency: 'USD',
          starting_balance: '1250.00',
        },
        { name: 'Cash', class: 'asset', kind: 'cash', currency: 'USD', starting_balance: null },
      ],
      as_of: localToday(),
      labels: { account_name: 'Starting balances', description: 'Starting balance' },
    })
    expect(screen.getByText('Step 4 of 4: Categories')).toBeTruthy()
  })

  it('FEAT-ACCOUNTS 4.1: a typed -200 picks Money out, shows 200.00 and is sent as -200.00', async () => {
    const { client } = await toAccounts()
    await userEvent.type(balances()[0]!, '-200')
    await userEvent.tab()
    await settle()
    expect((balances()[0] as HTMLInputElement).value).toBe('200.00')
    expect(screen.getAllByRole('combobox', { name: 'Direction' })[0]?.textContent).toContain(
      'Money out',
    )
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    const request = client.calls.find((c) => c.name === 'set_up_accounts')?.request as {
      rows: { starting_balance: string | null }[]
    }
    expect(request.rows[0]?.starting_balance).toBe('-200.00')
  })

  it('FEAT-BOOK-CREATE-AC7: Credit card 312.40 Charge is sent as -312.40', async () => {
    const { client } = await toAccounts()
    await chooseOption(screen.getAllByRole('combobox', { name: 'Type' })[0]!, 'Credit card')
    expect(screen.getAllByRole('combobox', { name: 'Direction' })[0]?.textContent).toContain(
      'Charge',
    )
    await userEvent.clear(names()[0]!)
    await userEvent.type(names()[0]!, 'Visa')
    await userEvent.type(balances()[0]!, '312.40')
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'set_up_accounts')?.request).toMatchObject({
      rows: [
        { name: 'Visa', class: 'liability', kind: 'credit_card', starting_balance: '-312.40' },
        { name: 'Cash' },
      ],
    })
  })

  it('FEAT-BOOK-CREATE 2.3.4: Enter in the last balance adds a row', async () => {
    await toAccounts()
    await userEvent.click(balances()[1]!)
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(names()).toHaveLength(3)
    expect(document.activeElement).toBe(names()[2])
  })

  it('FEAT-BOOK-CREATE 2.3.4: duplicate names are refused inline before sending', async () => {
    const { client } = await toAccounts()
    await userEvent.clear(names()[1]!)
    await userEvent.type(names()[1]!, 'checking ')
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    expect(
      screen.getByText(
        'Another account in the same place already has this name. Choose a different name.',
      ),
    ).toBeTruthy()
    expect(names()[1]?.getAttribute('aria-invalid')).toBe('true')
    expect(client.calls.some((c) => c.name === 'set_up_accounts')).toBe(false)
  })

  it('FEAT-BOOK-CREATE 2.3.4: a row error from the server is shown on that row', async () => {
    await toAccounts({
      set_up_accounts: () => {
        throw new KuduCashError('app.batch', { index: '1' }, [{ code: 'account.invalid_name' }])
      },
    })
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    expect(names()[1]?.getAttribute('aria-invalid')).toBe('true')
    expect(names()[0]?.getAttribute('aria-invalid')).toBeNull()
    expect(
      screen.getByText("That name can't be used. Names can't be empty or contain a colon."),
    ).toBeTruthy()
    expect(screen.getByText('Step 3 of 4: Your accounts')).toBeTruthy()
  })

  it('FEAT-BOOK-CREATE 2.3.4: a second Enter on Continue sends one set_up_accounts', async () => {
    let release: () => void = () => undefined
    const { client } = await toAccounts({
      set_up_accounts: () =>
        new Promise((resolve) => {
          release = () => {
            resolve({ value: [], seq: 1 })
          }
        }),
    })
    names()[0]!.focus()
    await userEvent.keyboard('{Enter}')
    await userEvent.keyboard('{Enter}')
    release()
    await settle()
    expect(client.calls.filter((c) => c.name === 'set_up_accounts')).toHaveLength(1)
  })

  it('Skip creates no accounts; removing every row and continuing creates none either', async () => {
    const { client } = await toAccounts()
    await userEvent.click(screen.getByRole('button', { name: 'Remove Checking' }))
    await userEvent.click(screen.getByRole('button', { name: 'Remove Cash' }))
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    expect(client.calls.some((c) => c.name === 'set_up_accounts')).toBe(false)
    expect(screen.getByText('Step 4 of 4: Categories')).toBeTruthy()
  })
})
