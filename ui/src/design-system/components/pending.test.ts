import { flushPromises, mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { testGlobal } from '@/test/global'
import KPending from './KPending.vue'
import { usePending } from './pending'

afterEach(() => {
  vi.useRealTimers()
})

describe('pending', () => {
  it('UX-PRINCIPLES-AC13: pending after 300 ms, progress after 2 s, cancellable', async () => {
    vi.useFakeTimers()
    const p = usePending(
      (s) =>
        new Promise((_, rej) => {
          s.addEventListener('abort', () => {
            rej(new Error('aborted'))
          })
        }),
      { cancellable: true },
    )
    void p.start().catch(() => undefined)
    await vi.advanceTimersByTimeAsync(299)
    expect(p.state.value).toBe('running')
    await vi.advanceTimersByTimeAsync(1)
    expect(p.state.value).toBe('pending')
    await vi.advanceTimersByTimeAsync(1700)
    expect(p.state.value).toBe('progress')
    p.cancel()
    await flushPromises()
    expect(p.state.value).toBe('idle')
  })

  it('a fast operation never shows pending', async () => {
    vi.useFakeTimers()
    const p = usePending(() => Promise.resolve(42))
    await expect(p.start()).resolves.toBe(42)
    expect(p.state.value).toBe('idle')
    await vi.advanceTimersByTimeAsync(3000)
    expect(p.state.value).toBe('idle')
  })

  it('KPending shows a progress bar and a Cancel button', async () => {
    const w = mount(KPending, { props: { progress: 40, cancellable: true }, global: testGlobal() })
    expect(w.get('[role="progressbar"]').attributes('aria-valuenow')).toBe('40')
    await w.get('button').trigger('click')
    expect(w.emitted('cancel')).toHaveLength(1)
    expect(w.get('button').text()).toBe('Cancel')
  })
})
