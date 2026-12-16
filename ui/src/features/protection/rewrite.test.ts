// @vitest-environment node
import { createPinia, setActivePinia } from 'pinia'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { createMockClient } from '@/api/mock'
import { useConnectionStore } from '@/stores/connection'
import { toKeyInput } from './current-key'
import { PROGRESS_MS, runRewrite } from './rewrite'

const KEY = '0C51-260Z-4RPK-8ET2-9585-EQK5-DHSQ-N0C8-HYB9-V95B-PAWW-1HYE-TQE0-NDFR'

describe('runRewrite', () => {
  beforeEach(() => {
    setActivePinia(createPinia())
    vi.useFakeTimers()
  })
  afterEach(() => {
    vi.useRealTimers()
  })

  it('FEAT-BOOK-ENCRYPTION-AC14: polls the phase, is read-only meanwhile, and cancel is refused at replacing', async () => {
    const phases = ['writing', 'verifying', 'replacing'] as const
    let i = 0
    let finish: () => void = () => undefined
    const client = createMockClient({
      rewrite_progress: () => ({ phase: phases[Math.min(i++, phases.length - 1)] ?? null }),
      cancel_rewrite: () => ({}),
    })
    const connection = useConnectionStore()
    const r = runRewrite(
      () =>
        new Promise<string>((resolve) => {
          finish = () => {
            resolve('done')
          }
        }),
      { client, connection },
    )
    expect(connection.readOnly).toBe(true)
    expect(connection.blockedCode).toBe('app.book_busy')
    await vi.advanceTimersByTimeAsync(0)
    expect(r.phase.value).toBe('writing')
    await r.cancel()
    expect(client.calls.filter((c) => c.name === 'cancel_rewrite')).toHaveLength(1)
    await vi.advanceTimersByTimeAsync(PROGRESS_MS * 2)
    expect(r.phase.value).toBe('replacing')
    await r.cancel()
    expect(client.calls.filter((c) => c.name === 'cancel_rewrite')).toHaveLength(1)
    finish()
    await expect(r.result).resolves.toBe('done')
    expect(connection.readOnly).toBe(false)
    const polls = client.calls.filter((c) => c.name === 'rewrite_progress').length
    await vi.advanceTimersByTimeAsync(PROGRESS_MS * 3)
    expect(client.calls.filter((c) => c.name === 'rewrite_progress').length).toBeLessThanOrEqual(
      polls + 1,
    )
  })

  it('a failed rewrite ends the read-only state too', async () => {
    const client = createMockClient({ rewrite_progress: () => ({ phase: null }) })
    const connection = useConnectionStore()
    const r = runRewrite(() => Promise.reject(new Error('x')), { client, connection })
    await expect(r.result).rejects.toThrow('x')
    expect(connection.readOnly).toBe(false)
  })
})

describe('toKeyInput', () => {
  it('FEAT-BOOK-ENCRYPTION-AC8: a valid recovery key, even lower case without hyphens, is a recovery key', async () => {
    expect(await toKeyInput(KEY.toLowerCase().replaceAll('-', ''))).toEqual({
      kind: 'recovery_key',
      recovery_key: KEY,
    })
    expect(await toKeyInput('glacier tulip mortar violin')).toEqual({
      kind: 'passphrase',
      passphrase: 'glacier tulip mortar violin',
    })
    // One wrong character: not a key, so it's tried as a passphrase.
    expect((await toKeyInput(KEY.replace('4RPK', '5RPK'))).kind).toBe('passphrase')
  })
})
