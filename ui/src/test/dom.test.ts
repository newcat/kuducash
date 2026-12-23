import { afterEach, describe, expect, it } from 'vitest'
import { settle } from './dom'

describe('settle', () => {
  afterEach(() => {
    document.body.replaceChildren()
  })

  // The digest runs on a background thread. 32 MB take far longer than an idle round of
  // `settle`, as a small digest does on a busy machine (the recovery key's checksum).
  it('waits for a running digest and what it renders', async () => {
    void crypto.subtle.digest('SHA-256', new Uint8Array(32 * 1024 * 1024)).then(() => {
      document.body.textContent = 'checked'
    })
    await settle()
    expect(document.body.textContent).toBe('checked')
  })

  it('leaves a failed digest to its caller', async () => {
    const failed = crypto.subtle.digest('no such hash', new Uint8Array(1)).then(
      () => 'done',
      () => 'failed',
    )
    await settle()
    expect(await failed).toBe('failed')
  })
})
