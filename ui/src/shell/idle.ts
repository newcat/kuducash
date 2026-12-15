import { watch, type Ref } from 'vue'
import type { KuduCashClient } from '@/api/client'
import { KuduCashError } from '@/api/errors'
import type { useToast } from '@/design-system/components/toast'

const ACTIVITY = ['keydown', 'pointerdown', 'touchstart'] as const
const POLL_MS = 30_000
const WARN_AT_S = 60
const EARLY_S = 5
const TOUCH_EVERY_MS = 60_000

function onActivity(handler: () => void): () => void {
  for (const type of ACTIVITY)
    window.addEventListener(type, handler, { capture: true, passive: true })
  return () => {
    for (const type of ACTIVITY) window.removeEventListener(type, handler, { capture: true })
  }
}

/**
 * Web mode (NFR-SECURITY 3.2): the server ends idle sessions; the UI warns a minute before.
 * Polls are background requests so they don't count as activity; user input touches the
 * session at most once a minute.
 */
export function installWebIdleWarning(opts: {
  client: KuduCashClient
  toast: ReturnType<typeof useToast>
  t: (key: string) => string
  /** A poll or touch found the session ended (idle or maximum age): the shell shows Unlock. */
  sessionLost: (error: KuduCashError) => void
}): () => void {
  const { client, toast, t } = opts
  // These are direct calls, not queries, so the session watch doesn't see their errors.
  const failed = (e: unknown) => {
    const error = KuduCashError.from(e)
    if (error.isSession) opts.sessionLost(error)
  }
  let lastTouch = -Infinity
  let warning: string | null = null
  let early: ReturnType<typeof setTimeout> | null = null

  const touch = async () => {
    lastTouch = Date.now()
    if (warning) {
      toast.dismiss(warning)
      warning = null
    }
    try {
      await client.call('session_touch', {})
    } catch (e) {
      failed(e)
    }
  }

  const check = async () => {
    let left: number
    try {
      left = (await client.call('session_status', {}, { background: true })).idle_seconds_left
    } catch (e) {
      failed(e)
      return
    }
    if (early) clearTimeout(early)
    early = null
    if (left <= WARN_AT_S) {
      if (!warning) {
        warning = toast.show({
          text: t('session.idle_warning'),
          tone: 'warning',
          durationMs: left * 1000,
          action: { label: t('session.stay_unlocked'), run: touch },
        })
      }
      return
    }
    // One extra check just before the warning is due, if the next poll would be too late.
    const untilEarly = (left - WARN_AT_S - EARLY_S) * 1000
    if (untilEarly < POLL_MS) early = setTimeout(() => void check(), Math.max(untilEarly, 0))
  }

  const poll = setInterval(() => void check(), POLL_MS)
  const stopActivity = onActivity(() => {
    if (Date.now() - lastTouch >= TOUCH_EVERY_MS) void touch()
  })
  return () => {
    clearInterval(poll)
    if (early) clearTimeout(early)
    stopActivity()
  }
}

/**
 * Desktop (NFR-SECURITY 3.3): with "Lock after inactivity" set and an encrypted book, locks
 * after that many minutes without input. Off (0) by default.
 */
export function installDesktopIdleLock(opts: {
  minutes: Ref<number>
  encrypted: Ref<boolean>
  lock: () => Promise<void>
}): () => void {
  let timer: ReturnType<typeof setTimeout> | null = null
  const arm = () => {
    if (timer) clearTimeout(timer)
    timer = null
    if (opts.minutes.value > 0 && opts.encrypted.value) {
      timer = setTimeout(() => void opts.lock(), opts.minutes.value * 60_000)
    }
  }
  const stopWatch = watch([opts.minutes, opts.encrypted], arm, { immediate: true })
  const stopActivity = onActivity(arm)
  return () => {
    stopWatch()
    stopActivity()
    if (timer) clearTimeout(timer)
  }
}
