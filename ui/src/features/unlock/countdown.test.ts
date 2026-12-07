import { mount } from '@vue/test-utils'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { defineComponent, h, nextTick, ref } from 'vue'
import { testGlobal } from '@/test/global'
import { useCountdown } from './countdown'

describe('useCountdown', () => {
  afterEach(() => {
    vi.useRealTimers()
  })

  it('ticks down in words and stops at zero', async () => {
    vi.useFakeTimers()
    const seconds = ref<number | null>(null)
    let api: ReturnType<typeof useCountdown> | null = null
    mount(
      defineComponent(() => {
        api = useCountdown(seconds)
        return () => h('span')
      }),
      { global: testGlobal() },
    )
    expect(api!.running.value).toBe(false)
    seconds.value = 2
    await nextTick()
    expect(api!.running.value).toBe(true)
    expect(api!.text.value).toBe('2 seconds')
    vi.advanceTimersByTime(1000)
    expect(api!.text.value).toBe('1 second')
    vi.advanceTimersByTime(1000)
    expect(api!.running.value).toBe(false)
    expect(seconds.value).toBeNull()
    seconds.value = 125
    await nextTick()
    expect(api!.text.value).toBe('3 minutes')
  })
})
