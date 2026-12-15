import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { ref } from 'vue'
import { KuduCashError } from '@/api/errors'
import { createMockClient } from '@/api/mock'
import { resetToasts, useToast } from '@/design-system/components/toast'
import { installDesktopIdleLock, installWebIdleWarning } from './idle'

const t = (key: string) =>
  ({
    'session.idle_warning': 'This book locks in 60 seconds.',
    'session.stay_unlocked': 'Stay unlocked',
  })[key] ?? key
const key = () => window.dispatchEvent(new KeyboardEvent('keydown', { key: 'a' }))

describe('inactivity', () => {
  let stop: () => void = () => undefined
  beforeEach(() => {
    vi.useFakeTimers()
    resetToasts()
  })
  afterEach(() => {
    stop()
    vi.useRealTimers()
  })

  it('NFR-SECURITY-AC7: a session the server ended is reported, from the poll and from a touch', async () => {
    const lost: string[] = []
    const client = createMockClient({
      session_status: () => {
        throw new KuduCashError('session.idle')
      },
      session_touch: () => {
        throw new KuduCashError('session.expired')
      },
    })
    stop = installWebIdleWarning({
      client,
      toast: useToast(),
      t,
      sessionLost: (e) => lost.push(e.code),
    })
    await vi.advanceTimersByTimeAsync(30_000)
    expect(lost).toEqual(['session.idle'])
    key()
    await vi.advanceTimersByTimeAsync(0)
    expect(lost).toEqual(['session.idle', 'session.expired'])
  })

  it('a failed poll for another reason (network) reports nothing', async () => {
    const lost: string[] = []
    const client = createMockClient({
      session_status: () => {
        throw KuduCashError.network()
      },
    })
    stop = installWebIdleWarning({
      client,
      toast: useToast(),
      t,
      sessionLost: (e) => lost.push(e.code),
    })
    await vi.advanceTimersByTimeAsync(30_000)
    expect(lost).toEqual([])
  })

  it('NFR-SECURITY-AC7: the warning toast appears at 60 s left; Stay unlocked touches the session; activity touches at most once a minute', async () => {
    let left = 900
    const client = createMockClient({
      session_status: () => ({
        idle_seconds_left: left,
        max_seconds_left: 3600,
        file_name: 'household.kuducash',
      }),
      session_touch: () => ({}),
    })
    const toast = useToast()
    stop = installWebIdleWarning({ client, toast, t, sessionLost: () => undefined })
    const touches = () => client.calls.filter((c) => c.name === 'session_touch').length
    // Polls run in the background: they don't count as activity on the server.
    await vi.advanceTimersByTimeAsync(30_000)
    expect(client.calls.filter((c) => c.name === 'session_status')).toHaveLength(1)
    expect(toast.toasts.value).toHaveLength(0)

    // Activity: one touch, then none for a minute.
    key()
    key()
    await vi.advanceTimersByTimeAsync(0)
    expect(touches()).toBe(1)
    await vi.advanceTimersByTimeAsync(30_000)
    key()
    expect(touches()).toBe(1)
    await vi.advanceTimersByTimeAsync(31_000)
    key()
    await vi.advanceTimersByTimeAsync(0)
    expect(touches()).toBe(2)

    // 90 s left at a poll: an extra check 5 s before the warning (at 65 s left → after 25 s).
    left = 90
    await vi.advanceTimersByTimeAsync(30_000)
    left = 60
    await vi.advanceTimersByTimeAsync(25_000)
    expect(toast.toasts.value.map((x) => x.text)).toEqual(['This book locks in 60 seconds.'])
    const action = toast.toasts.value[0]?.action
    expect(action?.label).toBe('Stay unlocked')
    await action?.run()
    expect(touches()).toBe(3)
    expect(toast.toasts.value).toHaveLength(0)
  })

  it('NFR-SECURITY-AC8: desktop never locks by default; with 5 minutes it locks after 5 minutes without input', async () => {
    const minutes = ref(0)
    const encrypted = ref(true)
    const lock = vi.fn(async () => {})
    stop = installDesktopIdleLock({ minutes, encrypted, lock })
    await vi.advanceTimersByTimeAsync(3 * 3600_000)
    expect(lock).not.toHaveBeenCalled()

    minutes.value = 5
    await vi.advanceTimersByTimeAsync(4 * 60_000)
    key()
    await vi.advanceTimersByTimeAsync(4 * 60_000 + 59_000)
    expect(lock).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(1000)
    expect(lock).toHaveBeenCalledOnce()
  })

  it('an unencrypted book never locks', async () => {
    const lock = vi.fn(async () => {})
    stop = installDesktopIdleLock({ minutes: ref(5), encrypted: ref(false), lock })
    await vi.advanceTimersByTimeAsync(3600_000)
    expect(lock).not.toHaveBeenCalled()
  })
})
