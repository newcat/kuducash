<script setup lang="ts" generic="Row extends object">
import { ArrowDown, ArrowUp, ArrowUpDown } from '@lucide/vue'
import { useVirtualizer } from '@tanstack/vue-virtual'
import { computed, nextTick, ref, useId, watch, type VNode } from 'vue'
import KIcon from './KIcon.vue'
import { columnTemplate, moveCell, type ActivateAt, type CellPosition, type KColumn } from './table'

const props = withDefaults(
  defineProps<{
    /** `null` is a row that isn't loaded yet: it shows skeleton cells (UX-DESIGN-SYSTEM 11). */
    rows: readonly (Row | null)[]
    columns: readonly KColumn<Row>[]
    rowKey: (row: Row) => string
    label: string
    selected?: string | null
    /**
     * `multiple` (opt-in, FEAT-IMPORT-BANK 5.4): the selection is `selectedKeys`, changed
     * with Space, Shift+arrows and Ctrl/Cmd+click; `selected` and `select` are not used.
     */
    selection?: 'single' | 'multiple'
    selectedKeys?: ReadonlySet<string>
    /** The estimate in px before rows are measured; rows follow --k-row-height. */
    rowHeight?: number
    /** A full-width heading row in place of cells (e.g. "Upcoming"); null for a normal row. */
    divider?: (row: Row) => string | null
    /** Rows shown in `text-muted`. */
    muted?: (row: Row) => boolean
    /**
     * The key of the row shown as the `editor` slot, full width, in place of its cells. The
     * slot sees the column grid as `--k-table-columns`, to align its fields with the columns.
     */
    editing?: string | null
    /**
     * Read-only lines below a row's main line, in the same columns, keyed by column id
     * (FEAT-REGISTER 2.7). They are hidden from assistive technology: the row's cells must
     * carry their text too.
     */
    lines?: (row: Row) => readonly Readonly<Record<string, string | VNode>>[]
    /**
     * The column the rows are sorted by, for `sortable` columns (FEAT-SEARCH 4.6). The table
     * doesn't sort: the parent does (the core) and passes the result back.
     */
    sort?: { column: string; descending: boolean } | null
  }>(),
  {
    selected: null,
    selection: 'single',
    selectedKeys: () => new Set<string>(),
    rowHeight: 36,
    divider: () => null,
    muted: () => false,
    editing: null,
    lines: () => [],
    sort: null,
  },
)
defineSlots<{ editor?: (props: { row: Row }) => unknown }>()
const emit = defineEmits<{
  activate: [row: Row, at: ActivateAt]
  select: [key: string]
  'update:selectedKeys': [keys: ReadonlySet<string>]
  /** The first and last rendered row index (with overscan), whenever they change. */
  range: [start: number, end: number]
  /** A sortable header was activated; the parent decides the direction (repeating reverses). */
  sort: [column: string]
}>()

const id = useId()
// The grid itself scrolls, so the scroll region is keyboard-reachable (WCAG 2.1.1).
const scroller = ref<HTMLElement | null>(null)
const active = ref<CellPosition>({ row: 0, col: 0 })

const multiple = computed(() => props.selection === 'multiple')
/** Where a Shift+arrow range starts: the row last selected on its own or toggled. */
let anchor = 0

const virtualizer = useVirtualizer(
  computed(() => ({
    count: props.rows.length,
    getScrollElement: () => scroller.value,
    estimateSize: () => props.rowHeight,
    overscan: 8,
  })),
)
const items = computed(() => virtualizer.value.getVirtualItems())
const total = computed(() => virtualizer.value.getTotalSize())

watch(
  () => {
    const list = items.value
    return [list[0]?.index ?? 0, list.at(-1)?.index ?? 0] as const
  },
  ([start, end]) => {
    emit('range', start, end)
  },
  { immediate: true },
)

/** A row's key; placeholders are keyed by position. */
const keyOf = (index: number): string => {
  const row = props.rows[index]
  return row === null || row === undefined
    ? `\u0000placeholder-${String(index)}`
    : props.rowKey(row)
}

const cellId = (row: number, col: number) => `${id}-r${String(row)}-c${String(col)}`
const activeId = computed(() =>
  props.rows.length > 0 ? cellId(active.value.row, active.value.col) : undefined,
)

const template = computed(() => columnTemplate(props.columns))
/** The sum of the fixed and minimum widths: below it the grid scrolls sideways. */
const minInline = computed(() => {
  const parts = props.columns.map((c) => c.width ?? c.minWidth).filter((w) => w !== undefined)
  return parts.length === 0 ? undefined : `calc(${parts.join(' + ')})`
})

