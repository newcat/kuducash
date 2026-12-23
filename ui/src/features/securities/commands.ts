import type { Router } from 'vue-router'
import { defineCommand, type Command } from '@/commands/registry'
import { msg, type MessageKey } from '@/i18n/msg'
import { useConnectionStore } from '@/stores/connection'
import type { useShellStore } from '@/stores/shell'
import { useSecurityDialogs } from './dialog'

/** One message for all of them: the palette matches the start of each word. */
const synonyms = [msg('command.security.synonyms')]

/** The book-wide securities commands of FEAT-COMMODITIES' UX notes. */
export function securitiesCommands(d: {
  router: Router
  shell: ReturnType<typeof useShellStore>
}): Command[] {
  const open = () => d.shell.state.kind === 'open'
  const connection = useConnectionStore()
  const dialogs = useSecurityDialogs()
  return [
    defineCommand({
      id: 'securities.open',
      label: 'command.securities.open',
      synonyms,
      shortcut: 'G S',
      context: 'open',
      group: 'book',
      available: open,
      run: () => void d.router.push('/securities'),
    }),
    defineCommand({
      id: 'security.add',
      label: 'command.security.add',
      synonyms,
      context: 'open',
      group: 'book',
      available: () => open() && !connection.readOnly,
      run: () => {
        dialogs.openAdd()
      },
    }),
  ]
}

/** Commands on one security: the selected row of Securities, or the security of a price list. */
export function securityCommands(o: {
  context: 'view:securities' | 'view:price-list'
  /** The security they act on; `null` without one, and for a currency. */
  current: () => string | null
  readOnly: () => boolean
}): Command[] {
  const dialogs = useSecurityDialogs()
  const make = (id: string, label: MessageKey, run: (security: string) => void): Command =>
    defineCommand({
      id,
      label,
      synonyms,
      context: o.context,
      group: 'view',
      available: () => o.current() !== null && !o.readOnly(),
      run: () => {
        const security = o.current()
        if (security !== null) run(security)
      },
    })
  return [
    make('security.edit', 'command.security.edit', (id) => {
      dialogs.openEdit(id)
    }),
    make('security.delete', 'command.security.delete', (id) => {
      dialogs.openDelete(id)
    }),
  ]
}
