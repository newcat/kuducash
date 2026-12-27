import { computed, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AggregateValuationDto, BucketDto, BucketKindDto } from '@/api/generated/types'
import { useAllAccounts, useAllCommodities } from '@/api/queries'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import type { TipLine } from './charts/lineTypes'
import { valueMarker } from './markers'
import { bucketLabel } from './present'

const UNKNOWN: CommodityView = { kind: 'currency', code: 'XXX', scale: 2 }

/**
 * What every report body formats with: commodities and accounts by id, money in the report's
 * currency, bucket labels, and the warning text of values. Formatting only; the core's numbers
 * are never changed.
 */
export function useReportFormat(o: {
  buckets: Ref<readonly BucketDto[]>
  kind: Ref<BucketKindDto>
  /** The commodity id amounts are shown in when none is given. */
  currency: Ref<string>
}) {
  const { t } = useI18n()
  const ctx = useFormat()
  const accounts = useAllAccounts()
  const commodities = useAllCommodities()

  const views = computed(
    () => new Map((commodities.data.value ?? []).map((c) => [c.id, commodityView(c)])),
  )
  const commodity = (id: string): CommodityView => views.value.get(id) ?? UNKNOWN
  const accountById = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))

  const money = (amount: string, id: string = o.currency.value, sign?: 'always') =>
    formatMoney(amount, commodity(id), ctx.value, sign === undefined ? {} : { sign })

  /** The label of bucket `i`; `soFar` false drops "so far" (axis and chart names). */
  const label = (i: number, soFar = true) => {
    const b = o.buckets.value[i]
    return b === undefined
      ? ''
      : bucketLabel(soFar ? b : { ...b, so_far: false }, o.kind.value, ctx.value, t)
  }
  /** The first and last bucket's labels, for "X, {from} to {to}". */
  const span = () => ({ from: label(0, false), to: label(o.buckets.value.length - 1, false) })

  const marker = (v: AggregateValuationDto) => valueMarker(v, commodity, ctx.value, t)
  /** The headline marks only incomplete values; a stale one shows in tooltip and table (3.5). */
  const incompleteOnly = (v: AggregateValuationDto | undefined) => {
    const m = v === undefined ? null : marker(v)
    return m?.kind === 'incomplete' ? m : null
  }
  /** One tooltip or announcement line: "Income: €3,000.00", with the marker's text if any. */
  const valueLine = (name: string, v: AggregateValuationDto): TipLine => {
    const amount = money(v.known.amount, v.known.commodity)
    const m = marker(v)
    return m === null
      ? { text: t('reports.tip.line', { name, amount }), marker: false, name, amount }
      : {
          text: t('reports.tip.line_marked', { name, amount, marker: m.text }),
          marker: true,
          name,
          amount,
          note: m.text,
        }
  }

  return { ctx, commodity, accountById, money, label, span, marker, incompleteOnly, valueLine }
}
