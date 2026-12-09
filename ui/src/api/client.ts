import type { ImportSourceDto, Operations } from './generated/types'

export type OperationName = keyof Operations
export type Request<K extends OperationName> = Operations[K]['request']
export type Response<K extends OperationName> = Operations[K]['response']

export interface CallOptions {
  /** Not user activity: doesn't extend a web session (M4 decision 5). */
  background?: boolean
  signal?: AbortSignal
}

/** The UI's only way to the core (ADR 0003). */
export interface OcashClient {
  readonly mode: 'desktop' | 'web'
  call<K extends OperationName>(
    name: K,
    request: Request<K>,
    options?: CallOptions,
  ): Promise<Response<K>>
  /**
   * A file for the GnuCash import as an import source (ADR 0012): desktop registers a
   * chosen path, web mode uploads the file. The other kind of input is refused.
   */
  createImportSource(input: ImportSourceInput): Promise<ImportSourceDto>
}

export type ImportSourceInput = { path: string } | { file: File }
