<script setup lang="ts">
import { computed, ref, useId } from 'vue'
import { useI18n } from 'vue-i18n'
import { useClient } from '@/api'
import { OcashError } from '@/api/errors'
import type { CommodityDto, DateText, PriceSetDto } from '@/api/generated/types'
import { presentError } from '@/api/present'
import { localToday } from '@/api/queries'
import OFieldError from '@/design-system/components/OFieldError.vue'
import { useFormat } from '@/i18n/context'
import { useConnectionStore } from '@/stores/connection'
import { parseNewPrice } from './present'

/**
 * The New price field of one Update prices row (FEAT-PRICES 3.6): typing a value and leaving
 * the field, or Enter, saves a `User` price. It keeps its own text and error, so a refetch
 * never overwrites what is being typed.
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
const ctx = useFormat()
const connection = useConnectionStore()

const text = ref('')
const error = ref<string | null>(null)
const saving = ref(false)
const errorId = `price-error-${useId()}`
const label = computed(() =>
  t('prices.new_price_for', { symbol: props.commodity.symbol, currency: props.currency.symbol }),
)

/** Saves what is typed; true when the field is done with (saved, or nothing to save). */
async function commit(): Promise<boolean> {
  if (saving.value) return false
  const parsed = parseNewPrice(text.value, ctx.value)
  if (parsed.kind === 'empty') {
    error.value = null
    return true
  }
  if (parsed.kind === 'invalid') {
    error.value = t('prices.invalid')
    return false
  }
  if (props.blocked) return false
  error.value = null
  saving.value = true
  try {
    // Edits are refused while the server can't be reached (UX-APP-SHELL 11.2).
    if (connection.readOnly) throw new OcashError(connection.blockedCode)
    const result = await client.call('set_price', {
      draft: {
        commodity: props.commodity.id,
        currency: props.currency.id,
        date: props.date,
        value: parsed.value,
        source: 'user',
      },
      not_after: localToday(),
    })
    text.value = ''
    emit('saved', result.value)
    return true
  } catch (e) {
    // The text stays, so it can be corrected (P8); no other row is touched.
    error.value = presentError(
      OcashError.from(e),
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
  <div class="price-row-input">
    <div class="price-row-input__box" :class="{ 'price-row-input__box--invalid': error }">
      <input
        v-model="text"
        class="price-row-input__input"
        inputmode="decimal"
        autocomplete="off"
        data-price-input
        :data-commodity="commodity.id"
        :aria-label="label"
        :aria-describedby="error ? errorId : undefined"
        :aria-invalid="error ? 'true' : undefined"
        @blur="commit"
        @keydown.enter.prevent="onEnter"
      />
      <span class="price-row-input__affix" aria-hidden="true">{{ currency.symbol }}</span>
    </div>
    <OFieldError v-if="error" :id="errorId">{{ error }}</OFieldError>
  </div>
</template>

<style scoped>
.price-row-input {
  display: flex;
  flex-direction: column;
  gap: var(--o-space-2);
}
.price-row-input__box {
  display: inline-flex;
  align-items: center;
  gap: var(--o-space-3);
  block-size: var(--o-control-height);
  padding-inline: var(--o-control-padding-x);
  border: 1px solid var(--o-color-border-strong);
  border-radius: var(--o-radius-md);
  background: var(--o-color-surface);
}
.price-row-input__box--invalid {
  border-color: var(--o-color-danger);
}
.price-row-input__input {
  flex: 1;
  min-inline-size: 0;
  inline-size: calc(var(--o-space-9) * 2);
  border: 0;
  background: transparent;
  color: var(--o-color-text);
  font: inherit;
  font-variant-numeric: var(--o-font-numeric);
  text-align: end;
}
.price-row-input__affix {
  color: var(--o-color-text-muted);
}
</style>
