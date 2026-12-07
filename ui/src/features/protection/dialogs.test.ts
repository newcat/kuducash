import { cleanup, screen, within } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { OcashError } from '@/api/errors'
import { afterEach, beforeEach, describe, expect, it } from 'vitest'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { discardRequest } from '@/shell/session'
import { useDraftsStore } from '@/stores/drafts'
import { settle, stubLayout } from '@/test/shell'
import {
  fillNewPassphrase,
  finishRecoveryStep,
  KEY,
  mountProtection,
  NEW_PASSPHRASE,
  PASSPHRASE,
} from './testing'

const focused = (): Element => document.activeElement ?? document.body
const toastTexts = () => useToast().toasts.value.map((x) => x.text)
const dialog = (name: string) => screen.getByRole('dialog', { name })
const current = () => screen.getByLabelText<HTMLInputElement>('Current passphrase or recovery key')

describe('protection dialogs', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    sessionStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    discardRequest.value?.answer(false)
    cleanup()
    resetToasts()
    restore()
  })

  it('FEAT-BOOK-ENCRYPTION-AC1: Protect runs protect_book then the recovery step then the toast', async () => {
    const { client, shell } = await mountProtection({ encrypted: false })
    expect(
      screen.getByText("This book isn't protected. Anyone with access to the file can read it."),
    ).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Protect with a passphrase…' }))
    await settle()
    expect(dialog('Protect with a passphrase')).toBeTruthy()
    expect(screen.queryByRole('checkbox', { name: /unprotected backup/ })).toBeNull()
    await fillNewPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Protect book' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'protect_book')?.request).toEqual({
      passphrase: NEW_PASSPHRASE,
      delete_backups: false,
    })
    expect(within(dialog('Save your recovery key')).getByText(KEY, { exact: false })).toBeTruthy()
    await finishRecoveryStep()
    expect(toastTexts()).toContain('Your book is now protected.')
    expect(shell.state).toMatchObject({ kind: 'open', book: { encrypted: true } })
    expect(screen.getByText('Protected with a passphrase.')).toBeTruthy()
  })

  it('FEAT-BOOK-ENCRYPTION-AC2: the delete-backups checkbox appears with the count and is sent as chosen', async () => {
    const { client } = await mountProtection({
      encrypted: false,
      handlers: { unprotected_backups: () => ({ count: 2 }) },
    })
    await userEvent.click(screen.getByRole('button', { name: 'Protect with a passphrase…' }))
    await settle()
    const box = screen.getByRole('checkbox', { name: 'Delete 2 unprotected backups made by ocash' })
    expect(box.getAttribute('aria-checked')).toBe('true')
    expect(screen.getByText('They contain the same data without protection.')).toBeTruthy()
    await userEvent.click(box)
    await fillNewPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Protect book' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'protect_book')?.request).toMatchObject({
      delete_backups: false,
    })
  })

  it('FEAT-BOOK-ENCRYPTION-AC3: a verify failure shows the error inline with a next step and the dialog stays', async () => {
    await mountProtection({
      encrypted: false,
      handlers: {
        protect_book: () => {
          throw new OcashError('storage.rewrite_verify_failed')
        },
      },
    })
    await userEvent.click(screen.getByRole('button', { name: 'Protect with a passphrase…' }))
    await settle()
    await fillNewPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Protect book' }))
    await settle()
    expect(
      screen.getByText(
        "The new copy of your book didn't check out, so your book was left unchanged. Run Check book, then try again.",
      ),
    ).toBeTruthy()
    expect(dialog('Protect with a passphrase')).toBeTruthy()
    expect(screen.getByLabelText<HTMLInputElement>('Passphrase').value).toBe('')
  })

  it('FEAT-BOOK-ENCRYPTION-AC4: not enough space shows the free-space message with the size', async () => {
    await mountProtection({
      encrypted: false,
      handlers: {
        protect_book: () => {
          throw new OcashError('app.not_enough_space', { size: '52400000' })
        },
      },
    })
    await userEvent.click(screen.getByRole('button', { name: 'Protect with a passphrase…' }))
    await settle()
    await fillNewPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Protect book' }))
    await settle()
    expect(
      screen.getByText(
        "There isn't enough free space next to your book. Free up about 52.4 MB and try again.",
      ),
    ).toBeTruthy()
  })

  it('FEAT-BOOK-ENCRYPTION-AC7: wrong current passphrase errors inline; right one opens the confirmation with Cancel focused', async () => {
    const { client } = await mountProtection()
    await userEvent.click(screen.getByRole('button', { name: 'Change passphrase…' }))
    await settle()
    await userEvent.type(current(), 'wrong')
    await fillNewPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    expect(
      screen.getByText(
        "That passphrase or recovery key doesn't open this book. Check it and try again.",
      ),
    ).toBeTruthy()
    expect(client.calls.some((c) => c.name === 'change_passphrase')).toBe(false)
    await userEvent.type(current(), PASSPHRASE)
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    const confirm = screen.getByRole('alertdialog', { name: 'Change passphrase?' })
    expect(confirm.textContent).toContain(
      "Your current recovery key stops working, and you'll get a new one.",
    )
    expect(document.activeElement).toBe(within(confirm).getByRole('button', { name: 'Cancel' }))
    await userEvent.click(within(confirm).getByRole('button', { name: 'Change passphrase' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'change_passphrase')?.request).toEqual({
      current: { kind: 'passphrase', passphrase: PASSPHRASE },
      passphrase: NEW_PASSPHRASE,
    })
    await finishRecoveryStep()
    expect(toastTexts()).toContain('Passphrase changed.')
  })

  it('FEAT-BOOK-ENCRYPTION-AC7: Cancel on the confirmation changes nothing and discards the entries', async () => {
    const { client } = await mountProtection()
    await userEvent.click(screen.getByRole('button', { name: 'Change passphrase…' }))
    await settle()
    await userEvent.type(current(), PASSPHRASE)
    await fillNewPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    await settle()
    expect(screen.queryByRole('alertdialog')).toBeNull()
    expect(screen.queryByRole('dialog')).toBeNull()
    expect(client.calls.some((c) => c.name === 'change_passphrase')).toBe(false)
  })

  it('FEAT-BOOK-ENCRYPTION-AC8: a recovery key in the current field is sent as recovery_key', async () => {
    const { client } = await mountProtection()
    await userEvent.click(screen.getByRole('button', { name: 'Change passphrase…' }))
    await settle()
    await userEvent.type(current(), KEY.toLowerCase())
    await fillNewPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'verify_key')?.request).toEqual({
      current: { kind: 'recovery_key', recovery_key: KEY },
    })
    expect(screen.getByRole('alertdialog', { name: 'Change passphrase?' })).toBeTruthy()
  })

  it('FEAT-BOOK-ENCRYPTION-AC11: Show recovery key asks for the passphrase and shows the returned key', async () => {
    const { client } = await mountProtection()
    await userEvent.click(screen.getByRole('button', { name: 'Show recovery key…' }))
    await settle()
    expect(screen.queryByLabelText('Current passphrase or recovery key')).toBeNull()
    await userEvent.type(screen.getByLabelText('Current passphrase'), KEY)
    await userEvent.click(screen.getByRole('button', { name: 'Show recovery key' }))
    await settle()
    expect(
      screen.getByText(
        "That passphrase or recovery key doesn't open this book. Check it and try again.",
      ),
    ).toBeTruthy()
    await userEvent.type(screen.getByLabelText('Current passphrase'), PASSPHRASE)
    await userEvent.click(screen.getByRole('button', { name: 'Show recovery key' }))
    await settle()
    expect(client.calls.filter((c) => c.name === 'show_recovery_key').at(-1)?.request).toEqual({
      passphrase: PASSPHRASE,
    })
    const shown = dialog('Save your recovery key')
    expect(shown.textContent).toContain('This is the recovery key for your current passphrase.')
    expect(shown.textContent).toContain(KEY)
  })

  it('FEAT-BOOK-ENCRYPTION-AC12: Remove protection confirms, then toasts and shows the unprotected state', async () => {
    const { client, shell } = await mountProtection()
    await userEvent.click(screen.getByRole('button', { name: 'Remove protection…' }))
    await settle()
    await userEvent.type(current(), PASSPHRASE)
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    const confirm = screen.getByRole('alertdialog', { name: 'Remove protection?' })
    expect(document.activeElement).toBe(within(confirm).getByRole('button', { name: 'Cancel' }))
    await userEvent.click(within(confirm).getByRole('button', { name: 'Remove protection' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'remove_protection')?.request).toEqual({
      current: { kind: 'passphrase', passphrase: PASSPHRASE },
    })
    expect(toastTexts()).toContain('Protection removed.')
    expect(shell.state).toMatchObject({ kind: 'open', book: { encrypted: false } })
    expect(
      screen.getByText("This book isn't protected. Anyone with access to the file can read it."),
    ).toBeTruthy()
  })

  it('FEAT-BOOK-ENCRYPTION-AC14: while rewriting the phase shows, navigation works, Cancel calls cancel_rewrite and is disabled at replacing', async () => {
    let phase: 'writing' | 'replacing' = 'writing'
    let release: () => void = () => undefined
    const { client, router } = await mountProtection({
      handlers: {
        rewrite_progress: () => ({ phase }),
        change_passphrase: () =>
          new Promise((resolve) => {
            release = () => {
              resolve({ recovery_key: KEY })
            }
          }),
      },
    })
    await userEvent.click(screen.getByRole('button', { name: 'Change passphrase…' }))
    await settle()
    await userEvent.type(current(), PASSPHRASE)
    await fillNewPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Change passphrase' }))
    await new Promise((resolve) => setTimeout(resolve, 50))
    await settle()
    expect(screen.getByText('Writing a new copy of your book…')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }))
    expect(client.calls.some((c) => c.name === 'cancel_rewrite')).toBe(true)
    phase = 'replacing'
    await new Promise((resolve) => setTimeout(resolve, 400))
    await settle()
    expect(screen.getByText('Replacing the book file…')).toBeTruthy()
    expect(screen.queryByRole('button', { name: 'Cancel' })).toBeNull()
    await router.push('/overview')
    await settle()
    expect(router.currentRoute.value.path).toBe('/overview')
    release()
    await settle()
  })

  it('FEAT-BOOK-ENCRYPTION-AC16: a draft survives a passphrase change', async () => {
    await mountProtection()
    useDraftsStore().put({
      route: '/accounts/checking',
      accountId: 'checking',
      accountName: 'Checking',
      data: { payee: 'REWE Markt' },
    })
    await userEvent.click(screen.getByRole('button', { name: 'Change passphrase…' }))
    await settle()
    await userEvent.type(current(), PASSPHRASE)
    await fillNewPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Change passphrase' }))
    await settle()
    await finishRecoveryStep()
    expect(useDraftsStore().count).toBe(1)
  })

  it('FEAT-BOOK-ENCRYPTION-AC18: Protect completes by keyboard only', async () => {
    const { client } = await mountProtection({ encrypted: false })
    screen.getByRole('button', { name: 'Protect with a passphrase…' }).focus()
    await userEvent.keyboard('{Enter}')
    await settle()
    const first = screen.getByLabelText<HTMLInputElement>('Passphrase')
    first.focus()
    await userEvent.keyboard(NEW_PASSPHRASE)
    screen.getByLabelText('Repeat passphrase').focus()
    await userEvent.keyboard(NEW_PASSPHRASE)
    await new Promise((resolve) => setTimeout(resolve, 200))
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(client.calls.some((c) => c.name === 'protect_book')).toBe(true)
    while (focused().getAttribute('role') !== 'checkbox') await userEvent.tab()
    await userEvent.keyboard(' ')
    await userEvent.tab()
    expect(focused().textContent.trim()).toBe('Continue')
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(toastTexts()).toContain('Your book is now protected.')
  })

  it('NFR-SECURITY-AC20: after each dialog closes no secret remains in pinia, query cache or storage', async () => {
    const { shell, queryClient } = await mountProtection()
    await userEvent.click(screen.getByRole('button', { name: 'Change passphrase…' }))
    await settle()
    await userEvent.type(current(), PASSPHRASE)
    await fillNewPassphrase()
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }))
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Change passphrase' }))
    await settle()
    await finishRecoveryStep()
    const stored = (st: Storage) =>
      Object.keys(st)
        .map((k) => st.getItem(k) ?? '')
        .join('\n')
    const cache = JSON.stringify(
      queryClient
        .getQueryCache()
        .getAll()
        .map((q) => q.state.data),
    )
    for (const place of [
      JSON.stringify(shell.$state),
      cache,
      stored(localStorage),
      stored(sessionStorage),
    ])
      for (const secret of [PASSPHRASE, NEW_PASSPHRASE, KEY]) expect(place).not.toContain(secret)
    expect(document.querySelectorAll('input[type="password"]').length).toBe(0)
  })
})
