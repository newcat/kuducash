<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { useRoute } from 'vue-router'
import type { EntityRefDto, HistoryRowDto, SignModeDto } from '@/api/generated/types'
import { useAllAccounts, useAllCommodities } from '@/api/queries'
import KBadge from '@/design-system/components/KBadge.vue'
import KButton from '@/design-system/components/KButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KLink from '@/design-system/components/KLink.vue'
import KSkeleton from '@/design-system/components/KSkeleton.vue'
import { useFormat } from '@/i18n/context'
import { formatDate, formatTimestamp } from '@/i18n/format/date'
import NotFoundView from '@/shell/NotFoundView.vue'
import ViewHeader from '@/shell/ViewHeader.vue'
import { usePrefsStore } from '@/stores/prefs'
import { diffChange, type DiffContext } from './diff'
import FieldChanges from './FieldChanges.vue'
import { localDate } from './filters'
import { originLabel, summaryText } from './present'
import { useHistoryFloor, useItemHistory } from './queries'

/** The history of one transaction, account or price (FEAT-HISTORY 5). */
const { t } = useI18n()
const tr = (key: string, params?: Record<string, string>) => t(key, params ?? {})
const route = useRoute()
const ctx = useFormat()
const prefs = usePrefsStore()
const expert = computed(() => prefs.prefs.expert)
const sign = computed<SignModeDto>(() => (expert.value ? 'expert' : 'plain'))

const KINDS = { transactions: 'transaction', accounts: 'account', prices: 'price' } as const
const entity = computed<EntityRefDto>(() => ({
  kind: KINDS[String(route.params.kind) as keyof typeof KINDS],
  id: String(route.params.id),
}))
const history = useItemHistory(entity, sign)
const floor = useHistoryFloor()
const accounts = useAllAccounts()
const commodities = useAllCommodities()
const accountMap = computed(() => new Map((accounts.data.value ?? []).map((a) => [a.id, a])))
const commodityMap = computed(() => new Map((commodities.data.value ?? []).map((c) => [c.id, c])))

const notFound = computed(() => history.error.value?.code === 'app.not_found')
const state = computed(() => history.first.value?.state ?? null)
const deletedAt = computed(() => history.first.value?.deleted_at ?? null)

const title = computed(() => {
  const s = state.value
  if (!s) return t('history.item.title')
  switch (s.entity) {
    case 'transaction':
      return t('history.item.title_transaction', { description: s.state.description })
    case 'account':
      return t('history.item.title_account', {
        name: accountMap.value.get(s.state.id)?.name ?? s.state.name,
      })
    case 'price':
      return t('history.item.title_price', {
        symbol: commodityMap.value.get(s.state.commodity)?.symbol ?? '',
        date: formatDate(s.state.date, ctx.value, 'medium'),
      })
    default:
      return t('history.item.title')
  }
})

const isCategory = (id: string) => {
  const c = accountMap.value.get(id)?.class
  return c === 'income' || c === 'expense'
}
/** Go to transaction opens the register of its first account that isn't a category. */
const goTo = computed(() => {
  const s = state.value
  if (!s || deletedAt.value) return null
  if (s.entity === 'transaction') {
    const split = s.state.splits.find((x) => !isCategory(x.account)) ?? s.state.splits[0]
    return split
      ? {
          to: `/accounts/${split.account}/transactions/${s.state.id}`,
          label: t('history.item.go_transaction'),
        }
      : null
  }
  if (s.entity === 'account')
    return { to: `/accounts/${s.state.id}`, label: t('history.item.go_account') }
  if (s.entity === 'price')
    return { to: `/prices/${s.state.commodity}`, label: t('history.item.go_price') }
  return null
})
const deletedText = computed(() => {
  if (!deletedAt.value || !state.value) return null
  const date = formatDate(localDate(new Date(deletedAt.value)), ctx.value, 'medium')
  switch (state.value.entity) {
    case 'transaction':
      return t('history.item.deleted_transaction', { date })
    case 'account':
      return t('history.item.deleted_account', { date })
    default:
      return t('history.item.deleted_price', { date })
  }
})
const accountChanges = computed(() =>
  state.value?.entity === 'account' ? `/history?account=${state.value.state.id}` : null,
)

