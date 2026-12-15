<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DecimalText } from '@/api/generated/types'
import KTooltip from '@/design-system/components/KTooltip.vue'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { absolute, formatMoney, type SignStyle } from '@/i18n/format/money'
import { formatDecimal } from '@/i18n/format/number'
import { amountSpeech } from '@/i18n/format/speech'

/**
 * An amount in a register cell (FEAT-REGISTER 3, 4): without a currency marker when the
 * column header names the currency, with the direction label as tooltip and as the start
 * of its screen-reader text ("Charge, 42 euros 50").
 */
const {
  value,
  commodity,
  marker,
  sign = 'auto',
  direction = null,
  tinted,
} = defineProps<{
  value: DecimalText
  commodity: CommodityView
  marker?: boolean
  sign?: SignStyle
  direction?: string | null
  tinted?: boolean
}>()
const { t } = useI18n()
const ctx = useFormat()

const text = computed(() => {
  if (marker) return formatMoney(value, commodity, ctx.value, { sign })
  const v = sign === 'never' ? absolute(value) : value
  return formatDecimal(
    v,
    ctx.value.formats,
    commodity.scale,
    sign === 'always' ? 'exceptZero' : 'negative',
  )
})
const translate = (k: string, p?: Record<string, unknown>) => t(k, p ?? {})
const speech = computed(() =>
  direction === null
    ? amountSpeech(value, commodity, ctx.value, translate, { sign })
    : t('register.amount_speech', {
        direction,
        amount: amountSpeech(value, commodity, ctx.value, translate, { sign: 'never' }),
      }),
)
</script>

<template>
  <KTooltip v-if="direction !== null" :text="direction">
    <span class="r-amount" :class="{ 'k-amount--positive': tinted }" data-amount>
      <span aria-hidden="true">{{ text }}</span>
      <span class="k-visually-hidden">{{ speech }}</span>
    </span>
  </KTooltip>
  <span v-else class="r-amount" :class="{ 'k-amount--positive': tinted }" data-amount>
    <span aria-hidden="true">{{ text }}</span>
    <span class="k-visually-hidden">{{ speech }}</span>
  </span>
</template>

<style scoped>
.r-amount {
  font-variant-numeric: var(--k-font-numeric);
  white-space: nowrap;
  color: var(--k-color-text);
}
.k-amount--positive {
  color: var(--k-color-positive);
}
</style>
