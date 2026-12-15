<script setup lang="ts">
import { useVirtualizer } from '@tanstack/vue-virtual'
import { computed, nextTick, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { AccountDto, CategoryPeriodDto, SignModeDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { useAllAccounts, useAllCommodities, useSidebarBalances } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KContextMenu from '@/design-system/components/KContextMenu.vue'
import KEmptyState from '@/design-system/components/KEmptyState.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import KSwitch from '@/design-system/components/KSwitch.vue'
import { iconFor } from '@/features/accounts/account-types'
import { treeMenuItems } from '@/features/accounts/commands'
import { useAccountDialogs } from '@/features/accounts/dialogs'
import { useAccountOps } from '@/features/accounts/ops'
import { commodityView } from '@/i18n/format/commodity'
import { readBookState, stringList, writeBookState } from '@/stores/book-storage'
import { useDraftsStore } from '@/stores/drafts'
import { usePrefsStore, type Prefs } from '@/stores/prefs'
import AccountTreeRow from './AccountTreeRow.vue'
import { announce } from './announce'
import { useFailureReport } from './session'
import { presentValue, type RowValue } from './sidebar-values'
import { buildTree, flattenVisible, type TreeGroup, type TreeNode } from './tree'

const { bookId } = defineProps<{ bookId: string }>()

const i18n = useI18n()
const { t } = i18n
const client = useClient()
const ops = useAccountOps()
const report = useFailureReport()
const drafts = useDraftsStore()
const accountDialogs = useAccountDialogs()
const prefs = usePrefsStore()
const route = useRoute()
const router = useRouter()
const accounts = useAllAccounts()
const commodities = useAllCommodities()
// The "Category totals" preference (FEAT-ACCOUNTS 3.4).
const period = computed<CategoryPeriodDto>(() => prefs.prefs.categoryTotals)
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

const groupLabel = (g: TreeGroup): string => {
  if (g === 'categories') {
    // "Categories · This month" names the period the totals cover (FEAT-ACCOUNTS 3.4).
    return period.value === 'none'
      ? t('shell.tree.group.categories')
      : t(`shell.tree.group.categories_${period.value}`)
  }
  return ['accounts', 'other'].includes(g)
    ? t(`shell.tree.group.${g}`)
    : t(`shell.tree.group.${g}.expert`)
}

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
const values = computed(() => {
  const map = new Map<string, RowValue>()
  for (const row of balances.data.value?.rows ?? []) {
    const v = presentValue(row.value)
    if (v) map.set(row.account, v)
  }
  return map
})
/** The "Accounts" header shows net worth; other headers show nothing (FEAT-ACCOUNTS 3.6). */
const netWorth = computed<RowValue | null>(() => {
  const n = balances.data.value?.net_worth
  return n ? presentValue({ kind: 'aggregate', aggregate: n }) : null
})
function groupValue(g: TreeGroup): RowValue | null {
  return g === 'accounts' ? netWorth.value : null
}

// Keyboard (WAI-ARIA tree): DOM focus stays on the tree, the active row is its
// aria-activedescendant, because a virtualised row can be unmounted while active.
const baseId = useId()
const rowId = (i: number) => `${baseId}-row-${String(i)}`
const active = ref(0)
const scroller = ref<HTMLElement | null>(null)
/** The row height in px, from the density's --k-row-height (UX-DESIGN-SYSTEM 6.1). */
/** `density` is read only so that callers' computed values follow it. */
function rowPx(el: HTMLElement | null, density: Prefs['density']): number {
  if (!el) return density === 'compact' ? 28 : 36
  const value = getComputedStyle(el).getPropertyValue('--k-row-height').trim()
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
  // An inline rename handles its own keys (FEAT-ACCOUNTS 2.5).
  if (!r || e.isComposing || accountDialogs.renaming !== null) return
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
    // FEAT-ACCOUNTS 8: F2 renames, Delete deletes (or asks, §7.2) the focused row.
    case 'F2':
      if (r.kind === 'node')
        action = () => {
          ops.rename(r.id)
        }
      break
    case 'Delete':
      if (r.kind === 'node')
        action = () => {
          ops.remove(r.id)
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
        value: row.kind === 'group' ? groupValue(row.group) : (values.value.get(row.id) ?? null),
        icon: node ? iconFor(node) : null,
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

// The context menu of the active row (FEAT-ACCOUNTS 8), also on Shift+F10 and the Menu key.
const accountById = computed(
  () => new Map((accounts.data.value ?? []).map((a): [string, AccountDto] => [a.id, a])),
)
const menuItems = computed(() => {
  const r = rows.value[active.value]
  const a = r?.kind === 'node' ? accountById.value.get(r.id) : undefined
  return a ? treeMenuItems(a, ops, (k) => t(k)) : []
})
function onRowContextMenu(i: number) {
  active.value = i
}

// Inline rename (FEAT-ACCOUNTS 2.5): the row's name becomes a field.
const renameError = ref<string | null>(null)
watch(
  () => accountDialogs.renaming,
  async (id) => {
    renameError.value = null
    if (id === null) return
    // A row inside collapsed parents (from the palette) is shown first.
    const opens: string[] = []
    for (let n = tree.value.byId.get(id); n;) {
      const parent = accountById.value.get(n.id)?.parent ?? null
      if (parent === null) {
        opens.push(GROUP + n.group)
        break
      }
      opens.push(parent)
      n = tree.value.byId.get(parent)
    }
    for (const o of opens) if (!expanded.value.has(o)) setExpanded(o, true)
    await nextTick()
    const i = rows.value.findIndex((r) => r.id === id)
    if (i < 0) accountDialogs.renaming = null
    else moveTo(i)
  },
)
async function endRename() {
  accountDialogs.renaming = null
  await nextTick()
  scroller.value?.focus()
}
// Leaving the field (a click elsewhere) cancels without taking focus back: otherwise the
// tree's keys would stay paused for a rename nobody sees.
function onLeaveRename(id: string) {
  if (accountDialogs.renaming === id) accountDialogs.renaming = null
}
async function onRename(id: string, name: string) {
  if (name.trim() === '') {
    renameError.value = t('accounts.dialog.name_missing')
    return
  }
  try {
    await ops.actions.rename(id, name.trim())
    await endRename()
  } catch (e) {
    const err = KuduCashError.from(e)
    if (err.isSession) {
      report(e)
      return
    }
    renameError.value = presentError(
      err,
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
  }
}

// Drag and drop (FEAT-ACCOUNTS 5.1, plan decision 13).
interface DragState {
  id: string
  group: TreeGroup
  className: string
  parent: string | null
  inside: Set<string>
  targets: Set<string> | null
}
const drag = ref<DragState | null>(null)
const drop = ref<{ index: number; valid: boolean; reason: string | null } | null>(null)
function descendants(id: string): Set<string> {
  const out = new Set<string>([id])
  const walk = (n: TreeNode | undefined) => {
    for (const c of n?.childIds ?? []) {
      out.add(c)
      walk(tree.value.byId.get(c))
    }
  }
  walk(tree.value.byId.get(id))
  return out
}
function onDragStart(e: DragEvent, r: Row) {
  if (r.kind !== 'node' || accountDialogs.renaming !== null) return
  e.dataTransfer?.setData('text/plain', r.id)
  if (e.dataTransfer) e.dataTransfer.effectAllowed = 'move'
  const state: DragState = {
    id: r.id,
    group: r.node.group,
    className: r.node.class,
    parent: accountById.value.get(r.id)?.parent ?? null,
    inside: descendants(r.id),
    targets: null,
  }
  drag.value = state
  void client
    .call('account_targets', { id: r.id, purpose: 'parent' }, { background: true })
    .then((ids) => {
      // `drag.value` is a reactive proxy of `state`, so compare the dragged id.
      if (drag.value?.id === state.id) drag.value = { ...state, targets: new Set(ids) }
    })
    .catch(() => undefined)
}
/** Whether the dragged account may go into `r`, and why not. */
function dropCheck(r: Row): { valid: boolean; reason: string | null } {
  const d = drag.value
  if (!d) return { valid: false, reason: null }
  if (r.kind === 'group') {
    // The group header is the drop zone for the top level.
    return { valid: r.group === d.group && d.parent !== null, reason: null }
  }
  if (d.inside.has(r.id)) return { valid: false, reason: t('shell.tree.drop_cycle') }
  if (r.node.class !== d.className) return { valid: false, reason: t('shell.tree.drop_class') }
  return { valid: d.targets?.has(r.id) ?? false, reason: null }
}
function onDragOver(e: DragEvent, i: number) {
  const r = rows.value[i]
  if (!drag.value || !r) return
  const check = dropCheck(r)
  if (check.valid) e.preventDefault()
  if (e.dataTransfer) e.dataTransfer.dropEffect = check.valid ? 'move' : 'none'
  drop.value = { index: i, ...check }
}
async function onDrop(e: DragEvent, i: number) {
  const d = drag.value
  const r = rows.value[i]
  e.preventDefault()
  const check = r ? dropCheck(r) : { valid: false }
  endDrag()
  if (!d || !r || !check.valid) return
  const parent = r.kind === 'node' ? { id: r.id, name: r.node.name } : null
  try {
    await ops.actions.move(d.id, parent)
  } catch (err) {
    report(err)
  }
}
function endDrag() {
  drag.value = null
  drop.value = null
}
// Screen readers hear why a drop isn't allowed (FEAT-ACCOUNTS 5.1).
watch(
  () => drop.value?.reason ?? null,
  (reason) => {
    if (reason) announce(reason)
  },
)
const dropReason = computed(() => {
  const d = drop.value
  if (!d?.reason) return null
  const item = visible.value.find((v) => v.index === d.index)
  return item ? { text: d.reason, top: item.start } : null
})
</script>

<template>
  <div class="account-tree">
    <KSkeleton v-if="accounts.isPending.value" :rows="6" />
    <KInlineMessage v-else-if="accounts.isError.value && !accounts.data.value" tone="danger">
      {{ t('shell.tree.error') }}
      <template #action>
        <KButton @click="accounts.refetch()">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <KEmptyState
      v-else-if="isEmpty"
      :title="t('shell.tree.empty_title')"
      :text="t('shell.tree.empty_text')"
    >
      <template #actions>
        <KButton @click="accountDialogs.openAdd()">{{ t('shell.tree.add_account') }}</KButton>
      </template>
    </KEmptyState>
    <KContextMenu v-else :items="menuItems" :disabled="menuItems.length === 0">
      <div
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
            :draggable="v.row.kind === 'node' ? 'true' : undefined"
            :aria-dropeffect="drag && dropCheck(v.row).valid ? 'move' : undefined"
            :data-drop="drop?.index === v.index ? (drop.valid ? 'valid' : 'invalid') : undefined"
            @click="onRowClick(v.index)"
            @contextmenu="onRowContextMenu(v.index)"
            @dragstart="onDragStart($event, v.row)"
            @dragover="onDragOver($event, v.index)"
            @drop="onDrop($event, v.index)"
            @dragend="endDrag"
          >
            <AccountTreeRow
              :label="v.row.label"
              :has-children="v.row.hasChildren"
              :expanded="expanded.has(v.row.id)"
              :icon="v.icon"
              :hidden="v.hidden"
              :draft="drafts.accountsWithDrafts.has(v.row.id)"
              :value="v.value"
              :commodities="commodityById"
              :renaming="accountDialogs.renaming === v.row.id"
              :rename-error="accountDialogs.renaming === v.row.id ? renameError : null"
              @chevron="onChevron(v.index)"
              @rename="(name: string) => onRename(v.row.id, name)"
              @cancel-rename="endRename"
              @leave-rename="onLeaveRename(v.row.id)"
            />
          </div>
          <div
            v-if="dropReason"
            role="tooltip"
            class="account-tree__drop-reason"
            :style="{ transform: `translateY(${String(dropReason.top)}px)` }"
          >
            {{ dropReason.text }}
          </div>
        </div>
      </div>
    </KContextMenu>
    <div class="account-tree__footer">
      <KSwitch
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
  gap: var(--k-space-3);
}
.account-tree__scroller {
  flex: 1;
  min-block-size: 0;
  overflow: auto;
  border-radius: var(--k-radius-md);
}
.account-tree__row[data-drop='valid'] {
  outline: var(--k-focus-ring-width) solid var(--k-color-accent);
  outline-offset: calc(var(--k-focus-ring-width) * -1);
}
.account-tree__row[data-drop='invalid'] {
  cursor: not-allowed;
}
.account-tree__drop-reason {
  position: absolute;
  inset-block-start: var(--k-row-height);
  inset-inline-start: var(--k-space-5);
  z-index: 1;
  padding: var(--k-space-1) var(--k-space-2);
  border-radius: var(--k-radius-sm);
  background: var(--k-color-surface-raised);
  box-shadow: var(--k-shadow-popover);
  font-size: var(--k-text-sm);
  pointer-events: none;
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
  gap: var(--k-space-2);
  min-block-size: var(--k-row-height);
  padding-inline: calc(var(--k-space-2) + var(--k-space-4) * var(--depth)) var(--k-space-3);
  border-radius: var(--k-radius-sm);
  color: var(--k-color-text);
  font-size: var(--k-text-sm);
  cursor: pointer;
}
.account-tree__row:hover {
  background: var(--k-color-surface-hover);
}
.account-tree__row[aria-selected='true'] {
  background: var(--k-color-surface-selected);
  box-shadow: inset var(--k-space-1) 0 0 var(--k-color-accent);
}
.account-tree__scroller:focus-visible .account-tree__row--active {
  outline: var(--k-focus-ring);
  outline-offset: calc(var(--k-focus-ring-offset) * -1);
}
.account-tree__row--group {
  color: var(--k-color-text-muted);
  font-size: var(--k-text-xs);
  font-weight: var(--k-weight-semibold);
}
.account-tree__row--placeholder {
  font-weight: var(--k-weight-semibold);
}
.account-tree__footer {
  padding-block: var(--k-space-2);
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