const diffContext = computed<DiffContext>(() => ({
  accounts: accountMap.value,
  commodities: commodityMap.value,
  deleted: history.deleted.value,
  expert: expert.value,
}))
const entries = computed(() =>
  history.entries.value.map((e) => ({
    row: e.row,
    diffs: e.changes.map((c) => diffChange(c, diffContext.value)),
  })),
)
const kindText = (k: 'created' | 'deleted' | 'changed') =>
  k === 'created' ? t('history.diff.created') : k === 'deleted' ? t('history.diff.deleted') : null

/** The oldest remaining entry isn't the item's creation (5.7). */
const olderRemoved = computed(() => {
  const f = floor.data.value
  if (history.hasMore.value || history.complete.value || history.isPending.value || !f) return null
  return t('history.item.older_removed', {
    date: formatDate(localDate(new Date(f.removed_at)), ctx.value, 'medium'),
  })
})

const when = (r: HistoryRowDto) => formatTimestamp(r.recorded_at, ctx.value)
</script>

<template>
  <NotFoundView v-if="notFound" />
  <section v-else class="item-history">
    <ViewHeader :title="title" />
    <div v-if="state" class="item-history__links">
      <KLink v-if="goTo" :to="goTo.to">{{ goTo.label }}</KLink>
      <p v-if="deletedText" class="item-history__deleted">{{ deletedText }}</p>
      <KLink v-if="accountChanges" :to="accountChanges">{{
        t('history.item.account_changes')
      }}</KLink>
    </div>
    <KSkeleton v-if="history.isPending.value" :rows="4" />
    <KInlineMessage v-else-if="history.isError.value" tone="danger">
      {{ t('history.item.error') }}
      <template #action>
        <KButton @click="history.retry()">{{ t('shell.fatal.retry') }}</KButton>
      </template>
    </KInlineMessage>
    <ol v-else class="item-history__entries">
      <li v-for="e in entries" :key="e.row.seq" class="item-entry">
        <p class="item-entry__head">
          <span class="item-entry__time">{{ when(e.row) }}</span>
          <KLink :to="`/history/entries/${String(e.row.seq)}`">{{
            summaryText(e.row.summary, tr, ctx)
          }}</KLink>
          <KBadge v-if="e.row.kind === 'command' && e.row.undone">{{
            t('history.list.undone')
          }}</KBadge>
          <span v-if="e.row.kind === 'audit'" class="item-entry__muted">{{
            t('history.list.cant_undo')
          }}</span>
          <span v-if="originLabel(e.row, expert, tr)" class="item-entry__muted">{{
            originLabel(e.row, expert, tr)
          }}</span>
        </p>
        <div v-for="(d, i) in e.diffs" :key="i">
          <p v-if="kindText(d.kind)" class="item-entry__kind">{{ kindText(d.kind) }}</p>
          <FieldChanges :diff="d" />
        </div>
      </li>
    </ol>
    <KButton v-if="history.hasMore.value" @click="history.loadMore()">{{
      t('history.item.more')
    }}</KButton>
    <p v-if="olderRemoved" class="item-history__end">{{ olderRemoved }}</p>
  </section>
</template>

<style scoped>
.item-history__links {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--k-space-4);
  margin-block-end: var(--k-space-4);
}
.item-history__deleted {
  margin: 0;
  color: var(--k-color-text-muted);
}
.item-history__entries {
  list-style: none;
  margin: 0;
  padding: 0;
}
.item-entry {
  padding-block: var(--k-space-3);
  border-block-end: 1px solid var(--k-color-border);
}
.item-entry__head {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: var(--k-space-3);
  margin: 0 0 var(--k-space-2);
}
.item-entry__time,
.item-entry__muted,
.item-entry__kind {
  color: var(--k-color-text-muted);
}
.item-entry__kind {
  margin: 0 0 var(--k-space-1);
}
.item-history__end {
  color: var(--k-color-text-muted);
  margin-block: var(--k-space-4) 0;
}
</style>
