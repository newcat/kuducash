import { computed, type ComputedRef } from 'vue'
import { usePrefsStore } from '@/stores/prefs'

/** Chart height per density in px (FEAT-REPORTS-BASIC 8.4); the loading skeleton uses it too. */
export const CHART_HEIGHTS = { comfortable: 320, compact: 260 } as const

export function useChartHeight(): ComputedRef<number> {
  const prefs = usePrefsStore()
  return computed(() => CHART_HEIGHTS[prefs.prefs.density])
}
