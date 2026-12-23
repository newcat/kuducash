<script setup lang="ts">
import { Ellipsis } from '@lucide/vue'
import { computed, h, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRouter } from 'vue-router'
import type { CommodityDto, SecurityRowDto } from '@/api/generated/types'
import { localToday, useAllCommodities } from '@/api/queries'
import { useCommandRegistry } from '@/commands/registry'
import KButton from '@/design-system/components/KButton.vue'
import KContextMenu from '@/design-system/components/KContextMenu.vue'
import KEmptyState from '@/design-system/components/KEmptyState.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KMenu from '@/design-system/components/KMenu.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import KTable from '@/design-system/components/KTable.vue'
import type { MenuItem } from '@/design-system/components/menu'
import type { KColumn } from '@/design-system/components/table'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatMoney } from '@/i18n/format/money'
import { parseCount } from '@/i18n/parse/count'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useConnectionStore } from '@/stores/connection'
import { usePrefsStore } from '@/stores/prefs'
import { usePriceDialog } from '../prices/dialog'
import LastPrice from '../prices/LastPrice.vue'
import { securityCommands } from './commands'
import { useSecurityDialogs } from './dialog'
import { codeLine, withGroups, type SecurityListRow } from './present'
import { useSecurities } from './queries'

/** The securities of the book (FEAT-COMMODITIES 1). */
const { t } = useI18n()
const router = useRouter()
const ctx = useFormat()
const prefs = usePrefsStore()
const connection = useConnectionStore()
const dialogs = useSecurityDialogs()
const priceDialog = usePriceDialog()
const commodities = useAllCommodities()
const securities = useSecurities(ref(localToday()))

const byId = computed(() => new Map((commodities.data.value ?? []).map((c) => [c.id, c])))
const commodityOf = (id: string) => byId.value.get(id)
const expert = computed(() => prefs.prefs.expert)

/** A failed refetch keeps showing what was loaded (UX-APP-SHELL 11.2). */
const failed = computed(
  () =>
    (securities.isError.value && !securities.data.value) ||
    (commodities.isError.value && !commodities.data.value),
)
const pending = computed(() => securities.isPending.value || commodities.isPending.value)
function retry(): void {
  void securities.refetch()
  void commodities.refetch()
}

const rows = computed(() =>
  securities.data.value
    ? withGroups(securities.data.value.rows, securities.data.value.heldTotal)
    : [],
)
const rowKey = (r: SecurityListRow) =>
  r.kind === 'heading' ? `heading-${r.group}` : r.row.price.commodity
const groupLabel = (r: SecurityListRow) =>
  r.kind === 'heading'
    ? t(r.group === 'held' ? 'securities.group.held' : 'securities.group.not_held')
    : null

const selected = ref<string | null>(null)
/** The selected security; `null` on a heading, or once it is gone. */
const current = computed(() => {
  const row = rows.value.find((r) => r.kind === 'security' && rowKey(r) === selected.value)
  return row ? selected.value : null
})
const unregister = useCommandRegistry().register(
  securityCommands({
    context: 'view:securities',
    current: () => current.value,
    readOnly: () => connection.readOnly,
  }),
)
onBeforeUnmount(unregister)

function openPage(r: SecurityListRow): void {
  if (r.kind === 'security') void router.push(`/prices/${r.row.price.commodity}`)
}
/** A click anywhere on a row opens it (1.5); the action menu's cell doesn't. */
function onClick(e: MouseEvent): void {
  const cell = (e.target as Element).closest<HTMLElement>('[data-column]')
  const index = cell?.closest<HTMLElement>('[data-index]')?.dataset.index
  if (cell?.dataset.column === 'actions' || index === undefined) return
  const row = rows.value[parseCount(index, -1)]
  if (row) openPage(row)
}
/**
 * The table selects on a right-click of a cell only: elsewhere the menu would act on another
 * security than the one under the pointer. Shift+F10 comes from the list itself, without a
 * mouse button.
 */
function onContextMenu(e: MouseEvent): void {
  const target = e.target as Element
  if (target.closest('[data-column]')) return
  if (e.button === 0 && target.getAttribute('role') === 'grid') return
  e.stopPropagation()
}

function itemsFor(id: string): MenuItem[] {
  return [
    {
      id: 'security.edit',
      label: t('command.security.edit'),
      disabled: connection.readOnly,
      run: () => {
        dialogs.openEdit(id)
      },
    },
    {
      id: 'prices.add',
      label: t('command.prices.add'),
      disabled: connection.readOnly,
      run: () => {
        priceDialog.openAdd({ commodity: id })
      },
    },
    {
      id: 'security.delete',
      label: t('command.security.delete'),
      disabled: connection.readOnly,
      run: () => {
        dialogs.openDelete(id)
      },
    },
  ]
}
const rowMenuItems = computed(() => (current.value === null ? [] : itemsFor(current.value)))

