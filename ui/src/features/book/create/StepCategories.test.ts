import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { windowTitle } from '@/shell/title'
import { mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import { mountSetup, toAccounts, toProtection } from './testing'

const item = (name: string) => screen.getByRole('treeitem', { name })

async function toCategories(over = {}) {
  const m = await toAccounts(over)
  await userEvent.click(screen.getByRole('button', { name: /^(Continue|Weiter)$/ }))
  await settle()
  return m
}

describe('setup step 4: categories, and after setup', () => {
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

  it('FEAT-BOOK-CREATE-AC8: Everyday with Education and Leisure unchecked sends every other slug, no Leisure children', async () => {
    const { client } = await toCategories()
    expect(
      screen.getByRole('radio', { name: 'Everyday (recommended)' }).getAttribute('aria-checked'),
    ).toBe('true')
    expect(item('Hobbies').getAttribute('aria-checked')).toBe('true')
    await userEvent.click(item('Education'))
    await userEvent.click(item('Leisure'))
    expect(item('Hobbies').getAttribute('aria-checked')).toBe('false')
    expect(item('Holidays').getAttribute('aria-checked')).toBe('false')
    await userEvent.click(screen.getByRole('button', { name: 'Finish' }))
    await settle()
    const calls = client.calls.filter((c) => c.name === 'set_up_categories')
    expect(calls).toHaveLength(1)
    expect(calls[0]?.request).toEqual({
      template: 'everyday',
      categories: [
        { slug: 'salary', name: 'Salary' },
        { slug: 'other_income', name: 'Other income' },
        { slug: 'housing', name: 'Housing' },
        { slug: 'rent_mortgage', name: 'Rent or mortgage' },
        { slug: 'food', name: 'Food' },
        { slug: 'groceries', name: 'Groceries' },
        { slug: 'other_spending', name: 'Other spending' },
      ],
    })
  })

  it('checking a child again checks its parent; Space toggles and arrows move', async () => {
    await toCategories()
    await userEvent.click(item('Leisure'))
    await userEvent.click(item('Hobbies'))
    expect(item('Leisure').getAttribute('aria-checked')).toBe('true')
    expect(item('Holidays').getAttribute('aria-checked')).toBe('false')
    item('Salary').focus()
    await userEvent.keyboard('{ArrowDown}')
    expect(document.activeElement).toBe(item('Other income'))
    await userEvent.keyboard(' ')
    expect(item('Other income').getAttribute('aria-checked')).toBe('false')
  })

  it('FEAT-BOOK-CREATE-AC9: German UI sends German category names', async () => {
    localStorage.setItem('ocash.prefs.v1', JSON.stringify({ language: 'de', formats: 'de-DE' }))
    const { client } = await toCategories()
    expect(screen.getByRole('heading', { name: 'Mit einigen Kategorien beginnen?' })).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Fertig' }))
    await settle()
    const sent = client.calls.find((c) => c.name === 'set_up_categories')?.request
    expect(sent).toMatchObject({
      categories: expect.arrayContaining([
        { slug: 'salary', name: 'Gehalt' },
        { slug: 'groceries', name: 'Lebensmittel' },
        { slug: 'education', name: 'Bildung' },
      ]) as unknown,
    })
  })

  it('Minimal previews its own template; None and Skip finish without categories', async () => {
    const { client, shell } = await toCategories()
    await userEvent.click(screen.getByRole('radio', { name: 'Minimal' }))
    await settle()
    expect(screen.queryByRole('treeitem', { name: 'Food' })).toBeNull()
    expect(item('Housing')).toBeTruthy()
    await userEvent.click(screen.getByRole('radio', { name: 'None' }))
    await settle()
    expect(screen.queryAllByRole('treeitem')).toHaveLength(0)
    await userEvent.click(screen.getByRole('button', { name: 'Finish' }))
    await settle()
    expect(client.calls.some((c) => c.name === 'set_up_categories')).toBe(false)
    expect(shell.state.kind).toBe('open')
  })

  it('decision 12: step 4 offers no Back to step 3 after accounts were created; after Skip it does', async () => {
    await toCategories()
    expect(screen.queryByRole('button', { name: 'Back' })).toBeNull()
    cleanup()
    await toAccounts()
    await userEvent.type(screen.getAllByLabelText('Name')[1]!, ' box')
    await userEvent.click(screen.getByRole('button', { name: 'Skip' }))
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Back' }))
    await settle()
    // The rows are as they were.
    expect(screen.getAllByLabelText<HTMLInputElement>('Name').map((n) => n.value)).toEqual([
      'Checking',
      'Cash box',
    ])
  })

  it('FEAT-BOOK-CREATE-AC11: Finish opens Overview, toasts "Your book is ready.", title "<name> — ocash"', async () => {
    const { router, shell } = await toCategories()
    await userEvent.click(screen.getByRole('button', { name: 'Finish' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/overview')
    expect(useToast().toasts.value.map((t) => t.text)).toContain('Your book is ready.')
    expect(windowTitle(shell.state)).toBe('Meine Finanzen — ocash')
    expect(document.title).toContain('Meine Finanzen — ocash')
  })

  it('FEAT-BOOK-CREATE-AC10: leaving after step 2 and reopening the book shows no setup flow', async () => {
    await toAccounts()
    cleanup()
    // The book was created and is open in this window; a reload finds it.
    const { router } = await mountShell({
      mode: 'desktop',
      path: '/start/create',
      handlers: openBookHandlers(),
    })
    await settle()
    expect(router.currentRoute.value.path).toBe('/overview')
    expect(screen.queryByText(/Step \d of 4/)).toBeNull()
  })

  it('FEAT-BOOK-CREATE-AC18: the whole flow completes with keyboard only; every field has a visible label', async () => {
    const { shell, client } = await mountSetup('desktop')
    const labelled = () => {
      for (const input of document.querySelectorAll('main input, section input')) {
        if (input.getAttribute('role') === 'combobox') continue
        expect(document.querySelector(`label[for="${input.id}"]`)?.textContent.trim()).toBeTruthy()
      }
    }
    labelled()
    // Step 1: the name has focus; Enter continues.
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(screen.getByText('Step 2 of 4: Protection')).toBeTruthy()
    labelled()
    // Step 2: arrows choose "Don't protect", Enter creates.
    screen.getByRole('radio', { name: 'Protect with a passphrase (recommended)' }).focus()
    await userEvent.keyboard('{ArrowDown}')
    await settle()
    await userEvent.tab()
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(client.calls.some((c) => c.name === 'create_book')).toBe(true)
    // Step 3: Enter in a name continues.
    expect(screen.getByText('Step 3 of 4: Your accounts')).toBeTruthy()
    labelled()
    await userEvent.keyboard('{Enter}')
    await settle()
    // Step 4: Tab reaches the tree, Space unchecks, then Finish.
    expect(screen.getByText('Step 4 of 4: Categories')).toBeTruthy()
    item('Salary').focus()
    await userEvent.keyboard(' ')
    await userEvent.tab()
    expect(document.activeElement?.textContent).toContain('Housing')
    while (document.activeElement?.textContent.trim() !== 'Finish') await userEvent.tab()
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(shell.state.kind).toBe('open')
  })

  it('FEAT-BOOK-CREATE-AC19: no forbidden term in setup flow texts; "Starting balances" label used', async () => {
    const forbidden = [
      'debit',
      'credit',
      'split',
      'ledger',
      'journal',
      'equity',
      'placeholder',
      'commodity',
    ]
    const check = () => {
      const text = document.body.textContent.toLowerCase().replaceAll('credit card', '')
      for (const term of forbidden) expect(text, term).not.toContain(term)
    }
    const { client } = await mountSetup('desktop')
    check()
    await toProtection()
    check()
    await userEvent.click(screen.getByRole('radio', { name: "Don't protect this book" }))
    await userEvent.click(screen.getByRole('button', { name: 'Create book' }))
    await settle()
    check()
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    check()
    expect(client.calls.find((c) => c.name === 'set_up_accounts')?.request).toMatchObject({
      labels: { account_name: 'Starting balances' },
    })
  })
})
