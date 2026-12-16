// @vitest-environment node
import { createPinia, setActivePinia } from 'pinia'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { useShellStore } from '@/stores/shell'
import { broadcast, installTabSync, type TabChannel } from './tabs'
import { BOOK } from '@/test/shell'

/** Channels with the same name reach each other, like BroadcastChannel across tabs. */
function fakeChannels() {
  const all: FakeChannel[] = []
  class FakeChannel implements TabChannel {
    onmessage: ((e: MessageEvent) => void) | null = null
    constructor(readonly name: string) {
      all.push(this)
    }
    postMessage(data: unknown) {
      for (const c of all)
        if (c !== this && c.name === this.name) c.onmessage?.({ data } as MessageEvent)
    }
    close() {
      all.splice(all.indexOf(this), 1)
    }
  }
  return (name: string) => new FakeChannel(name)
}

describe('tab sync', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
  })

  it('FEAT-UNLOCK-AC13: a locked broadcast moves this tab to unlock; unlocked brings it back', () => {
    const factory = fakeChannels()
    const shell = useShellStore()
    shell.opened(BOOK, { mode: 'web', file: 'Household.kuducash' })
    const boot = vi.spyOn(shell, 'boot').mockResolvedValue()
    const stop = installTabSync(factory)
    // Tab A, in another pinia: its channel is a second instance of the same name.
    const tabA = factory('kuducash.session')
    tabA.postMessage({ type: 'locked', reason: 'session.locked_elsewhere' })
    expect(shell.state).toMatchObject({
      kind: 'unlock',
      reason: 'session.locked_elsewhere',
      target: { mode: 'web', file: 'Household.kuducash' },
    })
    tabA.postMessage({ type: 'unlocked' })
    expect(boot).toHaveBeenCalledOnce()
    // Unknown messages are ignored.
    tabA.postMessage({ type: 'reboot' })
    expect(boot).toHaveBeenCalledOnce()
    stop()
    tabA.postMessage({ type: 'unlocked' })
    expect(boot).toHaveBeenCalledOnce()
  })

  it('broadcast reaches other tabs only', () => {
    const factory = fakeChannels()
    const stop = installTabSync(factory)
    const other = factory('kuducash.session')
    const seen: unknown[] = []
    other.onmessage = (e) => seen.push(e.data)
    broadcast({ type: 'unlocked' })
    expect(seen).toEqual([{ type: 'unlocked' }])
    stop()
  })

  it('is a no-op without BroadcastChannel', () => {
    const stop = installTabSync(null)
    expect(() => {
      broadcast({ type: 'unlocked' })
    }).not.toThrow()
    stop()
  })
})
