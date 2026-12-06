import type { CallOptions, OcashClient, OperationName, Request, Response } from './client'
import { OcashError } from './errors'

/** `POST /api/v1/<name>` on the page's own origin (ADR 0003, NFR-SECURITY 5.5). */
export function createHttpClient(
  fetchImpl: typeof fetch = (...args) => fetch(...args),
  onConnection?: (up: boolean) => void,
): OcashClient {
  return {
    mode: 'web',
    async call<K extends OperationName>(
      name: K,
      request: Request<K>,
      options: CallOptions = {},
    ): Promise<Response<K>> {
      const headers: Record<string, string> = {
        'Content-Type': 'application/json',
        'X-Ocash-Request': '1',
      }
      if (options.background) headers['X-Ocash-Background'] = '1'
      let resp: globalThis.Response
      try {
        resp = await fetchImpl(`/api/v1/${name}`, {
          method: 'POST',
          headers,
          credentials: 'same-origin',
          body: JSON.stringify(request),
          ...(options.signal ? { signal: options.signal } : {}),
        })
      } catch (e) {
        if (e instanceof DOMException && e.name === 'AbortError') throw e
        onConnection?.(false)
        throw OcashError.network()
      }
      onConnection?.(true)
      let body: unknown
      try {
        body = await resp.json()
      } catch {
        throw new OcashError('client.unexpected')
      }
      if (!resp.ok) throw OcashError.from(body)
      return body as Response<K>
    },
  }
}
