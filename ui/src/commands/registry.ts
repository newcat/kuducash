import { defineStore } from 'pinia'
import { markRaw, shallowRef, type Component } from 'vue'
import type { MenuItem } from '@/design-system/components/menu'
import type { MessageKey } from '@/i18n/msg'
import type { Platform } from '@/platform/platform'
import { parseShortcut, type Shortcut } from './shortcuts'

/** Where a command applies: everywhere, with an open book, or in one view. */
export type CommandContext = 'global' | 'open' | `view:${string}`

/** A shortcut, optionally per platform and desktop only (UX-APP-SHELL 7.2). */
export type ShortcutSpec = string | { mac?: string; other?: string; desktopOnly?: boolean }

/** One user action (UX-APP-SHELL 5.1). Menus, palette, tooltips and help all read these. */
export interface Command {
  id: string
  label: MessageKey
  labelParams?: () => Record<string, string>
  synonyms?: readonly MessageKey[]
  shortcut?: ShortcutSpec
  extraShortcuts?: readonly ShortcutSpec[]
  icon?: Component
  context: CommandContext
  group?: 'global' | 'view' | 'book'
  available: () => boolean
  /** Why the command is unavailable right now, when it says so (e.g. FEAT-REGISTER 10.9). */
  unavailableReason?: () => MessageKey | null
  run: () => void | Promise<void>
}

export function defineCommand(c: Command): Command {
  return markRaw(c)
}

/** The shortcut text of a spec on this platform, or null when it doesn't apply there. */
export function shortcutText(
  spec: ShortcutSpec | undefined,
  platform: Pick<Platform, 'isMac' | 'mode'>,
): string | null {
  if (spec === undefined) return null
  if (typeof spec === 'string') return spec
  if (spec.desktopOnly && platform.mode !== 'desktop') return null
  return (platform.isMac ? (spec.mac ?? spec.other) : spec.other) ?? null
}

export const useCommandRegistry = defineStore('commands', {
  state: () => ({ commands: shallowRef<readonly Command[]>([]) }),
  actions: {
    /** Adds commands; returns the function that removes them again. */
    register(cs: readonly Command[]): () => void {
      const ids = new Set(cs.map((c) => c.id))
      this.commands = [...this.commands.filter((c) => !ids.has(c.id)), ...cs.map((c) => markRaw(c))]
      return () => {
        this.commands = this.commands.filter((c) => !cs.includes(c))
      }
    },
    /** Commands of the global and open-book contexts, and of `view`. */
    inContext(view: string | null): Command[] {
      return this.commands.filter(
        (c) =>
          c.context === 'global' ||
          c.context === 'open' ||
          (view !== null && c.context === `view:${view}`),
      )
    },
    byId(id: string): Command | undefined {
      return this.commands.find((c) => c.id === id)
    },
    shortcutFor(c: Command, platform: Pick<Platform, 'isMac' | 'mode'>): Shortcut | null {
      const text = shortcutText(c.shortcut, platform)
      return text === null ? null : parseShortcut(text)
    },
    /** The primary shortcut and the extras that apply on this platform. */
    shortcutsFor(c: Command, platform: Pick<Platform, 'isMac' | 'mode'>): Shortcut[] {
      return [c.shortcut, ...(c.extraShortcuts ?? [])]
        .map((s) => shortcutText(s, platform))
        .filter((s): s is string => s !== null)
        .map(parseShortcut)
    },
  },
})

/** A menu entry for a command: the same label and shortcut as everywhere else (5.2). */
export function toMenuItem(
  c: Command,
  platform: Pick<Platform, 'isMac' | 'mode'>,
  t: (key: string, params?: Record<string, string>) => string,
): MenuItem {
  const shortcut = shortcutText(c.shortcut, platform)
  return {
    id: c.id,
    label: t(c.label, c.labelParams?.() ?? {}),
    ...(shortcut ? { shortcut } : {}),
    disabled: !c.available(),
    run: () => void c.run(),
  }
}
