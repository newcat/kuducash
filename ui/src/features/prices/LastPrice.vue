<script setup lang="ts">
import { Check, TriangleAlert } from '@lucide/vue'
import { useI18n } from 'vue-i18n'
import type { CommodityDto, PriceUpdateRowDto } from '@/api/generated/types'
import KIcon from '@/design-system/components/KIcon.vue'
import { useFormat } from '@/i18n/context'
import { formatDate } from '@/i18n/format/date'
import { priceText } from './present'

/** A row's last price, with its date and stale marker (FEAT-PRICES 3.4). */
const props = defineProps<{
  row: PriceUpdateRowDto
  commodity: CommodityDto
  currency: CommodityDto
  /** Looks up the commodities of the two prices a rate was worked out from. */
  commodityOf: (id: string) => CommodityDto | undefined
  /** The price was just saved. */
  saved?: boolean
}>()
const { t } = useI18n()
const ctx = useFormat()

// Functions, not computed values: they are read on every render, so a row changed in place shows.
function text(): string {
  const last = props.row.last
  return last
    ? priceText(
        { commodity: props.commodity, currency: props.currency, value: last.rate },
        ctx.value,
      )
    : ''
}
function through(): string | undefined {
  const [first, second] = (props.row.last?.used ?? []).map((u) => {
    const a = props.commodityOf(u.price.commodity)
    const b = props.commodityOf(u.price.currency)
    return a && b ? priceText({ commodity: a, currency: b, value: u.price.value }, ctx.value) : ''
  })
  return first !== undefined && second !== undefined
    ? t('prices.through', { first, second })
    : undefined
}
</script>

<template>
  <div v-if="row.last" class="last-price" :title="through()">
    <span>{{ text() }}</span>
    <KIcon v-if="row.last.stale" :icon="TriangleAlert" :label="t('prices.old_icon')" />
    <KIcon v-if="saved" :icon="Check" :label="t('prices.saved')" />
  </div>
  <div v-else class="last-price">
    <KIcon :icon="TriangleAlert" />
    <span>{{ t('prices.no_price_yet') }}</span>
  </div>
  <small v-if="row.last" class="last-price__date">
    {{ formatDate(row.last.date, ctx, 'medium') }}
    <template v-if="row.last.stale && row.last.age_days !== null">
      · {{ t('prices.days_old', { count: row.last.age_days }, row.last.age_days) }}
    </template>
  </small>
</template>

<style scoped>
.last-price {
  display: flex;
  white-space: nowrap;
  align-items: center;
  gap: var(--k-space-2);
  font-variant-numeric: var(--k-font-numeric);
}
.last-price__date {
  display: block;
  color: var(--k-color-text-muted);
  font-size: var(--k-text-sm);
  line-height: var(--k-text-sm-lh);
}
</style>
