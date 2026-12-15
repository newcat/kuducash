<script setup lang="ts">
import { Ellipsis } from '@lucide/vue'
import { computed, h, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute, useRouter } from 'vue-router'
import type { HistoryRowDto } from '@/api/generated/types'
import { localToday, useAllAccounts } from '@/api/queries'
import KBadge from '@/design-system/components/KBadge.vue'
import KButton from '@/design-system/components/KButton.vue'
import KEmptyState from '@/design-system/components/KEmptyState.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KMenu from '@/design-system/components/KMenu.vue'
import KPending from '@/design-system/components/KPending.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import KTable from '@/design-system/components/KTable.vue'
import KTooltip from '@/design-system/components/KTooltip.vue'
import { useCommandRegistry } from '@/commands/registry'
import type { MenuItem } from '@/design-system/components/menu'
import type { KColumn } from '@/design-system/components/table'
import { fullName } from '@/features/register/present'
import { useFormat } from '@/i18n/context'
import { formatDate, formatTimestamp } from '@/i18n/format/date'
import ViewHeader from '@/shell/ViewHeader.vue'
import { useConnectionStore } from '@/stores/connection'
import { usePrefsStore } from '@/stores/prefs'
import {
  historyQueryOf,
  localDate,
  parseHistoryQuery,
  toFilterDto,
  type HistoryUrlFilter,
} from './filters'
import HistoryFilterBar from './HistoryFilterBar.vue'
import {
  dayLabel,
  isDivider,
  originLabel,
  summaryText,
  timeLabel,
  withDayDividers,
  type HistoryListRow,
} from './present'
import { useHistoryFloor, useHistoryPages, useLastReconciliation } from './queries'
import { historyViewCommands } from './commands'
import { useHistorySession } from './session'
import ShortenHistoryDialog from './ShortenHistoryDialog.vue'
import { useShortenHistory } from './shorten'

/** The book-wide history (FEAT-HISTORY 3). */
type EndRow = { kind: 'end'; text: string }
type Row = HistoryListRow | EndRow

const { t } = useI18n()
const tr = (key: string, params?: Record<string, string>) => t(key, params ?? {})
const route = useRoute()
const router = useRouter()
const ctx = useFormat()
const prefs = usePrefsStore()
const session = useHistorySession()
const shorten = useShortenHistory()
const connection = useConnectionStore()
const menuItems = computed<MenuItem[]>(() => [
  {
    id: 'history.compact',
    label: t('history.menu.shorten'),
    // Not while the connection is lost (UX-APP-SHELL 11.2) or already running.
    disabled: connection.readOnly || shorten.compacting,
    run: () => {
      shorten.open()
    },
  },
])
const expert = computed(() => prefs.prefs.expert)
const today = localToday()

const filter = computed(() => parseHistoryQuery(route.query))
const filterActive = computed(() => Object.keys(filter.value).length > 0)
const dto = computed(() => toFilterDto(filter.value))
function setFilter(f: HistoryUrlFilter): void {
  void router.replace({ path: '/history', query: historyQueryOf(f) })
}

const registry = useCommandRegistry()
const unregister = registry.register(
  historyViewCommands({
    filterActive: () => filterActive.value,
    clearFilters: () => {
      setFilter({})
    },
  }),
)
onBeforeUnmount(unregister)

const pages = useHistoryPages(dto)
const floor = useHistoryFloor()
const accounts = useAllAccounts()
const accountMap = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const reconcileAccount = computed(() =>
  filter.value.reconciledSince !== undefined ? (filter.value.account ?? null) : null,
)
const point = useLastReconciliation(reconcileAccount)

/** The relative times follow the clock. */
const now = ref(new Date())
const tick = setInterval(() => {
  now.value = new Date()
}, 60_000)
onBeforeUnmount(() => {
  clearInterval(tick)
})

const isEnd = (r: Row): r is EndRow => 'kind' in r && r.kind === 'end'
const isEntry = (r: Row | null): r is HistoryRowDto => r !== null && !isEnd(r) && !isDivider(r)

const endRow = computed<EndRow | null>(() => {
  const f = floor.data.value
  if (!f || filterActive.value || pages.hasMore.value) return null
  return {
    kind: 'end',
    text: t('history.list.end', {
      date: formatDate(f.before, ctx.value, 'medium'),
      removed: formatDate(localDate(new Date(f.removed_at)), ctx.value, 'medium'),
    }),
  }
})

const display = computed<(Row | null)[]>(() => {
  const list: (Row | null)[] = withDayDividers(pages.rows.value)
  if (pages.hasMore.value) list.push(null)
  else if (endRow.value) list.push(endRow.value)
  return list
})

function onRange(_start: number, end: number): void {
  if (end >= display.value.length - 1 && pages.hasMore.value) pages.loadMore()
}

const rowKey = (r: Row): string =>
  isEnd(r) ? 'end' : isDivider(r) ? `day:${r.date}` : String(r.seq)

