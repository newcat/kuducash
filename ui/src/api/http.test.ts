// @vitest-environment node
import { describe, expect, it, vi } from 'vitest'
import { KuduCashError } from './errors'
import { createHttpClient } from './http'

interface Recorded {
  url: string
  init: RequestInit
}

function stubFetch(responses: (() => Promise<Response>)[]) {
  const calls: Recorded[] = []
  const impl = vi.fn((url: string, init: RequestInit) => {
    calls.push({ url, init })
    const next = responses.shift()
    if (!next) throw new Error('no response queued')
    return next()
  })
  return { calls, impl: impl as unknown as typeof fetch }
}

const json = (status: number, body: unknown) => () =>
  Promise.resolve(new Response(JSON.stringify(body), { status }))

describe('HTTP client', () => {
  it('posts JSON to /api/v1/<name> with the CSRF header', async () => {
    const f = stubFetch([json(200, { idle_seconds_left: 5, max_seconds_left: 9 })])
    const client = createHttpClient(f.impl)
    const r = await client.call('session_status', {})
    expect(r.idle_seconds_left).toBe(5)
    const { url, init } = f.calls[0]!
    expect(url).toBe('/api/v1/session_status')
    expect(init.method).toBe('POST')
    expect(init.credentials).toBe('same-origin')
    expect(init.body).toBe('{}')
    expect(init.headers).toMatchObject({
      'Content-Type': 'application/json',
      'X-KuduCash-Request': '1',
    })
    expect(init.headers).not.toHaveProperty('X-KuduCash-Background')
  })

  it('marks background calls', async () => {
    const f = stubFetch([json(200, {})])
    await createHttpClient(f.impl).call('session_touch', {}, { background: true })
    expect(f.calls[0]!.init.headers).toMatchObject({ 'X-KuduCash-Background': '1' })
  })

  it('turns an error body into KuduCashError with code and params', async () => {
    const f = stubFetch([
      json(429, { code: 'unlock.too_many_attempts', params: { retry_after_seconds: '30' } }),
    ])
    const err = await createHttpClient(f.impl)
      .call('lock', {})
      .catch((e: unknown) => e)
    expect(err).toBeInstanceOf(KuduCashError)
    expect((err as KuduCashError).code).toBe('unlock.too_many_attempts')
    expect((err as KuduCashError).params).toEqual({ retry_after_seconds: '30' })
  })

  it('reports an unparsable error body as client.unexpected', async () => {
    const f = stubFetch([() => Promise.resolve(new Response('<html>', { status: 502 }))])
    const err = await createHttpClient(f.impl)
      .call('lock', {})
      .catch((e: unknown) => e)
    expect((err as KuduCashError).code).toBe('client.unexpected')
  })

  it('reports a network failure as client.network and tells the connection listener', async () => {
    const f = stubFetch([() => Promise.reject(new TypeError('Failed to fetch')), json(200, {})])
    const onConnection = vi.fn()
    const client = createHttpClient(f.impl, onConnection)
    const err = await client.call('session_touch', {}).catch((e: unknown) => e)
    expect((err as KuduCashError).code).toBe('client.network')
    expect(onConnection).toHaveBeenLastCalledWith(false)
    await client.call('session_touch', {})
    expect(onConnection).toHaveBeenLastCalledWith(true)
  })

  it('never calls another origin', async () => {
    const f = stubFetch([json(200, {}), json(200, {})])
    const client = createHttpClient(f.impl)
    await client.call('session_touch', {})
    await client.call('lock', {})
    expect(f.calls.every((c) => c.url.startsWith('/api/v1/'))).toBe(true)
  })
})
