<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type {
  AggregateValuationDto,
  DateText,
  ReportPeriodDto,
  SignModeDto,
} from '@/api/generated/types'
import { useAllAccounts, useAllCommodities } from '@/api/queries'
import OIcon from '@/design-system/components/OIcon.vue'
import { useFormat } from '@/i18n/context'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { usePrefsStore } from '@/stores/prefs'
import ChartFrame, { type ChartItem } from './charts/ChartFrame.vue'
import ColumnChart from './charts/ColumnChart.vue'
import type { ColumnSeries } from './charts/columnTypes'
import IncompleteMessage from './charts/IncompleteMessage.vue'
import { valueMarker } from './markers'
import { bucketLabel, monthYear, searchLink } from './present'
import { useReport } from './queries'
import ReportTable from './ReportTable.vue'
import type { ReportRow, ReportSection } from './reportTable'

/**
 * The Income and spending report (FEAT-REPORTS-BASIC 5): headline, grouped columns or table, and
 * the income statement. Every figure is the core's; this formats and draws. Whether the period
 * saved or overspent follows the sign of the core's `difference`, shown without its sign.
 */
const props = defineProps<{ period: ReportPeriodDto; today: DateText; sign: SignModeDto }>()
// The view passes every report the same props; this one reads only the three it needs.
defineOptions({ inheritAttrs: false })

const { t } = useI18n()
const ctx = useFormat()
const router = useRouter()
const prefs = usePrefsStore()
const accounts = useAllAccounts()
const commodities = useAllCommodities()

const query = useReport(
  'report_income_and_spending',
  computed(() => ({ period: props.period, today: props.today })),
)
const report = computed(() => {
  const r = query.data.value
  return r?.kind === 'ready' ? r.report : null
})

const UNKNOWN: CommodityView = { kind: 'currency', code: 'XXX', scale: 2 }
const views = computed(
  () => new Map((commodities.data.value ?? []).map((c) => [c.id, commodityView(c)])),
)
const commodity = (id: string): CommodityView => views.value.get(id) ?? UNKNOWN
const accountById = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))

const expert = computed(() => prefs.prefs.expert)
const names = computed(() => ({
  income: t('reports.income_spending.income'),
  spending: t('reports.income_spending.spending'),
  difference: t('reports.income_spending.difference'),
  // Expert mode names the statement's groups by class.
  incomeGroup: expert.value
    ? t('reports.income_spending.income_group.expert')
    : t('reports.income_spending.income'),
  expenseGroup: expert.value
    ? t('reports.income_spending.expense_group.expert')
    : t('reports.income_spending.spending'),
}))

const flows = computed(() => report.value?.buckets ?? [])
const buckets = computed(() => flows.value.map((f) => f.bucket))
const kind = computed(() => report.value?.period.kind ?? 'month')
const currency = computed(() => report.value?.income.known.commodity ?? '')
const money = (amount: string, id: string = currency.value) =>
  formatMoney(amount, commodity(id), ctx.value)
const label = (i: number, soFar = true) => {
  const b = buckets.value[i]
  return b === undefined
    ? ''
    : bucketLabel(soFar ? b : { ...b, so_far: false }, kind.value, ctx.value, t)
}

/** "Saved €1,670.00" or "Spent €80.00 more": the core's sign picks the words, text drops it. */
function outcome(v: AggregateValuationDto, key: 'saved' | 'spent_short' | 'spent_long'): string {
  const amount = v.known.amount
  const shown = money(amount.startsWith('-') ? amount.slice(1) : amount, v.known.commodity)
  if (key === 'saved') return t('reports.income_spending.saved', { amount: shown })
  if (key === 'spent_short') return t('reports.income_spending.spent_short', { amount: shown })
  return t('reports.income_spending.spent_long', { amount: shown })
}
const saved = (v: AggregateValuationDto) => !v.known.amount.startsWith('-')
const differenceText = (v: AggregateValuationDto) => outcome(v, saved(v) ? 'saved' : 'spent_short')

/** The headline marks only incomplete values; a stale one shows in tooltip and table (3.5). */
const incompleteOnly = (v: AggregateValuationDto | undefined) => {
  const m = v === undefined ? null : valueMarker(v, commodity, ctx.value, t)
  return m?.kind === 'incomplete' ? m : null
}
const headline = computed(() => {
  const r = report.value
  if (r === null) return []
  return [
    {
      id: 'income',
      text: t('reports.income_spending.headline_income', { amount: money(r.income.known.amount) }),
      marker: incompleteOnly(r.income),
    },
    {
      id: 'spending',
      text: t('reports.income_spending.headline_spending', {
        amount: money(r.spending.known.amount),
      }),
      marker: incompleteOnly(r.spending),
    },
    {
      id: 'difference',
      text: outcome(r.difference, saved(r.difference) ? 'saved' : 'spent_long'),
      marker: incompleteOnly(r.difference),
    },
  ]
})
const summary = computed(() => headline.value.map((h) => h.text).join(', '))

const series = computed<ColumnSeries[]>(() => [
  { name: names.value.income, colour: 3, values: flows.value.map((f) => f.income.known.amount) },
  {
    name: names.value.spending,
    colour: 2,
    values: flows.value.map((f) => f.spending.known.amount),
  },
])
const valueAt = (b: number, s: number): AggregateValuationDto | undefined =>
  s === 0 ? flows.value[b]?.income : flows.value[b]?.spending
