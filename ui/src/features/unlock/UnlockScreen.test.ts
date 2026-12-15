import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { KuduCashError } from '@/api/errors'
import type { MockHandlers } from '@/api/mock'
import type { DesktopOpenDto } from '@/api/generated/types'
import { useCommandRegistry } from '@/commands/registry'
import { resetToasts } from '@/design-system/components/toast'
import { writeBookState } from '@/stores/book-storage'
import { BOOK, failWith, mountShell, openBookHandlers, settle, stubLayout } from '@/test/shell'

const PATH = '/books/My finances.kuducash'
const PASSPHRASE = 'glacier tulip mortar violin'
const KEY = '0C51-260Z-4RPK-8ET2-9585-EQK5-DHSQ-N0C8-HYB9-V95B-PAWW-1HYE-TQE0-NDFR'
const FINANCES = { ...BOOK, name: 'My finances' }

const opened = (): DesktopOpenDto => ({
  result: { kind: 'opened', book: FINANCES },
  remembered_key_failed: false,
})

/** A desktop window with no book, then the unlock screen for PATH. */
async function desktopUnlock(over: MockHandlers = {}, remembered = false) {
  let unlocked = false
  const book = openBookHandlers()
  const handlers: MockHandlers = {
    ...book,
    book_overview: (r) => {
      if (!unlocked) throw new KuduCashError('session.missing')
      return book.book_overview!(r)
    },
    keychain_available: () => ({ available: true }),
    open_book: (r) => {
      if (r.key?.kind === 'passphrase' && r.key.passphrase === PASSPHRASE) {
        unlocked = true
        return opened()
      }
      if (r.key === null && remembered) {
        unlocked = true
        return opened()
      }
      return { result: { kind: 'wrong_key' }, remembered_key_failed: false }
    },
    ...over,
  }
  const m = await mountShell({ mode: 'desktop', handlers })
  m.shell.unlockFor({ mode: 'desktop', path: PATH, name: null }, { remembered })
  await settle()
  return m
}

/** Web mode without a session, then Unlock for `file`. */
async function webUnlock(over: MockHandlers = {}, path = '/start', webFile?: null) {
  let session = false
  const book = openBookHandlers()
  const handlers: MockHandlers = {
    ...book,
    book_overview: (r) => {
      if (!session) throw new KuduCashError('session.missing')
      return book.book_overview!(r)
    },
    list_books: () => ({ books: [] }),
    server_info: () => ({
      show_book_list: true,
      unlock_allowed: true,
      idle_timeout_minutes: 15,
      session_max_hours: 12,
    }),
    unlock: (r) =>
      (r.key.kind === 'passphrase' && r.key.passphrase === PASSPHRASE) ||
      r.key.kind === 'recovery_key'
        ? { kind: 'unlocked', book: BOOK, failed_attempts: null }
        : { kind: 'wrong_key' },
    ...over,
  }
  // Any unlocked result starts the session, as the server's cookie would.
  const unlock = handlers.unlock
  handlers.unlock = async (r) => {
    if (!unlock) throw new KuduCashError('api.unknown_operation')
    const result = await unlock(r)
    if (result.kind === 'unlocked') session = true
    return result
  }
  const m = await mountShell({ handlers, path, ...(webFile === null ? { webFile } : {}) })
  return m
}

const field = () => screen.getByLabelText<HTMLInputElement>('Passphrase')

