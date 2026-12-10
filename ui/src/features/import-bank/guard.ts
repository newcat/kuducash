import { ref, shallowRef } from 'vue'

/**
 * Leaving a review that holds decisions (FEAT-IMPORT-BANK 2.5). The review sets `dirty`
 * while a category, a choice or a skip hasn't been imported; the route guard and the shell's
 * close and lock actions ask `confirmDiscardImport` first. The view shows the question.
 */
export const importGuard = {
  dirty: ref(false),
  /** The open question; the view's dialog answers it. */
  request: shallowRef<{ answer: (discard: boolean) => void } | null>(null),
}

/** True to go on (the decisions are given up), false to keep working. */
export function confirmDiscardImport(): Promise<boolean> {
  if (!importGuard.dirty.value) return Promise.resolve(true)
  importGuard.request.value?.answer(false)
  return new Promise((resolve) => {
    importGuard.request.value = {
      answer: (discard) => {
        importGuard.request.value = null
        resolve(discard)
      },
    }
  })
}
