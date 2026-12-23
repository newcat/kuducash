<script setup lang="ts">
import { Check, Ellipsis, TriangleAlert } from '@lucide/vue'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, h, onBeforeUnmount, ref, type VNode } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { PriceListRowDto } from '@/api/generated/types'
import { localToday, queryKeys, useAllCommodities } from '@/api/queries'
import { showUndoToast } from '@/commands/undo'
import { toMenuItem, useCommandRegistry } from '@/commands/registry'
import type { MenuItem } from '@/design-system/components/menu'
import type { KColumn } from '@/design-system/components/table'
import KBadge from '@/design-system/components/KBadge.vue'
import KButton from '@/design-system/components/KButton.vue'
import KDate from '@/design-system/components/KDate.vue'
import KContextMenu from '@/design-system/components/KContextMenu.vue'
import KEmptyState from '@/design-system/components/KEmptyState.vue'
import KIcon from '@/design-system/components/KIcon.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KMenu from '@/design-system/components/KMenu.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import KTable from '@/design-system/components/KTable.vue'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatDate, formatTimestamp } from '@/i18n/format/date'
import { formatMoney } from '@/i18n/format/money'
import { usePlatform } from '@/platform/platform'
import NotFoundView from '@/shell/NotFoundView.vue'
import { useFailureReport } from '@/shell/session'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useConnectionStore } from '@/stores/connection'
import { usePrefsStore } from '@/stores/prefs'
import SecurityAccounts from '../securities/SecurityAccounts.vue'
import { securityCommands } from '../securities/commands'
import { useSecurityDialogs } from '../securities/dialog'
import SecurityDetails from '../securities/SecurityDetails.vue'
import { commodityPriceCommands, priceListCommands } from './commands'
import { usePriceDialog } from './dialog'
import OnlinePriceSection from './OnlinePriceSection.vue'
import { commodityTitle, priceText, rowActions, sourceLabel, type RowAction } from './present'
import { pricesKeys, usePriceListPages, usePriceRow } from './queries'

/** The price list of one security or currency (FEAT-PRICES 4). */
const { t } = useI18n()
const route = useRoute()
const router = useRouter()
const client = useClient()
const ctx = useFormat()
const prefs = usePrefsStore()
const platform = usePlatform()
const registry = useCommandRegistry()
const connection = useConnectionStore()
const queryClient = useQueryClient()
const dialog = usePriceDialog()
const securityDialogs = useSecurityDialogs()
const commodities = useAllCommodities()

const commodityId = computed(() => String(route.params.commodityId ?? ''))
const userOnly = ref(false)
const today = localToday()
const pages = usePriceListPages(commodityId, userOnly)
const summary = usePriceRow(commodityId, ref(today))
const byId = computed(() => new Map((commodities.data.value ?? []).map((c) => [c.id, c])))
const commodity = computed(() => byId.value.get(commodityId.value))
/** The security whose page this is; `null` for a currency, and until the list is there. */
const security = computed(() =>
  commodity.value && !commodity.value.is_currency ? commodity.value : null,
)
const expert = computed(() => prefs.prefs.expert)
/** Unknown to the core, or not a commodity of the book at all (a malformed id, 2.3). */
const notFound = computed(() => {
  const e = pages.error.value
  if (e instanceof KuduCashError && e.code === 'app.not_found') return true
  return commodities.data.value !== undefined && commodity.value === undefined
})

const title = computed(() =>
  commodity.value ? commodityTitle(commodity.value, expert.value) : t('prices.title'),
)

const selected = ref<string | null>(null)
const rowKey = (r: PriceListRowDto) => r.price.id
const selectedRow = computed(
  () => pages.rows.value.find((r) => r !== null && rowKey(r) === selected.value) ?? null,
)

const reportFailure = useFailureReport()
async function remove(row: PriceListRowDto): Promise<void> {
  try {
    await client.call('delete_price', { id: row.price.id })
  } catch (e) {
    reportFailure(e)
    return
  }
  await Promise.all([
    queryClient.invalidateQueries({ queryKey: pricesKeys.all }),
    queryClient.invalidateQueries({ queryKey: ['sidebar'] }),
    queryClient.invalidateQueries({ queryKey: queryKeys.peekUndo }),
  ])
  showUndoToast(t('prices.list.deleted', { date: formatDate(row.price.date, ctx.value, 'medium') }))
}
function run(action: RowAction, row: PriceListRowDto): void {
  switch (action) {
    case 'edit':
      dialog.openEdit(row)
      break
    case 'delete':
      void remove(row)
      break
    case 'goToTransaction':
      if (row.go_to_account !== null && row.price.transaction !== null)
        void router.push(`/accounts/${row.go_to_account}/transactions/${row.price.transaction}`)
      break
    case 'history':
      void router.push(`/history/prices/${row.price.id}`)
      break
  }
}

