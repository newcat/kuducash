import { onBeforeUnmount, ref, watch, type Ref } from 'vue'

export type PendingState = 'idle' | 'running' | 'pending' | 'progress'

/** UX-PRINCIPLES P6: a pending indicator after 300 ms, progress and Cancel after 2 s. */
export const PENDING_AFTER_MS = 300
export const PROGRESS_AFTER_MS = 2000

export function usePending<T>(
  run: (signal: AbortSignal) => Promise<T>,
  opts: { cancellable?: boolean } = {},
): {
  state: Ref<PendingState>
  progress: Ref<number | null>
  cancellable: boolean
  start(): Promise<T>
  cancel(): void
} {
  const state = ref<PendingState>('idle')
  const progress = ref<number | null>(null)
  let controller: AbortController | null = null
  let timers: ReturnType<typeof setTimeout>[] = []
  const clear = () => {
    for (const t of timers) clearTimeout(t)
    timers = []
  }
  return {
    state,
    progress,
    cancellable: opts.cancellable ?? false,
    async start() {
      clear()
      controller = new AbortController()
      const own = controller
      state.value = 'running'
      progress.value = null
      timers = [
        setTimeout(() => {
          if (state.value === 'running') state.value = 'pending'
        }, PENDING_AFTER_MS),
        setTimeout(() => {
          if (state.value !== 'idle') state.value = 'progress'
        }, PROGRESS_AFTER_MS),
      ]
      try {
        return await run(own.signal)
      } finally {
        if (controller === own) {
          clear()
          state.value = 'idle'
          controller = null
        }
      }
    },
    cancel() {
      if (!opts.cancellable || !controller) return
      controller.abort()
      controller = null
      clear()
      state.value = 'idle'
    },
  }
}

/** `flag` once it has been set for 300 ms: the pending indicators of UX-PRINCIPLES P6. */
export function useDelayedFlag(flag: Ref<boolean>, ms: number = PENDING_AFTER_MS): Ref<boolean> {
  const shown = ref(false)
  let timer: ReturnType<typeof setTimeout> | null = null
  const stop = () => {
    if (timer !== null) clearTimeout(timer)
    timer = null
  }
  watch(
    flag,
    (on) => {
      stop()
      if (!on) {
        shown.value = false
        return
      }
      timer = setTimeout(() => {
        shown.value = true
      }, ms)
    },
    { immediate: true },
  )
  onBeforeUnmount(stop)
  return shown
}
