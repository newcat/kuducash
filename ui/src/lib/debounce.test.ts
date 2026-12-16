// @vitest-environment node
import { afterEach, describe, expect, it, vi } from 'vitest'

// The other tests replace the helper with one `settle` flushes (src/test/setup.ts); this file
// checks the real one, on fake timers so no test waits on the clock.
const { debounce } = await vi.importActual<typeof import('./debounce')>('./debounce')

afterEach(() => {
  vi.useRealTimers()
})

describe('debounce', () => {
  it('runs once, with the last arguments, after the delay since the last call', () => {
    vi.useFakeTimers()
    const seen: string[] = []
    const d = debounce((s: string) => seen.push(s), 200)
    d('a')
    vi.advanceTimersByTime(150)
    d('b')
    vi.advanceTimersByTime(199)
    expect(seen).toEqual([])
    vi.advanceTimersByTime(1)
    expect(seen).toEqual(['b'])
  })

  it('cancel drops the pending call', () => {
    vi.useFakeTimers()
    const seen: string[] = []
    const d = debounce((s: string) => seen.push(s), 100)
    d('a')
    d.cancel()
    vi.advanceTimersByTime(1000)
    expect(seen).toEqual([])
  })

  it('flush runs the pending call now and says whether there was one', () => {
    vi.useFakeTimers()
    const seen: string[] = []
    const d = debounce((s: string) => seen.push(s), 100)
    expect(d.flush()).toBe(false)
    d('a')
    expect(d.flush()).toBe(true)
    expect(seen).toEqual(['a'])
    vi.advanceTimersByTime(1000)
    expect(seen).toEqual(['a'])
  })
})