function ariaSort(id: string): 'none' | 'ascending' | 'descending' {
  if (props.sort?.column !== id) return 'none'
  return props.sort.descending ? 'descending' : 'ascending'
}
const sortIcon = (id: string) =>
  props.sort?.column !== id ? ArrowUpDown : props.sort.descending ? ArrowDown : ArrowUp

/** Renders a cell's text or node. */
const Cell = (p: { content: string | VNode }) => p.content

// Keep the active cell inside the data when the rows change.
watch(
  () => props.rows.length,
  (n) => {
    if (active.value.row >= n) active.value = { ...active.value, row: Math.max(n - 1, 0) }
  },
)

function pageSize(): number {
  const height = scroller.value?.clientHeight ?? 0
  return Math.max(Math.floor(height / props.rowHeight), 1)
}

/** The keys of the loaded rows from `a` to `b`, in either order. */
function keysBetween(a: number, b: number): Set<string> {
  const keys = new Set<string>()
  for (let i = Math.min(a, b); i <= Math.max(a, b); i++) {
    const row = props.rows[i]
    if (row !== null && row !== undefined && props.divider(row) === null)
      keys.add(props.rowKey(row))
  }
  return keys
}
function selectOnly(index: number) {
  anchor = index
  emit('update:selectedKeys', keysBetween(index, index))
}
function toggle(index: number) {
  const row = props.rows[index]
  if (row === null || row === undefined) return
  anchor = index
  const keys = new Set(props.selectedKeys)
  const key = props.rowKey(row)
  if (!keys.delete(key)) keys.add(key)
  emit('update:selectedKeys', keys)
}

async function moveTo(next: CellPosition, extend = false) {
  active.value = next
  virtualizer.value.scrollToIndex(next.row, { align: 'auto' })
  if (multiple.value) {
    if (extend) emit('update:selectedKeys', keysBetween(anchor, next.row))
    else selectOnly(next.row)
    await nextTick()
    return
  }
  const row = props.rows[next.row]
  // The active row starts at the first row before anything is selected: a click there selects.
  if (row !== undefined && row !== null && props.rowKey(row) !== props.selected)
    emit('select', props.rowKey(row))
  await nextTick()
}

/** Scrolls to a row and makes it the active one, without a `select` event. */
function scrollToIndex(index: number, align: 'start' | 'center' | 'auto' = 'auto') {
  if (props.rows.length === 0) return
  const row = Math.min(Math.max(index, 0), props.rows.length - 1)
  active.value = { ...active.value, row }
  virtualizer.value.scrollToIndex(row, { align })
}

defineExpose({ scrollToIndex })

/**
 * Keys and clicks inside an edit row belong to its fields, not to the grid; so do the keys
 * of a text field or combobox placed in a cell.
 */
function inEditor(e: Event): boolean {
  if (!(e.target instanceof Element)) return false
  if (e.target.closest('.k-table__editor') !== null) return true
  return (
    e instanceof KeyboardEvent &&
    e.target.closest('input, textarea, select, button, [role="combobox"]') !== null
  )
}

/** A double-click in a text field selects a word; it is not a double-click on the row. */
function inTextField(e: Event): boolean {
  return (
    e.target instanceof Element &&
    e.target.closest('input, textarea, select, button, [role="combobox"]') !== null
  )
}

function onKeydown(e: KeyboardEvent) {
  if (props.rows.length === 0 || inEditor(e)) return
  if (e.key === 'Enter') {
    const row = props.rows[active.value.row]
    if (row !== undefined && row !== null) emit('activate', row, { column: null, line: null })
    e.preventDefault()
    return
  }
  if (multiple.value && e.key === ' ') {
    e.preventDefault()
    toggle(active.value.row)
    return
  }
  const next = moveCell(active.value, e, {
    rows: props.rows.length,
    cols: props.columns.length,
    page: pageSize(),
  })
  if (next) {
    e.preventDefault()
    void moveTo(next, e.shiftKey && (e.key === 'ArrowUp' || e.key === 'ArrowDown'))
  }
}

/** A double click activates the row, saying which column and line it was on (§10.2). */
function onDblclick(e: MouseEvent, index: number, line: { column: string; line: number } | null) {
  const row = props.rows[index]
  if (inEditor(e) || inTextField(e) || row === null || row === undefined) return
  if (line !== null) {
    emit('activate', row, line)
    return
  }
  const el = e.target instanceof Element ? e.target.closest<HTMLElement>('[data-column]') : null
  emit('activate', row, { column: el?.dataset.column ?? null, line: null })
}
/** A line's content in a column, if it has any. */
const lineCell = (line: Readonly<Record<string, string | VNode>>, column: string) => line[column]

