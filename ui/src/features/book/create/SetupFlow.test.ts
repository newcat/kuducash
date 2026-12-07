import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { OcashError } from '@/api/errors'
import type { CreateBookDto, StrengthDto } from '@/api/generated/types'
import type { MockHandlers } from '@/api/mock'
import { resetToasts } from '@/design-system/components/toast'
import { BOOK, failWith, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const PASSPHRASE = 'glacier tulip mortar violin'
const KEY = '0C51-260Z-4RPK-8ET2-9585-EQK5-DHSQ-N0C8-HYB9-V95B-PAWW-1HYE-TQE0-NDFR'
const STRONG: StrengthDto = { score: 4, weak: false, warning: null, suggestions: [] }

const createdDto = (protectedBook: boolean): CreateBookDto => ({
  book: { ...BOOK, name: 'Meine Finanzen', encrypted: protectedBook },
  file_name: 'Meine Finanzen.ocash',
  recovery_key: protectedBook ? KEY : null,
})

/** The setup flow from the start state, with no book open yet. */
async function setup(mode: 'desktop' | 'web', over: MockHandlers = {}) {
  let opened = false
  const book = openBookHandlers()
  const handlers: MockHandlers = {
    ...book,
    book_overview: (r) => {
      if (!opened) throw new OcashError('session.missing')
      return book.book_overview!(r)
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
    ...over,
  }
  const m = await mountShell({ mode, handlers, path: '/start/create', webFile: null })
  await settle()
  return m
}

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms))

async function toProtection(): Promise<void> {
  await userEvent.click(screen.getByRole('button', { name: /^(Continue|Weiter)$/ }))
  await settle()
}

