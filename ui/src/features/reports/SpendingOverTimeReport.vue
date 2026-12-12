<script setup lang="ts">
import Decimal from 'decimal.js'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type { AggregateValuationDto, DateText, ReportPeriodDto } from '@/api/generated/types'
import { usePrefsStore } from '@/stores/prefs'
import ChartFrame, { type ChartItem } from './charts/ChartFrame.vue'
import ColumnChart from './charts/ColumnChart.vue'
import type { ColumnSeries } from './charts/columnTypes'
import IncompleteMessage from './charts/IncompleteMessage.vue'
import { searchLink } from './present'
import { useReport } from './queries'
import ReportState from './ReportState.vue'
import ReportTable from './ReportTable.vue'
import type { ReportRow, ReportSection } from './reportTable'
import { useReportFormat } from './useReportFormat'

/**
 * The Spending over time report (FEAT-REPORTS-BASIC 7): stacked columns with one segment per
 * category, and the grid of categories by buckets. Which categories get a colour, Other, the
 * totals, stacked values and incomplete markers are the core's; this formats and draws.
 */
const props = defineProps<{ period: ReportPeriodDto; today: DateText }>()
// The view passes every report the same props; this one reads only two.
defineOptions({ inheritAttrs: false })

const { t } = useI18n()
const router = useRouter()
const prefs = usePrefsStore()

const query = useReport(
  'report_spending_over_time',
  computed(() => ({ period: props.period, today: props.today })),
)
const report = computed(() => {
  const r = query.data.value
  return r?.kind === 'ready' ? r.report : null
})

const buckets = computed(() => report.value?.period.buckets ?? [])
const kind = computed(() => report.value?.period.kind ?? 'month')
const currency = computed(() => report.value?.total.known.commodity ?? '')
const { commodity, accountById, money, label, span, marker, valueLine } = useReportFormat({
  buckets,
  kind,
  currency,
})

const rows = computed(() => report.value?.series ?? [])
const nameOf = (account: string | null): string =>
  account === null ? t('reports.over_time.other') : (accountById.value.get(account)?.name ?? '')

/** More than zero, by the text's sign and digits: no arithmetic on the amount. */
const positive = (amount: string): boolean => !amount.startsWith('-') && /[1-9]/.test(amount)
const negative = (amount: string): boolean => amount.startsWith('-') && /[1-9]/.test(amount)

const series = computed<ColumnSeries[]>(() =>
  rows.value.map((r) => ({
    name: nameOf(r.account),
    colour: r.colour,
    // What the core says is stacked: never negative, so the chart decides nothing (7.4).
    values: r.stack.map((c) => c.known.amount),
  })),
)
/** The real value of a series in a bucket (may be negative), for the table and the tooltip. */
const cellAt = (b: number, s: number): AggregateValuationDto | undefined => rows.value[s]?.cells[b]
/** What the series contributes to the stack in a bucket. */
const stackAt = (b: number, s: number): AggregateValuationDto | undefined => rows.value[s]?.stack[b]
const markerAt = (b: number, s: number) => {
  const v = stackAt(b, s)
  return v === undefined ? null : marker(v)
}

/** "Fun: −€30.00 (more refunds than spending)". */
function refundLine(name: string, v: AggregateValuationDto): string {
  return t('reports.over_time.line_note', {
    line: valueLine(name, v).text,
    note: t('reports.over_time.refund_note'),
  })
}
/**
 * A series' tooltip line: what it stacks, with its marker's text. A negative category says so;
 * so does each negative category folded into Other, by name, as it adds nothing to Other's stack.
 */
function itemText(b: number, s: number): string {
  const real = cellAt(b, s)
  const stacked = stackAt(b, s)
  if (real === undefined || stacked === undefined) return ''
  const name = series.value[s]?.name ?? ''
  if (rows.value[s]?.account === null) {
    const refunds = (report.value?.folded ?? [])
      .filter((f) => negative(f.cells[b]?.known.amount ?? '0'))
      .map((f) => refundLine(nameOf(f.account), f.cells[b] as AggregateValuationDto))
    return [valueLine(name, stacked).text, ...refunds].join(', ')
  }
  return negative(real.known.amount) ? refundLine(name, real) : valueLine(name, real).text
}
/** The tooltip lists the categories largest first; comparison only, no arithmetic. */
function tipOrder(b: number): number[] {
  const amount = (s: number) => new Decimal(stackAt(b, s)?.known.amount ?? '0')
  return rows.value.map((_, s) => s).sort((x, y) => amount(y).comparedTo(amount(x)) || x - y)
}
const footer = (b: number): string => {
  const v = report.value?.column_totals[b]
  return v === undefined ? '' : valueLine(t('reports.income_spending.total'), v).text
}

