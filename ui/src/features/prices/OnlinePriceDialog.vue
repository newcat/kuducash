<script setup lang="ts">
import { Trash2 } from '@lucide/vue'
import { useQueryClient } from '@tanstack/vue-query'
import { computed, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { PriceLookupDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday, queryKeys, useBookOverview } from '@/api/queries'
import KButton from '@/design-system/components/KButton.vue'
import KDialog from '@/design-system/components/KDialog.vue'
import KField from '@/design-system/components/KField.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KInlineMessage from '@/design-system/components/KInlineMessage.vue'
import KPending from '@/design-system/components/KPending.vue'
import KSelect from '@/design-system/components/KSelect.vue'
import KTextInput from '@/design-system/components/KTextInput.vue'
import { useConnectionStore } from '@/stores/connection'
import { wholeNumber } from '../price-providers/editor'
import { providerKeys, useProvider, useProviders } from '../price-providers/queries'
import TestRunResult from '../price-providers/TestRunResult.vue'
import { defaultPriceIn, useTestRun } from '../price-providers/test-run'
import { MAX_PARAMS, paramErrors, paramsValid, submitParams, type ParamRow } from './online-price'
import { pricesKeys } from './queries'

/**
 * Edit online price (FEAT-PRICE-PROVIDERS 5.2): the provider, ISIN and parameters of one
 * commodity. Save writes one history entry; Test runs the provider as saved.
 */
const props = defineProps<{
  commodityId: string
  symbol: string
  isCurrency: boolean
  lookup: PriceLookupDto
}>()
const emit = defineEmits<{ close: [] }>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const connection = useConnectionStore()
const queryClient = useQueryClient()
const overview = useBookOverview()
const providers = useProviders()

const NONE = '__none__'
const open = ref(true)
// A deleted provider reads as "None" here, as DOM-PRICE-PROVIDER 2.3 says.
const choice = ref<string>(props.lookup.provider ?? NONE)
const isin = ref(props.lookup.isin ?? '')
const rows = ref<ParamRow[]>(props.lookup.params.map((p) => ({ ...p })))

const options = computed(() => [
  { value: NONE, label: t('prices.online.provider_none') },
  ...(providers.data.value ?? []).map((p) => ({ value: p.id, label: p.name })),
])
const providerId = computed(() => (choice.value === NONE ? null : choice.value))

function addRow(): void {
  if (rows.value.length < MAX_PARAMS) rows.value.push({ key: '', value: '' })
}
function removeRow(i: number): void {
  rows.value.splice(i, 1)
  rowErrors.value = new Map()
}

// --- Errors, inline (P8) ---
const isinError = ref('')
const providerError = ref('')
const paramsError = ref('')
const general = ref('')
/** Error text of each parameter row, by field. */
const rowErrors = ref(new Map<number, { field: 'key' | 'value'; text: string }>())
function rowError(i: number, field: 'key' | 'value'): string {
  const e = rowErrors.value.get(i)
  return e?.field === field ? e.text : ''
}
const messageOf = (e: KuduCashError) =>
  presentError(
    e,
    (k, p) => t(k, p ?? {}),
    (k) => i18n.te(k),
  ).message
function clearErrors(): void {
  isinError.value = providerError.value = paramsError.value = general.value = ''
  rowErrors.value = new Map()
}
watch(isin, () => (isinError.value = ''))
watch(choice, () => (providerError.value = ''))
watch(rows, () => (paramsError.value = ''), { deep: true })

const FIELD_OF: Record<string, 'key' | 'value'> = {
  'price_lookup.invalid_param_key': 'key',
  'price_lookup.duplicate_param_key': 'key',
  'price_lookup.invalid_param_value': 'value',
}

function showError(raw: unknown, rowOf: number[]): void {
  const e = KuduCashError.from(raw)
  const field = FIELD_OF[e.code]
  switch (e.code) {
    case 'price_lookup.invalid_isin':
    case 'price_lookup.isin_on_currency':
      isinError.value = messageOf(e)
      return
    case 'provider.lookup_provider_missing':
      providerError.value = messageOf(e)
      return
    case 'price_lookup.too_many_params':
      paramsError.value = messageOf(e)
      return
    default:
      if (field !== undefined) {
        const place = wholeNumber(e.params.index)
        const row = place === null ? undefined : rowOf[place]
        if (row !== undefined) {
          rowErrors.value = new Map([[row, { field, text: messageOf(e) }]])
          return
        }
      }
      general.value = messageOf(e)
  }
}

// --- Save ---
const saving = ref(false)
async function save(): Promise<void> {
  if (saving.value) return
  clearErrors()
  if (!paramsValid(rows.value)) {
    const found = new Map<number, { field: 'key' | 'value'; text: string }>()
    for (const [i, key] of paramErrors(rows.value))
      found.set(i, {
        field: key === 'error.price_lookup.invalid_param_value' ? 'value' : 'key',
        text: t(key),
      })
    rowErrors.value = found
    if (found.size === 0) paramsError.value = t('error.price_lookup.too_many_params')
    return
  }
  const { params, rowOf } = submitParams(rows.value)
  saving.value = true
  try {
    if (connection.readOnly) throw new KuduCashError(connection.blockedCode)
    const typed = isin.value.trim()
    await client.call('set_price_lookup', {
      commodity_id: props.commodityId,
      provider_id: providerId.value,
      isin: props.isCurrency || typed === '' ? null : typed,
      params,
    })
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: pricesKeys.all }),
      queryClient.invalidateQueries({ queryKey: queryKeys.commodities }),
      queryClient.invalidateQueries({ queryKey: providerKeys.list }),
      queryClient.invalidateQueries({ queryKey: queryKeys.peekUndo }),
    ])
    open.value = false
    emit('close')
  } catch (e) {
    showError(e, rowOf)
  } finally {
    saving.value = false
  }
}

