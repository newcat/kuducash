import { invoke } from '@tauri-apps/api/core'
import type { CallOptions, OcashClient, OperationName, Request, Response } from './client'
import { OcashError } from './errors'

type Invoke = (cmd: string, args: Record<string, unknown>) => Promise<unknown>

/** The one Tauri command `api` (ADR 0003 decision 2). */
export function createTauriClient(invokeImpl: Invoke = invoke): OcashClient {
  return {
    mode: 'desktop',
    async call<K extends OperationName>(
      name: K,
      request: Request<K>,
      _options?: CallOptions,
    ): Promise<Response<K>> {
      try {
        return (await invokeImpl('api', { name, request })) as Response<K>
      } catch (e) {
        throw OcashError.from(e)
      }
    },
  }
}
