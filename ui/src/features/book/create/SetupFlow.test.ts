import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { KuduCashError } from '@/api/errors'
import { resetToasts } from '@/design-system/components/toast'
import { failWith, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'
import {
  createdDto,
  fillPassphrase,
  mountSetup as setup,
  PASSPHRASE,
  toProtection,
} from './testing'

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
    localStorage.setItem('kuducash.prefs.v1', JSON.stringify({ language: 'de', formats: 'de-DE' }))
    await setup('desktop')
    expect(screen.getByText('Schritt 1 von 4: Ihr Buch')).toBeTruthy()
    const name = screen.getByLabelText<HTMLInputElement>('Name')
    expect(name.value).toBe('Meine Finanzen')
    expect(document.activeElement).toBe(name)
    expect(screen.getByRole<HTMLInputElement>('combobox', { name: 'Hauptwährung' }).value).toBe(
      'EUR — Euro',
    )
    await settle()
    expect(screen.getByText('/home/anna/Dokumente')).toBeTruthy()
    expect(screen.getByText('Gespeichert als Meine Finanzen.kuducash')).toBeTruthy()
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

  it('FEAT-BOOK-CREATE-AC4: protected creation shows the recovery-key step; unprotected goes to step 3 without it', async () => {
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
    expect(screen.getByText('Step 3 of 4: Your accounts')).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Which accounts do you have?' })).toBeTruthy()
    expect(JSON.parse(localStorage.getItem('kuducash.recent.v1') ?? '[]')).toEqual([
      expect.objectContaining({ path: '/home/anna/Dokumente/Meine Finanzen.kuducash' }),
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
    expect(screen.getByText('Step 3 of 4: Your accounts')).toBeTruthy()
    expect(shell.state.kind).toBe('start')
    expect(sessionStorage.getItem('kuducash.web.book.v1')).toBe('Meine Finanzen.kuducash')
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
        "KuduCash can't write to this folder. Choose another folder, or check its permissions.",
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
        throw new KuduCashError('session.missing')
      },
      create_defaults: () => ({ folder: '/home/anna/Documents' }),
      preview_book_file: (r) => ({ file_name: `${r.name}.kuducash` }),
      keychain_available: () => ({ available: true }),
    },
  })
}
