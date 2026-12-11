<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, DateText, RowStatusDto } from '@/api/generated/types'
import OButton from '@/design-system/components/OButton.vue'
import OAmountInput from '@/design-system/components/OAmountInput.vue'
import OCheckbox from '@/design-system/components/OCheckbox.vue'
import OCombobox from '@/design-system/components/OCombobox.vue'
import ODateInput from '@/design-system/components/ODateInput.vue'
import OField from '@/design-system/components/OField.vue'
import OSelect from '@/design-system/components/OSelect.vue'
import OTextInput from '@/design-system/components/OTextInput.vue'
import type { CommodityView } from '@/i18n/format/commodity'
import { debounce } from '@/lib/debounce'
import { buildTree, flattenVisible } from '@/shell/tree'
import { usePrefsStore } from '@/stores/prefs'
import type { PeriodChoice } from '@/stores/register-filters'
import { useSearchSession } from './session'
import type { SearchUrl } from './url'

/**
 * The criteria of the search (FEAT-SEARCH 3): the text with Close matches, and the filters beside
 * it. The route's criteria arrive as `url` and leave as a patch; the text and the amount range
 * live in the session store, because a route never holds them (2.2).
 */
const props = defineProps<{
  url: SearchUrl
  accounts: readonly AccountDto[]
  /** The default currency, which only sets how typed amounts are read. */
  currency: CommodityView
  amountError: string | null
  filtersSet: boolean
  /** The connection is down: nothing is sent (FEAT-SEARCH 6.6). */
  offline: boolean
}>()
const emit = defineEmits<{ update: [patch: Partial<SearchUrl>]; clear: [] }>()
const { t } = useI18n()
const prefs = usePrefsStore()
const session = useSearchSession()

/** Typing reaches the query after a 100 ms pause (NFR-PERFORMANCE 3.4). */
const DEBOUNCE_MS = 100
const text = ref(session.text)
const send = debounce((value: string) => {
  session.text = value
}, DEBOUNCE_MS)
let syncing = false
watch(text, (value) => {
  send.cancel()
  if (syncing) {
    syncing = false
    return
  }
  send(value)
})
// `open` from the palette or the register replaces the text from outside.
watch(
  () => session.text,
  (stored) => {
    if (stored === text.value) return
    send.cancel()
    syncing = true
    text.value = stored
  },
)
onBeforeUnmount(() => {
  send.cancel()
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
  get: () => props.url.period,
  set: (p) => {
    emit('update', { period: p, from: null, to: null })
  },
})

const ANY = '__any'
const byId = computed(() => new Map(props.accounts.map((a) => [a.id, a])))
const accountOptions = computed(() => {
  const tree = buildTree(props.accounts, {
    expert: prefs.prefs.expert,
    showHidden: true,
    language: prefs.language,
  })
  const nodes = flattenVisible(tree, new Set(tree.byId.keys())).filter((n) => byId.value.has(n.id))
  return [
    { value: ANY, label: t('search.account_any') },
    ...nodes.map((n) => ({
      value: n.id,
      // Hidden accounts are listed and marked (FEAT-SEARCH 3.3).
      label: byId.value.get(n.id)?.hidden ? `${n.name} (${t('shell.tree.hidden')})` : n.name,
      depth: n.depth,
    })),
  ]
})
const account = computed<string | null>({
  get: () => props.url.account ?? ANY,
  set: (v) => {
    // Status belongs to an account's splits, not to a category's (3.5).
    emit('update', { account: v === null || v === ANY ? null : v, sub: null, status: null })
  },
})
const chosen = computed(() =>
  props.url.account === null ? undefined : byId.value.get(props.url.account),
)
const hasChildren = computed(
  () => props.url.account !== null && props.accounts.some((a) => a.parent === props.url.account),
)
const includeSub = computed<boolean>({
  get: () => props.url.sub ?? true,
  set: (v) => {
    emit('update', { sub: v })
  },
})
const isCategory = computed(
  () => chosen.value?.class === 'income' || chosen.value?.class === 'expense',
)
/** Status applies to an account, not to a category (FEAT-SEARCH 3.5, AC9). */
const showStatus = computed(() => chosen.value !== undefined && !isCategory.value)

