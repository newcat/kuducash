import { cleanup, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { useToast } from '@/design-system/components/toast'
import { usePrefsStore } from '@/stores/prefs'
import { mountShell, settle, stubLayout } from '@/test/shell'
import { useCommandRegistry } from './registry'
import { parseShortcut, RESERVED_EXCEPTIONS, RESERVED_WEB } from './shortcuts'

function keyEvent(s: string, isMac: boolean, extra: KeyboardEventInit = {}): KeyboardEvent {
  const [c] = parseShortcut(s)
  if (!c) throw new Error(s)
  return new KeyboardEvent('keydown', {
    key: c.key.length === 1 && c.shift ? c.key.toUpperCase() : c.key,
    ctrlKey: c.ctrl || (c.mod && !isMac),
    metaKey: c.meta || (c.mod && isMac),
    altKey: c.alt,
    shiftKey: c.shift,
    bubbles: true,
    cancelable: true,
    ...extra,
  })
}
const press = (
  s: string,
  isMac = false,
  target: EventTarget = document.activeElement ?? document.body,
  extra: KeyboardEventInit = {},
) => {
  const e = keyEvent(s, isMac, extra)
  target.dispatchEvent(e)
  return e
}

describe('keyboard model', () => {
  let restoreLayout: () => void = () => undefined
  beforeEach(() => {
    localStorage.clear()
    restoreLayout = stubLayout()
  })
  afterEach(() => {
    cleanup()
    restoreLayout()
    vi.restoreAllMocks()
    document.body.querySelectorAll('[data-test-extra]').forEach((el) => {
      el.remove()
    })
  })

  function extra<K extends keyof HTMLElementTagNameMap>(
    tag: K,
    attrs: Record<string, string> = {},
  ): HTMLElementTagNameMap[K] {
    const el = document.createElement(tag)
    el.setAttribute('data-test-extra', '')
    for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v)
    document.body.appendChild(el)
    return el
  }

  it('UX-APP-SHELL-AC15: N, /, ? and G O type into a field and run nothing', async () => {
    const { router, shell } = await mountShell({ path: '/settings' })
    const input = extra('input')
    input.focus()
    await userEvent.keyboard('n/?go')
    await settle()
    expect(input.value).toBe('n/?go')
    expect(shell.helpOpen).toBe(false)
    expect(router.currentRoute.value.path).toBe('/settings')
  })

  it('UX-APP-SHELL-AC15: outside fields the single keys run their commands', async () => {
    const { router, shell } = await mountShell({ path: '/settings' })
    ;(document.activeElement as HTMLElement | null)?.blur()
    await userEvent.keyboard('?')
    await settle()
    expect(shell.helpOpen).toBe(true)
    expect(screen.getByRole('dialog', { name: 'Keyboard shortcuts' })).toBeTruthy()
    shell.helpOpen = false
    await settle()
    ;(document.activeElement as HTMLElement | null)?.blur()
    await userEvent.keyboard('go')
    await settle()
    expect(router.currentRoute.value.path).toBe('/overview')
  })

  it('UX-APP-SHELL-AC15: with single-key shortcuts off nothing runs, palette still lists the commands', async () => {
    const { router, shell } = await mountShell({ path: '/settings' })
    usePrefsStore().set('singleKeyShortcuts', false)
    ;(document.activeElement as HTMLElement | null)?.blur()
    await userEvent.keyboard('?go')
    await settle()
    expect(shell.helpOpen).toBe(false)
    expect(router.currentRoute.value.path).toBe('/settings')
    const listed = useCommandRegistry()
      .inContext(null)
      .filter((c) => c.available())
      .map((c) => c.id)
    expect(listed).toEqual(expect.arrayContaining(['help.shortcuts', 'go.overview']))
    press('Mod+/')
    expect(shell.helpOpen).toBe(true)
  })

  it('a sequence expires after 1 s', async () => {
    const { router } = await mountShell({ path: '/settings' })
    const now = vi.spyOn(Date, 'now').mockReturnValue(10_000)
    press('G', false, document.body)
    now.mockReturnValue(11_001)
    press('O', false, document.body)
    await settle()
    expect(router.currentRoute.value.path).toBe('/settings')
    press('G', false, document.body)
    now.mockReturnValue(12_000)
    press('O', false, document.body)
    await settle()
    expect(router.currentRoute.value.path).toBe('/overview')
  })

  for (const isMac of [true, false]) {
    it(`UX-APP-SHELL-AC14 / UX-PRINCIPLES-AC16: reserved shortcuts in web mode are not prevented and run nothing (${isMac ? 'macOS' : 'other'})`, async () => {
      await mountShell({ path: '/settings', platform: { isMac } })
      const runs = useCommandRegistry().commands.map((c) => vi.spyOn(c, 'run'))
      for (const s of RESERVED_WEB.filter((x) => !RESERVED_EXCEPTIONS.includes(x))) {
        expect(press(s, isMac, document.body).defaultPrevented, s).toBe(false)
      }
      for (const run of runs) expect(run).not.toHaveBeenCalled()
    })
  }

  it('Mod+K opens the palette even inside a text field', async () => {
    const { shell } = await mountShell({ path: '/settings' })
    const input = extra('input')
    input.focus()
    expect(press('Mod+K').defaultPrevented).toBe(true)
    expect(shell.paletteOpen).toBe(true)
    // Mod+Z stays with the field.
    expect(press('Mod+Z').defaultPrevented).toBe(false)
  })

  it('Review focus 3: IME composition and typeahead never run commands', async () => {
    const { router, shell } = await mountShell({ path: '/settings' })
    expect(press('?', false, document.body, { isComposing: true }).defaultPrevented).toBe(false)
    expect(press('Process', false, document.body).defaultPrevented).toBe(false)
    const listbox = extra('div', { role: 'listbox', tabindex: '0' })
    listbox.focus()
    press('G')
    press('O')
    press('?')
    await settle()
    expect(shell.helpOpen).toBe(false)
    expect(router.currentRoute.value.path).toBe('/settings')
  })

  it('Review focus 3: letters typed in a tree (typeahead) run no command; Mod and F keys still do', async () => {
    const { router, shell } = await mountShell({ path: '/settings' })
    const tree = extra('div', { role: 'tree', tabindex: '0' })
    tree.focus()
    press('G')
    press('O')
    press('?')
    await settle()
    expect(shell.helpOpen).toBe(false)
    expect(router.currentRoute.value.path).toBe('/settings')
    tree.focus()
    expect(press('F6').defaultPrevented).toBe(true)
  })

  for (const mode of ['web', 'desktop'] as const) {
    it(`UX-APP-SHELL-AC16: F6 cycles sidebar → main → toasts; ${mode === 'web' ? 'web leaves the last press to the browser' : 'desktop wraps'}`, async () => {
      await mountShell({ path: '/settings', mode })
      useToast().show({ text: 'Saved' })
      await settle()
      const region = () =>
        (document.activeElement as HTMLElement | null)
          ?.closest('[data-region]')
          ?.getAttribute('data-region')
      ;(document.activeElement as HTMLElement | null)?.blur()
      expect(press('F6').defaultPrevented).toBe(true)
      expect(region()).toBe('sidebar')
      press('F6')
      expect(region()).toBe('main')
      press('F6')
      expect(region()).toBe('toasts')
      const last = press('F6')
      if (mode === 'web') {
        expect(last.defaultPrevented).toBe(false)
        expect(region()).toBe('toasts')
      } else {
        expect(region()).toBe('sidebar')
      }
      press('F6', false, document.activeElement ?? document.body, { shiftKey: true })
      expect(region()).toBe(mode === 'web' ? 'main' : 'toasts')
    })
  }
})
