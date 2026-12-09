import { defineStore } from 'pinia'
import { ref } from 'vue'

/** The selected entry per list URL, so Back restores it (UX-APP-SHELL 4.2). */
export const useHistorySession = defineStore('history-session', () => {
  const selected = ref<Record<string, number>>({})
  return {
    selectedIn: (url: string): number | null => selected.value[url] ?? null,
    select(url: string, seq: number): void {
      selected.value = { ...selected.value, [url]: seq }
    },
  }
})
