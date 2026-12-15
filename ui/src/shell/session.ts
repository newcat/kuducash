import type { QueryClient } from '@tanstack/vue-query'
import { shallowRef } from 'vue'
import { useI18n } from 'vue-i18n'
import { KuduCashError } from '@/api/errors'
import { presentError } from '@/api/present'
import { useToast } from '@/design-system/components/toast'
import { confirmDiscardImport } from '@/features/import-bank/guard'
import { useDraftsStore } from '@/stores/drafts'
import { useShellStore } from '@/stores/shell'

/** The open discard question; DiscardDraftsDialog answers it (UX-APP-SHELL 4.7). */
export const discardRequest = shallowRef<{ answer: (discard: boolean) => void } | null>(null)

/** Asks before drafts would be lost: true to go on (drafts discarded), false to keep them. */
export async function confirmDiscard(): Promise<boolean> {
  // A bank import under review asks first, in its own words (FEAT-IMPORT-BANK 2.5).
  if (!(await confirmDiscardImport())) return false
  const drafts = useDraftsStore()
  if (drafts.count === 0) return true
  discardRequest.value?.answer(false)
  return new Promise((resolve) => {
    discardRequest.value = {
      answer: (discard) => {
        discardRequest.value = null
        resolve(discard)
      },
    }
  })
}

/** Runs `action` once the user agreed to lose their drafts, or at once when there are none. */
export async function confirmDiscardThen(action: () => Promise<void>): Promise<void> {
  if (await confirmDiscard()) await action()
}

/**
 * For actions that call the client directly (undo, redo, lock): a session error moves the shell
 * to Unlock or Start like the session watch does; any other error is shown as a toast
 * (UX-PRINCIPLES P8). Call it during setup.
 */
export function useFailureReport(): (error: unknown) => void {
  const shell = useShellStore()
  const toast = useToast()
  const i18n = useI18n()
  return (error) => {
    const e = KuduCashError.from(error)
    if (e.isSession) {
      shell.sessionLost(e)
      return
    }
    toast.show({
      text: presentError(
        e,
        (key, params) => i18n.t(key, params ?? {}),
        (key) => i18n.te(key),
      ).message,
      tone: 'danger',
    })
  }
}

/**
 * Session errors from any query or mutation move the shell to Unlock or Start (UX-APP-SHELL
 * 4.5). They aren't retried (retryPolicy) and show no toast.
 */
export function installSessionWatch(queryClient: QueryClient): () => void {
  const shell = useShellStore()
  const seen = (error: unknown) => {
    if (error instanceof KuduCashError && error.isSession) shell.sessionLost(error)
  }
  const stopQueries = queryClient.getQueryCache().subscribe((event) => {
    if (event.type === 'updated' && event.action.type === 'error') seen(event.action.error)
  })
  const stopMutations = queryClient.getMutationCache().subscribe((event) => {
    if (event.type === 'updated' && event.action.type === 'error') seen(event.action.error)
  })
  return () => {
    stopQueries()
    stopMutations()
  }
}
