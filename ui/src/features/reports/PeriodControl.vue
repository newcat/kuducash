<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText, MonthText, ReportPeriodDto } from '@/api/generated/types'
import OSelect from '@/design-system/components/OSelect.vue'
import { useFormat } from '@/i18n/context'
import { dateFormat } from '@/i18n/format/cache'
import { parseCount } from '@/i18n/parse/count'
import { periodChoices, type PeriodChoice } from './url'

/**
 * The period of a report (FEAT-REPORTS-BASIC 2.1): the choices, and for Custom two months. The
 * core resolves the choices to whole months; this only names them.
 */
const props = defineProps<{
  fiscalStart: string
  /** The device's local date, for the months Custom offers. */
  today: DateText
}>()
const period = defineModel<ReportPeriodDto>({ required: true })
const { t } = useI18n()
const ctx = useFormat()

/** How far back Custom offers months: the book's oldest month isn't known to the UI. */
const CUSTOM_YEARS = 20

const choices = computed(() =>
  periodChoices(props.fiscalStart).map((value) => ({ value, label: t(`reports.period.${value}`) })),
)
const choice = computed<PeriodChoice>({
  get: () => period.value.kind,
  set: (kind) => {
    period.value = kind === 'custom' ? lastYear() : { kind }
  },
})

const month = (y: number, m: number): MonthText =>
  `${String(y).padStart(4, '0')}-${String(m).padStart(2, '0')}`
const thisMonth = computed<MonthText>(() => props.today.slice(0, 7))

/** Custom starts as the twelve months ending this month. */
function lastYear(): ReportPeriodDto {
  const y = parseCount(props.today.slice(0, 4), 1)
  const m = parseCount(props.today.slice(5, 7), 1)
  return { kind: 'custom', from: m === 12 ? month(y, 1) : month(y - 1, m + 1), to: thisMonth.value }
}

const label = (m: MonthText) => {
  const [y, mo] = m.split('-').map((x) => parseCount(x, 1)) as [number, number]
  const at = new Date(Date.UTC(2000, mo - 1, 1))
  at.setUTCFullYear(y)
  return dateFormat(ctx.value.formats, { year: 'numeric', month: 'short', timeZone: 'UTC' }).format(
    at,
  )
}

/** Months from this month back, newest first; a chosen month outside the range stays listed. */
const months = computed(() => {
  const y = parseCount(props.today.slice(0, 4), 1)
  const m = parseCount(props.today.slice(5, 7), 1)
  const list: MonthText[] = []
  for (let i = 0; i < CUSTOM_YEARS * 12; i++) {
    const total = y * 12 + (m - 1) - i
    list.push(month(Math.floor(total / 12), (total % 12) + 1))
  }
  const p = period.value
  if (p.kind === 'custom') for (const x of [p.from, p.to]) if (!list.includes(x)) list.push(x)
  return list
    .sort()
    .reverse()
    .map((value) => ({ value, label: label(value) }))
})

/** Changing one end past the other moves the other along, so the range is never reversed. */
function setEnd(end: 'from' | 'to', value: MonthText): void {
  const p = period.value
  if (p.kind !== 'custom') return
  const next = { ...p, [end]: value }
  if (next.from > next.to) next[end === 'from' ? 'to' : 'from'] = value
  period.value = next
}
</script>

<template>
  <div class="period-control">
    <label class="period-control__label">
      {{ t('reports.period.label') }}
      <OSelect v-model="choice" :options="choices" :label="t('reports.period.label')" />
    </label>
    <template v-if="period.kind === 'custom'">
      <OSelect
        :model-value="period.from"
        :options="months"
        :label="t('reports.period.from')"
        @update:model-value="(v: MonthText) => setEnd('from', v)"
      />
      <OSelect
        :model-value="period.to"
        :options="months"
        :label="t('reports.period.to')"
        @update:model-value="(v: MonthText) => setEnd('to', v)"
      />
    </template>
  </div>
</template>

<style scoped>
.period-control {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--o-space-3);
}
.period-control__label {
  display: flex;
  align-items: center;
  gap: var(--o-space-3);
}
</style>
