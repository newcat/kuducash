<script setup lang="ts">
import Decimal from 'decimal.js'
import { computed, onBeforeUnmount, ref, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import type { CommodityDto, DateText, DecimalText } from '@/api/generated/types'
import KAmountInput from '@/design-system/components/KAmountInput.vue'
import KField from '@/design-system/components/KField.vue'
import { useFormat } from '@/i18n/context'
import { commodityView } from '@/i18n/format/commodity'
import { formatDate } from '@/i18n/format/date'
import { formatDecimal } from '@/i18n/format/number'
import { debounce } from '@/lib/debounce'

/**
 * The amount in the other commodity (FEAT-REGISTER 5.8; M7b plan decision 5). Until typed
 * into, it follows the core's suggestion; afterwards it shows the implied rate, a preview.
 */
const props = defineProps<{
  /** The commodity this field holds. */
  commodity: CommodityDto
  /** The other side's commodity, which the main amount is in. */
  other: CommodityDto
  date: DateText
  /** The main amount's magnitude. */
  source: DecimalText | null
  modelValue: DecimalText | null
  touched: boolean
  error?: string | undefined
}>()
const emit = defineEmits<{
  'update:modelValue': [value: DecimalText | null]
  'update:touched': [value: boolean]
}>()
const { t } = useI18n()
const client = useClient()
const ctx = useFormat()

/**
 * This field holds the value in the currency while the main amount is shares (a security
 * register, FEAT-REGISTER 5.6); otherwise it holds the amount in its own commodity.
 */
const holdsValue = computed(() => !props.other.is_currency && props.commodity.is_currency)
/** The rate reads "1 foreign = x currency": the security or foreign currency first. */
const foreign = computed(() => (holdsValue.value ? props.other : props.commodity))
const valueSide = computed(() => (holdsValue.value ? props.commodity : props.other))

const label = computed(() =>
  props.commodity.is_currency
    ? t('register.entry.converted.currency', { code: props.commodity.symbol })
    : t('register.entry.converted.security', { code: props.commodity.symbol }),
)

const suggestion = ref<{ rate: DecimalText; date: DateText } | null>(null)
const DEBOUNCE_MS = 200
let asked = 0
const ask = debounce(() => {
  void suggest()
}, DEBOUNCE_MS)

async function suggest() {
  const source = props.source
  if (source === null || new Decimal(source).isZero()) {
    suggestion.value = null
    emit('update:modelValue', null)
    return
  }
  const mine = ++asked
  const r = await client
    .call('suggest_conversion', {
      commodity: foreign.value.id,
      currency: valueSide.value.id,
      date: props.date,
      value: holdsValue.value ? null : source,
      amount: holdsValue.value ? source : null,
    })
    .catch(() => null)
  // A later request, or the user's typing, wins over this answer.
  if (mine !== asked || props.touched) return
  suggestion.value = r === null ? null : { rate: r.rate, date: r.rate_date }
  emit('update:modelValue', r === null ? null : holdsValue.value ? r.value : r.amount)
}

watch(
  () => [props.source, props.date, props.commodity.id, props.other.id, props.touched] as const,
  () => {
    if (props.touched) return
    ask()
  },
  { immediate: true },
)
onBeforeUnmount(() => {
  ask.cancel()
})

function rateText(rate: Decimal): string {
  const shown = rate.toSignificantDigits(6)
  return t('register.entry.rate', {
    from: foreign.value.symbol,
    rate: formatDecimal(shown.toString(), ctx.value.formats, shown.decimalPlaces()),
    to: valueSide.value.symbol,
  })
}

const hint = computed(() => {
  if (props.touched) {
    const value = holdsValue.value ? props.modelValue : props.source
    const amount = holdsValue.value ? props.source : props.modelValue
    if (value === null || amount === null || new Decimal(amount).isZero()) return undefined
    return rateText(new Decimal(value).div(amount))
  }
  const s = suggestion.value
  if (s === null || props.modelValue === null) return undefined
  return t('register.entry.suggested', {
    date: formatDate(s.date, ctx.value, 'medium'),
    rate: rateText(new Decimal(s.rate)),
  })
})

/**
 * Once the field has handled the key (bubbling, not capture): a browser runs microtasks
 * between a real keystroke's listeners, and marking it touched first would re-render the
 * field with the old text and lose the key.
 */
function onTyped(e: Event) {
  if (e.target instanceof HTMLInputElement && !props.touched) emit('update:touched', true)
}
</script>

<template>
  <div @input="onTyped">
    <KField :label="label" v-bind="error ? { error } : hint ? { hint } : {}">
      <KAmountInput
        :model-value="modelValue"
        :commodity="commodityView(commodity)"
        @update:model-value="emit('update:modelValue', $event)"
      />
    </KField>
  </div>
</template>
