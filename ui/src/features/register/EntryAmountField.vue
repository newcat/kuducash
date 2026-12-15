<script setup lang="ts">
import { ArrowDownUp } from '@lucide/vue'
import Decimal from 'decimal.js'
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { AccountDto, DecimalText } from '@/api/generated/types'
import KAmountInput from '@/design-system/components/KAmountInput.vue'
import KField from '@/design-system/components/KField.vue'
import KIconButton from '@/design-system/components/KIconButton.vue'
import KRadioGroup from '@/design-system/components/KRadioGroup.vue'
import type { CommodityView } from '@/i18n/format/commodity'
import { directionFromInput, type AmountState, type Direction } from './entry-form'
import { place, type EntryLayout, type GridColumn } from './entry-layout'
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
  /**
   * Columns layout (FEAT-REGISTER 5.10): the amount and the direction control sit in grid
   * columns of the row that holds this field; its label is the column header.
   */
  layout?: EntryLayout
  amountColumn?: GridColumn | null
  directionColumn?: GridColumn | null
  row?: number
  /** The direction control's row, below the amount by default. */
  directionRow?: number
  /** A split line's compact direction button instead of the two options (§7.2). */
  toggle?: boolean
}>()
const emit = defineEmits<{ 'update:modelValue': [value: AmountState]; touched: [] }>()
const { t } = useI18n()

/** What the user typed last, which tells "+2400" from "2400". */
let raw = ''
const amountInput = (e: Event) =>
  e.target instanceof HTMLInputElement && e.target.inputMode === 'decimal' ? e.target : null
/** Before the field handles the key: only remember what was typed. */
function onRawInput(e: Event) {
  const input = amountInput(e)
  if (input) raw = input.value
}
/**
 * After the field has handled the key. A browser runs microtasks between the listeners of a
 * real keystroke, so a change to the form here, before the field read the key, would
 * re-render it with the old text and lose the key.
 */
function onInputDone(e: Event) {
  if (amountInput(e)) emit('touched')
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
const layout = computed<EntryLayout>(() => props.layout ?? 'stacked')
const row = computed(() => props.row ?? 1)
const amountPlace = computed(() => place(layout.value, props.amountColumn ?? null, row.value))
const directionPlace = computed(() =>
  place(
    layout.value,
    props.directionColumn ?? null,
    props.directionRow ?? (props.toggle ? row.value : row.value + 1),
  ),
)
/** The toggle names the direction it switches to (§7.2). */
const switchLabel = computed(() => {
  const other = options.value.find((o) => o.value !== props.modelValue.direction)
  return t('register.split.switch', { direction: other?.label ?? '' })
})
function flip() {
  direction.value = direction.value === 'plus' ? 'minus' : 'plus'
}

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
  <div
    class="entry-amount"
    :class="`entry-amount--${layout}`"
    @input.capture="onRawInput"
    @input="onInputDone"
  >
    <KField
      :label="label"
      :hide-label="layout === 'columns'"
      class="entry-amount__amount"
      :style="amountPlace"
      v-bind="error ? { error } : hint ? { hint } : {}"
    >
      <KAmountInput
        :model-value="shown"
        :commodity="commodity"
        sign-display="exceptZero"
        @update:model-value="onValue"
      />
    </KField>
    <div v-if="toggle" class="entry-amount__toggle" :style="directionPlace">
      <KIconButton :label="switchLabel" :icon="ArrowDownUp" @click="flip" />
      <!-- A split line's own buttons follow its direction button (§7.2). -->
      <slot name="trail" />
    </div>
    <KRadioGroup
      v-else
      v-model="direction"
      class="entry-amount__direction"
      :style="directionPlace"
      :options="options"
      :label="t('register.entry.field.direction')"
    />
  </div>
</template>

<style scoped>
.entry-amount--stacked {
  display: flex;
  align-items: flex-end;
  gap: var(--k-space-3);
}
.entry-amount--stacked .entry-amount__toggle {
  padding-block-end: var(--k-space-1);
}
.entry-amount--stacked .entry-amount__direction {
  flex-direction: row;
  padding-block-end: var(--k-space-2);
}
/* Columns layout: the parts are items of the row's grid (FEAT-REGISTER 5.10). */
.entry-amount--columns {
  display: contents;
}
.entry-amount--columns .entry-amount__amount,
.entry-amount--columns .entry-amount__toggle {
  padding-inline: var(--k-cell-padding-x);
}
.entry-amount--columns .entry-amount__direction {
  flex-direction: row;
  justify-content: flex-end;
  padding-inline: var(--k-cell-padding-x);
}
.entry-amount__toggle {
  display: flex;
  align-items: center;
  gap: var(--k-space-2);
}
</style>