const editingOnline = ref(false)
const unregister = registry.register([
  ...priceListCommands({
    selected: () => selectedRow.value,
    run,
    readOnly: () => connection.readOnly,
  }),
  ...commodityPriceCommands({
    edit: () => {
      editingOnline.value = true
    },
    shown: () => pages.lookup.value !== null && commodity.value !== undefined,
    readOnly: () => connection.readOnly,
  }),
  ...securityCommands({
    context: 'view:price-list',
    current: () => security.value?.id ?? null,
    readOnly: () => connection.readOnly,
  }),
])
onBeforeUnmount(unregister)

const ACTION_COMMAND: Record<RowAction, string> = {
  edit: 'price.edit',
  delete: 'price.delete',
  goToTransaction: 'price.goToTransaction',
  history: 'price.history',
}
const tr = (key: string, params?: Record<string, string>) => t(key, params ?? {})
/** The menu of a price: the commands' labels, shortcuts and runs, for that row. */
function itemsFor(row: PriceListRowDto): MenuItem[] {
  return rowActions(row).flatMap((action) => {
    const c = registry.byId(ACTION_COMMAND[action])
    if (!c) return []
    const item = toMenuItem(c, platform, tr)
    return [
      {
        ...item,
        disabled: (action === 'edit' || action === 'delete') && connection.readOnly ? true : false,
        run: () => {
          run(action, row)
        },
      },
    ]
  })
}
const rowMenuItems = computed(() => (selectedRow.value ? itemsFor(selectedRow.value) : []))

function priceCell(row: PriceListRowDto): VNode | string {
  const a = byId.value.get(row.price.commodity)
  const b = byId.value.get(row.price.currency)
  const text =
    a && b ? priceText({ commodity: a, currency: b, value: row.price.value }, ctx.value) : ''
  return row.price.source === 'transaction'
    ? h('span', { title: t('prices.list.transaction_tip') }, text)
    : text
}
const columns = computed<KColumn<PriceListRowDto>[]>(() => [
  {
    id: 'date',
    header: t('prices.list.columns.date'),
    width: 'calc(var(--k-space-9) * 3)',
    cell: (r) => h(KDate, { value: r.price.date }),
  },
  {
    id: 'price',
    header: t('prices.list.columns.price'),
    minWidth: 'calc(var(--k-space-9) * 3)',
    cell: priceCell,
  },
  {
    id: 'source',
    header: t('prices.list.columns.source'),
    minWidth: 'calc(var(--k-space-9) * 2)',
    cell: (r) =>
      h('span', {}, [
        t(sourceLabel(r.price.source)),
        r.used
          ? h(KBadge, { tone: 'info', class: 'price-list__used' }, () => t('prices.list.used'))
          : null,
      ]),
  },
  ...(expert.value
    ? [
        {
          id: 'entered_at',
          header: t('prices.list.columns.entered_at.expert'),
          minWidth: 'calc(var(--k-space-9) * 3)',
          cell: (r: PriceListRowDto) => formatTimestamp(r.price.entered_at, ctx.value),
        },
      ]
    : []),
  {
    id: 'actions',
    header: t('prices.list.columns.actions'),
    width: 'calc(var(--k-space-9) * 1.5)',
    cell: (r) =>
      h(
        KMenu,
        {
          items: itemsFor(r),
          label: t('prices.list.row_actions', {
            date: formatDate(r.price.date, ctx.value, 'medium'),
          }),
        },
        {
          trigger: () =>
            h(KIconButton, {
              icon: Ellipsis,
              label: t('prices.list.row_actions', {
                date: formatDate(r.price.date, ctx.value, 'medium'),
              }),
            }),
        },
      ),
  },
])

function onSelect(key: string): void {
  selected.value = key
}
function onActivate(row: PriceListRowDto): void {
  const first = rowActions(row)[0]
  if (first === 'edit') run('edit', row)
  else if (first === 'goToTransaction') run('goToTransaction', row)
}

const menuItems = computed<MenuItem[]>(() => [
  {
    id: 'prices.onlyMine',
    label: t('prices.list.only_mine'),
    checked: userOnly.value,
    run: () => {
      userOnly.value = !userOnly.value
    },
  },
  ...securityItems(security.value?.id),
])
function securityItems(id: string | undefined): MenuItem[] {
  if (id === undefined) return []
  return [
    {
      id: 'security.edit',
      label: t('command.security.edit'),
      disabled: connection.readOnly,
      run: () => {
        securityDialogs.openEdit(id)
      },
    },
    {
      id: 'security.delete',
      label: t('command.security.delete'),
      disabled: connection.readOnly,
      run: () => {
        securityDialogs.openDelete(id)
      },
    },
  ]
}

