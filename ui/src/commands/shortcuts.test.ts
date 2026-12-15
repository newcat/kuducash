import { describe, expect, it } from 'vitest'
import { formatShortcut, isSingleKey, matches, parseShortcut, RESERVED_WEB } from './shortcuts'

const key = (k: string, mods: Partial<KeyboardEventInit> = {}) =>
  new KeyboardEvent('keydown', { key: k, ...mods })

describe('shortcuts', () => {
  it('parses chords and sequences', () => {
    expect(parseShortcut('Mod+Shift+L')).toEqual([
      { mod: true, ctrl: false, alt: false, shift: true, meta: false, key: 'l' },
    ])
    expect(parseShortcut('G O').map((c) => c.key)).toEqual(['g', 'o'])
    expect(parseShortcut('Mod++')[0]?.key).toBe('+')
    expect(parseShortcut('Cmd+Alt+ArrowLeft')[0]).toMatchObject({
      meta: true,
      alt: true,
      key: 'ArrowLeft',
    })
  })

  it('Mod is Cmd on macOS and Ctrl elsewhere; other modifiers must match exactly', () => {
    const [modK] = parseShortcut('Mod+K')
    if (!modK) throw new Error('no chord')
    expect(matches(modK, key('k', { metaKey: true }), true)).toBe(true)
    expect(matches(modK, key('k', { ctrlKey: true }), true)).toBe(false)
    expect(matches(modK, key('K', { ctrlKey: true }), false)).toBe(true)
    expect(matches(modK, key('k', { ctrlKey: true, shiftKey: true }), false)).toBe(false)
  })

  it('symbol keys ignore Shift, which typing them needs', () => {
    const [help] = parseShortcut('?')
    if (!help) throw new Error('no chord')
    expect(matches(help, key('?', { shiftKey: true }), false)).toBe(true)
    expect(matches(help, key('?', { shiftKey: true, ctrlKey: true }), false)).toBe(false)
  })

  it('Space names the space key, shown as "Space" (FEAT-REGISTER transaction.toggleLines)', () => {
    const [space] = parseShortcut('Space')
    if (!space) throw new Error('no chord')
    expect(matches(space, key(' '), false)).toBe(true)
    expect(isSingleKey([space])).toBe(true)
    expect(formatShortcut([space], false)).toEqual(['Space'])
  })

  it('single keys have no Mod, Ctrl, Alt or Meta', () => {
    expect(isSingleKey(parseShortcut('?'))).toBe(true)
    expect(isSingleKey(parseShortcut('G O'))).toBe(true)
    expect(isSingleKey(parseShortcut('Mod+K'))).toBe(false)
    expect(isSingleKey(parseShortcut('F6'))).toBe(false)
  })

  it('formats per platform for KKbd', () => {
    expect(formatShortcut(parseShortcut('Mod+Shift+L'), true)).toEqual(['⌘', '⇧', 'L'])
    expect(formatShortcut(parseShortcut('Mod+Shift+L'), false)).toEqual(['Ctrl', 'Shift', 'L'])
  })

  it('RESERVED_WEB covers every row of UX-APP-SHELL 7.4', () => {
    for (const s of [
      'Mod+T',
      'Ctrl+Tab',
      'Mod+9',
      'Cmd+Alt+ArrowLeft',
      'F5',
      'Mod+Shift+Delete',
      'Backspace',
      'F12',
      'Mod+E',
      'Alt+D',
      'Ctrl+Cmd+F',
      'Mod+K',
    ]) {
      expect(RESERVED_WEB, s).toContain(s)
    }
    expect(RESERVED_WEB.length).toBeGreaterThanOrEqual(60)
  })
})
