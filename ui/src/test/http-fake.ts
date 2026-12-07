import { createHttpClient } from '@/api/http'
import type { MockHandlers } from '@/api/mock'

/** An HTTP client over a fake `fetch` that answers from mock handlers; `offline` makes fetch reject. */
export function fakeHttp(handlers: MockHandlers, onConnection: (up: boolean) => void) {
  const state = { offline: false, fetches: [] as string[] }
  const fetchImpl = (async (url: string, init: RequestInit) => {
    const name = url.replace('/api/v1/', '')
    state.fetches.push(name)
    if (state.offline) throw new TypeError('Failed to fetch')
    const handler = (handlers as Record<string, ((r: unknown) => unknown) | undefined>)[name]
    if (!handler)
      return new Response(JSON.stringify({ code: 'api.unknown_operation' }), { status: 400 })
    const body: unknown = await handler(
      JSON.parse(typeof init.body === 'string' ? init.body : '{}'),
    )
    return new Response(JSON.stringify(body ?? {}), { status: 200 })
  }) as unknown as typeof fetch
  return { client: createHttpClient(fetchImpl, onConnection), state }
}