async function fillPassphrase(): Promise<HTMLInputElement[]> {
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

describe('the setup flow, steps 1 and 2', () => {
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

  it('FEAT-BOOK-CREATE-AC1: de-DE desktop: German default name, EUR, Documents folder and file preview', async () => {
    localStorage.setItem('ocash.prefs.v1', JSON.stringify({ language: 'de', formats: 'de-DE' }))
    await setup('desktop')
    expect(screen.getByText('Schritt 1 von 4: Ihr Buch')).toBeTruthy()
    const name = screen.getByLabelText<HTMLInputElement>('Name')
    expect(name.value).toBe('Meine Finanzen')
    expect(document.activeElement).toBe(name)
    expect(screen.getByRole<HTMLInputElement>('combobox', { name: 'Hauptwährung' }).value).toBe(
      'EUR — Euro',
    )
    await wait(200)
    await settle()
    expect(screen.getByText('/home/anna/Dokumente')).toBeTruthy()
    expect(screen.getByText('Gespeichert als Meine Finanzen.ocash')).toBeTruthy()
  })

  it('FEAT-BOOK-CREATE 2: Change… takes the folder from the platform dialog; an empty name is refused', async () => {
    const { client } = await mountShellWithFolder('/media/usb')
    await userEvent.click(screen.getByRole('button', { name: 'Change…' }))
    await settle()
    expect(screen.getByText('/media/usb')).toBeTruthy()
    await userEvent.clear(screen.getByLabelText('Name'))
    await toProtection()
    expect(screen.getByText('Enter a name of up to 200 characters.')).toBeTruthy()
    expect(screen.getByText('Step 1 of 4: Your book')).toBeTruthy()
    expect(client.calls.some((c) => c.name === 'create_book')).toBe(false)
  })

  it('FEAT-BOOK-CREATE-AC3: Cancel in step 2 before creating calls no create_book', async () => {
    const { client, router } = await setup('desktop')
    await toProtection()
    expect(screen.getByText('Step 2 of 4: Protection')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await settle()
    expect(router.currentRoute.value.path).toBe('/start')
    expect(client.calls.some((c) => c.name === 'create_book')).toBe(false)
  })

  it('FEAT-BOOK-CREATE 2.1: Esc in step 2 leaves without creating; Back returns to step 1', async () => {
    const { client, router } = await setup('desktop')
    await toProtection()
    await userEvent.click(screen.getByRole('button', { name: 'Back' }))
    await settle()
    expect(screen.getByText('Step 1 of 4: Your book')).toBeTruthy()
    await toProtection()
    screen.getByLabelText('Passphrase').focus()
    await userEvent.keyboard('{Escape}')
    await settle()
    expect(router.currentRoute.value.path).toBe('/start')
    expect(client.calls.some((c) => c.name === 'create_book')).toBe(false)
  })

  it('FEAT-BOOK-CREATE-AC4: protected creation shows the recovery-key step; unprotected opens the book without it', async () => {
    const { client, shell } = await setup('desktop')
    await toProtection()
    await fillPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Create book' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'create_book')?.request).toEqual({
      folder: '/home/anna/Dokumente',
      name: 'My finances',
      // The test environment's Formats are en-US.
      default_currency: 'USD',
      protection: { kind: 'passphrase', passphrase: PASSPHRASE },
      remember: false,
    })
    expect(screen.getByRole('heading', { name: 'Save your recovery key' })).toBeTruthy()
    expect(screen.getByText('Step 2 of 4: Protection')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Back' })).toBeNull()
    expect(shell.state.kind).toBe('start')
    cleanup()

    const second = await setup('desktop')
    await toProtection()
    await userEvent.click(screen.getByRole('radio', { name: "Don't protect this book" }))
    await settle()
    expect(screen.queryByLabelText('Passphrase')).toBeNull()
    await userEvent.click(screen.getByRole('button', { name: 'Create book' }))
    await settle()
    expect(second.client.calls.find((c) => c.name === 'create_book')?.request).toMatchObject({
      protection: { kind: 'none' },
      remember: false,
    })
    expect(screen.queryByRole('heading', { name: 'Save your recovery key' })).toBeNull()
    expect(second.shell.state).toMatchObject({
      kind: 'open',
      book: { name: 'Meine Finanzen', encrypted: false },
    })
    expect(second.shell.target).toEqual({
      mode: 'desktop',
      path: '/home/anna/Dokumente/Meine Finanzen.ocash',
      name: 'Meine Finanzen',
    })
    expect(JSON.parse(localStorage.getItem('ocash.recent.v1') ?? '[]')).toEqual([
      expect.objectContaining({ path: '/home/anna/Dokumente/Meine Finanzen.ocash' }),
    ])
  })

  it("FEAT-BOOK-CREATE-AC5: web: no Don't protect, no Remember, no Location", async () => {
    const { client, shell } = await setup('web')
    expect(screen.queryByText('Location')).toBeNull()
    expect(screen.queryByRole('button', { name: 'Change…' })).toBeNull()
    await toProtection()
    expect(screen.queryByRole('radio', { name: "Don't protect this book" })).toBeNull()
    expect(
      screen.getByRole('radio', { name: 'Protect with a passphrase (recommended)' }),
    ).toBeTruthy()
    expect(screen.queryByRole('checkbox', { name: 'Remember on this device' })).toBeNull()
    await fillPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Create book' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'create_book')?.request).toMatchObject({
      folder: null,
      remember: false,
    })
    expect(
      client.calls.some((c) => ['create_defaults', 'preview_book_file'].includes(c.name)),
    ).toBe(false)
    // The recovery key is shown, then the book opens.
    const step = screen.getByRole('heading', { name: 'Save your recovery key' }).closest('section')!
    await userEvent.click(within(step).getByRole('button', { name: 'Skip for now' }))
    await settle()
    const skip = screen.queryByRole('button', { name: 'Skip anyway' })
    if (skip) await userEvent.click(skip)
    await settle()
    expect(shell.state.kind).toBe('open')
    expect(sessionStorage.getItem('ocash.web.book.v1')).toBe('Meine Finanzen.ocash')
  })

  it('FEAT-BOOK-CREATE 2.3: Remember on this device is sent on desktop', async () => {
    const { client } = await setup('desktop')
    await toProtection()
    await fillPassphrase()
    await userEvent.click(screen.getByRole('checkbox', { name: 'Remember on this device' }))
    await userEvent.click(screen.getByRole('button', { name: 'Create book' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'create_book')?.request).toMatchObject({
      remember: true,
    })
  })

  it('FEAT-BOOK-CREATE 2.3: folder error from create_book shows inline and stays on the step', async () => {
    await setup('desktop', { create_book: failWith('storage.folder_not_writable') })
    await toProtection()
    await fillPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Create book' }))
    await settle()
    expect(
      screen.getByText(
        "ocash can't write to this folder. Choose another folder, or check its permissions.",
      ),
    ).toBeTruthy()
    expect(screen.getByText('Step 2 of 4: Protection')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Create book' }).hasAttribute('disabled')).toBe(false)
  })

  it('FEAT-BOOK-CREATE 2.3: a second Enter on Create book sends one request', async () => {
    let release: () => void = () => undefined
    const { client } = await setup('desktop', {
      create_book: () =>
        new Promise((resolve) => {
          release = () => {
            resolve(createdDto(true))
          }
        }),
    })
    await toProtection()
    const [, second] = await fillPassphrase()
    second!.focus()
    await userEvent.keyboard('{Enter}')
    await userEvent.keyboard('{Enter}')
    release()
    await settle()
    expect(client.calls.filter((c) => c.name === 'create_book')).toHaveLength(1)
  })

  it('NFR-SECURITY-AC20: passphrase fields are empty after create_book, and the secret is stored nowhere', async () => {
    let fields: HTMLInputElement[] = []
    let during: string[] = []
    const { shell, router } = await setup('desktop', {
      create_book: () => {
        during = fields.map((f) => f.value)
        return createdDto(false)
      },
    })
    await toProtection()
    fields = await fillPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Create book' }))
    await settle()
    expect(during).toEqual(['', ''])
    const stored = (st: Storage) =>
      Object.keys(st)
        .map((k) => st.getItem(k) ?? '')
        .join('\n')
    for (const place of [
      JSON.stringify(shell.$state),
      router.currentRoute.value.fullPath,
      stored(localStorage),
      stored(sessionStorage),
    ])
      expect(place).not.toContain(PASSPHRASE)
  })
})

async function mountShellWithFolder(chosen: string) {
  const book = openBookHandlers()
  return mountShell({
    mode: 'desktop',
    path: '/start/create',
    platform: { chooseFolder: () => Promise.resolve(chosen) },
    handlers: {
      ...book,
      book_overview: () => {
        throw new OcashError('session.missing')
      },
      create_defaults: () => ({ folder: '/home/anna/Documents' }),
      preview_book_file: (r) => ({ file_name: `${r.name}.ocash` }),
      keychain_available: () => ({ available: true }),
    },
  })
}
