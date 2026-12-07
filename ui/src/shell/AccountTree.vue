<script setup lang="ts">
import { ChevronRight } from '@lucide/vue'
import { useVirtualizer } from '@tanstack/vue-virtual'
import { computed, nextTick, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import type {
  CategoryPeriodDto,
  MoneyDto,
  SidebarValueDto,
  SignModeDto,
} from '@/api/generated/types'
import { useAllAccounts, useAllCommodities, useSidebarBalances } from '@/api/queries'
import OAmount from '@/design-system/components/OAmount.vue'
import OBadge from '@/design-system/components/OBadge.vue'
import OButton from '@/design-system/components/OButton.vue'
import OEmptyState from '@/design-system/components/OEmptyState.vue'
import OIcon from '@/design-system/components/OIcon.vue'
import OInlineMessage from '@/design-system/components/OInlineMessage.vue'
import OSkeleton from '@/design-system/components/OSkeleton.vue'
import OSwitch from '@/design-system/components/OSwitch.vue'
import OTooltip from '@/design-system/components/OTooltip.vue'
import { commodityView, type CommodityView } from '@/i18n/format/commodity'
import { readBookState, stringList, writeBookState } from '@/stores/book-storage'
import { useDraftsStore } from '@/stores/drafts'
import { usePrefsStore, type Prefs } from '@/stores/prefs'
import { buildTree, flattenVisible, type TreeGroup, type TreeNode } from './tree'

const { bookId } = defineProps<{ bookId: string }>()

const { t } = useI18n()
const drafts = useDraftsStore()
const prefs = usePrefsStore()
const route = useRoute()
const router = useRouter()
const accounts = useAllAccounts()
const commodities = useAllCommodities()
const period = ref<CategoryPeriodDto>('this_month')
const sign = computed<SignModeDto>(() => (prefs.prefs.expert ? 'expert' : 'plain'))
const balances = useSidebarBalances(period, sign)

const tree = computed(() =>
  buildTree(accounts.data.value ?? [], {
    expert: prefs.prefs.expert,
    showHidden: prefs.prefs.showHidden,
    language: prefs.language,
  }),
)

// Expansion is remembered per book on this device (UX-APP-SHELL 3.1.5).
const GROUP = 'group:'
function loadExpanded(): Set<string> {
  const list = stringList(readBookState(bookId).expanded)
  if (list) return new Set(list)
  const groups: TreeGroup[] = [
    'accounts',
    'categories',
    'other',
    'asset',
    'liability',
    'equity',
    'income',
    'expense',
  ]
  return new Set(groups.map((g) => GROUP + g))
}
const expanded = ref(loadExpanded())
watch(
  () => bookId,
  () => {
    expanded.value = loadExpanded()
  },
)
function setExpanded(id: string, open: boolean) {
  const next = new Set(expanded.value)
  if (open) next.add(id)
  else next.delete(id)
  expanded.value = next
  writeBookState(bookId, { expanded: [...next] })
}

type Row =
  | { kind: 'group'; id: string; group: TreeGroup; label: string; hasChildren: boolean }
  | { kind: 'node'; id: string; node: TreeNode; label: string; hasChildren: boolean }

const groupLabel = (g: TreeGroup): string =>
  ['accounts', 'categories', 'other'].includes(g)
    ? t(`shell.tree.group.${g}`)
    : t(`shell.tree.group.${g}.expert`)

const rows = computed<Row[]>(() =>
  tree.value.groups.flatMap((g) => {
    const id = GROUP + g.group
    const header: Row = {
      kind: 'group',
      id,
      group: g.group,
      label: groupLabel(g.group),
      hasChildren: g.roots.length > 0,
    }
    if (!expanded.value.has(id)) return [header]
    const nodes = flattenVisible({ groups: [g], byId: tree.value.byId }, expanded.value)
    return [
      header,
      ...nodes.map((node): Row => ({
        kind: 'node',
        id: node.id,
        node,
        label: node.name,
        hasChildren: node.childIds.length > 0,
      })),
    ]
  }),
)
const isEmpty = computed(() => (accounts.data.value ?? []).length === 0)

const commodityById = computed(
  () => new Map((commodities.data.value ?? []).map((c) => [c.id, commodityView(c)])),
)
function moneyOf(v: SidebarValueDto): MoneyDto | null {
  switch (v.kind) {
    case 'balance':
      return v.money
    case 'valued':
      return v.valuation.amount
    case 'aggregate':
      // The incomplete marker is FEAT-ACCOUNTS (M6); the known total is shown.
      return v.aggregate.known
    case 'not_shown':
      return null
  }
}
const amounts = computed(() => {
  const map = new Map<string, { value: string; commodity: CommodityView }>()
  for (const row of balances.data.value?.rows ?? []) {
    const money = moneyOf(row.value)
    const commodity = money ? commodityById.value.get(money.commodity) : undefined
    if (money && commodity) map.set(row.account, { value: money.amount, commodity })
  }
  return map
})

// Keyboard (WAI-ARIA tree): DOM focus stays on the tree, the active row is its
// aria-activedescendant, because a virtualised row can be unmounted while active.
const baseId = useId()
const rowId = (i: number) => `${baseId}-row-${String(i)}`
const active = ref(0)
const scroller = ref<HTMLElement | null>(null)
/** The row height in px, from the density's --o-row-height (UX-DESIGN-SYSTEM 6.1). */
/** `density` is read only so that callers' computed values follow it. */
function rowPx(el: HTMLElement | null, density: Prefs['density']): number {
  if (!el) return density === 'compact' ? 28 : 36
  const value = getComputedStyle(el).getPropertyValue('--o-row-height').trim()
  // CSS lengths in px, not amounts (ADR 0005 is about money).
  /* eslint-disable no-restricted-syntax */
  const rootPx = Number.parseFloat(getComputedStyle(document.documentElement).fontSize) || 16
  const n = Number.parseFloat(value)
  /* eslint-enable no-restricted-syntax */
  if (Number.isNaN(n)) return 36
  return value.endsWith('rem') ? n * rootPx : n
}
const virtualizer = useVirtualizer(
  computed(() => {
    // Read here so the options change when the scroller mounts (after the accounts load).
    const el = scroller.value
    // Density changes the row height: reading it here makes the options follow.
    const size = rowPx(el, prefs.prefs.density)
    return {
      count: rows.value.length,
      getScrollElement: () => el,
      estimateSize: () => size,
      overscan: 8,
    }
  }),
)
// Rows measured at the old density are measured again.
watch(
  () => prefs.prefs.density,
  () => {
    void nextTick(() => {
      virtualizer.value.measure()
    })
  },
)
watch(rows, (r) => {
  if (active.value >= r.length) active.value = Math.max(0, r.length - 1)
})

const selectedId = computed(() =>
  typeof route.params.accountId === 'string' ? route.params.accountId : null,
)
const collator = computed(() => new Intl.Collator(prefs.language, { sensitivity: 'base' }))

function moveTo(i: number) {
  if (rows.value.length === 0) return
  active.value = Math.min(Math.max(i, 0), rows.value.length - 1)
  virtualizer.value.scrollToIndex(active.value, { align: 'auto' })
}
function depthOf(r: Row): number {
  return r.kind === 'group' ? 0 : r.node.depth + 1
}
function parentIndex(i: number): number {
  const d = depthOf(rows.value[i] as Row)
  for (let j = i - 1; j >= 0; j--) if (depthOf(rows.value[j] as Row) < d) return j
  return i
}
function activate(r: Row) {
  if (r.kind === 'group') setExpanded(r.id, !expanded.value.has(r.id))
  else void router.push(`/accounts/${r.id}`)
}
function onKeydown(e: KeyboardEvent) {
  const r = rows.value[active.value]
  if (!r || e.isComposing) return
  const open = expanded.value.has(r.id)
  let action: (() => void) | null = null
  switch (e.key) {
    case 'ArrowDown':
      action = () => {
        moveTo(active.value + 1)
      }
      break
    case 'ArrowUp':
      action = () => {
        moveTo(active.value - 1)
      }
      break
    case 'Home':
      action = () => {
        moveTo(0)
      }
      break
    case 'End':
      action = () => {
        moveTo(rows.value.length - 1)
      }
      break
    case 'ArrowRight':
      action = () => {
        if (!r.hasChildren) return
        if (open) moveTo(active.value + 1)
        else setExpanded(r.id, true)
      }
      break
    case 'ArrowLeft':
      action = () => {
        if (r.hasChildren && open) setExpanded(r.id, false)
        else moveTo(parentIndex(active.value))
      }
      break
    case 'Enter':
      action = () => {
        activate(r)
      }
      break
    default:
      action = typeAhead(e)
  }
  if (action) {
    e.preventDefault()
    action()
  }
}
/** The next row starting with the typed letter, ignoring case and accents. */
function typeAhead(e: KeyboardEvent): (() => void) | null {
  if (e.key.length !== 1 || e.key === ' ' || e.ctrlKey || e.metaKey || e.altKey) return null
  const n = rows.value.length
  for (let k = 1; k <= n; k++) {
    const i = (active.value + k) % n
    const first = (rows.value[i] as Row).label.charAt(0)
    if (collator.value.compare(first, e.key) === 0) {
      return () => {
        moveTo(i)
      }
    }
  }
  return null
}
const visible = computed(() =>
  virtualizer.value.getVirtualItems().flatMap((item) => {
    const row = rows.value[item.index]
    if (!row) return []
    const node = row.kind === 'node' ? row.node : null
    return [
      {
        index: item.index,
        start: item.start,
        row,
        depth: depthOf(row),
        placeholder: node?.placeholder ?? false,
        hidden: node?.hidden ?? false,
        amount: node ? (amounts.value.get(node.id) ?? null) : null,
      },
    ]
  }),
)
function onRowClick(i: number) {
  active.value = i
  activate(rows.value[i] as Row)
  void nextTick(() => scroller.value?.focus())
}
function onChevron(i: number) {
  const r = rows.value[i] as Row
  active.value = i
  setExpanded(r.id, !expanded.value.has(r.id))
}
</script>

<template>
  <div class="account-tree">
    <OSkeleton v-if="accounts.isPending.value" :rows="6" />
    <OInlineMessage v-else-if="accounts.isError.value && !accounts.data.value" tone="danger">
      {{ t('shell.tree.error') }}
      <template #action>
        <OButton @click="accounts.refetch()">{{ t('shell.fatal.retry') }}</OButton>
      </template>
    </OInlineMessage>
    <OEmptyState
      v-else-if="isEmpty"
      :title="t('shell.tree.empty_title')"
      :text="t('shell.tree.empty_text')"
    >
      <template #actions>
        <!-- FEAT-ACCOUNTS (M6) brings adding accounts. -->
        <OTooltip :text="t('shell.area_coming')">
          <OButton aria-disabled="true">{{ t('shell.tree.add_account') }}</OButton>
        </OTooltip>
      </template>
    </OEmptyState>
    <div
      v-else
      ref="scroller"
      class="account-tree__scroller"
      role="tree"
      tabindex="0"
      :aria-label="t('shell.tree.label')"
      :aria-activedescendant="rows.length > 0 ? rowId(active) : undefined"
      @keydown="onKeydown"
    >
      <div
        class="account-tree__inner"
        :style="{ blockSize: `${String(virtualizer.getTotalSize())}px` }"
      >
        <div
          v-for="v in visible"
          :id="rowId(v.index)"
          :key="v.row.id"
          role="treeitem"
          class="account-tree__row"
          :class="{
            'account-tree__row--group': v.row.kind === 'group',
            'account-tree__row--placeholder': v.placeholder,
            'account-tree__row--active': v.index === active,
          }"
          :style="{ transform: `translateY(${String(v.start)}px)`, '--depth': v.depth }"
          :aria-level="v.depth + 1"
          :aria-expanded="v.row.hasChildren ? expanded.has(v.row.id) : undefined"
          :aria-selected="v.row.kind === 'node' ? v.row.id === selectedId : undefined"
          @click="onRowClick(v.index)"
        >
          <span
            v-if="v.row.hasChildren"
            class="account-tree__chevron"
            :class="{ 'account-tree__chevron--open': expanded.has(v.row.id) }"
            @click.stop="onChevron(v.index)"
          >
            <OIcon :icon="ChevronRight" size="sm" />
          </span>
          <span v-else class="account-tree__chevron" />
          <span class="account-tree__name">{{ v.row.label }}</span>
          <OBadge v-if="v.hidden">{{ t('shell.tree.hidden') }}</OBadge>
          <OBadge v-if="drafts.accountsWithDrafts.has(v.row.id)">{{ t('drafts.badge') }}</OBadge>
          <OAmount
            v-if="v.amount"
            class="account-tree__amount"
            :value="v.amount.value"
            :commodity="v.amount.commodity"
            role="balance"
          />
        </div>
      </div>
    </div>
    <div class="account-tree__footer">
      <OSwitch
        :model-value="prefs.prefs.showHidden"
        :label="t('shell.tree.show_hidden')"
        @update:model-value="(v: boolean) => prefs.set('showHidden', v)"
      />
    </div>
  </div>
