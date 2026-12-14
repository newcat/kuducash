import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { OcashError } from '@/api/errors'
import { useCommandRegistry } from '@/commands/registry'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { useConnectionStore } from '@/stores/connection'
import { useDraftsStore } from '@/stores/drafts'
import { discardRequest } from './session'
import { failWith, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const DRAFT = {
  route: '/accounts/checking',
  accountId: 'checking',
  accountName: 'Checking',
  data: { payee: 'REWE Markt' },
}
const toastTexts = () => useToast().toasts.value.map((x) => x.text)
const TITLE = 'Discard your unfinished transaction in Checking?'

describe('sessions and drafts', () => {
  let restore: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restore = stubLayout()
  })
  afterEach(() => {
    // An unanswered question would carry over to the next test.
    discardRequest.value?.answer(false)
    cleanup()
    resetToasts()
    restore()
  })

  it('UX-APP-SHELL-AC24: locking with a draft asks first; Go to draft cancels and opens it; Discard locks', async () => {
    const { router, client, shell } = await mountShell({
      path: '/settings',
      handlers: openBookHandlers({ lock: () => ({}) }),
    })
    useDraftsStore().put(DRAFT)
    const lock = useCommandRegistry().byId('book.lock')
    void lock?.run()
    await settle()
    const dialog = screen.getByRole('alertdialog', { name: TITLE })
    expect(dialog.textContent).toContain(
      "Unfinished transactions aren't saved and can't be undone.",
    )
    // "Go to draft" is the safe choice and has focus.
    const goTo = screen.getByRole('button', { name: 'Go to draft' })
    expect(document.activeElement).toBe(goTo)
    await userEvent.click(goTo)
    await settle()
    expect(screen.queryByRole('alertdialog')).toBeNull()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
    expect(client.calls.some((c) => c.name === 'lock')).toBe(false)
    expect(shell.state.kind).toBe('open')

    void lock?.run()
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Discard' }))
    await settle()
    expect(client.calls.filter((c) => c.name === 'lock')).toHaveLength(1)
    expect(useDraftsStore().count).toBe(0)
    expect(shell.state).toMatchObject({ kind: 'unlock', reason: 'session.locked' })
  })

  it('several drafts name their count', async () => {
    await mountShell({ path: '/settings', handlers: openBookHandlers({ lock: () => ({}) }) })
    useDraftsStore().put(DRAFT)
    useDraftsStore().put({
      ...DRAFT,
      route: '/accounts/savings',
      accountId: 'savings',
      accountName: 'Savings',
    })
    void useCommandRegistry().byId('book.lock')?.run()
    await settle()
    expect(
      screen.getByRole('alertdialog', { name: 'Discard 2 unfinished transactions?' }),
    ).toBeTruthy()
  })

  it('locking without drafts asks nothing', async () => {
    const { client, shell } = await mountShell({
      path: '/settings',
      handlers: openBookHandlers({ lock: () => ({}) }),
    })
    await useCommandRegistry().byId('book.lock')?.run()
    await settle()
    expect(screen.queryByRole('alertdialog')).toBeNull()
    expect(client.calls.filter((c) => c.name === 'lock')).toHaveLength(1)
    expect(shell.state.kind).toBe('unlock')
  })

  it('UX-APP-SHELL-AC24: closing the desktop window with a draft asks first', async () => {
    const { platform, router } = await mountShell({ path: '/settings', mode: 'desktop' })
    const fake = platform
    expect(await fake.requestClose()).toBe(true)
    useDraftsStore().put(DRAFT)
    let answer = fake.requestClose()
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Go to draft' }))
    expect(await answer).toBe(false)
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
    answer = fake.requestClose()
    await settle()
    await userEvent.click(screen.getByRole('button', { name: 'Discard' }))
    expect(await answer).toBe(true)
  })

  it('Review focus 4: session.idle from a query moves to unlock with next, without retry or toast', async () => {
    const handlers = openBookHandlers()
    const listAccounts = handlers.list_accounts
    const state = { fail: false, calls: 0 }
    const { router, shell, queryClient } = await mountShell({
      path: '/accounts/checking',
      handlers: {
        ...handlers,
        list_accounts: (r) => {
          state.calls++
          if (state.fail) return failWith('session.idle')()
          if (!listAccounts) throw new Error('no handler')
          return listAccounts(r)
        },
      },
    })
    await router.push('/overview?x=1')
    await settle()
    state.fail = true
    state.calls = 0
    // The calls made until the shell noticed the lost session: a retry would add one.
    let callsAtUnlock = -1
    shell.$subscribe(() => {
      if (callsAtUnlock < 0 && shell.state.kind === 'unlock') callsAtUnlock = state.calls
    })
    await queryClient.refetchQueries({ queryKey: ['accounts'] })
    await settle()
    expect(shell.state).toEqual({
      kind: 'unlock',
      target: { mode: 'web', file: 'household.ocash' },
      next: '/overview?x=1',
      reason: 'session.idle',
      remembered: false,
    })
    expect(callsAtUnlock).toBe(1)
    expect(useToast().toasts.value).toHaveLength(0)
  })

  it('UX-PRINCIPLES P8: a failed undo or lock shows its error; nothing is left unhandled', async () => {
    await mountShell({
      path: '/settings',
      handlers: openBookHandlers({
        undo: failWith('storage.constraint'),
        lock: failWith('client.network'),
      }),
    })
    await useCommandRegistry().byId('history.undo')?.run()
    await settle()
    expect(toastTexts()).toContainEqual(expect.stringMatching(/^The book refused this change/))
    await useCommandRegistry().byId('book.lock')?.run()
    await settle()
    expect(toastTexts()).toContainEqual(expect.stringMatching(/^ocash can't reach its server/))
  })

  it('UX-APP-SHELL-AC21: undo is refused while the server is unreachable', async () => {
    const { client } = await mountShell({
      path: '/settings',
      handlers: openBookHandlers({ undo: failWith('storage.constraint') }),
    })
    useConnectionStore().$patch({ online: false })
    await useCommandRegistry().byId('history.undo')?.run()
    await settle()
    expect(client.calls.some((c) => c.name === 'undo')).toBe(false)
    expect(toastTexts()).toContainEqual(
      expect.stringMatching(/^Changes can't be saved while the connection/),
    )
  })

  it('UX-APP-SHELL-AC20: a session error from undo returns the shell to Unlock', async () => {
    const { shell } = await mountShell({
      path: '/settings',
      handlers: openBookHandlers({ undo: failWith('session.idle') }),
    })
    await useCommandRegistry().byId('history.undo')?.run()
    await settle()
    expect(shell.state).toMatchObject({ kind: 'unlock', reason: 'session.idle' })
  })

  it('UX-APP-SHELL-AC7: a second session error on the unlock screen keeps where to go back to', async () => {
    const { shell, router } = await mountShell({ path: '/accounts/checking' })
    shell.sessionLost(new OcashError('session.idle'))
    await settle()
    expect(router.currentRoute.value.path).toBe('/unlock')
    shell.sessionLost(new OcashError('session.expired'))
    await settle()
    expect(shell.state).toMatchObject({ kind: 'unlock', next: '/accounts/checking' })
  })

  describe('locks show the unlock screen for the same book', () => {
    const PATH = '/books/Household.ocash'
    const target = { mode: 'desktop', path: PATH, name: 'Household' } as const
    const press = (key: string, shift = false) =>
      document.body.dispatchEvent(
        new KeyboardEvent('keydown', {
          key,
          ctrlKey: true,
          shiftKey: shift,
          bubbles: true,
          cancelable: true,
        }),
      )

    async function desktopBook(over = {}) {
      const m = await mountShell({
        path: '/settings',
        mode: 'desktop',
        handlers: openBookHandlers({
          lock_book: () => ({}),
          device_status: () => ({ remembered: false, keychain_available: true }),
          keychain_available: () => ({ available: true }),
          ...over,
        }),
      })
      m.shell.opened(BOOK_DESKTOP, target)
      await settle()
      return m
    }
    const BOOK_DESKTOP = {
      book_id: 'book-1',
      name: 'Household',
      encrypted: true,
      format_version: 1,
    }

    afterEach(() => {
      vi.useRealTimers()
    })

    it('FEAT-UNLOCK-AC9: Mod+Shift+L with a draft and Discard shows unlock for the same book, no history call', async () => {
      const { client, shell } = await desktopBook()
      useDraftsStore().put(DRAFT)
      press('L', true)
      await settle()
      await userEvent.click(screen.getByRole('button', { name: 'Discard' }))
      await settle()
      expect(client.calls.filter((c) => c.name === 'lock_book')).toHaveLength(1)
      expect(client.calls.some((c) => c.name.startsWith('history'))).toBe(false)
      expect(shell.state).toMatchObject({ kind: 'unlock', target })
      expect(screen.getByRole('heading', { name: 'Unlock Household' })).toBeTruthy()
    })

    it('FEAT-UNLOCK-AC10, UX-APP-SHELL-AC24: an idle lock with a draft discards it and the unlock screen says so', async () => {
      localStorage.setItem('ocash.prefs.v1', JSON.stringify({ lockAfterMinutes: 15 }))
      vi.useFakeTimers({ shouldAdvanceTime: true })
      await desktopBook()
      useDraftsStore().put(DRAFT)
      vi.advanceTimersByTime(15 * 60_000)
      await settle()
      expect(useDraftsStore().count).toBe(0)
      expect(
        screen.getByText('Unfinished transactions were discarded when the book locked.'),
      ).toBeTruthy()
    })

    it('FEAT-UNLOCK-AC10: an idle lock without drafts names the minutes', async () => {
      localStorage.setItem('ocash.prefs.v1', JSON.stringify({ lockAfterMinutes: 15 }))
      vi.useFakeTimers({ shouldAdvanceTime: true })
      await desktopBook()
      vi.advanceTimersByTime(15 * 60_000)
      await settle()
      expect(screen.getByText('Locked after 15 minutes without activity.')).toBeTruthy()
    })

    it('FEAT-UNLOCK-AC11: unprotected desktop book: Lock book absent from palette and menu, Mod+Shift+L does nothing', async () => {
      const { client, shell } = await desktopBook()
      shell.opened({ ...BOOK_DESKTOP, encrypted: false }, target)
      await settle()
      expect(useCommandRegistry().byId('book.lock')?.available()).toBe(false)
      await userEvent.click(screen.getByRole('button', { name: /Household/ }))
      await settle()
      expect(screen.queryByRole('menuitem', { name: 'Lock book' })).toBeNull()
      expect(screen.getByRole('menuitem', { name: 'Close book' })).toBeTruthy()
      await userEvent.keyboard('{Escape}')
      press('L', true)
      await settle()
      expect(client.calls.some((c) => c.name === 'lock_book')).toBe(false)
      expect(shell.state.kind).toBe('open')
    })
  })
})
