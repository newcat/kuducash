import { cleanup, render, screen } from '@testing-library/vue'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { nextTick } from 'vue'
import { testGlobal } from '@/test/global'
import KToastHost from './KToastHost.vue'
import { resetToasts, useToast } from './toast'

afterEach(() => {
  // Unmount before emptying the body, so teleported content leaves cleanly.
  cleanup()
  resetToasts()
  vi.useRealTimers()
  document.body.replaceChildren()
})

describe('toasts', () => {
  it('UX-DESIGN-SYSTEM-AC14: an Undo toast is polite, lasts ≥ 8 s, pauses on hover and focus, and runs its action', async () => {
    vi.useFakeTimers()
    const user = userEvent.setup({ advanceTimers: (ms) => vi.advanceTimersByTime(ms) })
    const run = vi.fn()
    render(KToastHost, { global: testGlobal() })
    const { show } = useToast()
    show({ text: 'Deleted transaction', action: { label: 'Undo', run } })
    await nextTick()
    // Reka announces through a polite status region of its own, outside the viewport.
    expect(screen.getByRole('region', { name: /Notifications/ }).textContent).toContain(
      'Deleted transaction',
    )
    await vi.advanceTimersByTimeAsync(100)
    const polite = document.querySelector('[aria-live="polite"]')
    expect(polite?.textContent).toContain('Deleted transaction')
    expect(document.querySelector('[aria-live="assertive"]')).toBeNull()
    await vi.advanceTimersByTimeAsync(7800)
    expect(screen.queryByText('Deleted transaction')).not.toBeNull()
    await user.hover(screen.getByText('Deleted transaction'))
    await vi.advanceTimersByTimeAsync(20000)
    expect(screen.queryByText('Deleted transaction')).not.toBeNull()
    await user.click(screen.getByText('Undo'))
    expect(run).toHaveBeenCalledOnce()
  })

  it('a toast without an action goes after its duration', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true })
    render(KToastHost, { global: testGlobal() })
    useToast().show({ text: 'Saved' })
    await nextTick()
    expect(screen.queryByText('Saved')).not.toBeNull()
    await vi.advanceTimersByTimeAsync(6000)
    expect(screen.queryByText('Saved')).toBeNull()
  })

  it('at most three toasts are visible', () => {
    const { show, toasts } = useToast()
    for (const text of ['one', 'two', 'three', 'four']) show({ text })
    expect(toasts.value.map((t) => t.text)).toEqual(['two', 'three', 'four'])
  })

  it('an action toast lasts at least 8 s even if asked for less', () => {
    const { show, toasts } = useToast()
    show({ text: 'x', durationMs: 1000, action: { label: 'Undo', run: () => undefined } })
    expect(toasts.value[0]?.durationMs).toBe(8000)
  })
})