</template>

<style scoped>
.account-tree {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-block-size: 0;
  gap: var(--o-space-3);
}
.account-tree__scroller {
  flex: 1;
  min-block-size: 0;
  overflow: auto;
  border-radius: var(--o-radius-md);
}
.account-tree__inner {
  position: relative;
  inline-size: 100%;
}
.account-tree__row {
  position: absolute;
  inset-block-start: 0;
  inset-inline: 0;
  display: flex;
  align-items: center;
  gap: var(--o-space-2);
  min-block-size: var(--o-row-height);
  padding-inline: calc(var(--o-space-2) + var(--o-space-4) * var(--depth)) var(--o-space-3);
  border-radius: var(--o-radius-sm);
  color: var(--o-color-text);
  font-size: var(--o-text-sm);
  cursor: pointer;
}
.account-tree__row:hover {
  background: var(--o-color-surface-hover);
}
.account-tree__row[aria-selected='true'] {
  background: var(--o-color-surface-selected);
  box-shadow: inset var(--o-space-1) 0 0 var(--o-color-accent);
}
.account-tree__scroller:focus-visible .account-tree__row--active {
  outline: var(--o-focus-ring);
  outline-offset: calc(var(--o-focus-ring-offset) * -1);
}
.account-tree__row--group {
  color: var(--o-color-text-muted);
  font-size: var(--o-text-xs);
  font-weight: var(--o-weight-semibold);
}
.account-tree__row--placeholder {
  font-weight: var(--o-weight-semibold);
}
.account-tree__chevron {
  display: inline-flex;
  flex: none;
  inline-size: var(--o-icon-sm);
  transition: transform var(--o-duration-fast) var(--o-ease-standard);
}
.account-tree__chevron--open {
  transform: rotate(90deg);
}
.account-tree__name {
  flex: 1;
  min-inline-size: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.account-tree__amount {
  flex: none;
}
.account-tree__footer {
  padding-block: var(--o-space-2);
}
@media (prefers-reduced-motion: reduce) {
  .account-tree__chevron {
    transition: none;
  }
}
@media (forced-colors: active) {
  .account-tree__row[aria-selected='true'] {
    forced-color-adjust: none;
    background: Highlight;
    color: HighlightText;
  }
  .account-tree__row[aria-selected='true'] :deep(*) {
    color: HighlightText;
  }
}
</style>