type StatusChoice = RowStatusDto | 'all'
const statusOptions = computed(() =>
  (['all', 'not_reconciled', 'cleared', 'reconciled'] as const).map((s) => ({
    value: s,
    label: t(`register.status.${s}`),
  })),
)
const status = computed<StatusChoice>({
  get: () => props.url.status ?? 'all',
  set: (s) => {
    emit('update', { status: s === 'all' ? null : s })
  },
})

const close = computed<boolean>({
  get: () => props.url.close,
  set: (v) => {
    emit('update', { close: v })
  },
})

function setCustom(edge: 'from' | 'to', value: DateText | null): void {
  emit('update', { [edge]: value })
}

const root = ref<HTMLElement | null>(null)
defineExpose({
  /** Focuses the text with its content selected, so typing replaces it (FEAT-SEARCH 1.1). */
  focusText: () => {
    const input = root.value?.querySelector<HTMLInputElement>('input[type="search"]')
    input?.focus()
    input?.select()
  },
})
</script>

<template>
  <form
    ref="root"
    class="search-criteria"
    role="search"
    :aria-label="t('search.label')"
    @submit.prevent
  >
    <fieldset class="search-criteria__fields" :disabled="offline">
      <div class="search-criteria__text">
        <OField :label="t('search.label')" class="search-criteria__text-field">
          <OTextInput v-model="text" type="search" />
        </OField>
        <OCheckbox v-model="close" :label="t('search.close_matches')" />
      </div>
      <div class="search-criteria__filters">
        <OField :label="t('register.filter.period')">
          <OSelect v-model="period" :options="periodOptions" :label="t('register.filter.period')" />
        </OField>
        <template v-if="period === 'custom'">
          <OField :label="t('register.filter.from')">
            <ODateInput
              :model-value="url.from"
              :label="t('register.filter.from')"
              @update:model-value="setCustom('from', $event)"
            />
          </OField>
          <OField :label="t('register.filter.to')">
            <ODateInput
              :model-value="url.to"
              :label="t('register.filter.to')"
              @update:model-value="setCustom('to', $event)"
            />
          </OField>
        </template>
        <OField :label="t('search.account')" class="search-criteria__account">
          <OCombobox v-model="account" :options="accountOptions" :label="t('search.account')" />
        </OField>
        <OCheckbox
          v-if="hasChildren"
          v-model="includeSub"
          :label="t('search.include_subaccounts')"
        />
        <OField :label="t('search.amount_from')">
          <OAmountInput
            v-model="session.amountFrom"
            :commodity="currency"
            :label="t('search.amount_from')"
            bare
          />
        </OField>
        <span class="search-criteria__to" aria-hidden="true">{{ t('search.amount_to') }}</span>
        <OField
          :label="t('search.amount_to_label')"
          v-bind="amountError === null ? {} : { error: amountError }"
          hide-label
        >
          <OAmountInput
            v-model="session.amountTo"
            :commodity="currency"
            :label="t('search.amount_to_label')"
            bare
          />
        </OField>
        <OField v-if="showStatus" :label="t('register.filter.status')">
          <OSelect v-model="status" :options="statusOptions" :label="t('register.filter.status')" />
        </OField>
        <OButton v-if="filtersSet" variant="ghost" @click="emit('clear')">{{
          t('command.search.clear_filters')
        }}</OButton>
      </div>
    </fieldset>
  </form>
</template>

<style scoped>
.search-criteria__fields {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-3);
  margin: 0;
  padding: var(--o-space-3) 0;
  border: 0;
  min-inline-size: 0;
}
.search-criteria__text {
  display: flex;
  align-items: end;
  gap: var(--o-space-4);
}
.search-criteria__text-field {
  flex: 1;
}
.search-criteria__filters {
  display: flex;
  flex-wrap: wrap;
  align-items: end;
  gap: var(--o-space-4);
}
.search-criteria__to {
  align-self: center;
}
.search-criteria__account {
  min-inline-size: calc(var(--o-space-9) * 3);
}
</style>
