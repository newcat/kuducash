import type { Operations } from './generated/types'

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
}
