<script setup lang="ts">
import Decimal from 'decimal.js'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, DecimalText } from '@/api/generated/types'
import OAmountInput from '@/design-system/components/OAmountInput.vue'
import OField from '@/design-system/components/OField.vue'
import ORadioGroup from '@/design-system/components/ORadioGroup.vue'
import type { CommodityView } from '@/i18n/format/commodity'
import { directionFromInput, type AmountState, type Direction } from './entry-form'
import { directionsFor } from './present'

/**
 * An amount with its direction control (FEAT-REGISTER 5.2.5, 5.3; M7b plan decision 8). The
 * field holds a magnitude: a typed sign or a negative result sets the direction instead.
 */
const props = defineProps<{
  modelValue: AmountState
  commodity: CommodityView
  register: AccountDto
  expert: boolean
  label: string
  error?: string | undefined
  hint?: string | undefined
}>()
const emit = defineEmits<{ 'update:modelValue': [value: AmountState]; touched: [] }>()
const { t } = useI18n()

/** What the user typed last, which tells "+2400" from "2400". */
let raw = ''
function onRawInput(e: Event) {
  if (e.target instanceof HTMLInputElement && e.target.inputMode === 'decimal') {
    raw = e.target.value
    emit('touched')
  }
}

const shown = computed<DecimalText | null>(() => {
  const { magnitude, direction } = props.modelValue
  if (magnitude === null) return null
  return direction === 'minus' && !new Decimal(magnitude).isZero() ? `-${magnitude}` : magnitude
})

function onValue(v: DecimalText | null) {
  if (v === null) {
    emit('update:modelValue', { magnitude: null, direction: props.modelValue.direction })
    return
  }
  const next = directionFromInput(
    raw === '' ? v : raw,
    { ok: true, value: v, rounded: false, expression: false },
    props.modelValue.direction,
  )
  emit('update:modelValue', next)
}

const direction = computed<Direction>({
  get: () => props.modelValue.direction,
  set: (d) => {
    emit('update:modelValue', { ...props.modelValue, direction: d })
  },
})
const options = computed(() => {
  if (props.expert)
    return [
      { value: 'plus' as const, label: t('register.entry.debit.expert') },
      { value: 'minus' as const, label: t('register.entry.credit.expert') },
    ]
  const d = directionsFor(props.register)
  return [
    { value: 'minus' as const, label: t(d.minus) },
    { value: 'plus' as const, label: t(d.plus) },
  ]
})
</script>

<template>
  <div class="entry-amount" @input.capture="onRawInput">
    <OField :label="label" v-bind="error ? { error } : hint ? { hint } : {}">
      <OAmountInput
        :model-value="shown"
        :commodity="commodity"
        sign-display="exceptZero"
        @update:model-value="onValue"
      />
    </OField>
    <ORadioGroup
      v-model="direction"
      class="entry-amount__direction"
      :options="options"
      :label="t('register.entry.field.direction')"
    />
  </div>
</template>

<style scoped>
.entry-amount {
  display: flex;
  align-items: flex-end;
  gap: var(--o-space-3);
}
.entry-amount__direction {
  flex-direction: row;
  padding-block-end: var(--o-space-2);
}
</style>
