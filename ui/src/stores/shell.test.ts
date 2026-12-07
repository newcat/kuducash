import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it } from 'vitest'
import { createMemoryHistory } from 'vue-router'
import { OcashError } from '@/api/errors'
import { createMockClient } from '@/api/mock'
import { globalCommands } from '@/commands/global'
import { createFakePlatform } from '@/platform/fake'
import { createOcashRouter } from '@/shell/router'
import { BOOK } from '@/test/shell'
import { rememberWebFile, useShellStore } from './shell'

function attached(mode: 'desktop' | 'web' = 'web', handlers = {}) {
  const client = createMockClient(handlers, mode)
  const router = createOcashRouter(createMemoryHistory())
  const shell = useShellStore()
  shell.attach(client, router)
  return { client, router, shell }
}

describe('shell states', () => {
  beforeEach(() => {
    sessionStorage.clear()
    setActivePinia(createPinia())
  })

  it('FEAT-UNLOCK-AC14: session.unknown with a remembered web file shows unlock with the restart reason', () => {
    const { shell } = attached()
    rememberWebFile('Household.ocash')
    shell.sessionLost(new OcashError('session.unknown'))
    expect(shell.state).toEqual({
      kind: 'unlock',
      target: { mode: 'web', file: 'Household.ocash' },
      next: null,
      reason: 'session.unknown',
      remembered: false,
    })
  })

  it('session.unknown without a stored file, and session.missing, give the start screen', () => {
    const { shell } = attached()
    shell.sessionLost(new OcashError('session.unknown'))
    expect(shell.state).toEqual({ kind: 'start' })
    rememberWebFile('Household.ocash')
    shell.sessionLost(new OcashError('session.missing'))
    expect(shell.state).toEqual({ kind: 'start' })
  })

  it('a late session.missing after Lock keeps the unlock screen for the same book', () => {
    const { shell } = attached()
    shell.opened(BOOK, { mode: 'web', file: 'Household.ocash' })
    shell.sessionLost(new OcashError('session.locked'))
    // A query that was in flight when the lock cleared the cookie.
    shell.sessionLost(new OcashError('session.missing'))
    expect(shell.state).toMatchObject({
      kind: 'unlock',
      target: { mode: 'web', file: 'Household.ocash' },
      reason: 'session.locked',
    })
  })

  it('other session codes keep the current book as the target', () => {
    const { shell } = attached()
    shell.opened(BOOK, { mode: 'web', file: 'Household.ocash' })
    shell.sessionLost(new OcashError('session.idle'))
    expect(shell.state).toMatchObject({
      kind: 'unlock',
      target: { mode: 'web', file: 'Household.ocash' },
      reason: 'session.idle',
    })
  })

  it('opening a web book remembers its file name for this tab, never a secret', () => {
    const { shell } = attached()
    shell.opened(BOOK, { mode: 'web', file: 'Household.ocash' })
    expect(sessionStorage.getItem('ocash.web.book.v1')).toBe('Household.ocash')
  })

  it('an idle lock shows unlock for the same book with its reason', () => {
    const { shell } = attached('desktop')
    const target = { mode: 'desktop', path: '/b/H.ocash', name: 'Household' } as const
    shell.opened(BOOK, target)
    shell.idleLocked('drafts_discarded', target)
    expect(shell.state).toEqual({
      kind: 'unlock',
      target,
      next: null,
      reason: 'drafts_discarded',
      remembered: false,
    })
  })

  it('desktop Lock book shows unlock for the same book and keeps whether it is remembered', async () => {
    const { client, router, shell } = attached('desktop', {
      device_status: () => ({ remembered: true, keychain_available: true }),
      lock_book: () => ({}),
    })
    const target = { mode: 'desktop', path: '/b/H.ocash', name: 'Household' } as const
    shell.opened(BOOK, target)
    const lock = globalCommands({
      router,
      shell,
      client,
      platform: createFakePlatform({ mode: 'desktop' }),
      undo: {} as never,
      report: (e) => {
        throw e
      },
      cycleRegion: () => undefined,
    }).find((c) => c.id === 'book.lock')
    await lock?.run()
    expect(client.calls.map((c) => c.name)).toEqual(['device_status', 'lock_book'])
    expect(shell.state).toEqual({
      kind: 'unlock',
      target,
      next: null,
      reason: null,
      remembered: true,
    })
  })

  it('FEAT-BOOK-CREATE-AC20: Close book calls close_book and shows the start screen in the same window', async () => {
    const { client, router, shell } = attached('desktop', { close_book: () => ({}) })
    shell.opened(BOOK, { mode: 'desktop', path: '/b/H.ocash', name: 'Household' })
    const commands = globalCommands({
      router,
      shell,
      client,
      platform: createFakePlatform({ mode: 'desktop' }),
      undo: {} as never,
      report: (e) => {
        throw e
      },
      cycleRegion: () => undefined,
    })
    const close = commands.find((c) => c.id === 'book.close')
    expect(close?.available()).toBe(true)
    await close?.run()
    expect(client.calls.map((c) => c.name)).toEqual(['close_book'])
    expect(shell.state).toEqual({ kind: 'start' })
    expect(shell.target).toBeNull()
    // Mod+W now closes the window (UX-APP-SHELL 7.2).
    expect(commands.find((c) => c.id === 'window.close')?.shortcut).toEqual({
      other: 'Mod+W',
      desktopOnly: true,
    })
  })
})
