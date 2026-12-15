<script setup lang="ts">
import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { KuduCashError } from '@/api/errors'
import type { CommodityDto, DateText, DecimalText, PriceSetDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday } from '@/api/queries'
import KAmountInput from '@/design-system/components/KAmountInput.vue'
import KField from '@/design-system/components/KField.vue'
import { commodityView } from '@/i18n/format/commodity'
import { useConnectionStore } from '@/stores/connection'

/**
 * The New price field of one Update prices row (FEAT-PRICES 3.6): an `KAmountInput` in price
 * mode. Typing a value and leaving the field, or Enter, saves a `User` price. The field keeps its
 * own text and error, so a refetch never overwrites what is being typed.
 */
const props = defineProps<{
  commodity: CommodityDto
  currency: CommodityDto
  date: DateText
  /** The chosen date is later than today: nothing is saved (the date bar says why). */
  blocked: boolean
}>()
const emit = defineEmits<{
  saved: [result: PriceSetDto]
  /** Enter: the next row's field takes focus. */
  advance: []
}>()
const i18n = useI18n()
const { t } = i18n
const client = useClient()
const connection = useConnectionStore()

const value = ref<DecimalText | null>(null)
/** A refused save (P8); the field's own parse errors are the input's. */
const error = ref('')
const saving = ref(false)
const input = ref<{ validate: () => boolean } | null>(null)
const label = computed(() =>
  t('prices.new_price_for', { symbol: props.commodity.symbol, currency: props.currency.symbol }),
)
const view = computed(() => commodityView(props.currency))

function onValue(v: DecimalText | null): void {
  value.value = v
  error.value = ''
}

/** Saves what is typed; true when the field is done with (saved, or nothing to save). */
async function commit(): Promise<boolean> {
  if (saving.value) return false
  // Invalid text shows its error and saves nothing (3.6).
  if (input.value?.validate() === false) return false
  const v = value.value
  if (v === null) return true
  if (props.blocked) return false
  saving.value = true
  try {
    // Edits are refused while the server can't be reached (UX-APP-SHELL 11.2).
    if (connection.readOnly) throw new KuduCashError(connection.blockedCode)
    const result = await client.call('set_price', {
      draft: {
        commodity: props.commodity.id,
        currency: props.currency.id,
        date: props.date,
        value: v,
        source: 'user',
      },
      not_after: localToday(),
    })
    value.value = null
    emit('saved', result.value)
    return true
  } catch (e) {
    // The text stays, so it can be corrected (P8); no other row is touched.
    error.value = presentError(
      KuduCashError.from(e),
      (k, p) => t(k, p ?? {}),
      (k) => i18n.te(k),
    ).message
    return false
  } finally {
    saving.value = false
  }
}

async function onEnter(): Promise<void> {
  if (await commit()) emit('advance')
}

defineExpose({ commit })
</script>

<template>
  <KField :label="label" hide-label :error="error">
    <KAmountInput
      ref="input"
      :model-value="value"
      :commodity="view"
      price
      data-price-input
      :data-commodity="commodity.id"
      @update:model-value="onValue"
      @keydown.enter.prevent="onEnter"
      @focusout="commit"
    />
  </KField>
</template>
