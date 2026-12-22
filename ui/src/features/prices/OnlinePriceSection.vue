<script setup lang="ts">
import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import type { PriceLookupDto } from '@/api/generated/types'
import KButton from '@/design-system/components/KButton.vue'
import KLink from '@/design-system/components/KLink.vue'
import { EDITOR_PATH } from '../price-providers/editor'
import OnlinePriceDialog from './OnlinePriceDialog.vue'
import { lookupSummary } from './online-price'

/** The Online price section above a price list (FEAT-PRICE-PROVIDERS 5.1). */
const props = defineProps<{
  commodityId: string
  symbol: string
  isCurrency: boolean
  lookup: PriceLookupDto
  readOnly: boolean
}>()
const editing = defineModel<boolean>('editing', { required: true })
const { t } = useI18n()

const summary = computed(() => lookupSummary(props.lookup))
/** Nothing to choose from and nothing set: the section only points to adding a provider. */
const needsProvider = computed(
  () => !props.lookup.any_providers && summary.value.provider.kind === 'none',
)
const providerText = computed(() => {
  const p = summary.value.provider
  return p.kind === 'named'
    ? p.name
    : t(p.kind === 'deleted' ? 'prices.online.deleted' : 'prices.online.none')
})
</script>

<template>
  <section class="online" aria-labelledby="online-price-title">
    <div class="online__head">
      <h2 id="online-price-title" class="online__title">{{ t('prices.online.title') }}</h2>
      <KButton v-if="!needsProvider" :disabled="readOnly" @click="editing = true">{{
        t('prices.online.edit')
      }}</KButton>
    </div>
    <p v-if="needsProvider" class="online__text">
      {{ t('prices.online.no_providers', { symbol }) }}
      <KLink :to="EDITOR_PATH">{{ t('prices.online.add_provider') }}</KLink>
    </p>
    <dl v-else class="online__values">
      <dt>{{ t('prices.online.provider') }}</dt>
      <dd>{{ providerText }}</dd>
      <template v-if="summary.isin !== null">
        <dt>{{ t('prices.online.isin') }}</dt>
        <dd>{{ summary.isin }}</dd>
      </template>
      <template v-if="summary.params.length > 0">
        <dt>{{ t('prices.online.params') }}</dt>
        <dd>
          <ul class="online__params">
            <li v-for="line in summary.params" :key="line">{{ line }}</li>
          </ul>
        </dd>
      </template>
    </dl>
    <OnlinePriceDialog
      v-if="editing"
      :commodity-id="commodityId"
      :symbol="symbol"
      :is-currency="isCurrency"
      :lookup="lookup"
      @close="editing = false"
    />
  </section>
</template>

<style scoped>
/* A bordered card keeps Edit next to what it edits, however wide the view is. */
.online {
  display: flex;
  flex-direction: column;
  gap: var(--k-space-3);
  max-inline-size: calc(var(--k-space-9) * 9);
  margin-block-end: var(--k-space-5);
  padding: var(--k-space-4);
  border: 1px solid var(--k-color-border-subtle);
  border-radius: var(--k-radius-md);
}
.online__head {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: var(--k-space-3);
}
.online__title {
  margin: 0;
  font-size: var(--k-text-lg);
}
.online__text {
  margin: 0;
}
.online__values {
  display: grid;
  grid-template-columns: max-content 1fr;
  gap: var(--k-space-1) var(--k-space-5);
  margin: 0;
}
.online__values dt {
  color: var(--k-color-text-muted);
}
.online__values dd {
  margin: 0;
}
.online__params {
  margin: 0;
  padding: 0;
  list-style: none;
  font-family: var(--k-font-mono);
}
</style>
