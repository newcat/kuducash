import type { QueryClient } from '@tanstack/vue-query'
import { shallowRef } from 'vue'
import { OcashError } from '@/api/errors'
import { useDraftsStore } from '@/stores/drafts'
import { useShellStore } from '@/stores/shell'

/** The open discard question; DiscardDraftsDialog answers it (UX-APP-SHELL 4.7). */
export const discardRequest = shallowRef<{ answer: (discard: boolean) => void } | null>(null)

/** Asks before drafts would be lost: true to go on (drafts discarded), false to keep them. */
export function confirmDiscard(): Promise<boolean> {
  const drafts = useDraftsStore()
  if (drafts.count === 0) return Promise.resolve(true)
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
 * Session errors from any query or mutation move the shell to Unlock or Start (UX-APP-SHELL
 * 4.5). They aren't retried (retryPolicy) and show no toast.
 */
export function installSessionWatch(queryClient: QueryClient): () => void {
  const shell = useShellStore()
  const seen = (error: unknown) => {
    if (error instanceof OcashError && error.isSession) shell.sessionLost(error)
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
