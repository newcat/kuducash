import type {
  ImportSourceInput,
  ImportSourceKind,
  OcashClient,
  OperationName,
  Request,
  Response,
} from './client'
import { OcashError } from './errors'
import type { ImportSourceDto } from './generated/types'

export type MockHandlers = Partial<{
  [K in OperationName]: (r: Request<K>) => Response<K> | Promise<Response<K>>
}> & {
  /** Web uploads (`createImportSource({ file })`); recorded as the call `upload`. */
  upload?: (file: File) => ImportSourceDto | Promise<ImportSourceDto>
}

type Recorded = { name: OperationName | 'upload'; request: unknown }

/** A client for tests and the gallery; an operation without a handler fails. */
export function createMockClient(
  handlers: MockHandlers,
  mode: 'desktop' | 'web' = 'web',
): OcashClient & { calls: Recorded[] } {
  const calls: Recorded[] = []
  const client: OcashClient & { calls: Recorded[] } = {
    mode,
    calls,
    async createImportSource(
      input: ImportSourceInput,
      kind: ImportSourceKind = 'book',
    ): Promise<ImportSourceDto> {
      if ('path' in input) {
        const name = kind === 'statement' ? 'statement_source_from_path' : 'import_source_from_path'
        return await client.call(name, { path: input.path })
      }
      calls.push({ name: 'upload', request: { file_name: input.file.name, kind } })
      if (!handlers.upload) throw new OcashError('api.unknown_operation')
      return await handlers.upload(input.file)
    },
    async call<K extends OperationName>(name: K, request: Request<K>): Promise<Response<K>> {
      calls.push({ name, request })
      const handler = handlers[name] as
        ((r: Request<K>) => Response<K> | Promise<Response<K>>) | undefined
      if (!handler) throw new OcashError('api.unknown_operation')
      return await handler(request)
    },
  }
  return client
}
