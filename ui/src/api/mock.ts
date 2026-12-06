import type { OcashClient, OperationName, Request, Response } from './client'
import { OcashError } from './errors'

export type MockHandlers = Partial<{
  [K in OperationName]: (r: Request<K>) => Response<K> | Promise<Response<K>>
}>

/** A client for tests and the gallery; an operation without a handler fails. */
export function createMockClient(
  handlers: MockHandlers,
  mode: 'desktop' | 'web' = 'web',
): OcashClient & { calls: { name: OperationName; request: unknown }[] } {
  const calls: { name: OperationName; request: unknown }[] = []
  return {
    mode,
    calls,
    async call<K extends OperationName>(name: K, request: Request<K>): Promise<Response<K>> {
      calls.push({ name, request })
      const handler = handlers[name] as
        ((r: Request<K>) => Response<K> | Promise<Response<K>>) | undefined
      if (!handler) throw new OcashError('api.unknown_operation')
      return await handler(request)
    },
  }
}
