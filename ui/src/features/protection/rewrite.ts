import { ref, type Ref } from 'vue'
import type { KuduCashClient } from '@/api/client'
import type { RewritePhaseDto } from '@/api/generated/types'
import type { useConnectionStore } from '@/stores/connection'

/** How often the phase is asked for while the book is rewritten. */
export const PROGRESS_MS = 300

export interface RewriteDeps {
  client: KuduCashClient
  connection: ReturnType<typeof useConnectionStore>
}

export interface Rewrite<T> {
  result: Promise<T>
  /** The current phase (FEAT-BOOK-ENCRYPTION 7.1); null before the first answer. */
  phase: Ref<RewritePhaseDto | null>
  /** Asks the core to stop; refused once the file is being replaced. */
  cancel(): Promise<void>
}

/**
 * Runs a rewrite of the book file (protect, change passphrase, remove protection): polls
 * its phase, and keeps this tab read-only until it ends (FEAT-BOOK-ENCRYPTION 7.2).
 */
export function runRewrite<T>(start: () => Promise<T>, d: RewriteDeps): Rewrite<T> {
  const phase = ref<RewritePhaseDto | null>(null)
  d.connection.rewriting = true
  // An object, so the loop sees the change made when the rewrite ends.
  const state: { polling: boolean } = { polling: true }
  const stillPolling = (): boolean => state.polling
  const poll = async (): Promise<void> => {
    while (state.polling) {
      try {
        const p = await d.client.call('rewrite_progress', {}, { background: true })
        // The rewrite may have ended while this answer was on its way.
        if (stillPolling() && p.phase !== null) phase.value = p.phase
      } catch {
        // A missed answer only delays the next phase shown.
      }
      await new Promise((resolve) => setTimeout(resolve, PROGRESS_MS))
    }
  }
  void poll()
  const result = start().finally(() => {
    state.polling = false
    d.connection.rewriting = false
  })
  return {
    result,
    phase,
    async cancel() {
      if (phase.value === 'replacing' || phase.value === 'done') return
      await d.client.call('cancel_rewrite', {}, { background: true })
    },
  }
}
