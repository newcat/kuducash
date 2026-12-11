<script setup lang="ts">
import { TriangleAlert } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import type { AggregateValuationDto } from '@/api/generated/types'
import OAmount from '@/design-system/components/OAmount.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import OTooltip from '@/design-system/components/OTooltip.vue'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { valueMarker } from './markers'
import type { ReportCell, ReportSection } from './reportTable'

/**
 * The table view every report shares (FEAT-REPORTS-BASIC 8.3): a real `table` with headers.
 * A cell is the core's value (shown with its warning icon, incomplete or stale, with the price
 * date in its text), or a plain string such as a share. Rows of a tree carry `level` for
 * `aria-level` and an indent.
 */

const props = defineProps<{
  /** The accessible name of the table. */
  caption: string
  /** The header of the first column, which holds the row headers. */
  rowHeader: string
  columns: readonly string[]
  sections: readonly ReportSection[]
  commodity: (id: string) => CommodityView
}>()
const { t } = useI18n()
const ctx = useFormat()

const marker = (c: AggregateValuationDto) => valueMarker(c, props.commodity, ctx.value, t)
const isValue = (c: ReportCell): c is AggregateValuationDto => c !== null && typeof c !== 'string'
</script>

<template>
  <div class="report-table">
    <table class="report-table__table">
      <caption class="o-visually-hidden">
        {{
          caption
        }}
      </caption>
      <thead>
        <tr>
          <th scope="col" class="report-table__first">{{ rowHeader }}</th>
          <th v-for="c in columns" :key="c" scope="col" class="report-table__number">{{ c }}</th>
        </tr>
      </thead>
      <tbody v-for="s in sections" :key="s.id">
        <tr v-if="s.heading !== undefined">
          <th scope="colgroup" :colspan="columns.length + 1" class="report-table__heading">
            {{ s.heading }}
          </th>
        </tr>
        <tr v-for="r in s.rows" :key="r.id" :aria-level="r.level">
          <th
            scope="row"
            class="report-table__first"
            :class="{ 'report-table__strong': r.strong }"
            :style="{ '--report-level': String((r.level ?? 1) - 1) }"
          >
            {{ r.label }}
          </th>
          <td
            v-for="(c, i) in r.cells"
            :key="i"
            class="report-table__number"
            :class="{ 'report-table__strong': r.strong }"
          >
            <template v-if="isValue(c)">
              <OTooltip v-if="marker(c) !== null" :text="marker(c)?.text ?? ''">
                <span class="report-table__marker" tabindex="0">
                  <OIcon :icon="TriangleAlert" :label="marker(c)?.text ?? ''" />
                </span>
              </OTooltip>
              <OAmount :value="c.known.amount" :commodity="commodity(c.known.commodity)" />
            </template>
            <template v-else>{{ c ?? '' }}</template>
          </td>
        </tr>
      </tbody>
    </table>
  </div>
</template>

<style scoped>
.report-table {
  overflow-x: auto;
}
.report-table__table {
  inline-size: 100%;
  border-collapse: collapse;
}
.report-table__table th,
.report-table__table td {
  padding: var(--o-space-3) var(--o-space-4);
  border-block-end: 1px solid var(--o-color-border-subtle);
  text-align: start;
  font-weight: var(--o-weight-regular);
}
.report-table__table thead th {
  color: var(--o-color-text-muted);
  border-block-end-color: var(--o-color-border);
}
.report-table__number {
  text-align: end !important;
  white-space: nowrap;
}
.report-table__first {
  padding-inline-start: calc(
    var(--o-space-4) + var(--report-level, 0) * var(--o-space-5)
  ) !important;
}
.report-table__strong {
  font-weight: var(--o-weight-semibold) !important;
}
.report-table__heading {
  padding-block-start: var(--o-space-5) !important;
  font-weight: var(--o-weight-semibold) !important;
}
.report-table__marker {
  display: inline-flex;
  margin-inline-end: var(--o-space-2);
  vertical-align: middle;
  color: var(--o-color-warning);
}
</style>
