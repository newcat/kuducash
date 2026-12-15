<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import type { BarDto, DateText, ReportPeriodDto, ReportSideDto } from '@/api/generated/types'
import KRadioGroup from '@/design-system/components/KRadioGroup.vue'
import ChartFrame, { type ChartItem } from './charts/ChartFrame.vue'
import IncompleteMessage from './charts/IncompleteMessage.vue'
import RankedBars, { type RankedBar } from './charts/RankedBars.vue'
import { searchLink } from './present'
import { useReport } from './queries'
import ReportState from './ReportState.vue'
import ReportTable from './ReportTable.vue'
import type { ReportRow, ReportSection } from './reportTable'
import { shareText } from './share'
import { usePrefsStore } from '@/stores/prefs'
import { useReportFormat } from './useReportFormat'
import { reportQuery } from './url'

/**
 * The Where the money goes report (FEAT-REPORTS-BASIC 6): the Spending / Income switch, a
 * breadcrumb, ranked bars of one level of categories, and the table of that level. Ranking,
 * shares, Other and which categories get a bar are the core's; this formats and draws. The
 * side and the drilled-into category live in the route.
 */
const props = defineProps<{
  period: ReportPeriodDto
  today: DateText
  side: ReportSideDto
  category: string | null
}>()
// The view passes every report the same props; this one ignores `sign`.
defineOptions({ inheritAttrs: false })

const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const prefs = usePrefsStore()

const query = useReport(
  'report_where_the_money_goes',
  computed(() => ({
    period: props.period,
    today: props.today,
    side: props.side,
    category: props.category,
  })),
)
const report = computed(() => {
  const r = query.data.value
  return r?.kind === 'ready' ? r.report : null
})

const buckets = computed(() => report.value?.period.buckets ?? [])
const kind = computed(() => report.value?.period.kind ?? 'month')
const currency = computed(() => report.value?.total.known.commodity ?? '')
const { ctx, commodity, accountById, money, valueLine } = useReportFormat({
  buckets,
  kind,
  currency,
})

const nameOf = (id: string | null): string =>
  id === null ? '' : (accountById.value.get(id)?.name ?? '')
const currentName = computed(() => nameOf(report.value?.category ?? props.category))

// The route: side and category are part of it; the period stays as it is.
const target = (side: ReportSideDto, category: string | null) => ({
  path: route.path,
  query: reportQuery({ period: props.period, side, category }, 'where-the-money-goes'),
})
function go(side: ReportSideDto, category: string | null): void {
  void router.push(target(side, category))
}
const sideModel = computed({
  get: () => props.side,
  // Switching the side starts again from the top level: a category has one side.
  set: (v) => {
    go(v, null)
  },
})
const sides = computed(() => [
  { value: 'spending' as const, label: t('reports.income_spending.spending') },
  { value: 'income' as const, label: t('reports.income_spending.income') },
])

const crumbs = computed(() => {
  const path = report.value?.path ?? []
  return [
    { id: null as string | null, text: t('reports.where.all_categories') },
    ...path.map((id) => ({ id, text: nameOf(id) })),
  ]
})

const barLabel = (b: BarDto): string => {
  if (b.kind.kind === 'other') {
    return t('reports.where.other', { count: String(b.kind.count) }, b.kind.count)
  }
  if (b.kind.kind === 'directly') {
    return t('reports.where.directly', { category: currentName.value })
  }
  return nameOf(b.account)
}
const activatable = (b: BarDto): boolean => b.kind.kind !== 'other'

const bars = computed<RankedBar[]>(() =>
  (report.value?.bars ?? []).map((b) => ({
    label: barLabel(b),
    amount: b.total,
    share: b.share,
    muted: b.kind.kind === 'other',
    activatable: activatable(b),
  })),
)
const tipLine = (i: number) => {
  const b = report.value?.bars[i]
  return b === undefined ? { text: '', marker: false } : valueLine(barLabel(b), b.total)
}
const items = computed<ChartItem[]>(() =>
  (report.value?.bars ?? []).map((b, i) => ({
    id: String(i),
    text: [tipLine(i).text, shareText(b.share, ctx.value, t)].join(', '),
    activatable: activatable(b),
  })),
)

