<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { localToday, useAllCommodities, useBookOverview } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KCombobox from '@/design-system/components/KCombobox.vue'
import KField from '@/design-system/components/KField.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KPending from '@/design-system/components/KPending.vue'
import type { ComboOption } from '@/design-system/components/menu'
import { commodityTitle } from '@/features/prices/present'
import type { MessageKey } from '@/i18n/msg'
import { usePrefsStore } from '@/stores/prefs'
import TestRunResult from './TestRunResult.vue'
import { useTestRun } from './test-run'

/**
 * The editor's Test run panel (FEAT-PRICE-PROVIDERS 3.4): runs the script as typed, for one
 * security or currency, and shows what came back. It saves nothing.
 */
const props = defineProps<{
  providerId: string | null
  source: string
  hosts: string[]
  canRun: boolean
}>()
const emit = defineEmits<{ highlight: [line: number | null] }>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const commodities = useAllCommodities()
const overview = useBookOverview()

const all = computed(() => commodities.data.value ?? [])
const byId = computed(() => new Map(all.value.map((c) => [c.id, c])))
const prefs = usePrefsStore()
const expert = computed(() => prefs.prefs.expert)
const commodityOptions = computed<ComboOption<string>[]>(() =>
  all.value.map((c) => ({ value: c.id, label: commodityTitle(c, expert.value) })),
)
const currencyOptions = computed<ComboOption<string>[]>(() =>
  all.value
    .filter((c) => c.is_currency)
    .map((c) => ({ value: c.id, label: `${c.symbol} · ${c.name}` })),
)

// Default commodity: the first one that uses this provider, otherwise none (3.4).
const commodity = ref<string | null>(null)
let commodityTouched = false
watch(
  all,
  (list) => {
    if (commodityTouched || props.providerId === null) return
    commodity.value = list.find((c) => c.price_provider === props.providerId)?.id ?? null
  },
  { immediate: true },
)
function chooseCommodity(id: string | null): void {
  commodityTouched = true
  commodity.value = id
}

// Default "Price in": as FEAT-PRICES 3.5, the commodity's row currency, else the book's.
const currency = ref<string | null>(null)
let currencyTouched = false
async function defaultCurrency(id: string): Promise<void> {
  let chosen: string | null = null
  try {
    chosen = (
      await client.call(
        'price_update_row',
        { commodity: id, date: localToday() },
        { background: true },
      )
    ).currency
  } catch {
    chosen = overview.data.value?.settings.default_currency ?? null
  }
  if (!currencyTouched && commodity.value === id) currency.value = chosen
}
watch(
  commodity,
  (id) => {
    if (id !== null && !currencyTouched) void defaultCurrency(id)
  },
  { immediate: true },
)
function chooseCurrency(id: string | null): void {
  currencyTouched = true
  currency.value = id
}

// --- Running ---
const { running, result, failure, run: startRun, stop } = useTestRun()

const hint = computed<MessageKey | null>(() => {
  if (!props.canRun) return 'price_providers.editor.run_blocked'
  if (commodity.value === null || currency.value === null) return 'price_providers.test.choose'
  return null
})
const runnable = computed(() => hint.value === null && !running.value)

async function run(): Promise<void> {
  const c = commodity.value === null ? undefined : byId.value.get(commodity.value)
  if (!runnable.value || !c || currency.value === null) return
  emit('highlight', null)
  const answer = await startRun({
    provider_id: props.providerId,
    source: props.source,
    allowed_hosts: props.hosts,
    commodity_id: c.id,
    isin: c.isin,
    params: c.provider_params,
    currency_id: currency.value,
    date: localToday(),
  })
  if (answer) emit('highlight', answer.outcome.kind === 'script_error' ? answer.outcome.line : null)
}
defineExpose({ run })

const symbol = computed(() =>
  commodity.value === null ? '' : (byId.value.get(commodity.value)?.symbol ?? ''),
)
</script>

<template>
  <section class="test-run" aria-labelledby="test-run-title">
    <h2 id="test-run-title" class="test-run__title">
      {{ t('price_providers.editor.test_title') }}
    </h2>
    <div class="test-run__fields">
      <KField :label="t('price_providers.test.commodity')">
        <KCombobox
          :model-value="commodity"
          :options="commodityOptions"
          :label="t('price_providers.test.commodity')"
          @update:model-value="chooseCommodity"
        />
      </KField>
      <KField :label="t('price_providers.test.price_in')">
        <KCombobox
          :model-value="currency"
          :options="currencyOptions"
          :label="t('price_providers.test.price_in')"
          @update:model-value="chooseCurrency"
        />
      </KField>
    </div>
    <div class="test-run__run">
      <KButton
        v-if="!running"
        :disabled="!runnable"
        :aria-describedby="hint === null ? undefined : 'test-run-hint'"
        @click="run"
        >{{ t('price_providers.editor.run_test') }}</KButton
      >
      <template v-else>
        <KButton disabled>{{ t('price_providers.editor.run_test') }}</KButton>
        <KPending />
        <KButton @click="stop">{{ t('price_providers.test.stop') }}</KButton>
      </template>
      <span v-if="hint !== null" id="test-run-hint" class="test-run__hint">{{ t(hint) }}</span>
    </div>

    <KInlineMessage v-if="failure" tone="danger">{{ failure }}</KInlineMessage>
    <TestRunResult v-if="result" :result="result" :symbol="symbol" />
  </section>
</template>

<style scoped>
.test-run {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-4);
}
.test-run__title {
  margin: 0;
  font-size: var(--k-text-lg);
}
.test-run__fields {
  display: grid;
  grid-template-columns: repeat(auto-fit, minmax(calc(var(--k-space-9) * 3), 1fr));
  gap: var(--k-space-4);
}
.test-run__run {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--k-space-3);
}
.test-run__hint {
  margin: 0;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
}
</style>
