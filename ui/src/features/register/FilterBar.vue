<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DateText, RowStatusDto } from '@/api/generated/types'
import ODateInput from '@/design-system/components/ODateInput.vue'
import OField from '@/design-system/components/OField.vue'
import OSelect from '@/design-system/components/OSelect.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import { useRegisterFilters, type PeriodChoice } from '@/stores/register-filters'

/** The register's filter bar (FEAT-REGISTER 9.1); the filters live in the session store. */
const props = defineProps<{ accountId: string; category: boolean }>()
const { t } = useI18n()
const filters = useRegisterFilters()
const state = computed(() => filters.get(props.accountId))

/** Typing reaches the query after a 200 ms pause (M7a plan, Task 8). */
const DEBOUNCE_MS = 200
const text = ref(state.value.text)
let timer: ReturnType<typeof setTimeout> | null = null
/** Set while the text is replaced from the store, so it isn't written back. */
let syncing = false
watch(text, (value) => {
  if (timer !== null) clearTimeout(timer)
  timer = null
  if (syncing) {
    syncing = false
    return
  }
  timer = setTimeout(() => {
    timer = null
    if (value !== state.value.text) filters.set(props.accountId, { ...state.value, text: value })
  }, DEBOUNCE_MS)
})
// Clear filters (or another account's state) replaces the text from outside.
watch(
  () => state.value.text,
  (stored) => {
    if (stored === text.value) return
    // An outside change (Clear filters) wins over typing that hasn't been sent yet.
    if (timer !== null) clearTimeout(timer)
    timer = null
    syncing = true
    text.value = stored
  },
)
onBeforeUnmount(() => {
  if (timer !== null) clearTimeout(timer)
})

const PERIODS: readonly PeriodChoice[] = [
  'all',
  'this_month',
  'last_month',
  'this_year',
  'last_year',
  'this_fiscal_year',
  'last_fiscal_year',
  'custom',
]
const periodOptions = computed(() =>
  PERIODS.map((p) => ({ value: p, label: t(`register.period.${p}`) })),
)
const period = computed<PeriodChoice>({
  get: () => state.value.period,
  set: (p) => {
    filters.set(props.accountId, { ...state.value, period: p })
  },
})

type StatusChoice = RowStatusDto | 'all'
const statusOptions = computed(() =>
  (['all', 'not_reconciled', 'cleared', 'reconciled'] as const).map((s) => ({
    value: s,
    label: t(`register.status.${s}`),
  })),
)
const status = computed<StatusChoice>({
  get: () => state.value.status ?? 'all',
  set: (s) => {
    filters.set(props.accountId, { ...state.value, status: s === 'all' ? null : s })
  },
})

function setCustom(edge: 'from' | 'to', value: DateText | null) {
  filters.set(props.accountId, { ...state.value, custom: { ...state.value.custom, [edge]: value } })
}

const root = ref<HTMLElement | null>(null)
defineExpose({
  focusText: () => {
    root.value?.querySelector<HTMLInputElement>('input[type="search"]')?.focus()
  },
})
</script>

<template>
  <div ref="root" class="filter-bar" role="search" :aria-label="t('register.filter.label')">
    <OField :label="t('register.filter.period')">
      <OSelect v-model="period" :options="periodOptions" :label="t('register.filter.period')" />
    </OField>
    <template v-if="period === 'custom'">
      <OField :label="t('register.filter.from')">
        <ODateInput
          :model-value="state.custom.from"
          :label="t('register.filter.from')"
          @update:model-value="setCustom('from', $event)"
        />
      </OField>
      <OField :label="t('register.filter.to')">
        <ODateInput
          :model-value="state.custom.to"
          :label="t('register.filter.to')"
          @update:model-value="setCustom('to', $event)"
        />
      </OField>
    </template>
    <OField :label="t('register.filter.search')" class="filter-bar__text">
      <OTextInput v-model="text" type="search" />
    </OField>
    <OField v-if="!category" :label="t('register.filter.status')">
      <OSelect v-model="status" :options="statusOptions" :label="t('register.filter.status')" />
    </OField>
  </div>
</template>

<style scoped>
.filter-bar {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: var(--o-space-4);
  padding-block: var(--o-space-3);
}
.filter-bar__text {
  flex: 1;
  min-inline-size: calc(var(--o-space-9) * 3);
}
</style>
