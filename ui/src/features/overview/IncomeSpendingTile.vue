<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText, OverviewPeriodDto } from '@/api/generated/types'
import { outcomeText } from '@/features/reports/present'
import { useReportFormat } from '@/features/reports/useReportFormat'
import FigureTile from './FigureTile.vue'
import { incomeSpendingLink } from './present'
import { useOverviewFigure } from './queries'

/** What was saved (or overspent) in the period, with income and spending (FEAT-OVERVIEW 2.2). */
const props = defineProps<{ today: DateText; period: OverviewPeriodDto }>()
const { t } = useI18n()
const query = useOverviewFigure('income_spending', props.today, props.period)
const { money, marker: valueMarker } = useReportFormat({
  buckets: ref([]),
  kind: ref('month'),
  currency: ref(''),
})

const data = computed(() => {
  const d = query.data.value
  return d?.kind === 'income_spending' ? d : null
})
/** The core's sign picks the words: no red, spending more is information (P3). */
const value = computed(() => {
  const v = data.value?.difference
  if (v === undefined) return ''
  const key = v.known.amount.startsWith('-') ? 'spent_long' : 'saved'
  return outcomeText(v, key, money, t)
})
const context = computed(() => {
  const d = data.value
  if (d === null) return ''
  return t('overview.income_spending.line', {
    income: money(d.income.known.amount, d.income.known.commodity),
    spending: money(d.spending.known.amount, d.spending.known.commodity),
  })
})
const marker = computed(() => {
  const d = data.value
  if (d === null) return null
  return (
    [d.difference, d.income, d.spending].map((v) => valueMarker(v)?.text).find((s) => s) ?? null
  )
})
const title = computed(() =>
  t(
    props.period === 'this_year'
      ? 'overview.income_spending.title_year'
      : 'overview.income_spending.title',
  ),
)
const label = computed(() =>
  data.value === null
    ? null
    : t('overview.tile_label', {
        title: title.value,
        details: [value.value, marker.value, context.value].filter((s) => s).join(', '),
      }),
)
</script>

<template>
  <FigureTile
    :title="title"
    :to="incomeSpendingLink"
    :query="query"
    :label="label"
    :marker="marker"
  >
    <template v-if="data" #value>{{ value }}</template>
    <template v-if="data" #context>{{ context }}</template>
  </FigureTile>
</template>