/** A security's cell; headings are drawn by the table, and have none. */
function cellOf(
  render: (row: SecurityRowDto, c: CommodityDto) => ReturnType<KColumn<SecurityListRow>['cell']>,
): KColumn<SecurityListRow>['cell'] {
  return (r) => {
    const c = r.kind === 'security' ? commodityOf(r.row.price.commodity) : undefined
    return r.kind === 'security' && c ? render(r.row, c) : ''
  }
}
const columns = computed<KColumn<SecurityListRow>[]>(() => [
  {
    id: 'name',
    header: t('securities.columns.name'),
    minWidth: 'calc(var(--k-space-9) * 4)',
    cell: cellOf((_, c) =>
      h('div', { class: 'securities__name' }, [
        h('span', c.name),
        h('small', { class: 'securities__code' }, codeLine(c, expert.value)),
      ]),
    ),
  },
  {
    id: 'owned',
    header: t('securities.columns.owned'),
    numeric: true,
    minWidth: 'calc(var(--k-space-9) * 2.5)',
    cell: cellOf((row, c) =>
      row.accounts === 0
        ? t('securities.no_account')
        : formatMoney(row.price.quantity, commodityView(c), ctx.value, { expert: expert.value }),
    ),
  },
  {
    id: 'last',
    header: t('securities.columns.last_price'),
    minWidth: 'calc(var(--k-space-9) * 3.5)',
    cell: cellOf((row, c) => {
      const currency = commodityOf(row.price.currency)
      return currency
        ? h('div', { class: 'securities__last' }, [
            h(LastPrice, { row: row.price, commodity: c, currency, commodityOf }),
          ])
        : ''
    }),
  },
  {
    id: 'actions',
    header: t('securities.columns.actions'),
    width: 'calc(var(--k-space-9) * 1.5)',
    cell: cellOf((row, c) => {
      const label = t('securities.row_actions', { name: c.name })
      return h(
        KMenu,
        { items: itemsFor(row.price.commodity), label },
        { trigger: () => h(KIconButton, { icon: Ellipsis, label }) },
      )
    }),
  },
])

const root = ref<HTMLElement | null>(null)
// Deleting takes the row, and often the focused control, away. The dialog gives the focus back
// to what had it, so when that is gone, put it on the list, or on the heading without one.
// A deletion from a security's page arrives here with its dialog still open: it ends on the
// heading, as after any navigation (UX-APP-SHELL 10.2).
let arrived = dialogs.open?.kind === 'delete'
watch(
  () => dialogs.open,
  async (now, before) => {
    if (before?.kind !== 'delete' || now !== null) return
    const toHeading = arrived
    arrived = false
    await nextTick()
    // After the dialog's own return of the focus, which waits for a timeout.
    setTimeout(() => {
      if (document.activeElement !== document.body) return
      const list = toHeading ? null : root.value?.querySelector<HTMLElement>('[role="grid"]')
      ;(list ?? root.value?.querySelector<HTMLElement>('h1'))?.focus()
    })
  },
)
</script>

<template>
  <section ref="root" class="securities">
    <ViewHeader :title="t('securities.title')">
      <template #primary>
        <KButton variant="primary" :disabled="connection.readOnly" @click="dialogs.openAdd()">{{
          t('securities.add')
        }}</KButton>
      </template>
    </ViewHeader>

    <KInlineMessage v-if="failed" tone="danger">
      {{ t('securities.load_error') }}
      <template #action>
        <KButton @click="retry">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <KSkeleton v-else-if="pending" :rows="6" />
    <KEmptyState v-else-if="rows.length === 0" :title="t('securities.empty')" text="">
      <template #actions>
        <KButton variant="primary" :disabled="connection.readOnly" @click="dialogs.openAdd()">{{
          t('securities.add')
        }}</KButton>
      </template>
    </KEmptyState>
    <div v-else class="securities__table" @click="onClick" @contextmenu.capture="onContextMenu">
      <KContextMenu :items="rowMenuItems" :disabled="rowMenuItems.length === 0">
        <KTable
          :rows="rows"
          :columns="columns"
          :row-key="rowKey"
          :divider="groupLabel"
          :row-height="56"
          :label="t('securities.title')"
          :selected="selected"
          @select="(key) => (selected = key)"
          @activate="openPage"
        />
      </KContextMenu>
    </div>
  </section>
</template>

<style scoped>
.securities {
  display: flex;
  flex-direction: column;
  min-block-size: 0;
  block-size: 100%;
}
.securities__table {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-block-size: 0;
}
/* Drawn by the table's cells, out of this component's template. */
.securities__table :deep(.securities__name) {
  min-inline-size: 0;
  overflow: hidden;
  text-overflow: ellipsis;
}
/* Two lines in a cell: keep them off the row's edges. */
.securities__table :deep(.securities__name),
.securities__table :deep(.securities__last) {
  padding-block: var(--k-space-3);
}
.securities__table :deep(.securities__code) {
  display: block;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
  line-height: var(--k-text-sm-lh);
}
</style>