// --- Test: the provider as saved, with the ISIN and parameters as typed ---
const saved = useProvider(providerId)
/** Undefined while it is looked up; null when there is no currency to price this one in. */
const priceIn = ref<string | null | undefined>(undefined)
void defaultPriceIn(
  client,
  props.commodityId,
  localToday(),
  overview.data.value?.settings.default_currency ?? null,
).then((c) => {
  priceIn.value = c
})
const { running, result, failure, run, stop } = useTestRun()
const testable = computed(
  () => saved.data.value !== undefined && typeof priceIn.value === 'string' && !running.value,
)
const testHint = computed(() => {
  if (providerId.value === null) return t('prices.online.test_pick')
  if (priceIn.value === null)
    return t('price_providers.test.no_other_currency', { symbol: props.symbol })
  return ''
})
async function test(): Promise<void> {
  const p = saved.data.value
  if (!p || typeof priceIn.value !== 'string' || !testable.value) return
  const typed = isin.value.trim()
  const { params } = submitParams(rows.value)
  await run({
    provider_id: p.id,
    source: p.source,
    allowed_hosts: p.allowed_hosts,
    commodity_id: props.commodityId,
    isin: props.isCurrency || typed === '' ? null : typed,
    params,
    currency_id: priceIn.value,
    date: localToday(),
  })
}

function onOpen(value: boolean): void {
  open.value = value
  if (!value) emit('close')
}
</script>

<template>
  <KDialog :open="open" :title="t('prices.online.dialog_title')" @update:open="onOpen">
    <form class="online-dialog" novalidate @submit.prevent="save">
      <KField :label="t('prices.online.provider_label')" :error="providerError">
        <KSelect v-model="choice" :options="options" :label="t('prices.online.provider_label')" />
      </KField>
      <KField v-if="!isCurrency" :label="t('prices.online.isin_label')" :error="isinError">
        <KTextInput v-model="isin" />
      </KField>

      <fieldset class="online-dialog__params">
        <legend class="online-dialog__legend">{{ t('prices.online.params') }}</legend>
        <p class="online-dialog__help">{{ t('prices.online.params_help') }}</p>
        <!-- Sighted headings only: each field already has its own name. -->
        <div v-if="rows.length > 0" class="online-dialog__row" aria-hidden="true">
          <span class="online-dialog__help">{{ t('prices.online.param_name_heading') }}</span>
          <span class="online-dialog__help">{{ t('prices.online.param_value_heading') }}</span>
        </div>
        <div v-for="(row, i) in rows" :key="i" class="online-dialog__row">
          <KField
            :label="t('prices.online.param_name', { n: String(i + 1) })"
            :error="rowError(i, 'key')"
            hide-label
          >
            <KTextInput v-model="row.key" />
          </KField>
          <KField
            :label="t('prices.online.param_value', { n: String(i + 1) })"
            :error="rowError(i, 'value')"
            hide-label
          >
            <KTextInput v-model="row.value" />
          </KField>
          <KIconButton
            :icon="Trash2"
            :label="t('prices.online.param_remove', { n: String(i + 1) })"
            @click="removeRow(i)"
          />
        </div>
        <p v-if="paramsError" class="online-dialog__error" role="alert">{{ paramsError }}</p>
        <div>
          <KButton :disabled="rows.length >= MAX_PARAMS" @click="addRow">{{
            t('prices.online.add_param')
          }}</KButton>
        </div>
      </fieldset>

      <div class="online-dialog__test">
        <div class="online-dialog__test-row">
          <KButton
            v-if="!running"
            :disabled="!testable"
            :aria-describedby="testHint === '' ? undefined : 'online-test-hint'"
            @click="test"
            >{{ t('prices.online.test') }}</KButton
          >
          <template v-else>
            <KPending />
            <KButton @click="stop">{{ t('price_providers.test.stop') }}</KButton>
          </template>
          <span v-if="testHint !== ''" id="online-test-hint" class="online-dialog__help">{{
            testHint
          }}</span>
        </div>
        <KInlineMessage v-if="failure" tone="danger">{{ failure }}</KInlineMessage>
        <TestRunResult v-if="result" :result="result" :symbol="symbol" />
      </div>

      <KInlineMessage v-if="general" tone="danger">{{ general }}</KInlineMessage>
      <footer class="online-dialog__footer">
        <KButton @click="onOpen(false)">{{ t('prices.online.cancel') }}</KButton>
        <KButton variant="primary" type="submit" :pending="saving">{{
          t('prices.online.save')
        }}</KButton>
      </footer>
    </form>
  </KDialog>
</template>

<style scoped>
.online-dialog {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-5);
}
.online-dialog__params {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  margin: 0;
  padding: 0;
  border: 0;
  min-inline-size: 0;
}
.online-dialog__legend {
  padding: 0;
  font-weight: 600;
}
.online-dialog__help {
  margin: 0;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
}
.online-dialog__row {
  display: grid;
  grid-template-columns: 1fr 1fr var(--k-control-height);
  align-items: start;
  gap: var(--k-space-3);
}
.online-dialog__error {
  margin: 0;
  color: var(--k-color-danger);
  font-size: var(--k-text-sm);
}
.online-dialog__test,
.online-dialog__test-row {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
}
.online-dialog__test-row {
  flex-direction: row;
  flex-wrap: wrap;
  align-items: center;
}
.online-dialog__footer {
  display: flex;
  justify-content: flex-end;
  gap: var(--k-space-3);
}
</style>
