import { useI18n } from 'vue-i18n'
import { KuduCashError } from '@/api/errors'
import { presentError } from '@/api/present'
import { useFormat } from '@/i18n/context'
import { formatBytes } from '@/i18n/format/bytes'
import { parseCount } from '@/i18n/parse/count'

/**
 * The inline message for a failed protection change (P8): the catalog text, with the
 * free space needed in words for `app.not_enough_space` (FEAT-BOOK-ENCRYPTION 7.1.1).
 */
export function useProtectionError(): (e: unknown) => string {
  const i18n = useI18n()
  const ctx = useFormat()
  return (e) => {
    const err = KuduCashError.from(e)
    const params = { ...err.params }
    if (err.code === 'app.not_enough_space' && params.size !== undefined)
      params.size = formatBytes(parseCount(params.size, 0), ctx.value)
    return presentError(
      new KuduCashError(err.code, params),
      (k, p) => i18n.t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
  }
}
