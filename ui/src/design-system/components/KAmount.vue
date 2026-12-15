<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { DecimalText } from '@/api/generated/types'
import { useFormat } from '@/i18n/context'
import type { CommodityView } from '@/i18n/format/commodity'
import { formatMoney, isPositive, type SignStyle } from '@/i18n/format/money'
import { amountSpeech } from '@/i18n/format/speech'
import type { AmountRole } from './amount'

const {
  value,
  commodity,
  role = 'balance',
} = defineProps<{
  value: DecimalText
  commodity: CommodityView
  role?: AmountRole
}>()
const { t } = useI18n()
const ctx = useFormat()

const SIGNS: Record<AmountRole, SignStyle> = {
  flow: 'always',
  balance: 'auto',
  headline: 'auto',
  expert: 'never',
}
const sign = computed(() => SIGNS[role])
const text = computed(() => formatMoney(value, commodity, ctx.value, { sign: sign.value }))
const speech = computed(() =>
  amountSpeech(value, commodity, ctx.value, (k, p) => t(k, p ?? {}), { sign: sign.value }),
)
/** Only money in carries the positive tint (§3.3). */
const tinted = computed(() => role === 'flow' && isPositive(value))
</script>

<template>
  <span class="k-amount" :class="{ 'k-amount--positive': tinted }" data-amount>
    <span aria-hidden="true">{{ text }}</span>
    <span class="k-visually-hidden">{{ speech }}</span>
  </span>
</template>

<style scoped>
.k-amount {
  font-variant-numeric: var(--k-font-numeric);
  text-align: end;
  white-space: nowrap;
  color: var(--k-color-text);
}
.k-amount--positive {
  color: var(--k-color-positive);
}
</style>
