import { computed, onBeforeUnmount, ref, watch, type Ref } from 'vue'
import { useFormat } from '@/i18n/context'
import { formatDuration } from '@/i18n/format/duration'

/**
 * A live countdown from `seconds` (FEAT-UNLOCK 6.2): `text` is the time left in words, and
 * `running` turns false at 0, when Unlock is enabled again. Setting `seconds` restarts it.
 */
export function useCountdown(seconds: Ref<number | null>) {
  const ctx = useFormat()
  const left = ref(0)
  let timer: ReturnType<typeof setInterval> | null = null
  const stop = () => {
    if (timer) clearInterval(timer)
    timer = null
  }
  watch(
    seconds,
    (s) => {
      stop()
      left.value = Math.max(0, Math.ceil(s ?? 0))
      if (left.value === 0) return
      timer = setInterval(() => {
        left.value = Math.max(0, left.value - 1)
        if (left.value === 0) {
          stop()
          seconds.value = null
        }
      }, 1000)
    },
    { immediate: true },
  )
  onBeforeUnmount(stop)
  return {
    running: computed(() => left.value > 0),
    text: computed(() => formatDuration(left.value, ctx.value)),
  }
}
