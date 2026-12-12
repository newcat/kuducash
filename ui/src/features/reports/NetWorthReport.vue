<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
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
import { formatDate } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { usePrefsStore } from '@/stores/prefs'
import ChartFrame, { type ChartItem } from './charts/ChartFrame.vue'
import IncompleteMessage from './charts/IncompleteMessage.vue'
import LineChart from './charts/LineChart.vue'
import type { LineSeries, LineTip } from './charts/lineTypes'
import { valueMarker } from './markers'
import { bucketLabel, monthYear } from './present'
import { useReport } from './queries'
import ReportTable from './ReportTable.vue'
import type { ReportRow, ReportSection } from './reportTable'

/**
 * The Net worth report (FEAT-REPORTS-BASIC 4): headline, line chart or table, and the balance
 * sheet on the period's last day. Every figure is the core's; this formats and draws.
 */
const props = defineProps<{ period: ReportPeriodDto; today: DateText; sign: SignModeDto }>()
// The view passes every report the same props; this one reads only the three it needs.
defineOptions({ inheritAttrs: false })

const { t } = useI18n()
const ctx = useFormat()
const prefs = usePrefsStore()
const accounts = useAllAccounts()
const commodities = useAllCommodities()

const query = useReport(
  'report_net_worth',
  computed(() => ({ period: props.period, today: props.today, sign: props.sign })),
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
  own: expert.value ? t('reports.net_worth.own_expert.expert') : t('reports.net_worth.own'),
  owe: expert.value ? t('reports.net_worth.owe_expert.expert') : t('reports.net_worth.owe'),
  net: t('reports.net_worth.net'),
}))

const points = computed(() => report.value?.points ?? [])
const buckets = computed(() => points.value.map((p) => p.bucket))
const kind = computed(() => report.value?.period.kind ?? 'month')
const currency = computed(() => report.value?.today_net.known.commodity ?? '')
const money = (amount: string, id: string = currency.value, sign?: 'always') =>
  formatMoney(amount, commodity(id), ctx.value, sign === undefined ? {} : { sign })
const label = (i: number, soFar = true) => {
  const b = buckets.value[i]
  return b === undefined
    ? ''
    : bucketLabel(soFar ? b : { ...b, so_far: false }, kind.value, ctx.value, t)
}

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
/** The headline marks only incomplete values; a stale one shows in tooltip and table (3.5). */
const incompleteOnly = (v: AggregateValuationDto | undefined) => {
  const m = v === undefined ? null : valueMarker(v, commodity, ctx.value, t)
  return m?.kind === 'incomplete' ? m : null
}
const todayMarker = computed(() => incompleteOnly(report.value?.today_net))
const changeMarker = computed(() => incompleteOnly(report.value?.change))

const series = computed<LineSeries[]>(() => [
  {
    name: names.value.own,
    values: points.value.map((p) => p.own),
    emphasis: false,
    tone: 'var(--o-color-text-muted)',
  },
  {
    name: names.value.owe,
    values: points.value.map((p) => p.owe),
    emphasis: false,
    tone: 'var(--o-color-text-muted)',
  },
  {
    name: names.value.net,
    values: points.value.map((p) => p.net),
    emphasis: true,
    tone: 'var(--o-color-chart-1)',
  },
])

const tips = computed<LineTip[]>(() =>
  points.value.map((p, i) => ({
    title: label(i),
    lines: series.value.map((s) => {
      const v = s.values[i]
      if (v === undefined) return { text: '', marker: false }
      const amount = money(v.known.amount, v.known.commodity)
      const marker = valueMarker(v, commodity, ctx.value, t)
      return marker === null
        ? { text: t('reports.net_worth.line', { name: s.name, amount }), marker: false }
        : {
            text: t('reports.net_worth.line_marked', { name: s.name, amount, marker: marker.text }),
            marker: true,
          }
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

const chartName = computed(() =>
  t('reports.net_worth.chart_name', {
    from: label(0, false),
    to: label(buckets.value.length - 1, false),
  }),
)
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
    const groups = [
      { cls: 'asset', name: names.value.own, total: last.own },
      { cls: 'liability', name: names.value.owe, total: last.owe },
    ] as const
    for (const g of groups) {
      rows.push({ id: `group-${g.cls}`, label: g.name, level: 1, strong: true, cells: [g.total] })
      for (const row of r.balance_sheet) {
        const account = accountById.value.get(row.account)
        if (account?.class !== g.cls) continue
        rows.push({
          id: row.account,
          label: account.name,
          level: row.depth + 2,
          cells: [row.value],
        })
      }
    }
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
  <div v-if="report !== null" class="net-worth">
    <p class="net-worth__headline">
      <strong class="net-worth__amount">{{ todayText }}</strong>
      <OIcon
        v-if="todayMarker !== null"
        :icon="TriangleAlert"
        class="net-worth__marker"
        :label="todayMarker.text"
      />
      <span class="net-worth__since">{{ since }}</span>
      <OIcon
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
</template>

<style scoped>
.net-worth {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-5);
}
.net-worth__headline {
  display: flex;
  align-items: baseline;
  flex-wrap: wrap;
  gap: var(--o-space-3);
  margin: 0;
}
.net-worth__amount {
  font-size: var(--o-text-xl);
  font-weight: var(--o-weight-semibold);
  font-variant-numeric: var(--o-font-numeric);
}
.net-worth__since {
  color: var(--o-color-text-muted);
  font-variant-numeric: var(--o-font-numeric);
}
.net-worth__marker {
  color: var(--o-color-warning);
}
</style>
