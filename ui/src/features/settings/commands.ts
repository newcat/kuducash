import type { Command } from '@/commands/registry'
import { defineCommand } from '@/commands/registry'
import type { MessageKey } from '@/i18n/msg'
import type { Prefs, usePrefsStore } from '@/stores/prefs'

/** Preference changes as palette commands (UX-APP-SHELL 12.3); each only when it changes something. */
export function prefsCommands(prefs: ReturnType<typeof usePrefsStore>): Command[] {
  const setting = <K extends keyof Prefs>(id: string, label: MessageKey, key: K, value: Prefs[K]) =>
    defineCommand({
      id,
      label,
      context: 'open',
      available: () => prefs.prefs[key] !== value,
      run: () => {
        prefs.set(key, value)
      },
    })
  return [
    setting('prefs.density.compact', 'command.prefs.density.compact', 'density', 'compact'),
    setting(
      'prefs.density.comfortable',
      'command.prefs.density.comfortable',
      'density',
      'comfortable',
    ),
    setting('prefs.theme.light', 'command.prefs.theme.light', 'theme', 'light'),
    setting('prefs.theme.dark', 'command.prefs.theme.dark', 'theme', 'dark'),
    setting('prefs.theme.system', 'command.prefs.theme.system', 'theme', 'system'),
    setting('prefs.expert.on', 'command.prefs.expert.on', 'expert', true),
    setting('prefs.expert.off', 'command.prefs.expert.off', 'expert', false),
  ]
}
