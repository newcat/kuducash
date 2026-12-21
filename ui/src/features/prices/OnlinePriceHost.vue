<script setup lang="ts">
import { computed } from 'vue'
import type { CommodityDto, PriceLookupDto } from '@/api/generated/types'
import { useProviders } from '../price-providers/queries'
import OnlinePriceDialog from './OnlinePriceDialog.vue'

/**
 * The Edit online price dialog for a commodity of the Update prices rows, which carry the
 * setting on the commodity, not as a lookup (FEAT-PRICE-PROVIDERS 5.2). It waits for the
 * provider list, so that a deleted provider reads as "None".
 */
const props = defineProps<{ commodity: CommodityDto }>()
defineEmits<{ close: [] }>()
const providers = useProviders()

const lookup = computed<PriceLookupDto>(() => {
  const list = providers.data.value ?? []
  const c = props.commodity
  const named = list.find((p) => p.id === c.price_provider)
  return {
    provider: named?.id ?? null,
    provider_name: named?.name ?? null,
    provider_deleted: c.price_provider !== null && named === undefined,
    isin: c.isin,
    params: c.provider_params,
    any_providers: list.length > 0,
  }
})
</script>

<template>
  <OnlinePriceDialog
    v-if="!providers.isPending.value"
    :commodity-id="commodity.id"
    :symbol="commodity.symbol"
    :is-currency="commodity.is_currency"
    :lookup="lookup"
    @close="$emit('close')"
  />
</template>
