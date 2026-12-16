// @vitest-environment node
import { describe, expect, it, vi } from 'vitest'
import { KuduCashError } from './errors'
import { createTauriClient } from './tauri'

describe('Tauri client', () => {
  it('invokes the one api command with name and request', async () => {
    const invoke = vi.fn(() => Promise.resolve({ book: {}, settings: {} }))
    await createTauriClient(invoke).call('book_overview', {})
    expect(invoke).toHaveBeenCalledWith('api', { name: 'book_overview', request: {} })
  })

  it('turns a rejected ApiError into KuduCashError with the same code', async () => {
    const invoke = vi.fn(() => Promise.reject({ code: 'session.missing' }))
    const err = await createTauriClient(invoke)
      .call('book_overview', {})
      .catch((e: unknown) => e)
    expect(err).toBeInstanceOf(KuduCashError)
    expect((err as KuduCashError).code).toBe('session.missing')
    expect((err as KuduCashError).isSession).toBe(true)
  })
})
