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
export interface KuduCashClient {
  readonly mode: 'desktop' | 'web'
  call<K extends OperationName>(
    name: K,
    request: Request<K>,
    options?: CallOptions,
  ): Promise<Response<K>>
  /**
   * A file for the GnuCash import (or, with `kind` 'statement', for the bank statement import) as an import source (ADR 0012): desktop registers a
   * chosen path, web mode uploads the file. The other kind of input is refused.
   */
  createImportSource(input: ImportSourceInput, kind?: ImportSourceKind): Promise<ImportSourceDto>
}

/** What an import source is for: a GnuCash book (the default) or a bank statement. */
export type ImportSourceKind = 'book' | 'statement'

export type ImportSourceInput = { path: string } | { file: File }
