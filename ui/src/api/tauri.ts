import { invoke } from '@tauri-apps/api/core'
import type {
  CallOptions,
  ImportSourceInput,
  ImportSourceKind,
  KuduCashClient,
  OperationName,
  Request,
  Response,
} from './client'
import type { ImportSourceDto } from './generated/types'
import { KuduCashError } from './errors'

type Invoke = (cmd: string, args: Record<string, unknown>) => Promise<unknown>

/** The one Tauri command `api` (ADR 0003 decision 2). */
export function createTauriClient(invokeImpl: Invoke = invoke): KuduCashClient {
  const client: KuduCashClient = {
    mode: 'desktop',
    /** The chosen file stays where it is; the core reads it (ADR 0012 decision 3). */
    async createImportSource(
      input: ImportSourceInput,
      kind: ImportSourceKind = 'book',
    ): Promise<ImportSourceDto> {
      if (!('path' in input)) throw new KuduCashError('client.unexpected')
      const name = kind === 'statement' ? 'statement_source_from_path' : 'import_source_from_path'
      return await client.call(name, { path: input.path })
    },
    async call<K extends OperationName>(
      name: K,
      request: Request<K>,
      _options?: CallOptions,
    ): Promise<Response<K>> {
      try {
        return (await invokeImpl('api', { name, request })) as Response<K>
      } catch (e) {
        throw KuduCashError.from(e)
      }
    },
  }
  return client
}