const quantityText = computed(() => {
  const c = commodity.value
  const row = summary.data.value
  return c && row
    ? formatMoney(row.quantity, commodityView(c), ctx.value, { expert: expert.value })
    : ''
})
const lastText = computed(() => {
  const row = summary.data.value
  const c = commodity.value
  const cur = row ? byId.value.get(row.currency) : undefined
  return row?.last && c && cur
    ? priceText({ commodity: c, currency: cur, value: row.last.rate }, ctx.value)
    : ''
})
</script>

<template>
  <NotFoundView v-if="notFound" />
  <section v-else class="price-list">
    <ViewHeader
      :title="title"
      v-bind="security ? { parentPath: t('securities.title'), parentTo: '/securities' } : {}"
    >
      <template #primary>
        <KButton
          variant="primary"
          :disabled="connection.readOnly"
          @click="dialog.openAdd({ commodity: commodityId })"
          >{{ t('prices.list.add') }}</KButton
        >
      </template>
      <template #menu>
        <KMenu :items="menuItems" :label="t('prices.menu.more')">
          <template #trigger>
            <KIconButton :label="t('prices.menu.more')" :icon="Ellipsis" />
          </template>
        </KMenu>
      </template>
    </ViewHeader>

    <p v-if="summary.data.value" class="price-list__summary">
      <span>{{ t('prices.list.held', { quantity: quantityText }) }}</span>
      <template v-if="summary.data.value.last">
        <span aria-hidden="true" class="price-list__muted">·</span>
        <span>{{ lastText }}</span>
        <span class="price-list__muted">{{
          formatDate(summary.data.value.last.date, ctx, 'medium')
        }}</span>
        <template v-if="summary.data.value.last.stale && summary.data.value.last.age_days !== null">
          <KIcon :icon="TriangleAlert" :label="t('prices.old_icon')" />
          <span>{{
            t(
              'prices.days_old',
              { count: summary.data.value.last.age_days },
              summary.data.value.last.age_days,
            )
          }}</span>
        </template>
        <KIcon v-else-if="!summary.data.value.last.stale" :icon="Check" />
        <KIcon v-else :icon="TriangleAlert" :label="t('prices.old_icon')" />
      </template>
      <template v-else>
        <span aria-hidden="true" class="price-list__muted">·</span>
        <KIcon :icon="TriangleAlert" />
        <span>{{ t('prices.no_price_yet') }}</span>
      </template>
    </p>

    <template v-if="security">
      <SecurityDetails
        :security="security"
        :read-only="connection.readOnly"
        @edit="securityDialogs.openEdit(security.id)"
      />
      <SecurityAccounts :key="security.id" :security="security" />
    </template>

    <OnlinePriceSection
      v-if="pages.lookup.value && commodity"
      v-model:editing="editingOnline"
      :commodity-id="commodityId"
      :symbol="commodity.symbol"
      :is-currency="commodity.is_currency"
      :lookup="pages.lookup.value"
      :read-only="connection.readOnly"
    />

    <KInlineMessage v-if="pages.isError.value" tone="danger">
      {{ t('prices.load_error') }}
      <template #action>
        <KButton @click="pages.refetch()">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <KSkeleton v-else-if="pages.isPending.value" :rows="8" />
    <KEmptyState
      v-else-if="pages.total.value === 0"
      :title="
        userOnly
          ? t('prices.list.empty_mine', { symbol: commodity?.symbol ?? '' })
          : t('prices.list.empty', { symbol: commodity?.symbol ?? '' })
      "
      text=""
    >
      <template #actions>
        <KButton
          variant="primary"
          :disabled="connection.readOnly"
          @click="dialog.openAdd({ commodity: commodityId })"
          >{{ t('prices.list.add') }}</KButton
        >
      </template>
    </KEmptyState>
    <div
      v-else
      class="price-list__table"
      :class="{ 'price-list__table--security': security !== null }"
    >
      <KContextMenu :items="rowMenuItems" :disabled="rowMenuItems.length === 0">
        <KTable
          :rows="pages.rows.value"
          :columns="columns"
          :row-key="rowKey"
          :label="t('prices.list.label', { name: title })"
          :selected="selected"
          @select="onSelect"
          @activate="onActivate"
          @range="pages.setRange"
        />
      </KContextMenu>
    </div>
  </section>
</template>

<style scoped>
.price-list {
  display: flex;
  flex-direction: column;
  min-block-size: 0;
  block-size: 100%;
}
.price-list__summary {
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: var(--k-space-2);
  margin: 0 0 var(--k-space-5);
  font-variant-numeric: var(--k-font-numeric);
}
.price-list__table {
  display: flex;
  flex-direction: column;
  flex: 1;
  min-block-size: 0;
}
/* With a security's cards above, the view scrolls rather than squeezing the prices away. */
.price-list__table--security {
  min-block-size: calc(var(--k-space-9) * 4);
}
.price-list__muted {
  color: var(--k-color-text-muted);
}
.price-list__used {
  margin-inline-start: var(--k-space-3);
}
</style>
