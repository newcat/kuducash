import { defineStore } from 'pinia'
import { ref } from 'vue'
import type { DateText } from '@/api/generated/types'
import { dateParts } from '@/i18n/parse/date'

/** The first day of the month one year before `today` (FEAT-HISTORY 7.2). */
export function defaultShortenDate(today: DateText): DateText {
  const [y, m] = dateParts(today)
  return `${String(y - 1).padStart(4, '0')}-${String(m).padStart(2, '0')}-01`
}

/**
 * Shorten history's state, shared by the dialog, the history view (its KPending and
 * failure message) and the `history.compact` command (FEAT-HISTORY 7).
 */
export const useShortenHistory = defineStore('shorten-history', () => {
  /** Step 1 (choose a date), step 2 (confirm), or neither; dialogs never stack (7.2). */
  const stage = ref<'closed' | 'choose' | 'confirm'>('closed')
  const compacting = ref(false)
  /** The view's message after a failure (7.6). */
  const error = ref<string | null>(null)
  return {
    stage,
    compacting,
    error,
    open(): void {
      if (compacting.value) return
      error.value = null
      stage.value = 'choose'
    },
    close(): void {
      stage.value = 'closed'
    },
  }
})
