import type { ShareDto } from '@/api/generated/types'
import type { FormatContext, Translate } from '@/i18n/context'
import { formatDecimal } from '@/i18n/format/number'

/**
 * A share as text (FEAT-REPORTS-BASIC 6): "13 %", "<1 %" (with a minus when negative), and "—"
 * when the level has no share. The core rounded it; the decimal string goes to Intl unchanged.
 */
export function shareText(share: ShareDto | null, ctx: FormatContext, t: Translate): string {
  if (share === null) return t('reports.where.no_share')
  if (share.kind === 'below_one') {
    return t(share.negative ? 'reports.where.below_one_negative' : 'reports.where.below_one')
  }
  return t('reports.where.share', { value: formatDecimal(share.value, ctx.formats, 0) })
}
