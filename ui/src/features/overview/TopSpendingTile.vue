<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText, OverviewPeriodDto } from '@/api/generated/types'
import { useReportFormat } from '@/features/reports/useReportFormat'
import FigureTile from './FigureTile.vue'
import { barPercents, topSpendingLink } from './present'
import { useOverviewFigure } from './queries'

/** The biggest spending categories in the period, as bars (FEAT-OVERVIEW 2.3). */
const props = defineProps<{ today: DateText; period: OverviewPeriodDto }>()
const { t } = useI18n()
const query = useOverviewFigure('top_spending', props.today, props.period)
const {
  money,
  marker: valueMarker,
  accountById,
} = useReportFormat({
  buckets: ref([]),
  kind: ref('month'),
  currency: ref(''),
})

const data = computed(() => {
  const d = query.data.value
  return d?.kind === 'top_spending' ? d : null
})
const rows = computed(() => {
  const d = data.value
  if (d === null) return []
  const widths = barPercents(d.categories.map((c) => c.total.known.amount))
  return d.categories.map((c, i) => ({
    id: c.account,
    name: accountById.value.get(c.account)?.name ?? '',
    amount: money(c.total.known.amount, c.total.known.commodity),
    width: `${String(widths[i])}%`,
  }))
})
const marker = computed(() => (data.value ? (valueMarker(data.value.total)?.text ?? null) : null))
const empty = computed(() => data.value !== null && rows.value.length === 0)
const year = computed(() => props.period === 'this_year')
const title = computed(() =>
  t(year.value ? 'overview.top_spending.title_year' : 'overview.top_spending.title'),
)
const emptyText = computed(() =>
  t(year.value ? 'overview.top_spending.empty_year' : 'overview.top_spending.empty'),
)
const link = computed(() =>
  topSpendingLink(props.today, props.period, data.value?.category ?? null),
)
const label = computed(() => {
  if (data.value === null) return null
  const details = empty.value
    ? emptyText.value
    : rows.value.map((r) => `${r.name} ${r.amount}`).join(', ')
  return t('overview.tile_label', {
    title: title.value,
    details: [details, marker.value].filter((s) => s).join(', '),
  })
})
</script>

<template>
  <FigureTile :title="title" :to="link" :query="query" :label="label" :marker="marker">
    <template v-if="data" #value>
      <span v-if="empty" class="top-spending__empty">{{ emptyText }}</span>
    </template>
    <template v-if="data && !empty" #extra>
      <ul class="top-spending">
        <li v-for="r in rows" :key="r.id" class="top-spending__row">
          <span class="top-spending__name">{{ r.name }}</span>
          <span class="top-spending__amount">{{ r.amount }}</span>
          <span class="top-spending__track" aria-hidden="true">
            <span class="top-spending__bar" data-testid="bar" :style="{ inlineSize: r.width }" />
          </span>
        </li>
      </ul>
    </template>
  </FigureTile>
</template>

<style scoped>
.top-spending__empty {
  font-size: var(--k-text-md);
  font-weight: var(--k-weight-regular);
  color: var(--k-color-text-muted);
}
.top-spending {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  margin: 0;
  padding: 0;
  list-style: none;
}
.top-spending__row {
  display: grid;
  grid-template-columns: 1fr auto;
  gap: var(--k-space-2) var(--k-space-3);
}
.top-spending__amount {
  font-variant-numeric: var(--k-font-numeric);
}
.top-spending__track {
  grid-column: 1 / -1;
  block-size: var(--k-space-3);
}
.top-spending__bar {
  display: block;
  block-size: 100%;
  background: var(--k-color-chart-1);
  border-radius: var(--k-radius-sm);
}
</style>