/**
 * A click makes the cell active. With multiple selection a plain click selects only that
 * row and Ctrl/Cmd+click toggles it; a right-click (before a context menu opens) keeps a
 * selection it is inside of.
 */
function onClick(row: number, col: number, e?: MouseEvent) {
  if (!multiple.value) {
    void moveTo({ row, col })
    return
  }
  active.value = { row, col }
  if (e?.type === 'contextmenu') {
    const r = props.rows[row]
    if (r !== null && r !== undefined && props.selectedKeys.has(props.rowKey(r))) return
    selectOnly(row)
  } else if (e?.ctrlKey === true || e?.metaKey === true) toggle(row)
  else selectOnly(row)
}
</script>

<template>
  <div
    ref="scroller"
    class="k-table k-table__scroller"
    role="grid"
    tabindex="0"
    :aria-label="label"
    :aria-rowcount="rows.length + 1"
    :aria-colcount="columns.length"
    :aria-activedescendant="activeId"
    :aria-multiselectable="multiple ? 'true' : undefined"
    @keydown="onKeydown"
  >
    <div class="k-table__head" role="rowgroup" :style="{ minInlineSize: minInline }">
      <div
        class="k-table__row k-table__row--head"
        role="row"
        aria-rowindex="1"
        :style="{ gridTemplateColumns: template }"
      >
        <div
          v-for="col in columns"
          :key="col.id"
          class="k-table__header"
          :class="{ 'k-cell--numeric': col.numeric }"
          role="columnheader"
          :aria-sort="col.sortable ? ariaSort(col.id) : undefined"
        >
          <button
            v-if="col.sortable"
            type="button"
            class="k-table__sort"
            @click="emit('sort', col.id)"
          >
            {{ col.header }}
            <KIcon :icon="sortIcon(col.id)" />
          </button>
          <template v-else>{{ col.header }}</template>
        </div>
      </div>
    </div>
    <div class="k-table__body" role="rowgroup">
      <div
        class="k-table__spacer"
        :style="{ blockSize: `${String(total)}px`, minInlineSize: minInline }"
      >
        <div
          v-for="item in items"
          :key="keyOf(item.index)"
          :ref="(el) => virtualizer.measureElement(el as HTMLElement | null)"
          class="k-table__row"
          :class="{
            'k-table__row--muted': rows[item.index] != null && muted(rows[item.index] as Row),
          }"
          role="row"
          :data-index="item.index"
          :aria-rowindex="item.index + 2"
          :aria-selected="
            multiple
              ? selectedKeys.has(keyOf(item.index))
              : selected !== null
                ? keyOf(item.index) === selected
                : undefined
          "
          :aria-busy="rows[item.index] === null ? 'true' : undefined"
          :style="{
            '--k-table-columns': template,
            gridTemplateColumns: template,
            transform: `translateY(${String(item.start)}px)`,
          }"
          @dblclick="(e: MouseEvent) => onDblclick(e, item.index, null)"
        >
          <div
            v-if="editing !== null && rows[item.index] != null && keyOf(item.index) === editing"
            :id="cellId(item.index, 0)"
            class="k-table__editor"
            role="gridcell"
            :aria-colspan="columns.length"
          >
            <slot name="editor" :row="rows[item.index] as Row" />
          </div>
          <div
            v-else-if="rows[item.index] != null && divider(rows[item.index] as Row) !== null"
            :id="cellId(item.index, 0)"
            class="k-table__divider"
            :class="{ 'k-cell--active': active.row === item.index }"
            role="columnheader"
            :aria-colspan="columns.length"
          >
            {{ divider(rows[item.index] as Row) }}
          </div>
          <template v-else>
            <div
              v-for="(col, c) in columns"
              :id="cellId(item.index, c)"
              :key="col.id"
              class="k-table__cell"
              :class="{
                'k-cell--numeric': col.numeric,
                'k-cell--active': active.row === item.index && active.col === c,
              }"
              role="gridcell"
              :data-column="col.id"
              @click="(e: MouseEvent) => onClick(item.index, c, e)"
              @contextmenu="(e: MouseEvent) => onClick(item.index, c, e)"
            >
              <span
                v-if="rows[item.index] == null"
                class="k-table__placeholder"
                aria-hidden="true"
              />
              <Cell v-else :content="col.cell(rows[item.index] as Row)" />
            </div>
            <template v-if="rows[item.index] != null">
              <template v-for="(line, l) in lines(rows[item.index] as Row)" :key="l">
                <div
                  v-for="(col, c) in columns"
                  :key="col.id"
                  class="k-table__line"
                  :class="{ 'k-cell--numeric': col.numeric }"
                  :style="{ gridRow: l + 2, gridColumn: c + 1 }"
                  aria-hidden="true"
                  :data-column="col.id"
                  :data-line="l"
                  @click="(e: MouseEvent) => onClick(item.index, c, e)"
                  @contextmenu="(e: MouseEvent) => onClick(item.index, c, e)"
                  @dblclick.stop="
                    (e: MouseEvent) => onDblclick(e, item.index, { column: col.id, line: l })
                  "
                >
                  <Cell
                    v-if="lineCell(line, col.id) !== undefined"
                    :content="lineCell(line, col.id) as string"
                  />
                </div>
              </template>
            </template>
          </template>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.k-table {
  box-sizing: border-box;
  min-block-size: 0;
  block-size: 100%;
  overflow: auto;
  border: 1px solid var(--k-color-border-subtle);
  border-radius: var(--k-radius-md);
  background: var(--k-color-surface);
}
.k-table:focus-visible .k-cell--active {
  outline: var(--k-focus-ring);
  outline-offset: var(--k-focus-ring-offset-inset);
}
.k-table__head {
  position: sticky;
  inset-block-start: 0;
  z-index: var(--k-layer-sticky);
  background: var(--k-color-surface-sunken);
}
.k-table__spacer {
  position: relative;
  inline-size: 100%;
}
.k-table__row {
  position: absolute;
  inset-inline: 0;
  inset-block-start: 0;
  display: grid;
  min-block-size: var(--k-row-height);
  border-block-end: 1px solid var(--k-color-border-subtle);
}
.k-table__row--head {
  position: static;
}
.k-table__row:hover {
  background: var(--k-color-surface-hover);
}
.k-table__row[aria-selected='true'] {
  background: var(--k-color-surface-selected);
  box-shadow: inset var(--k-space-1) 0 0 var(--k-color-accent);
}
.k-table__header,
.k-table__cell {
  display: flex;
  align-items: center;
  min-inline-size: 0;
  padding-inline: var(--k-cell-padding-x);
  font-size: var(--k-text-body);
  line-height: var(--k-text-body-lh);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.k-table__header {
  font-weight: var(--k-weight-semibold);
  color: var(--k-color-text-muted);
}
.k-table__sort {
  display: inline-flex;
  align-items: center;
  gap: var(--k-space-1);
  min-inline-size: 0;
  padding: 0;
  border: 0;
  background: none;
  font: inherit;
  color: inherit;
  cursor: pointer;
}
.k-table__sort:hover {
  color: var(--k-color-text);
}
.k-table__row--muted,
.k-table__row--muted :deep(*) {
  color: var(--k-color-text-muted);
}
.k-table__line {
  display: flex;
  align-items: center;
  min-inline-size: 0;
  min-block-size: calc(var(--k-row-height) * 0.75);
  padding-inline: var(--k-cell-padding-x);
  font-size: var(--k-text-sm);
  line-height: var(--k-text-sm-lh);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.k-table__divider {
  grid-column: 1 / -1;
  display: flex;
  align-items: center;
  padding-inline: var(--k-cell-padding-x);
  font-size: var(--k-text-sm);
  font-weight: var(--k-weight-semibold);
  color: var(--k-color-text-muted);
  background: var(--k-color-surface-sunken);
}
.k-table__editor {
  grid-column: 1 / -1;
  min-inline-size: 0;
  /* No inline padding: the editor's fields sit in the columns, with the cells' padding. */
  padding: 0;
  background: var(--k-color-surface-raised);
}
.k-table__placeholder {
  display: block;
  inline-size: 100%;
  block-size: var(--k-space-3);
  border-radius: var(--k-radius-sm);
  background: var(--k-color-surface-sunken);
}
.k-cell--numeric {
  justify-content: flex-end;
  text-align: end;
  font-variant-numeric: var(--k-font-numeric);
}
@media (forced-colors: active) {
  .k-table__row[aria-selected='true'] {
    forced-color-adjust: none;
    background: Highlight;
    color: HighlightText;
  }
  /* forced-color-adjust is inherited: cell content (amount tints) must follow the row. */
  .k-table__row[aria-selected='true'] :deep(*) {
    color: HighlightText;
  }
}
</style>