describe('the unlock screen', () => {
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
    vi.useRealTimers()
  })

  it('FEAT-UNLOCK-AC1: desktop heading uses the recent-list name; Enter with the right passphrase opens the last view', async () => {
    localStorage.setItem(
      'kuducash.recent.v1',
      JSON.stringify([{ path: PATH, name: 'My finances' }]),
    )
    writeBookState(BOOK.book_id, { lastRoute: '/accounts/checking' })
    const { router, client } = await desktopUnlock()
    expect(screen.getByRole('heading', { name: 'Unlock My finances' })).toBeTruthy()
    expect(document.activeElement).toBe(field())
    expect(field().getAttribute('autocomplete')).toBe('current-password')
    await userEvent.type(field(), `${PASSPHRASE}{Enter}`)
    await settle()
    expect(client.calls.find((c) => c.name === 'open_book')?.request).toEqual({
      path: PATH,
      key: { kind: 'passphrase', passphrase: PASSPHRASE },
      remember: false,
    })
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
  })

  it('FEAT-UNLOCK-AC2: web heading is the file name', async () => {
    await webUnlock({}, '/unlock?file=household.kuducash')
    expect(screen.getByRole('heading', { name: 'Unlock household.kuducash' })).toBeTruthy()
  })

  it('FEAT-UNLOCK-AC3: wrong passphrase announces the error, empties and focuses the field, loads no book data', async () => {
    const { client } = await desktopUnlock()
    await userEvent.type(field(), 'wrong{Enter}')
    await settle()
    expect(screen.getByText("That passphrase doesn't unlock this book.")).toBeTruthy()
    expect(field().value).toBe('')
    expect(document.activeElement).toBe(field())
    expect(client.calls.some((c) => ['list_accounts', 'sidebar_balances'].includes(c.name))).toBe(
      false,
    )
  })

  it('FEAT-UNLOCK-AC4: Caps Lock hint appears and disappears with getModifierState', async () => {
    await desktopUnlock()
    const on = new KeyboardEvent('keydown', { key: 'A' })
    vi.spyOn(on, 'getModifierState').mockReturnValue(true)
    field().dispatchEvent(on)
    await settle()
    expect(screen.getByText('Caps Lock is on')).toBeTruthy()
    const off = new KeyboardEvent('keyup', { key: 'CapsLock' })
    vi.spyOn(off, 'getModifierState').mockReturnValue(false)
    field().dispatchEvent(off)
    await settle()
    expect(screen.queryByText('Caps Lock is on')).toBeNull()
  })

  it('FEAT-UNLOCK-AC5: pasted lower-case key without hyphens unlocks; the banner offers Change passphrase', async () => {
    const { client, shell } = await webUnlock({}, '/unlock?file=household.kuducash')
    await userEvent.click(screen.getByRole('button', { name: 'Use recovery key instead' }))
    const input = screen.getByLabelText<HTMLInputElement>('Recovery key')
    expect(document.activeElement).toBe(input)
    await userEvent.paste(KEY.toLowerCase().replaceAll('-', ''))
    await settle()
    expect(input.value).toBe(KEY)
    await userEvent.click(screen.getByRole('button', { name: 'Unlock' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'unlock')?.request).toEqual({
      file_name: 'household.kuducash',
      key: { kind: 'recovery_key', recovery_key: KEY },
    })
    expect(shell.state).toMatchObject({ kind: 'open', recoveryUnlock: true })
    expect(screen.getByText(/You unlocked with your recovery key/)).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Change passphrase…' })).toBeTruthy()
  })

  it('FEAT-UNLOCK-AC6: a recovery key with one wrong character keeps Unlock disabled', async () => {
    await webUnlock({}, '/unlock?file=household.kuducash')
    await userEvent.click(screen.getByRole('button', { name: 'Use recovery key instead' }))
    await userEvent.paste(KEY.replace('4RPK', '5RPK'))
    await settle()
    expect(screen.getByText('This recovery key has a typo. Check each group.')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Unlock' }).hasAttribute('disabled')).toBe(true)
  })

  it('FEAT-UNLOCK-AC7: remembered book after lock shows one-click Unlock', async () => {
    const { client, shell } = await desktopUnlock({}, true)
    expect(screen.queryByLabelText('Passphrase')).toBeNull()
    expect(screen.getByRole('button', { name: 'Use passphrase instead' })).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Unlock' }))
    await settle()
    expect(client.calls.find((c) => c.name === 'open_book')?.request).toMatchObject({ key: null })
    expect(shell.state.kind).toBe('open')
  })

  it('FEAT-UNLOCK-AC8: remembered_key_failed shows the saved-passphrase message', async () => {
    const { shell } = await desktopUnlock()
    shell.unlockFor({ mode: 'desktop', path: PATH, name: null }, { reason: 'remembered_failed' })
    await settle()
    expect(
      screen.getByText(
        'The saved passphrase on this device no longer works. Enter the current passphrase.',
      ),
    ).toBeTruthy()
  })

  it('FEAT-UNLOCK-AC12, UX-APP-SHELL-AC7: a deep link without a session opens that view after unlock', async () => {
    sessionStorage.setItem('kuducash.web.book.v1', 'household.kuducash')
    const { router } = await webUnlock({}, '/accounts/checking')
    expect(router.currentRoute.value.path).toBe('/unlock')
    expect(router.currentRoute.value.query.next).toBe('/accounts/checking')
    await userEvent.type(field(), `${PASSPHRASE}{Enter}`)
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
  })

  it('UX-APP-SHELL 4.3: a deep link in a brand-new tab keeps its view through the start screen', async () => {
    const { router } = await webUnlock(
      {
        list_books: () => ({
          books: [{ file_name: 'household.kuducash', status: 'unlockable' }],
        }),
      },
      '/accounts/checking',
      null,
    )
    await settle()
    expect(router.currentRoute.value.path).toBe('/start')
    expect(router.currentRoute.value.query.next).toBe('/accounts/checking')
    await userEvent.click(await screen.findByText('household.kuducash'))
    await settle()
    expect(router.currentRoute.value.query).toMatchObject({
      file: 'household.kuducash',
      next: '/accounts/checking',
    })
    await userEvent.type(field(), `${PASSPHRASE}{Enter}`)
    await settle()
    expect(router.currentRoute.value.path).toBe('/accounts/checking')
  })

  it('FEAT-UNLOCK-AC15: 429 with Retry-After 1 shows the countdown and disables Unlock until it ends', async () => {
    await webUnlock(
      { unlock: failWith('unlock.too_many_attempts', { retry_after_seconds: '1' }) },
      '/unlock?file=household.kuducash',
    )
    vi.useFakeTimers({ shouldAdvanceTime: true })
    await userEvent.type(field(), 'x{Enter}')
    await settle()
    expect(screen.getByText('Too many attempts. Try again in 1 second.')).toBeTruthy()
    const button = screen.getByRole('button', { name: 'Unlock' })
    await userEvent.type(field(), 'y')
    expect(button.hasAttribute('disabled')).toBe(true)
    // The field stays usable.
    expect(field().value).toBe('y')
    vi.advanceTimersByTime(1100)
    await settle()
    expect(screen.queryByText(/Too many attempts/)).toBeNull()
    expect(button.hasAttribute('disabled')).toBe(false)
  })

  it('FEAT-UNLOCK-AC16: failed attempts banner reports 3 attempts, time and 192.168.1.40; none after a clean unlock', async () => {
    const attempts = { count: 3, latest_at: '2026-12-05T14:30:00Z', latest_address: '192.168.1.40' }
    let first = true
    const { shell } = await webUnlock(
      {
        unlock: () => {
          const r = {
            kind: 'unlocked' as const,
            book: BOOK,
            failed_attempts: first ? attempts : null,
          }
          first = false
          return r
        },
      },
      '/unlock?file=household.kuducash',
    )
    await userEvent.type(field(), `${PASSPHRASE}{Enter}`)
    await settle()
    expect(
      screen.getByText(
        /There were 3 failed unlock attempts since you last unlocked\. The latest was .+ from 192\.168\.1\.40\./,
      ),
    ).toBeTruthy()
    shell.unlockFor({ mode: 'web', file: 'household.kuducash' })
    await settle()
    await userEvent.type(field(), `${PASSPHRASE}{Enter}`)
    await settle()
    expect(screen.queryByText(/failed unlock attempts/)).toBeNull()
  })

  it('FEAT-UNLOCK-AC17, AC14: locked elsewhere and server restart reasons', async () => {
    const { shell } = await webUnlock({}, '/unlock?file=household.kuducash')
    shell.unlockFor(
      { mode: 'web', file: 'household.kuducash' },
      { reason: 'session.locked_elsewhere' },
    )
    await settle()
    expect(screen.getByText('Locked on another device or tab.')).toBeTruthy()
    shell.unlockFor({ mode: 'web', file: 'household.kuducash' }, { reason: 'session.unknown' })
    await settle()
    expect(screen.getByText('The KuduCash server restarted, so your book was locked.')).toBeTruthy()
  })

  it('FEAT-UNLOCK-AC18: needs_migration after unlock shows the migration screen', async () => {
    const { router, shell } = await webUnlock(
      {
        unlock: () => ({
          kind: 'needs_migration',
          format_version: 1,
          backup_file_name: 'household.before-upgrade.kuducash',
        }),
      },
      '/unlock?file=household.kuducash',
    )
    await userEvent.type(field(), `${PASSPHRASE}{Enter}`)
    await settle()
    expect(shell.state).toMatchObject({
      kind: 'migration',
      backupFileName: 'household.before-upgrade.kuducash',
    })
    expect(router.currentRoute.value.path).toBe('/migration')
  })

  it('FEAT-UNLOCK-AC19: keyboard only, visible labels, no forbidden term', async () => {
    const { shell } = await webUnlock({}, '/unlock?file=household.kuducash')
    expect(document.activeElement).toBe(field())
    await userEvent.keyboard(PASSPHRASE)
    await userEvent.keyboard('{Enter}')
    await settle()
    expect(shell.state.kind).toBe('open')
    cleanup()
    await webUnlock({}, '/unlock?file=household.kuducash')
    for (const input of document.querySelectorAll('input')) {
      expect(document.querySelector(`label[for="${input.id}"]`)?.textContent.trim()).toBeTruthy()
    }
    const text = document.body.textContent.toLowerCase()
    for (const term of [
      'debit',
      'credit',
      'ledger',
      'journal',
      'equity',
      'placeholder',
      'commodity',
    ])
      expect(text).not.toContain(term)
  })

  it('NFR-SECURITY-AC20: after unlock no secret in pinia, query cache, URL or storage, field empty', async () => {
    const { shell, router, queryClient } = await webUnlock({}, '/unlock?file=household.kuducash')
    const input = field()
    await userEvent.type(input, PASSPHRASE)
    await userEvent.keyboard('{Enter}')
    expect(input.value).toBe('')
    await settle()
    expect(shell.state.kind).toBe('open')
    const pinia = JSON.stringify(shell.$state)
    const cache = JSON.stringify(
      queryClient
        .getQueryCache()
        .getAll()
        .map((q) => q.state.data),
    )
    const stored = (st: Storage) =>
      Object.keys(st)
        .map((k) => st.getItem(k) ?? '')
        .join('\n')
    for (const place of [
      pinia,
      cache,
      router.currentRoute.value.fullPath,
      stored(localStorage),
      stored(sessionStorage),
    ])
      expect(place).not.toContain(PASSPHRASE)
  })

  it('FEAT-UNLOCK 8.3: a second Enter while pending sends one unlock', async () => {
    let release: () => void = () => undefined
    const { client } = await webUnlock(
      {
        unlock: () =>
          new Promise((resolve) => {
            release = () => {
              resolve({ kind: 'wrong_key' })
            }
          }),
      },
      '/unlock?file=household.kuducash',
    )
    await userEvent.type(field(), `${PASSPHRASE}{Enter}`)
    expect(field().readOnly).toBe(true)
    await userEvent.keyboard('{Enter}')
    release()
    await settle()
    expect(client.calls.filter((c) => c.name === 'unlock')).toHaveLength(1)
  })

  it('FEAT-UNLOCK 2: a web tab with a session it did not unlock itself names the book after Lock', async () => {
    const { shell } = await mountShell({
      webFile: null,
      path: '/overview',
      handlers: openBookHandlers({
        lock: () => ({}),
        server_info: () => ({
          show_book_list: true,
          unlock_allowed: true,
          idle_timeout_minutes: 15,
          session_max_hours: 12,
        }),
        session_status: () => ({
          idle_seconds_left: 900,
          max_seconds_left: 3600,
          file_name: 'household.kuducash',
        }),
      }),
    })
    await settle()
    expect(shell.target).toEqual({ mode: 'web', file: 'household.kuducash' })
    await useCommandRegistry().byId('book.lock')?.run()
    await settle()
    expect(screen.getByRole('heading', { name: 'Unlock household.kuducash' })).toBeTruthy()
  })

  it('FEAT-UNLOCK 6.3: unlock_allowed false shows the plain-HTTP explanation instead of the form', async () => {
    await webUnlock(
      {
        server_info: () => ({
          show_book_list: true,
          unlock_allowed: false,
          idle_timeout_minutes: 15,
          session_max_hours: 12,
        }),
      },
      '/unlock?file=household.kuducash',
    )
    await settle()
    expect(screen.getByText(/books can't be unlocked over an unencrypted connection/)).toBeTruthy()
    expect(screen.queryByLabelText('Passphrase')).toBeNull()
  })

  it('remember on this device is sent with the key, and disabled without a keychain', async () => {
    const { client } = await desktopUnlock()
    await userEvent.click(screen.getByRole('checkbox', { name: 'Remember on this device' }))
    await userEvent.type(field(), `${PASSPHRASE}{Enter}`)
    await settle()
    expect(client.calls.find((c) => c.name === 'open_book')?.request).toMatchObject({
      remember: true,
    })
    cleanup()
    await desktopUnlock({ keychain_available: () => ({ available: false }) })
    expect(
      screen.getByRole('checkbox', { name: 'Remember on this device' }).hasAttribute('disabled'),
    ).toBe(true)
    expect(
      screen.getByText('Your system has no password storage that KuduCash can use.'),
    ).toBeTruthy()
  })
})
