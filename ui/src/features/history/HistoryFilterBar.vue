<script setup lang="ts">
import { X } from '@lucide/vue'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, DateText, HistoryTypeDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KDateInput from '@/design-system/components/KDateInput.vue'
import KField from '@/design-system/components/KField.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KSelect from '@/design-system/components/KSelect.vue'
import { buildTree, flattenVisible } from '@/shell/tree'
import { usePrefsStore } from '@/stores/prefs'
import { periodOf, presetDates, type HistoryPeriod, type HistoryUrlFilter } from './filters'

/** The filter bar of the book-wide history (FEAT-HISTORY 3.2, 6.3). */
const props = defineProps<{
  filter: HistoryUrlFilter
  today: DateText
  accounts: readonly AccountDto[]
  /** The reconcile chip's text, while `reconciled_since` is set. */
  chip: string | null
}>()
const emit = defineEmits<{ update: [filter: HistoryUrlFilter] }>()
const { t } = useI18n()
const prefs = usePrefsStore()

/** A patch; `undefined` removes a filter. */
type Patch = { [K in keyof HistoryUrlFilter]?: HistoryUrlFilter[K] | undefined }
const set = (patch: Patch) => {
  const merged: Patch = { ...props.filter, ...patch }
  emit('update', Object.fromEntries(Object.entries(merged).filter(([, v]) => v !== undefined)))
}

const PERIODS: readonly HistoryPeriod[] = ['all', 'today', 'last7', 'last30', 'custom']
const periodOptions = computed(() =>
  PERIODS.map((p) => ({ value: p, label: t(`history.filter.periods.${p}`) })),
)
const period = computed<HistoryPeriod>({
  get: () => periodOf(props.filter, props.today),
  set: (p) => {
    if (p === 'custom') {
      set({ from: props.filter.from ?? props.today, to: props.filter.to ?? props.today })
      return
    }
    const dates = presetDates(p, props.today)
    set({ from: dates?.from, to: dates?.to })
  },
})

type TypeChoice = HistoryTypeDto | 'all'
const typeOptions = computed(() => [
  { value: 'all' as const, label: t('history.filter.types.all') },
  { value: 'transactions' as const, label: t('history.filter.types.transactions') },
  {
    value: 'accounts' as const,
    label: prefs.prefs.expert
      ? t('history.filter.types.accounts.expert')
      : t('history.filter.types.accounts.plain'),
  },
  { value: 'prices' as const, label: t('history.filter.types.prices') },
  { value: 'book' as const, label: t('history.filter.types.book') },
])
const type = computed<TypeChoice>({
  get: () => props.filter.type ?? 'all',
  set: (v) => {
    set({ type: v === 'all' ? undefined : v })
  },
})

const ALL = '__all'
const accountOptions = computed(() => {
  const tree = buildTree(props.accounts, {
    expert: prefs.prefs.expert,
    showHidden: true,
    language: prefs.language,
  })
  const nodes = flattenVisible(tree, new Set(tree.byId.keys())).filter((n) => tree.byId.has(n.id))
  return [
    { value: ALL, label: t('history.filter.all_accounts') },
    ...nodes
      .filter((n) => props.accounts.some((a) => a.id === n.id))
      .map((n) => ({ value: n.id, label: n.name, depth: n.depth })),
  ]
})
const account = computed<string | null>({
  get: () => props.filter.account ?? ALL,
  set: (v) => {
    // Another account has another reconcile point.
    set({ account: v === null || v === ALL ? undefined : v, reconciledSince: undefined })
  },
})

const active = computed(() => Object.keys(props.filter).length > 0)
</script>

<template>
  <div class="history-filters" role="search" :aria-label="t('history.filter.label')">
    <KField :label="t('history.filter.period')">
      <KSelect v-model="period" :options="periodOptions" :label="t('history.filter.period')" />
    </KField>
    <template v-if="period === 'custom'">
      <KField :label="t('history.filter.from')">
        <KDateInput
          :model-value="filter.from ?? null"
          :label="t('history.filter.from')"
          @update:model-value="set({ from: $event ?? undefined })"
        />
      </KField>
      <KField :label="t('history.filter.to')">
        <KDateInput
          :model-value="filter.to ?? null"
          :label="t('history.filter.to')"
          @update:model-value="set({ to: $event ?? undefined })"
        />
      </KField>
    </template>
    <KField :label="t('history.filter.type')">
      <KSelect v-model="type" :options="typeOptions" :label="t('history.filter.type')" />
    </KField>
    <KField :label="t('history.filter.account')" class="history-filters__account">
      <KCombobox v-model="account" :options="accountOptions" :label="t('history.filter.account')" />
    </KField>
    <KButton v-if="active" variant="ghost" @click="emit('update', {})">{{
      t('history.filter.clear')
    }}</KButton>
  </div>
  <p v-if="chip" class="history-chip">
    <span>{{ chip }}</span>
    <KIconButton
      :label="t('history.filter.remove_chip')"
      :icon="X"
      @click="set({ reconciledSince: undefined })"
    />
  </p>
</template>

<style scoped>
.history-filters {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: var(--k-space-4);
  padding-block: var(--k-space-3);
}
.history-filters__account {
  min-inline-size: calc(var(--k-space-9) * 3);
}
.history-chip {
  display: inline-flex;
  align-items: center;
  gap: var(--k-space-2);
  margin: 0 0 var(--k-space-3);
  padding-inline-start: var(--k-space-3);
  border-radius: var(--k-radius-sm);
  background: var(--k-color-surface-sunken);
}
</style>
