<script setup lang="ts">
import Decimal from 'decimal.js'
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText, OverviewPeriodDto } from '@/api/generated/types'
import { useReportFormat } from '@/features/reports/useReportFormat'
import FigureTile from './FigureTile.vue'
import { netWorthLink } from './present'
import { useOverviewFigure } from './queries'
import Sparkline from './Sparkline.vue'

/** Net worth today, its change over the period and 12 months as a sparkline (2.1). */
const props = defineProps<{ today: DateText; period: OverviewPeriodDto }>()
const { t } = useI18n()
const query = useOverviewFigure('net_worth', props.today, props.period)
const {
  money,
  marker: valueMarker,
  incompleteOnly,
} = useReportFormat({
  buckets: ref([]),
  kind: ref('month'),
  currency: ref(''),
})

const data = computed(() => {
  const d = query.data.value
  return d?.kind === 'net_worth' ? d : null
})
const value = computed(() =>
  data.value === null ? '' : money(data.value.today.known.amount, data.value.today.known.commodity),
)
const change = computed(() => {
  const c = data.value?.change
  return c === undefined
    ? ''
    : t(
        props.period === 'this_year'
          ? 'overview.net_worth.change_year'
          : 'overview.net_worth.change',
        { amount: money(c.known.amount, c.known.commodity, 'always') },
      )
})
const increased = computed(
  () => data.value !== null && new Decimal(data.value.change.known.amount).gt(0),
)
const marker = computed(() => (data.value ? (valueMarker(data.value.today)?.text ?? null) : null))
const changeMarker = computed(() =>
  data.value ? (valueMarker(data.value.change)?.text ?? null) : null,
)
/** An incomplete month is a gap, never a zero. */
const values = computed(
  () => data.value?.points.map((p) => (incompleteOnly(p) === null ? p.known.amount : null)) ?? [],
)
const label = computed(() =>
  data.value === null
    ? null
    : t('overview.tile_label', {
        title: t('overview.net_worth.title'),
        details: [value.value, marker.value, change.value, changeMarker.value]
          .filter((s) => s)
          .join(', '),
      }),
)
</script>

<template>
  <FigureTile
    :title="t('overview.net_worth.title')"
    :to="netWorthLink"
    :query="query"
    :label="label"
    :marker="marker ?? changeMarker"
  >
    <template v-if="data" #value>{{ value }}</template>
    <template v-if="data" #context>
      <span class="figure-change" :class="{ 'figure-change--positive': increased }">{{
        change
      }}</span>
    </template>
    <template v-if="data" #extra><Sparkline :values="values" /></template>
  </FigureTile>
</template>

<style scoped>
.figure-change--positive {
  color: var(--o-color-positive);
}
</style>