const markerAt = (b: number, s: number) => {
  const v = valueAt(b, s)
  return v === undefined ? null : valueMarker(v, commodity, ctx.value, t)
}
const itemText = (b: number, s: number): string => {
  const v = valueAt(b, s)
  if (v === undefined) return ''
  const name = series.value[s]?.name ?? ''
  const amount = money(v.known.amount, v.known.commodity)
  const marker = markerAt(b, s)
  return marker === null
    ? t('reports.income_spending.line', { name, amount })
    : t('reports.income_spending.line_marked', { name, amount, marker: marker.text })
}
const footer = (b: number): string => {
  const f = flows.value[b]
  return f === undefined ? '' : differenceText(f.difference)
}

const items = computed<ChartItem[]>(() =>
  flows.value.map((f, i) => ({
    id: f.bucket.first,
    text: t('reports.income_spending.item', {
      label: label(i),
      values: [itemText(i, 0), itemText(i, 1), footer(i)].join(', '),
    }),
    activatable: true,
  })),
)

/** A bar opens Search for its bucket's dates, with no account (5.5). */
function open(index: number): void {
  const b = buckets.value[index]
  if (b !== undefined) void router.push(searchLink(b))
}
const openById = (id: string): void => {
  open(buckets.value.findIndex((b) => b.first === id))
}

const chartName = computed(() =>
  t('reports.income_spending.chart_name', {
    from: label(0, false),
    to: label(buckets.value.length - 1, false),
  }),
)

// Table: newest bucket first, then the totals of the whole period.
const columns = computed(() => [names.value.income, names.value.spending, names.value.difference])
const bucketSection = computed<ReportSection>(() => {
  const r = report.value
  const rows: ReportRow[] = flows.value
    .map((f, i): ReportRow => ({
      id: f.bucket.first,
      label: label(i),
      cells: [f.income, f.spending, f.difference],
    }))
    .reverse()
  if (r !== null) {
    rows.push({
      id: 'total',
      label: t('reports.income_spending.total'),
      strong: true,
      cells: [r.income, r.spending, r.difference],
    })
  }
  return { id: 'buckets', rows }
})

const periodText = computed(() => {
  const r = report.value
  if (r === null) return ''
  const a = monthYear(r.period.first, ctx.value)
  const z = monthYear(r.period.last, ctx.value)
  return a === z ? a : `${a}–${z}`
})

/** The income statement: the Income tree, then the Expense tree, each under its group total. */
const statementSection = computed<ReportSection>(() => {
  const r = report.value
  const rows: ReportRow[] = []
  if (r !== null) {
    const groups = [
      { cls: 'income', name: names.value.incomeGroup, total: r.income },
      { cls: 'expense', name: names.value.expenseGroup, total: r.spending },
    ] as const
    for (const g of groups) {
      rows.push({ id: `group-${g.cls}`, label: g.name, level: 1, strong: true, cells: [g.total] })
      for (const row of r.income_statement) {
        const account = accountById.value.get(row.account)
        if (account?.class !== g.cls) continue
        rows.push({
          id: row.account,
          label: account.name,
          level: row.depth + 2,
          cells: [row.total],
        })
      }
    }
  }
  return {
    id: 'statement',
    heading: t('reports.income_spending.statement', { period: periodText.value }),
    rows,
  }
})
</script>

<template>
  <div v-if="report !== null" class="income-spending">
    <p class="income-spending__headline">
      <template v-for="(h, i) in headline" :key="h.id">
        <span v-if="i > 0" aria-hidden="true">·</span>
        <span class="income-spending__part" :class="{ 'income-spending__part--main': i === 2 }">
          {{ h.text }}
        </span>
        <OIcon
          v-if="h.marker !== null"
          :icon="TriangleAlert"
          class="income-spending__marker"
          :label="h.marker.text"
        />
      </template>
    </p>
    <IncompleteMessage :missing="report.missing" :buckets="buckets" :kind="kind" />
    <template v-if="prefs.prefs.reportView === 'chart'">
      <ChartFrame :name="chartName" :summary="summary" :items="items" @activate="openById">
        <template #default="{ active, focused, width, height, patternId }">
          <ColumnChart
            :series="series"
            :buckets="buckets"
            :kind="kind"
            :stacked="false"
            :item-text="itemText"
            :activatable="() => true"
            :incomplete="(b: number, s: number) => valueAt(b, s)?.status === 'missing'"
            :marked="(b: number, s: number) => markerAt(b, s) !== null"
            :title="(b: number) => label(b)"
            :footer="footer"
            :format="(amount: string) => money(amount)"
            :width="width"
            :height="height"
            :active="active"
            :focused="focused"
            :pattern-id="patternId"
            @activate="open"
          />
        </template>
      </ChartFrame>
    </template>
    <template v-else>
      <ReportTable
        :caption="t('reports.tab.income_and_spending')"
        :row-header="t('reports.period.label')"
        :columns="columns"
        :sections="[bucketSection]"
        :commodity="commodity"
      />
      <ReportTable
        :caption="statementSection.heading ?? ''"
        :row-header="t('reports.income_spending.category')"
        :columns="[t('reports.income_spending.total')]"
        :sections="[statementSection]"
        :commodity="commodity"
      />
    </template>
  </div>
</template>

<style scoped>
.income-spending {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
}
.income-spending__headline {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: var(--o-space-3);
  margin: 0;
  color: var(--o-color-text-muted);
  font-variant-numeric: var(--o-font-numeric);
}
.income-spending__part--main {
  color: var(--o-color-text);
  font-size: var(--o-text-xl);
  font-weight: var(--o-weight-semibold);
}
.income-spending__marker {
  color: var(--o-color-warning);
}
</style>
