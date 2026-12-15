import type { ApiError } from './generated/types'

function isApiError(e: unknown): e is ApiError {
  return typeof e === 'object' && e !== null && typeof (e as { code?: unknown }).code === 'string'
}

/** An error from the core or the transport. `code` is translated by the UI (NFR-I18N 7.5). */
export class KuduCashError extends Error {
  readonly code: string
  readonly params: Readonly<Record<string, string>>
  readonly details: readonly ApiError[]

  constructor(code: string, params: Record<string, string> = {}, details: ApiError[] = []) {
    super(code)
    this.name = 'KuduCashError'
    this.code = code
    this.params = params
    this.details = details
  }

  /** The server or the IPC couldn't be reached. */
  static network(): KuduCashError {
    return new KuduCashError('client.network')
  }

  /** ApiError-shaped values keep their fields; anything else is `client.unexpected`. */
  static from(e: unknown): KuduCashError {
    if (e instanceof KuduCashError) return e
    if (isApiError(e)) return new KuduCashError(e.code, e.params ?? {}, e.details ?? [])
    return new KuduCashError('client.unexpected')
  }

  get isSession(): boolean {
    return this.code.startsWith('session.')
  }
}
