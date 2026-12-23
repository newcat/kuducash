/** The rules of the security form (FEAT-COMMODITIES 2), without the dialog around them. */
import type { AccountDto, CommodityDto, SecurityDraftDto } from '@/api/generated/types'
import type { UiLanguage } from '@/i18n/locale'
import { msg, type MessageKey } from '@/i18n/msg'
import { buildTree, flattenVisible, type TreeNode } from '@/shell/tree'

/** The namespace of a security without an exchange (§2.3); the form shows it as empty. */
export const NO_EXCHANGE = 'OTHER'

/** DOM-MONEY rule 1: decimal places are a whole number from 0 to 18. */
const PLACES = Array.from({ length: 19 }, (_, i) => String(i))
const placesOf = (f: SecurityForm) => PLACES.indexOf(f.places.trim())

/** The fields as typed. */
export interface SecurityForm {
  name: string
  isin: string
  symbol: string
  exchange: string
  places: string
}

export type SecurityField = keyof SecurityForm | 'accountName'

export const emptyForm = (): SecurityForm => ({
  name: '',
  isin: '',
  symbol: '',
  exchange: '',
  places: '4',
})

/** A stored security as the form shows it; an ISIN used as symbol keeps following the ISIN. */
export function formOf(c: CommodityDto): SecurityForm {
  return {
    name: c.name,
    isin: c.isin ?? '',
    symbol: c.symbol === c.isin ? '' : c.symbol,
    exchange: c.namespace === NO_EXCHANGE ? '' : c.namespace,
    places: String(c.scale),
  }
}

/** For a form without errors. The core applies the defaults of §2.3 to what is null. */
export function toDraft(f: SecurityForm): SecurityDraftDto {
  const text = (s: string) => s.trim() || null
  return {
    name: f.name.trim(),
    isin: text(f.isin),
    symbol: text(f.symbol),
    namespace: text(f.exchange),
    scale: placesOf(f),
  }
}

/** The ISIN as the core stores it: without spaces, in uppercase. */
const isinKey = (isin: string) => isin.replace(/\s/g, '').toUpperCase()
/** The namespace the core makes of an exchange (§2.3). */
const namespaceOf = (exchange: string) =>
  exchange
    .trim()
    .toUpperCase()
    .replace(/[^A-Z0-9_]/gu, '_') || NO_EXCHANGE
const symbolKey = (symbol: string) => symbol.normalize('NFC').toLowerCase()

/** What can be told before asking the core; the values are message keys. */
export function formErrors(f: SecurityForm): Partial<Record<SecurityField, MessageKey>> {
  const errors: Partial<Record<SecurityField, MessageKey>> = {}
  if (f.name.trim() === '') errors.name = msg('securities.form.name_missing')
  if (f.isin.trim() === '' && f.symbol.trim() === '')
    errors.isin = msg('error.security.isin_or_symbol_required')
  if (namespaceOf(f.exchange) === 'CURRENCY')
    errors.exchange = msg('error.security.reserved_exchange')
  if (placesOf(f) < 0) errors.places = msg('securities.form.places_invalid')
  return errors
}

const securitiesBut = (all: readonly CommodityDto[], except: string | null) =>
  all.filter((c) => !c.is_currency && c.id !== except)

/** Another security with this ISIN: allowed, with a warning (§2.4). */
export function sameIsin(
  isin: string,
  all: readonly CommodityDto[],
  except: string | null,
): CommodityDto | null {
  const key = isinKey(isin)
  if (key === '') return null
  return securitiesBut(all, except).find((c) => c.isin === key) ?? null
}

/** The security the core refused the form for: same symbol in the same exchange (§2.4). */
export function sameSymbol(
  f: SecurityForm,
  all: readonly CommodityDto[],
  except: string | null,
): CommodityDto | null {
  const namespace = namespaceOf(f.exchange)
  const symbol = symbolKey(f.symbol.trim() || isinKey(f.isin))
  return (
    securitiesBut(all, except).find(
      (c) => c.namespace === namespace && symbolKey(c.symbol) === symbol,
    ) ?? null
  )
}

const ERROR_FIELDS: Readonly<Record<string, SecurityField>> = {
  'money.invalid_name': 'name',
  'money.invalid_symbol': 'symbol',
  'money.duplicate_commodity': 'symbol',
  'money.invalid_namespace': 'exchange',
  'security.reserved_exchange': 'exchange',
  'money.invalid_scale': 'places',
  'money.scale_decrease_blocked': 'places',
  'security.statement_needs_places': 'places',
  'price_lookup.invalid_isin': 'isin',
  'security.isin_or_symbol_required': 'isin',
  'account.duplicate_name': 'accountName',
  'account.invalid_name': 'accountName',
}

/** The field an error of the core belongs to, if any. */
export const fieldOfError = (code: string): SecurityField | null => ERROR_FIELDS[code] ?? null

/** The Asset accounts an account for a security can go inside, in sidebar order (§2.5). */
export function assetParents(accounts: readonly AccountDto[], language: UiLanguage): TreeNode[] {
  const tree = buildTree(accounts, { expert: true, showHidden: false, language })
  return flattenVisible(tree, new Set(tree.byId.keys())).filter((n) => n.class === 'asset')
}

/**
 * The parent that most Investment accounts have (§2.5); `null` is the top level. `order` is
 * the accounts the "Inside" picker offers, in sidebar order: it decides ties, a real parent
 * before the top level, and any other parent doesn't count.
 */
export function defaultParent(
  accounts: readonly AccountDto[],
  order: readonly string[],
): string | null {
  const counts = new Map<string | null, number>()
  for (const a of accounts) {
    if (a.class !== 'asset' || a.kind !== 'investment') continue
    counts.set(a.parent, (counts.get(a.parent) ?? 0) + 1)
  }
  let best: string | null = null
  let most = 0
  for (const parent of [...order, null]) {
    const n = counts.get(parent) ?? 0
    if (n > most) {
      best = parent
      most = n
    }
  }
  return best
}
