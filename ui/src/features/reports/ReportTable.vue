<script setup lang="ts">
import { ChevronRight, Info, TriangleAlert } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AggregateValuationDto } from '@/api/generated/types'
import KAmount from '@/design-system/components/KAmount.vue'
import KIcon from '@/design-system/components/KIcon.vue'
import KTooltip from '@/design-system/components/KTooltip.vue'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { valueMarker } from './markers'
import type { ReportCell, ReportRow, ReportSection } from './reportTable'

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
  /**
   * Opt in to expandable rows: a row followed by deeper rows gets a disclosure button, and those
   * rows are hidden until it is opened. Every such row starts collapsed. Off: all rows show.
   */
  expandable?: boolean
}>()
const { t } = useI18n()
const ctx = useFormat()

const marker = (c: AggregateValuationDto) => valueMarker(c, props.commodity, ctx.value, t)
const open = ref<ReadonlySet<string>>(new Set())
// Another report, side or category brings other rows: they start collapsed again.
const rowIds = computed(() => props.sections.flatMap((s) => s.rows.map((r) => r.id)).join('\u0000'))
watch(rowIds, () => {
  open.value = new Set()
})
function toggle(id: string): void {
  const next = new Set(open.value)
  if (!next.delete(id)) next.add(id)
  open.value = next
}

interface ShownRow {
  row: ReportRow
  /** Whether deeper rows follow, so the row can open and close them. */
  parent: boolean
}
/** The rows of a section that show: those under a collapsed row are left out. */
function shown(rows: readonly ReportRow[]): ShownRow[] {
  const out: ShownRow[] = []
  let hiddenBelow = Infinity
  rows.forEach((row, i) => {
    const level = row.level ?? 1
    if (level > hiddenBelow) return
    hiddenBelow = Infinity
    const parent = props.expandable && (rows[i + 1]?.level ?? 1) > level
    out.push({ row, parent })
    if (parent && !open.value.has(row.id)) hiddenBelow = level
  })
  return out
}
const visible = computed(() => new Map(props.sections.map((s) => [s.id, shown(s.rows)])))

const isValue = (c: ReportCell): c is AggregateValuationDto => c !== null && typeof c !== 'string'
</script>

<template>
  <div class="report-table">
    <table class="report-table__table">
      <caption class="k-visually-hidden">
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
        <tr v-for="{ row: r, parent } in visible.get(s.id)" :key="r.id" :aria-level="r.level">
          <th
            scope="row"
            class="report-table__first"
            :class="{ 'report-table__strong': r.strong }"
            :style="{ '--report-level': String((r.level ?? 1) - 1) }"
          >
            <button
              v-if="parent"
              type="button"
              class="report-table__toggle"
              :class="{ 'report-table__toggle--open': open.has(r.id) }"
              :aria-expanded="open.has(r.id)"
              :aria-label="t('reports.table.show_sub', { name: r.label })"
              @click="toggle(r.id)"
            >
              <KIcon :icon="ChevronRight" size="sm" aria-hidden="true" />
            </button>
            {{ r.label }}
          </th>
          <td
            v-for="(c, i) in r.cells"
            :key="i"
            class="report-table__number"
            :class="{ 'report-table__strong': r.strong }"
          >
            <template v-if="isValue(c)">
              <KTooltip v-if="marker(c) !== null" :text="marker(c)?.text ?? ''">
                <span class="report-table__marker" tabindex="0">
                  <KIcon :icon="TriangleAlert" :label="marker(c)?.text ?? ''" />
                </span>
              </KTooltip>
              <KAmount :value="c.known.amount" :commodity="commodity(c.known.commodity)" />
              <KTooltip v-if="r.notes?.[i]" :text="r.notes[i] ?? ''">
                <span class="report-table__note" tabindex="0">
                  <KIcon :icon="Info" :label="r.notes[i] ?? ''" />
                </span>
              </KTooltip>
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
  min-inline-size: max-content;
  border-collapse: collapse;
}
.report-table__table th,
.report-table__table td {
  padding: var(--k-space-3) var(--k-space-4);
  border-block-end: 1px solid var(--k-color-border-subtle);
  text-align: start;
  font-weight: var(--k-weight-regular);
}
.report-table__table thead th {
  color: var(--k-color-text-muted);
  border-block-end-color: var(--k-color-border);
}
.report-table__number {
  text-align: end !important;
  white-space: nowrap;
}
.report-table__first {
  position: sticky;
  inset-inline-start: 0;
  background: var(--k-color-surface);
  border-inline-end: 1px solid var(--k-color-border-subtle);
  padding-inline-start: calc(
    var(--k-space-4) + var(--report-level, 0) * var(--k-space-5)
  ) !important;
}
.report-table__toggle {
  display: inline-grid;
  place-items: center;
  margin-inline-end: var(--k-space-2);
  padding: 0;
  border: 0;
  background: none;
  color: var(--k-color-text-muted);
  cursor: pointer;
  vertical-align: middle;
}
.report-table__toggle--open {
  transform: rotate(90deg);
}
.report-table__strong {
  font-weight: var(--k-weight-semibold) !important;
}
.report-table__heading {
  padding-block-start: var(--k-space-5) !important;
  font-weight: var(--k-weight-semibold) !important;
}
.report-table__note {
  display: inline-flex;
  margin-inline-start: var(--k-space-2);
  vertical-align: middle;
  color: var(--k-color-text-muted);
}
.report-table__marker {
  display: inline-flex;
  margin-inline-end: var(--k-space-2);
  vertical-align: middle;
  color: var(--k-color-warning);
}
</style>
