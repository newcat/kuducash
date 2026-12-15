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

/** `POST /api/v1/<name>` on the page's own origin (ADR 0003, NFR-SECURITY 5.5). */
export function createHttpClient(
  fetchImpl: typeof fetch = (...args) => fetch(...args),
  onConnection?: (up: boolean) => void,
): KuduCashClient {
  /** Sends a request and reads its JSON answer; errors become `KuduCashError`s. */
  async function send(url: string, init: RequestInit): Promise<unknown> {
    let resp: globalThis.Response
    try {
      resp = await fetchImpl(url, { ...init, method: 'POST', credentials: 'same-origin' })
    } catch (e) {
      if (e instanceof DOMException && e.name === 'AbortError') throw e
      onConnection?.(false)
      throw KuduCashError.network()
    }
    onConnection?.(true)
    let body: unknown
    try {
      body = await resp.json()
    } catch {
      throw new KuduCashError('client.unexpected')
    }
    if (!resp.ok) throw KuduCashError.from(body)
    return body
  }
  return {
    mode: 'web',
    /** `POST /api/v1/upload` with the file as the body, streamed by the browser. */
    async createImportSource(
      input: ImportSourceInput,
      kind: ImportSourceKind = 'book',
    ): Promise<ImportSourceDto> {
      if (!('file' in input)) throw new KuduCashError('client.unexpected')
      return (await send('/api/v1/upload', {
        headers: {
          'Content-Type': 'application/octet-stream',
          'X-KuduCash-Request': '1',
          'X-KuduCash-File-Name': encodeURIComponent(input.file.name),
          'X-KuduCash-Upload-Kind': kind,
        },
        body: input.file,
      })) as ImportSourceDto
    },
    async call<K extends OperationName>(
      name: K,
      request: Request<K>,
      options: CallOptions = {},
    ): Promise<Response<K>> {
      const headers: Record<string, string> = {
        'Content-Type': 'application/json',
        'X-KuduCash-Request': '1',
      }
      if (options.background) headers['X-KuduCash-Background'] = '1'
      return (await send(`/api/v1/${name}`, {
        headers,
        body: JSON.stringify(request),
        ...(options.signal ? { signal: options.signal } : {}),
      })) as Response<K>
    },
  }
}
