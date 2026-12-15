<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText, ReportPeriodDto, SignModeDto } from '@/api/generated/types'
import KIcon from '@/design-system/components/KIcon.vue'
import { formatDate } from '@/i18n/format/date'
import { usePrefsStore } from '@/stores/prefs'
import ChartFrame, { type ChartItem } from './charts/ChartFrame.vue'
import IncompleteMessage from './charts/IncompleteMessage.vue'
import LineChart from './charts/LineChart.vue'
import type { LineSeries, LineTip } from './charts/lineTypes'
import { monthYear } from './present'
import { useReport } from './queries'
import ReportState from './ReportState.vue'
import ReportTable from './ReportTable.vue'
import { treeRows, type ReportRow, type ReportSection } from './reportTable'
import { useReportFormat } from './useReportFormat'

/**
 * The Net worth report (FEAT-REPORTS-BASIC 4): headline, line chart or table, and the balance
 * sheet on the period's last day. Every figure is the core's; this formats and draws.
 */
const props = defineProps<{ period: ReportPeriodDto; today: DateText; sign: SignModeDto }>()
// The view passes every report the same props; this one reads only the three it needs.
defineOptions({ inheritAttrs: false })

const { t } = useI18n()
const prefs = usePrefsStore()

const query = useReport(
  'report_net_worth',
  computed(() => ({ period: props.period, today: props.today, sign: props.sign })),
)
const report = computed(() => {
  const r = query.data.value
  return r?.kind === 'ready' ? r.report : null
})

const expert = computed(() => prefs.prefs.expert)
const names = computed(() => ({
  own: expert.value ? t('reports.net_worth.own_expert.expert') : t('reports.net_worth.own'),
  owe: expert.value ? t('reports.net_worth.owe_expert.expert') : t('reports.net_worth.owe'),
  net: t('reports.net_worth.net'),
}))

const points = computed(() => report.value?.points ?? [])
const buckets = computed(() => points.value.map((p) => p.bucket))
const kind = computed(() => report.value?.period.kind ?? 'month')
const currency = computed(() => report.value?.today_net.known.commodity ?? '')
const { commodity, accountById, money, label, span, incompleteOnly, valueLine, ctx } =
  useReportFormat({ buckets, kind, currency })

/** "+€8,420.10 since Jan 2026": the core's change over the period, from its first month. */
const since = computed(() => {
  const r = report.value
  if (r === null) return ''
  return t('reports.net_worth.since', {
    amount: money(r.change.known.amount, r.change.known.commodity, 'always'),
    month: monthYear(r.period.first, ctx.value),
  })
})
const todayText = computed(() =>
  report.value === null ? '' : money(report.value.today_net.known.amount),
)
const todayMarker = computed(() => incompleteOnly(report.value?.today_net))
const changeMarker = computed(() => incompleteOnly(report.value?.change))

const series = computed<LineSeries[]>(() => [
  {
    name: names.value.own,
    values: points.value.map((p) => p.own),
    emphasis: false,
    tone: 'var(--k-color-text-muted)',
  },
  {
    name: names.value.owe,
    values: points.value.map((p) => p.owe),
    emphasis: false,
    tone: 'var(--k-color-text-muted)',
  },
  {
    name: names.value.net,
    values: points.value.map((p) => p.net),
    emphasis: true,
    tone: 'var(--k-color-chart-1)',
  },
])

const tips = computed<LineTip[]>(() =>
  points.value.map((p, i) => ({
    title: label(i),
    lines: series.value.map((s) => {
      const v = s.values[i]
      return v === undefined ? { text: '', marker: false } : valueLine(s.name, v)
    }),
  })),
)
const items = computed<ChartItem[]>(() =>
  points.value.map((p, i) => ({
    id: p.bucket.first,
    text: t('reports.net_worth.item', {
      label: tips.value[i]?.title ?? '',
      values: (tips.value[i]?.lines ?? []).map((l) => l.text).join(', '),
    }),
    activatable: false,
  })),
)

const chartName = computed(() => t('reports.net_worth.chart_name', span()))
const summary = computed(() =>
  t('reports.net_worth.summary', { amount: todayText.value, change: since.value }),
)

// Table: newest bucket first.
const columns = computed(() => [names.value.own, names.value.owe, names.value.net])
const bucketSection = computed<ReportSection>(() => ({
  id: 'buckets',
  rows: points.value
    .map((p, i): ReportRow => ({
      id: p.bucket.first,
      label: label(i),
      cells: [p.own, p.owe, p.net],
    }))
    .reverse(),
}))

/** The balance sheet: each group's total (the last bucket ends on the last day), then its tree. */
const sheetSection = computed<ReportSection>(() => {
  const r = report.value
  const last = points.value[points.value.length - 1]
  const rows: ReportRow[] = []
  if (r !== null && last !== undefined) {
    rows.push(
      ...treeRows(
        [
          { cls: 'asset', name: names.value.own, total: last.own },
          { cls: 'liability', name: names.value.owe, total: last.owe },
        ],
        r.balance_sheet,
        accountById.value,
        (row) => row.value,
      ),
    )
  }
  return {
    id: 'sheet',
    heading: t('reports.net_worth.balance_sheet', {
      date: r === null ? '' : formatDate(r.period.last, ctx.value, 'medium'),
    }),
    rows,
  }
})
</script>

<template>
  <ReportState :query="query">
    <div v-if="report !== null" class="net-worth">
      <p class="net-worth__headline">
        <strong class="net-worth__amount">{{ todayText }}</strong>
        <KIcon
          v-if="todayMarker !== null"
          :icon="TriangleAlert"
          class="net-worth__marker"
          :label="todayMarker.text"
        />
        <span class="net-worth__since">{{ since }}</span>
        <KIcon
          v-if="changeMarker !== null"
          :icon="TriangleAlert"
          class="net-worth__marker"
          :label="changeMarker.text"
        />
      </p>
      <IncompleteMessage :missing="report.missing" :buckets="buckets" :kind="kind" />
      <template v-if="prefs.prefs.reportView === 'chart'">
        <ChartFrame :name="chartName" :summary="summary" :items="items">
          <template #default="{ active, focused, width, height }">
            <LineChart
              :series="series"
              :buckets="buckets"
              :kind="kind"
              :tips="tips"
              :format="(amount: string) => money(amount)"
              :width="width"
              :height="height"
              :active="active"
              :focused="focused"
            />
          </template>
        </ChartFrame>
      </template>
      <template v-else>
        <ReportTable
          :caption="t('reports.tab.net_worth')"
          :row-header="t('reports.period.label')"
          :columns="columns"
          :sections="[bucketSection]"
          :commodity="commodity"
        />
        <ReportTable
          :caption="sheetSection.heading ?? ''"
          :row-header="t('reports.net_worth.account')"
          :columns="[t('reports.net_worth.balance')]"
          :sections="[sheetSection]"
          :commodity="commodity"
        />
      </template>
    </div>
  </ReportState>
</template>

<style scoped>
.net-worth {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
}
.net-worth__headline {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: var(--k-space-3);
  margin: 0;
}
.net-worth__amount {
  font-size: var(--k-text-xl);
  font-weight: var(--k-weight-semibold);
  font-variant-numeric: var(--k-font-numeric);
}
.net-worth__since {
  color: var(--k-color-text-muted);
  font-variant-numeric: var(--k-font-numeric);
}
.net-worth__marker {
  color: var(--k-color-warning);
}
</style>
