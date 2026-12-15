import type { Router } from 'vue-router'
import type { KuduCashClient } from '@/api/client'
import { defineCommand, type Command } from '@/commands/registry'
import type { useShellStore } from '@/stores/shell'
import { deviceStatus, openDialog, refreshDeviceStatus, type ProtectionDialog } from './dialogs'

export interface ProtectionDeps {
  client: KuduCashClient
  router: Router
  shell: ReturnType<typeof useShellStore>
  mode: 'desktop' | 'web'
  toast: (text: string) => void
  t: (key: string) => string
}

/** The protection commands of FEAT-BOOK-ENCRYPTION 10, for the palette and the book menu. */
export function protectionCommands(d: ProtectionDeps): Command[] {
  const desktop = d.mode === 'desktop'
  const encrypted = () => d.shell.state.kind === 'open' && d.shell.state.book.encrypted
  const unprotected = () => d.shell.state.kind === 'open' && !d.shell.state.book.encrypted
  // The dialogs live in Settings → Book → Protection.
  const open = (dialog: ProtectionDialog) => async () => {
    await d.router.push('/settings/book')
    openDialog.value = dialog
  }
  return [
    defineCommand({
      id: 'book.protect',
      label: 'command.book.protect',
      context: 'open',
      group: 'book',
      available: () => desktop && unprotected(),
      run: open('protect'),
    }),
    defineCommand({
      id: 'book.changePassphrase',
      label: 'command.book.change_passphrase',
      context: 'open',
      group: 'book',
      available: encrypted,
      run: open('change'),
    }),
    defineCommand({
      id: 'book.showRecoveryKey',
      label: 'command.book.show_recovery_key',
      context: 'open',
      group: 'book',
      available: encrypted,
      run: open('show'),
    }),
    defineCommand({
      id: 'book.removeProtection',
      label: 'command.book.remove_protection',
      context: 'open',
      group: 'book',
      available: () => desktop && encrypted(),
      run: open('remove'),
    }),
    defineCommand({
      id: 'book.rememberOnDevice',
      // The label says what running it does now (FEAT-BOOK-ENCRYPTION 10).
      get label() {
        return deviceStatus.value?.remembered
          ? 'command.book.forget_on_device'
          : 'command.book.remember_on_device'
      },
      context: 'open',
      group: 'book',
      available: () => desktop && encrypted() && (deviceStatus.value?.keychain_available ?? false),
      run: async () => {
        const on = !(deviceStatus.value?.remembered ?? false)
        await d.client.call('remember_device', { on })
        await refreshDeviceStatus(d.client)
        d.toast(d.t(on ? 'protection.section.remembered' : 'protection.section.forgotten'))
      },
    }),
  ]
}
