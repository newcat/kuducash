import type { ParamDto, PriceLookupDto } from '@/api/generated/types'
import { msg, type MessageKey } from '@/i18n/msg'

/** What the Online price section shows (FEAT-PRICE-PROVIDERS 5.1). */
export interface LookupSummary {
  provider: { kind: 'none' } | { kind: 'deleted' } | { kind: 'named'; name: string }
  isin: string | null
  params: string[]
}

export function lookupSummary(l: PriceLookupDto): LookupSummary {
  const provider: LookupSummary['provider'] = l.provider_deleted
    ? { kind: 'deleted' }
    : l.provider !== null
      ? { kind: 'named', name: l.provider_name ?? '' }
      : { kind: 'none' }
  return { provider, isin: l.isin, params: l.params.map((p) => `${p.key}: ${p.value}`) }
}

/** A parameter as typed in the dialog. */
export interface ParamRow {
  key: string
  value: string
}

export const MAX_PARAMS = 20
const KEY = /^[a-z0-9_]{1,32}$/
/** 1 to 256 characters (code points), no line breaks. */
const VALUE = /^[^\r\n]{1,256}$/u

const blank = (r: ParamRow) => r.key.trim() === '' && r.value.trim() === ''

/**
 * The inline error of each parameter row that breaks DOM-PRICE-PROVIDER 2.2, by row index. It
 * only saves a round trip: the core's check is the one that counts. Blank rows are ignored.
 */
export function paramErrors(rows: readonly ParamRow[]): Map<number, MessageKey> {
  const out = new Map<number, MessageKey>()
  const seen = new Set<string>()
  rows.forEach((r, i) => {
    if (blank(r)) return
    const key = r.key.trim()
    if (!KEY.test(key)) out.set(i, msg('error.price_lookup.invalid_param_key'))
    else if (seen.has(key)) out.set(i, msg('error.price_lookup.duplicate_param_key'))
    else if (!VALUE.test(r.value)) out.set(i, msg('error.price_lookup.invalid_param_value'))
    seen.add(key)
  })
  return out
}

/** True when every row is acceptable and there aren't too many. */
export function paramsValid(rows: readonly ParamRow[]): boolean {
  return paramErrors(rows).size === 0 && rows.filter((r) => !blank(r)).length <= MAX_PARAMS
}

/**
 * The parameters to send: blank rows left out. The core names a wrong one by its place in
 * this list, so `rowOf` maps that place back to the row of the dialog.
 */
export function submitParams(rows: readonly ParamRow[]): { params: ParamDto[]; rowOf: number[] } {
  const params: ParamDto[] = []
  const rowOf: number[] = []
  rows.forEach((r, i) => {
    if (blank(r)) return
    params.push({ key: r.key.trim(), value: r.value })
    rowOf.push(i)
  })
  return { params, rowOf }
}
