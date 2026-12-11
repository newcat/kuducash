<script setup lang="ts">
import { computed, nextTick, inject, ref, useId, watch } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DecimalText } from '@/api/generated/types'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { commodityMarker } from '@/i18n/format/money'
import { formatDecimal } from '@/i18n/format/number'
import { parseAmount, type AmountParse } from '@/i18n/parse/amount'
import { parsePrice, type PriceParse } from '@/i18n/parse/price'
import { separatorsFor } from '@/i18n/parse/separators'
import type { OAmountInputEmits } from './amount'
import { fieldKey } from './field'
import OFieldError from './OFieldError.vue'

const props = defineProps<{
  modelValue: DecimalText | null
  commodity: CommodityView
  label?: string
  /** `exceptZero` shows "+" on positive values once the field is left (FEAT-REGISTER 5.3). */
  signDisplay?: 'negative' | 'exceptZero'
  /**
   * Price mode (UX-DESIGN-SYSTEM §5): a price or rate in `commodity`, the currency it is stated
   * in. Not bound to that currency's scale, keeps the decimals typed, greater than zero.
   */
  price?: boolean
  /** No commodity affix: a range of amounts compared without their currency (FEAT-SEARCH 3.4). */
  bare?: boolean
}>()
const emit = defineEmits<OAmountInputEmits>()
const { t } = useI18n()
const ctx = useFormat()
const field = inject(fieldKey, null)
const ownId = useId()
const errorId = `amount-${ownId}-error`

/** The decimals a value shows: the commodity's scale, or in price mode its own digits. */
const decimalsOf = (v: DecimalText) =>
  props.price ? (v.split('.')[1]?.length ?? 0) : props.commodity.scale

const formatted = (v: DecimalText | null) =>
  v === null
    ? ''
    : formatDecimal(v, ctx.value.formats, decimalsOf(v), props.signDisplay ?? 'negative')

const text = ref(formatted(props.modelValue))
const focused = ref(false)
const error = ref<string | null>(null)

/**
 * Emits still coming back as the model: the parent may rewrite what it gets (a sign it keeps
 * apart), so the echo of the field's own value isn't recognised by its value.
 */
let echoes = 0
function send(v: DecimalText | null) {
  echoes += 1
  emit('update:modelValue', v)
  void nextTick(() => {
    echoes -= 1
  })
}

// The model can change from outside (undo, another window, the form starting over after a
// save): show it, unless it is the echo of what the user is typing. Kept text would come
// back on blur and undo that change (final review).
watch(
  () => [props.modelValue, ctx.value.formats] as const,
  ([v]) => {
    if (!focused.value || echoes === 0) text.value = formatted(v)
  },
)

const parsed = computed<AmountParse | PriceParse | null>(() => {
  if (text.value.trim() === '') return null
  return props.price
    ? parsePrice(text.value, ctx.value.formats, props.commodity)
    : parseAmount(text.value, ctx.value.formats, props.commodity)
})

/** The live result of an expression (NFR-I18N 4.8); the core's result is authoritative. */
const preview = computed(() => {
  const p = parsed.value
  if (!focused.value || !p?.ok || !p.expression) return null
  const value = formatDecimal(p.value, ctx.value.formats, decimalsOf(p.value))
  return t(p.rounded ? 'parse.amount.preview_rounded' : 'parse.amount.preview', { value })
})

// A price reads "1 VWCE = 98.41 EUR" (NFR-I18N 3.4): its currency is shown by code.
const marker = computed(() =>
  props.price && props.commodity.kind === 'currency'
    ? props.commodity.code
    : commodityMarker(props.commodity, ctx.value),
)

function message(p: Extract<AmountParse | PriceParse, { ok: false }>): string {
  const scale = props.commodity.scale
  if (props.price && (p.error === 'invalid' || p.error === 'not_positive'))
    return t('parse.price.invalid')
  switch (p.error) {
    case 'too_many_decimals':
      return t('parse.amount.too_many_decimals', { scale: String(scale) }, Math.min(scale, 2))
    case 'division_by_zero':
      return t('parse.amount.division_by_zero')
    case 'too_large':
      return t('parse.amount.too_large')
    default: {
      const comma = separatorsFor(ctx.value.formats).decimal === ','
      return t('parse.amount.invalid', {
        separator: t(comma ? 'parse.separator.comma' : 'parse.separator.point'),
        example: formatDecimal('1234.50', ctx.value.formats, 2),
      })
    }
  }
}

/**
 * Every valid value reaches the model while typing, so a save that runs before the field is
 * left (Enter, a shortcut) sees it. Errors appear when the field is left.
 */
function onInput() {
  const p = parsed.value
  if (p !== null && !p.ok) {
    emit('update:valid', false)
    return
  }
  error.value = null
  emit('update:valid', true)
  send(p === null ? null : p.value)
}

function onBlur() {
  focused.value = false
  const p = parsed.value
  if (p === null) {
    error.value = null
    send(null)
    return
  }
  if (!p.ok) {
    // The text stays as typed, for correction (NFR-I18N 4.9).
    error.value = message(p)
    emit('update:valid', false)
    return
  }
  error.value = null
  emit('update:valid', true)
  text.value = formatted(p.value)
  send(p.value)
  // A model the parent rewrites (a sign it keeps apart, FEAT-REGISTER 5.3) is what shows.
  const typed = p.value
  void nextTick(() => {
    if (!focused.value && props.modelValue !== null && props.modelValue !== typed)
      text.value = formatted(props.modelValue)
  })
}

/**
 * Shows the error of invalid text now, as leaving the field would (a form saved with Enter);
 * true when the text is empty or valid.
 */
function validate(): boolean {
  const p = parsed.value
  if (p === null || p.ok) return true
  error.value = message(p)
  emit('update:valid', false)
  return false
}
defineExpose({ validate })

const describedBy = computed(
  () =>
    [field?.describedBy.value, error.value ? errorId : null].filter(Boolean).join(' ') || undefined,
)
</script>

<template>
  <div class="o-amount-input">
    <div class="o-amount-input__box" :class="{ 'o-amount-input__box--invalid': error }">
      <input
        :id="field?.id"
        v-model="text"
        class="o-amount-input__input"
        inputmode="decimal"
        autocomplete="off"
        :aria-label="field ? undefined : label"
        :aria-describedby="describedBy"
        :aria-invalid="error || field?.invalid.value ? 'true' : undefined"
        @focus="focused = true"
        @input="onInput"
        @blur="onBlur"
      />
      <span v-if="!bare" class="o-amount-input__affix" aria-hidden="true">{{ marker }}</span>
    </div>
    <p v-if="preview" class="o-amount-input__preview" aria-live="polite">{{ preview }}</p>
    <OFieldError v-if="error" :id="errorId">{{ error }}</OFieldError>
  </div>
</template>

<style scoped>
.o-amount-input {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
}
.o-amount-input__box {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-3);
  block-size: var(--o-control-height);
  padding-inline: var(--o-control-padding-x);
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface);
}
.o-amount-input__box--invalid {
  border-color: var(--o-color-danger);
}
.o-amount-input__input {
  flex: 1;
  min-inline-size: 0;
  border: 0;
  background: transparent;
  color: var(--o-color-text);
  font: inherit;
  font-size: var(--o-text-body);
  font-variant-numeric: var(--o-font-numeric);
  text-align: end;
}
.o-amount-input__affix {
  color: var(--o-color-text-muted);
}
.o-amount-input__preview {
  margin: 0;
  color: var(--o-color-text-muted);
  font-size: var(--o-text-sm);
  font-variant-numeric: var(--o-font-numeric);
  text-align: end;
}
</style>
