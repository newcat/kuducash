// Test helpers for the setup flow; imported by tests only.
import { screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { OcashError } from '@/api/errors'
import type { CreateBookDto, StrengthDto, TemplateNodeDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { BOOK, mountShell, openBookHandlers, settle } from '@/test/shell'

export const PASSPHRASE = 'glacier tulip mortar violin'
export const KEY = '0C51-260Z-4RPK-8ET2-9585-EQK5-DHSQ-N0C8-HYB9-V95B-PAWW-1HYE-TQE0-NDFR'
const STRONG: StrengthDto = { score: 4, weak: false, warning: null, suggestions: [] }

/** A cut of the Everyday template: parents before children, as the core sends it. */
export const EVERYDAY: TemplateNodeDto[] = [
  { slug: 'salary', parent: null, class: 'income' },
  { slug: 'other_income', parent: null, class: 'income' },
  { slug: 'housing', parent: null, class: 'expense' },
  { slug: 'rent_mortgage', parent: 'housing', class: 'expense' },
  { slug: 'food', parent: null, class: 'expense' },
  { slug: 'groceries', parent: 'food', class: 'expense' },
  { slug: 'leisure', parent: null, class: 'expense' },
  { slug: 'hobbies', parent: 'leisure', class: 'expense' },
  { slug: 'holidays', parent: 'leisure', class: 'expense' },
  { slug: 'education', parent: null, class: 'expense' },
  { slug: 'other_spending', parent: null, class: 'expense' },
]
export const MINIMAL: TemplateNodeDto[] = [
  { slug: 'salary', parent: null, class: 'income' },
  { slug: 'housing', parent: null, class: 'expense' },
]

export const createdDto = (protectedBook: boolean): CreateBookDto => ({
  book: { ...BOOK, name: 'Meine Finanzen', encrypted: protectedBook },
  file_name: 'Meine Finanzen.ocash',
  recovery_key: protectedBook ? KEY : null,
})

/** The setup flow from the start state, with no book open yet. */
export async function mountSetup(mode: 'desktop' | 'web', over: MockHandlers = {}) {
  let opened = false
  const book = openBookHandlers()
  const handlers: MockHandlers = {
    ...book,
    book_overview: (r) => {
      if (!opened || !book.book_overview) throw new OcashError('session.missing')
      return book.book_overview(r)
    },
    list_books: () => ({ books: [] }),
    server_info: () => ({
      show_book_list: true,
      unlock_allowed: true,
      idle_timeout_minutes: 15,
      session_max_hours: 12,
    }),
    create_defaults: () => ({ folder: '/home/anna/Dokumente' }),
    preview_book_file: (r) => ({ file_name: `${r.name}.ocash` }),
    keychain_available: () => ({ available: true }),
    estimate_passphrase: () => STRONG,
    create_book: (r) => {
      opened = true
      return createdDto(r.protection.kind === 'passphrase')
    },
    set_up_accounts: (r) => ({ value: [], seq: r.rows.length }),
    set_up_categories: () => ({ value: [], seq: 2 }),
    starter_template: (r) => ({ nodes: r.template === 'everyday' ? EVERYDAY : MINIMAL }),
    ...over,
  }
  const m = await mountShell({ mode, handlers, path: '/start/create', webFile: null })
  await settle()
  return m
}

export const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))

export async function toProtection(): Promise<void> {
  await userEvent.click(screen.getByRole('button', { name: /^(Continue|Weiter)$/ }))
  await settle()
}

export async function fillPassphrase(): Promise<HTMLInputElement[]> {
  const first = screen.getByLabelText<HTMLInputElement>('Passphrase')
  const second = screen.getByLabelText<HTMLInputElement>(
    /^(Repeat passphrase|Passphrase wiederholen)$/,
  )
  await userEvent.type(first, PASSPHRASE)
  await userEvent.type(second, PASSPHRASE)
  await wait(200)
  await settle()
  return [first, second]
}

/** Steps 1 and 2 on desktop without protection: lands on step 3. */
export async function toAccounts(over: MockHandlers = {}) {
  const m = await mountSetup('desktop', over)
  await toProtection()
  await userEvent.click(
    screen.getByRole('radio', { name: /^(Don't protect this book|Dieses Buch nicht schützen)$/ }),
  )
  await userEvent.click(screen.getByRole('button', { name: /^(Create book|Buch anlegen)$/ }))
  await settle()
  return m
}