const columns = computed<KColumn<Row>[]>(() => [
  {
    id: 'time',
    header: t('history.list.time'),
    width: 'calc(var(--k-space-9) * 2)',
    cell: (r) => {
      if (!isEntry(r)) return ''
      const full = formatTimestamp(r.recorded_at, ctx.value)
      return h(KTooltip, { text: full }, () =>
        h('span', [
          h('span', { 'aria-hidden': 'true' }, timeLabel(r.recorded_at, now.value, ctx.value)),
          h('span', { class: 'k-visually-hidden' }, full),
        ]),
      )
    },
  },
  {
    id: 'summary',
    header: t('history.list.change'),
    minWidth: 'calc(var(--k-space-9) * 4)',
    cell: (r) => {
      if (!isEntry(r)) return ''
      return h('span', { class: 'history-list__summary' }, [
        h('span', summaryText(r.summary, tr, ctx.value)),
        r.kind === 'command' && r.undone ? h(KBadge, null, () => t('history.list.undone')) : null,
        r.kind === 'audit'
          ? h('span', { class: 'history-list__muted' }, t('history.list.cant_undo'))
          : null,
      ])
    },
  },
  {
    id: 'origin',
    header: t('history.list.origin'),
    minWidth: 'calc(var(--k-space-9) * 2)',
    cell: (r) => (isEntry(r) ? (originLabel(r, expert.value, tr) ?? '') : ''),
  },
])

const label = computed(() => t('history.list.label'))
const table = ref<{ scrollToIndex: (i: number) => void } | null>(null)
const listUrl = computed(() => route.fullPath)
const selected = ref<string | null>(null)

// Back restores the selection (UX-APP-SHELL 4.2), once its row is loaded.
watch(
  () => display.value.length,
  async () => {
    const seq = session.selectedIn(listUrl.value)
    if (seq === null || selected.value !== null) return
    const i = display.value.findIndex((r) => isEntry(r) && r.seq === seq)
    if (i < 0) return
    selected.value = String(seq)
    await nextTick()
    table.value?.scrollToIndex(i)
  },
  { immediate: true },
)

function onSelect(key: string): void {
  selected.value = key
}
function onActivate(r: Row): void {
  if (!isEntry(r)) return
  session.select(listUrl.value, r.seq)
  void router.push(`/history/entries/${String(r.seq)}`)
}

const chip = computed(() => {
  const account = filter.value.account
  if (filter.value.reconciledSince === undefined || !account) return null
  const a = accountMap.value.get(account)
  const name = a ? fullName(a, accountMap.value) : ''
  const p = point.data.value
  if (p === undefined) return null
  if (p === null)
    return expert.value
      ? t('history.chip.since_entry.expert', {
          account: name,
          seq: String(filter.value.reconciledSince),
        })
      : t('history.chip.earlier', { account: name })
  const date = formatDate(p.statement_date, ctx.value, 'medium')
  return p.shortened
    ? t('history.chip.since_date_shortened', { account: name, date })
    : t('history.chip.since_date', { account: name, date })
})

async function showNewer(): Promise<void> {
  await pages.showNewer()
}
</script>

<template>
  <section class="history-view">
    <ViewHeader :title="t('history.title')">
      <template #menu>
        <KMenu :items="menuItems" :label="t('history.menu.more')">
          <template #trigger>
            <KIconButton :label="t('history.menu.more')" :icon="Ellipsis" />
          </template>
        </KMenu>
      </template>
    </ViewHeader>
    <KPending v-if="shorten.compacting" />
    <KInlineMessage v-if="shorten.error" tone="danger">{{ shorten.error }}</KInlineMessage>
    <HistoryFilterBar
      :filter="filter"
      :today="today"
      :accounts="accounts.data.value ?? []"
      :chip="chip"
      @update="setFilter"
    />
    <p v-if="pages.newer.value > 0" class="history-view__newer">
      <span>{{ t('history.list.newer', { count: pages.newer.value }, pages.newer.value) }}</span>
      <KButton variant="ghost" @click="showNewer">{{ t('history.list.show_newer') }}</KButton>
    </p>
    <KInlineMessage v-if="pages.isError.value" tone="danger">
      {{ t('history.list.error') }}
      <template #action>
        <KButton @click="pages.retry()">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <KSkeleton v-if="pages.isPending.value" :rows="8" />
    <KEmptyState
      v-else-if="!pages.isError.value && pages.rows.value.length === 0"
      :title="t('history.list.empty')"
      text=""
    >
      <template #actions>
        <KButton @click="setFilter({})">{{ t('history.filter.clear') }}</KButton>
      </template>
    </KEmptyState>
    <div v-else-if="pages.rows.value.length > 0" class="history-view__table">
      <KTable
        ref="table"
        :rows="display"
        :columns="columns"
        :row-key="rowKey"
        :label="label"
        :selected="selected"
        :divider="
          (r: Row) => (isEnd(r) ? r.text : isDivider(r) ? dayLabel(r.date, now, ctx, tr) : null)
        "
        @select="onSelect"
        @range="onRange"
        @activate="onActivate"
      />
    </div>
    <ShortenHistoryDialog />
  </section>
</template>

<style scoped>
.history-view {
  display: flex;
  flex-direction: column;
  min-block-size: 0;
  block-size: 100%;
}
.history-view__table {
  flex: 1;
  min-block-size: 0;
  display: flex;
  flex-direction: column;
}
.history-view__newer {
  display: flex;
  align-items: center;
  gap: var(--k-space-2);
  margin: 0 0 var(--k-space-2);
}
:deep(.history-list__summary) {
  display: inline-flex;
  align-items: center;
  gap: var(--k-space-2);
  min-inline-size: 0;
}
:deep(.history-list__muted) {
  color: var(--k-color-text-muted);
}
</style>
