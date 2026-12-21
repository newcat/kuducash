import type {
  DateText,
  LimitDto,
  PriceOutcomeDto,
  RequestDto,
  WarningDto,
} from '@/api/generated/types'
import { msg, type MessageKey } from '@/i18n/msg'

/** A catalog lookup that takes only parameters. */
export type OutcomeTranslate = (key: MessageKey, params: Record<string, string>) => string

/** What a message needs from its surroundings: the commodity asked for, and number/date formats. */
export interface OutcomeContext {
  symbol: string
  formatDate: (date: DateText) => string
  /** A price string (digits kept as they are) in the locale's number format. */
  formatPrice: (value: string) => string
}

const LIMIT_KEY = {
  memory: msg('price_providers.outcome.limit_memory'),
  requests: msg('price_providers.outcome.limit_requests'),
  response_size: msg('price_providers.outcome.limit_response_size'),
} as const satisfies Record<LimitDto, MessageKey>

/**
 * The plain message of one outcome (DOM-PRICE-PROVIDER 3.6, FEAT-PRICE-PROVIDERS 3.4), and
 * the script line it points at, if any. Nothing here turns a price into a number.
 */
export function outcomeMessage(
  o: PriceOutcomeDto,
  t: OutcomeTranslate,
  ctx: OutcomeContext,
): { text: string; line?: number } {
  switch (o.kind) {
    case 'fetched':
      return {
        text: t('price_providers.outcome.fetched', {
          symbol: ctx.symbol,
          price: ctx.formatPrice(o.price),
          currency: o.currency,
          date: ctx.formatDate(o.date),
        }),
      }
    case 'no_provider':
      return { text: t('price_providers.outcome.no_provider', {}) }
    case 'needs_approval':
      return { text: t('price_providers.editor.run_blocked', {}) }
    case 'invalid_request':
      return {
        text: t('price_providers.outcome.invalid_request', { date: ctx.formatDate(o.date) }),
      }
    case 'script_error':
      return o.line === null
        ? { text: o.message }
        : {
            text: t('price_providers.editor.syntax', { line: String(o.line), message: o.message }),
            line: o.line,
          }
    case 'invalid_result':
      return {
        text: t('price_providers.outcome.invalid_result', { field: o.field, reason: o.reason }),
      }
    case 'network_error':
      return {
        text: t('price_providers.outcome.network_error', { host: o.host, reason: o.reason }),
      }
    case 'timed_out':
      return { text: t('price_providers.outcome.timed_out', {}) }
    case 'limit_exceeded':
      return { text: t(LIMIT_KEY[o.limit], {}) }
  }
}

/** A warning of a fetched price ("This price is from 10 Dec 2026."). */
export function warningMessage(
  w: WarningDto,
  t: OutcomeTranslate,
  formatDate: (date: DateText) => string,
): string {
  return t('price_providers.outcome.price_is_old', { date: formatDate(w.date) })
}

/** "GET api.mybank.example/funds/12345 → 200, 0.4 s"; the query string is never shown. */
export function requestLine(r: RequestDto, t: OutcomeTranslate, locale: string): string {
  const seconds = new Intl.NumberFormat(locale, {
    minimumFractionDigits: 1,
    maximumFractionDigits: 1,
  }).format(r.millis / 1000)
  const where = `${r.host}${r.path}`
  return r.status === null
    ? t('price_providers.test.request_no_answer', { method: r.method, where, seconds })
    : t('price_providers.test.request', {
        method: r.method,
        where,
        status: String(r.status),
        seconds,
      })
}

/** The outcome's name as the core spells it, shown in expert mode: `script_error` → `ScriptError`. */
export function kindName(kind: PriceOutcomeDto['kind']): string {
  return kind
    .split('_')
    .map((w) => w.charAt(0).toUpperCase() + w.slice(1))
    .join('')
}
