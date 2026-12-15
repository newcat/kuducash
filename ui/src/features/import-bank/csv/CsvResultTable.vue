<script setup lang="ts">
import { CircleAlert } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import type { CsvResultRowDto } from '@/api/generated/types'
import KIcon from '@/design-system/components/KIcon.vue'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import { absolute } from '@/i18n/format/money'
import { formatDecimal } from '@/i18n/format/number'
import { NONE, reasonText } from '../present'

/**
 * The first lines as the review will show them (FEAT-IMPORT-CSV 3.1): date, description,
 * money in, money out and payment text. A line that can't be read says why in words with an icon.
 */
defineProps<{ rows: readonly CsvResultRowDto[] }>()
const { t } = useI18n()
const format = useFormat()

const dateText = (d: string) => formatDate(d, format.value, 'medium')
/** The decimal as the core wrote it, at the places it has, in the locale's format. */
const money = (value: string) => {
  const places = absolute(value).split('.')[1]?.length ?? 0
  return formatDecimal(absolute(value), format.value.formats, places)
}
const isOut = (value: string) => value.startsWith('-')
const reason = (r: CsvResultRowDto): string =>
  r.problem === null
    ? ''
    : (reasonText(r.problem.code, r.problem.params, t, dateText) ?? r.problem.code)
</script>

<template>
  <div class="csv-result">
    <table class="csv-result__table" role="grid" :aria-label="t('import_bank.csv.results')">
      <thead>
        <tr role="row">
          <th role="columnheader" scope="col">{{ t('import_bank.csv.result_date') }}</th>
          <th role="columnheader" scope="col">{{ t('import_bank.csv.result_description') }}</th>
          <th role="columnheader" scope="col" class="csv-result__num">
            {{ t('import_bank.csv.result_in') }}
          </th>
          <th role="columnheader" scope="col" class="csv-result__num">
            {{ t('import_bank.csv.result_out') }}
          </th>
          <th role="columnheader" scope="col">{{ t('import_bank.csv.result_payment_text') }}</th>
        </tr>
      </thead>
      <tbody>
        <template v-for="(r, i) in rows" :key="i">
          <tr role="row">
            <td role="gridcell">{{ r.date === null ? NONE : dateText(r.date) }}</td>
            <td role="gridcell">{{ r.description }}</td>
            <td role="gridcell" class="csv-result__num">
              {{ r.amount !== null && !isOut(r.amount) ? money(r.amount) : '' }}
            </td>
            <td role="gridcell" class="csv-result__num">
              {{ r.amount !== null && isOut(r.amount) ? money(r.amount) : '' }}
            </td>
            <td role="gridcell">{{ r.payment_text }}</td>
          </tr>
          <tr v-if="r.problem !== null" role="row" class="csv-result__problem">
            <td role="gridcell" colspan="5" aria-invalid="true">
              <KIcon :icon="CircleAlert" />
              {{ t('import_bank.csv.problem_cell', { reason: reason(r) }) }}
            </td>
          </tr>
        </template>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.csv-result {
  overflow: auto;
  max-block-size: calc(var(--k-space-9) * 5);
  border: 1px solid var(--k-color-border);
  border-radius: var(--k-radius-md);
}
.csv-result__table {
  border-collapse: collapse;
  min-inline-size: 100%;
  font-size: var(--k-text-body);
}
.csv-result__table th {
  position: sticky;
  inset-block-start: 0;
  background: var(--k-color-surface-raised);
  text-align: start;
  font-weight: var(--k-weight-semibold);
  padding: var(--k-space-2) var(--k-space-3);
}
.csv-result__table td {
  padding: var(--k-space-2) var(--k-space-3);
}
.csv-result__num {
  text-align: end;
  font-variant-numeric: tabular-nums;
}
.csv-result__problem td {
  color: var(--k-color-danger);
  display: table-cell;
}
</style>
