import { defineStore } from 'pinia'
import { hasInjectionContext, inject, ref } from 'vue'
import { routerKey } from 'vue-router'
import type { DecimalText } from '@/api/generated/types'
import { searchQuery, type SearchUrl } from './url'

/**
 * The search of this window or tab (FEAT-SEARCH 2.3): the text and the amount range, which never
 * go in the route, and what Back restores. Memory only: nothing here is written to storage
 * (NFR-SECURITY).
 */
export const useSearchSession = defineStore('search-session', () => {
  const router = hasInjectionContext() ? inject(routerKey, null) : null
  const text = ref('')
  const amountFrom = ref<DecimalText | null>(null)
  const amountTo = ref<DecimalText | null>(null)
  /** The route's query as it was last shown, so `/` returns to this session's search. */
  const lastQuery = ref<Record<string, string>>({})
  /** The selected result per route URL, so Back restores it (UX-APP-SHELL 4.2). */
  const selected = ref<Record<string, string>>({})
  /** Focus the text with its content selected, once the view is there (FEAT-SEARCH 1.1). */
  const focusPending = ref(false)
  const focusTick = ref(0)

  function requestFocus(): void {
    focusPending.value = true
    focusTick.value += 1
  }

  return {
    text,
    amountFrom,
    amountTo,
    lastQuery,
    focusPending,
    focusTick,
    requestFocus,
    selectedIn: (url: string): string | null => selected.value[url] ?? null,
    select(url: string, transaction: string): void {
      selected.value = { ...selected.value, [url]: transaction }
    },
    /** Opens search with `text` and `query` (the palette and the register, FEAT-SEARCH 1.2, 1.3). */
    async open(newText: string, query: SearchUrl): Promise<void> {
      text.value = newText
      amountFrom.value = null
      amountTo.value = null
      lastQuery.value = searchQuery(query)
      requestFocus()
      await router?.push({ path: '/search', query: lastQuery.value })
    },
  }
})
