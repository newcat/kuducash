import { ref } from 'vue'
import type { KuduCashClient } from '@/api/client'
import type { DeviceStatusDto } from '@/api/generated/types'
import type { useShellStore } from '@/stores/shell'

/** The protection dialog that's open, if any; Settings and the palette both open them. */
export type ProtectionDialog = 'protect' | 'change' | 'show' | 'remove'
export const openDialog = ref<ProtectionDialog | null>(null)

/** This device's keychain state for the open book (desktop; FEAT-BOOK-ENCRYPTION 9). */
export const deviceStatus = ref<DeviceStatusDto | null>(null)

export async function refreshDeviceStatus(client: KuduCashClient): Promise<void> {
  try {
    deviceStatus.value = await client.call('device_status', {}, { background: true })
  } catch {
    deviceStatus.value = null
  }
}

/** The open book's protection changed: the shell shows the new state. */
export function setEncrypted(shell: ReturnType<typeof useShellStore>, encrypted: boolean): void {
  if (shell.state.kind === 'open')
    shell.state = { ...shell.state, book: { ...shell.state.book, encrypted } }
}
