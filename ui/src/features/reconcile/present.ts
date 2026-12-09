import Decimal from 'decimal.js'
import type {
  AccountDto,
  CommodityDto,
  DecimalText,
  ReconcileSummaryDto,
} from '@/api/generated/types'
import type { FormatContext, Translate } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { msg, type MessageKey } from '@/i18n/msg'

/**
 * Whether Reconcile… is offered for `account` (FEAT-RECONCILE 1.1): a non-placeholder Asset
 * or Liability account in a currency. The core checks the same; this is a class check.
 */
export function canReconcile(account: AccountDto, commodity: CommodityDto | undefined): boolean {
  return (
    !account.placeholder &&
    (account.class === 'asset' || account.class === 'liability') &&
    commodity?.is_currency === true
  )
}

/** The ending-balance field's label (FEAT-RECONCILE 3.1, 7.1). */
export function balanceLabel(account: AccountDto, expert: boolean): MessageKey {
  if (expert) return msg('reconcile.balance.expert')
  return account.class === 'liability'
    ? msg('reconcile.balance.liability')
    : msg('reconcile.balance.asset')
}

/** "+€2,400.00 in · −€42.50 out" (FEAT-RECONCILE 4.3), from the core's sums. */
export function tickedText(
  s: ReconcileSummaryDto,
  view: CommodityView,
  ctx: FormatContext,
  t: Translate,
): string {
  return t('reconcile.summary.ticked_value', {
    in: formatMoney(s.ticked_in, view, ctx, { sign: 'always' }),
    out: formatMoney(s.ticked_out, view, ctx, { sign: 'always' }),
  })
}

/**
 * Expert mode's plain reading of the typed raw balance (FEAT-RECONCILE 7.1): a Liability's
 * debit-positive balance negated is the amount owed. A live preview while typing (AGENTS.md
 * 5.4); the core converts the stored value itself.
 */
export function expertHint(
  typed: DecimalText | null,
  account: AccountDto,
  view: CommodityView,
  ctx: FormatContext,
  t: Translate,
): string | null {
  if (typed === null) return null
  if (account.class === 'liability') {
    const owed = new Decimal(typed).neg().toFixed()
    return t('reconcile.hint.liability.expert', { amount: formatMoney(owed, view, ctx) })
  }
  return t('reconcile.hint.asset.expert', { amount: formatMoney(typed, view, ctx) })
}
