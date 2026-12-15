import { KuduCashError } from '@/api/errors'
import { useShellStore } from '@/stores/shell'

/**
 * Tabs of one browser share the session cookie; a lock or unlock in one is announced to the
 * others so they follow within a second (FEAT-UNLOCK 6.4). Without BroadcastChannel tabs
 * switch on their next request.
 */
export type TabMessage = { type: 'locked'; reason: string } | { type: 'unlocked' }

/** The part of BroadcastChannel tab sync uses. */
export interface TabChannel {
  onmessage: ((e: MessageEvent) => void) | null
  postMessage(data: unknown): void
  close(): void
}

const CHANNEL = 'kuducash.session'

let channel: TabChannel | null = null

function defaultFactory(): ((name: string) => TabChannel) | null {
  return typeof BroadcastChannel === 'undefined' ? null : (name) => new BroadcastChannel(name)
}

function isMessage(v: unknown): v is TabMessage {
  if (typeof v !== 'object' || v === null) return false
  const m = v as { type?: unknown; reason?: unknown }
  return m.type === 'unlocked' || (m.type === 'locked' && typeof m.reason === 'string')
}

/** Listens for other tabs; returns the uninstall function. `null` means no BroadcastChannel. */
export function installTabSync(
  factory: ((name: string) => TabChannel) | null = defaultFactory(),
): () => void {
  if (!factory) return () => undefined
  const shell = useShellStore()
  const mine = factory(CHANNEL)
  channel = mine
  mine.onmessage = (e) => {
    const data: unknown = e.data
    if (!isMessage(data)) return
    if (data.type === 'locked') {
      // Only session codes move the shell; anything else is ignored.
      if (data.reason.startsWith('session.')) shell.sessionLost(new KuduCashError(data.reason))
    } else {
      void shell.boot()
    }
  }
  return () => {
    mine.onmessage = null
    mine.close()
    if (channel === mine) channel = null
  }
}

/** Tells the other tabs; does nothing without tab sync. */
export function broadcast(message: TabMessage): void {
  channel?.postMessage(message)
}
