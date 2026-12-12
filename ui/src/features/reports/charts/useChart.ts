import { computed, ref, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { BucketDto, BucketKindDto } from '@/api/generated/types'
import { useFormat } from '@/i18n/context'
import { bucketLabel, thinLabels } from '../present'

/** The bucket labels of the horizontal axis, thinned so that none overlap (8.4). */
export function useBucketAxis(
  buckets: () => readonly BucketDto[],
  kind: () => BucketKindDto,
  plotWidth: Ref<number>,
) {
  const { t } = useI18n()
  const ctx = useFormat()
  const step = computed(() => thinLabels(buckets().length, plotWidth.value))
  return computed(() =>
    buckets().flatMap((b, i) =>
      i % step.value === 0
        ? [{ i, text: bucketLabel({ ...b, so_far: false }, kind(), ctx.value, t) }]
        : [],
    ),
  )
}

/** The bucket whose tooltip shows: the hovered one, else the keyboard-focused one. */
export function useShownBucket(frame: () => { active: number; focused: boolean }) {
  const hovered = ref(-1)
  const shown = computed(() => {
    const { active, focused } = frame()
    return hovered.value >= 0 ? hovered.value : focused && active >= 0 ? active : -1
  })
  return { hovered, shown }
}
