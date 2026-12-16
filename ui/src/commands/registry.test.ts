// @vitest-environment node
import { createPinia, setActivePinia } from 'pinia'
import { computed } from 'vue'
import { createMemoryHistory } from 'vue-router'
import { describe, expect, it } from 'vitest'
import { createMockClient } from '@/api/mock'
import { createFakePlatform } from '@/platform/fake'
import { createKuduCashRouter } from '@/shell/router'
import { useShellStore } from '@/stores/shell'
import { globalCommands } from './global'
import { shortcutText, useCommandRegistry, type Command } from './registry'
import {
  normalise,
  parseShortcut,
  RESERVED_EXCEPTIONS,
  RESERVED_FOR_LATER,
  RESERVED_WEB,
} from './shortcuts'

const PLATFORMS = [
  { isMac: true, mode: 'desktop' },
  { isMac: false, mode: 'desktop' },
  { isMac: true, mode: 'web' },
  { isMac: false, mode: 'web' },
] as const

function commandsFor(p: (typeof PLATFORMS)[number]): Command[] {
  setActivePinia(createPinia())
  const yes = computed(() => true)
  const text = computed(() => '')
  return globalCommands({
    router: createKuduCashRouter(createMemoryHistory()),
    shell: useShellStore(),
    client: createMockClient({}, p.mode),
    platform: createFakePlatform(p),
    report: () => undefined,
    undo: {
      undoSummary: text,
      redoSummary: text,
      undoLabel: text,
      redoLabel: text,
      canUndo: yes,
      canRedo: yes,
      undo: async () => {},
      redo: async () => {},
    },
    cycleRegion: () => undefined,
  })
}

function shortcutsOf(c: Command, p: (typeof PLATFORMS)[number]): string[] {
  return [c.shortcut, ...(c.extraShortcuts ?? [])]
    .map((s) => shortcutText(s, p))
    .filter((s): s is string => s !== null)
}

describe('command registry', () => {
  it('UX-APP-SHELL-AC13: no two commands in one context share a shortcut', () => {
    for (const p of PLATFORMS) {
      const commands = commandsFor(p)
      const views = new Set(commands.map((c) => c.context).filter((c) => c.startsWith('view:')))
      // Global and open-book commands apply in every view.
      for (const view of [null, ...views]) {
        const seen = new Map<string, string>()
        for (const c of commands.filter(
          (x) => x.context === 'global' || x.context === 'open' || x.context === view,
        )) {
          for (const s of shortcutsOf(c, p)) {
            const key = normalise(parseShortcut(s), p.isMac)
            expect(seen.get(key), `${s} on ${JSON.stringify(p)}`).toBeUndefined()
            seen.set(key, c.id)
          }
        }
      }
    }
  })

  it('UX-APP-SHELL-AC13: no command binds a reserved browser shortcut except Mod+K', () => {
    for (const p of PLATFORMS.filter((x) => x.mode === 'web')) {
      const reserved = new Set(
        RESERVED_WEB.filter((r) => !RESERVED_EXCEPTIONS.includes(r)).map((r) =>
          normalise(parseShortcut(r), p.isMac),
        ),
      )
      for (const c of commandsFor(p)) {
        for (const s of shortcutsOf(c, p))
          expect(reserved.has(normalise(parseShortcut(s), p.isMac)), `${c.id}: ${s}`).toBe(false)
      }
    }
  })

  it('no M5 command takes a shortcut reserved for later features', () => {
    for (const p of PLATFORMS) {
      for (const c of commandsFor(p)) {
        for (const s of shortcutsOf(c, p)) expect(RESERVED_FOR_LATER, c.id).not.toContain(s)
      }
    }
  })

  it('register returns an unregister and inContext filters by view', () => {
    setActivePinia(createPinia())
    const registry = useCommandRegistry()
    const base = {
      label: 'command.go.overview' as const,
      available: () => true,
      run: () => undefined,
    }
    const off = registry.register([
      { ...base, id: 'a', context: 'global' },
      { ...base, id: 'b', context: 'view:register' },
    ])
    expect(registry.inContext(null).map((c) => c.id)).toEqual(['a'])
    expect(registry.inContext('register').map((c) => c.id)).toEqual(['a', 'b'])
    off()
    expect(registry.inContext('register')).toEqual([])
  })
})