const items = computed<ChartItem[]>(() =>
  buckets.value.map((b, i) => ({
    id: b.first,
    text: t('reports.over_time.item', {
      label: label(i),
      values: [...tipOrder(i).map((s) => itemText(i, s)), footer(i)].join(', '),
    }),
    activatable: true,
    // Up and Down step through every category with a value here, in stacking order.
    segments: rows.value.flatMap((r, s) =>
      /[1-9]/.test(r.cells[i]?.known.amount ?? '0') || /[1-9]/.test(r.stack[i]?.known.amount ?? '0')
        ? [
            {
              series: s,
              text: itemText(i, s),
              activatable: positive(r.stack[i]?.known.amount ?? '0'),
            },
          ]
        : [],
    ),
  })),
)
const summary = computed(() =>
  t('reports.over_time.summary', { amount: money(report.value?.total.known.amount ?? '0') }),
)
const chartName = computed(() => t('reports.over_time.chart_name', span()))

/** A segment opens Search for its category with sub-categories; Other has no category. */
function open(bucket: number, s: number): void {
  const b = buckets.value[bucket]
  const row = rows.value[s]
  if (b === undefined || row === undefined) return
  void router.push(
    row.account === null ? searchLink(b) : searchLink(b, { id: row.account, sub: true }),
  )
}
/** Enter on a bucket has no segment to name, so it opens Search for the bucket's dates. */
function openBucket(id: string): void {
  const b = buckets.value.find((x) => x.first === id)
  if (b !== undefined) void router.push(searchLink(b))
}

function openSegment(id: string, s: number): void {
  const bucket = buckets.value.findIndex((x) => x.first === id)
  if (bucket >= 0) open(bucket, s)
}

const columns = computed(() => [
  ...buckets.value.map((_, i) => label(i)),
  t('reports.income_spending.total'),
])
const row = (
  id: string,
  name: string,
  cells: readonly AggregateValuationDto[],
  total: AggregateValuationDto,
): ReportRow => ({
  id,
  label: name,
  cells: [...cells, total],
  notes: [...cells, total].map((c) =>
    negative(c.known.amount) ? t('reports.over_time.refund_note') : null,
  ),
})
const section = computed<ReportSection>(() => {
  const r = report.value
  if (r === null) return { id: 'grid', rows: [] }
  const body = [...r.series, ...r.folded].map((s, i) =>
    row(s.account ?? `other-${String(i)}`, nameOf(s.account), s.cells, s.total),
  )
  return {
    id: 'grid',
    rows: [
      ...body,
      {
        ...row('total', t('reports.income_spending.total'), r.column_totals, r.total),
        strong: true,
      },
    ],
  }
})
</script>

<template>
  <ReportState :query="query">
    <div v-if="report !== null" class="over-time">
      <IncompleteMessage :missing="report.missing" :buckets="buckets" :kind="kind" />
      <template v-if="prefs.prefs.reportView === 'chart'">
        <ChartFrame
          :name="chartName"
          :summary="summary"
          :items="items"
          :legend="series"
          @activate="openBucket"
          @activate-segment="openSegment"
        >
          <template #default="{ active, focused, segment, width, height, patternId }">
            <ColumnChart
              :series="series"
              :buckets="buckets"
              :kind="kind"
              :stacked="true"
              :item-text="itemText"
              :activatable="(b: number, s: number) => positive(stackAt(b, s)?.known.amount ?? '0')"
              :incomplete="(b: number, s: number) => stackAt(b, s)?.status === 'missing'"
              :marked="(b: number, s: number) => markerAt(b, s) !== null"
              :title="(b: number) => label(b)"
              :footer="footer"
              :tip-order="tipOrder"
              :format="(amount: string) => money(amount)"
              :width="width"
              :height="height"
              :active="active"
              :focused="focused"
              :segment="segment"
              :pattern-id="patternId"
              @activate="open"
            />
          </template>
        </ChartFrame>
      </template>
      <ReportTable
        v-else
        :caption="t('reports.tab.spending_over_time')"
        :row-header="t('reports.over_time.category')"
        :columns="columns"
        :sections="[section]"
        :commodity="commodity"
      />
    </div>
  </ReportState>
</template>

<style scoped>
.over-time {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
}
</style>