/** A category with sub-categories drills down; a leaf or "directly" bar opens Search (14). */
function open(index: number): void {
  const r = report.value
  const b = r?.bars[index]
  if (r === null || b === undefined) return
  if (b.kind.kind === 'other') return
  const id = b.account ?? r.category
  if (b.kind.kind === 'category' && b.kind.has_children && id !== null) {
    go(props.side, id)
  } else if (id !== null) {
    void router.push(
      searchLink(
        { first: r.period.first, last: r.period.last, so_far: false, whole: true },
        { id, sub: false },
      ),
    )
  }
}
const ids = computed(() => new Map(bars.value.map((_, i) => [String(i), i])))
const openById = (id: string): void => {
  open(ids.value.get(id) ?? -1)
}

const sideName = computed(() =>
  props.side === 'income'
    ? t('reports.income_spending.income')
    : t('reports.income_spending.spending'),
)
const chartName = computed(() =>
  t('reports.where.chart_name', {
    side: sideName.value,
    category: crumbs.value.at(-1)?.text ?? '',
  }),
)
const summary = computed(() =>
  t('reports.where.summary', {
    side: sideName.value,
    amount: report.value === null ? '' : money(report.value.total.known.amount),
  }),
)

const columns = computed(() => [
  t('reports.income_spending.total'),
  t('reports.where.share_column'),
])
const section = computed<ReportSection>(() => {
  const r = report.value
  const rows: ReportRow[] = (r?.rows ?? []).map((row, i) => ({
    id: `${row.account}-${String(i)}`,
    label: row.directly
      ? t('reports.where.directly', { category: nameOf(row.account) })
      : nameOf(row.account),
    level: row.depth + 1,
    cells: [row.total, shareText(row.share, ctx.value, t)],
  }))
  if (r !== null) {
    rows.push({
      id: 'total',
      label: t('reports.income_spending.total'),
      strong: true,
      cells: [r.total, ''],
    })
  }
  return { id: 'level', rows }
})
</script>

<template>
  <ReportState :query="query">
    <div v-if="report !== null" class="where-money">
      <KRadioGroup
        v-model="sideModel"
        class="where-money__side"
        :options="sides"
        :label="t('reports.where.side')"
      />
      <nav class="where-money__crumbs" :aria-label="t('reports.where.breadcrumb')">
        <ol>
          <li v-for="(c, i) in crumbs" :key="c.id ?? 'root'">
            <span v-if="i > 0" aria-hidden="true"> › </span>
            <span v-if="i === crumbs.length - 1" aria-current="location">{{ c.text }}</span>
            <RouterLink v-else :to="target(side, c.id)">{{ c.text }}</RouterLink>
          </li>
        </ol>
      </nav>
      <IncompleteMessage :missing="report.missing" :buckets="buckets" :kind="kind" />
      <template v-if="prefs.prefs.reportView === 'chart'">
        <p v-if="bars.length === 0" class="where-money__empty">{{ t('reports.where.empty') }}</p>
        <ChartFrame
          v-else
          :name="chartName"
          :summary="summary"
          :items="items"
          ranked
          @activate="openById"
        >
          <template #default="{ active, focused, width, height, patternId }">
            <RankedBars
              :bars="bars"
              :format="(amount: string, id: string) => money(amount, id)"
              :tip-line="tipLine"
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
      <ReportTable
        v-else
        :caption="chartName"
        :row-header="t('reports.income_spending.category')"
        :columns="columns"
        :sections="[section]"
        expandable
        :commodity="commodity"
      />
    </div>
  </ReportState>
</template>

<style scoped>
.where-money {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
/* The side switch is one row of two options, like the Chart / Table toggle. */
.where-money__side {
  flex-direction: row;
  gap: var(--k-space-5);
}
.where-money__crumbs ol {
  display: flex;
  flex-wrap: wrap;
  gap: var(--k-space-2);
  margin: 0;
  padding: 0;
  list-style: none;
}
.where-money__empty {
  margin: 0;
  color: var(--k-color-text-muted);
}
</style>
